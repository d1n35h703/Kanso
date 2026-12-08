use crate::credentials::{CredentialStore, KEY_TMDB_API_KEY};
use crate::error::AppError;
use crate::metadata::cache::{check_rate_limit, GLOBAL_METADATA_CACHE};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const DEFAULT_TMDB_BASE_URL: &str = "https://api.themoviedb.org";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovieMetadataItem {
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub release_year: Option<i64>,
    pub overview: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub rating: Option<f64>,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesMetadataItem {
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub first_air_year: Option<i64>,
    pub overview: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub rating: Option<f64>,
    pub provider: String,
}

#[derive(Debug, Deserialize)]
struct TmdbSearchResponse<T> {
    results: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct TmdbMovieResult {
    id: i64,
    title: String,
    original_title: Option<String>,
    release_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    vote_average: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct TmdbTvResult {
    id: i64,
    name: String,
    original_name: Option<String>,
    first_air_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    vote_average: Option<f64>,
}

pub struct TmdbService;

impl TmdbService {
    pub async fn search_movies(query: &str) -> Result<Vec<MovieMetadataItem>, AppError> {
        let api_key = CredentialStore::get_secret(KEY_TMDB_API_KEY)?.ok_or_else(|| {
            AppError::Validation(
                "No TMDB API key found in OS keyring. Configure it in Settings.".to_string(),
            )
        })?;

        Self::search_movies_with_options(DEFAULT_TMDB_BASE_URL, &api_key, query).await
    }

    pub async fn search_movies_with_options(
        base_url: &str,
        api_key: &str,
        query: &str,
    ) -> Result<Vec<MovieMetadataItem>, AppError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let cache_key = format!("tmdb:movie:{}", trimmed.to_lowercase());

        // 1. Check local cache
        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Some(cached_json) = cache.get(&cache_key) {
                if let Ok(items) = serde_json::from_str::<Vec<MovieMetadataItem>>(&cached_json) {
                    return Ok(items);
                }
            }
        }

        // 2. Enforce zero-cost rate limiting
        check_rate_limit("tmdb")?;

        // 3. Dispatch request (pass api_key via query builder and strip URL from network errors)
        let clean_base = base_url.trim_end_matches('/');
        let url = format!("{}/3/search/movie", clean_base);

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))?;

        let resp = client
            .get(&url)
            .query(&[
                ("api_key", api_key),
                ("query", trimmed),
                ("include_adult", "false"),
            ])
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| {
                AppError::System(format!("TMDB network request failed: {}", e.without_url()))
            })?;

        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::System(
                "TMDB rate limit exceeded. Retry later.".to_string(),
            ));
        } else if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(AppError::Validation("Invalid TMDB API key.".to_string()));
        } else if !resp.status().is_success() {
            return Err(AppError::System(format!(
                "TMDB API returned error: HTTP {}",
                resp.status()
            )));
        }

        let body = resp
            .json::<TmdbSearchResponse<TmdbMovieResult>>()
            .await
            .map_err(|e| AppError::System(format!("TMDB JSON parse error: {}", e)))?;

        let items: Vec<MovieMetadataItem> = body
            .results
            .into_iter()
            .take(6)
            .map(|r| {
                let release_year = r
                    .release_date
                    .as_deref()
                    .and_then(|d| d.split('-').next())
                    .and_then(|y| y.parse::<i64>().ok());

                let remote_artwork_url = r
                    .poster_path
                    .map(|p| format!("https://image.tmdb.org/t/p/w500{}", p));

                MovieMetadataItem {
                    tmdb_id: r.id,
                    title: r.title,
                    original_title: r.original_title,
                    release_year,
                    overview: r.overview,
                    remote_artwork_url,
                    rating: r.vote_average,
                    provider: "tmdb".to_string(),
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

    pub async fn search_series(query: &str) -> Result<Vec<SeriesMetadataItem>, AppError> {
        let api_key = CredentialStore::get_secret(KEY_TMDB_API_KEY)?.ok_or_else(|| {
            AppError::Validation(
                "No TMDB API key found in OS keyring. Configure it in Settings.".to_string(),
            )
        })?;

        Self::search_series_with_options(DEFAULT_TMDB_BASE_URL, &api_key, query).await
    }

    pub async fn search_series_with_options(
        base_url: &str,
        api_key: &str,
        query: &str,
    ) -> Result<Vec<SeriesMetadataItem>, AppError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let cache_key = format!("tmdb:tv:{}", trimmed.to_lowercase());

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Some(cached_json) = cache.get(&cache_key) {
                if let Ok(items) = serde_json::from_str::<Vec<SeriesMetadataItem>>(&cached_json) {
                    return Ok(items);
                }
            }
        }

        check_rate_limit("tmdb")?;

        let clean_base = base_url.trim_end_matches('/');
        let url = format!("{}/3/search/tv", clean_base);

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))?;

        let resp = client
            .get(&url)
            .query(&[
                ("api_key", api_key),
                ("query", trimmed),
                ("include_adult", "false"),
            ])
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| {
                AppError::System(format!("TMDB network request failed: {}", e.without_url()))
            })?;

        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AppError::System(
                "TMDB rate limit exceeded. Retry later.".to_string(),
            ));
        } else if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(AppError::Validation("Invalid TMDB API key.".to_string()));
        } else if !resp.status().is_success() {
            return Err(AppError::System(format!(
                "TMDB API returned error: HTTP {}",
                resp.status()
            )));
        }

        let body = resp
            .json::<TmdbSearchResponse<TmdbTvResult>>()
            .await
            .map_err(|e| AppError::System(format!("TMDB JSON parse error: {}", e)))?;

        let items: Vec<SeriesMetadataItem> = body
            .results
            .into_iter()
            .take(6)
            .map(|r| {
                let first_air_year = r
                    .first_air_date
                    .as_deref()
                    .and_then(|d| d.split('-').next())
                    .and_then(|y| y.parse::<i64>().ok());

                let remote_artwork_url = r
                    .poster_path
                    .map(|p| format!("https://image.tmdb.org/t/p/w500{}", p));

                SeriesMetadataItem {
                    tmdb_id: r.id,
                    title: r.name,
                    original_title: r.original_name,
                    first_air_year,
                    overview: r.overview,
                    remote_artwork_url,
                    rating: r.vote_average,
                    provider: "tmdb".to_string(),
                }
            })
            .collect();

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Ok(json_str) = serde_json::to_string(&items) {
                cache.insert(cache_key, json_str, Duration::from_secs(86400));
            }
        }

        Ok(items)
    }
}
