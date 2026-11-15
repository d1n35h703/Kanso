# Phase 4 Implementation Plan — Media Libraries: Games, Movies, Series, Anime, Books

**Document ID:** PHASE-4-PLAN  
**Status:** DRAFT (Awaiting Owner Review)  
**Date:** 2026-11-15  
**Target Platform:** Arch Linux (x86_64, Linux 7.2.14) / KDE Plasma / Wayland  
**Repository State Baseline:** Phase 3 completed, verified, and committed (`0b7827b`)  

---

## 1. Executive Overview & Scope

Phase 4 expands **Personal Desktop Hub** from its foundational catalog (Websites vertical slice) into a comprehensive, local-first entertainment command center encompassing five distinct media libraries:

1. **Games** (Backlog management, platforms, completion %, play hours, notes)
2. **Movies** (Watch status, director, runtime, cast, personal ratings, Top 10 lists)
3. **Series** (Seasons, episodes, watch tracking, air status)
4. **Anime** (Episode increments, studio, season/year format, romaji/english titles)
5. **Books** (Reading progress, current page, author, publisher, ISBN)

### Strict Invariants & Non-Goals for Phase 4
- **Local-First & ₹0 Cloud Cost:** 100% of data and library operations reside locally in SQLite (`~/.local/data/com.personaldesktophub.app/personal-desktop-hub.db`). No paid APIs, subscription keys, or overage charges.
- **Optional Metadata:** External metadata enrichment must be strictly optional and on-demand. Every module must provide complete manual-entry capabilities with zero network connectivity.
- **Deferred Scopes:** Cloud synchronization (Phase 6), Telegram capture bot (Phase 5), Steam/PSN/Trakt/Goodreads automated account scrapers, and AI assistant actions (Phase 7) remain deferred to their dedicated phases.
- **Architectural Rule:** No generic "polymorphic blob" table. Separate domain models maintain strong SQLite schemas, typed Rust queries, and domain-tailored UI presentation while sharing lifecycle, tagging, and tombstone deletion semantics.

---

## 2. Phase 3 End-to-End Verification Baseline

Before planning Phase 4, Phase 3 was subjected to a rigorous end-to-end regression and persistence test covering the entire vertical slice lifecycle:

1. **Website Insertion:** Created custom categories, tags, and website bookmark records via Rust DbManager and validated via SQLite CLI.
2. **Duplicate Prevention:** Canonical URL normalization stripped trailing root slashes and standard ports; duplicate insertions rejected with `AppError::DuplicateUrl`.
3. **Edit Persistence:** Updated titles, descriptions, notes, and tags; verified updated records persisted in SQLite across distinct database handles.
4. **Deletion & Sync Tombstones:** Hard removal from `websites` and `website_tags` (via `ON DELETE CASCADE`) transactionally recorded an entry in `deletion_tombstones (entity_type = 'website')`.
5. **Application Restart Integrity:** Closed database handles, simulated process termination, and reopened SQLite file; verified all records, tombstones, and categories survived intact.
6. **Automated Verification:** Added `src-tauri/tests/phase3_e2e_verification.rs` (passed) and extended `src/__tests__/Websites.test.tsx` (10 passed tests).

---

## 3. Architecture & Domain-Specific Data Models

### 3.1 Shared Architectural Conventions
All media modules inherit the core catalog architecture established in Phase 3:
- **Identifier:** Client-generated UUID v4 string (`TEXT PRIMARY KEY`).
- **Timestamps:** UTC ISO-8601 strings (`created_at`, `updated_at`).
- **Personal Rating:** `INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10))`.
- **Favorites:** `is_favorite INTEGER NOT NULL DEFAULT 0`.
- **Personal Notes:** `notes TEXT` (markdown or plaintext).
- **Deletion:** Deletion writes a tombstone to `deletion_tombstones (entity_type, entity_id, deleted_at)`.
- **Collections:** Reusable curation lists across media items.
- **Artwork Representation:** Explicit separation across all media tables:
  - `remote_artwork_url TEXT`: remote CDN/provider image URL.
  - `local_artwork_path TEXT`: cached file relative path inside `$XDG_DATA_HOME/com.personaldesktophub.app/artwork/`.
  - `artwork_provider TEXT NOT NULL DEFAULT 'manual'`: provider identifier (`'manual'`, `'tmdb'`, `'anilist'`, `'openlibrary'`, `'igdb'`).

