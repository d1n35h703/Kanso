use crate::db::projects::{
    create_link, create_milestone, create_note, create_project, create_task, delete_link,
    delete_milestone, delete_note, delete_project, delete_task, get_project_detail, list_links,
    list_milestones, list_notes, list_projects, list_tasks, toggle_task, update_milestone,
    update_note, update_project, update_task, CreateLinkInput, CreateMilestoneInput,
    CreateNoteInput, CreateProjectInput, CreateTaskInput, ProjectDetailRecord, ProjectFilter,
    ProjectLinkRecord, ProjectMilestoneRecord, ProjectNoteRecord, ProjectRecord, ProjectTaskRecord,
    UpdateMilestoneInput, UpdateNoteInput, UpdateProjectInput, UpdateTaskInput,
};
use crate::state::AppState;
use tauri::State;

// ============================================================================
// Projects Commands
// ============================================================================

#[tauri::command]
pub fn list_projects_cmd(
    state: State<'_, AppState>,
    filter: Option<ProjectFilter>,
) -> Result<Vec<ProjectRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_projects(db.connection(), filter.unwrap_or_default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_project_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<ProjectDetailRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_project_detail(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_project_cmd(
    state: State<'_, AppState>,
    input: CreateProjectInput,
) -> Result<ProjectRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_project(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_project_cmd(
    state: State<'_, AppState>,
    input: UpdateProjectInput,
) -> Result<ProjectRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_project(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_project_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_project(db.connection_mut(), &id).map_err(|e| e.to_string())
}

// ============================================================================
// Milestones Commands
// ============================================================================

#[tauri::command]
pub fn list_project_milestones_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectMilestoneRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_milestones(db.connection(), &project_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_project_milestone_cmd(
    state: State<'_, AppState>,
    input: CreateMilestoneInput,
) -> Result<ProjectMilestoneRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_milestone(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_project_milestone_cmd(
    state: State<'_, AppState>,
    input: UpdateMilestoneInput,
) -> Result<ProjectMilestoneRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_milestone(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_project_milestone_cmd(
    state: State<'_, AppState>,
    milestone_id: String,
) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_milestone(db.connection(), &milestone_id).map_err(|e| e.to_string())
}

// ============================================================================
// Tasks Commands
// ============================================================================

#[tauri::command]
pub fn list_project_tasks_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectTaskRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_tasks(db.connection(), &project_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_project_task_cmd(
    state: State<'_, AppState>,
    input: CreateTaskInput,
) -> Result<ProjectTaskRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_task(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_project_task_cmd(
    state: State<'_, AppState>,
    input: UpdateTaskInput,
) -> Result<ProjectTaskRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_task(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_project_task_cmd(
    state: State<'_, AppState>,
    task_id: String,
    is_done: bool,
) -> Result<ProjectTaskRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    toggle_task(db.connection(), &task_id, is_done).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_project_task_cmd(
    state: State<'_, AppState>,
    task_id: String,
) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_task(db.connection(), &task_id).map_err(|e| e.to_string())
}

// ============================================================================
// Notes Commands
// ============================================================================

#[tauri::command]
pub fn list_project_notes_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectNoteRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_notes(db.connection(), &project_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_project_note_cmd(
    state: State<'_, AppState>,
    input: CreateNoteInput,
) -> Result<ProjectNoteRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_note(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_project_note_cmd(
    state: State<'_, AppState>,
    input: UpdateNoteInput,
) -> Result<ProjectNoteRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_note(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_project_note_cmd(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_note(db.connection(), &note_id).map_err(|e| e.to_string())
}

// ============================================================================
// Links Commands
// ============================================================================

#[tauri::command]
pub fn list_project_links_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectLinkRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_links(db.connection(), &project_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_project_link_cmd(
    state: State<'_, AppState>,
    input: CreateLinkInput,
) -> Result<ProjectLinkRecord, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_link(db.connection(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_project_link_cmd(
    state: State<'_, AppState>,
    link_id: String,
) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_link(db.connection(), &link_id).map_err(|e| e.to_string())
}
