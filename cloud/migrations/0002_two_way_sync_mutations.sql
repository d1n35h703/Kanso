-- Cloudflare D1 Migration: 0002_two_way_sync_mutations.sql
-- Two-Way Synchronization Entity Replication Store & Mutation Log (ADR 008)
PRAGMA foreign_keys = ON;

-- 1. Replicated Entity Current State (Bridge cache of active entities and tombstones)
CREATE TABLE IF NOT EXISTS entity_states (
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    current_version INTEGER NOT NULL,
    last_mutation_seq INTEGER NOT NULL,
    last_device_id TEXT NOT NULL,
    sync_hash TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0,
    payload TEXT NOT NULL, -- Canonical JSON snapshot
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_entity_states_lookup
ON entity_states(entity_type, entity_id);

CREATE INDEX IF NOT EXISTS idx_entity_states_deleted
ON entity_states(is_deleted);

-- 2. Append-Only Mutation Log (Drives delta pulls for peer devices)
CREATE TABLE IF NOT EXISTS entity_mutations (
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
);

CREATE INDEX IF NOT EXISTS idx_entity_mutations_seq
ON entity_mutations(mutation_seq);

CREATE INDEX IF NOT EXISTS idx_entity_mutations_entity
ON entity_mutations(entity_type, entity_id);

CREATE INDEX IF NOT EXISTS idx_entity_mutations_device
ON entity_mutations(device_id);

-- 3. Device Mutation Watermarks (Tracks consumption per device)
CREATE TABLE IF NOT EXISTS device_cursors (
    device_id TEXT PRIMARY KEY NOT NULL,
    last_acked_mutation_seq INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0
);

-- 4. Mutation High-Water Mark Metadata
INSERT INTO bridge_metadata (key, value, updated_at)
VALUES ('last_entity_mutation_seq', 0, 0)
ON CONFLICT(key) DO NOTHING;

-- Trigger: Advance last_entity_mutation_seq atomically on insert
CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_advance_seq
AFTER INSERT ON entity_mutations
FOR EACH ROW
BEGIN
    INSERT INTO bridge_metadata (key, value, updated_at)
    VALUES ('last_entity_mutation_seq', NEW.mutation_seq, CAST(strftime('%s','now') AS INTEGER))
    ON CONFLICT(key) DO UPDATE SET
        value = MAX(bridge_metadata.value, NEW.mutation_seq),
        updated_at = excluded.updated_at;
END;

-- 5. Concurrency & Integrity Enforcement Triggers (Atomic batch rollback on version mismatch)
CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_validate_base_version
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
END;

CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_validate_create
BEFORE INSERT ON entity_mutations
FOR EACH ROW
WHEN NEW.operation = 'create'
BEGIN
    SELECT RAISE(ABORT, 'concurrency_conflict: entity already exists')
    FROM entity_states
    WHERE entity_type = NEW.entity_type
      AND entity_id = NEW.entity_id;
END;