### 3.2 Collections Relational Schema & Polymorphic Integrity
```sql
CREATE TABLE collections (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    icon TEXT,
    color TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE collection_items (
    id TEXT PRIMARY KEY NOT NULL,
    collection_id TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL CHECK(entity_type IN ('game', 'movie', 'series', 'anime', 'book', 'website')),
    entity_id TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    added_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    UNIQUE(collection_id, entity_type, entity_id)
);
CREATE INDEX idx_collection_items_lookup ON collection_items(collection_id, sort_order);
CREATE INDEX idx_collection_items_entity ON collection_items(entity_type, entity_id);

-- Defense-in-depth cleanup triggers for entity deletions:
CREATE TRIGGER trg_clean_game_collections AFTER DELETE ON games
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'game' AND entity_id = OLD.id;
END;
CREATE TRIGGER trg_clean_movie_collections AFTER DELETE ON movies
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'movie' AND entity_id = OLD.id;
END;
CREATE TRIGGER trg_clean_series_collections AFTER DELETE ON series
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'series' AND entity_id = OLD.id;
END;
CREATE TRIGGER trg_clean_anime_collections AFTER DELETE ON anime
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'anime' AND entity_id = OLD.id;
END;
CREATE TRIGGER trg_clean_book_collections AFTER DELETE ON books
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'book' AND entity_id = OLD.id;
END;
CREATE TRIGGER trg_clean_website_collections AFTER DELETE ON websites
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'website' AND entity_id = OLD.id;
END;
```

#### Rust Collection Referential Boundary
Because SQLite cannot natively enforce polymorphic foreign keys, the Rust repository strictly enforces:
1. `entity_type` validation against allowlist `["game", "movie", "series", "anime", "book", "website"]`.
2. Transactional check ensuring `entity_id` exists in the corresponding domain table prior to insertion.
3. Transactional cleanup during deletion operations in Rust repositories, backed by the SQLite triggers above.

### 3.3 Games Relational Model
- **Statuses:** `Backlog`, `Playing`, `Completed`, `Dropped`, `On Hold`
```sql
CREATE TABLE games (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    remote_artwork_url TEXT,
    local_artwork_path TEXT,
    artwork_provider TEXT NOT NULL DEFAULT 'manual',
    developer TEXT,
    publisher TEXT,
    release_year INTEGER,
    status TEXT NOT NULL DEFAULT 'Backlog' CHECK(status IN ('Backlog', 'Playing', 'Completed', 'Dropped', 'On Hold')),
    completion_percentage REAL NOT NULL DEFAULT 0.0 CHECK(completion_percentage >= 0.0 AND completion_percentage <= 100.0),
    hours_played REAL NOT NULL DEFAULT 0.0 CHECK(hours_played >= 0.0),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE platforms (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    slug TEXT NOT NULL UNIQUE,
    icon TEXT
);

CREATE TABLE game_platforms (
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform_id TEXT NOT NULL REFERENCES platforms(id) ON DELETE CASCADE,
    PRIMARY KEY(game_id, platform_id)
);

CREATE TABLE game_tags (
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(game_id, tag_id)
);
```

