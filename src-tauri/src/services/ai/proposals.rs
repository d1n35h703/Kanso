use crate::error::AppError;
use crate::services::ai::heuristics::HeuristicEngine;
use crate::services::ai::ollama::OllamaService;
use crate::services::ai::types::{GeneratedProposal, InferenceRequest, ProposalGenerationInput};
use serde::Deserialize;

pub struct ProposalEngine;

#[derive(Debug, Deserialize)]
struct RawModelProposalItem {
    pub proposal_type: String,
    pub proposed_value: String,
    pub evidence_summary: Option<String>,
}

impl ProposalEngine {
    /// Generates structured proposals for a project profile using local Ollama when available,
    /// with robust heuristic fallback and strict evidence validation.
    pub async fn generate_profile_proposals(
        ollama: &OllamaService,
        input: &ProposalGenerationInput,
        ai_enabled: bool,
    ) -> Result<Vec<GeneratedProposal>, AppError> {
        // If AI is disabled or user explicitly prefers heuristics, run deterministic engine directly
        if !ai_enabled || input.prefer_heuristics {
            return Ok(HeuristicEngine::generate_proposals(input));
        }

        // Check Ollama service availability and memory safety
        let status = ollama.check_status().await;
        if !status.available || !status.model_installed || !status.memory_sufficient {
            // Graceful deterministic fallback
            return Ok(HeuristicEngine::generate_proposals(input));
        }

        // Construct structured JSON generation prompt
        let prompt = Self::build_proposal_prompt(input);
        let system_prompt = "You are a software architecture assistant in a local personal desktop hub. Analyze the repository evidence and generate structured profile update proposals. Output strictly valid JSON matching the schema. Never invent facts not supported by evidence.";

        let req = InferenceRequest {
            system_prompt: Some(system_prompt.to_string()),
            prompt,
            temperature: Some(0.1),
            max_tokens: Some(1024),
            json_format: true,
        };

        match ollama.generate(req).await {
            Ok(infer_res) => {
                match Self::parse_and_validate_model_response(&infer_res.response, input) {
                    Ok(proposals) if !proposals.is_empty() => Ok(proposals),
                    _ => {
                        // Model generated malformed JSON or unsubstantiated claims; fallback to heuristics
                        Ok(HeuristicEngine::generate_proposals(input))
                    }
                }
            }
            Err(_) => {
                // Inference failed or timed out; fallback to deterministic heuristics
                Ok(HeuristicEngine::generate_proposals(input))
            }
        }
    }

    fn build_proposal_prompt(input: &ProposalGenerationInput) -> String {
        let languages: Vec<String> = input
            .detected_languages
            .iter()
            .map(|l| format!("{} ({:.1}%)", l.language, l.percentage))
            .collect();

        format!(
            r#"Repository Name: {}
Detected Languages: {}
Detected Frameworks: {}
Discovered Dependencies: {}
Discovered Capabilities: {}
README Documentation: {}

Task: Generate 4 profile update proposals (proposal_type must be one of: "tech_stack", "capabilities", "description", "milestone_progress").
Output JSON in this exact structure:
[
  {{ "proposal_type": "tech_stack", "proposed_value": "...", "evidence_summary": "..." }},
  {{ "proposal_type": "capabilities", "proposed_value": "...", "evidence_summary": "..." }},
  {{ "proposal_type": "description", "proposed_value": "...", "evidence_summary": "..." }},
  {{ "proposal_type": "milestone_progress", "proposed_value": "...", "evidence_summary": "..." }}
]"#,
            input.repo_name,
            languages.join(", "),
            input.detected_frameworks.join(", "),
            input
                .detected_dependencies
                .iter()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
            input.inferred_capabilities.join(", "),
            input
                .readme_summary
                .as_deref()
                .unwrap_or("No documentation")
        )
    }

    fn parse_and_validate_model_response(
        raw_json: &str,
        evidence: &ProposalGenerationInput,
    ) -> Result<Vec<GeneratedProposal>, AppError> {
        let items: Vec<RawModelProposalItem> = serde_json::from_str(raw_json)
            .map_err(|e| AppError::Validation(format!("Invalid JSON from model: {}", e)))?;

        let mut validated_proposals = Vec::new();

        for item in items {
            let proposal = GeneratedProposal {
                proposal_type: item.proposal_type,
                current_value: None,
                proposed_value: item.proposed_value,
                evidence_summary: format!(
                    "[Provenance: local_model ({})] {}",
                    DEFAULT_OLLAMA_MODEL_STR,
                    item.evidence_summary
                        .unwrap_or_else(|| "Generated from repository evidence".to_string())
                ),
                provenance: "local_model".to_string(),
                confidence: 0.90,
            };

            let val_res = HeuristicEngine::validate_proposal(&proposal, evidence);
            if val_res.is_valid {
                validated_proposals.push(proposal);
            }
        }

        Ok(validated_proposals)
    }
}

const DEFAULT_OLLAMA_MODEL_STR: &str = "qwen3.5:0.8b";
