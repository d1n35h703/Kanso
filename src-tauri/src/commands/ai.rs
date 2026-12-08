use crate::credentials::{CredentialStore, KEY_OPENROUTER_API_KEY};
use crate::error::AppError;
use crate::services::ai::{
    is_free_openrouter_model, AiProposalAction, AssistantEngine, ConfirmedActionResult,
    GeneratedProposal, InferenceRequest, InferenceResponse, OllamaStatus, OpenRouterClient,
    OpenRouterConfig, PlatformAiStatus, PrivacyAnalysis, PrivacyGate, ProposalEngine,
    ProposalGenerationInput, RoutedInferenceResult, DEFAULT_OPENROUTER_MODEL,
};
use crate::state::AppState;
use rusqlite::OptionalExtension;
use tauri::State;

#[tauri::command]
pub async fn check_ollama_status_cmd(state: State<'_, AppState>) -> Result<OllamaStatus, String> {
    Ok(state.ollama.check_status().await)
}

#[tauri::command]
pub async fn generate_project_proposals_cmd(
    state: State<'_, AppState>,
    input: ProposalGenerationInput,
    ai_enabled: Option<bool>,
) -> Result<Vec<GeneratedProposal>, String> {
    ProposalEngine::generate_profile_proposals(&state.ollama, &input, ai_enabled.unwrap_or(true))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn test_ai_inference_cmd(
    state: State<'_, AppState>,
    prompt: String,
) -> Result<InferenceResponse, String> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return Err("Inference prompt cannot be empty".into());
    }

    let req = InferenceRequest {
        system_prompt: Some("You are a helpful assistant. Reply concisely.".to_string()),
        prompt: trimmed.to_string(),
        temperature: Some(0.2),
        max_tokens: Some(100),
        json_format: false,
    };

    state.ollama.generate(req).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_ai_platform_status_cmd(
    state: State<'_, AppState>,
) -> Result<PlatformAiStatus, String> {
    Ok(state.ai_router.get_platform_status().await)
}

#[tauri::command]
pub fn classify_text_sensitivity_cmd(text: String) -> Result<PrivacyAnalysis, String> {
    Ok(PrivacyGate::analyze(&text))
}

#[tauri::command]
pub async fn execute_routed_prompt_cmd(
    state: State<'_, AppState>,
    prompt: String,
    user_consent_for_cloud: Option<bool>,
    preferred_provider: Option<String>,
) -> Result<RoutedInferenceResult, String> {
    let live_client = resolve_openrouter_client(&state).ok().flatten();
    state
        .ai_router
        .execute_with_cloud_client(
            &prompt,
            None,
            user_consent_for_cloud.unwrap_or(false),
            preferred_provider.as_deref(),
            live_client.as_ref(),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn generate_ai_action_proposal_cmd(
    state: State<'_, AppState>,
    prompt: String,
    user_consent_for_cloud: Option<bool>,
) -> Result<AiProposalAction, String> {
    let (proposal, _) = AssistantEngine::generate_proposal(
        &state.ai_router,
        &prompt,
        user_consent_for_cloud.unwrap_or(false),
    )
    .await
    .map_err(|e| e.to_string())?;

    Ok(proposal)
}

#[tauri::command]
pub fn confirm_ai_action_proposal_cmd(
    state: State<'_, AppState>,
    proposal: AiProposalAction,
) -> Result<ConfirmedActionResult, String> {
    let mut db = state.db.lock().map_err(|e| e.to_string())?;
    let conn = db.connection_mut();

    AssistantEngine::apply_confirmed_proposal(conn, &proposal).map_err(|e| e.to_string())
}

pub(crate) fn read_openrouter_settings(conn: &rusqlite::Connection) -> (String, bool) {
    let model: String = conn
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'openrouter_model'",
            [],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()
        .filter(|m: &String| is_free_openrouter_model(m))
        .unwrap_or_else(|| DEFAULT_OPENROUTER_MODEL.to_string());

    let auto_sort: bool = conn
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'inbox_auto_sort_enabled'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .map(|v| v != "false")
        .unwrap_or(true);

    (model, auto_sort)
}

pub(crate) fn resolve_openrouter_api_key() -> Option<String> {
    std::env::var("OPENROUTER_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            CredentialStore::get_secret(KEY_OPENROUTER_API_KEY)
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty())
        })
}

pub(crate) fn resolve_openrouter_client(
    state: &AppState,
) -> Result<Option<OpenRouterClient>, AppError> {
    let api_key = match resolve_openrouter_api_key() {
        Some(k) => k,
        None => return Ok(None),
    };

    let model = {
        let db = state.db.lock().map_err(|_| AppError::LockPoisoned)?;
        let (m, _) = read_openrouter_settings(db.connection());
        m
    };

    Ok(Some(OpenRouterClient::new(api_key, Some(model))?))
}

#[tauri::command]
pub fn get_openrouter_config_cmd(state: State<'_, AppState>) -> Result<OpenRouterConfig, String> {
    let has_api_key = resolve_openrouter_api_key().is_some();

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let (model, auto_sort_on_sync) = read_openrouter_settings(db.connection());

    Ok(OpenRouterConfig {
        has_api_key,
        model,
        auto_sort_on_sync,
    })
}

#[tauri::command]
pub fn set_openrouter_config_cmd(
    state: State<'_, AppState>,
    model: Option<String>,
    auto_sort_on_sync: Option<bool>,
) -> Result<OpenRouterConfig, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let conn = db.connection();

    if let Some(m) = model {
        let trimmed = m.trim();
        if !is_free_openrouter_model(trimmed) {
            return Err(format!(
                "Model '{}' is not allowed. Only 'openrouter/free' or ':free' models are permitted (strict ₹0/month budget).",
                trimmed
            ));
        }
        conn.execute(
            "INSERT INTO app_metadata (key, value) VALUES ('openrouter_model', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [trimmed],
        )
        .map_err(|e| e.to_string())?;
    }

    if let Some(enabled) = auto_sort_on_sync {
        let val = if enabled { "true" } else { "false" };
        conn.execute(
            "INSERT INTO app_metadata (key, value) VALUES ('inbox_auto_sort_enabled', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [val],
        )
        .map_err(|e| e.to_string())?;
    }

    let (resolved_model, resolved_auto_sort) = read_openrouter_settings(conn);
    let has_api_key = resolve_openrouter_api_key().is_some();

    Ok(OpenRouterConfig {
        has_api_key,
        model: resolved_model,
        auto_sort_on_sync: resolved_auto_sort,
    })
}
