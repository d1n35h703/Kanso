use crate::services::ai::{
    AiProposalAction, AssistantEngine, ConfirmedActionResult, GeneratedProposal, InferenceRequest,
    InferenceResponse, OllamaStatus, PlatformAiStatus, PrivacyAnalysis, PrivacyGate,
    ProposalEngine, ProposalGenerationInput, RoutedInferenceResult,
};
use crate::state::AppState;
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
    state
        .ai_router
        .execute(
            &prompt,
            None,
            user_consent_for_cloud.unwrap_or(false),
            preferred_provider.as_deref(),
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
