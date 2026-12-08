use crate::db::ideas::{create_idea, CreateIdeaInput};
use crate::db::projects::{create_project, create_task, CreateProjectInput, CreateTaskInput};
use crate::error::AppError;
use crate::services::ai::privacy::PrivacyGate;
use crate::services::ai::router::{AiRouter, RoutedInferenceResult};
use chrono::Utc;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProposalAction {
    pub id: String,
    pub action_type: String, // "create_idea" | "create_project" | "create_task" | "information_query"
    pub title: String,
    pub summary: String,
    pub payload: serde_json::Value,
    pub status: String, // "pending" | "approved" | "rejected" | "applied"
    pub provenance: String,
    pub model_used: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmedActionResult {
    pub proposal_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub status: String,
    pub message: String,
}

pub struct AssistantEngine;

impl AssistantEngine {
    /// Generates a structured proposal from a user query without writing to the database.
    pub async fn generate_proposal(
        router: &AiRouter,
        prompt: &str,
        user_consent_for_cloud: bool,
    ) -> Result<(AiProposalAction, RoutedInferenceResult), AppError> {
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Prompt cannot be empty".into()));
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        // Check for deterministic action commands first (prefer deterministic code for simple tasks)
        if let Some(stripped) = trimmed.strip_prefix("Create idea:") {
            let content = stripped.trim();
            let proposal = AiProposalAction {
                id,
                action_type: "create_idea".to_string(),
                title: format!(
                    "Record Idea: {}",
                    content.chars().take(40).collect::<String>()
                ),
                summary: format!("Proposed new idea from prompt: \"{}\"", content),
                payload: json!({
                    "title": content.chars().take(60).collect::<String>(),
                    "raw_input": content,
                    "tags": ["ai-captured"]
                }),
                status: "pending".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                created_at: now,
            };
            let dummy_routed = RoutedInferenceResult {
                response: format!("Prepared proposal to record idea: {}", content),
                provider_used: "deterministic_intent_parser".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                privacy_analysis: PrivacyGate::analyze(trimmed),
                routing_rationale: "Deterministic intent extraction for structured action command."
                    .to_string(),
                duration_ms: 1,
                cost_inr: 0.0,
            };
            return Ok((proposal, dummy_routed));
        }

        if let Some(stripped) = trimmed.strip_prefix("Idea:") {
            let content = stripped.trim();
            let proposal = AiProposalAction {
                id,
                action_type: "create_idea".to_string(),
                title: format!(
                    "Record Idea: {}",
                    content.chars().take(40).collect::<String>()
                ),
                summary: format!("Proposed new idea: \"{}\"", content),
                payload: json!({
                    "title": content.chars().take(60).collect::<String>(),
                    "raw_input": content,
                    "tags": ["ai-captured"]
                }),
                status: "pending".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                created_at: now,
            };
            let dummy_routed = RoutedInferenceResult {
                response: format!("Prepared proposal to record idea: {}", content),
                provider_used: "deterministic_intent_parser".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                privacy_analysis: PrivacyGate::analyze(trimmed),
                routing_rationale: "Deterministic intent extraction for structured action command."
                    .to_string(),
                duration_ms: 1,
                cost_inr: 0.0,
            };
            return Ok((proposal, dummy_routed));
        }

        if let Some(stripped) = trimmed.strip_prefix("Create project:") {
            let content = stripped.trim();
            let proposal = AiProposalAction {
                id,
                action_type: "create_project".to_string(),
                title: format!(
                    "New Project: {}",
                    content.chars().take(40).collect::<String>()
                ),
                summary: format!("Proposed new project: \"{}\"", content),
                payload: json!({
                    "title": content.chars().take(60).collect::<String>(),
                    "slug": content.to_lowercase().replace(' ', "-").chars().take(30).collect::<String>(),
                    "description": content,
                    "status": "future"
                }),
                status: "pending".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                created_at: now,
            };
            let dummy_routed = RoutedInferenceResult {
                response: format!("Prepared proposal to create project: {}", content),
                provider_used: "deterministic_intent_parser".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                privacy_analysis: PrivacyGate::analyze(trimmed),
                routing_rationale: "Deterministic intent extraction for structured action command."
                    .to_string(),
                duration_ms: 1,
                cost_inr: 0.0,
            };
            return Ok((proposal, dummy_routed));
        }

        if let Some(stripped) = trimmed.strip_prefix("Add task:") {
            let content = stripped.trim();
            if content.is_empty() {
                return Err(AppError::Validation(
                    "Task title cannot be empty after 'Add task:'".to_string(),
                ));
            }
            let proposal = AiProposalAction {
                id,
                action_type: "create_task".to_string(),
                title: format!("New Task: {}", content.chars().take(40).collect::<String>()),
                summary: format!("Proposed task: \"{}\"", content),
                payload: json!({
                    "project_id": "",
                    "title": content,
                    "status": "todo",
                    "priority": "medium"
                }),
                status: "pending".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                created_at: now,
            };
            let dummy_routed = RoutedInferenceResult {
                response: format!("Prepared proposal to add task: {}", content),
                provider_used: "deterministic_intent_parser".to_string(),
                provenance: "deterministic_intent_parser".to_string(),
                model_used: "intent-engine-v1".to_string(),
                privacy_analysis: PrivacyGate::analyze(trimmed),
                routing_rationale: "Deterministic intent extraction for structured action command."
                    .to_string(),
                duration_ms: 1,
                cost_inr: 0.0,
            };
            return Ok((proposal, dummy_routed));
        }

        // Open-ended queries run through privacy-aware router
        let routed = router
            .execute(
                trimmed,
                Some("You are an intelligent desktop assistant. Analyze requests and format structured responses.".to_string()),
                user_consent_for_cloud,
                None,
            )
            .await?;

        let proposal = AiProposalAction {
            id,
            action_type: "information_query".to_string(),
            title: "Assistant Query".to_string(),
            summary: routed.response.clone(),
            payload: json!({
                "response": routed.response
            }),
            status: "pending".to_string(),
            provenance: routed.provenance.clone(),
            model_used: routed.model_used.clone(),
            created_at: now,
        };

        Ok((proposal, routed))
    }

    /// Explicit human-in-the-loop confirmation: validates proposal and executes database write transactionally.
    pub fn apply_confirmed_proposal(
        conn: &mut Connection,
        proposal: &AiProposalAction,
    ) -> Result<ConfirmedActionResult, AppError> {
        if proposal.status == "applied" {
            return Err(AppError::Validation(
                "Proposal has already been applied".into(),
            ));
        }
        if proposal.status != "pending" && proposal.status != "approved" {
            return Err(AppError::Validation(format!(
                "Cannot apply proposal with status '{}'",
                proposal.status
            )));
        }

        match proposal.action_type.as_str() {
            "create_idea" => {
                let input: CreateIdeaInput = serde_json::from_value(proposal.payload.clone())
                    .map_err(|e| {
                        AppError::Validation(format!("Invalid create_idea payload: {}", e))
                    })?;
                let record = create_idea(conn, input)?;
                Ok(ConfirmedActionResult {
                    proposal_id: proposal.id.clone(),
                    entity_type: "idea".to_string(),
                    entity_id: record.id,
                    status: "applied".to_string(),
                    message: format!("Successfully created idea '{}'", record.title),
                })
            }
            "create_project" => {
                let input: CreateProjectInput = serde_json::from_value(proposal.payload.clone())
                    .map_err(|e| {
                        AppError::Validation(format!("Invalid create_project payload: {}", e))
                    })?;
                let record = create_project(conn, input)?;
                Ok(ConfirmedActionResult {
                    proposal_id: proposal.id.clone(),
                    entity_type: "project".to_string(),
                    entity_id: record.id,
                    status: "applied".to_string(),
                    message: format!("Successfully created project '{}'", record.title),
                })
            }
            "create_task" => {
                let mut input: CreateTaskInput =
                    serde_json::from_value(proposal.payload.clone()).map_err(|e| {
                        AppError::Validation(format!("Invalid create_task payload: {}", e))
                    })?;
                if input.project_id.trim().is_empty() {
                    let fallback_project: Option<String> = conn
                        .query_row(
                            "SELECT id FROM projects WHERE status = 'current' ORDER BY updated_at DESC LIMIT 1",
                            [],
                            |r| r.get(0),
                        )
                        .ok();
                    match fallback_project {
                        Some(pid) => input.project_id = pid,
                        None => {
                            return Err(AppError::Validation(
                                "Cannot create task: no target project_id specified and no active project exists".to_string(),
                            ));
                        }
                    }
                }
                let record = create_task(conn, input)?;
                Ok(ConfirmedActionResult {
                    proposal_id: proposal.id.clone(),
                    entity_type: "task".to_string(),
                    entity_id: record.id,
                    status: "applied".to_string(),
                    message: format!("Successfully created task '{}'", record.title),
                })
            }
            "information_query" => Ok(ConfirmedActionResult {
                proposal_id: proposal.id.clone(),
                entity_type: "query".to_string(),
                entity_id: proposal.id.clone(),
                status: "acknowledged".to_string(),
                message: "Query response acknowledged.".to_string(),
            }),
            other => Err(AppError::Validation(format!(
                "Unsupported proposal action type: {}",
                other
            ))),
        }
    }
}
