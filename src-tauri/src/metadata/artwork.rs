use crate::error::AppError;
use crate::metadata::cache::GLOBAL_METADATA_CACHE;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use url::Url;

pub const MAX_ARTWORK_BYTES: usize = 10 * 1024 * 1024; // 10 MB
pub const ARTWORK_TIMEOUT_SECS: u64 = 10;

const ALLOWED_HOSTS: &[&str] = &[
    "image.tmdb.org",
    "s4.anilist.co",
    "covers.openlibrary.org",
    "shared.akamai.steamstatic.com",
    "cdn.cloudflare.steamstatic.com",
    "media.steampowered.com",
    "steamcdn-a.akamaihd.net",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
    Gif,
}

impl ImageFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Png => "png",
            ImageFormat::Webp => "webp",
            ImageFormat::Gif => "gif",
        }
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Png => "image/png",
            ImageFormat::Webp => "image/webp",
            ImageFormat::Gif => "image/gif",
        }
    }
}

pub struct ArtworkDownloader;

impl ArtworkDownloader {
    /// Detects verified image format from raw magic bytes.
    pub fn detect_format_from_bytes(bytes: &[u8]) -> Result<ImageFormat, AppError> {
        if bytes.len() < 12 {
            return Err(AppError::Validation(
                "Artwork file too small to verify image header magic bytes".to_string(),
            ));
        }

        // JPEG: 0xFF, 0xD8, 0xFF
        if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return Ok(ImageFormat::Jpeg);
        }

        // PNG: 0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A
        if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
            return Ok(ImageFormat::Png);
        }

        // WEBP: 'RIFF' .... 'WEBP'
        if bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
            return Ok(ImageFormat::Webp);
        }

        // GIF: 'GIF87a' or 'GIF89a'
        if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            return Ok(ImageFormat::Gif);
        }

        Err(AppError::Validation(
            "Rejected invalid artwork payload: binary contents do not match verified image magic bytes (JPEG/PNG/WEBP/GIF).".to_string(),
        ))
    }

    /// Validates that target URL is HTTPS and belongs to an approved provider CDN (or localhost in mock mode).
    pub fn validate_url(url_str: &str, allow_localhost: bool) -> Result<Url, AppError> {
        let parsed = Url::parse(url_str)
            .map_err(|e| AppError::InvalidUrl(format!("Invalid artwork URL: {}", e)))?;

        let host = parsed.host_str().unwrap_or("").to_lowercase();

        if allow_localhost && (host == "127.0.0.1" || host == "localhost") {
            return Ok(parsed);
        }

        // Must be HTTPS
        if parsed.scheme() != "https" {
            return Err(AppError::Validation(
                "Insecure artwork URL rejected: protocol must be HTTPS".to_string(),
            ));
        }

        // Host must be in allowlist
        if !ALLOWED_HOSTS.contains(&host.as_str()) {
            return Err(AppError::Validation(format!(
                "Artwork host '{}' is not in approved provider CDN allowlist ({})",
                host,
                ALLOWED_HOSTS.join(", ")
            )));
        }

        Ok(parsed)
    }

    /// Downloads and securely caches artwork to the specified cache directory.
    pub async fn download_and_cache(
        url_str: &str,
        cache_dir: &Path,
        allow_localhost: bool,
    ) -> Result<(String, PathBuf), AppError> {
        let valid_url = Self::validate_url(url_str, allow_localhost)?;

        // Ensure cache directory exists
        fs::create_dir_all(cache_dir)
            .map_err(|e| AppError::System(format!("Failed to create artwork cache dir: {}", e)))?;

        // 1. Check if this exact URL has already been downloaded and cached on disk
        let cache_key = format!("artwork_url:{}", url_str);
        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            if let Some(cached_paths) = cache.get(&cache_key) {
                if let Some((rel, abs)) = cached_paths.split_once('|') {
                    let abs_path = PathBuf::from(abs);
                    if abs_path.exists() {
                        return Ok((rel.to_string(), abs_path));
                    }
                }
            }
        }

        // HTTP Client with redirect security policy and timeout
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(ARTWORK_TIMEOUT_SECS))
            .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                if attempt.previous().len() >= 3 {
                    attempt.error("Too many redirects")
                } else if Self::validate_url(attempt.url().as_str(), allow_localhost).is_err() {
                    attempt.error("Redirect target rejected by artwork host allowlist")
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .map_err(|e| AppError::System(format!("Failed to build HTTP client: {}", e)))?;

        let mut resp = client
            .get(valid_url)
            .send()
            .await
            .map_err(|e| AppError::System(format!("Failed to download artwork: {}", e)))?;

        if !resp.status().is_success() {
            return Err(AppError::System(format!(
                "Artwork download failed with HTTP status: {}",
                resp.status()
            )));
        }

        // Check declared content length header if present
        if let Some(content_len) = resp.content_length() {
            if content_len as usize > MAX_ARTWORK_BYTES {
                return Err(AppError::Validation(format!(
                    "Artwork exceeds size limit: {} bytes > {} max",
                    content_len, MAX_ARTWORK_BYTES
                )));
            }
        }

        // Stream response incrementally so spoofed/missing Content-Length cannot exhaust memory
        let mut bytes: Vec<u8> = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| {
            AppError::System(format!("Failed to read artwork response body: {}", e))
        })? {
            if bytes.len() + chunk.len() > MAX_ARTWORK_BYTES {
                return Err(AppError::Validation(format!(
                    "Artwork payload exceeded size limit: > {} bytes",
                    MAX_ARTWORK_BYTES
                )));
            }
            bytes.extend_from_slice(&chunk);
        }

        // Verify magic bytes
        let format = Self::detect_format_from_bytes(&bytes)?;

        // Compute content SHA-256 hash
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let hash = format!("{:x}", hasher.finalize());

        let filename = format!("{}.{}", hash, format.extension());
        let file_path = cache_dir.join(&filename);

        // Canonical verification: ensure filename doesn't escape cache dir
        if let Some(parent) = file_path.parent() {
            if parent != cache_dir {
                return Err(AppError::Validation(
                    "Directory traversal detected in artwork file path".to_string(),
                ));
            }
        }

        // Write file atomically via temp sibling + rename if not already present
        if !file_path.exists() {
            let tmp_path = cache_dir.join(format!(".{}.{}.tmp", hash, uuid::Uuid::new_v4()));
            fs::write(&tmp_path, &bytes).map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                AppError::System(format!("Failed to save cached artwork to disk: {}", e))
            })?;
            fs::rename(&tmp_path, &file_path).map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                AppError::System(format!("Failed to finalize cached artwork file: {}", e))
            })?;
        }

        let relative_path = format!("artwork/{}", filename);

        if let Ok(mut cache) = GLOBAL_METADATA_CACHE.lock() {
            cache.insert(
                cache_key,
                format!("{}|{}", relative_path, file_path.to_string_lossy()),
                Duration::from_secs(86400 * 30),
            );
        }

        Ok((relative_path, file_path))
    }
}
