use crate::db::backup::{
    create_backup, restore_from_backup, run_integrity_check, BackupInfo, RestoreInfo,
};
use crate::db::export_import::{
    export_full_library_json, export_library_csv, import_full_library_json, import_library_csv,
    FullLibraryExport, ImportSummary,
};
use crate::error::AppError;
use crate::state::AppState;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub fn create_database_backup_cmd(
    destination_path: Option<String>,
    confirm_overwrite: bool,
    state: State<'_, AppState>,
) -> Result<BackupInfo, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let dest_path = destination_path.as_deref().map(Path::new);
    create_backup(
        db.connection(),
        &state.db_path,
        dest_path,
        confirm_overwrite,
    )
}

#[tauri::command]
pub fn restore_database_from_backup_cmd(
    backup_path: String,
    confirm_overwrite_active_db: bool,
    state: State<'_, AppState>,
) -> Result<RestoreInfo, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    restore_from_backup(
        db.connection_mut(),
        Path::new(&backup_path),
        &state.db_path,
        confirm_overwrite_active_db,
    )
}

#[tauri::command]
pub fn export_full_library_json_cmd(
    state: State<'_, AppState>,
) -> Result<FullLibraryExport, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    export_full_library_json(db.connection())
}

#[tauri::command]
pub fn import_full_library_json_cmd(
    export_data: FullLibraryExport,
    state: State<'_, AppState>,
) -> Result<ImportSummary, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    import_full_library_json(db.connection_mut(), &export_data)
}

#[tauri::command]
pub fn export_library_csv_cmd(
    entity_type: String,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    export_library_csv(db.connection(), &entity_type)
}

#[tauri::command]
pub fn import_library_csv_cmd(
    entity_type: String,
    csv_content: String,
    state: State<'_, AppState>,
) -> Result<usize, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    import_library_csv(db.connection_mut(), &entity_type, &csv_content)
}

#[tauri::command]
pub fn run_database_integrity_check_cmd(state: State<'_, AppState>) -> Result<String, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    run_integrity_check(db.connection())
}
