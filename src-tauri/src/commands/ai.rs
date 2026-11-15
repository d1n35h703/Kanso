use crate::services::ai::{
    GeneratedProposal, InferenceRequest, InferenceResponse, OllamaStatus, ProposalEngine,
    ProposalGenerationInput,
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