### 3.4 Movies Relational Model & Top 10 Integrity
- **Statuses:** `Plan to Watch`, `Watching`, `Watched`
```sql
CREATE TABLE movies (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    remote_artwork_url TEXT,
    local_artwork_path TEXT,
    remote_backdrop_url TEXT,
    local_backdrop_path TEXT,
    artwork_provider TEXT NOT NULL DEFAULT 'manual',
    director TEXT,
    release_year INTEGER,
    runtime_minutes INTEGER CHECK(runtime_minutes IS NULL OR runtime_minutes >= 0),
    genres TEXT,
    cast_summary TEXT,
    status TEXT NOT NULL DEFAULT 'Plan to Watch' CHECK(status IN ('Plan to Watch', 'Watching', 'Watched')),
    watched_date TEXT,
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    is_top_ten INTEGER NOT NULL DEFAULT 0,
    top_ten_category TEXT NOT NULL DEFAULT 'global' CHECK(top_ten_category IN ('global', 'action', 'scifi', 'drama', 'horror', 'animation')),
    top_ten_rank INTEGER CHECK(top_ten_rank IS NULL OR (top_ten_rank >= 1 AND top_ten_rank <= 10)),
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

-- Enforce strict uniqueness of Top 10 rankings per category at the database engine level
CREATE UNIQUE INDEX idx_movies_top_ten ON movies(top_ten_category, top_ten_rank)
WHERE is_top_ten = 1 AND top_ten_rank IS NOT NULL;

CREATE TABLE movie_tags (
    movie_id TEXT NOT NULL REFERENCES movies(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(movie_id, tag_id)
);
```

### 3.5 Series Relational Model & Progress Source of Truth
- **Statuses:** `Plan to Watch`, `Watching`, `Completed`, `Dropped`, `On Hold`
```sql
CREATE TABLE series (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    remote_artwork_url TEXT,
    local_artwork_path TEXT,
    remote_backdrop_url TEXT,
    local_backdrop_path TEXT,
    artwork_provider TEXT NOT NULL DEFAULT 'manual',
    network TEXT,
    start_year INTEGER,
    end_year INTEGER,
    genres TEXT,
    status TEXT NOT NULL DEFAULT 'Plan to Watch' CHECK(status IN ('Plan to Watch', 'Watching', 'Completed', 'Dropped', 'On Hold')),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    total_seasons INTEGER NOT NULL DEFAULT 1 CHECK(total_seasons >= 1),
    total_episodes INTEGER NOT NULL DEFAULT 0 CHECK(total_episodes >= 0),
    watched_episodes INTEGER NOT NULL DEFAULT 0 CHECK(watched_episodes >= 0),
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    CHECK(watched_episodes <= total_episodes)
);

CREATE TABLE series_seasons (
    id TEXT PRIMARY KEY NOT NULL,
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    season_number INTEGER NOT NULL CHECK(season_number >= 0),
    title TEXT,
    episode_count INTEGER NOT NULL DEFAULT 0 CHECK(episode_count >= 0),
    UNIQUE(series_id, season_number)
);

CREATE TABLE series_episodes (
    id TEXT PRIMARY KEY NOT NULL,
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    season_id TEXT NOT NULL REFERENCES series_seasons(id) ON DELETE CASCADE,
    episode_number INTEGER NOT NULL CHECK(episode_number >= 1),
    title TEXT,
    air_date TEXT,
    is_watched INTEGER NOT NULL DEFAULT 0,
    watched_at TEXT,
    UNIQUE(season_id, episode_number)
);

CREATE TABLE series_tags (
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(series_id, tag_id)
);

-- Triggers ensuring series cached counters NEVER silently diverge from series_episodes:
CREATE TRIGGER trg_series_episodes_insert AFTER INSERT ON series_episodes
BEGIN
    UPDATE series
    SET total_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = NEW.series_id),
        watched_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = NEW.series_id AND is_watched = 1),
        updated_at = datetime('now', 'utc')
    WHERE id = NEW.series_id;
END;

CREATE TRIGGER trg_series_episodes_update AFTER UPDATE OF is_watched ON series_episodes
BEGIN
    UPDATE series
    SET watched_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = NEW.series_id AND is_watched = 1),
        updated_at = datetime('now', 'utc')
    WHERE id = NEW.series_id;
END;

CREATE TRIGGER trg_series_episodes_delete AFTER DELETE ON series_episodes
BEGIN
    UPDATE series
    SET total_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = OLD.series_id),
        watched_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = OLD.series_id AND is_watched = 1),
        updated_at = datetime('now', 'utc')
    WHERE id = OLD.series_id;
END;
```

