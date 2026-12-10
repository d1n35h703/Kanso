use crate::credentials::{CredentialStore, KEY_TMDB_API_KEY};
use crate::error::AppError;
use crate::metadata::cache::{check_rate_limit, GLOBAL_METADATA_CACHE};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const DEFAULT_TMDB_BASE_URL: &str = "https://api.themoviedb.org";
const TMDB_HOST: &str = "api.themoviedb.org";
const DOH_CACHE_TTL: Duration = Duration::from_secs(900);

static TMDB_DOH_CACHE: OnceLock<Mutex<Option<(Instant, Vec<SocketAddr>)>>> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovieMetadataItem {
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub release_year: Option<i64>,
    pub overview: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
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
    pub remote_backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovieDetails {
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub release_year: Option<i64>,
    pub runtime_minutes: Option<i64>,
    pub director: Option<String>,
    pub genres: Option<String>,
    pub cast_summary: Option<String>,
    pub overview: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesDetails {
    pub tmdb_id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub first_air_year: Option<i64>,
    pub end_year: Option<i64>,
    pub network: Option<String>,
    pub total_seasons: Option<i64>,
    pub genres: Option<String>,
    pub overview: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub provider: String,
}

#[derive(Debug, Deserialize)]
struct TmdbSearchResponse<T> {
    results: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct TmdbGenre {
    name: String,
}

#[derive(Debug, Deserialize)]
struct TmdbCrewMember {
    name: String,
    job: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TmdbCastMember {
    name: String,
}

#[derive(Debug, Deserialize)]
struct TmdbCredits {
    #[serde(default)]
    crew: Vec<TmdbCrewMember>,
    #[serde(default)]
    cast: Vec<TmdbCastMember>,
}

#[derive(Debug, Deserialize)]
struct TmdbMovieDetailResponse {
    id: i64,
    title: String,
    original_title: Option<String>,
    release_date: Option<String>,
    runtime: Option<i64>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f64>,
    #[serde(default)]
    genres: Vec<TmdbGenre>,
    credits: Option<TmdbCredits>,
}

#[derive(Debug, Deserialize)]
struct TmdbNetwork {
    name: String,
}

#[derive(Debug, Deserialize)]
struct TmdbTvDetailResponse {
    id: i64,
    name: String,
    original_name: Option<String>,
    first_air_date: Option<String>,
    last_air_date: Option<String>,
    status: Option<String>,
    number_of_seasons: Option<i64>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f64>,
    #[serde(default)]
    genres: Vec<TmdbGenre>,
    #[serde(default)]
    networks: Vec<TmdbNetwork>,
}

#[derive(Debug, Deserialize)]
struct TmdbMovieResult {
    id: i64,
    title: String,
    original_title: Option<String>,
    release_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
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
    backdrop_path: Option<String>,
    vote_average: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct DohResponse {
    #[serde(rename = "Answer", default)]
    answer: Vec<DohAnswer>,
}

#[derive(Debug, Deserialize)]
struct DohAnswer {
    #[serde(rename = "type")]
    record_type: u16,
    data: String,
}

/// Applies either a TMDB v4 Read Access Token (JWT Bearer header) or a v3 API key (`api_key` query param).
fn apply_tmdb_auth(req: reqwest::RequestBuilder, raw_key: &str) -> reqwest::RequestBuilder {
    let key = raw_key.trim();
    if key.contains('.') {
        req.bearer_auth(key)
    } else {
        req.query(&[("api_key", key)])
    }
}

fn get_cached_doh_addrs() -> Option<Vec<SocketAddr>> {
    let lock = TMDB_DOH_CACHE.get_or_init(|| Mutex::new(None));
    let guard = lock.lock().ok()?;
    let (cached_at, addrs) = guard.as_ref()?;
    if cached_at.elapsed() < DOH_CACHE_TTL && !addrs.is_empty() {
        Some(addrs.clone())
    } else {
        None
    }
}

fn clear_cached_doh_addrs() {
    if let Some(lock) = TMDB_DOH_CACHE.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
}

/// Resolves `api.themoviedb.org` via DNS-over-HTTPS (Cloudflare, then Google fallback)
/// to bypass ISP DNS sinkholes/blocks on the default system resolver.
async fn resolve_tmdb_via_doh() -> Result<Vec<SocketAddr>, AppError> {
    let doh_client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| AppError::System(format!("DoH HTTP client build failed: {}", e)))?;

    let endpoints = [
        "https://cloudflare-dns.com/dns-query?name=api.themoviedb.org&type=A",
        "https://dns.google/resolve?name=api.themoviedb.org&type=A",
    ];

    for endpoint in endpoints {
        let Ok(resp) = doh_client
            .get(endpoint)
            .header("Accept", "application/dns-json")
            .send()
            .await
        else {
            continue;
        };

        if !resp.status().is_success() {
            continue;
        }

        let Ok(body) = resp.json::<DohResponse>().await else {
            continue;
        };

        let addrs: Vec<SocketAddr> = body
            .answer
            .into_iter()
            .filter(|a| a.record_type == 1 || a.record_type == 28)
            .filter_map(|a| a.data.parse::<IpAddr>().ok())
            .map(|ip| SocketAddr::new(ip, 443))
            .collect();

        if !addrs.is_empty() {
            let lock = TMDB_DOH_CACHE.get_or_init(|| Mutex::new(None));
            if let Ok(mut guard) = lock.lock() {
                *guard = Some((Instant::now(), addrs.clone()));
            }
            return Ok(addrs);
        }
    }

    Err(AppError::System(
        "Failed to resolve api.themoviedb.org via DNS-over-HTTPS.".to_string(),
    ))
}

fn build_tmdb_client(override_addrs: Option<&[SocketAddr]>) -> Result<reqwest::Client, AppError> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(6));
    if let Some(addrs) = override_addrs {
        builder = builder.resolve_to_addrs(TMDB_HOST, addrs);
    }
    builder
        .build()
        .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))
}

