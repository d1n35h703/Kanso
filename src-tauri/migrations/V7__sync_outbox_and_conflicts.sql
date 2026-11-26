-- V7__sync_outbox_and_conflicts.sql
-- Bi-directional Synchronization Outbox, Metadata, and Conflict Storage (ADR 008)

-- 1. Entity Synchronization State (Auxiliary metadata table; leaves domain tables unaltered)
CREATE TABLE IF NOT EXISTS entity_sync_state (
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    updated_by_device TEXT NOT NULL,
    sync_hash TEXT NOT NULL,
    last_synced_at TEXT,
    is_deleted INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_entity_sync_state_lookup
ON entity_sync_state(entity_type, entity_id);

-- 2. Local Mutation Outbox (Durable transactional queue of outbound changes)
CREATE TABLE IF NOT EXISTS sync_outbox (
    id TEXT PRIMARY KEY NOT NULL,
    mutation_id TEXT NOT NULL UNIQUE,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('create', 'update', 'delete')),
    base_version INTEGER NOT NULL DEFAULT 0,
    payload TEXT NOT NULL, -- Full canonical JSON snapshot of entity
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'in_flight', 'applied', 'conflict', 'failed')),
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_attempt_at TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_pending
ON sync_outbox(status, created_at ASC);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_entity
ON sync_outbox(entity_type, entity_id);

-- 3. Conflict Records (Preserves diverging local and remote versions)
CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    base_version INTEGER NOT NULL,
    local_version INTEGER NOT NULL,
    remote_version INTEGER NOT NULL,
    local_payload TEXT NOT NULL,   -- Complete JSON snapshot of local entity
    remote_payload TEXT NOT NULL,  -- Complete JSON snapshot of incoming remote entity
    field_diff TEXT NOT NULL,      -- JSON dictionary: { field_name: { local: val, remote: val } }
    remote_device_id TEXT NOT NULL,
    remote_timestamp INTEGER NOT NULL,
    resolution_status TEXT NOT NULL DEFAULT 'pending' CHECK(resolution_status IN ('pending', 'resolved_local', 'resolved_remote', 'resolved_merged')),
    resolved_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_sync_conflicts_status
ON sync_conflicts(resolution_status);

-- Enforce uniqueness strictly on active (pending) conflicts per entity.
-- Resolved conflicts remain for audit history and do not block subsequent conflicts.
CREATE UNIQUE INDEX IF NOT EXISTS uq_active_sync_conflicts
ON sync_conflicts(entity_type, entity_id)
WHERE resolution_status = 'pending';

-- 4. Initialise persistent device ID and mutation cursor in sync_state
INSERT INTO sync_state (key, value, updated_at)
VALUES (
    'client_device_id',
    lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))),2) || '-' || substr('89ab',abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))),2) || '-' || lower(hex(randomblob(6))),
    datetime('now', 'utc')
)
ON CONFLICT(key) DO NOTHING;

INSERT INTO sync_state (key, value, updated_at)
VALUES ('last_remote_mutation_seq', '0', datetime('now', 'utc'))
ON CONFLICT(key) DO NOTHING;
