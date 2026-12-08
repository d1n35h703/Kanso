# Architecture Decision Register

## Confirmed by owner

-   Single-user personal system.
-   Arch Linux, KDE Plasma, Wayland target.
-   Tauri 2 + React/TypeScript/Vite + Rust; SQLite local database.
-   Hybrid storage: cloud inbox/approved records and complete local
    library.
-   Telegram commands plus automatic URL detection.
-   Review before capture enters permanent library; review in Telegram
    and desktop.
-   Automatic two-way sync.
-   Conflicts ask owner; preserve both versions.
-   Cloud retains submissions/approved records until explicit deletion.
-   Strict Telegram numeric user ID allowlist.
-   Cloud AI requires consent for private project source, repositories, and project notes; all non-project items (movies, books, series, anime, games, websites, general inbox captures) may be routed to OpenRouter (`:free` models) automatically.
-   Ollama + multiple cloud providers; intelligent routing.
-   Strict ₹0/month; no paid fallback; queue when unavailable; local
    Ollama can process later.
-   Local folders and GitHub; read-only by default; daily scans; profile
    updates require review.
-   AI recommends project reuse/extension/merge/standalone; owner
    decides.
-   Preview and final confirmation before project changes.
-   Built-in AI actions require confirmation.
-   Dark cinematic design, amber accents, selective glass, Geist
    typography.
-   Domain-specific catalog schema pattern with shared lifecycle conventions, normalized tags, and deletion tombstones (ADR 003).

## Architecture Decisions Record

### ADR 001: Local Data Directory Resolution (Phase 1)
- **Decision:** Resolve data root via Tauri `app.path().app_data_dir()`, respecting `$XDG_DATA_HOME` (`~/.local/data/` or `~/.local/share/`) with automatic migration fallback to preserve existing user databases.

### ADR 002: Cinematic UI & Base Component Primitives (Phase 2)
- **Decision:** Use Tailwind v4 with scoped CSS color variables, Geist Sans/Mono offline typography, shadcn/Base UI accessible patterns, and cmdk Command Palette.

### ADR 003: Domain-Specific Catalog Tables vs Monolithic Entity (Phase 3)
- **Status:** CONFIRMED.
- **Context:** Catalog items include Games, Movies, Series, Anime, Books, and Websites. Each has fundamentally differing relational needs (e.g. Games have platforms/achievements, Books have ISBN/pages, Series have seasons/episodes, Websites have URLs/favicons).
- **Decision:** Avoid single polymorphic table anti-patterns. Use distinct domain tables (`websites`, etc.) paired with shared tagging, categories, and `deletion_tombstones`. Enforce URL validation/normalization at the Rust boundary and guarantee zero shell execution by strictly routing external browser launches via `tauri-plugin-opener` with validated HTTP/HTTPS protocols.

### ADR 004: OS-Backed Credential Store via FreeDesktop Secret Service (Phase 4)
- **Status:** CONFIRMED.
- **Context:** Optional external providers (TMDB, IGDB) require API credentials that must never be stored in plaintext SQLite, exposed to the React frontend, or leaked in logs/exports.
- **Decision:** Use the Rust `keyring` crate targeting Linux FreeDesktop Secret Service (KWallet on KDE Plasma / Wayland). Store credentials under service `com.personaldesktophub.app`. The React frontend receives only boolean presence flags, never raw secret tokens.

### ADR 005: Collection Integrity, Strict Progress Constraints & Series Source of Truth (Phase 4)
- **Status:** CONFIRMED.
- **Context:** `collection_items` polymorphic mapping cannot be verified by SQLite native foreign keys. Progress counters (pages, episodes, completion %) must not accept negative numbers, unknown totals must be distinct from zero (`NULL`), and Top 10 rankings must prevent duplicates.
- **Decision:**
  1. Strict Rust validation boundary for `collection_items`: check allowlist `['game', 'movie', 'series', 'anime', 'book', 'website']` and existence in domain table transactionally; use triggers and Rust transactional cleanup for domain entity deletions.
  2. Enforce strict progress checks: `current_page <= page_count` (with `NULL` for unknown totals), `episodes_watched <= episodes_total`, `completion_percentage BETWEEN 0.0 AND 100.0`, `hours_played >= 0.0`.
  3. Series progress is derived from `series_episodes` as the single source of truth, with cached counters on `series` maintained transactionally via SQLite triggers.
  4. Movie Top 10 rankings use a partial unique index `UNIQUE(top_ten_category, top_ten_rank) WHERE is_top_ten = 1` preventing duplicate ranks per category.
  5. Artwork schema explicitly separates `remote_artwork_url`, `local_artwork_path`, and `artwork_provider`.

