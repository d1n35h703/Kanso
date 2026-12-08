use crate::error::AppError;
use crate::services::ai::types::{InferenceRequest, InferenceResponse};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const DEFAULT_OPENROUTER_MODEL: &str = "openrouter/free";
pub const OPENROUTER_CHAT_URL: &str = "https://openrouter.ai/api/v1/chat/completions";

/// Strict ₹0/month guard: only `openrouter/free` or models ending with `:free` are allowed.
pub fn is_free_openrouter_model(model: &str) -> bool {
    let trimmed = model.trim();
    if trimmed.is_empty()
        || trimmed.len() > 120
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    trimmed == "openrouter/free" || trimmed.ends_with(":free")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenRouterConfig {
    pub has_api_key: bool,
    pub model: String,
    pub auto_sort_on_sync: bool,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: &'static str,
    content: String,
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f32,
    max_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionChoiceMessage {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionChoice {
    message: ChatCompletionChoiceMessage,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatCompletionChoice>,
}

/// Thin HTTP adapter for OpenRouter `:free` chat completions.
pub struct OpenRouterClient {
    endpoint: String,
    api_key: String,
    model: String,
    http: reqwest::Client,
}

impl OpenRouterClient {
    pub fn new(api_key: String, model: Option<String>) -> Result<Self, AppError> {
        Self::with_endpoint(OPENROUTER_CHAT_URL.to_string(), api_key, model)
    }

    pub fn with_endpoint(
        endpoint: String,
        api_key: String,
        model: Option<String>,
    ) -> Result<Self, AppError> {
        let trimmed_key = api_key.trim().to_string();
        if trimmed_key.is_empty() {
            return Err(AppError::Validation(
                "OpenRouter API key is not configured".to_string(),
            ));
        }

        let resolved_model = model
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| DEFAULT_OPENROUTER_MODEL.to_string());

        if !is_free_openrouter_model(&resolved_model) {
            return Err(AppError::Validation(format!(
                "Model '{}' is not permitted. Only 'openrouter/free' or ':free' models are allowed (strict ₹0/month budget).",
                resolved_model
            )));
        }

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| AppError::System(format!("Failed to build HTTP client: {}", e)))?;

        Ok(Self {
            endpoint,
            api_key: trimmed_key,
            model: resolved_model,
            http,
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Sends a classification prompt and returns the stripped JSON text from the model.
    /// Bounded to at most 1 retry on transient 5xx/network errors; fails immediately on 401/403/429.
    pub async fn chat_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, AppError> {
        let messages = vec![
            ChatMessage {
                role: "system",
                content: system_prompt.to_string(),
            },
            ChatMessage {
                role: "user",
                content: user_prompt.to_string(),
            },
        ];
        let content = self.send_chat(messages, 0.1, 300).await?;
        Ok(strip_json_fences(&content))
    }

    /// General-purpose chat completion for `AiRouter` routed prompts (strictly `:free` models).
    pub async fn chat(&self, req: &InferenceRequest) -> Result<InferenceResponse, AppError> {
        let start = Instant::now();
        let mut messages = Vec::with_capacity(2);
        if let Some(ref sys) = req.system_prompt {
            if !sys.trim().is_empty() {
                messages.push(ChatMessage {
                    role: "system",
                    content: sys.clone(),
                });
            }
        }
        messages.push(ChatMessage {
            role: "user",
            content: req.prompt.clone(),
        });

        let temperature = req.temperature.unwrap_or(0.2);
        let max_tokens = req.max_tokens.unwrap_or(1024);
        let raw = self.send_chat(messages, temperature, max_tokens).await?;
        let response = if req.json_format {
            strip_json_fences(&raw)
        } else {
            raw
        };

        Ok(InferenceResponse {
            response,
            provenance: "cloud_free".to_string(),
            duration_ms: start.elapsed().as_millis() as u64,
            model_used: self.model.clone(),
        })
    }

    async fn send_chat(
        &self,
        messages: Vec<ChatMessage>,
        temperature: f32,
        max_tokens: u32,
    ) -> Result<String, AppError> {
        let payload = ChatCompletionRequest {
            model: self.model.clone(),
            messages,
            temperature,
            max_tokens,
        };

        let mut last_err = String::new();
        for attempt in 0..=1 {
            let response = self
                .http
                .post(&self.endpoint)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("HTTP-Referer", "https://personal-desktop-hub.local")
                .header("X-Title", "Personal Desktop Hub")
                .json(&payload)
                .send()
                .await;

            match response {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        let parsed: ChatCompletionResponse = resp.json().await.map_err(|e| {
                            AppError::System(format!("Invalid OpenRouter response JSON: {}", e))
                        })?;
                        let content = parsed
                            .choices
                            .into_iter()
                            .next()
                            .and_then(|c| c.message.content)
                            .unwrap_or_default();
                        return Ok(content);
                    }

                    if status.as_u16() == 429 {
                        return Err(AppError::System(
                            "OpenRouter free rate limit reached. Unsure messages left in Inbox for later."
                                .to_string(),
                        ));
                    }
                    if status.as_u16() == 401 || status.as_u16() == 403 {
                        return Err(AppError::Validation(
                            "OpenRouter API key was rejected (401/403). Please check Settings."
                                .to_string(),
                        ));
                    }

                    let body_snippet = resp
                        .text()
                        .await
                        .unwrap_or_default()
                        .chars()
                        .take(180)
                        .collect::<String>();
                    last_err = format!("OpenRouter HTTP {}: {}", status.as_u16(), body_snippet);

                    // Only retry once on 5xx server errors
                    if !status.is_server_error() || attempt == 1 {
                        return Err(AppError::System(last_err));
                    }
                }
                Err(e) => {
                    last_err = format!("OpenRouter request failed: {}", e);
                    if attempt == 1 {
                        return Err(AppError::System(last_err));
                    }
                }
            }

            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        Err(AppError::System(last_err))
    }
}

/// Strips optional markdown code fences (```json ... ```) and extracts the outer JSON object if wrapped in prose.
pub fn strip_json_fences(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_fences = if let Some(rest) = trimmed.strip_prefix("```") {
        let rest = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest);
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    };

    if let (Some(start), Some(end)) = (without_fences.find('{'), without_fences.rfind('}')) {
        if end >= start {
            return without_fences[start..=end].to_string();
        }
    }
    without_fences.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_free_models_only() {
        assert!(is_free_openrouter_model("openrouter/free"));
        assert!(is_free_openrouter_model("meta-llama/llama-3.3-70b-instruct:free"));
        assert!(is_free_openrouter_model("google/gemma-3-27b-it:free"));
        assert!(!is_free_openrouter_model("openai/gpt-4o"));
        assert!(!is_free_openrouter_model("anthropic/claude-3.5-sonnet"));
        assert!(!is_free_openrouter_model(""));
        assert!(!is_free_openrouter_model("bad model:free"));
    }

    #[test]
    fn strips_fenced_and_wrapped_json() {
        let fenced = "```json\n{\"entity_type\": \"movie\"}\n```";
        assert_eq!(strip_json_fences(fenced), "{\"entity_type\": \"movie\"}");

        let prose = "Sure! Here is the JSON:\n{\"entity_type\": \"book\"}\nHope that helps.";
        assert_eq!(strip_json_fences(prose), "{\"entity_type\": \"book\"}");
    }
}