async fn send_tmdb_get(
    url: &str,
    api_key: &str,
    query_params: &[(&str, &str)],
) -> Result<reqwest::Response, AppError> {
    let is_tmdb_host = url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.eq_ignore_ascii_case(TMDB_HOST)))
        .unwrap_or(false);

    // If we already discovered that system DNS needs DoH for TMDB, use the cached DoH IPs directly.
    if is_tmdb_host {
        if let Some(cached_addrs) = get_cached_doh_addrs() {
            let client = build_tmdb_client(Some(&cached_addrs))?;
            let req = client
                .get(url)
                .query(query_params)
                .header("Accept", "application/json");
            match apply_tmdb_auth(req, api_key).send().await {
                Ok(resp) => return Ok(resp),
                Err(_) => {
                    // Cached IPs may have rotated; clear cache and refresh via DoH below.
                    clear_cached_doh_addrs();
                }
            }
        }
    }

    let client = build_tmdb_client(None)?;
    let req = client
        .get(url)
        .query(query_params)
        .header("Accept", "application/json");

    match apply_tmdb_auth(req, api_key).send().await {
        Ok(resp) => Ok(resp),
        Err(first_err) if is_tmdb_host && (first_err.is_timeout() || first_err.is_connect()) => {
            // System DNS may be sinkholed/blocked by ISP — retry using DNS-over-HTTPS.
            let addrs = resolve_tmdb_via_doh().await.map_err(|_| {
                AppError::System(format!(
                    "TMDB network request failed: {}",
                    first_err.without_url()
                ))
            })?;
            let doh_client = build_tmdb_client(Some(&addrs))?;
            let retry_req = doh_client
                .get(url)
                .query(query_params)
                .header("Accept", "application/json");
            apply_tmdb_auth(retry_req, api_key)
                .send()
                .await
                .map_err(|e| {
                    AppError::System(format!("TMDB network request failed: {}", e.without_url()))
                })
        }
        Err(e) => Err(AppError::System(format!(
            "TMDB network request failed: {}",
            e.without_url()
        ))),
    }
}

