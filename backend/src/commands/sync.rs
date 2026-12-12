use crate::credentials::{CredentialStore, KEY_SYNC_BEARER_TOKEN, KEY_SYNC_BRIDGE_URL};
use crate::db::sync_outbox::OutboxMutationRecord;
use crate::error::AppError;
use crate::services::ai::{AutoSortSummary, InboxClassifier};
use crate::services::sync::{
    ActiveConflictRecord, ConflictResolutionResult, ConvertCaptureResult, EntitySyncSummary,
    ResolveConflictInput, SyncClient, SyncEngine, SyncInboxItem, SyncStateInfo, SyncSummary,
};
use crate::state::AppState;
use std::path::PathBuf;
use tauri::State;

fn resolve_lock_path(db_path: &PathBuf) -> PathBuf {
    if let Some(parent) = db_path.parent() {
        parent.join("sync.lock")
    } else {
        PathBuf::from("sync.lock")
    }
}

fn validate_bridge_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| AppError::Validation("Invalid sync bridge URL".to_string()))?;
    match parsed.scheme() {
        "https" => Ok(trimmed.to_string()),
        "http" => {
            let host = parsed.host_str().unwrap_or("");
            if host == "localhost" || host == "127.0.0.1" || host == "::1" {
                Ok(trimmed.to_string())
            } else {
                Err(AppError::Validation(
                    "Plaintext HTTP sync bridge is only permitted for localhost".to_string(),
                ))
            }
        }
        _ => Err(AppError::Validation(
            "Sync bridge URL must use https (or http for localhost)".to_string(),
        )),
    }
}

