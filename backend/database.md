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

### Media Libraries Architecture & Schema Standards (`V3__media_libraries.sql` - Phase 4 CONFIRMED)

- **Tables (16 total):**
  - `collections`: Cross-media curated groupings with `id TEXT PRIMARY KEY`, `name TEXT NOT NULL UNIQUE COLLATE NOCASE`, `description TEXT`, `icon TEXT`, `color TEXT`, `created_at`, `updated_at`.
  - `collection_items`: Polymorphic membership with composite key `(collection_id, entity_type, entity_id)`, `sort_order INTEGER NOT NULL DEFAULT 0`, `added_at`.
  - `platforms`: Gaming platforms dictionary (`steam`, `epic`, `gog`, `playstation`, `xbox`, `nintendo`, `pc`).
  - `games`: Game tracking records with `id TEXT PRIMARY KEY`, `title`, `developer`, `publisher`, `release_year`, `status` (`'Backlog'`, `'Playing'`, `'Completed'`, `'Dropped'`, `'On Hold'`), `completion_percentage` (0.0 to 100.0), `hours_played` (>= 0.0), `rating` (1-10), `is_favorite`, `notes`, `created_at`, `updated_at`.
  - `game_platforms`: Junction connecting games to multiple gaming platforms with composite key `(game_id, platform_id)`.
  - `game_tags`: Relational junction for game tags with composite key `(game_id, tag_id)`.
  - `movies`: Movie records with `id TEXT PRIMARY KEY`, `title`, `director`, `release_year`, `runtime_minutes`, `genres`, `cast_summary`, `status` (`'Plan to Watch'`, `'Watching'`, `'Watched'`), `rating` (1-10), `is_favorite`, `is_top_ten`, `top_ten_category`, `top_ten_rank`, `watched_date`, `notes`, `created_at`, `updated_at`.
  - `movie_tags`: Relational junction for movie tags with composite key `(movie_id, tag_id)`.
  - `series`: TV show records with `id TEXT PRIMARY KEY`, `title`, `network`, `start_year`, `end_year`, `genres`, `status` (`'Plan to Watch'`, `'Watching'`, `'Completed'`, `'Dropped'`, `'On Hold'`), `rating` (1-10), `is_favorite`, `total_seasons`, `total_episodes`, `watched_episodes`, `notes`, `created_at`, `updated_at`.
  - `series_seasons`: Season groupings with `id TEXT PRIMARY KEY`, `series_id`, `season_number >= 0`, `title`, `episode_count >= 0`, `UNIQUE(series_id, season_number)`.
  - `series_episodes`: Definitive episode checklist with `id TEXT PRIMARY KEY`, `series_id`, `season_id`, `episode_number >= 1`, `title`, `air_date`, `is_watched INTEGER NOT NULL DEFAULT 0`, `watched_at`.
  - `series_tags`: Relational junction for series tags with composite key `(series_id, tag_id)`.
  - `anime`: Japanese animation records with `id TEXT PRIMARY KEY`, `title`, `romaji_title`, `english_title`, `native_title`, `studio`, `format` (`'TV'`, `'Movie'`, `'OVA'`, `'ONA'`, `'Special'`), `season`, `release_year`, `episodes_total` (NULL for ongoing, or >= 1), `episodes_watched` (>= 0), `status`, `rating`, `is_favorite`, `genres`, `notes`, `created_at`, `updated_at`.
  - `anime_tags`: Relational junction for anime tags with composite key `(anime_id, tag_id)`.
  - `books`: Reading list and book tracking records with `id TEXT PRIMARY KEY`, `title`, `subtitle`, `authors NOT NULL`, `publisher`, `publication_year`, `isbn10`, `isbn13`, `page_count` (NULL if unmeasured, or >= 1), `current_page >= 0`, `CHECK(page_count IS NULL OR current_page <= page_count)`, `status` (`'Want to Read'`, `'Reading'`, `'Read'`, `'On Hold'`, `'Dropped'`), `rating`, `is_favorite`, `started_at`, `finished_at`, `notes`, `created_at`, `updated_at`.
  - `book_tags`: Relational junction for book tags with composite key `(book_id, tag_id)`.