async fn send_tmdb_search_request(
    url: &str,
    api_key: &str,
    query: &str,
) -> Result<reqwest::Response, AppError> {
    send_tmdb_get(url, api_key, &[("query", query), ("include_adult", "false")]).await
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

        let resp = send_tmdb_search_request(&url, api_key, trimmed).await?;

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
                let remote_backdrop_url = r
                    .backdrop_path
                    .map(|p| format!("https://image.tmdb.org/t/p/w780{}", p));

                MovieMetadataItem {
                    tmdb_id: r.id,
                    title: r.title,
                    original_title: r.original_title,
                    release_year,
                    overview: r.overview,
                    remote_artwork_url,
                    remote_backdrop_url,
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

        let resp = send_tmdb_search_request(&url, api_key, trimmed).await?;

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
                let remote_backdrop_url = r
                    .backdrop_path
                    .map(|p| format!("https://image.tmdb.org/t/p/w780{}", p));

                SeriesMetadataItem {
                    tmdb_id: r.id,
                    title: r.name,
                    original_title: r.original_name,
                    first_air_year,
                    overview: r.overview,
                    remote_artwork_url,
                    remote_backdrop_url,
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

    pub async fn get_movie_details(tmdb_id: i64) -> Result<MovieDetails, AppError> {
        let api_key = CredentialStore::get_secret(KEY_TMDB_API_KEY)?.ok_or_else(|| {
            AppError::Validation(
                "No TMDB API key found in OS keyring. Configure it in Settings.".to_string(),
            )
        })?;

        Self::get_movie_details_with_options(DEFAULT_TMDB_BASE_URL, &api_key, tmdb_id).await
    }

    pub async fn get_movie_details_with_options(
        base_url: &str,
        api_key: &str,
        tmdb_id: i64,
    ) -> Result<MovieDetails, AppError> {
        let cache_key = format!("tmdb:movie_details:{}", tmdb_id);

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Some(cached_json) = cache.get(&cache_key) {
                if let Ok(details) = serde_json::from_str::<MovieDetails>(&cached_json) {
                    return Ok(details);
                }
            }
        }

        check_rate_limit("tmdb")?;

        let clean_base = base_url.trim_end_matches('/');
        let url = format!("{}/3/movie/{}", clean_base, tmdb_id);
        let resp = send_tmdb_get(&url, api_key, &[("append_to_response", "credits")]).await?;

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
            .json::<TmdbMovieDetailResponse>()
            .await
            .map_err(|e| AppError::System(format!("TMDB movie details JSON parse error: {}", e)))?;

        let release_year = body
            .release_date
            .as_deref()
            .and_then(|d| d.split('-').next())
            .and_then(|y| y.parse::<i64>().ok());

        let runtime_minutes = body.runtime.filter(|&r| r > 0);

        let director = body.credits.as_ref().and_then(|c| {
            let names: Vec<String> = c
                .crew
                .iter()
                .filter(|m| m.job.as_deref() == Some("Director"))
                .map(|m| m.name.trim().to_string())
                .filter(|n| !n.is_empty())
                .take(2)
                .collect();
            if names.is_empty() {
                None
            } else {
                Some(names.join(", "))
            }
        });

        let genres = {
            let names: Vec<String> = body
                .genres
                .into_iter()
                .map(|g| g.name.trim().to_string())
                .filter(|n| !n.is_empty())
                .collect();
            if names.is_empty() {
                None
            } else {
                Some(names.join(", "))
            }
        };

        let cast_summary = body.credits.as_ref().and_then(|c| {
            let names: Vec<String> = c
                .cast
                .iter()
                .map(|m| m.name.trim().to_string())
                .filter(|n| !n.is_empty())
                .take(5)
                .collect();
            if names.is_empty() {
                None
            } else {
                Some(names.join(", "))
            }
        });

        let overview = body
            .overview
            .map(|o| o.trim().to_string())
            .filter(|o| !o.is_empty());

        let remote_artwork_url = body
            .poster_path
            .map(|p| format!("https://image.tmdb.org/t/p/w500{}", p));
        let remote_backdrop_url = body
            .backdrop_path
            .map(|p| format!("https://image.tmdb.org/t/p/w780{}", p));

        let details = MovieDetails {
            tmdb_id: body.id,
            title: body.title,
            original_title: body.original_title,
            release_year,
            runtime_minutes,
            director,
            genres,
            cast_summary,
            overview,
            remote_artwork_url,
            remote_backdrop_url,
            rating: body.vote_average,
            provider: "tmdb".to_string(),
        };

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Ok(json_str) = serde_json::to_string(&details) {
                cache.insert(cache_key, json_str, Duration::from_secs(86400));
            }
        }

        Ok(details)
    }

    pub async fn get_series_details(tmdb_id: i64) -> Result<SeriesDetails, AppError> {
        let api_key = CredentialStore::get_secret(KEY_TMDB_API_KEY)?.ok_or_else(|| {
            AppError::Validation(
                "No TMDB API key found in OS keyring. Configure it in Settings.".to_string(),
            )
        })?;

        Self::get_series_details_with_options(DEFAULT_TMDB_BASE_URL, &api_key, tmdb_id).await
    }

    pub async fn get_series_details_with_options(
        base_url: &str,
        api_key: &str,
        tmdb_id: i64,
    ) -> Result<SeriesDetails, AppError> {
        let cache_key = format!("tmdb:tv_details:{}", tmdb_id);

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Some(cached_json) = cache.get(&cache_key) {
                if let Ok(details) = serde_json::from_str::<SeriesDetails>(&cached_json) {
                    return Ok(details);
                }
            }
        }

        check_rate_limit("tmdb")?;

        let clean_base = base_url.trim_end_matches('/');
        let url = format!("{}/3/tv/{}", clean_base, tmdb_id);
        let resp = send_tmdb_get(&url, api_key, &[]).await?;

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
            .json::<TmdbTvDetailResponse>()
            .await
            .map_err(|e| AppError::System(format!("TMDB TV details JSON parse error: {}", e)))?;

        let first_air_year = body
            .first_air_date
            .as_deref()
            .and_then(|d| d.split('-').next())
            .and_then(|y| y.parse::<i64>().ok());

        let is_ended = body
            .status
            .as_deref()
            .map(|s| s.eq_ignore_ascii_case("Ended") || s.eq_ignore_ascii_case("Canceled"))
            .unwrap_or(false);
        let end_year = if is_ended {
            body.last_air_date
                .as_deref()
                .and_then(|d| d.split('-').next())
                .and_then(|y| y.parse::<i64>().ok())
        } else {
            None
        };

        let network = body
            .networks
            .first()
            .map(|n| n.name.trim().to_string())
            .filter(|n| !n.is_empty());

        let genres = {
            let names: Vec<String> = body
                .genres
                .into_iter()
                .map(|g| g.name.trim().to_string())
                .filter(|n| !n.is_empty())
                .collect();
            if names.is_empty() {
                None
            } else {
                Some(names.join(", "))
            }
        };

        let overview = body
            .overview
            .map(|o| o.trim().to_string())
            .filter(|o| !o.is_empty());

        let remote_artwork_url = body
            .poster_path
            .map(|p| format!("https://image.tmdb.org/t/p/w500{}", p));
        let remote_backdrop_url = body
            .backdrop_path
            .map(|p| format!("https://image.tmdb.org/t/p/w780{}", p));

        let details = SeriesDetails {
            tmdb_id: body.id,
            title: body.name,
            original_title: body.original_name,
            first_air_year,
            end_year,
            network,
            total_seasons: body.number_of_seasons.filter(|&s| s > 0),
            genres,
            overview,
            remote_artwork_url,
            remote_backdrop_url,
            rating: body.vote_average,
            provider: "tmdb".to_string(),
        };

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Ok(json_str) = serde_json::to_string(&details) {
                cache.insert(cache_key, json_str, Duration::from_secs(86400));
            }
        }

        Ok(details)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires live network access and a TMDB key in the OS keyring"]
    async fn test_live_tmdb_search_with_keyring_and_doh_fallback() {
        let movies = TmdbService::search_movies("Inception")
            .await
            .expect("Live TMDB movie search should succeed");
        assert!(!movies.is_empty(), "Expected at least one movie result");
        assert_eq!(movies[0].title, "Inception");
        assert!(movies[0].remote_artwork_url.is_some());

        tokio::time::sleep(Duration::from_millis(300)).await;

        let series = TmdbService::search_series("Severance")
            .await
            .expect("Live TMDB series search should succeed using cached DoH IPs");
        assert!(!series.is_empty(), "Expected at least one series result");
        assert_eq!(series[0].title, "Severance");
    }
}
