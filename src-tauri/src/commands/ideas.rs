use crate::db::ideas::{
    create_idea, delete_idea, get_idea, get_latest_idea_analysis, list_idea_analyses, list_ideas,
    review_idea_analysis, save_idea_analysis, update_idea, CreateIdeaInput, IdeaAnalysisRecord,
    IdeaRecord, ProjectComparisonResult, UpdateIdeaInput,
};
use crate::db::projects::{get_project_detail, list_projects, ProjectFilter};
use crate::services::ai::OverlapEngine;
use crate::state::AppState;
use tauri::State;

// ============================================================================
// Ideas CRUD Commands
// ============================================================================

#[tauri::command]
pub fn create_idea_cmd(
    state: State<'_, AppState>,
    input: CreateIdeaInput,
) -> Result<IdeaRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    let tx = db
        .connection_mut()
        .transaction()
        .map_err(|e| e.to_string())?;
    let record = create_idea(&tx, input).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(record)
}

#[tauri::command]
pub fn get_idea_cmd(state: State<'_, AppState>, id: String) -> Result<Option<IdeaRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_idea(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_ideas_cmd(state: State<'_, AppState>) -> Result<Vec<IdeaRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_ideas(db.connection()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_idea_cmd(
    state: State<'_, AppState>,
    input: UpdateIdeaInput,
) -> Result<IdeaRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    let tx = db
        .connection_mut()
        .transaction()
        .map_err(|e| e.to_string())?;
    let record = update_idea(&tx, input).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(record)
}

#[tauri::command]
pub fn delete_idea_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    let tx = db
        .connection_mut()
        .transaction()
        .map_err(|e| e.to_string())?;
    let success = delete_idea(&tx, &id).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(success)
}

// ============================================================================
// Idea Overlap & Intelligence Commands
// ============================================================================

#[tauri::command]
pub async fn analyze_idea_overlap_cmd(
    state: State<'_, AppState>,
    idea_id: String,
    allow_ai: Option<bool>,
) -> Result<IdeaAnalysisRecord, String> {
    // 1. Fetch idea and existing projects
    let (idea, projects) = {
        let db = state
            .db
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let id_rec = get_idea(db.connection(), &idea_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Idea not found: {}", idea_id))?;
        let projs =
            list_projects(db.connection(), ProjectFilter::default()).map_err(|e| e.to_string())?;
        (id_rec, projs)
    };

    // 2. Perform hybrid deterministic + semantic overlap analysis
    let analysis_input = OverlapEngine::analyze_idea_overlap(
        &state.ollama,
        &idea,
        &projects,
        allow_ai.unwrap_or(true),
    )
    .await
    .map_err(|e| e.to_string())?;

    // 3. Persist analysis record
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    save_idea_analysis(db.connection_mut(), analysis_input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_latest_idea_analysis_cmd(
    state: State<'_, AppState>,
    idea_id: String,
) -> Result<Option<IdeaAnalysisRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_latest_idea_analysis(db.connection(), &idea_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_idea_analyses_cmd(
    state: State<'_, AppState>,
    idea_id: String,
) -> Result<Vec<IdeaAnalysisRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_idea_analyses(db.connection(), &idea_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn review_idea_analysis_cmd(
    state: State<'_, AppState>,
    analysis_id: String,
    status: String,
) -> Result<IdeaAnalysisRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    review_idea_analysis(db.connection_mut(), &analysis_id, &status).map_err(|e| e.to_string())
}

// ============================================================================
// Project-to-Project Comparison Commands
// ============================================================================

#[tauri::command]
pub fn compare_projects_cmd(
    state: State<'_, AppState>,
    project_a_id: String,
    project_b_id: String,
) -> Result<ProjectComparisonResult, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;

    let a_detail = get_project_detail(db.connection(), &project_a_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Project A not found: {}", project_a_id))?;

    let b_detail = get_project_detail(db.connection(), &project_b_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Project B not found: {}", project_b_id))?;

    Ok(OverlapEngine::compare_projects(
        &a_detail.project,
        &b_detail.project,
    ))
}

#[tauri::command]
pub fn compare_project_against_all_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<ProjectComparisonResult>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;

    let target = get_project_detail(db.connection(), &project_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Project not found: {}", project_id))?;

    let all_projects =
        list_projects(db.connection(), ProjectFilter::default()).map_err(|e| e.to_string())?;

    let mut comparisons = Vec::new();
    for other in all_projects {
        if other.id != project_id {
            comparisons.push(OverlapEngine::compare_projects(&target.project, &other));
        }
    }

    // Sort by similarity descending
    comparisons.sort_by(|a, b| {
        b.similarity_score
            .partial_cmp(&a.similarity_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(comparisons)
}
