-- Cloudflare D1 Migration: 0001_simplified_watermark_schema.sql
PRAGMA foreign_keys = ON;

-- Table 1: Generic Capture Buffer
CREATE TABLE IF NOT EXISTS captures (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL CHECK(source IN ('telegram', 'mobile', 'web', 'cli')),
    external_id TEXT NOT NULL,
    payload TEXT NOT NULL,
    received_at INTEGER NOT NULL,
    confirmed_at INTEGER
);

-- Deduplication index during active retention
CREATE UNIQUE INDEX IF NOT EXISTS idx_captures_source_external
ON captures(source, external_id);

-- Sequence scan index for pull operations
CREATE INDEX IF NOT EXISTS idx_captures_seq
ON captures(seq);

-- Retention cleanup index
CREATE INDEX IF NOT EXISTS idx_captures_confirmed_cleanup
ON captures(confirmed_at)
WHERE confirmed_at IS NOT NULL;

-- Table 2: Consumer State (Single Laptop)
CREATE TABLE IF NOT EXISTS consumer_watermarks (
    consumer_id TEXT PRIMARY KEY NOT NULL,
    durable_upto INTEGER NOT NULL DEFAULT 0,
    confirmed_at INTEGER NOT NULL DEFAULT 0
);

-- Table 3: Late Duplicate Deduplication Log
CREATE TABLE IF NOT EXISTS source_dedup_log (
    source TEXT NOT NULL,
    external_id TEXT NOT NULL,
    first_seen_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (source, external_id)
);

-- Index for pruning expired deduplication entries
CREATE INDEX IF NOT EXISTS idx_source_dedup_expires
ON source_dedup_log(expires_at);

-- Table 4: Durable Bridge Metadata & Sequence High-Water Mark
CREATE TABLE IF NOT EXISTS bridge_metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0
);

-- Seed initial sequence high-water mark
INSERT INTO bridge_metadata (key, value, updated_at)
VALUES ('last_issued_seq', 0, 0)
ON CONFLICT(key) DO NOTHING;

-- Trigger: Atomically advance last_issued_seq whenever a new capture is inserted
CREATE TRIGGER IF NOT EXISTS trg_captures_advance_head_seq
AFTER INSERT ON captures
FOR EACH ROW
BEGIN
    INSERT INTO bridge_metadata (key, value, updated_at)
    VALUES ('last_issued_seq', NEW.seq, CAST(strftime('%s','now') AS INTEGER))
    ON CONFLICT(key) DO UPDATE SET
        value = MAX(bridge_metadata.value, NEW.seq),
        updated_at = excluded.updated_at;
END;