### 006: Safe Read-Only Repository Intelligence Scanner (Phase 5 Stage 5.2 CONFIRMED)
- **Status:** CONFIRMED.
- **Context:** Inspecting user code repositories requires strict security guarantees against arbitrary shell execution, file modification, directory traversal attacks, and sensitive credential exposure.
- **Decision:**
  1. Inspect local Git repositories using `git2` without shell execution. All file operations are read-only; no build tools or package managers are ever invoked.
  2. Canonicalize repository roots and enforce symlink escape protection (`!target.starts_with(&root)`). Enforce depth limit <= 6, file size limit <= 512 KB, and max 10,000 files.
  3. Exclude sensitive files (`.env*`, private keys `id_rsa*`, credentials, secrets) and dependency directories (`node_modules`, `target`, `vendor`, `.venv`).
  4. Extensible manifest parser supporting 8 package ecosystems: `package.json`, `Cargo.toml`, `pyproject.toml`, `requirements.txt`, `go.mod`, `pom.xml`, `Gemfile`, `composer.json`.
  5. Read-only GitHub REST API inspection using rate-limit-aware requests with optional PAT stored exclusively in the OS Keyring.
  6. Repository scans generate `profile_update_proposals` in `pending` status; changes are preview-first and require owner approval before mutating project profiles.

