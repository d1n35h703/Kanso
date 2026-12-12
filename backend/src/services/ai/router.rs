use crate::error::AppError;
use crate::services::ai::ollama::OllamaService;
use crate::services::ai::openrouter::OpenRouterClient;
use crate::services::ai::privacy::{PrivacyAnalysis, PrivacyGate, SensitivityLevel};
use crate::services::ai::provider::{
    CloudFreeProvider, DeterministicFallbackProvider, ProviderHealth,
};
use crate::services::ai::quota::ZeroCostQuotaManager;
use crate::services::ai::types::InferenceRequest;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutedInferenceResult {
    pub response: String,
    pub provider_used: String,
    pub provenance: String,
    pub model_used: String,
    pub privacy_analysis: PrivacyAnalysis,
    pub routing_rationale: String,
    pub duration_ms: u64,
    pub cost_inr: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformAiStatus {
    pub ollama_available: bool,
    pub ollama_model: String,
    pub ollama_memory_mb: u64,
    pub ollama_memory_sufficient: bool,
    pub cloud_provider_name: String,
    pub cloud_quota_today: u32,
    pub cloud_quota_limit: u32,
    pub cloud_quota_remaining: u32,
    pub cloud_cost_inr: f64,
    pub providers: Vec<ProviderHealth>,
}

pub struct AiRouter {
    ollama: OllamaService,
    cloud_free: CloudFreeProvider,
    deterministic: DeterministicFallbackProvider,
    quota: Arc<ZeroCostQuotaManager>,
}

impl AiRouter {
    pub fn new(ollama: OllamaService) -> Self {
        let quota = Arc::new(ZeroCostQuotaManager::default());
        let cloud_free = CloudFreeProvider::new("openrouter-free", Arc::clone(&quota), None, true);
        let deterministic = DeterministicFallbackProvider::new();

        Self {
            ollama,
            cloud_free,
            deterministic,
            quota,
        }
    }

    pub fn with_custom_quota(ollama: OllamaService, daily_limit: u32, rpm_limit: u32) -> Self {
        let quota = Arc::new(ZeroCostQuotaManager::new(daily_limit, rpm_limit));
        let cloud_free = CloudFreeProvider::new("openrouter-free", Arc::clone(&quota), None, true);
        let deterministic = DeterministicFallbackProvider::new();

        Self {
            ollama,
            cloud_free,
            deterministic,
            quota,
        }
    }

    pub fn quota(&self) -> &Arc<ZeroCostQuotaManager> {
        &self.quota
    }

    pub fn cloud_provider(&self) -> &CloudFreeProvider {
        &self.cloud_free
    }

    pub fn cloud_provider_mut(&mut self) -> &mut CloudFreeProvider {
        &mut self.cloud_free
    }

    pub async fn get_platform_status(&self) -> PlatformAiStatus {
        let ollama_status = self.ollama.check_status().await;
        let quota_status = self.quota.get_status();
        let cloud_health = self.cloud_free.check_health();
        let det_health = self.deterministic.check_health();

        let ollama_health = ProviderHealth {
            provider_name: "local_ollama".to_string(),
            available: ollama_status.available
                && ollama_status.memory_sufficient
                && ollama_status.model_installed,
            is_local: true,
            detail: if !ollama_status.available {
                "Ollama daemon not reachable".to_string()
            } else if !ollama_status.memory_sufficient {
                format!(
                    "Insufficient RAM ({} MB available, requires 1024 MB)",
                    ollama_status.available_memory_mb
                )
            } else if !ollama_status.model_installed {
                format!(
                    "Ollama reachable, but model '{}' is not installed",
                    ollama_status.model_name
                )
            } else {
                format!("Active ({})", ollama_status.model_name)
            },
        };

        PlatformAiStatus {
            ollama_available: ollama_status.available,
            ollama_model: ollama_status.model_name,
            ollama_memory_mb: ollama_status.available_memory_mb,
            ollama_memory_sufficient: ollama_status.memory_sufficient,
            cloud_provider_name: self.cloud_free.provider_name().to_string(),
            cloud_quota_today: quota_status.requests_today,
            cloud_quota_limit: quota_status.daily_limit,
            cloud_quota_remaining: quota_status.requests_remaining_today,
            cloud_cost_inr: 0.0,
            providers: vec![ollama_health, cloud_health, det_health],
        }
    }

    /// Evaluates privacy classification, user consent, local hardware, and quota to execute routed inference.
    pub async fn execute(
        &self,
        prompt: &str,
        system_prompt: Option<String>,
        user_consent_for_cloud: bool,
        preferred_provider: Option<&str>,
    ) -> Result<RoutedInferenceResult, AppError> {
        self.execute_with_cloud_client(
            prompt,
            system_prompt,
            user_consent_for_cloud,
            preferred_provider,
            None,
        )
        .await
    }

    /// Evaluates privacy classification, user consent, local hardware, and quota to execute routed inference,
    /// optionally using a live `OpenRouterClient` for `:free` cloud inference when cleared by the privacy gate.
    pub async fn execute_with_cloud_client(
        &self,
        prompt: &str,
        system_prompt: Option<String>,
        user_consent_for_cloud: bool,
        preferred_provider: Option<&str>,
        live_cloud_client: Option<&OpenRouterClient>,
    ) -> Result<RoutedInferenceResult, AppError> {
        let start = Instant::now();
        let trimmed = prompt.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Prompt cannot be empty".to_string()));
        }

        // 1. Privacy Gate Analysis (inspect both user prompt AND system_prompt)
        let mut privacy = PrivacyGate::analyze(trimmed);
        if let Some(ref sys) = system_prompt {
            let sys_trimmed = sys.trim();
            if !sys_trimmed.is_empty() {
                let sys_privacy = PrivacyGate::analyze(sys_trimmed);
                let higher_level = match (privacy.level, sys_privacy.level) {
                    (SensitivityLevel::Secret, _) | (_, SensitivityLevel::Secret) => {
                        SensitivityLevel::Secret
                    }
                    (SensitivityLevel::Private, _) | (_, SensitivityLevel::Private) => {
                        SensitivityLevel::Private
                    }
                    _ => SensitivityLevel::Public,
                };
                privacy.level = higher_level;
                for reason in sys_privacy.reasons {
                    if !privacy.reasons.contains(&reason) {
                        privacy.reasons.push(reason);
                    }
                }
                privacy.cloud_eligible_with_consent =
                    privacy.cloud_eligible_with_consent && sys_privacy.cloud_eligible_with_consent;
                privacy.cloud_eligible_without_consent = privacy.cloud_eligible_without_consent
                    && sys_privacy.cloud_eligible_without_consent;
            }
        }

        // 2. Select Provider based on Privacy, Consent, Quota, and Availability
        let pref = preferred_provider.unwrap_or("auto").to_lowercase();
        let (selected_provider, initial_rationale) = self
            .determine_routing(&privacy, user_consent_for_cloud, &pref)
            .await;

        let req = InferenceRequest {
            system_prompt,
            prompt: trimmed.to_string(),
            temperature: Some(0.2),
            max_tokens: Some(1024),
            json_format: false,
        };

        // 3. Execution with Fallback Grace
        let (resp, provider_name, model_used, provenance, final_rationale) =
            match selected_provider.as_str() {
                "cloud_free" => match self.cloud_free.generate(req.clone(), live_cloud_client).await {
                    Ok(resp) => (
                        resp.response,
                        "cloud_free".to_string(),
                        resp.model_used,
                        "cloud_free".to_string(),
                        initial_rationale,
                    ),
                    Err(e) => {
                        // Cloud failed or quota exhausted; fallback safely to local Ollama or deterministic
                        let fb_rationale = format!(
                            "Cloud generation failed ({}); falling back to local/heuristic.",
                            e
                        );
                        self.execute_fallback(&req, fb_rationale).await
                    }
                },
                "local_ollama" => match self.ollama.generate(req.clone()).await {
                    Ok(resp) => (
                        resp.response,
                        "local_ollama".to_string(),
                        resp.model_used,
                        "local_model".to_string(),
                        initial_rationale,
                    ),
                    Err(e) => {
                        // Ollama failed or unavailable; fallback to deterministic heuristic
                        let fb_resp = self.deterministic.generate(&req);
                        (
                            fb_resp.response,
                            "deterministic_fallback".to_string(),
                            fb_resp.model_used,
                            "deterministic_fallback".to_string(),
                            format!(
                                "{} (Fallback: local Ollama execution failed: {})",
                                initial_rationale, e
                            ),
                        )
                    }
                },
                _ => {
                    let fb_resp = self.deterministic.generate(&req);
                    (
                        fb_resp.response,
                        "deterministic_fallback".to_string(),
                        fb_resp.model_used,
                        "deterministic_fallback".to_string(),
                        initial_rationale,
                    )
                }
            };

        Ok(RoutedInferenceResult {
            response: resp,
            provider_used: provider_name,
            provenance,
            model_used,
            privacy_analysis: privacy,
            routing_rationale: final_rationale,
            duration_ms: start.elapsed().as_millis() as u64,
            cost_inr: 0.0,
        })
    }

    async fn determine_routing(
        &self,
        privacy: &PrivacyAnalysis,
        user_consent: bool,
        pref: &str,
    ) -> (String, String) {
        // Rule A: Secrets detected -> Cloud is unconditionally forbidden
        if privacy.level == SensitivityLevel::Secret {
            return (
                "local_ollama".to_string(),
                "Privacy Gate: Prompt contains sensitive credentials/secrets. Transmission to cloud is blocked unconditionally. Forced to local execution.".to_string(),
            );
        }

        // Rule B: Explicit Preference "cloud"
        if pref == "cloud" {
            if privacy.level == SensitivityLevel::Private && !user_consent {
                return (
                    "local_ollama".to_string(),
                    "Privacy Gate: Cloud requested but prompt contains private project data and explicit cloud consent was not granted. Routed to local Ollama.".to_string(),
                );
            }

            let quota = self.quota.get_status();
            if quota.is_exhausted || quota.is_rate_limited {
                return (
                    "local_ollama".to_string(),
                    "Cloud free quota exhausted or rate-limited. Cloud budget is ₹0; routed to local Ollama to avoid paid charges.".to_string(),
                );
            }

            return (
                "cloud_free".to_string(),
                "Cloud free tier selected based on user preference and privacy policy clearance."
                    .to_string(),
            );
        }

        // Rule C: Explicit Preference "ollama"
        if pref == "ollama" {
            let status = self.ollama.check_status().await;
            if status.available && status.memory_sufficient && status.model_installed {
                return (
                    "local_ollama".to_string(),
                    "Local Ollama selected per user preference.".to_string(),
                );
            } else {
                return (
                    "deterministic_fallback".to_string(),
                    "Local Ollama requested but unavailable, RAM insufficient, or model not installed. Falling back to deterministic engine.".to_string(),
                );
            }
        }

        // Rule D: Explicit Preference "heuristic"
        if pref == "heuristic" {
            return (
                "deterministic_fallback".to_string(),
                "Deterministic heuristic engine selected per user preference.".to_string(),
            );
        }

        // Rule E: "auto" Routing Logic
        // If private and no consent -> MUST be local
        if privacy.level == SensitivityLevel::Private && !user_consent {
            let status = self.ollama.check_status().await;
            if status.available && status.memory_sufficient && status.model_installed {
                return (
                    "local_ollama".to_string(),
                    "Auto: Private content detected and cloud consent not granted. Routed to local Ollama.".to_string(),
                );
            } else {
                return (
                    "deterministic_fallback".to_string(),
                    "Auto: Private content detected (no cloud consent) and Ollama unavailable or model missing. Routed to deterministic fallback.".to_string(),
                );
            }
        }

        // If public or consented private: check Ollama first (local-first invariant)
        let status = self.ollama.check_status().await;
        if status.available && status.memory_sufficient && status.model_installed {
            return (
                "local_ollama".to_string(),
                "Auto: Local-first policy utilized running Ollama instance.".to_string(),
            );
        }

        // Ollama unavailable: if permitted, try zero-cost cloud
        let quota = self.quota.get_status();
        if !quota.is_exhausted
            && !quota.is_rate_limited
            && (privacy.level == SensitivityLevel::Public || user_consent)
        {
            return (
                "cloud_free".to_string(),
                "Auto: Local Ollama unavailable/insufficient RAM. Routed to zero-cost free cloud tier.".to_string(),
            );
        }

        // Fallback to deterministic
        (
            "deterministic_fallback".to_string(),
            "Auto: Local Ollama and Cloud unavailable or blocked. Routed to deterministic heuristic fallback.".to_string(),
        )
    }

    async fn execute_fallback(
        &self,
        req: &InferenceRequest,
        rationale: String,
    ) -> (String, String, String, String, String) {
        if let Ok(resp) = self.ollama.generate(req.clone()).await {
            return (
                resp.response,
                "local_ollama".to_string(),
                resp.model_used,
                "local_model".to_string(),
                rationale,
            );
        }

        let fb = self.deterministic.generate(req);
        (
            fb.response,
            "deterministic_fallback".to_string(),
            fb.model_used,
            "deterministic_fallback".to_string(),
            rationale,
        )
    }
}
