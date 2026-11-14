use crate::db::EventRecord;
use crate::error::AppError;
use crate::state::AppState;
use serde::Serialize;
use std::collections::HashMap;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct DatabaseStatus {
    pub path: String,
    pub session_count: u64,
    pub event_count: u64,
    pub metadata: HashMap<String, String>,
}

#[tauri::command]
pub fn get_database_status(state: State<'_, AppState>) -> Result<DatabaseStatus, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let metadata = db.get_metadata()?;
    let session_count = db.count_sessions()?;
    let event_count = db.count_events()?;

    Ok(DatabaseStatus {
        path: state.db_path.to_string_lossy().to_string(),
        session_count,
        event_count,
        metadata,
    })
}

#[tauri::command]
pub fn record_session_event(
    event_type: String,
    payload: Option<String>,
    state: State<'_, AppState>,
) -> Result<EventRecord, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let event = db.add_event(&event_type, payload.as_deref())?;
    Ok(event)
}

#[tauri::command]
pub fn list_session_events(state: State<'_, AppState>) -> Result<Vec<EventRecord>, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let events = db.list_events(50)?;
    Ok(events)
}
