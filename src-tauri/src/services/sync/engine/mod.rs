mod capture_sync;
mod conflicts;
mod entity_sync;
mod inbox;

use crate::db::DbManager;
use crate::error::AppError;
use crate::services::sync::client::{SyncClient, SyncClientError};
use crate::services::sync::lock::ProcessSyncLock;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SyncEngineError {
    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("Database lock poisoned")]
    LockPoisoned,

    #[error("Sync client network/HTTP error: {0}")]
    Client(#[from] SyncClientError),

    #[error("I/O error with sync lockfile: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("App error: {0}")]
    App(#[from] AppError),

    #[error("Sync lock contention: sync already active in another desktop process")]
    LockContention,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncStatus {
    Success,
    UpToDate,
    SkippedLocked,
    PartialSuccess,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityPushSummary {
    pub status: SyncStatus,
    pub pushed_count: usize,
    pub applied_count: usize,
    pub conflict_count: usize,
    pub pending_remaining: usize,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityPullSummary {
    pub status: SyncStatus,
    pub pulled_count: usize,
    pub applied_count: usize,
    pub conflict_count: usize,
    pub previous_watermark: i64,
    pub new_watermark: i64,
    pub pages_processed: usize,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntitySyncSummary {
    pub status: SyncStatus,
    pub push: EntityPushSummary,
    pub pull: EntityPullSummary,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveConflictRecord {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub base_version: u64,
    pub local_version: u64,
    pub remote_version: u64,
    pub local_payload: serde_json::Value,
    pub remote_payload: serde_json::Value,
    pub field_diff: serde_json::Value,
    pub remote_device_id: String,
    pub remote_timestamp: i64,
    pub resolution_status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSummary {
    pub status: SyncStatus,
    pub pulled_count: usize,
    pub inserted_count: usize,
    pub duplicates_count: usize,
    pub previous_watermark: i64,
    pub new_watermark: i64,
    pub pages_processed: usize,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStateInfo {
    pub last_local_durable_seq: i64,
    pub last_cloud_confirmed_seq: i64,
    pub is_locked: bool,
    pub pending_review_count: usize,
    pub total_inbox_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncInboxItem {
    pub source: String,
    pub external_id: String,
    pub payload: serde_json::Value,
    pub review_status: String,
    pub user_notes: Option<String>,
    pub user_tags: Option<String>,
    pub converted_entity_type: Option<String>,
    pub converted_entity_id: Option<String>,
    pub seq: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertCaptureResult {
    pub source: String,
    pub external_id: String,
    pub entity_type: String,
    pub entity_id: String,
}

#[derive(Clone)]
pub struct SyncEngine {
    client: SyncClient,
    lock_path: PathBuf,
}

impl SyncEngine {
    pub fn new<P: AsRef<Path>>(client: SyncClient, lock_path: P) -> Self {
        Self {
            client,
            lock_path: lock_path.as_ref().to_path_buf(),
        }
    }

    pub fn client(&self) -> &SyncClient {
        &self.client
    }

    pub fn lock_path(&self) -> &Path {
        &self.lock_path
    }

    /// Reads the current local durable watermark from `sync_state`.
    pub fn get_local_durable_seq(conn: &Connection) -> Result<i64, rusqlite::Error> {
        let mut stmt =
            conn.prepare("SELECT value FROM sync_state WHERE key = 'last_local_durable_seq'")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let val_str: String = row.get(0)?;
            Ok(val_str.parse::<i64>().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    /// Reads the last sequence successfully confirmed with the cloud.
    pub fn get_cloud_confirmed_seq(conn: &Connection) -> Result<i64, rusqlite::Error> {
        let mut stmt =
            conn.prepare("SELECT value FROM sync_state WHERE key = 'last_cloud_confirmed_seq'")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let val_str: String = row.get(0)?;
            Ok(val_str.parse::<i64>().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    /// Updates the recorded cloud confirmed watermark in `sync_state`.
    pub fn record_cloud_confirmed_seq(
        conn: &Connection,
        confirmed_seq: i64,
    ) -> Result<(), rusqlite::Error> {
        conn.execute(
            r#"
            INSERT INTO sync_state (key, value, updated_at)
            VALUES ('last_cloud_confirmed_seq', CAST(?1 AS TEXT), datetime('now'))
            ON CONFLICT(key) DO UPDATE SET
                value = CAST(MAX(CAST(sync_state.value AS INTEGER), CAST(excluded.value AS INTEGER)) AS TEXT),
                updated_at = excluded.updated_at;
            "#,
            params![confirmed_seq],
        )?;
        Ok(())
    }

    /// Retrieves comprehensive sync state info and inbox metrics.
    pub fn get_status_info(&self, conn: &Connection) -> Result<SyncStateInfo, rusqlite::Error> {
        let last_local_durable_seq = Self::get_local_durable_seq(conn)?;
        let last_cloud_confirmed_seq = Self::get_cloud_confirmed_seq(conn)?;
        let is_locked = ProcessSyncLock::is_locked(&self.lock_path).unwrap_or(false);

        let pending_review_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sync_inbox WHERE review_status = 'pending_review'",
            [],
            |row| row.get(0),
        )?;

        let total_inbox_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM sync_inbox", [], |row| row.get(0))?;

        Ok(SyncStateInfo {
            last_local_durable_seq,
            last_cloud_confirmed_seq,
            is_locked,
            pending_review_count: pending_review_count as usize,
            total_inbox_count: total_inbox_count as usize,
        })
    }


    // ========================================================================
    // Phase 7: Bi-Directional Entity Synchronization Engine & Conflicts
    // ========================================================================

    /// Reads the current local remote mutation cursor from `sync_state`.
    pub fn get_last_remote_mutation_seq(conn: &Connection) -> Result<i64, rusqlite::Error> {
        let mut stmt =
            conn.prepare("SELECT value FROM sync_state WHERE key = 'last_remote_mutation_seq'")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let val_str: String = row.get(0)?;
            Ok(val_str.parse::<i64>().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    /// Records the advanced remote mutation cursor into `sync_state`.
    pub fn record_last_remote_mutation_seq(
        conn: &Connection,
        seq: i64,
    ) -> Result<(), rusqlite::Error> {
        conn.execute(
            r#"
            INSERT INTO sync_state (key, value, updated_at)
            VALUES ('last_remote_mutation_seq', CAST(?1 AS TEXT), datetime('now', 'utc'))
            ON CONFLICT(key) DO UPDATE SET
                value = CAST(MAX(CAST(sync_state.value AS INTEGER), CAST(excluded.value AS INTEGER)) AS TEXT),
                updated_at = excluded.updated_at;
            "#,
            params![seq],
        )?;
        Ok(())
    }

    /// Reads the last mutation sequence confirmed with the cloud.
    pub fn get_last_cloud_confirmed_mutation_seq(
        conn: &Connection,
    ) -> Result<i64, rusqlite::Error> {
        let mut stmt = conn.prepare(
            "SELECT value FROM sync_state WHERE key = 'last_cloud_confirmed_mutation_seq'",
        )?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let val_str: String = row.get(0)?;
            Ok(val_str.parse::<i64>().unwrap_or(0))
        } else {
            Ok(0)
        }
    }

    /// Records the confirmed mutation sequence into `sync_state`.
    pub fn record_cloud_confirmed_mutation_seq(
        conn: &Connection,
        seq: i64,
    ) -> Result<(), rusqlite::Error> {
        conn.execute(
            r#"
            INSERT INTO sync_state (key, value, updated_at)
            VALUES ('last_cloud_confirmed_mutation_seq', CAST(?1 AS TEXT), datetime('now', 'utc'))
            ON CONFLICT(key) DO UPDATE SET
                value = CAST(MAX(CAST(sync_state.value AS INTEGER), CAST(excluded.value AS INTEGER)) AS TEXT),
                updated_at = excluded.updated_at;
            "#,
            params![seq],
        )?;
        Ok(())
    }
}

/// Restores `PRAGMA synchronous = NORMAL` when a top-level sync cycle exits so
/// interactive desktop CRUD does not remain stuck in `FULL` sync mode.
pub(super) struct SyncPragmaGuard<'a> {
    db_mutex: &'a Mutex<DbManager>,
}

impl<'a> SyncPragmaGuard<'a> {
    pub(super) fn enter(db_mutex: &'a Mutex<DbManager>) -> Result<Self, SyncEngineError> {
        {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();
            conn.pragma_update(None, "synchronous", "FULL")?;
            conn.pragma_update(None, "foreign_keys", "ON")?;
        }
        Ok(Self { db_mutex })
    }
}

impl Drop for SyncPragmaGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut db_guard) = self.db_mutex.lock() {
            let _ = db_guard.connection_mut().pragma_update(None, "synchronous", "NORMAL");
        }
    }
}
