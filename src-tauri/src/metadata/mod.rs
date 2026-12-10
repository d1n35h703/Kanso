pub mod artwork;
pub mod cache;
pub mod steam;
pub mod tmdb;

pub use artwork::{ArtworkDownloader, ImageFormat};
pub use cache::{check_rate_limit, wait_for_rate_limit, GLOBAL_METADATA_CACHE};
pub use steam::{GameMetadataItem, SteamService};
pub use tmdb::{MovieDetails, MovieMetadataItem, SeriesDetails, SeriesMetadataItem, TmdbService};

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct ExtractedWebsiteMetadata {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub favicon_url: Option<String>,
    pub site_name: Option<String>,
    pub content_type: Option<String>,
}

pub trait WebsiteMetadataProvider: Send + Sync {
    fn extract_metadata(&self, url: &str) -> Result<ExtractedWebsiteMetadata, AppError>;
}

pub struct HeuristicMetadataProvider;

impl WebsiteMetadataProvider for HeuristicMetadataProvider {
    fn extract_metadata(&self, raw_url: &str) -> Result<ExtractedWebsiteMetadata, AppError> {
        let parsed = url::Url::parse(raw_url)
            .map_err(|e| AppError::InvalidUrl(format!("Cannot extract metadata: {}", e)))?;

        let host = parsed.host_str().unwrap_or("").to_string();
        let fallback_title = if host.starts_with("www.") {
            host.trim_start_matches("www.").to_string()
        } else {
            host.clone()
        };

        Ok(ExtractedWebsiteMetadata {
            url: raw_url.to_string(),
            title: Some(fallback_title),
            description: None,
            favicon_url: None,
            site_name: Some(host),
            content_type: Some("website".to_string()),
        })
    }
}

// ============================================================================
// Zero-Cost External Metadata Providers (AniList & Open Library)
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AnimeMetadataItem {
    pub title: String,
    pub romaji_title: Option<String>,
    pub english_title: Option<String>,
    pub native_title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub studio: Option<String>,
    pub format: String,
    pub season: Option<String>,
    pub release_year: Option<i64>,
    pub episodes_total: Option<i64>,
    pub genres: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BookMetadataItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub authors: String,
    pub publisher: Option<String>,
    pub publication_year: Option<i64>,
    pub isbn10: Option<String>,
    pub isbn13: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub page_count: Option<i64>,
}

pub async fn search_anilist(query: &str) -> Result<Vec<AnimeMetadataItem>, AppError> {
    search_anilist_with_url("https://graphql.anilist.co", query).await
}

