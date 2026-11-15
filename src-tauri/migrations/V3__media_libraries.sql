-- V3__media_libraries.sql
-- Personal Desktop Hub: Media Libraries (Games, Movies, Series, Anime, Books) and Shared Collections

-- ============================================================================
-- 1. Shared Collections & Cross-Media Curations
-- ============================================================================

CREATE TABLE IF NOT EXISTS collections (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    icon TEXT,
    color TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE IF NOT EXISTS collection_items (
    id TEXT PRIMARY KEY NOT NULL,
    collection_id TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL CHECK(entity_type IN ('game', 'movie', 'series', 'anime', 'book', 'website')),
    entity_id TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    added_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    UNIQUE(collection_id, entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_collection_items_lookup ON collection_items(collection_id, sort_order);
CREATE INDEX IF NOT EXISTS idx_collection_items_entity ON collection_items(entity_type, entity_id);

-- Tombstone trigger for collection membership deletion (Sync compatibility with Phase 6)
CREATE TRIGGER IF NOT EXISTS trg_collection_items_tombstone
AFTER DELETE ON collection_items
BEGIN
    INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at)
    VALUES (lower(hex(randomblob(16))), OLD.id, 'collection_item', datetime('now', 'utc'));
END;

-- ============================================================================
-- 2. Platforms Dictionary (Games)
-- ============================================================================

CREATE TABLE IF NOT EXISTS platforms (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    slug TEXT NOT NULL UNIQUE,
    icon TEXT
);

INSERT OR IGNORE INTO platforms (id, name, slug, icon) VALUES
    ('plat_pc', 'PC / Windows', 'pc', 'monitor'),
    ('plat_steam_deck', 'Steam Deck', 'steam-deck', 'gamepad-2'),
    ('plat_ps5', 'PlayStation 5', 'ps5', 'gamepad'),
    ('plat_ps4', 'PlayStation 4', 'ps4', 'gamepad'),
    ('plat_switch', 'Nintendo Switch', 'switch', 'gamepad-2'),
    ('plat_xbox', 'Xbox Series X/S', 'xbox', 'gamepad'),
    ('plat_retro', 'Retro / Emulation', 'retro', 'joystick');

-- ============================================================================
-- 3. Games Domain
-- ============================================================================

CREATE TABLE IF NOT EXISTS games (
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

CREATE INDEX IF NOT EXISTS idx_games_status ON games(status);
CREATE INDEX IF NOT EXISTS idx_games_is_favorite ON games(is_favorite);
CREATE INDEX IF NOT EXISTS idx_games_updated_at ON games(updated_at DESC);

CREATE TABLE IF NOT EXISTS game_platforms (
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    platform_id TEXT NOT NULL REFERENCES platforms(id) ON DELETE CASCADE,
    PRIMARY KEY(game_id, platform_id)
);

CREATE TABLE IF NOT EXISTS game_tags (
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(game_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_game_tags_game ON game_tags(game_id);
CREATE INDEX IF NOT EXISTS idx_game_tags_tag ON game_tags(tag_id);

CREATE TRIGGER IF NOT EXISTS trg_clean_game_collections
AFTER DELETE ON games
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'game' AND entity_id = OLD.id;
END;

-- ============================================================================
-- 4. Movies Domain
-- ============================================================================

CREATE TABLE IF NOT EXISTS movies (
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

CREATE INDEX IF NOT EXISTS idx_movies_status ON movies(status);
CREATE INDEX IF NOT EXISTS idx_movies_is_favorite ON movies(is_favorite);
CREATE INDEX IF NOT EXISTS idx_movies_updated_at ON movies(updated_at DESC);

-- Enforce strict uniqueness of Top 10 rankings per category
CREATE UNIQUE INDEX IF NOT EXISTS idx_movies_top_ten ON movies(top_ten_category, top_ten_rank)
WHERE is_top_ten = 1 AND top_ten_rank IS NOT NULL;

CREATE TABLE IF NOT EXISTS movie_tags (
    movie_id TEXT NOT NULL REFERENCES movies(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(movie_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_movie_tags_movie ON movie_tags(movie_id);
CREATE INDEX IF NOT EXISTS idx_movie_tags_tag ON movie_tags(tag_id);

CREATE TRIGGER IF NOT EXISTS trg_clean_movie_collections
AFTER DELETE ON movies
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'movie' AND entity_id = OLD.id;
END;

-- ============================================================================
-- 5. Series Domain
-- ============================================================================

CREATE TABLE IF NOT EXISTS series (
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

CREATE INDEX IF NOT EXISTS idx_series_status ON series(status);
CREATE INDEX IF NOT EXISTS idx_series_is_favorite ON series(is_favorite);
CREATE INDEX IF NOT EXISTS idx_series_updated_at ON series(updated_at DESC);

CREATE TABLE IF NOT EXISTS series_seasons (
    id TEXT PRIMARY KEY NOT NULL,
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    season_number INTEGER NOT NULL CHECK(season_number >= 0),
    title TEXT,
    episode_count INTEGER NOT NULL DEFAULT 0 CHECK(episode_count >= 0),
    UNIQUE(series_id, season_number)
);

CREATE TABLE IF NOT EXISTS series_episodes (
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

CREATE INDEX IF NOT EXISTS idx_series_episodes_series ON series_episodes(series_id);
CREATE INDEX IF NOT EXISTS idx_series_episodes_season ON series_episodes(season_id);

CREATE TABLE IF NOT EXISTS series_tags (
    series_id TEXT NOT NULL REFERENCES series(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(series_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_series_tags_series ON series_tags(series_id);
CREATE INDEX IF NOT EXISTS idx_series_tags_tag ON series_tags(tag_id);

-- Series progress synchronization triggers
CREATE TRIGGER IF NOT EXISTS trg_series_episodes_insert
AFTER INSERT ON series_episodes
BEGIN
    UPDATE series
    SET total_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = NEW.series_id),
        watched_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = NEW.series_id AND is_watched = 1),
        updated_at = datetime('now', 'utc')
    WHERE id = NEW.series_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_series_episodes_update
AFTER UPDATE OF is_watched ON series_episodes
BEGIN
    UPDATE series
    SET watched_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = NEW.series_id AND is_watched = 1),
        updated_at = datetime('now', 'utc')
    WHERE id = NEW.series_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_series_episodes_delete
AFTER DELETE ON series_episodes
BEGIN
    UPDATE series
    SET total_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = OLD.series_id),
        watched_episodes = (SELECT COUNT(*) FROM series_episodes WHERE series_id = OLD.series_id AND is_watched = 1),
        updated_at = datetime('now', 'utc')
    WHERE id = OLD.series_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_clean_series_collections
AFTER DELETE ON series
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'series' AND entity_id = OLD.id;
END;

-- ============================================================================
-- 6. Anime Domain
-- ============================================================================

CREATE TABLE IF NOT EXISTS anime (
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
    episodes_total INTEGER CHECK(episodes_total IS NULL OR episodes_total >= 1),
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

CREATE INDEX IF NOT EXISTS idx_anime_status ON anime(status);
CREATE INDEX IF NOT EXISTS idx_anime_is_favorite ON anime(is_favorite);
CREATE INDEX IF NOT EXISTS idx_anime_updated_at ON anime(updated_at DESC);

CREATE TABLE IF NOT EXISTS anime_tags (
    anime_id TEXT NOT NULL REFERENCES anime(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(anime_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_anime_tags_anime ON anime_tags(anime_id);
CREATE INDEX IF NOT EXISTS idx_anime_tags_tag ON anime_tags(tag_id);

CREATE TRIGGER IF NOT EXISTS trg_clean_anime_collections
AFTER DELETE ON anime
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'anime' AND entity_id = OLD.id;
END;

-- ============================================================================
-- 7. Books Domain
-- ============================================================================

CREATE TABLE IF NOT EXISTS books (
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
    page_count INTEGER CHECK(page_count IS NULL OR page_count >= 1),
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

CREATE INDEX IF NOT EXISTS idx_books_status ON books(status);
CREATE INDEX IF NOT EXISTS idx_books_is_favorite ON books(is_favorite);
CREATE INDEX IF NOT EXISTS idx_books_updated_at ON books(updated_at DESC);

CREATE TABLE IF NOT EXISTS book_tags (
    book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(book_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_book_tags_book ON book_tags(book_id);
CREATE INDEX IF NOT EXISTS idx_book_tags_tag ON book_tags(tag_id);

CREATE TRIGGER IF NOT EXISTS trg_clean_book_collections
AFTER DELETE ON books
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'book' AND entity_id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_clean_website_collections
AFTER DELETE ON websites
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'website' AND entity_id = OLD.id;
END;
