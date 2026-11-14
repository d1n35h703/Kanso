# Database Design Requirements

## Local

SQLite is complete local library/offline store. Use migrations, foreign
keys, transactions, indexes and integrity checks. SQL access stays
behind Rust repositories/services.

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