pub async fn search_anilist_with_url(
    endpoint: &str,
    query: &str,
) -> Result<Vec<AnimeMetadataItem>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let cache_key = format!("anilist:anime:{}", trimmed.to_lowercase());

    // 1. Check local cache
    if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
        if let Some(cached_json) = cache.get(&cache_key) {
            if let Ok(items) = serde_json::from_str::<Vec<AnimeMetadataItem>>(&cached_json) {
                return Ok(items);
            }
        }
    }

    // 2. Enforce zero-cost rate limiting
    check_rate_limit("anilist")?;

    // 3. Dispatch request
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))?;

    let graphql_query = r#"
        query ($search: String) {
          Page(page: 1, perPage: 6) {
            media(search: $search, type: ANIME) {
              title {
                romaji
                english
                native
              }
              coverImage {
                large
              }
              format
              season
              seasonYear
              episodes
              genres
              studios(isMain: true) {
                nodes {
                  name
                }
              }
              description(asHtml: false)
            }
          }
        }
    "#;

    let payload = serde_json::json!({
        "query": graphql_query,
        "variables": { "search": trimmed }
    });

    let resp = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::System(format!("AniList network error: {}", e)))?;

    if !resp.status().is_success() {
        return Err(AppError::System(format!(
            "AniList returned status: {}",
            resp.status()
        )));
    }

    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::System(format!("AniList JSON parse error: {}", e)))?;

    if let Some(errors) = val.get("errors").and_then(|e| e.as_array()) {
        if !errors.is_empty() {
            let msg = errors[0]
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("Unknown GraphQL error");
            return Err(AppError::System(format!("AniList GraphQL error: {}", msg)));
        }
    }

    let media_array = val["data"]["Page"]["media"].as_array();
    let mut results = Vec::new();

    if let Some(media) = media_array {
        for m in media {
            let romaji = m["title"]["romaji"].as_str().map(|s| s.to_string());
            let english = m["title"]["english"].as_str().map(|s| s.to_string());
            let native = m["title"]["native"].as_str().map(|s| s.to_string());

            let primary_title = english
                .clone()
                .or_else(|| romaji.clone())
                .unwrap_or_else(|| "Untitled Anime".to_string());

            let artwork = m["coverImage"]["large"].as_str().map(|s| s.to_string());

            let fmt_raw = m["format"].as_str().unwrap_or("TV");
            let format = match fmt_raw {
                "TV" | "TV_SHORT" => "TV".to_string(),
                "MOVIE" => "Movie".to_string(),
                "OVA" => "OVA".to_string(),
                "ONA" => "ONA".to_string(),
                "SPECIAL" => "Special".to_string(),
                _ => "TV".to_string(),
            };

            let season = m["season"].as_str().map(|s| {
                let mut c = s.chars();
                match c.next() {
                    None => String::new(),
                    Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                }
            });

            let studio = m["studios"]["nodes"]
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|node| node["name"].as_str())
                .map(|s| s.to_string());

            let genres_str = m["genres"].as_array().map(|arr| {
                arr.iter()
                    .filter_map(|g| g.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            });

            results.push(AnimeMetadataItem {
                title: primary_title,
                romaji_title: romaji,
                english_title: english,
                native_title: native,
                remote_artwork_url: artwork,
                studio,
                format,
                season,
                release_year: m["seasonYear"].as_i64(),
                episodes_total: m["episodes"].as_i64(),
                genres: genres_str,
                description: m["description"].as_str().map(|s| s.to_string()),
            });
        }
    }

    // Cache result for 24 hours
    if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
        if let Ok(json_str) = serde_json::to_string(&results) {
            cache.insert(cache_key, json_str, Duration::from_secs(86400));
        }
    }

    Ok(results)
}

pub async fn search_openlibrary(query: &str) -> Result<Vec<BookMetadataItem>, AppError> {
    search_openlibrary_with_url("https://openlibrary.org", query).await
}

pub async fn search_openlibrary_with_url(
    base_url: &str,
    query: &str,
) -> Result<Vec<BookMetadataItem>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let cache_key = format!("openlibrary:book:{}", trimmed.to_lowercase());

    // 1. Check local cache
    if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
        if let Some(cached_json) = cache.get(&cache_key) {
            if let Ok(items) = serde_json::from_str::<Vec<BookMetadataItem>>(&cached_json) {
                return Ok(items);
            }
        }
    }

    // 2. Enforce zero-cost rate limiting
    check_rate_limit("openlibrary")?;

    // 3. Dispatch request
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))?;

    let clean_base = base_url.trim_end_matches('/');
    let encoded_query: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
    let url = format!("{}/search.json?q={}&limit=6", clean_base, encoded_query);

    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .header(
            "User-Agent",
            "PersonalDesktopHub/1.0 (Personal Library Hub; admin@example.com)",
        )
        .send()
        .await
        .map_err(|e| AppError::System(format!("Open Library network error: {}", e)))?;

    if !resp.status().is_success() {
        return Err(AppError::System(format!(
            "Open Library returned status: {}",
            resp.status()
        )));
    }

    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::System(format!("Open Library JSON parse error: {}", e)))?;

    let docs = val["docs"].as_array();
    let mut results = Vec::new();

    if let Some(items) = docs {
        for doc in items {
            let title = match doc["title"].as_str() {
                Some(t) => t.to_string(),
                None => continue,
            };

            let subtitle = doc["subtitle"].as_str().map(|s| s.to_string());

            let authors = doc["author_name"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_else(|| "Unknown Author".to_string());

            let publisher = doc["publisher"]
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|p| p.as_str())
                .map(|s| s.to_string());

            let year = doc["first_publish_year"].as_i64();
            let page_count = doc["number_of_pages_median"].as_i64();

            let mut isbn10 = None;
            let mut isbn13 = None;

            if let Some(isbns) = doc["isbn"].as_array() {
                for code in isbns.iter().filter_map(|c| c.as_str()) {
                    let clean = code.trim().replace('-', "");
                    if clean.len() == 10 && isbn10.is_none() {
                        isbn10 = Some(clean);
                    } else if clean.len() == 13 && isbn13.is_none() {
                        isbn13 = Some(clean);
                    }
                }
            }

            let artwork = doc["cover_i"]
                .as_i64()
                .map(|id| format!("https://covers.openlibrary.org/b/id/{}-L.jpg", id));

            results.push(BookMetadataItem {
                title,
                subtitle,
                authors,
                publisher,
                publication_year: year,
                isbn10,
                isbn13,
                remote_artwork_url: artwork,
                page_count,
            });
        }
    }

    // Cache result for 24 hours
    if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
        if let Ok(json_str) = serde_json::to_string(&results) {
            cache.insert(cache_key, json_str, Duration::from_secs(86400));
        }
    }

    Ok(results)
}

