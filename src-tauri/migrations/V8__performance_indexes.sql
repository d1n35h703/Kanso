-- V8__performance_indexes.sql
-- Adds missing SQLite indexes for case-insensitive tag lookups, FK joins, and common sort orders.

CREATE INDEX IF NOT EXISTS idx_tags_name_lower
    ON tags(lower(name));

CREATE INDEX IF NOT EXISTS idx_game_platforms_platform_id
    ON game_platforms(platform_id);

CREATE INDEX IF NOT EXISTS idx_project_repositories_repo_id
    ON project_repositories(repository_id);

CREATE INDEX IF NOT EXISTS idx_profile_proposals_repo_id
    ON profile_update_proposals(repository_id);

CREATE INDEX IF NOT EXISTS idx_profile_proposals_scan_id
    ON profile_update_proposals(scan_id);

CREATE INDEX IF NOT EXISTS idx_repo_findings_scan_id
    ON repository_findings(scan_id);

CREATE INDEX IF NOT EXISTS idx_ideas_updated_at
    ON ideas(updated_at DESC);

CREATE INDEX IF NOT EXISTS idx_series_episodes_series_watched
    ON series_episodes(series_id, is_watched);
