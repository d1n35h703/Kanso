use crate::error::AppError;
use crate::state::AppState;
use chrono::Utc;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub target_os: String,
    pub environment: String,
    pub timestamp: String,
}

#[derive(Debug, Serialize)]
pub struct HealthStatus {
    pub status: String,
    pub db_connected: bool,
    pub session_count: u64,
    pub message: String,
}

#[tauri::command]
pub fn get_app_info() -> Result<AppInfo, AppError> {
    Ok(AppInfo {
        name: "Personal Desktop Hub".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        target_os: std::env::consts::OS.to_string(),
        environment: "Arch Linux / KDE Plasma / Wayland".to_string(),
        timestamp: Utc::now().to_rfc3339(),
    })
}

#[tauri::command]
pub fn check_health(state: State<'_, AppState>) -> Result<HealthStatus, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let session_count = db.count_sessions()?;

    Ok(HealthStatus {
        status: "healthy".to_string(),
        db_connected: true,
        session_count,
        message: "Phase 1 Desktop Foundation fully operational".to_string(),
    })
}