fn resolve_sync_credentials() -> Result<(String, String), AppError> {
    let raw_url = std::env::var("SYNC_BRIDGE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            CredentialStore::get_secret(KEY_SYNC_BRIDGE_URL)
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| "http://localhost:8787".to_string());

    let bridge_url = validate_bridge_url(&raw_url)?;

    let bearer_token = std::env::var("SYNC_BEARER_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            CredentialStore::get_secret(KEY_SYNC_BEARER_TOKEN)
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_default();

    Ok((bridge_url, bearer_token))
}

#[tauri::command]
pub async fn sync_now(state: State<'_, AppState>) -> Result<SyncSummary, AppError> {
    let (bridge_url, bearer_token) = resolve_sync_credentials()?;
    let lock_path = resolve_lock_path(&state.db_path);

    let client = SyncClient::new(bridge_url, bearer_token, Some("laptop-main".into()));
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine
        .sync_cycle(&state.db, 50, 20)
        .await
        .map_err(|e| AppError::System(format!("Sync error: {}", e)))?;

    Ok(summary)
}

#[tauri::command]
pub fn get_sync_status(state: State<'_, AppState>) -> Result<SyncStateInfo, AppError> {
    let lock_path = resolve_lock_path(&state.db_path);
    let client = SyncClient::new("http://localhost:8787".into(), "".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let info = engine
        .get_status_info(db_guard.connection())
        .map_err(AppError::Database)?;

    Ok(info)
}

#[tauri::command]
pub fn list_sync_inbox(
    review_status: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<SyncInboxItem>, AppError> {
    let db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let items = SyncEngine::list_inbox(
        db_guard.connection(),
        review_status.as_deref(),
        limit.unwrap_or(50),
    )
    .map_err(AppError::Database)?;

    Ok(items)
}

#[tauri::command]
pub fn update_sync_inbox_item(
    source: String,
    external_id: String,
    review_status: String,
    user_notes: Option<String>,
    user_tags: Option<String>,
    state: State<'_, AppState>,
) -> Result<bool, AppError> {
    let db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    SyncEngine::update_inbox_review(
        db_guard.connection(),
        &source,
        &external_id,
        &review_status,
        user_notes.as_deref(),
        user_tags.as_deref(),
    )
}

#[tauri::command]
pub fn clear_inbox_history(state: State<'_, AppState>) -> Result<usize, AppError> {
    let db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    SyncEngine::clear_inbox_history(db_guard.connection()).map_err(AppError::Database)
}

#[tauri::command]
pub async fn auto_sort_inbox(state: State<'_, AppState>) -> Result<AutoSortSummary, AppError> {
    let client = crate::commands::ai::resolve_openrouter_client(&state)?;
    InboxClassifier::auto_sort_pending(&state.db, client.as_ref()).await
}

#[tauri::command]
pub async fn convert_capture_to_entity(
    source: String,
    external_id: String,
    entity_type: String,
    mut entity_data: serde_json::Value,
    user_notes: Option<String>,
    user_tags: Option<String>,
    state: State<'_, AppState>,
) -> Result<ConvertCaptureResult, AppError> {
    let openrouter = crate::commands::ai::resolve_openrouter_client(&state)
        .ok()
        .flatten();
    crate::metadata::enrich_entity_data(&entity_type, &mut entity_data, openrouter.as_ref()).await;
    let mut db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    SyncEngine::convert_capture(
        db_guard.connection_mut(),
        &source,
        &external_id,
        &entity_type,
        entity_data,
        user_notes.as_deref(),
        user_tags.as_deref(),
    )
}

#[tauri::command]
pub async fn sync_entities_now(state: State<'_, AppState>) -> Result<EntitySyncSummary, AppError> {
    let (bridge_url, bearer_token) = resolve_sync_credentials()?;
    let lock_path = resolve_lock_path(&state.db_path);

    let client = SyncClient::new(bridge_url, bearer_token, None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine
        .sync_entities_cycle(&state.db)
        .await
        .map_err(|e| AppError::System(format!("Entity sync error: {}", e)))?;

    Ok(summary)
}

#[tauri::command]
pub fn list_sync_conflicts(
    state: State<'_, AppState>,
) -> Result<Vec<ActiveConflictRecord>, AppError> {
    let db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let conflicts =
        SyncEngine::list_active_conflicts(db_guard.connection()).map_err(AppError::Database)?;
    Ok(conflicts)
}

#[tauri::command]
pub fn list_sync_outbox(
    status: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<OutboxMutationRecord>, AppError> {
    let db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let items =
        crate::db::sync_outbox::list_outbox(db_guard.connection(), status.as_deref(), limit)?;
    Ok(items)
}

#[tauri::command]
pub fn resolve_sync_conflict(
    input: ResolveConflictInput,
    state: State<'_, AppState>,
) -> Result<ConflictResolutionResult, AppError> {
    let mut db_guard = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    let conn = db_guard.connection_mut();
    conn.execute_batch("SAVEPOINT sp_resolve_sync_conflict;")?;
    match crate::services::sync::resolve_conflict_in_tx(conn, input) {
        Ok(result) => {
            conn.execute_batch("RELEASE sp_resolve_sync_conflict;")?;
            Ok(result)
        }
        Err(e) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO sp_resolve_sync_conflict; RELEASE sp_resolve_sync_conflict;",
            );
            Err(e)
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SyncBridgeConfig {
    pub bridge_url: Option<String>,
    pub has_bearer_token: bool,
    pub is_configured: bool,
}

#[tauri::command]
pub fn get_sync_bridge_config_cmd() -> Result<SyncBridgeConfig, AppError> {
    let bridge_url = std::env::var("SYNC_BRIDGE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            CredentialStore::get_secret(KEY_SYNC_BRIDGE_URL)
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty())
        });

    let has_bearer_token = std::env::var("SYNC_BEARER_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .is_some()
        || CredentialStore::get_secret(KEY_SYNC_BEARER_TOKEN)
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .is_some();

    let is_configured = bridge_url.is_some() && has_bearer_token;

    Ok(SyncBridgeConfig {
        bridge_url,
        has_bearer_token,
        is_configured,
    })
}

#[tauri::command]
pub fn save_sync_bridge_config_cmd(
    bridge_url: Option<String>,
    bearer_token: Option<String>,
) -> Result<SyncBridgeConfig, AppError> {
    if let Some(url_raw) = bridge_url {
        let trimmed = url_raw.trim();
        if !trimmed.is_empty() {
            let validated = validate_bridge_url(trimmed)?;
            CredentialStore::set_secret(KEY_SYNC_BRIDGE_URL, &validated)?;
        }
    }

    if let Some(token_raw) = bearer_token {
        let trimmed = token_raw.trim();
        if !trimmed.is_empty() {
            CredentialStore::set_secret(KEY_SYNC_BEARER_TOKEN, trimmed)?;
        }
    }

    get_sync_bridge_config_cmd()
}

#[tauri::command]
pub fn delete_sync_bridge_config_cmd() -> Result<SyncBridgeConfig, AppError> {
    let _ = CredentialStore::delete_secret(KEY_SYNC_BRIDGE_URL);
    let _ = CredentialStore::delete_secret(KEY_SYNC_BEARER_TOKEN);
    get_sync_bridge_config_cmd()
}