- **Strict Progress Constraints:**
  - Books: `page_count` is `NULL` if unknown (never 0 for unmeasured books); `page_count CHECK(page_count IS NULL OR page_count >= 1)`; `current_page >= 0`; `CHECK(page_count IS NULL OR current_page <= page_count)`.
  - Anime: `episodes_total` is `NULL` if unknown (ongoing); `episodes_total CHECK(episodes_total IS NULL OR episodes_total >= 1)`; `episodes_watched >= 0`; `CHECK(episodes_total IS NULL OR episodes_watched <= episodes_total)`.
  - Series: `series_seasons.season_number >= 0`; `series_episodes.episode_number >= 1`.
  - Games: `completion_percentage REAL CHECK(completion_percentage >= 0.0 AND completion_percentage <= 100.0)`; `hours_played REAL CHECK(hours_played >= 0.0)`.
- **Top 10 Integrity (Movies Scope Decision):**
  - Partial unique index: `CREATE UNIQUE INDEX idx_movies_top_ten ON movies(top_ten_category, top_ten_rank) WHERE is_top_ten = 1 AND top_ten_rank IS NOT NULL;`
  - Guarantees zero duplicate ranks within any Top 10 category at the database engine level.
  - *Scope Note:* Top 10 rankings are intentionally scoped to the Movies module in Phase 4. Other media domains use 1-10 star ratings, favorite flags, and user-curated polymorphic Collections. Dedicated rank uniqueness for other domains remains a future option.
- **Series Progress Single Source of Truth:**
  - Episode checklist (`series_episodes`) is the definitive source of truth.
  - Cached series counters (`watched_episodes`, `total_episodes`) on `series` are kept synchronized transactionally via SQLite triggers:
    - `trg_series_episodes_insert`: increments `total_episodes` (and `watched_episodes` if `is_watched = 1`).
    - `trg_series_episodes_delete`: decrements counters upon episode removal.
    - `trg_series_episodes_update`: recalculates `watched_episodes` upon `is_watched` toggling.
- **Polymorphic Collection Referential Integrity:**
  - `collection_items (collection_id, entity_type, entity_id, sort_order, added_at)`
  - Enforced in Rust via explicit allowlist `['game', 'movie', 'series', 'anime', 'book', 'website']` and transactional existence checks.
  - Paired with SQLite deletion triggers (`trg_clean_game_collections`, `trg_clean_movie_collections`, etc.) for cascading cleanup on entity deletion.
- **Artwork Representation Schema:**
  - Every media entity contains:
    - `remote_artwork_url TEXT`: remote CDN/metadata provider URL.
    - `local_artwork_path TEXT`: local file relative path in `$XDG_DATA_HOME/com.personaldesktophub.app/artwork/`.
    - `artwork_provider TEXT NOT NULL DEFAULT 'manual'`: metadata origin (`'manual'`, `'anilist'`, `'openlibrary'`, `'tmdb'`, `'igdb'`).
- **Sensitive Credentials Prohibition:**
  - Zero API keys or secrets in SQLite tables. Managed exclusively through OS Keyring (KWallet / FreeDesktop Secret Service API via `keyring` crate).

### Projects & Ideas Intelligence Engine Architecture & Schema (`V4__projects_and_ideas.sql` - Phase 5 CONFIRMED)

