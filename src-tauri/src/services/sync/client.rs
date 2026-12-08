use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SyncClientError {
    #[error("Authentication failed: invalid or unauthorized token")]
    Unauthorized,

    #[error("Forbidden: access denied")]
    Forbidden,

    #[error("Bad request from sync client: {0}")]
    BadRequest(String),

    #[error("Server returned error (HTTP {status}): {message}")]
    ServerError { status: u16, message: String },

    #[error("Network I/O error connecting to sync bridge: {0}")]
    Network(String),

    #[error("Malformed JSON response from sync bridge: {0}")]
    MalformedJson(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureDto {
    pub seq: i64,
    pub source: String,
    pub external_id: String,
    pub payload: serde_json::Value,
    pub received_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullResponse {
    pub captures: Vec<CaptureDto>,
    pub after: i64,
    pub limit: i64,
    pub server_head_seq: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmRequest {
    pub consumer_id: String,
    pub confirmed_seq: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmResponse {
    pub consumer_id: String,
    pub confirmed_seq: i64,
    pub confirmed_at: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushMutationDto {
    pub mutation_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub operation: String,
    pub base_version: u64,
    pub version: u64,
    pub sync_hash: String,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushRequest {
    pub device_id: String,
    pub mutations: Vec<PushMutationDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushSuccessResponse {
    pub status: String,
    pub applied_mutation_ids: Vec<String>,
    pub server_head_mutation_seq: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictDetail {
    pub mutation_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub client_base_version: u64,
    pub server_current_version: u64,
    pub server_last_device_id: String,
    pub server_payload: serde_json::Value,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushConflictResponse {
    pub status: String,
    pub applied_mutation_ids: Vec<String>,
    pub conflicts: Vec<ConflictDetail>,
    pub server_head_mutation_seq: i64,
}

#[derive(Debug, Clone)]
pub enum PushResult {
    Success(PushSuccessResponse),
    Conflict(PushConflictResponse),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteMutationDto {
    pub mutation_seq: i64,
    pub mutation_id: String,
    pub device_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub operation: String,
    pub base_version: u64,
    pub version: u64,
    pub sync_hash: String,
    pub payload: serde_json::Value,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityPullResponse {
    pub captures: Option<Vec<CaptureDto>>,
    pub after: Option<i64>,
    pub limit: Option<i64>,
    pub server_head_seq: Option<i64>,
    pub has_more: Option<bool>,
    pub mutations: Vec<RemoteMutationDto>,
    pub mutations_after: i64,
    pub server_head_mutation_seq: i64,
    pub has_more_mutations: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmMutationRequest {
    pub consumer_id: String,
    pub confirmed_mutation_seq: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmMutationResponse {
    pub consumer_id: String,
    pub confirmed_mutation_seq: i64,
    pub confirmed_at: i64,
    pub status: String,
}

#[derive(Clone)]
pub struct SyncClient {
    base_url: String,
    bearer_token: String,
    consumer_id: String,
    client: reqwest::Client,
}

impl SyncClient {
    pub fn new(base_url: String, bearer_token: String, consumer_id: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            bearer_token,
            consumer_id: consumer_id.unwrap_or_else(|| "laptop-main".to_string()),
            client,
        }
    }

    pub fn consumer_id(&self) -> &str {
        &self.consumer_id
    }

    fn headers(&self) -> Result<HeaderMap, SyncClientError> {
        let mut headers = HeaderMap::new();
        let auth_val = format!("Bearer {}", self.bearer_token);
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&auth_val).map_err(|_| {
                SyncClientError::BadRequest("Invalid bearer token characters".to_string())
            })?,
        );
        headers.insert(
            "X-Consumer-Id",
            HeaderValue::from_str(&self.consumer_id).map_err(|_| {
                SyncClientError::BadRequest("Invalid consumer ID characters".to_string())
            })?,
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        Ok(headers)
    }

    pub async fn pull(&self, after: i64, limit: i64) -> Result<PullResponse, SyncClientError> {
        let url = format!(
            "{}/api/v1/sync/pull?after={}&limit={}",
            self.base_url, after, limit
        );
        let headers = self.headers()?;

        let response = self
            .client
            .get(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| SyncClientError::Network(e.to_string()))?;

        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SyncClientError::Unauthorized);
        }
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(SyncClientError::Forbidden);
        }
        if status.is_client_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::BadRequest(text));
        }
        if status.is_server_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::ServerError {
                status: status.as_u16(),
                message: text,
            });
        }

        response
            .json::<PullResponse>()
            .await
            .map_err(|e| SyncClientError::MalformedJson(e.to_string()))
    }

    pub async fn confirm(&self, confirmed_seq: i64) -> Result<ConfirmResponse, SyncClientError> {
        let url = format!("{}/api/v1/sync/confirm", self.base_url);
        let headers = self.headers()?;
        let body = ConfirmRequest {
            consumer_id: self.consumer_id.clone(),
            confirmed_seq,
        };

        let response = self
            .client
            .post(&url)
            .headers(headers)
            .json(&body)
            .send()
            .await
            .map_err(|e| SyncClientError::Network(e.to_string()))?;

        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SyncClientError::Unauthorized);
        }
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(SyncClientError::Forbidden);
        }
        if status.is_client_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::BadRequest(text));
        }
        if status.is_server_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::ServerError {
                status: status.as_u16(),
                message: text,
            });
        }

        response
            .json::<ConfirmResponse>()
            .await
            .map_err(|e| SyncClientError::MalformedJson(e.to_string()))
    }

    pub async fn push_mutations(
        &self,
        device_id: &str,
        mutations: &[PushMutationDto],
    ) -> Result<PushResult, SyncClientError> {
        let url = format!("{}/api/v1/sync/push", self.base_url);
        let headers = self.headers()?;
        let body = PushRequest {
            device_id: device_id.to_string(),
            mutations: mutations.to_vec(),
        };

        let response = self
            .client
            .post(&url)
            .headers(headers)
            .json(&body)
            .send()
            .await
            .map_err(|e| SyncClientError::Network(e.to_string()))?;

        let status = response.status();
        if status == reqwest::StatusCode::OK {
            let success_res = response
                .json::<PushSuccessResponse>()
                .await
                .map_err(|e| SyncClientError::MalformedJson(e.to_string()))?;
            return Ok(PushResult::Success(success_res));
        }

        if status == reqwest::StatusCode::CONFLICT {
            let conflict_res = response
                .json::<PushConflictResponse>()
                .await
                .map_err(|e| SyncClientError::MalformedJson(e.to_string()))?;
            return Ok(PushResult::Conflict(conflict_res));
        }

        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SyncClientError::Unauthorized);
        }
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(SyncClientError::Forbidden);
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::ServerError {
                status: 429,
                message: format!("Quota exhausted: {}", text),
            });
        }
        if status.is_client_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::BadRequest(text));
        }
        if status.is_server_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::ServerError {
                status: status.as_u16(),
                message: text,
            });
        }

        let text = response.text().await.unwrap_or_default();
        Err(SyncClientError::BadRequest(text))
    }

    pub async fn pull_mutations(
        &self,
        device_id: &str,
        mutations_after: i64,
        limit: i64,
    ) -> Result<EntityPullResponse, SyncClientError> {
        let url = format!("{}/api/v1/sync/pull", self.base_url);
        let headers = self.headers()?;

        let response = self
            .client
            .get(&url)
            .query(&[
                ("mutations_after", mutations_after.to_string()),
                ("mutations_limit", limit.to_string()),
                ("device_id", device_id.to_string()),
            ])
            .headers(headers)
            .send()
            .await
            .map_err(|e| SyncClientError::Network(e.to_string()))?;

        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SyncClientError::Unauthorized);
        }
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(SyncClientError::Forbidden);
        }
        if status.is_client_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::BadRequest(text));
        }
        if status.is_server_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::ServerError {
                status: status.as_u16(),
                message: text,
            });
        }

        response
            .json::<EntityPullResponse>()
            .await
            .map_err(|e| SyncClientError::MalformedJson(e.to_string()))
    }

    pub async fn confirm_mutation(
        &self,
        device_id: &str,
        confirmed_mutation_seq: i64,
    ) -> Result<ConfirmMutationResponse, SyncClientError> {
        let url = format!("{}/api/v1/sync/confirm", self.base_url);
        let headers = self.headers()?;
        let body = ConfirmMutationRequest {
            consumer_id: device_id.to_string(),
            confirmed_mutation_seq,
        };

        let response = self
            .client
            .post(&url)
            .headers(headers)
            .json(&body)
            .send()
            .await
            .map_err(|e| SyncClientError::Network(e.to_string()))?;

        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SyncClientError::Unauthorized);
        }
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(SyncClientError::Forbidden);
        }
        if status.is_client_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::BadRequest(text));
        }
        if status.is_server_error() {
            let text = response.text().await.unwrap_or_default();
            return Err(SyncClientError::ServerError {
                status: status.as_u16(),
                message: text,
            });
        }

        response
            .json::<ConfirmMutationResponse>()
            .await
            .map_err(|e| SyncClientError::MalformedJson(e.to_string()))
    }
}
