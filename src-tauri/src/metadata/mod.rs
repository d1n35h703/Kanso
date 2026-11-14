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

/// Abstract provider interface for metadata enrichment.
///
/// Designed for future zero-cost metadata resolution (e.g. OpenGraph parsing,
/// favicon auto-detection, local heuristic parsing) without introducing
/// brittle web scrapers or cloud dependencies.
pub trait WebsiteMetadataProvider: Send + Sync {
    /// Extracts metadata from the specified URL without mutating records.
    fn extract_metadata(&self, url: &str) -> Result<ExtractedWebsiteMetadata, AppError>;
}

/// Fallback heuristic provider that extracts domain/host as initial title fallback.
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