- **Tables (15 total):**
  - `projects`: Core project records with `id TEXT PRIMARY KEY`, `title NOT NULL`, `slug NOT NULL UNIQUE COLLATE NOCASE`, `description`, `problem_statement`, `goals`, `category` (`'software'`, `'tool'`, `'library'`, `'research'`, `'infra'`, `'personal'`, `'other'`), `status` (`'current'`, `'future'`, `'completed'`, `'paused'`, `'archived'`), `priority` (`'low'`, `'medium'`, `'high'`, `'critical'`), `start_date`, `target_date`, `completion_date`, `tech_stack`, `architecture_notes`, `documentation_url`, `is_favorite INTEGER NOT NULL DEFAULT 0`, `progress_percentage REAL NOT NULL DEFAULT 0.0 CHECK(progress_percentage >= 0.0 AND progress_percentage <= 100.0)`, `created_at`, `updated_at`.
  - `project_milestones`: Project milestone phases with `id TEXT PRIMARY KEY`, `project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE`, `title NOT NULL`, `description`, `target_date`, `status` (`'pending'`, `'in_progress'`, `'completed'`, `'cancelled'`), `sort_order INTEGER NOT NULL DEFAULT 0`, `completed_at`, `created_at`, `updated_at`.
  - `project_tasks`: Project task checklist with `id TEXT PRIMARY KEY`, `project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE`, `milestone_id TEXT REFERENCES project_milestones(id) ON DELETE SET NULL`, `title NOT NULL`, `description`, `status` (`'todo'`, `'in_progress'`, `'done'`, `'cancelled'`), `priority` (`'low'`, `'medium'`, `'high'`), `due_date`, `completed_at`, `notes`, `sort_order INTEGER NOT NULL DEFAULT 0`, `created_at`, `updated_at`.
  - `project_notes`: Structured project documentation with `id TEXT PRIMARY KEY`, `project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE`, `title NOT NULL`, `content NOT NULL`, `note_type` (`'general'`, `'architecture'`, `'meeting'`, `'scratchpad'`, `'decision'`), `created_at`, `updated_at`.
  - `project_links`: Resource references with `id TEXT PRIMARY KEY`, `project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE`, `label NOT NULL`, `url NOT NULL`, `link_type` (`'doc'`, `'repo'`, `'demo'`, `'design'`, `'issue'`, `'other'`), `created_at`.
  - `project_tags`: Relational junction connecting projects with shared `tags` dictionary with composite key `(project_id, tag_id)` with `ON DELETE CASCADE`.
  - `repositories`: Read-only inspected Git/filesystem repositories with `id TEXT PRIMARY KEY`, `name NOT NULL`, `local_path NOT NULL UNIQUE`, `remote_url`, `default_branch NOT NULL DEFAULT 'main'`, `last_scanned_at`, `created_at`, `updated_at`.
  - `project_repositories`: Relational junction linking projects to scanned local repositories with composite key `(project_id, repository_id)` with `is_primary INTEGER NOT NULL DEFAULT 0`.
  - `repository_scans`: Scan execution audit logs with `id TEXT PRIMARY KEY`, `repository_id REFERENCES repositories(id) ON DELETE CASCADE`, `scan_type` (`'initial'`, `'refresh'`, `'manual'`), `status` (`'in_progress'`, `'completed'`, `'failed'`), `commit_hash`, `file_count INTEGER NOT NULL DEFAULT 0`, `summary`, `error_message`, `created_at`.
  - `repository_findings`: Granular extracted findings with `id TEXT PRIMARY KEY`, `scan_id REFERENCES repository_scans(id) ON DELETE CASCADE`, `category` (`'tech_stack'`, `'dependency'`, `'architecture'`, `'todo'`, `'roadmap'`, `'milestone'`), `title NOT NULL`, `description`, `file_path`, `line_number`, `confidence REAL NOT NULL DEFAULT 1.0`, `is_actionable INTEGER NOT NULL DEFAULT 1`, `created_at`.
  - `profile_update_proposals`: Preview-first intelligence proposals with `id TEXT PRIMARY KEY`, `project_id REFERENCES projects(id) ON DELETE CASCADE`, `scan_id REFERENCES repository_scans(id) ON DELETE CASCADE`, `proposal_type` (`'tech_stack'`, `'capabilities'`, `'description'`, `'milestone_progress'`), `current_value`, `proposed_value NOT NULL`, `evidence_summary NOT NULL`, `status` (`'pending'`, `'approved'`, `'rejected'`), `reviewed_at`, `created_at`.
  - `ideas`: Raw idea capture and incubator records with `id TEXT PRIMARY KEY`, `title NOT NULL`, `raw_input NOT NULL`, `summary`, `problem_statement`, `target_audience`, `status` (`'captured'`, `'refining'`, `'analyzed'`, `'converted'`, `'archived'`, `'discarded'`), `converted_project_id REFERENCES projects(id) ON DELETE SET NULL`, `is_favorite INTEGER NOT NULL DEFAULT 0`, `created_at`, `updated_at`.
  - `idea_messages`: Multi-turn refinement transcripts with `id TEXT PRIMARY KEY`, `idea_id REFERENCES ideas(id) ON DELETE CASCADE`, `role` (`'user'`, `'assistant'`, `'system'`), `content NOT NULL`, `created_at`.
  - `project_proposals`: Synthesized project plans with `id TEXT PRIMARY KEY`, `idea_id REFERENCES ideas(id) ON DELETE CASCADE`, `title NOT NULL`, `tagline`, `summary NOT NULL`, `problem_statement NOT NULL`, `target_audience NOT NULL`, `tech_stack_recommendations NOT NULL`, `core_features NOT NULL`, `technical_requirements`, `suggested_architecture`, `dependencies_and_risks`, `mvp_boundaries NOT NULL`, `status` (`'draft'`, `'reviewed'`, `'accepted'`, `'rejected'`), `created_at`, `updated_at`.
  - `idea_analyses`: Overlap detection analysis records with `id TEXT PRIMARY KEY`, `idea_id REFERENCES ideas(id) ON DELETE CASCADE`, `recommendation` (`'standalone'`, `'feature'`, `'extend'`, `'merge'`, `'reuse'`, `'save_for_later'`, `'need_info'`), `primary_matched_project_id REFERENCES projects(id) ON DELETE SET NULL`, `confidence REAL NOT NULL DEFAULT 0.0`, `reasoning NOT NULL`, `matched_features`, `deterministic_score REAL NOT NULL DEFAULT 0.0`, `semantic_score REAL`, `provider_used NOT NULL DEFAULT 'deterministic'`, `status` (`'pending'`, `'accepted'`, `'overridden'`, `'dismissed'`), `created_at`.

