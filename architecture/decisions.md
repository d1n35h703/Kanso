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
-   Cloud AI requires consent for private notes/projects/files.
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
