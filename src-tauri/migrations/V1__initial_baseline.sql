-- Phase 1 Foundation Baseline Migration
-- Establishes application metadata, system health log, and session audit.

CREATE TABLE IF NOT EXISTS app_metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE IF NOT EXISTS app_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    started_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    environment TEXT NOT NULL,
    notes TEXT
);

CREATE TABLE IF NOT EXISTS app_events (
    id TEXT PRIMARY KEY NOT NULL,
    event_type TEXT NOT NULL,
    payload TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

-- Seed baseline version
INSERT OR REPLACE INTO app_metadata (key, value, updated_at)
VALUES ('schema_version', '1.0.0', datetime('now', 'utc'));

INSERT OR REPLACE INTO app_metadata (key, value, updated_at)
VALUES ('app_name', 'Personal Desktop Hub', datetime('now', 'utc'));
