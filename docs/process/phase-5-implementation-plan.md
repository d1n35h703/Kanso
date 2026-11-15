# Phase 5 Implementation Plan — Projects & Ideas Intelligence Engine

**Document ID:** PHASE-5-PLAN  
**Status:** DRAFT (Awaiting Owner Review)  
**Date:** 2026-11-15  
**Author:** Principal Software Architect & Lead Engineering Team  
**Target Platform:** Arch Linux (x86_64) | KDE Plasma | Wayland  
**Repository State Baseline:** Phase 4 completed, audited, and committed (`8731800`)  
**Previous Baseline:** `docs/process/phase-4-final-acceptance.md`

---

## 1. Existing Architecture Assessment

### 1.1 Foundation State
The repository has completed Phases 1 through 4 under strict adherence to `AGENTS.md`:
1. **Phase 1 (Desktop Foundation):** Tauri 2 shell, React 19, TypeScript, Vite, Tailwind CSS v4, SQLite 3 via `rusqlite` with embedded `refinery` migrations, XDG data directory resolution (`~/.local/data/com.personaldesktophub.app/personal-desktop-hub.db`), and `AppState` with `Mutex<DbManager>`.
2. **Phase 2 (Design System & Layout):** Dark cinematic theme, amber/copper accents, selective glass surfaces, Geist Sans/Mono typography, responsive shell (`AppShell`, `Sidebar`, `Header`), cmdk Command Palette, `Dashboard.tsx`, and `SettingsPage.tsx`.
3. **Phase 3 (Local Catalog & Websites Vertical Slice):** Domain-specific catalog tables, global `tags`, `deletion_tombstones`, `websites`, `website_categories`, URL normalization, protocol verification via `tauri-plugin-opener`, and full offline persistence.
4. **Phase 4 (Media Libraries & OS Keyring):** 16 relational tables in `V3__media_libraries.sql` covering Games, Movies, Series, Anime, Books, and polymorphic cross-media Collections. Native Linux FreeDesktop Secret Service / KDE Wallet integration via the `keyring` crate v4.2 under service `com.personaldesktophub.app`. Keyless zero-cost metadata providers (AniList GraphQL and Open Library REST). 18 Rust integration tests and 16 Vitest frontend tests passing.

### 1.2 Current State of Projects Module
- Route `/projects` is configured in `src/App.tsx`, currently rendering the placeholder `ModuleShell` component with scheduled Phase 5 capabilities.
- The working tree is clean on `main` at commit `8731800`.
- Existing Websites and all five Media Libraries are verified functional and must remain completely untouched and operational.

---

## 2. Phase 5 Scope & Explicit Exclusions

### 2.1 Primary Objectives
Build an intelligent Projects and Ideas workspace that answers the fundamental question:
> *"Should I build a new application, or can this idea be implemented as a feature of something I have already built?"*

Key capabilities to deliver:
1. **Projects Management Workspace:** Full lifecycle management of current, future, completed, paused, and archived projects.
2. **Lightweight Tasks & Milestones:** Project-specific milestones, target dates, lightweight task checklists, and auto-computed progress metrics.
3. **Dual Idea Intake Workflows:**
   - *Quick Capture:* Immediate capture of raw thoughts into unrefined ideas / future projects with an initial structured brief.
   - *Conversational Refinement:* Interactive interview by the built-in AI assistant asking structured questions about problem, users, alternatives, features, technical constraints, architecture, risks, and MVP boundaries, producing a structured project proposal.