### 3.6 Anime Relational Model & Progress Constraints
- **Statuses:** `Plan to Watch`, `Watching`, `Completed`, `Dropped`, `On Hold`
```sql
CREATE TABLE anime (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    romaji_title TEXT,
    english_title TEXT,
    native_title TEXT,
    remote_artwork_url TEXT,
    local_artwork_path TEXT,
    artwork_provider TEXT NOT NULL DEFAULT 'manual',
    studio TEXT,
    format TEXT DEFAULT 'TV' CHECK(format IN ('TV', 'Movie', 'OVA', 'ONA', 'Special')),
    season TEXT CHECK(season IN ('Winter', 'Spring', 'Summer', 'Fall')),
    release_year INTEGER,
    episodes_total INTEGER CHECK(episodes_total IS NULL OR episodes_total >= 1), -- NULL for ongoing/unknown, NEVER 0
    episodes_watched INTEGER NOT NULL DEFAULT 0 CHECK(episodes_watched >= 0),
    status TEXT NOT NULL DEFAULT 'Plan to Watch' CHECK(status IN ('Plan to Watch', 'Watching', 'Completed', 'Dropped', 'On Hold')),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    genres TEXT,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    CHECK(episodes_total IS NULL OR episodes_watched <= episodes_total)
);

CREATE TABLE anime_tags (
    anime_id TEXT NOT NULL REFERENCES anime(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(anime_id, tag_id)
);
```

### 3.7 Books Relational Model & Progress Constraints
- **Statuses:** `Want to Read`, `Reading`, `Read`, `On Hold`, `Dropped`
```sql
CREATE TABLE books (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,
    authors TEXT NOT NULL,
    publisher TEXT,
    publication_year INTEGER,
    isbn10 TEXT,
    isbn13 TEXT,
    remote_artwork_url TEXT,
    local_artwork_path TEXT,
    artwork_provider TEXT NOT NULL DEFAULT 'manual',
    page_count INTEGER CHECK(page_count IS NULL OR page_count >= 1), -- NULL for unknown/unmeasured, NEVER 0
    current_page INTEGER NOT NULL DEFAULT 0 CHECK(current_page >= 0),
    status TEXT NOT NULL DEFAULT 'Want to Read' CHECK(status IN ('Want to Read', 'Reading', 'Read', 'On Hold', 'Dropped')),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    started_at TEXT,
    finished_at TEXT,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    CHECK(page_count IS NULL OR current_page <= page_count)
);

CREATE TABLE book_tags (
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(book_id, tag_id)
);
```

---

## 4. Metadata Provider Evaluation & Credential Security Strategy

### 4.1 Service Comparison

| Media Domain | Primary Candidate | Authentication | Free-Tier Limits | Privacy & Security | Offline / Manual Fallback |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Anime** | **AniList GraphQL** (`graphql.anilist.co`) | **Zero Auth Needed** (public query) | 90 requests / minute | Direct HTTPS POST, no user token transmitted | 100% manual entry supported; offline editing primary |
| **Books** | **Open Library** (`openlibrary.org`) | **Zero Auth Needed** (REST search/ISBN) | ~100 requests / minute | Open public community API; zero tracking | 100% manual entry; client-side ISBN-10/13 validator |
| **Movies & Series** | **TMDB** (The Movie Database) | User-supplied API Key (v3) | Free personal use (~40 req/sec) | Stored exclusively in OS Keyring; never in SQLite or frontend | 100% manual entry; basic heuristic parser from title/year |
| **Games** | **IGDB** (Twitch API) | Twitch Client ID + Secret | Free (4 req/sec limit) | Stored exclusively in OS Keyring; never in SQLite or frontend | 100% manual entry; built-in platform dictionary & presets |

### 4.2 Credential Security Architecture (ADR 004)
Sensitive API tokens (such as personal TMDB API keys or Twitch/IGDB client secrets) must **never** be stored as plaintext SQLite values, exposed in React application state, included in log outputs, or packaged in exported diagnostics.

