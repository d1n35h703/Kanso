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
- **Personal Rating:** `INTEGER CHECK(rating >= 1 AND rating <= 10)` or `NULL`.
- **Favorites:** `is_favorite INTEGER NOT NULL DEFAULT 0`.
- **Personal Notes:** `notes TEXT` (markdown or plaintext).
- **Deletion:** Deletion writes a tombstone to `deletion_tombstones (entity_type, entity_id, deleted_at)`.
- **Collections:** Reusable curation lists across media items.

### 3.2 Collections Relational Schema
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
    entity_type TEXT NOT NULL, -- 'game', 'movie', 'series', 'anime', 'book', 'website'
    entity_id TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    added_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    UNIQUE(collection_id, entity_type, entity_id)
);
CREATE INDEX idx_collection_items_lookup ON collection_items(collection_id, sort_order);
CREATE INDEX idx_collection_items_entity ON collection_items(entity_type, entity_id);
```

### 3.3 Games Relational Model
- **Statuses:** `Backlog`, `Playing`, `Completed`, `Dropped`, `On Hold`
```sql
CREATE TABLE games (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    cover_image_url TEXT,
    developer TEXT,
    publisher TEXT,
    release_year INTEGER,
    status TEXT NOT NULL DEFAULT 'Backlog' CHECK(status IN ('Backlog', 'Playing', 'Completed', 'Dropped', 'On Hold')),
    completion_percentage REAL NOT NULL DEFAULT 0.0 CHECK(completion_percentage >= 0.0 AND completion_percentage <= 100.0),
    hours_played REAL NOT NULL DEFAULT 0.0,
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

### 3.4 Movies Relational Model
- **Statuses:** `Plan to Watch`, `Watching`, `Watched`
```sql
CREATE TABLE movies (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    poster_image_url TEXT,
    backdrop_image_url TEXT,
    director TEXT,
    release_year INTEGER,
    runtime_minutes INTEGER,
    genres TEXT, -- comma-separated or JSON array of strings
    cast_summary TEXT,
    status TEXT NOT NULL DEFAULT 'Plan to Watch' CHECK(status IN ('Plan to Watch', 'Watching', 'Watched')),
    watched_date TEXT,
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    is_top_ten INTEGER NOT NULL DEFAULT 0,
    top_ten_rank INTEGER CHECK(top_ten_rank IS NULL OR (top_ten_rank >= 1 AND top_ten_rank <= 10)),
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE movie_tags (
    movie_id TEXT NOT NULL REFERENCES movies(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(movie_id, tag_id)
);
```

### 3.5 Series Relational Model
- **Statuses:** `Plan to Watch`, `Watching`, `Completed`, `Dropped`, `On Hold`
```sql
CREATE TABLE series (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    poster_image_url TEXT,
    backdrop_image_url TEXT,
    network TEXT,
    start_year INTEGER,
    end_year INTEGER,
    genres TEXT,
    status TEXT NOT NULL DEFAULT 'Plan to Watch' CHECK(status IN ('Plan to Watch', 'Watching', 'Completed', 'Dropped', 'On Hold')),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    total_seasons INTEGER NOT NULL DEFAULT 1,
    total_episodes INTEGER NOT NULL DEFAULT 0,
    watched_episodes INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE series_seasons (
    id TEXT PRIMARY KEY NOT NULL,
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    season_number INTEGER NOT NULL,
    title TEXT,
    episode_count INTEGER NOT NULL DEFAULT 0,
    UNIQUE(series_id, season_number)
);

CREATE TABLE series_episodes (
    id TEXT PRIMARY KEY NOT NULL,
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    season_id TEXT NOT NULL REFERENCES series_seasons(id) ON DELETE CASCADE,
    episode_number INTEGER NOT NULL,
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
```

### 3.6 Anime Relational Model
- **Statuses:** `Plan to Watch`, `Watching`, `Completed`, `Dropped`, `On Hold`
```sql
CREATE TABLE anime (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    romaji_title TEXT,
    english_title TEXT,
    native_title TEXT,
    poster_image_url TEXT,
    studio TEXT,
    format TEXT DEFAULT 'TV' CHECK(format IN ('TV', 'Movie', 'OVA', 'ONA', 'Special')),
    season TEXT CHECK(season IN ('Winter', 'Spring', 'Summer', 'Fall')),
    release_year INTEGER,
    episodes_total INTEGER,
    episodes_watched INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'Plan to Watch' CHECK(status IN ('Plan to Watch', 'Watching', 'Completed', 'Dropped', 'On Hold')),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    genres TEXT,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE anime_tags (
    anime_id TEXT NOT NULL REFERENCES anime(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(anime_id, tag_id)
);
```

### 3.7 Books Relational Model
- **Statuses:** `Want to Read`, `Reading`, `Read`, `On Hold`, `Dropped`
```sql
CREATE TABLE books (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT,
    authors TEXT NOT NULL, -- comma-separated or formatted string
    publisher TEXT,
    publication_year INTEGER,
    isbn10 TEXT,
    isbn13 TEXT,
    cover_image_url TEXT,
    page_count INTEGER NOT NULL DEFAULT 0,
    current_page INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'Want to Read' CHECK(status IN ('Want to Read', 'Reading', 'Read', 'On Hold', 'Dropped')),
    rating INTEGER CHECK(rating IS NULL OR (rating >= 1 AND rating <= 10)),
    is_favorite INTEGER NOT NULL DEFAULT 0,
    started_at TEXT,
    finished_at TEXT,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE book_tags (
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(book_id, tag_id)
);
```

---

## 4. Metadata Provider Evaluation & Architectural Strategy

| Media Domain | Primary Candidate | Authentication | Free-Tier Limits | Privacy & Security | Offline / Manual Fallback |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Anime** | **AniList GraphQL** (`graphql.anilist.co`) | **Zero Auth Needed** (public query) | 90 requests / minute | Direct HTTPS POST, no user token transmitted | 100% manual entry supported; offline editing primary |
| **Books** | **Open Library** (`openlibrary.org`) | **Zero Auth Needed** (REST search/ISBN) | ~100 requests / minute | Open public community API; zero tracking | 100% manual entry; client-side ISBN-10/13 validator |
| **Movies & Series** | **TMDB** (The Movie Database) | User-supplied API Key (v3) | Free personal use (~40 req/sec) | Key stored securely in local SQLite/keychain; never sent to cloud | 100% manual entry; basic heuristic parser from title/year |
| **Games** | **IGDB** (Twitch API) | Twitch Client ID + Secret | Free (4 req/sec limit) | Requires OAuth grant; user keys stored locally in private config | 100% manual entry; built-in platform dictionary & presets |

### Metadata Provider Trait Architecture
```rust
#[async_trait]
pub trait MediaMetadataProvider<TInput, TOutput>: Send + Sync {
    async fn search(&self, query: &str) -> Result<Vec<TOutput>, AppError>;
    async fn get_details(&self, external_id: &str) -> Result<Option<TOutput>, AppError>;
}
```
- **Key Invariant:** No network calls occur without explicit user initiation ("Search Online" button).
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
   - Interactive completion percentage slider in edit modal.
2. **Movies View:**
   - Standard 2:3 cinematic poster aspect ratio.
   - Director and cast summary chips.
   - "Top 10" badge with 1-10 numerical ordering.
   - Watched date recorder.
3. **Series View:**
   - Season and episode progress tracker (`S2 E4 / 10 eps`).
   - Accordion view of seasons and episode checklists in detail modal.
   - One-click "Mark Next Episode Watched" quick-action on hover.
4. **Anime View:**
   - Dual romaji and English title presentation.
   - Season release badge (e.g. `Fall 2023`, `TV 28 eps`).
   - Quick `+1 Episode` increment button directly on card for rapid daily logging.
5. **Books View:**
   - Author byline with prominent reading progress bar (`Page 180 of 420 • 43%`).
   - Reading status segmented control (`Want to Read`, `Reading`, `Read`).
   - ISBN-10 / ISBN-13 display and copy button.

---

## 6. Implementation Sequence & Dependency Graph

To minimize architectural rework and maximize component reuse, Phase 4 will be implemented in five sequential steps:

```mermaid
flowchart TD
    Step1["Step 1: Database Migration (V3__media_libraries.sql)<br/>Tables: games, movies, series, anime, books, collections, tags"] --> Step2["Step 2: Rust Backend Repositories & Commands<br/>DbManager CRUD, foreign keys, tombstones, tests"]
    Step2 --> Step3["Step 3: Shared UI Primitives<br/>RatingStars, ProgressBar, MediaToolbar, CollectionModal"]
    Step3 --> Step4["Step 4: Vertical Slice Execution<br/>Books -> Games -> Movies -> Anime -> Series"]
    Step4 --> Step5["Step 5: Zero-Cost Metadata Enrichment<br/>AniList (Anime) & Open Library (Books)"]
    Step5 --> Step6["Step 6: End-to-End Verification & Documentation<br/>Wayland tests, Vitest, Phase 4 Report"]
```

### Detailed Sequence:
- **Phase 4.1 — Database Migration (`V3__media_libraries.sql`):**
  Create tables for `collections`, `collection_items`, `games`, `game_platforms`, `platforms`, `game_tags`, `movies`, `movie_tags`, `series`, `series_seasons`, `series_episodes`, `series_tags`, `anime`, `anime_tags`, `books`, `book_tags`. Seed platform dictionary (`PC`, `PlayStation 5`, `Nintendo Switch`, `Xbox Series X/S`, `Steam Deck`, `Retro`).
- **Phase 4.2 — Rust Backend & IPC Commands:**
  Implement domain repositories under `src-tauri/src/db/`: `games.rs`, `movies.rs`, `series.rs`, `anime.rs`, `books.rs`, and `collections.rs`. Expose typed Tauri commands under `src-tauri/src/commands/media.rs`. Add Rust integration tests for each entity.
- **Phase 4.3 — Shared Catalog Primitives:**
  Extract reusable UI components: `MediaToolbar.tsx`, `RatingStars.tsx`, `ProgressBar.tsx`, `StatusPill.tsx`, and `CollectionSelector.tsx`.
- **Phase 4.4 — Frontend Pages Implementation:**
  - Build `src/pages/BooksPage.tsx` (reading progress, page count).
  - Build `src/pages/GamesPage.tsx` (platforms, completion %, backlog).
  - Build `src/pages/MoviesPage.tsx` (runtime, director, Top 10).
  - Build `src/pages/AnimePage.tsx` (romaji/english titles, +1 quick episode tracker).
  - Build `src/pages/SeriesPage.tsx` (seasons, episode checklists).
- **Phase 4.5 — Metadata Providers (AniList & Open Library):**
  Implement keyless, zero-cost providers for Anime and Books first, ensuring full offline fallback and manual editing remain primary.
- **Phase 4.6 — Verification & Milestone Report:**
  Execute `cargo test`, `pnpm run typecheck`, `pnpm run test`, `pnpm run build`, and native Wayland launch tests.

---

## 7. Testing & Acceptance Criteria

### Automated Test Coverage
1. **Rust Integration Tests (`src-tauri/tests/media_test.rs`):**
   - CRUD lifecycle for each of the 5 media entities.
   - Episode progression and season cascade deletion for Series.
   - Reading progress page boundaries (`current_page <= page_count`) for Books.
   - Deletion tombstone generation (`entity_type IN ('game', 'movie', 'series', 'anime', 'book')`).
   - Collection item addition, reordering, and cascading deletion.
2. **Frontend Vitest Suite (`src/__tests__/Media.test.tsx`):**
   - Rendering of library items across all 5 modules.
   - Search filtering by title, creator, and tags.
   - Status filtering (e.g. `Playing`, `Watching`, `Reading`).
   - Quick increment button (+1 episode for Anime).
   - Rating stars selection and favorite toggling.
   - Confirmation dialog before deletion.

### Module Acceptance Criteria
- [ ] **Games:** Can create, edit, filter by platform, update completion %, log hours, toggle favorites, and delete with tombstone.
- [ ] **Movies:** Can track watch status, record runtime and director, set Top 10 rank, and rate 1-10.
- [ ] **Series:** Can track seasons, check off watched episodes, and display overall series watch percentage.
- [ ] **Anime:** Can track episode counts, execute quick +1 episode increments from catalog card, and display studio/format.
- [ ] **Books:** Can track reading progress (pages & percentage), display author/publisher/ISBN, and filter by reading status.
- [ ] **Collections:** Can create named collections and assign items from any media module.
- [ ] **Offline Resilience:** All features operate 100% offline without network requests.

---

## 8. Security, Privacy, and Cost Analysis

- **Budget:** Strictly ₹0/month. No paid API tiers or cloud fallbacks.
- **Privacy:** All entertainment libraries, ratings, personal notes, and progress records remain on the user's local disk in SQLite.
- **Security Boundaries:**
  - No shell execution from frontend.
  - Rust IPC commands validate all numeric bounds (e.g. `rating` between 1 and 10, `current_page <= page_count`, `completion_percentage` between 0.0 and 100.0).
  - Parameterized SQLite queries throughout.

---

## 9. Risks and Unresolved Decisions

1. **Local Image / Artwork Storage (OPEN):**
   - *Issue:* Remote image URLs (posters/covers) may rot or fail when offline.
   - *Proposal:* In Phase 4, store `cover_image_url` as string (supporting both HTTP URLs and local `asset://` paths). In a future optimization, provide an optional offline artwork caching pipeline in Rust.
2. **API Keys for TMDB / IGDB (OPEN):**
   - *Issue:* TMDB and IGDB require user-generated API keys.
   - *Proposal:* Keep TMDB and IGDB optional. Anime (AniList) and Books (Open Library) require zero keys and will be prioritized. A Settings panel can allow the user to optionally input personal TMDB/IGDB keys if desired.
3. **Episode-Level Notes (OPEN):**
   - *Decision:* Keep episode tracking lightweight in Phase 4 (`is_watched`, `watched_at`) to prevent database bloat; series-level notes remain available.

---

## 10. Implementation Readiness Verdict

Phase 4 planning is complete. The local-first catalog architecture, SQLite migrations, and component patterns are thoroughly designed and tested against the Phase 3 baseline.

**SDLC Status:** Ready for Owner Review and Approval before Phase 4 Implementation.
