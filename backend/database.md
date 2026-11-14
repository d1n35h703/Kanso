# Database Design Requirements

## Local

SQLite is complete local library/offline store. Use migrations, foreign
keys, transactions, indexes and integrity checks. SQL access stays
behind Rust repositories/services.

### Implemented Baseline (Phase 1 CONFIRMED)

- **Engine:** SQLite 3 via `rusqlite` with embedded `refinery` migrations.
- **XDG Path Resolution:** Standardized via Tauri's `app.path().app_data_dir()`, respecting `$XDG_DATA_HOME/com.personaldesktophub.app/` (falling back to `$HOME/.local/share/com.personaldesktophub.app/`). The Rust resolver includes an automatic cross-location preservation fallback to migrate any existing database without data loss.
- **Connection Pragmas:**
  - `PRAGMA journal_mode = WAL;` (Write-Ahead Logging for high concurrency and resilience)
  - `PRAGMA foreign_keys = ON;` (Referential integrity enforcement)
  - `PRAGMA busy_timeout = 5000;` (5-second lock retry window)
  - `PRAGMA synchronous = NORMAL;` (Safe WAL synchronization)
- **Baseline Tables (`V1__initial_baseline.sql`):**
  - `app_metadata`: Key-value store for application metadata and schema version tracking (`schema_version`, `app_name`).
  - `app_sessions`: Audit table recording each application launch timestamp, environment, and startup state.
  - `app_events`: Verification and event logging table for domain actions with UUID and UTC timestamps.
  - `refinery_schema_history`: Managed migration version table recording applied versions and checksums.

### Websites Catalog & Reusable Patterns (`V2__websites_catalog.sql` - Phase 3 CONFIRMED)

- **Tables:**
  - `website_categories`: Hierarchical classification with `id TEXT PRIMARY KEY`, `name TEXT NOT NULL UNIQUE`, `icon TEXT`, `is_custom INTEGER NOT NULL DEFAULT 1`, `created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))`.
  - `tags`: Global dictionary of tags with `id TEXT PRIMARY KEY`, `name TEXT NOT NULL UNIQUE COLLATE NOCASE`, `created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))`.
  - `websites`: Catalog records with `id TEXT PRIMARY KEY`, `raw_url TEXT NOT NULL`, `normalized_url TEXT NOT NULL UNIQUE`, `title TEXT NOT NULL`, `description TEXT`, `favicon_url TEXT`, `category_id TEXT REFERENCES website_categories(id) ON DELETE SET NULL`, `is_favorite INTEGER NOT NULL DEFAULT 0`, `is_archived INTEGER NOT NULL DEFAULT 0`, `notes TEXT`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL`.
  - `website_tags`: Relational junction with composite key `(website_id, tag_id)` with `ON DELETE CASCADE`.
  - `deletion_tombstones`: Sync-ready deletion log with `id TEXT PRIMARY KEY`, `entity_id TEXT NOT NULL`, `entity_type TEXT NOT NULL`, `deleted_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))`.
- **Indexes:**
  - `idx_websites_normalized_url` (B-tree unique index for duplicate detection)
  - `idx_websites_category_id` (foreign key lookup)
  - `idx_websites_is_favorite` (filtered view performance)
  - `idx_websites_created_at`, `idx_websites_updated_at` (timeline sorting)
  - `idx_tombstones_entity` (sync cursor filtering)

## Proposed tables

Library: `library_items`, `media_metadata`, `media_progress`,
`external_ids`, `collections`, `collection_items`, `tags`, `item_tags`,
`websites`. Projects: `projects`, `project_tasks`, `project_milestones`,
`project_notes`, `project_links`, `ideas`. Capture:
`capture_submissions`, `capture_extractions`, `approvals`. AI:
`ai_conversations`, `ai_messages`, `ai_jobs`, `ai_proposals`,
`ai_executions`. Sync/audit: `sync_outbox`, `sync_cursor`,
`sync_conflicts`, `deletion_tombstones`, `audit_events`. Repositories:
`repository_connections`, `repository_scans`, `repository_findings`,
`project_profile_versions`.

## Cloud

Must persist Telegram updates, capture records, approvals, replicated
records, job state, idempotency keys and sync cursors. Select engine
only after free-tier durability, expiry, backup, region and connection
research.

## Data rules

Stable IDs; exact and normalized URLs separate; UTC timestamps; JSON
only for provider-specific evolving payloads; indexes for status,
updated_at, external IDs, URL hashes and cursors; record+outbox in one
transaction; cache is never durable storage; no secrets in DB.

## Open

Exact columns/types, FTS, artwork layout, cloud schema, audit retention
and encryption.
