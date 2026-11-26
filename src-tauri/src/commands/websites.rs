use crate::db::websites::{
    CreateWebsiteInput, Tag, UpdateWebsiteInput, Website, WebsiteCategory, WebsiteFilter,
};
use crate::error::AppError;
use crate::metadata::{
    ExtractedWebsiteMetadata, HeuristicMetadataProvider, WebsiteMetadataProvider,
};
use crate::state::AppState;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use url::Url;

#[tauri::command]
pub fn list_websites(
    filter: WebsiteFilter,
    state: State<'_, AppState>,
) -> Result<Vec<Website>, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.list_websites(filter)
}

#[tauri::command]
pub fn get_website(id: String, state: State<'_, AppState>) -> Result<Option<Website>, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.get_website(&id)
}

#[tauri::command]
pub fn create_website(
    input: CreateWebsiteInput,
    state: State<'_, AppState>,
) -> Result<Website, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.create_website(input)
}

#[tauri::command]
pub fn update_website(
    input: UpdateWebsiteInput,
    state: State<'_, AppState>,
) -> Result<Website, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.update_website(input)
}

#[tauri::command]
pub fn delete_website(id: String, state: State<'_, AppState>) -> Result<bool, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.delete_website(&id)
}

#[tauri::command]
pub fn list_website_categories(
    state: State<'_, AppState>,
) -> Result<Vec<WebsiteCategory>, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.list_categories()
}

#[tauri::command]
pub fn create_website_category(
    name: String,
    icon: Option<String>,
    state: State<'_, AppState>,
) -> Result<WebsiteCategory, AppError> {
    let mut db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.create_category(&name, icon.as_deref())
}

#[tauri::command]
pub fn list_website_tags(state: State<'_, AppState>) -> Result<Vec<Tag>, AppError> {
    let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
    db.list_tags()
}

/// Securely opens a validated web URL in the system default browser.
///
/// Strictly enforces that the scheme must be HTTP or HTTPS to prevent arbitrary
/// shell execution, malicious local URI schemes (e.g. file://, javascript:), or command injection.
#[tauri::command]
pub fn open_website_url(url: String, app_handle: AppHandle) -> Result<(), AppError> {
    let trimmed = url.trim();
    let parsed = Url::parse(trimmed)
        .map_err(|e| AppError::InvalidUrl(format!("Cannot open invalid URL: {}", e)))?;

    let scheme = parsed.scheme().to_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(AppError::InvalidUrl(format!(
            "Refusing to open non-web protocol '{}'. Only http and https are allowed.",
            scheme
        )));
    }

    if parsed.host_str().is_none() {
        return Err(AppError::InvalidUrl("Missing hostname in URL".to_string()));
    }

    app_handle
        .opener()
        .open_url(trimmed, None::<&str>)
        .map_err(|e| AppError::System(format!("Failed to open system browser: {}", e)))?;

    Ok(())
}

/// Preview metadata extractor for URL intake
#[tauri::command]
pub fn extract_website_preview(url: String) -> Result<ExtractedWebsiteMetadata, AppError> {
    let provider = HeuristicMetadataProvider;
    provider.extract_metadata(&url)
}
