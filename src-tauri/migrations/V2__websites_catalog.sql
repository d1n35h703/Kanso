-- Phase 3: Websites Catalog & Tagging Infrastructure

CREATE TABLE IF NOT EXISTS website_categories (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    icon TEXT,
    is_custom INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE IF NOT EXISTS websites (
    id TEXT PRIMARY KEY NOT NULL,
    raw_url TEXT NOT NULL,
    normalized_url TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    description TEXT,
    favicon_url TEXT,
    category_id TEXT REFERENCES website_categories(id) ON DELETE SET NULL,
    is_favorite INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE TABLE IF NOT EXISTS website_tags (
    website_id TEXT NOT NULL REFERENCES websites(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (website_id, tag_id)
);

CREATE TABLE IF NOT EXISTS deletion_tombstones (
    id TEXT PRIMARY KEY NOT NULL,
    entity_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    deleted_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

-- Seed default categories for websites
INSERT OR IGNORE INTO website_categories (id, name, icon, is_custom) VALUES
('cat_articles', 'Articles & Reading', 'newspaper', 0),
('cat_tools', 'Developer Tools', 'wrench', 0),
('cat_docs', 'Documentation', 'book', 0),
('cat_inspiration', 'Design & Inspiration', 'palette', 0),
('cat_media', 'Media & Entertainment', 'film', 0),
('cat_general', 'General Reference', 'globe', 0);

-- Indexes for fast query and filtering
CREATE INDEX IF NOT EXISTS idx_websites_normalized_url ON websites(normalized_url);
CREATE INDEX IF NOT EXISTS idx_websites_category_id ON websites(category_id);
CREATE INDEX IF NOT EXISTS idx_websites_is_favorite ON websites(is_favorite);
CREATE INDEX IF NOT EXISTS idx_websites_updated_at ON websites(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_tags_name ON tags(name);
CREATE INDEX IF NOT EXISTS idx_website_tags_website ON website_tags(website_id);
CREATE INDEX IF NOT EXISTS idx_website_tags_tag ON website_tags(tag_id);