const MOVIE_ENRICH_SYSTEM_PROMPT: &str = r#"You are a precise film metadata assistant working alongside TMDB.
Given a movie title (and any known fields from TMDB), return ONLY a single valid JSON object (no markdown, no extra text):
{
  "canonical_title": "Official release title or null",
  "director": "Director name(s) comma-separated or null",
  "release_year": 2022,
  "runtime_minutes": 135,
  "genres": "Genre1, Genre2",
  "cast_summary": "Lead Actor 1, Lead Actor 2, Lead Actor 3",
  "overview": "Concise 1-2 sentence synopsis without spoilers or null"
}
Rules:
- Only include facts you are confident about; use null for anything uncertain.
- release_year must be a 4-digit integer (1880-2100) or null.
- runtime_minutes must be a positive integer or null.
- Keep overview under 260 characters."#;

const SERIES_ENRICH_SYSTEM_PROMPT: &str = r#"You are a precise TV series metadata assistant working alongside TMDB.
Given a TV series title (and any known fields from TMDB), return ONLY a single valid JSON object (no markdown, no extra text):
{
  "canonical_title": "Official series title or null",
  "network": "Primary network or streaming platform or null",
  "start_year": 2022,
  "genres": "Genre1, Genre2",
  "total_seasons": 2,
  "overview": "Concise 1-2 sentence synopsis without spoilers or null"
}
Rules:
- Only include facts you are confident about; use null for anything uncertain.
- start_year must be a 4-digit integer (1920-2100) or null.
- total_seasons must be a positive integer or null.
- Keep overview under 260 characters."#;

#[derive(Debug, Deserialize, Default)]
struct AiMovieEnrichment {
    canonical_title: Option<String>,
    director: Option<String>,
    release_year: Option<i64>,
    runtime_minutes: Option<i64>,
    genres: Option<String>,
    cast_summary: Option<String>,
    overview: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct AiSeriesEnrichment {
    canonical_title: Option<String>,
    network: Option<String>,
    start_year: Option<i64>,
    genres: Option<String>,
    overview: Option<String>,
}

fn clean_opt_str(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_string()).filter(|s| {
        !s.is_empty()
            && !s.eq_ignore_ascii_case("null")
            && !s.eq_ignore_ascii_case("unknown")
            && !s.eq_ignore_ascii_case("n/a")
    })
}

fn is_missing_str(obj: &serde_json::Map<String, serde_json::Value>, key: &str) -> bool {
    obj.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
}

