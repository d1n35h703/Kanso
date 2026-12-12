use crate::services::repo_scanner::LanguageStat;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaStatus {
    pub available: bool,
    pub model_installed: bool,
    pub model_name: String,
    pub available_memory_mb: u64,
    pub memory_sufficient: bool,
    pub installed_models: Vec<String>,
    pub endpoint: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceRequest {
    pub system_prompt: Option<String>,
    pub prompt: String,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub json_format: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceResponse {
    pub response: String,
    pub provenance: String, // "local_model" or "heuristic"
    pub duration_ms: u64,
    pub model_used: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalGenerationInput {
    pub project_id: String,
    pub repository_id: String,
    pub scan_id: String,
    pub repo_name: String,
    pub detected_languages: Vec<LanguageStat>,
    pub detected_frameworks: Vec<String>,
    pub detected_dependencies: Vec<String>,
    pub readme_summary: Option<String>,
    pub inferred_capabilities: Vec<String>,
    #[serde(default)]
    pub prefer_heuristics: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedProposal {
    pub proposal_type: String, // "tech_stack", "capabilities", "description", "milestone_progress"
    pub current_value: Option<String>,
    pub proposed_value: String,
    pub evidence_summary: String,
    pub provenance: String, // "local_model" or "heuristic"
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
}