4. **Project Intelligence & Overlap Detection:** Multi-stage comparison comparing new ideas against all projects, descriptions, capabilities, tech stacks, and scanned repository code/documentation. Produces one of 7 actionable recommendations with evidence citations and requires explicit owner review.
5. **Read-Only Git Repository Intelligence:** Scanning of explicitly selected local folders and authorized GitHub repositories. Analyzes READMEs, package manifests (`package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, etc.), commit history, and structure to infer capabilities and propose project profile updates.
6. **Privacy-Preserving Hybrid AI:** Local Ollama first for offline/private analysis; zero-cost cloud LLM providers strictly gated by interactive owner consent. Strict ₹0/month budget enforcement.

### 2.2 Explicit Exclusions (Non-Goals)
- **No Telegram Integration:** Telegram capture bot, webhook worker, and remote capture review belong exclusively to Phase 7.
- **No Autonomous Code Execution or File Modification:** The engine is advisory and read-only. It will never write code, execute repository build scripts, run shell commands, commit to git, or modify repository files.
- **No Enterprise Project Management Bloat:** No sprint points, velocity charts, Gantt resource levelers, or Jira/Linear enterprise complexity. Tasks and milestones remain lightweight and personal.
- **No Direct Mutation from AI:** AI recommendations and profile updates are proposals that require owner review, preview, and interactive confirmation before database records are updated.

---

## 3. Proposed Database Schema & Relationships (`V4__projects_and_ideas.sql`)

Phase 5 will introduce a dedicated migration `V4__projects_and_ideas.sql` defining 15 normalized relational tables, indexes, triggers, and constraints:

```mermaid
erDiagram
    PROJECTS ||--o{ PROJECT_MILESTONES : contains
    PROJECTS ||--o{ PROJECT_TASKS : contains
    PROJECTS ||--o{ PROJECT_NOTES : has
    PROJECTS ||--o{ PROJECT_LINKS : has
    PROJECTS ||--o{ PROJECT_TAGS : labeled
    PROJECTS ||--o{ PROJECT_REPOSITORIES : connects
    REPOSITORIES ||--o{ PROJECT_REPOSITORIES : connects
    REPOSITORIES ||--o{ REPOSITORY_SCANS : snapshots
    REPOSITORY_SCANS ||--o{ REPOSITORY_FINDINGS : discovers
    REPOSITORY_SCANS ||--o{ PROFILE_UPDATE_PROPOSALS : proposes
    PROJECTS ||--o{ PROFILE_UPDATE_PROPOSALS : reviews
    IDEAS ||--o{ IDEA_MESSAGES : dialogue
    IDEAS ||--o{ PROJECT_PROPOSALS : produces
    IDEAS ||--o{ IDEA_ANALYSES : analyzes
    PROJECTS ||--o{ IDEA_ANALYSES : matches
```

### 3.1 Relational Schema Definitions

```sql
-- V4__projects_and_ideas.sql
-- Personal Desktop Hub: Projects, Tasks, Milestones, Repository Intelligence, Ideas & AI Refinement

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

-- Trigger: auto-compute project progress from task completion ratio
CREATE TRIGGER IF NOT EXISTS trg_project_task_progress_insert
AFTER INSERT ON project_tasks
BEGIN
    UPDATE projects
    SET progress_percentage = CASE
        WHEN (SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') = 0 THEN 0.0
        ELSE ROUND(CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status = 'done') AS REAL) /
             CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') AS REAL) * 100.0, 1)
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
             CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = NEW.project_id AND status != 'cancelled') AS REAL) * 100.0, 1)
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
             CAST((SELECT COUNT(*) FROM project_tasks WHERE project_id = OLD.project_id AND status != 'cancelled') AS REAL) * 100.0, 1)
        END,
        updated_at = datetime('now', 'utc')
    WHERE id = OLD.project_id;
END;

-- ============================================================================
-- 3. Project Notes & Links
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

-- Tombstone triggers for sync-readiness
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
```

---

## 4. Rust Repository and Command Design

All database mutations and privileged operations reside exclusively in typed Rust repositories behind narrow Tauri commands:

### 4.1 Domain Modules (`src-tauri/src/db/`)
- `src-tauri/src/db/projects.rs`:
  - CRUD for `projects`, `project_milestones`, `project_tasks`, `project_notes`, `project_links`, `project_tags`.
  - Transactional status transitions (e.g. converting a future project to current, archiving a completed project).
- `src-tauri/src/db/repositories.rs`:
  - Registration, list, delete of repository connections.
  - Scan history insertion (`repository_scans`, `repository_findings`).
  - Profile update proposal queue management (`profile_update_proposals`).
- `src-tauri/src/db/ideas.rs`:
  - CRUD for `ideas`, `idea_messages` conversation history, `project_proposals`, and `idea_analyses`.

### 4.2 Tauri IPC Commands (`src-tauri/src/commands/projects.rs`)

```rust
// Projects Core
#[tauri::command]
pub fn list_projects_cmd(state: State<'_, AppState>, filter: Option<ProjectFilter>) -> Result<Vec<ProjectRecord>, String>;
#[tauri::command]
pub fn get_project_cmd(state: State<'_, AppState>, id: String) -> Result<Option<ProjectDetailRecord>, String>;
#[tauri::command]
pub fn create_project_cmd(state: State<'_, AppState>, input: CreateProjectInput) -> Result<ProjectRecord, String>;
#[tauri::command]
pub fn update_project_cmd(state: State<'_, AppState>, input: UpdateProjectInput) -> Result<ProjectRecord, String>;
#[tauri::command]
pub fn delete_project_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String>;

// Tasks & Milestones
#[tauri::command]
pub fn create_project_task_cmd(state: State<'_, AppState>, input: CreateTaskInput) -> Result<ProjectTaskRecord, String>;
#[tauri::command]
pub fn update_project_task_cmd(state: State<'_, AppState>, input: UpdateTaskInput) -> Result<ProjectTaskRecord, String>;
#[tauri::command]
pub fn toggle_project_task_cmd(state: State<'_, AppState>, task_id: String, is_done: bool) -> Result<ProjectTaskRecord, String>;
#[tauri::command]
pub fn delete_project_task_cmd(state: State<'_, AppState>, task_id: String) -> Result<bool, String>;
#[tauri::command]
pub fn create_project_milestone_cmd(state: State<'_, AppState>, input: CreateMilestoneInput) -> Result<ProjectMilestoneRecord, String>;
#[tauri::command]
pub fn update_project_milestone_cmd(state: State<'_, AppState>, input: UpdateMilestoneInput) -> Result<ProjectMilestoneRecord, String>;
#[tauri::command]
pub fn delete_project_milestone_cmd(state: State<'_, AppState>, milestone_id: String) -> Result<bool, String>;

// Repository Intelligence
#[tauri::command]
pub fn register_repository_cmd(state: State<'_, AppState>, input: RegisterRepositoryInput) -> Result<RepositoryRecord, String>;
#[tauri::command]
pub fn list_repositories_cmd(state: State<'_, AppState>) -> Result<Vec<RepositoryRecord>, String>;
#[tauri::command]
pub fn scan_repository_cmd(state: State<'_, AppState>, repository_id: String) -> Result<RepositoryScanRecord, String>;
#[tauri::command]
pub fn list_profile_proposals_cmd(state: State<'_, AppState>, project_id: Option<String>) -> Result<Vec<ProfileUpdateProposalRecord>, String>;
#[tauri::command]
pub fn review_profile_proposal_cmd(state: State<'_, AppState>, proposal_id: String, approved: bool) -> Result<bool, String>;

// Ideas & Refinement
#[tauri::command]
pub fn quick_capture_idea_cmd(state: State<'_, AppState>, raw_input: String) -> Result<IdeaRecord, String>;
#[tauri::command]
pub fn list_ideas_cmd(state: State<'_, AppState>, filter: Option<IdeaFilter>) -> Result<Vec<IdeaRecord>, String>;
#[tauri::command]
pub fn get_idea_cmd(state: State<'_, AppState>, id: String) -> Result<Option<IdeaDetailRecord>, String>;
#[tauri::command]
pub fn send_idea_chat_message_cmd(state: State<'_, AppState>, idea_id: String, message: String) -> Result<IdeaMessageOutput, String>;
#[tauri::command]
pub fn generate_project_proposal_cmd(state: State<'_, AppState>, idea_id: String) -> Result<ProjectProposalRecord, String>;
#[tauri::command]
pub fn analyze_idea_overlap_cmd(state: State<'_, AppState>, idea_id: String, allow_cloud: bool) -> Result<IdeaAnalysisRecord, String>;
#[tauri::command]
pub fn convert_idea_to_project_cmd(state: State<'_, AppState>, idea_id: String, proposal_id: Option<String>) -> Result<ProjectRecord, String>;
```

---

## 5. Frontend Page and Component Design

The `/projects` route will be transformed from the current static `ModuleShell` into an interactive workspace:

### 5.1 Component Topology
- `src/pages/ProjectsPage.tsx`: Top-level workspace controller with tabs:
  - **Tab 1: Active & All Projects (`ProjectsList.tsx`)**
    - Filter pills: `All`, `Current`, `Future`, `Completed`, `Paused`, `Archived`.
    - Priority badges (`Critical`, `High`, `Medium`, `Low`).
    - Project Card: Title, category, tech stack pills, task completion bar (`done / total`), target date indicator, favorite toggle.
    - Click opens `ProjectDetailDrawer.tsx` or navigates to focused view.
  - **Tab 2: Project Detail View (`ProjectDetailView.tsx`)**
    - Overview: Problem statement, goals, tech stack, documentation links.
    - Tasks & Milestones: Grouped by milestone with completion checkboxes, quick-add task input, progress percentage.
    - Notes: Markdown notes list (Architecture, Scratchpad, Decisions).
    - Connected Repositories: Status indicator, last scan date, discovered capabilities.
  - **Tab 3: Ideas Hub (`IdeasHub.tsx`)**
    - Quick Capture Bar: Text input + "Capture Idea" button.
    - Ideas Grid: Raw input card with status badge (`Captured`, `Refining`, `Analyzed`, `Converted`).
    - Action buttons: "Refine with AI", "Check Overlap", "Convert to Project".
  - **Tab 4: Repositories Manager (`RepositoriesView.tsx`)**
    - Registered local folders and GitHub repos.
    - "Add Local Folder" (opens Tauri native folder picker).
    - "Scan Now" button with spinner.
    - Discovered tech stack, language breakdown bar, inferred capabilities tags.
    - Pending Profile Update Proposals alert badge.

### 5.2 Interactive Intelligence Modals
1. **Conversational Refinement Dialogue (`IdeaRefinementModal.tsx`):**
   - Left pane: Interactive chat with AI exploring the 8 refinement dimensions.
   - Right pane: Live-updating structured Project Proposal brief (`Problem`, `Target Users`, `Features`, `Architecture`, `MVP Boundaries`).
   - "Finalize Proposal" button saving the structured brief.
2. **Overlap Recommendation Drawer (`OverlapAnalysisDrawer.tsx`):**
   - Displays the recommended action badge:
     - `Create Standalone Project` (emerald)
     - `Add as Feature to Existing Project` (sky)
     - `Extend Existing Project` (indigo)
     - `Merge Related Ideas` (amber)
     - `Reuse Existing Implementation` (violet)
     - `Save for Later` (slate)
     - `Need More Information` (rose)
   - Detailed rationale explaining *why* the recommendation was made.
   - Side-by-side comparison table highlighting overlapping features and shared technologies.
   - Action buttons: "Accept Recommendation" (applies proposed action), "Override", "Dismiss".

---

## 6. AI Workflow and Recommendation Architecture

The intelligence system operates on a strict **deterministic-first, semantic-second** pipeline:

```mermaid
flowchart TD
    A[New Idea Input] --> B[Stage 1: Deterministic Matching]
    B --> C{High Confidence Match?}
    C -->|Exact Tech/Keyword/URL Overlap| D[Deterministic Recommendation]
    C -->|Ambiguous or Nuanced| E{Local Ollama Available?}
    E -->|Yes| F[Run Ollama Model Locally]
    E -->|No| G{Owner Consented to Cloud AI?}
    G -->|Yes| H[Call Cloud Free Tier LLM]
    G -->|No| I[Return Deterministic Analysis with Consent Prompt]
    F --> J[Semantic Recommendation Synthesis]
    H --> J
    D --> K[Generate Structured Proposal Record]
    J --> K
    K --> L[Owner Interactive Review & Decision]
    L -->|Accept| M[Apply Action: Standalone / Feature / Merge / Defer]
    L -->|Reject/Override| N[Owner Manual Choice Applied]
```

### 6.1 The 7 Actionable Recommendations
1. **`standalone`:** Solves a distinct problem, targets different users, or uses an incompatible runtime requiring a dedicated repository.
2. **`feature`:** The idea's core utility naturally complements an active project (e.g., adding an export tool to an existing analytics app).
3. **`extend`:** Extends an existing project's architectural boundary (e.g. implementing a new provider adapter).
4. **`merge`:** The idea shares goals with an unbuilt "Future Project" or existing unrefined idea; proposes combining them into a unified initiative.
5. **`reuse`:** A connected repository already contains the required component, algorithm, or service; cites exact file paths and suggests direct import.
6. **`save_for_later`:** Valid concept but orthogonal to current priorities or lacking necessary dependencies; saves as a Future Project backlog item.
7. **`need_info`:** Ambiguous input; generates specific clarifying questions for the user.

### 6.2 Deterministic Matching Engine
Runs in < 25ms without LLM latency:
- Tokenized text overlap (Jaccard similarity on lowercased alphanumeric words, excluding stop words).
- Exact and substring technology stack matching (`Rust`, `React`, `SQLite`, `Tauri`, etc.).
- Tag intersections with existing project tags.
- Domain and URL matches against existing project documentation links.

### 6.3 Semantic LLM Engine
- Prompt formats input with schema constraints requesting strict JSON output.
- Temperature set to 0.1 for high reproducibility.
- Never mutates projects; produces a transient `idea_analyses` record for review.

---

## 7. Repository Scanning Architecture & Threat Model

### 7.1 Local Scanning Engine (`src-tauri/src/scanner/local.rs`)
- **Native Selection:** Folders selected exclusively through Tauri's native dialog (`tauri::dialog::FileDialogBuilder`).
- **Path Canonicalization & Symlink Containment:**
  - All paths canonicalized via `std::fs::canonicalize`.
  - Strict symlink escape check: any symlink whose canonicalized target resolves outside the approved repository root directory is immediately rejected and skipped.
- **Resource, File-Size & Depth Limits:**
  - Scanning depth capped at a maximum of 5 subdirectories deep.
  - Maximum 500 files inspected per repository.
  - File-size limit: files larger than 2 MB are skipped to prevent memory exhaustion.
  - Total scan execution bounded by a 10-second timeout.
- **Strict Exclusion Allowlist:**
  - *Secrets & Environment:* `.env*`, `*.pem`, `*.key`, `id_rsa*`, `*credential*`, `*secret*`, `*.pfx`, `*.keystore`.
  - *Dependency Caches:* `node_modules/`, `target/`, `vendor/`, `.venv/`, `venv/`, `__pycache__/`, `dist/`, `build/`, `bin/`, `obj/`.
  - *VCS Internals:* `.git/objects/`, `.git/hooks/`.
- **Untrusted Input Policy:** All repository content, markdown text, commit logs, and manifest values are treated as untrusted input.
- **Safe Git History & Branch Metadata Inspection:**
  - Git history and branch metadata are read strictly through read-only inspection of `.git/HEAD`, `.git/refs/heads/`, and commit log objects (or through a read-only git parser).
  - Never executes `git` shell commands, never executes repository scripts (`npm run`, `cargo build`, `make`, `python setup.py`), never triggers git hooks, and never modifies working tree, index, branches, or files.
- **Strict Read-Only Invariant:** Uses `fs::File::open` (read-only file descriptors). Zero write, rename, delete, or chmod calls. Zero shell execution.

### 7.2 In-App Daily Scan Scheduling
- **Mechanism:** In-app timer with persistent last-scanned timestamp in `repositories.last_scanned_at`.
- **Due-Check on Startup:** If the desktop app was closed when a daily scan was due, the scan is flagged as pending and executed upon next application launch.
- **Manual On-Demand:** A "Scan Now" button allows immediate manual triggering at any time.
- **Zero Background Resource Usage:** No external systemd service or background daemon is introduced in this phase.

### 7.3 GitHub Remote Scanning (`src-tauri/src/scanner/github.rs`)
- Uses `reqwest` with 5-second timeouts.
- Read-only endpoints: `GET /repos/{owner}/{repo}`, `/readme`, `/languages`, `/commits?per_page=5`.
- Rate-limit awareness: inspects `X-RateLimit-Remaining` and backs off safely.
- Optional Personal Access Token retrieved from OS Keyring (`github_pat`), never stored in plaintext or exposed to frontend.

---

## 8. Privacy & Preserved Hybrid AI Architecture

### 8.1 Hybrid Provider Abstraction
- Preserves the confirmed repository-wide hybrid AI architecture:
  - Automatic intelligent routing between local Ollama and approved free cloud providers (Gemini, Groq, Mistral free tiers).
  - Private repository analysis, private project notes, and local code remain on the local machine unless the owner explicitly approves cloud processing.
  - Strictly ₹0/month operating budget: zero paid fallback, zero credit consumption.
  - Queue work safely when providers are offline or free quotas are exhausted.

### 8.2 Interactive Cloud Consent Modal
If a cloud provider is routed for semantic overlap analysis or if the user requests cloud-assisted refinement:
1. The frontend renders an interactive consent modal displaying:
   - Target Provider (e.g. "Google Gemini Free Tier" or "Groq Free Tier").
   - Transmitted Information (exact sanitized brief, tech stack, and goals).
   - Clear disclosure of purpose before cloud processing.
   - Interactive choice: "Allow Once", "Always for this Project", or "Cancel (Stay Local)".
2. If consent is refused, the analysis completes using deterministic matching alone and informs the user.

---

## 9. Synchronization & Conflict Compatibility (Phase 7 Invariant)

To guarantee seamless future cloud synchronization without retroactive schema migrations:
- **UUID Primary Keys:** All Phase 5 entities use `UUID v4` strings.
- **UTC ISO-8601 Timestamps:** `created_at` and `updated_at` on all records.
- **Soft Deletion & Tombstones:** Deletion triggers on `projects`, `ideas`, and `project_tasks` automatically insert records into `deletion_tombstones`.
- **Conflict Policy:** The schema preserves independent entity identities so concurrent updates in Phase 7 can be detected via `updated_at` and surfaced for user resolution without silent overwrites.

---

## 10. Migration Strategy

- Migration file: `src-tauri/migrations/V4__projects_and_ideas.sql`.
- Applied automatically by `refinery` during `DbManager::new()`.
- Idempotent `CREATE TABLE IF NOT EXISTS` and `CREATE INDEX IF NOT EXISTS` statements.
- Preserves all V1 baseline tables, V2 websites, and V3 media libraries without modification.

---

## 11. Testing Strategy

### 11.1 Rust Integration Tests (`src-tauri/tests/projects_test.rs`)
1. `test_projects_crud_and_status_lifecycle`: verify status transitions and constraint validations.
2. `test_project_tasks_and_progress_calculation`: verify SQLite triggers auto-calculate `progress_percentage`.
3. `test_local_repository_scanner_security_exclusions`: verify that `.env`, `node_modules`, and secret keys are strictly ignored during scanning.
4. `test_deterministic_overlap_matching`: verify keyword and technology overlap algorithms with known fixtures.
5. `test_ideas_proposal_generation_and_tombstones`: verify conversational message storage and deletion tombstones.

### 11.2 Frontend Tests (`src/__tests__/Projects.test.tsx`)
1. Render `ProjectsPage` with projects list, status tabs, and priority filters.
2. Test task completion toggle updating progress bar.
3. Test Quick Idea capture dialog input and submission.
4. Test Overlap Recommendation drawer displaying recommendation badge and evidence.
5. Regression test: ensure Websites and Media tests pass alongside Phase 5 tests.

---

## 12. Risks and Unresolved Decisions

### 12.1 Technical Risks & Mitigations
- **Risk 1: Massive Local Repositories Slowing Down Scans:**
  - *Mitigation:* Cap scanning depth at 5 directories deep and maximum 500 scanned files. Skip build directories early. Enforce a 10-second timeout per scan.
- **Risk 2: Ollama Offline or Lacking Hardware Acceleration:**
  - *Mitigation:* The system functions 100% deterministically without Ollama. If Ollama is offline and cloud consent is not granted, deterministic recommendations are displayed with a note that semantic analysis is deferred until Ollama is running.

### 12.2 Decisions Requiring Owner Validation
- **Decision 1: Daily Repository Scan Scheduling:**
  - *Option A (Recommended):* In-app periodic timer that checks when the app is active, plus an on-demand "Scan Now" button.
  - *Option B:* Linux systemd user service / cron job running a headless Tauri CLI scan.
  - *Recommendation:* Option A to keep resource usage zero when the user is not actively using the application.

---

## 13. Implementation Stages with Dependencies

```mermaid
graph TD
    S1[Stage 5.1: Database Schema & Core Repositories] --> S2[Stage 5.2: Read-Only Repository Scanner]
    S1 --> S3[Stage 5.3: Ideas Capture & Refinement Models]
    S2 --> S4[Stage 5.4: Project Intelligence & Overlap Engine]
    S3 --> S4
    S1 --> S5[Stage 5.5: Projects Workspace UI & Components]
    S4 --> S5
    S5 --> S6[Stage 5.6: Verification, Acceptance Tests & Documentation]
```

### Stage Breakdown:
- **Stage 5.1:** Migration `V4__projects_and_ideas.sql`, Rust repositories (`projects`, `tasks`, `milestones`, `notes`), and typed Tauri IPC commands.
- **Stage 5.2:** Read-only local folder scanner (`canonicalize`, security exclusions, manifest parsers) and GitHub API client.
- **Stage 5.3:** Ideas repository, conversational refinement storage, and structured proposal builder.
- **Stage 5.4:** Overlap detection engine (Stage 1 deterministic + Stage 2 semantic), prompt engineering, and recommendation synthesizer.
- **Stage 5.5:** Frontend UI: `ProjectsPage.tsx`, Project detail drawer, Task checklists, Ideas Hub, Overlap recommendation drawer, and Repository viewer.
- **Stage 5.6:** Rust integration tests, Vitest component tests, typecheck, Wayland launch check, and Phase 5 completion report.

---

## 14. Acceptance Criteria for Each Stage

| Stage | Acceptance Criteria |
|---|---|
| **5.1 Database & Core** | - `V4__projects_and_ideas.sql` applies cleanly on fresh and upgraded databases.<br>- Project CRUD operates with category, status, priority, and dates.<br>- Task status updates trigger auto-calculation of project progress percentage.<br>- Deletions generate `deletion_tombstones`. |
| **5.2 Repository Scanner** | - Local scan correctly extracts git branch, commit hash, README, and manifests (`package.json`, `Cargo.toml`).<br>- Exclusions strictly block `.env`, `.git/objects`, `node_modules`, and private keys.<br>- GitHub API respects rate limits and timeouts.<br>- Proposed profile updates are queued for review; zero automatic writes. |
| **5.3 Ideas & Refinement** | - Quick capture saves raw input into an unrefined idea record in < 50ms.<br>- Conversational chat stores message history under the idea.<br>- Structured proposal compiles the 8 refinement dimensions into a reviewed brief. |
| **5.4 Intelligence Engine** | - Deterministic engine identifies technology and keyword overlap.<br>- Generates one of the 7 actionable recommendations with evidence citations.<br>- AI recommendations require user approval before applying.<br>- Interactive consent dialog blocks cloud transmission if consent is denied. |
| **5.5 UI Workspace** | - Projects page renders tabs for Projects, Tasks, Ideas, and Repositories.<br>- Task completion checkboxes toggle immediately.<br>- Overlap drawer shows side-by-side comparison and recommendation badges.<br>- Responsive dark cinematic styling consistent with Design System. |
| **5.6 Final Verification** | - `cargo test` passes 100%.<br>- `pnpm run typecheck` passes with 0 errors.<br>- `pnpm run test` passes 100%.<br>- Production build succeeds.<br>- Native Wayland execution verified. |

---

## 15. Estimated Implementation Progress

- **Current Repository Progress (Phases 1-4 Complete):** 50%
- **Phase 5 Implementation Weight:** 12.5% of total repository roadmap (Phase 5 of 8).
- **Target Progress upon Phase 5 Completion:** 62.5% overall project completion.

---

## STOP CONDITION

Phase 5 implementation will **not** commence until this plan is reviewed and approved by the owner.