fn merge_overview_into_notes(
    obj: &mut serde_json::Map<String, serde_json::Value>,
    overview: &str,
) {
    let clean = overview.trim();
    if clean.is_empty() {
        return;
    }
    let existing = obj
        .get("notes")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    if existing.is_empty() {
        obj.insert("notes".into(), serde_json::json!(clean));
    } else if existing.starts_with("Auto-saved from Inbox") && !existing.contains(clean) {
        obj.insert(
            "notes".into(),
            serde_json::json!(format!("{}\n\n{}", clean, existing)),
        );
    }
}

async fn ai_fetch_movie_enrichment(
    openrouter: &crate::services::ai::OpenRouterClient,
    title: &str,
    year: Option<i64>,
    known_overview: Option<&str>,
) -> Option<AiMovieEnrichment> {
    let mut prompt = format!("Movie title: {}", title);
    if let Some(y) = year {
        prompt.push_str(&format!("\nKnown release year: {}", y));
    }
    if let Some(ov) = known_overview {
        if !ov.trim().is_empty() {
            prompt.push_str(&format!("\nKnown TMDB overview: {}", ov.trim()));
        }
    }
    let raw = openrouter
        .chat_json(MOVIE_ENRICH_SYSTEM_PROMPT, &prompt)
        .await
        .ok()?;
    serde_json::from_str::<AiMovieEnrichment>(&raw).ok()
}

async fn ai_fetch_series_enrichment(
    openrouter: &crate::services::ai::OpenRouterClient,
    title: &str,
    year: Option<i64>,
    known_overview: Option<&str>,
) -> Option<AiSeriesEnrichment> {
    let mut prompt = format!("TV series title: {}", title);
    if let Some(y) = year {
        prompt.push_str(&format!("\nKnown start year: {}", y));
    }
    if let Some(ov) = known_overview {
        if !ov.trim().is_empty() {
            prompt.push_str(&format!("\nKnown TMDB overview: {}", ov.trim()));
        }
    }
    let raw = openrouter
        .chat_json(SERIES_ENRICH_SYSTEM_PROMPT, &prompt)
        .await
        .ok()?;
    serde_json::from_str::<AiSeriesEnrichment>(&raw).ok()
}

/// Enriches a TMDB `MovieDetails` record with OpenRouter if any core fields are missing.
pub async fn enrich_movie_details(
    details: &mut MovieDetails,
    openrouter: Option<&crate::services::ai::OpenRouterClient>,
) {
    let missing_any = details.director.is_none()
        || details.release_year.is_none()
        || details.runtime_minutes.is_none()
        || details.genres.is_none()
        || details.cast_summary.is_none()
        || details.overview.is_none();

    if !missing_any {
        return;
    }

    if let Some(client) = openrouter {
        if let Some(ai) = ai_fetch_movie_enrichment(
            client,
            &details.title,
            details.release_year,
            details.overview.as_deref(),
        )
        .await
        {
            if details.director.is_none() {
                details.director = clean_opt_str(ai.director);
            }
            if details.release_year.is_none() {
                details.release_year = ai.release_year.filter(|y| (1880..=2100).contains(y));
            }
            if details.runtime_minutes.is_none() {
                details.runtime_minutes = ai.runtime_minutes.filter(|&r| r > 0 && r < 1000);
            }
            if details.genres.is_none() {
                details.genres = clean_opt_str(ai.genres);
            }
            if details.cast_summary.is_none() {
                details.cast_summary = clean_opt_str(ai.cast_summary);
            }
            if details.overview.is_none() {
                details.overview = clean_opt_str(ai.overview);
            }
        }
    }
}

