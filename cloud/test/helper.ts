import { env } from "cloudflare:test";
import worker from "../src/index";

export async function initDatabase(): Promise<void> {
  const ddlStatements = [
    "PRAGMA foreign_keys = ON;",
    // Phase 6 captures schema
    `CREATE TABLE IF NOT EXISTS captures (
      seq INTEGER PRIMARY KEY AUTOINCREMENT,
      source TEXT NOT NULL CHECK(source IN ('telegram', 'mobile', 'web', 'cli')),
      external_id TEXT NOT NULL,
      payload TEXT NOT NULL,
      received_at INTEGER NOT NULL,
      confirmed_at INTEGER
    );`,
    `CREATE UNIQUE INDEX IF NOT EXISTS idx_captures_source_external ON captures(source, external_id);`,
    `CREATE INDEX IF NOT EXISTS idx_captures_seq ON captures(seq);`,
    `CREATE INDEX IF NOT EXISTS idx_captures_confirmed_cleanup ON captures(confirmed_at) WHERE confirmed_at IS NOT NULL;`,
    `CREATE TABLE IF NOT EXISTS consumer_watermarks (
      consumer_id TEXT PRIMARY KEY NOT NULL,
      durable_upto INTEGER NOT NULL DEFAULT 0,
      confirmed_at INTEGER NOT NULL DEFAULT 0
    );`,
    `CREATE TABLE IF NOT EXISTS source_dedup_log (
      source TEXT NOT NULL,
      external_id TEXT NOT NULL,
      first_seen_at INTEGER NOT NULL,
      expires_at INTEGER NOT NULL,
      PRIMARY KEY (source, external_id)
    );`,
    `CREATE INDEX IF NOT EXISTS idx_source_dedup_expires ON source_dedup_log(expires_at);`,
    `CREATE TABLE IF NOT EXISTS bridge_metadata (
      key TEXT PRIMARY KEY NOT NULL,
      value INTEGER NOT NULL DEFAULT 0,
      updated_at INTEGER NOT NULL DEFAULT 0
    );`,
    `INSERT INTO bridge_metadata (key, value, updated_at) VALUES ('last_issued_seq', 0, 0)
     ON CONFLICT(key) DO NOTHING;`,
    `CREATE TRIGGER IF NOT EXISTS trg_captures_advance_head_seq
     AFTER INSERT ON captures
     FOR EACH ROW
     BEGIN
       INSERT INTO bridge_metadata (key, value, updated_at)
       VALUES ('last_issued_seq', NEW.seq, CAST(strftime('%s','now') AS INTEGER))
       ON CONFLICT(key) DO UPDATE SET
         value = MAX(bridge_metadata.value, NEW.seq),
         updated_at = excluded.updated_at;
     END;`,

    // Phase 7 entity replication schema (ADR 008, Migration 0002)
    `CREATE TABLE IF NOT EXISTS entity_states (
      entity_type TEXT NOT NULL,
      entity_id TEXT NOT NULL,
      current_version INTEGER NOT NULL,
      last_mutation_seq INTEGER NOT NULL,
      last_device_id TEXT NOT NULL,
      sync_hash TEXT NOT NULL,
      is_deleted INTEGER NOT NULL DEFAULT 0,
      payload TEXT NOT NULL,
      updated_at INTEGER NOT NULL,
      PRIMARY KEY (entity_type, entity_id)
    );`,
    `CREATE INDEX IF NOT EXISTS idx_entity_states_lookup ON entity_states(entity_type, entity_id);`,
    `CREATE INDEX IF NOT EXISTS idx_entity_states_deleted ON entity_states(is_deleted);`,

    `CREATE TABLE IF NOT EXISTS entity_mutations (
      mutation_seq INTEGER PRIMARY KEY AUTOINCREMENT,
      mutation_id TEXT NOT NULL UNIQUE,
      device_id TEXT NOT NULL,
      entity_type TEXT NOT NULL,
      entity_id TEXT NOT NULL,
      operation TEXT NOT NULL CHECK(operation IN ('create', 'update', 'delete')),
      base_version INTEGER NOT NULL,
      version INTEGER NOT NULL,
      sync_hash TEXT NOT NULL,
      payload TEXT NOT NULL,
      created_at INTEGER NOT NULL
    );`,
    `CREATE INDEX IF NOT EXISTS idx_entity_mutations_seq ON entity_mutations(mutation_seq);`,
    `CREATE INDEX IF NOT EXISTS idx_entity_mutations_entity ON entity_mutations(entity_type, entity_id);`,
    `CREATE INDEX IF NOT EXISTS idx_entity_mutations_device ON entity_mutations(device_id);`,

    `CREATE TABLE IF NOT EXISTS device_cursors (
      device_id TEXT PRIMARY KEY NOT NULL,
      last_acked_mutation_seq INTEGER NOT NULL DEFAULT 0,
      updated_at INTEGER NOT NULL DEFAULT 0
    );`,
    `INSERT INTO bridge_metadata (key, value, updated_at) VALUES ('last_entity_mutation_seq', 0, 0)
     ON CONFLICT(key) DO NOTHING;`,
    `CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_advance_seq
     AFTER INSERT ON entity_mutations
     FOR EACH ROW
     BEGIN
       INSERT INTO bridge_metadata (key, value, updated_at)
       VALUES ('last_entity_mutation_seq', NEW.mutation_seq, CAST(strftime('%s','now') AS INTEGER))
       ON CONFLICT(key) DO UPDATE SET
         value = MAX(bridge_metadata.value, NEW.mutation_seq),
         updated_at = excluded.updated_at;
     END;`,
    `CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_validate_base_version
     BEFORE INSERT ON entity_mutations
     FOR EACH ROW
     WHEN NEW.operation IN ('update', 'delete')
     BEGIN
       SELECT RAISE(ABORT, 'concurrency_conflict: base_version mismatch')
       FROM entity_states
       WHERE entity_type = NEW.entity_type
         AND entity_id = NEW.entity_id
         AND current_version != NEW.base_version;

       SELECT RAISE(ABORT, 'concurrency_conflict: entity not found')
       WHERE NOT EXISTS (
         SELECT 1 FROM entity_states
         WHERE entity_type = NEW.entity_type
           AND entity_id = NEW.entity_id
       );

       SELECT RAISE(ABORT, 'concurrency_conflict: entity is deleted')
       FROM entity_states
       WHERE entity_type = NEW.entity_type
         AND entity_id = NEW.entity_id
         AND is_deleted = 1
         AND NEW.operation != 'delete';
     END;`,
    `CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_validate_create
     BEFORE INSERT ON entity_mutations
     FOR EACH ROW
     WHEN NEW.operation = 'create'
     BEGIN
       SELECT RAISE(ABORT, 'concurrency_conflict: entity already exists')
       FROM entity_states
       WHERE entity_type = NEW.entity_type
         AND entity_id = NEW.entity_id;
     END;`
  ];

  for (const sql of ddlStatements) {
    await env.DB.prepare(sql).run();
  }
}

export async function clearDatabase(): Promise<void> {
  await env.DB.prepare("DELETE FROM captures").run();
  await env.DB.prepare("DELETE FROM consumer_watermarks").run();
  await env.DB.prepare("DELETE FROM source_dedup_log").run();
  await env.DB.prepare("DELETE FROM entity_states").run();
  await env.DB.prepare("DELETE FROM entity_mutations").run();
  await env.DB.prepare("DELETE FROM device_cursors").run();
  await env.DB.prepare("UPDATE bridge_metadata SET value = 0, updated_at = 0 WHERE key = 'last_issued_seq'").run();
  await env.DB.prepare("UPDATE bridge_metadata SET value = 0, updated_at = 0 WHERE key = 'last_entity_mutation_seq'").run();
  await env.DB.prepare("DELETE FROM sqlite_sequence WHERE name IN ('captures', 'entity_mutations')").run();
}

export async function dispatch(request: Request): Promise<Response> {
  const response = await worker.fetch(request, env);
  return response;
}
