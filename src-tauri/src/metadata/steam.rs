use crate::error::AppError;
use crate::metadata::cache::{check_rate_limit, GLOBAL_METADATA_CACHE};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const DEFAULT_STEAM_BASE_URL: &str = "https://store.steampowered.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameMetadataItem {
    pub steam_appid: i64,
    pub title: String,
    pub release_year: Option<i64>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub description: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub provider: String,
}

#[derive(Debug, Deserialize)]
struct SteamStoreSearchResponse {
    items: Option<Vec<SteamStoreItem>>,
}

#[derive(Debug, Deserialize)]
struct SteamStoreItem {
    id: i64,
    name: String,
    #[allow(dead_code)]
    tiny_image: Option<String>,
}

pub struct SteamService;

impl SteamService {
    pub async fn search_games(query: &str) -> Result<Vec<GameMetadataItem>, AppError> {
        Self::search_games_with_options(DEFAULT_STEAM_BASE_URL, query).await
    }

    pub async fn search_games_with_options(
        base_url: &str,
        query: &str,
    ) -> Result<Vec<GameMetadataItem>, AppError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let cache_key = format!("steam:game:{}", trimmed.to_lowercase());

        // 1. Check local cache
        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Some(cached_json) = cache.get(&cache_key) {
                if let Ok(items) = serde_json::from_str::<Vec<GameMetadataItem>>(&cached_json) {
                    return Ok(items);
                }
            }
        }

        // 2. Enforce zero-cost rate limiting
        check_rate_limit("steam")?;

        // 3. Dispatch request
        let clean_base = base_url.trim_end_matches('/');
        let encoded_query =
            url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
        let url = format!(
            "{}/api/storesearch/?term={}&l=english&cc=US",
            clean_base, encoded_query
        );

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))?;

        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .header(
                "User-Agent",
                "Kanso/0.2 (https://github.com/d1n35h703/Kanso)",
            )
            .send()
            .await
            .map_err(|e| AppError::System(format!("Steam network request failed: {}", e)))?;

        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::System(
                "Steam rate limit exceeded. Retry later.".to_string(),
            ));
        } else if !resp.status().is_success() {
            return Err(AppError::System(format!(
                "Steam API returned error: HTTP {}",
                resp.status()
            )));
        }

        let body = resp
            .json::<SteamStoreSearchResponse>()
            .await
            .map_err(|e| AppError::System(format!("Steam JSON parse error: {}", e)))?;

        let items: Vec<GameMetadataItem> = body
            .items
            .unwrap_or_default()
            .into_iter()
            .take(6)
            .map(|item| {
                // Steam CDN header image
                let artwork_url = Some(format!(
                    "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{}/header.jpg",
                    item.id
                ));

                GameMetadataItem {
                    steam_appid: item.id,
                    title: item.name,
                    release_year: None,
                    developer: None,
                    publisher: None,
                    description: None,
                    remote_artwork_url: artwork_url,
                    provider: "steam".to_string(),
                }
            })
            .collect();

        // Cache result for 24 hours
        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Ok(json_str) = serde_json::to_string(&items) {
                cache.insert(cache_key, json_str, Duration::from_secs(86400));
            }
        }

        Ok(items)
    }
}
