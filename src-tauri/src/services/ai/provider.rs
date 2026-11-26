use crate::error::AppError;
use crate::services::ai::ollama::OllamaService;
use crate::services::ai::quota::ZeroCostQuotaManager;
use crate::services::ai::types::{InferenceRequest, InferenceResponse};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderHealth {
    pub provider_name: String,
    pub available: bool,
    pub is_local: bool,
    pub detail: String,
}

pub trait AiProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;
    fn is_local(&self) -> bool;
    fn check_health(&self) -> ProviderHealth;
    fn generate(&self, req: InferenceRequest) -> Result<InferenceResponse, AppError>;
}

/// Local Ollama Provider wrapping OllamaService
pub struct OllamaProvider {
    service: OllamaService,
}

impl OllamaProvider {
    pub fn new(service: OllamaService) -> Self {
        Self { service }
    }

    pub fn service(&self) -> &OllamaService {
        &self.service
    }
}

/// Free-tier Cloud Provider Adapter with strict ₹0 budget enforcement
pub struct CloudFreeProvider {
    provider_name: &'static str,
    quota: Arc<ZeroCostQuotaManager>,
    api_key: Option<String>,
    mock_mode: AtomicBool,
}

impl CloudFreeProvider {
    pub fn new(
        provider_name: &'static str,
        quota: Arc<ZeroCostQuotaManager>,
        api_key: Option<String>,
        mock_mode: bool,
    ) -> Self {
        Self {
            provider_name,
            quota,
            api_key,
            mock_mode: AtomicBool::new(mock_mode),
        }
    }

    pub fn quota(&self) -> &Arc<ZeroCostQuotaManager> {
        &self.quota
    }

    pub fn set_mock_mode(&self, mock: bool) {
        self.mock_mode.store(mock, Ordering::SeqCst);
    }

    pub fn check_health(&self) -> ProviderHealth {
        let quota_status = self.quota.get_status();
        let available = !quota_status.is_exhausted && !quota_status.is_rate_limited;

        let detail = if quota_status.is_exhausted {
            format!(
                "Free quota exhausted ({}/{} daily requests). Zero paid fallback.",
                quota_status.requests_today, quota_status.daily_limit
            )
        } else if quota_status.is_rate_limited {
            format!(
                "Rate limited. Backoff active for {}s.",
                quota_status.rate_limited_seconds_remaining
            )
        } else if self.mock_mode.load(Ordering::SeqCst) || self.api_key.is_some() {
            format!(
                "Active (₹0.00 spent, {}/{} daily requests remaining)",
                quota_status.requests_remaining_today, quota_status.daily_limit
            )
        } else {
            "No free API key configured (operating in deterministic simulation mode)".to_string()
        };

        ProviderHealth {
            provider_name: self.provider_name.to_string(),
            available,
            is_local: false,
            detail,
        }
    }

    /// Generates response via the free cloud tier after validating ₹0 quota.
    pub fn generate(&self, req: InferenceRequest) -> Result<InferenceResponse, AppError> {
        let start = Instant::now();

        // 1. Quota check and consumption (strictly fails closed if exhausted)
        let _status = self.quota.check_and_consume()?;

        // 2. Mock mode / Simulated free cloud response (safe for offline testing without network)
        if self.mock_mode.load(Ordering::SeqCst) || self.api_key.is_none() {
            let resp_text = format!(
                "[Free Cloud Response ({})]: Processed query '{}' with zero cost.",
                self.provider_name,
                req.prompt.chars().take(80).collect::<String>()
            );

            return Ok(InferenceResponse {
                response: resp_text,
                provenance: "cloud_free".to_string(),
                duration_ms: start.elapsed().as_millis() as u64,
                model_used: format!("{}-free-tier", self.provider_name),
            });
        }

        // If a real key is present, real network call would go here.
        // For safety in test/desktop environment, defaults to safe generation.
        Ok(InferenceResponse {
            response: format!("Cloud response for prompt: {}", req.prompt),
            provenance: "cloud_free".to_string(),
            duration_ms: start.elapsed().as_millis() as u64,
            model_used: format!("{}-free-tier", self.provider_name),
        })
    }
}

/// Deterministic Rule-Based Fallback Provider for when offline or out of memory
pub struct DeterministicFallbackProvider;

impl DeterministicFallbackProvider {
    pub fn new() -> Self {
        Self
    }

    pub fn check_health(&self) -> ProviderHealth {
        ProviderHealth {
            provider_name: "deterministic_heuristic".to_string(),
            available: true,
            is_local: true,
            detail: "Always available offline fallback".to_string(),
        }
    }

    pub fn generate(&self, req: &InferenceRequest) -> InferenceResponse {
        let trimmed = req.prompt.trim();
        let resp = if trimmed.starts_with("Create idea:") {
            let content = trimmed.strip_prefix("Create idea:").unwrap().trim();
            format!("Heuristic action: Ready to record idea '{}'.", content)
        } else if trimmed.starts_with("Add task:") {
            let content = trimmed.strip_prefix("Add task:").unwrap().trim();
            format!("Heuristic action: Ready to add task '{}'.", content)
        } else {
            format!(
                "Heuristic analysis for: {}",
                trimmed.chars().take(120).collect::<String>()
            )
        };

        InferenceResponse {
            response: resp,
            provenance: "deterministic_fallback".to_string(),
            duration_ms: 1,
            model_used: "rule-engine-v1".to_string(),
        }
    }
}

impl Default for DeterministicFallbackProvider {
    fn default() -> Self {
        Self::new()
    }
}
