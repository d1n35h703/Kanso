use crate::error::AppError;
use keyring::Entry;
use serde::{Deserialize, Serialize};

pub const KEYRING_SERVICE: &str = "com.personaldesktophub.app";

pub const KEY_TMDB_API_KEY: &str = "tmdb_api_key";
pub const KEY_IGDB_CLIENT_ID: &str = "igdb_client_id";
pub const KEY_IGDB_CLIENT_SECRET: &str = "igdb_client_secret";
pub const KEY_STEAM_API_KEY: &str = "steam_api_key";
pub const KEY_GITHUB_PAT: &str = "github_pat";
pub const KEY_SYNC_BEARER_TOKEN: &str = "sync_bearer_token";
pub const KEY_SYNC_BRIDGE_URL: &str = "sync_bridge_url";
pub const KEY_OPENROUTER_API_KEY: &str = "openrouter_api_key";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialStatus {
    pub has_tmdb: bool,
    pub has_igdb: bool,
    #[serde(default)]
    pub has_steam: bool,
    #[serde(default)]
    pub has_github_pat: bool,
    #[serde(default)]
    pub has_sync_bearer_token: bool,
    #[serde(default)]
    pub has_openrouter_api_key: bool,
}

pub struct CredentialStore;

impl CredentialStore {
    pub fn set_secret(key: &str, secret: &str) -> Result<(), AppError> {
        let entry = Entry::new(KEYRING_SERVICE, key)
            .map_err(|e| AppError::System(format!("Failed to initialize keyring entry: {}", e)))?;
        entry.set_password(secret).map_err(|e| {
            AppError::System(format!("Failed to store secret in OS keyring: {}", e))
        })?;
        Ok(())
    }

    pub fn get_secret(key: &str) -> Result<Option<String>, AppError> {
        let entry = Entry::new(KEYRING_SERVICE, key)
            .map_err(|e| AppError::System(format!("Failed to initialize keyring entry: {}", e)))?;
        match entry.get_password() {
            Ok(pwd) => Ok(Some(pwd)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::System(format!(
                "Failed to retrieve secret from OS keyring: {}",
                e
            ))),
        }
    }

    pub fn delete_secret(key: &str) -> Result<(), AppError> {
        let entry = Entry::new(KEYRING_SERVICE, key)
            .map_err(|e| AppError::System(format!("Failed to initialize keyring entry: {}", e)))?;
        match entry.delete_credential() {
            Ok(_) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::System(format!(
                "Failed to delete secret from OS keyring: {}",
                e
            ))),
        }
    }

    pub fn get_status() -> Result<CredentialStatus, AppError> {
        let has_tmdb = Self::get_secret(KEY_TMDB_API_KEY)?.is_some();
        let has_igdb_id = Self::get_secret(KEY_IGDB_CLIENT_ID)?.is_some();
        let has_igdb_secret = Self::get_secret(KEY_IGDB_CLIENT_SECRET)?.is_some();
        let has_steam = Self::get_secret(KEY_STEAM_API_KEY)?.is_some();
        let has_github_pat = Self::get_secret(KEY_GITHUB_PAT)?.is_some();
        let has_sync_bearer_token = Self::get_secret(KEY_SYNC_BEARER_TOKEN)?.is_some();
        let has_openrouter_api_key = Self::get_secret(KEY_OPENROUTER_API_KEY)?.is_some();

        Ok(CredentialStatus {
            has_tmdb,
            has_igdb: has_igdb_id && has_igdb_secret,
            has_steam,
            has_github_pat,
            has_sync_bearer_token,
            has_openrouter_api_key,
        })
    }
}