- **Storage Engine:** Linux FreeDesktop Secret Service API (`org.freedesktop.secrets`) via the Rust `keyring` crate. On Arch Linux + KDE Plasma Wayland, this interfaces directly with **KWallet** (or GNOME Keyring daemon).
- **Service Namespace:** `com.personaldesktophub.app`
- **Tauri Boundary Invariant:**
  - Frontend IPC commands only receive masked existence booleans (e.g. `{ has_tmdb_key: true, has_igdb_credentials: false }`).
  - Raw credentials are read directly by backend provider services in Rust memory immediately before executing outbound HTTPS requests, and are zeroized afterward.
  - Zero API tokens ever cross the Tauri IPC bridge into browser memory.

### 4.3 Metadata Provider Trait Architecture
```rust
#[async_trait]
pub trait MediaMetadataProvider<TInput, TOutput>: Send + Sync {
    async fn search(&self, query: &str) -> Result<Vec<TOutput>, AppError>;
    async fn get_details(&self, external_id: &str) -> Result<Option<TOutput>, AppError>;
}
```
- **Key Invariant:** No network calls occur without explicit user initiation ("Search Online" action).
- **Default State:** If no API key is configured (or if offline), the application functions cleanly with manual entry.
- **Fail-Safe:** Provider timeouts are capped at 5 seconds; network errors display non-blocking warning toasts and never crash or lock the SQLite database.

---

## 5. User Experience & Domain-Tailored UI

All five media modules will inherit the dark cinematic foundations (`#101214` background, `#191D20` surfaces, `#D98B48` amber accents, Geist typography) while exhibiting distinct, domain-tailored controls:

```
+-----------------------------------------------------------------------------------------+
| Top Context Bar: [Search Titles, Tags, Creators...] [Status Tabs] [Favs] [Layout Toggle]|
+-----------------------------------------------------------------------------------------+
| Grid / List View:                                                                       |
|                                                                                         |
|  +--------------------+   +--------------------+   +--------------------+               |
|  | [Game Poster 3:4]  |   | [Movie Poster 2:3] |   | [Book Cover 1:1.5] |               |
|  | Elden Ring         |   | Oppenheimer        |   | Dune               |               |
|  | [Steam] [PS5]      |   | Christopher Nolan  |   | Frank Herbert      |               |
|  | [Playing] 74% Comp |   | [Watched] ★ 9/10   |   | [Reading] 42%      |               |
|  | 82.5 hrs played    |   | Top 10 Rank #3     |   | Page 298 / 712     |               |
|  +--------------------+   +--------------------+   +--------------------+               |
|                                                                                         |
|  +--------------------+   +--------------------+                                        |
|  | [Anime Poster]     |   | [Series Poster]    |                                        |
|  | Frieren: Beyond... |   | Severance          |                                        |
|  | Madhouse • TV 28ep |   | Apple TV+ • S2 E4  |                                        |
|  | [Watching] Ep 18   |   | [Watching] 13/20   |                                        |
|  | [+1 Ep Quick Btn]  |   | [Mark Next Ep Btn] |                                        |
|  +--------------------+   +--------------------+                                        |
+-----------------------------------------------------------------------------------------+
```

### Domain-Specific Differentiators:
1. **Games View:**
   - Platform pill selector (PC, PlayStation, Xbox, Nintendo, Retro).
   - Backlog priority badge and hours played counter.
   - Interactive completion percentage slider in edit modal (`0.0%` to `100.0%`).
2. **Movies View:**
   - Standard 2:3 cinematic poster aspect ratio with artwork fallback.
   - Director and cast summary chips.
   - Top 10 category rank pill (enforcing unique ranks per category).
   - Watched date recorder.
3. **Series View:**
   - Season and episode progress tracker (`S2 E4 / 10 eps`).
   - Accordion view of seasons and episode checklists in detail modal.
   - One-click "Mark Next Episode Watched" quick-action updating series totals transactionally.