### ADR 007: Cloudflare Telegram Ingress & Simplified Durable-Watermark Synchronization Architecture (Phase 6 Stage 6.2)
- **Status:** CONFIRMED (Approved by Owner on 2026-11-18).
- **Context:** Telegram capture requires durable ingress while the laptop is offline without exceeding the strict ₹0/month budget or compromising local data sovereignty. Prior distributed-consensus drafts (leases, epoch fencing, recovery envelopes) introduced excessive complexity for a single-user system.
- **Decision:**
  1. **Transient Bridge vs Permanent Source of Truth:** Cloudflare Workers + D1 act strictly as a temporary capture bridge. The laptop's local SQLite database is the permanent source of truth and library storage. Cloud capture history is never permanent.
  2. **Generic Capture Schema:** `captures (seq INTEGER PRIMARY KEY AUTOINCREMENT, source, external_id, payload, received_at, confirmed_at)` with `UNIQUE(source, external_id)`. Telegram is the initial adapter; future mobile apps share the identical generic API (`POST /api/v1/captures`).
  3. **Strict Edge Security:** Edge webhook secret verification (`X-Telegram-Bot-Api-Secret-Token`) before parsing or DB access; numeric owner ID allowlist (`String(from.id) === env.TELEGRAM_OWNER_ID`) returning `403 Forbidden` on mismatch.
  4. **Pull & Local Commit Durability:** Desktop pulls `WHERE seq > :after ORDER BY seq ASC LIMIT :limit`. Local SQLite transaction (`BEGIN IMMEDIATE`) commits captures into `sync_inbox` (`ON CONFLICT(source, external_id) DO NOTHING`, preserving owner review status and notes) and advances local watermark in `sync_state` before confirmation.
  5. **Durable High-Water Mark & Confirmation:** Confirmation updates `consumer_watermarks.durable_upto` via `MAX(durable_upto, :confirmed_seq)` inside `env.DB.batch()`. Sequence validity is checked against `bridge_metadata.last_issued_seq` (updated atomically via trigger on insert), ensuring capture pruning never breaks confirmation retries.
  6. **7-Day Retention & 30-Day Dedup Memory:** Pending captures are never auto-deleted. Confirmed captures are pruned after 7 days. `source_dedup_log` retains deduplication memory for 30 days (30x Telegram's 24h ceiling).
  7. **OS-Level Cross-Process Synchronization:** Desktop synchronization is serialized via an OS-level advisory file lock (`flock` on `$APP_DATA/sync.lock`), guaranteeing kernel-level mutual exclusion across processes with automatic cleanup on crash. Zero server-side leases.
  8. **Zero Cloud Cost:** Operates strictly within Cloudflare Free tier (<1,000 req/day, <10 MB storage), guaranteeing ₹0/month cost with zero paid fallback.
- **Stage Implementation Milestones:**
  - **Stage A (Isolated Local Cloudflare Worker & D1 Ingress):** COMPLETED & VERIFIED (2026-11-18). All 12 D1 integration test scenarios (D1-01 through D1-12) passing under `@cloudflare/vitest-pool-workers`.
  - **Stage B (Desktop Synchronization Adapter & SQLite Durability):** **OWNER ACCEPTED** (2026-11-18). Verified outcomes:
    - Genuine subprocess-based Linux `flock` contention and lock release after process termination.
    - Rust synchronization client integration with a running local Cloudflare Worker and local D1.
    - Successful ingestion, pull, local SQLite commit, cloud confirmation, and duplicate-pull triage preservation.
    - WAL mode and per-connection `PRAGMA synchronous=FULL` enforcement.
    - V5 migration verification for both fresh and existing V1–V4 databases.
    - Final reported test results: Rust 61/61, Cloud D1 12/12, frontend 30/30, and both typechecks passing.
  - **Stage C (Desktop Capture Review and Approval UI & Conversion):** **OWNER ACCEPTED** (2026-11-18). Verified and accepted outcomes:
    - Interactive desktop acceptance check completed: capture inbox, review workflow, approval, entity conversion across all 8 library types, duplicate prevention, rejection handling, and local SQLite persistence behave as expected.
    - V6 migration adding `converted_entity_type` and `converted_entity_id` tracking with index.
    - Rust atomic conversion engine (`convert_capture`) supporting all 8 library entity types (Websites, Projects, Ideas, Games, Movies, Series, Anime, Books) delegating to domain service transactions with duplicate conversion guards and coherent review state transitions (must be approved before conversion, rejected captures blocked, failed conversions preserve approved state).
    - Tauri IPC commands `update_sync_inbox_item` and `convert_capture_to_entity` integrated and exposed.
    - Complete React UI in `src/pages/InboxPage.tsx` with bridge watermark metrics, pending counters, multi-status filters, rich capture cards, detail modal with tag editing/notes, reject/approve actions, pre-filled conversion dialogs, and instant "Sync Now" trigger.
    - Full test suite: 74 Rust desktop tests (including 21 sync integration tests covering all 8 entity conversions and simulated rollback), 12 Cloudflare D1 tests, 40 Frontend vitest tests, and both typecheck commands passing cleanly.
  - **Stage D (Remote Cloudflare Infrastructure & Live Telegram Ingress):** COMPLETED, VERIFIED & ACCEPTED (2026-11-24). Live Telegram webhook updates verified, remote D1 deduplication confirmed, end-to-end pull and atomic conversion to Website entity verified, and production watermarks advanced cleanly.

### ADR 008: Bi-Directional Entity Synchronization & Conflict Resolution Protocol (Phase 7)
- **Status:** CONFIRMED (Approved in principle by Owner on 2026-11-24).
- **Context:** ADR 007 established a durable one-way capture ingress bridge from Telegram/external sources to the desktop Inbox. Phase 7 requires multi-device bi-directional replication of permanent library entities (Websites, Projects, Ideas, Games, Movies, Series, Anime, Books) and robust conflict resolution, while strictly adhering to local data sovereignty, offline-first operation, zero silent data loss, and the ₹0/month cloud budget.
- **Relationship to ADR 007 (Amendment & Extension):**
  - **Does Not Supersede ADR 007:** ADR 008 amends and extends ADR 007. The Phase 6 capture ingress pipeline is completely preserved and frozen.
  - **Capture Ingress vs Replicated Entity Channel Separation:** Raw captures (Telegram, mobile shortcuts) remain strictly isolated in D1 `captures` and desktop `sync_inbox` in `pending_review` status. They are *never* replicated as entities across devices until the owner explicitly approves and converts them into library entities. Replicated entity synchronization operates through distinct, isolated D1 tables (`entity_states`, `entity_mutations`, `device_cursors`) and desktop tables (`sync_outbox`, `entity_sync_state`, `sync_conflicts`).
  - **Unchanged Responsibilities:** Cloudflare Workers edge authentication (`SYNC_BEARER_TOKEN`), Telegram numeric owner allowlist (`403 Forbidden` on mismatch), desktop OS-level cross-process locking (`flock` on `sync.lock`), and local SQLite durability (`PRAGMA synchronous = FULL` in WAL mode) remain foundational and untouched.
  - **Cloudflare D1 Gained Responsibilities:** D1 gains an append-only entity mutation log (`entity_mutations`) with monotonic server-assigned sequencing (`mutation_seq`), a current-state cache (`entity_states`) with optimistic concurrency checks (`base_version`), and per-device pull tracking (`device_cursors`).
  - **Backward Compatibility:** `GET /api/v1/sync/pull` preserves full Phase 6 compatibility when queried without `mutations_after`. `POST /api/v1/sync/confirm` similarly retains compatibility with capture watermarks while supporting dual confirmation for entity mutations.
- **Decision:**
  1. **Local SQLite Authority & Offline-First:** Local SQLite remains the permanent, authoritative source of truth. All domain reads and writes function 100% offline. The cloud D1 database is an ephemeral synchronization bridge; if destroyed, the desktop can fully rebuild remote state from local SQLite.
  2. **Auxiliary Metadata Schema (`entity_sync_state`):** To avoid destructive schema modifications across all 8 existing domain tables, replication metadata is stored in an auxiliary table `entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, last_synced_at, is_deleted)`.
  3. **Atomic Local Outbox (`sync_outbox`):** Every domain creation, update, or deletion commits its domain row, increments its version in `entity_sync_state`, and writes a pending mutation to `sync_outbox` within a single atomic `BEGIN IMMEDIATE` transaction. Offline edits queue safely on disk across reboots.
  4. **Optimistic Concurrency & No Silent Last-Write-Wins (LWW):** Full entity snapshots are used for deterministic synchronization, but **never** as unconditional Last-Write-Wins overrides. Pushes (`POST /api/v1/sync/push`) submit `base_version` and `mutation_id`. If `base_version < server.current_version` and content hashes differ, D1 rejects the mutation with `409 Conflict` and returns the remote snapshot.
  5. **Conflict Preservation & Triage UI:** Conflicting mutations are never discarded. The local engine persists both local and remote snapshots into `sync_conflicts` with key-by-key field differences. A dedicated "Conflicts" tab inside the existing Inbox surfaces visual side-by-side diffs allowing the owner to Keep Local, Accept Remote, or perform an interactive Field-by-Field Merge.
  6. **Anti-Resurrection Tombstones:** Entity deletions write tombstones locally to `deletion_tombstones` and replicate `is_deleted = 1` mutations. D1 retains tombstone records indefinitely (or minimum 90 days), rejecting updates from stale offline devices with `409 Conflict (entity_deleted)` to prevent zombie resurrection.
  7. **Strict ₹0/Month Budget:** Operations run strictly within Cloudflare Free Tier quotas. Batched sync cycles (every 15 min or on manual trigger) generate <200 requests/day (<0.2% of daily quota) and utilize <25 MB of D1 storage (<0.5% of 5 GB). Quota exhaustion (HTTP 429/507) defers sync safely without dropping local outbox items.
  8. **Infrastructure Scope Boundary:** All replication routes reside exclusively on the dedicated `personal-hub-api` Worker and `personal-hub-db` D1 database. The owner's separate portfolio Worker `dineshdibbada` is strictly out of scope.

### ADR 009: OpenRouter Free Cloud AI Routing & Inbox Auto-Save Policy
- **Status:** CONFIRMED (Approved by Owner on 2026-12-08).
- **Context:** Tiny local models (`qwen3.5:0.8b`) lack broad pop-culture/catalog knowledge needed to reliably classify movie, book, series, anime, and game titles by name. The owner confirmed that apart from **Projects** (local repos, source code, private project notes), all other personal library items are non-sensitive and can be sent to free cloud AI.
- **Decision:**
  1. **Scope Split:** All **non-project** items (movies, books, series, anime, games, websites, ideas, general inbox captures) may be routed automatically to **OpenRouter (`:free` models)** at ₹0/month. **Projects** and repository analysis remain strictly local unless the owner grants explicit consent.
  2. **Credential Storage:** The OpenRouter API key is stored exclusively in the OS Keyring (`ksecretd`), never in plaintext SQLite, frontend code, logs, or git.
  3. **Confidence-Based Auto-Save:** When classifying an Inbox capture, high-confidence non-project results are auto-approved and auto-saved into the target library table (logged in History). Ambiguous or low-confidence results (e.g., titles that could be either a book or a movie) remain in Inbox with AI suggestions so the owner can confirm with one click.
  4. **Zero-Cost & Offline Safety:** Only `:free` models are permitted; rate limits, quota exhaustion, or offline state fall back gracefully to local rules/Ollama and leave unsure items in Inbox.

## Proposed technical decisions

-   Rust owns privileged operations and durable local writes.
-   Versioned domain commands and repository/service layers.
-   Operation outbox/inbox sync with idempotency and tombstones.
-   Append-only audit events for approvals and AI actions.
-   Typed provider adapters.
-   Explicit folder allowlist for local repository scanning.
-   DB-backed durable job records if free cloud infrastructure permits.

## Open research

Cloud host/region; persistent DB and queue; auth/token lifecycle; sync
interval; Telegram setup; Ollama models/hardware fit; cloud AI
quota/privacy terms; metadata providers; GitHub auth scopes; backup
destination/encryption; exact schemas and audit retention.

Any change to confirmed choices requires owner approval. Research OPEN
items and record evidence, cost, limits and failure modes.
