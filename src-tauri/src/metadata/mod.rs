use crate::error::AppError;
use serde::{Deserialize, Serialize};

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
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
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
        "variables": { "search": query }
    });

    let resp = client
        .post("https://graphql.anilist.co")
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

    Ok(results)
}

pub async fn search_openlibrary(query: &str) -> Result<Vec<BookMetadataItem>, AppError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| AppError::System(format!("HTTP client build failed: {}", e)))?;

    let encoded_query: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!(
        "https://openlibrary.org/search.json?q={}&limit=6",
        encoded_query
    );

    let resp = client
        .get(&url)
        .header("Accept", "application/json")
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

            let artwork = doc["cover_i"].as_i64().map(|id| {
                format!("https://covers.openlibrary.org/b/id/{}-L.jpg", id)
            });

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

    Ok(results)
}
