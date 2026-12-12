-- V4__projects_and_ideas.sql
-- Personal Desktop Hub: Projects, Tasks, Milestones, Notes, Links, Repository Intelligence & Ideas

-- ============================================================================
-- 1. Projects Core Table
-- ============================================================================

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE COLLATE NOCASE,
    description TEXT,
    problem_statement TEXT,
    goals TEXT,
    category TEXT NOT NULL DEFAULT 'software' CHECK(category IN ('software', 'tool', 'library', 'research', 'infra', 'personal', 'other')),
    status TEXT NOT NULL DEFAULT 'current' CHECK(status IN ('current', 'future', 'completed', 'paused', 'archived')),
    priority TEXT NOT NULL DEFAULT 'medium' CHECK(priority IN ('low', 'medium', 'high', 'critical')),
    start_date TEXT,
    target_date TEXT,
    completion_date TEXT,
    tech_stack TEXT,
    architecture_notes TEXT,
    documentation_url TEXT,
    is_favorite INTEGER NOT NULL DEFAULT 0,
    progress_percentage REAL NOT NULL DEFAULT 0.0 CHECK(progress_percentage >= 0.0 AND progress_percentage <= 100.0),
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_projects_status ON projects(status);
CREATE INDEX IF NOT EXISTS idx_projects_category ON projects(category);
CREATE INDEX IF NOT EXISTS idx_projects_priority ON projects(priority);
CREATE INDEX IF NOT EXISTS idx_projects_is_favorite ON projects(is_favorite);
CREATE INDEX IF NOT EXISTS idx_projects_updated_at ON projects(updated_at DESC);

-- ============================================================================
-- 2. Project Milestones & Lightweight Tasks
-- ============================================================================

CREATE TABLE IF NOT EXISTS project_milestones (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    description TEXT,
    target_date TEXT,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'in_progress', 'completed', 'cancelled')),
    sort_order INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_project_milestones_project ON project_milestones(project_id, sort_order);

CREATE TABLE IF NOT EXISTS project_tasks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    milestone_id TEXT REFERENCES project_milestones(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL DEFAULT 'todo' CHECK(status IN ('todo', 'in_progress', 'done', 'cancelled')),
    priority TEXT NOT NULL DEFAULT 'medium' CHECK(priority IN ('low', 'medium', 'high')),
    due_date TEXT,
    completed_at TEXT,
    notes TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_project_tasks_project ON project_tasks(project_id, status);
CREATE INDEX IF NOT EXISTS idx_project_tasks_milestone ON project_tasks(milestone_id);

-- Automatic progress percentage recalculation triggers
CREATE TRIGGER IF NOT EXISTS trg_project_task_progress_insert
AFTER INSERT ON project_tasks
BEGIN
    UPDATE projects
    SET progress_percentage = CASE
        WHEN (SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') = 0 THEN 0.0
        ELSE ROUND(CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status = 'done') AS REAL) /
             CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') AS REAL) * 100.0, 2)
        END,
        updated_at = datetime('now', 'utc')
    WHERE id = NEW.project_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_project_task_progress_update
AFTER UPDATE OF status ON project_tasks
BEGIN
    UPDATE projects
    SET progress_percentage = CASE
        WHEN (SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') = 0 THEN 0.0
        ELSE ROUND(CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status = 'done') AS REAL) /
             CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') AS REAL) * 100.0, 2)
        END,
        updated_at = datetime('now', 'utc')
    WHERE id = NEW.project_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_project_task_progress_delete
AFTER DELETE ON project_tasks
BEGIN
    UPDATE projects
    SET progress_percentage = CASE
        WHEN (SELECT COUNT(*) FROM project_tasks WHERE project_id = OLD.project_id AND status != 'cancelled') = 0 THEN 0.0
        ELSE ROUND(CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = OLD.project_id AND status = 'done') AS REAL) /
             CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = OLD.project_id AND status != 'cancelled') AS REAL) * 100.0, 2)
        END,
        updated_at = datetime('now', 'utc')
    WHERE id = OLD.project_id;
END;

-- ============================================================================
-- 3. Project Notes, Links & Tags
-- ============================================================================