4. **Anime View:**
   - Dual romaji and English title presentation.
   - Season release badge (e.g. `Fall 2023`, `TV 28 eps`, or `TV • Ongoing`).
   - Quick `+1 Episode` increment button directly on card for rapid daily logging.
5. **Books View:**
   - Author byline with prominent reading progress bar (`Page 180 of 420 • 43%`, or `Page 180 • Ongoing`).
   - Reading status segmented control (`Want to Read`, `Reading`, `Read`).
   - ISBN-10 / ISBN-13 display and copy button.

---

## 6. Implementation Sequence & Dependency Graph

To minimize architectural rework and maximize component reuse, Phase 4 will be implemented in five sequential steps:

```mermaid
flowchart TD
    Step1["Step 1: Database Migration (V3__media_libraries.sql)<br/>Tables, constraints, partial unique index, series triggers, collection triggers"] --> Step2["Step 2: Rust Backend Repositories & Commands<br/>DbManager CRUD, strict collection validation boundary, keyring secret storage"]
    Step2 --> Step3["Step 3: Shared UI Primitives<br/>RatingStars, ProgressBar, MediaToolbar, CollectionModal"]
    Step3 --> Step4["Step 4: Vertical Slice Execution<br/>Books -> Games -> Movies -> Anime -> Series"]
    Step4 --> Step5["Step 5: Zero-Cost Metadata Enrichment<br/>AniList (Anime) & Open Library (Books)"]
    Step5 --> Step6["Step 6: End-to-End Verification & Documentation<br/>Wayland tests, Vitest, Phase 4 Report"]
```

### Detailed Sequence:
- **Phase 4.1 — Database Migration (`V3__media_libraries.sql`):**
  Create tables with strict progress constraints, `idx_movies_top_ten` partial unique index, series synchronization triggers, and collection cascading triggers. Seed platform dictionary (`PC`, `PlayStation 5`, `Nintendo Switch`, `Xbox Series X/S`, `Steam Deck`, `Retro`).
- **Phase 4.2 — Rust Backend, Credential Security & Commands:**
  - Integrate `keyring` crate for KWallet / Secret Service storage of optional provider keys.
  - Implement domain repositories under `src-tauri/src/db/`: `games.rs`, `movies.rs`, `series.rs`, `anime.rs`, `books.rs`, and `collections.rs`.
  - Implement strict collection boundary checking entity existence and type allowlist.
  - Expose typed Tauri commands under `src-tauri/src/commands/media.rs`.
- **Phase 4.3 — Shared Catalog Primitives:**
  Extract reusable UI components: `MediaToolbar.tsx`, `RatingStars.tsx`, `ProgressBar.tsx`, `StatusPill.tsx`, and `CollectionSelector.tsx`.
- **Phase 4.4 — Frontend Pages Implementation:**
  - Build `src/pages/BooksPage.tsx` (reading progress, page count bounds).
  - Build `src/pages/GamesPage.tsx` (platforms, completion %, backlog).
  - Build `src/pages/MoviesPage.tsx` (runtime, director, Top 10 category rank).
  - Build `src/pages/AnimePage.tsx` (romaji/english titles, +1 quick episode tracker).
  - Build `src/pages/SeriesPage.tsx` (seasons, episode checklists, live-synced counters).
- **Phase 4.5 — Metadata Providers (AniList & Open Library):**
  Implement keyless, zero-cost providers for Anime and Books first, ensuring full offline fallback and manual editing remain primary.
- **Phase 4.6 — Verification & Milestone Report:**
  Execute `cargo test`, `pnpm run typecheck`, `pnpm run test`, `pnpm run build`, and native Wayland launch tests.

---

## 7. Testing & Acceptance Criteria