- **Automatic Project Progress Calculation:**
  - Invariant: `progress_percentage = (active_completed_tasks / active_total_tasks) * 100.0`.
  - Cancelled tasks are strictly excluded from both active completed tasks and total active tasks, preventing penalties or false progress.
  - Recalculated transactionally via SQLite triggers on `project_tasks`:
    - `trg_project_task_progress_insert`: updates project `progress_percentage` on task insertion.
    - `trg_project_task_progress_update`: recalculates project `progress_percentage` on task `status` transitions.
    - `trg_project_task_progress_delete`: recalculates project `progress_percentage` on task removal.
  - Projects with 0 active tasks safely evaluate to `0.0`.

- **Milestone Progress Isolation:**
  - Milestone progress is tracked and displayed separately from overall project progress.
  - Tasks linked to a milestone calculate milestone progress as `(milestone_completed / milestone_total) * 100.0`.
  - Milestone deletion detaches tasks (`milestone_id SET NULL`) without deleting the underlying tasks.

- **Sync Tombstones & Deletion Cascade Triggers:**
  - `trg_projects_tombstone`: Records deletion tombstone in `deletion_tombstones` (`entity_type = 'project'`).
  - `trg_ideas_tombstone`: Records deletion tombstone in `deletion_tombstones` (`entity_type = 'idea'`).
  - `trg_project_tasks_tombstone`: Records deletion tombstone in `deletion_tombstones` (`entity_type = 'project_task'`).
  - `trg_clean_project_collections` / `trg_clean_idea_collections`: Cascade removes associated entries from `collection_items`.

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