CREATE TABLE IF NOT EXISTS project_notes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    note_type TEXT NOT NULL DEFAULT 'general' CHECK(note_type IN ('general', 'architecture', 'meeting', 'scratchpad', 'decision')),
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_project_notes_project ON project_notes(project_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS project_links (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    url TEXT NOT NULL,
    link_type TEXT NOT NULL DEFAULT 'doc' CHECK(link_type IN ('doc', 'repo', 'demo', 'design', 'issue', 'other')),
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_project_links_project ON project_links(project_id);

CREATE TABLE IF NOT EXISTS project_tags (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(project_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_project_tags_project ON project_tags(project_id);
CREATE INDEX IF NOT EXISTS idx_project_tags_tag ON project_tags(tag_id);

-- ============================================================================
-- 4. Repositories & Scan History
-- ============================================================================

CREATE TABLE IF NOT EXISTS repositories (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    repo_type TEXT NOT NULL CHECK(repo_type IN ('local', 'github')),
    local_path TEXT UNIQUE,
    github_owner TEXT,
    github_repo TEXT,
    default_branch TEXT NOT NULL DEFAULT 'main',
    last_scanned_at TEXT,
    scan_status TEXT NOT NULL DEFAULT 'unscanned' CHECK(scan_status IN ('unscanned', 'scanning', 'scanned', 'failed')),
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_repositories_type ON repositories(repo_type);

CREATE TABLE IF NOT EXISTS project_repositories (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    relationship_type TEXT NOT NULL DEFAULT 'primary' CHECK(relationship_type IN ('primary', 'submodule', 'dependency', 'reference')),
    PRIMARY KEY(project_id, repository_id)
);

CREATE TABLE IF NOT EXISTS repository_scans (
    id TEXT PRIMARY KEY NOT NULL,
    repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    commit_hash TEXT,
    branch TEXT,
    detected_languages TEXT,
    detected_frameworks TEXT,
    detected_dependencies TEXT,
    readme_summary TEXT,
    inferred_capabilities TEXT,
    file_count INTEGER NOT NULL DEFAULT 0,
    loc_estimate INTEGER NOT NULL DEFAULT 0,
    scan_duration_ms INTEGER NOT NULL DEFAULT 0,
    scanned_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_repository_scans_repo ON repository_scans(repository_id, scanned_at DESC);

CREATE TABLE IF NOT EXISTS repository_findings (
    id TEXT PRIMARY KEY NOT NULL,
    scan_id TEXT NOT NULL REFERENCES repository_scans(id) ON DELETE CASCADE,
    repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    finding_type TEXT NOT NULL CHECK(finding_type IN ('capability', 'tech_stack', 'documentation', 'architecture', 'change')),
    title TEXT NOT NULL,
    description TEXT,
    file_path TEXT,
    snippet TEXT,
    confidence REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_repository_findings_repo ON repository_findings(repository_id, finding_type);

CREATE TABLE IF NOT EXISTS profile_update_proposals (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    scan_id TEXT NOT NULL REFERENCES repository_scans(id) ON DELETE CASCADE,
    proposal_type TEXT NOT NULL CHECK(proposal_type IN ('tech_stack', 'capabilities', 'description', 'milestone_progress')),
    current_value TEXT,
    proposed_value TEXT NOT NULL,
    evidence_summary TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'approved', 'rejected')),
    reviewed_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_profile_proposals_project ON profile_update_proposals(project_id, status);

-- ============================================================================
-- 5. Ideas, Conversational Dialogue & Structured Proposals
-- ============================================================================

CREATE TABLE IF NOT EXISTS ideas (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    raw_input TEXT NOT NULL,
    summary TEXT,
    problem_statement TEXT,
    target_audience TEXT,
    status TEXT NOT NULL DEFAULT 'captured' CHECK(status IN ('captured', 'refining', 'analyzed', 'converted', 'archived', 'discarded')),
    converted_project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    is_favorite INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_ideas_status ON ideas(status);
CREATE INDEX IF NOT EXISTS idx_ideas_is_favorite ON ideas(is_favorite);

CREATE TABLE IF NOT EXISTS idea_messages (
    id TEXT PRIMARY KEY NOT NULL,
    idea_id TEXT NOT NULL REFERENCES ideas(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK(role IN ('user', 'assistant', 'system')),
    content TEXT NOT NULL,
    question_context TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_idea_messages_idea ON idea_messages(idea_id, created_at ASC);

CREATE TABLE IF NOT EXISTS project_proposals (
    id TEXT PRIMARY KEY NOT NULL,
    idea_id TEXT NOT NULL REFERENCES ideas(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    problem_statement TEXT NOT NULL,
    intended_users TEXT,
    existing_alternatives TEXT,
    core_features TEXT NOT NULL,
    technical_requirements TEXT,
    suggested_architecture TEXT,
    dependencies_and_risks TEXT,
    mvp_boundaries TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft', 'reviewed', 'accepted', 'rejected')),
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_project_proposals_idea ON project_proposals(idea_id);

CREATE TABLE IF NOT EXISTS idea_analyses (
    id TEXT PRIMARY KEY NOT NULL,
    idea_id TEXT NOT NULL REFERENCES ideas(id) ON DELETE CASCADE,
    recommendation TEXT NOT NULL CHECK(recommendation IN ('standalone', 'feature', 'extend', 'merge', 'reuse', 'save_for_later', 'need_info')),
    primary_matched_project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    confidence REAL NOT NULL DEFAULT 0.0,
    reasoning TEXT NOT NULL,
    matched_features TEXT,
    deterministic_score REAL NOT NULL DEFAULT 0.0,
    semantic_score REAL,
    provider_used TEXT NOT NULL DEFAULT 'deterministic',
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'accepted', 'overridden', 'dismissed')),
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_idea_analyses_idea ON idea_analyses(idea_id);

-- ============================================================================
-- 6. Deletion Tombstones & Collection Cascades
-- ============================================================================

CREATE TRIGGER IF NOT EXISTS trg_projects_tombstone
AFTER DELETE ON projects
BEGIN
    INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at)
    VALUES (lower(hex(randomblob(16))), OLD.id, 'project', datetime('now', 'utc'));
END;

CREATE TRIGGER IF NOT EXISTS trg_ideas_tombstone
AFTER DELETE ON ideas
BEGIN
    INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at)
    VALUES (lower(hex(randomblob(16))), OLD.id, 'idea', datetime('now', 'utc'));
END;

CREATE TRIGGER IF NOT EXISTS trg_project_tasks_tombstone
AFTER DELETE ON project_tasks
BEGIN
    INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at)
    VALUES (lower(hex(randomblob(16))), OLD.id, 'project_task', datetime('now', 'utc'));
END;

CREATE TRIGGER IF NOT EXISTS trg_clean_project_collections
AFTER DELETE ON projects
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'project' AND entity_id = OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_clean_idea_collections
AFTER DELETE ON ideas
BEGIN
    DELETE FROM collection_items WHERE entity_type = 'idea' AND entity_id = OLD.id;
END;