### Automated Test Coverage
1. **Rust Integration Tests (`src-tauri/tests/media_test.rs`):**
   - CRUD lifecycle for each of the 5 media entities.
   - **Progress Constraints Verification (Negative Tests):**
     - Books: Rejection of negative page counts, negative current pages, and `current_page > page_count`. Verification that `page_count = NULL` represents unknown total without failing.
     - Anime: Rejection of negative episode counts and `episodes_watched > episodes_total`. Verification of `episodes_total = NULL` for ongoing anime.
     - Games: Rejection of `completion_percentage < 0.0` or `> 100.0`, and rejection of negative `hours_played`.
   - **Top 10 Uniqueness Verification:**
     - Attempting to insert two movies with the same `top_ten_rank` in the same `top_ten_category` must be rejected by SQLite partial unique index.
     - Moving or reordering ranks in Rust repository must execute transactionally.
   - **Series Progress Synchronization:**
     - Inserting, deleting, and updating `is_watched` on `series_episodes` must transactionally update `series.watched_episodes` and `series.total_episodes` via triggers.
   - **Collection Integrity (Negative Tests):**
     - Inserting an invalid `entity_type` (e.g. `'music'`, `'podcast'`) must fail with validation error.
     - Inserting a non-existent `entity_id` must fail with not-found error.
     - Deleting a domain entity must trigger cascading removal of associated `collection_items`.
   - **Credential Security:**
     - Verifying secret storage via mock or test keyring without writing secrets to SQLite.
2. **Frontend Vitest Suite (`src/__tests__/Media.test.tsx`):**
   - Rendering of library items across all 5 modules.
   - Search filtering by title, creator, and tags.
   - Status filtering (e.g. `Playing`, `Watching`, `Reading`).
   - Quick increment button (+1 episode for Anime).
   - Rating stars selection and favorite toggling.
   - Confirmation dialog before deletion.

### Module Acceptance Criteria
- [ ] **Games:** Can create, edit, filter by platform, update completion %, log hours, toggle favorites, and delete with tombstone. Rejects invalid completion % and negative hours.
- [ ] **Movies:** Can track watch status, record runtime and director, set Top 10 rank without duplicates, and rate 1-10.
- [ ] **Series:** Can track seasons, check off watched episodes, and display overall series watch percentage derived from episode records.
- [ ] **Anime:** Can track episode counts, execute quick +1 episode increments from catalog card, and display studio/format.
- [ ] **Books:** Can track reading progress (pages & percentage), display author/publisher/ISBN, and filter by reading status. Correctly handles unknown page counts.
- [ ] **Collections:** Can create named collections and assign items from any media module with strict referential validation.
- [ ] **Credential Security:** Sensitive API credentials never exist in SQLite, logs, or frontend state.
- [ ] **Offline Resilience:** All features operate 100% offline without network requests.

---

## 8. Security, Privacy, and Cost Analysis

- **Budget:** Strictly ₹0/month. No paid API tiers, trial credit dependencies, or cloud fallbacks.
- **Privacy:** All entertainment libraries, ratings, personal notes, and progress records remain on the user's local disk in SQLite.
- **Security Boundaries:**
  - Secrets stored exclusively in OS Keyring (KWallet / Secret Service API).
  - No shell execution from frontend.
  - Rust IPC commands validate all numeric bounds, string lengths, and entity allowlists.
  - Parameterized SQLite queries throughout.

---

## 9. Remaining Unresolved Decisions

1. **Local Image / Artwork Storage Caching (OPEN):**
   - *Status:* Remote artwork URLs (`remote_artwork_url`) and local paths (`local_artwork_path`) are formally decoupled in the schema. In Phase 4, the UI renders the local path if present, falling back to the remote URL or domain placeholder icon. An automated background caching pipeline in Rust remains deferred to a future performance phase.
2. **Episode-Level Notes (RESOLVED):**
   - *Status:* Keep episode records lightweight (`series_episodes (is_watched, watched_at)`); overall series notes remain available to prevent UI and database bloat.

---

## 10. Implementation Readiness Verdict

Phase 4 architecture and planning refinements are complete and fully documented. All constraints, referential validations, and security invariants are confirmed.

**SDLC Status:** Refinement complete. Ready for Owner Review and Final Authorization to begin Phase 4 implementation.