/// Best-effort metadata & cover enrichment for newly created/converted media items.
/// Combines TMDB (with full movie/series details) and OpenRouter (`:free` models) so
/// missing posters, director, release year, runtime, genres, cast, and synopsis are filled.
/// Never fails the caller if offline, rate-limited, or missing an API key.
pub async fn enrich_entity_data(
    entity_type: &str,
    entity_data: &mut serde_json::Value,
    openrouter: Option<&crate::services::ai::OpenRouterClient>,
) {
    let Some(obj) = entity_data.as_object_mut() else {
        return;
    };

    let title = obj
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if title.is_empty() {
        return;
    }

    let entity_norm = entity_type.trim().to_lowercase();
    match entity_norm.as_str() {
        "movie" => {
            let needs_enrichment = is_missing_str(obj, "remote_artwork_url")
                || is_missing_str(obj, "director")
                || obj.get("release_year").and_then(|v| v.as_i64()).is_none()
                || obj.get("runtime_minutes").and_then(|v| v.as_i64()).is_none()
                || is_missing_str(obj, "genres")
                || is_missing_str(obj, "cast_summary");
            if !needs_enrichment {
                return;
            }

            let target_year = obj.get("release_year").and_then(|v| v.as_i64());
            let mut ai_cache: Option<AiMovieEnrichment> = None;

            // 1. Search TMDB by title
            let mut results = TmdbService::search_movies(&title).await.unwrap_or_default();

            // 2. If TMDB found nothing and OpenRouter is connected, ask OpenRouter to normalize title + supply metadata, then retry TMDB
            if results.is_empty() {
                if let Some(client) = openrouter {
                    if let Some(ai) = ai_fetch_movie_enrichment(client, &title, target_year, None).await {
                        if let Some(canonical) = clean_opt_str(ai.canonical_title.clone()) {
                            if !canonical.eq_ignore_ascii_case(&title) {
                                wait_for_rate_limit("tmdb").await;
                                results = TmdbService::search_movies(&canonical)
                                    .await
                                    .unwrap_or_default();
                            }
                        }
                        ai_cache = Some(ai);
                    }
                }
            }

            // 3. Pick best TMDB match and fetch full TMDB movie details (director, runtime, genres, cast, overview)
            let best = results
                .iter()
                .find(|m| {
                    m.remote_artwork_url.is_some()
                        && target_year.map(|y| m.release_year == Some(y)).unwrap_or(false)
                })
                .or_else(|| results.iter().find(|m| m.remote_artwork_url.is_some()))
                .or_else(|| results.first());

            let mut tmdb_overview: Option<String> = None;

            if let Some(m) = best {
                wait_for_rate_limit("tmdb").await;
                if let Ok(details) = TmdbService::get_movie_details(m.tmdb_id).await {
                    if is_missing_str(obj, "remote_artwork_url") {
                        if let Some(url) = &details.remote_artwork_url {
                            obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                        }
                    }
                    if is_missing_str(obj, "remote_backdrop_url") {
                        if let Some(bg) = &details.remote_backdrop_url {
                            obj.insert("remote_backdrop_url".into(), serde_json::json!(bg));
                        }
                    }
                    if obj.get("release_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = details.release_year {
                            obj.insert("release_year".into(), serde_json::json!(y));
                        }
                    }
                    if is_missing_str(obj, "director") {
                        if let Some(d) = &details.director {
                            obj.insert("director".into(), serde_json::json!(d));
                        }
                    }
                    if obj.get("runtime_minutes").and_then(|v| v.as_i64()).is_none() {
                        if let Some(rt) = details.runtime_minutes {
                            obj.insert("runtime_minutes".into(), serde_json::json!(rt));
                        }
                    }
                    if is_missing_str(obj, "genres") {
                        if let Some(g) = &details.genres {
                            obj.insert("genres".into(), serde_json::json!(g));
                        }
                    }
                    if is_missing_str(obj, "cast_summary") {
                        if let Some(cast) = &details.cast_summary {
                            obj.insert("cast_summary".into(), serde_json::json!(cast));
                        }
                    }
                    if let Some(ov) = &details.overview {
                        merge_overview_into_notes(obj, ov);
                        tmdb_overview = Some(ov.clone());
                    }
                } else {
                    // Fallback to search-level fields if details endpoint fails
                    if is_missing_str(obj, "remote_artwork_url") {
                        if let Some(url) = &m.remote_artwork_url {
                            obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                        }
                    }
                    if is_missing_str(obj, "remote_backdrop_url") {
                        if let Some(bg) = &m.remote_backdrop_url {
                            obj.insert("remote_backdrop_url".into(), serde_json::json!(bg));
                        }
                    }
                    if obj.get("release_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = m.release_year {
                            obj.insert("release_year".into(), serde_json::json!(y));
                        }
                    }
                    if let Some(ov) = m.overview.as_deref().filter(|s| !s.trim().is_empty()) {
                        merge_overview_into_notes(obj, ov);
                        tmdb_overview = Some(ov.to_string());
                    }
                }
            }

            // 4. OpenRouter gap-filling: if any core movie fields are still missing, ask OpenRouter
            let still_missing = is_missing_str(obj, "director")
                || obj.get("release_year").and_then(|v| v.as_i64()).is_none()
                || obj.get("runtime_minutes").and_then(|v| v.as_i64()).is_none()
                || is_missing_str(obj, "genres")
                || is_missing_str(obj, "cast_summary")
                || tmdb_overview.is_none();

            if still_missing {
                let ai_opt = if ai_cache.is_some() {
                    ai_cache
                } else if let Some(client) = openrouter {
                    let known_year = obj.get("release_year").and_then(|v| v.as_i64());
                    ai_fetch_movie_enrichment(client, &title, known_year, tmdb_overview.as_deref())
                        .await
                } else {
                    None
                };

                if let Some(ai) = ai_opt {
                    if is_missing_str(obj, "director") {
                        if let Some(d) = clean_opt_str(ai.director) {
                            obj.insert("director".into(), serde_json::json!(d));
                        }
                    }
                    if obj.get("release_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = ai.release_year.filter(|y| (1880..=2100).contains(y)) {
                            obj.insert("release_year".into(), serde_json::json!(y));
                        }
                    }
                    if obj.get("runtime_minutes").and_then(|v| v.as_i64()).is_none() {
                        if let Some(rt) = ai.runtime_minutes.filter(|&r| r > 0 && r < 1000) {
                            obj.insert("runtime_minutes".into(), serde_json::json!(rt));
                        }
                    }
                    if is_missing_str(obj, "genres") {
                        if let Some(g) = clean_opt_str(ai.genres) {
                            obj.insert("genres".into(), serde_json::json!(g));
                        }
                    }
                    if is_missing_str(obj, "cast_summary") {
                        if let Some(cast) = clean_opt_str(ai.cast_summary) {
                            obj.insert("cast_summary".into(), serde_json::json!(cast));
                        }
                    }
                    if tmdb_overview.is_none() {
                        if let Some(ov) = clean_opt_str(ai.overview) {
                            merge_overview_into_notes(obj, &ov);
                        }
                    }
                }
            }
        }
        "series" => {
            let needs_enrichment = is_missing_str(obj, "remote_artwork_url")
                || is_missing_str(obj, "network")
                || obj.get("start_year").and_then(|v| v.as_i64()).is_none()
                || is_missing_str(obj, "genres");
            if !needs_enrichment {
                return;
            }

            let target_year = obj.get("start_year").and_then(|v| v.as_i64());
            let mut ai_cache: Option<AiSeriesEnrichment> = None;

            let mut results = TmdbService::search_series(&title).await.unwrap_or_default();

            if results.is_empty() {
                if let Some(client) = openrouter {
                    if let Some(ai) = ai_fetch_series_enrichment(client, &title, target_year, None).await {
                        if let Some(canonical) = clean_opt_str(ai.canonical_title.clone()) {
                            if !canonical.eq_ignore_ascii_case(&title) {
                                wait_for_rate_limit("tmdb").await;
                                results = TmdbService::search_series(&canonical)
                                    .await
                                    .unwrap_or_default();
                            }
                        }
                        ai_cache = Some(ai);
                    }
                }
            }

            let best = results
                .iter()
                .find(|s| {
                    s.remote_artwork_url.is_some()
                        && target_year.map(|y| s.first_air_year == Some(y)).unwrap_or(false)
                })
                .or_else(|| results.iter().find(|s| s.remote_artwork_url.is_some()))
                .or_else(|| results.first());

            let mut tmdb_overview: Option<String> = None;

            if let Some(s) = best {
                wait_for_rate_limit("tmdb").await;
                if let Ok(details) = TmdbService::get_series_details(s.tmdb_id).await {
                    if is_missing_str(obj, "remote_artwork_url") {
                        if let Some(url) = &details.remote_artwork_url {
                            obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                        }
                    }
                    if is_missing_str(obj, "remote_backdrop_url") {
                        if let Some(bg) = &details.remote_backdrop_url {
                            obj.insert("remote_backdrop_url".into(), serde_json::json!(bg));
                        }
                    }
                    if obj.get("start_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = details.first_air_year {
                            obj.insert("start_year".into(), serde_json::json!(y));
                        }
                    }
                    if obj.get("end_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = details.end_year {
                            obj.insert("end_year".into(), serde_json::json!(y));
                        }
                    }
                    if is_missing_str(obj, "network") {
                        if let Some(net) = &details.network {
                            obj.insert("network".into(), serde_json::json!(net));
                        }
                    }
                    if is_missing_str(obj, "genres") {
                        if let Some(g) = &details.genres {
                            obj.insert("genres".into(), serde_json::json!(g));
                        }
                    }
                    if let Some(ov) = &details.overview {
                        merge_overview_into_notes(obj, ov);
                        tmdb_overview = Some(ov.clone());
                    }
                } else {
                    if is_missing_str(obj, "remote_artwork_url") {
                        if let Some(url) = &s.remote_artwork_url {
                            obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                        }
                    }
                    if is_missing_str(obj, "remote_backdrop_url") {
                        if let Some(bg) = &s.remote_backdrop_url {
                            obj.insert("remote_backdrop_url".into(), serde_json::json!(bg));
                        }
                    }
                    if obj.get("start_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = s.first_air_year {
                            obj.insert("start_year".into(), serde_json::json!(y));
                        }
                    }
                    if let Some(ov) = s.overview.as_deref().filter(|s| !s.trim().is_empty()) {
                        merge_overview_into_notes(obj, ov);
                        tmdb_overview = Some(ov.to_string());
                    }
                }
            }

            let still_missing = is_missing_str(obj, "network")
                || obj.get("start_year").and_then(|v| v.as_i64()).is_none()
                || is_missing_str(obj, "genres")
                || tmdb_overview.is_none();

            if still_missing {
                let ai_opt = if ai_cache.is_some() {
                    ai_cache
                } else if let Some(client) = openrouter {
                    let known_year = obj.get("start_year").and_then(|v| v.as_i64());
                    ai_fetch_series_enrichment(client, &title, known_year, tmdb_overview.as_deref())
                        .await
                } else {
                    None
                };

                if let Some(ai) = ai_opt {
                    if is_missing_str(obj, "network") {
                        if let Some(net) = clean_opt_str(ai.network) {
                            obj.insert("network".into(), serde_json::json!(net));
                        }
                    }
                    if obj.get("start_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = ai.start_year.filter(|y| (1920..=2100).contains(y)) {
                            obj.insert("start_year".into(), serde_json::json!(y));
                        }
                    }
                    if is_missing_str(obj, "genres") {
                        if let Some(g) = clean_opt_str(ai.genres) {
                            obj.insert("genres".into(), serde_json::json!(g));
                        }
                    }
                    if tmdb_overview.is_none() {
                        if let Some(ov) = clean_opt_str(ai.overview) {
                            merge_overview_into_notes(obj, &ov);
                        }
                    }
                }
            }
        }
        "book" => {
            if !is_missing_str(obj, "remote_artwork_url") {
                return;
            }
            if let Ok(results) = search_openlibrary(&title).await {
                let best = results
                    .iter()
                    .find(|b| b.remote_artwork_url.is_some())
                    .or_else(|| results.first());

                if let Some(b) = best {
                    if let Some(url) = &b.remote_artwork_url {
                        obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                    }
                    let current_authors = obj
                        .get("authors")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim();
                    if (current_authors.is_empty() || current_authors.eq_ignore_ascii_case("unknown"))
                        && !b.authors.trim().is_empty()
                    {
                        obj.insert("authors".into(), serde_json::json!(b.authors));
                    }
                    if obj.get("publication_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = b.publication_year {
                            obj.insert("publication_year".into(), serde_json::json!(y));
                        }
                    }
                    if obj.get("publisher").map(|v| v.is_null()).unwrap_or(true) {
                        if let Some(p) = &b.publisher {
                            obj.insert("publisher".into(), serde_json::json!(p));
                        }
                    }
                    if obj.get("page_count").and_then(|v| v.as_i64()).is_none() {
                        if let Some(pc) = b.page_count {
                            obj.insert("page_count".into(), serde_json::json!(pc));
                        }
                    }
                    if obj.get("isbn13").map(|v| v.is_null()).unwrap_or(true) {
                        if let Some(isbn) = &b.isbn13 {
                            obj.insert("isbn13".into(), serde_json::json!(isbn));
                        }
                    }
                }
            }
        }
        "anime" => {
            if !is_missing_str(obj, "remote_artwork_url") {
                return;
            }
            if let Ok(results) = search_anilist(&title).await {
                let best = results
                    .iter()
                    .find(|a| a.remote_artwork_url.is_some())
                    .or_else(|| results.first());

                if let Some(a) = best {
                    if let Some(url) = &a.remote_artwork_url {
                        obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                    }
                    if obj.get("studio").and_then(|v| v.as_str()).map(|s| s.trim().is_empty()).unwrap_or(true) {
                        if let Some(studio) = &a.studio {
                            obj.insert("studio".into(), serde_json::json!(studio));
                        }
                    }
                    if obj.get("release_year").and_then(|v| v.as_i64()).is_none() {
                        if let Some(y) = a.release_year {
                            obj.insert("release_year".into(), serde_json::json!(y));
                        }
                    }
                    if obj.get("episodes_total").and_then(|v| v.as_i64()).is_none() {
                        if let Some(ep) = a.episodes_total {
                            obj.insert("episodes_total".into(), serde_json::json!(ep));
                        }
                    }
                    if obj.get("genres").map(|v| v.is_null()).unwrap_or(true) {
                        if let Some(g) = &a.genres {
                            obj.insert("genres".into(), serde_json::json!(g));
                        }
                    }
                }
            }
        }
        "game" => {
            if !is_missing_str(obj, "remote_artwork_url") {
                return;
            }
            if let Ok(results) = SteamService::search_games(&title).await {
                if let Some(g) = results
                    .iter()
                    .find(|g| g.remote_artwork_url.is_some())
                    .or_else(|| results.first())
                {
                    if let Some(url) = &g.remote_artwork_url {
                        obj.insert("remote_artwork_url".into(), serde_json::json!(url));
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires live TMDB + OpenRouter keys"]
    async fn test_live_enrich_movie_with_tmdb_and_openrouter() {
        let openrouter = crate::commands::ai::resolve_openrouter_api_key()
            .and_then(|k| crate::services::ai::OpenRouterClient::new(k, None).ok());
        assert!(
            openrouter.is_some(),
            "Expected OpenRouter key to be configured"
        );

        let mut data = serde_json::json!({
            "title": "Sammathame",
            "notes": "Auto-saved from Inbox: /movie Sammathame"
        });

        enrich_entity_data("movie", &mut data, openrouter.as_ref()).await;
        println!(
            "Enriched Sammathame: {}",
            serde_json::to_string_pretty(&data).unwrap()
        );

        assert!(data.get("remote_artwork_url").and_then(|v| v.as_str()).is_some());
        assert!(data.get("director").and_then(|v| v.as_str()).is_some());
        assert!(data.get("release_year").and_then(|v| v.as_i64()).is_some());
        assert!(data.get("genres").and_then(|v| v.as_str()).is_some());
    }
}
