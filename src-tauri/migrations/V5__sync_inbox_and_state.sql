-- V5__sync_inbox_and_state.sql
-- Local Desktop Ingress Inbox (Raw Staged Captures)
CREATE TABLE IF NOT EXISTS sync_inbox (
    source TEXT NOT NULL,
    external_id TEXT NOT NULL,
    payload TEXT NOT NULL,
    review_status TEXT NOT NULL DEFAULT 'pending_review' CHECK(review_status IN ('pending_review', 'approved', 'rejected')),
    user_notes TEXT,
    user_tags TEXT,
    seq INTEGER,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (source, external_id)
);

CREATE INDEX IF NOT EXISTS idx_sync_inbox_status ON sync_inbox(review_status);
CREATE INDEX IF NOT EXISTS idx_sync_inbox_created ON sync_inbox(created_at DESC);

-- Local Sync Engine State
CREATE TABLE IF NOT EXISTS sync_state (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Initialize local durable watermark
INSERT INTO sync_state (key, value, updated_at)
VALUES ('last_local_durable_seq', '0', datetime('now'))
ON CONFLICT(key) DO NOTHING;
