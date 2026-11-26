use crate::error::AppError;
use crate::services::ai::types::{InferenceRequest, InferenceResponse, OllamaStatus};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::async_runtime::Mutex;

pub const DEFAULT_OLLAMA_ENDPOINT: &str = "http://127.0.0.1:11434";
pub const DEFAULT_OLLAMA_MODEL: &str = "qwen3.5:0.8b";
pub const DEFAULT_MIN_MEMORY_MB: u64 = 1024; // 1 GB safety buffer
pub const DEFAULT_CONTEXT_TOKENS: u32 = 4096;
pub const DEFAULT_TIMEOUT_SECS: u64 = 60;

#[derive(Clone)]
pub struct OllamaService {
    endpoint: String,
    model: String,
    min_memory_mb: u64,
    client: Client,
    inference_lock: Arc<Mutex<()>>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    models: Option<Vec<OllamaModelEntry>>,
}

#[derive(Debug, Deserialize)]
struct OllamaModelEntry {
    name: String,
}

#[derive(Debug, Serialize)]
struct OllamaGenerateRequestBody<'a> {
    model: &'a str,
    prompt: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<&'a str>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<&'a str>,
    keep_alive: &'a str,
    options: OllamaInferenceOptions,
}

#[derive(Debug, Serialize)]
struct OllamaInferenceOptions {
    num_ctx: u32,
    num_predict: u32,
    temperature: f32,
}

#[derive(Debug, Deserialize)]
struct OllamaGenerateResponseBody {
    #[serde(default)]
    response: String,
    #[serde(default)]
    thinking: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    total_duration: Option<u64>,
}

impl Default for OllamaService {
    fn default() -> Self {
        Self::new(
            DEFAULT_OLLAMA_ENDPOINT,
            DEFAULT_OLLAMA_MODEL,
            DEFAULT_MIN_MEMORY_MB,
        )
    }
}

impl OllamaService {
    pub fn new(endpoint: &str, model: &str, min_memory_mb: u64) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .build()
            .unwrap_or_default();

        Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            model: model.to_string(),
            min_memory_mb,
            client,
            inference_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Read MemAvailable from /proc/meminfo on Linux systems.
    pub fn get_available_memory_mb() -> u64 {
        if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                if line.starts_with("MemAvailable:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let Ok(kb) = parts[1].parse::<u64>() {
                            return kb / 1024;
                        }
                    }
                }
            }
        }
        // Fallback for non-Linux or test environments
        4096
    }

    /// Check whether Ollama service is reachable, model is present, and RAM is sufficient.
    pub async fn check_status(&self) -> OllamaStatus {
        let avail_mem = Self::get_available_memory_mb();
        let memory_sufficient = avail_mem >= self.min_memory_mb;

        let tags_url = format!("{}/api/tags", self.endpoint);
        let resp = match self
            .client
            .get(&tags_url)
            .timeout(Duration::from_secs(3))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return OllamaStatus {
                    available: false,
                    model_installed: false,
                    model_name: self.model.clone(),
                    available_memory_mb: avail_mem,
                    memory_sufficient,
                    installed_models: vec![],
                    endpoint: self.endpoint.clone(),
                    error_message: Some(format!(
                        "Ollama daemon unreachable at {}: {}",
                        self.endpoint, e
                    )),
                }
            }
        };

        if !resp.status().is_success() {
            return OllamaStatus {
                available: false,
                model_installed: false,
                model_name: self.model.clone(),
                available_memory_mb: avail_mem,
                memory_sufficient,
                installed_models: vec![],
                endpoint: self.endpoint.clone(),
                error_message: Some(format!(
                    "Ollama HTTP returned error status: {}",
                    resp.status()
                )),
            };
        }

        let parsed: OllamaTagsResponse = match resp.json().await {
            Ok(p) => p,
            Err(e) => {
                return OllamaStatus {
                    available: true,
                    model_installed: false,
                    model_name: self.model.clone(),
                    available_memory_mb: avail_mem,
                    memory_sufficient,
                    installed_models: vec![],
                    endpoint: self.endpoint.clone(),
                    error_message: Some(format!("Failed to parse models response: {}", e)),
                }
            }
        };

        let installed_models: Vec<String> = parsed
            .models
            .unwrap_or_default()
            .into_iter()
            .map(|m| m.name)
            .collect();

        let model_installed = installed_models
            .iter()
            .any(|m| m == &self.model || m.starts_with(&format!("{}:", self.model)));

        OllamaStatus {
            available: true,
            model_installed,
            model_name: self.model.clone(),
            available_memory_mb: avail_mem,
            memory_sufficient,
            installed_models,
            endpoint: self.endpoint.clone(),
            error_message: None,
        }
    }

    /// Performs serialized, memory-guarded inference against the local Ollama instance.
    pub async fn generate(&self, req: InferenceRequest) -> Result<InferenceResponse, AppError> {
        // 1. Serialize inference execution to ensure only one runs at a time
        let _guard = self.inference_lock.lock().await;

        // 2. Check available memory
        let avail_mem = Self::get_available_memory_mb();
        if avail_mem < self.min_memory_mb {
            return Err(AppError::System(format!(
                "Available memory ({} MB) is below safe threshold ({} MB). Inference deferred to safeguard desktop environment.",
                avail_mem, self.min_memory_mb
            )));
        }

        let start_time = Instant::now();
        let generate_url = format!("{}/api/generate", self.endpoint);

        let body = OllamaGenerateRequestBody {
            model: &self.model,
            prompt: &req.prompt,
            system: req.system_prompt.as_deref(),
            stream: false,
            format: if req.json_format { Some("json") } else { None },
            keep_alive: "5m", // Unload from memory after 5 minutes of inactivity
            options: OllamaInferenceOptions {
                num_ctx: DEFAULT_CONTEXT_TOKENS,
                num_predict: req.max_tokens.unwrap_or(1024),
                temperature: req.temperature.unwrap_or(0.2),
            },
        };

        let resp = self
            .client
            .post(&generate_url)
            .json(&body)
            .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .send()
            .await
            .map_err(|e| AppError::System(format!("Ollama inference request failed: {}", e)))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = resp.text().await.unwrap_or_default();
            return Err(AppError::System(format!(
                "Ollama inference returned HTTP {}: {}",
                status, err_text
            )));
        }

        let resp_body: OllamaGenerateResponseBody = resp
            .json()
            .await
            .map_err(|e| AppError::System(format!("Malformed response from Ollama: {}", e)))?;

        let duration_ms = start_time.elapsed().as_millis() as u64;

        let final_response = if resp_body.response.trim().is_empty() {
            resp_body.thinking.unwrap_or_default()
        } else {
            resp_body.response
        };

        Ok(InferenceResponse {
            response: final_response,
            provenance: "local_model".to_string(),
            duration_ms,
            model_used: self.model.clone(),
        })
    }
}
