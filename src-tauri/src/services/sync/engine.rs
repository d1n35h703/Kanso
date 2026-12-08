use crate::db::DbManager;
use crate::error::AppError;
use crate::services::sync::client::{
    CaptureDto, PushMutationDto, PushResult, RemoteMutationDto, SyncClient, SyncClientError,
};
use crate::services::sync::lock::ProcessSyncLock;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;
use uuid::Uuid;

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

    /// Lists captures from `sync_inbox` with optional review status filter and limit.
    pub fn list_inbox(
        conn: &Connection,
        status_filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<SyncInboxItem>, rusqlite::Error> {
        let mut query = String::from(
            "SELECT source, external_id, payload, review_status, user_notes, user_tags, seq, created_at, converted_entity_type, converted_entity_id FROM sync_inbox",
        );
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(status) = status_filter {
            query.push_str(" WHERE review_status = ?1");
            params_vec.push(Box::new(status.to_string()));
            query.push_str(" ORDER BY created_at DESC LIMIT ?2");
            params_vec.push(Box::new(limit as i64));
        } else {
            query.push_str(" ORDER BY created_at DESC LIMIT ?1");
            params_vec.push(Box::new(limit as i64));
        }

        let mut stmt = conn.prepare(&query)?;
        let params_slice: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(|b| b.as_ref()).collect();
        let rows = stmt.query_map(params_slice.as_slice(), |row| {
            let payload_str: String = row.get(2)?;
            let payload: serde_json::Value = serde_json::from_str(&payload_str)
                .unwrap_or_else(|_| serde_json::Value::String(payload_str));

            Ok(SyncInboxItem {
                source: row.get(0)?,
                external_id: row.get(1)?,
                payload,
                review_status: row.get(3)?,
                user_notes: row.get(4)?,
                user_tags: row.get(5)?,
                seq: row.get(6)?,
                created_at: row.get(7)?,
                converted_entity_type: row.get(8)?,
                converted_entity_id: row.get(9)?,
            })
        })?;

        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }
        Ok(items)
    }

    /// Updates the review decision and user metadata on an inbox capture.
    ///
    /// Validates review status is one of "pending_review", "approved", "rejected".
    /// If the capture is already converted (`converted_entity_id IS NOT NULL`), status
    /// cannot be changed away from "approved".
    pub fn update_inbox_review(
        conn: &Connection,
        source: &str,
        external_id: &str,
        review_status: &str,
        user_notes: Option<&str>,
        user_tags: Option<&str>,
    ) -> Result<bool, AppError> {
        let status_norm = review_status.trim().to_lowercase();
        const VALID_STATUSES: &[&str] = &["pending_review", "approved", "rejected"];
        if !VALID_STATUSES.contains(&status_norm.as_str()) {
            return Err(AppError::Validation(format!(
                "Invalid review status '{}'. Allowed: {:?}",
                review_status, VALID_STATUSES
            )));
        }

        // Check existing item
        let existing: Option<(String, Option<String>)> = conn
            .query_row(
                "SELECT review_status, converted_entity_id FROM sync_inbox WHERE source = ?1 AND external_id = ?2",
                params![source, external_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        let (current_status, converted_entity_id) = match existing {
            Some(e) => e,
            None => return Ok(false),
        };

        // If already converted, status cannot be changed away from approved
        if converted_entity_id.is_some() && status_norm != "approved" {
            return Err(AppError::Validation(format!(
                "Cannot change review status of an already converted capture (current: {}, attempted: {})",
                current_status, status_norm
            )));
        }

        let rows_affected = conn.execute(
            r#"
            UPDATE sync_inbox
               SET review_status = ?1,
                   user_notes = CASE WHEN ?2 IS NULL THEN user_notes ELSE NULLIF(TRIM(?2), '') END,
                   user_tags = CASE WHEN ?3 IS NULL THEN user_tags ELSE NULLIF(TRIM(?3), '') END
             WHERE source = ?4 AND external_id = ?5
            "#,
            params![status_norm, user_notes, user_tags, source, external_id],
        )?;

        Ok(rows_affected > 0)
    }

    /// Clears all reviewed (approved and rejected) items from `sync_inbox`.
    /// Leaves `pending_review` items and the durable sync watermark untouched so
    /// cleared messages are never re-pulled from the cloud bridge.
    pub fn clear_inbox_history(conn: &Connection) -> Result<usize, rusqlite::Error> {
        let deleted = conn.execute(
            "DELETE FROM sync_inbox WHERE review_status IN ('approved', 'rejected')",
            [],
        )?;
        Ok(deleted)
    }

    /// Converts an approved inbox capture into a permanent library entity using existing domain services.
    ///
    /// Invariants:
    /// - Requires capture exists and has `review_status = 'approved'`.
    /// - Rejects pending captures: must be approved first.
    /// - Rejects rejected captures: cannot be converted.
    /// - Rejects already-converted captures: duplicate conversion is prevented.
    /// - Atomicity: Entity creation and conversion tracking happen within the same SQLite transaction.
    /// - If entity creation fails, transaction rolls back cleanly, leaving capture in its prior approved state without untracked entities.
    /// - Successful conversion sets `converted_entity_type` and `converted_entity_id` while preserving `review_status = 'approved'`.
    pub fn convert_capture(
        conn: &mut Connection,
        source: &str,
        external_id: &str,
        entity_type: &str,
        entity_data: serde_json::Value,
        user_notes: Option<&str>,
        user_tags: Option<&str>,
    ) -> Result<ConvertCaptureResult, AppError> {
        let tx = conn.transaction()?;

        // 1. Guard against unapproved, rejected, duplicate conversions, or missing capture
        let (review_status, converted_entity_id): (String, Option<String>) = tx
            .query_row(
                "SELECT review_status, converted_entity_id FROM sync_inbox WHERE source = ?1 AND external_id = ?2",
                params![source, external_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Capture {}/{} not found", source, external_id)))?;

        if let Some(existing_id) = converted_entity_id {
            return Err(AppError::Validation(format!(
                "Capture has already been converted (duplicate conversion prevented, entity id: {})",
                existing_id
            )));
        }

        if review_status == "rejected" {
            return Err(AppError::Validation(
                "Rejected capture cannot be converted".to_string(),
            ));
        }

        if review_status != "approved" {
            return Err(AppError::Validation(format!(
                "Capture must be approved before conversion (current status: {})",
                review_status
            )));
        }

        // 2. Dispatch to entity creation service inside the transaction
        let entity_type_norm = entity_type.trim().to_lowercase();
        let entity_id = match entity_type_norm.as_str() {
            "website" => {
                let input: crate::db::websites::CreateWebsiteInput =
                    serde_json::from_value(entity_data).map_err(|e| {
                        AppError::Validation(format!("Invalid website data: {}", e))
                    })?;
                let rec = crate::db::websites::create_website_in_tx(&tx, input)?;
                rec.id
            }
            "project" => {
                let input: crate::db::projects::CreateProjectInput =
                    serde_json::from_value(entity_data).map_err(|e| {
                        AppError::Validation(format!("Invalid project data: {}", e))
                    })?;
                let rec = crate::db::projects::create_project_in_tx(&tx, input)?;
                rec.id
            }
            "idea" => {
                let input: crate::db::ideas::CreateIdeaInput = serde_json::from_value(entity_data)
                    .map_err(|e| AppError::Validation(format!("Invalid idea data: {}", e)))?;
                let rec = crate::db::ideas::create_idea_in_tx(&tx, input)?;
                rec.id
            }
            "game" => {
                let input: crate::db::games::CreateGameInput = serde_json::from_value(entity_data)
                    .map_err(|e| AppError::Validation(format!("Invalid game data: {}", e)))?;
                let rec = crate::db::games::create_game_in_tx(&tx, input)?;
                rec.id
            }
            "movie" => {
                let input: crate::db::movies::CreateMovieInput =
                    serde_json::from_value(entity_data)
                        .map_err(|e| AppError::Validation(format!("Invalid movie data: {}", e)))?;
                let rec = crate::db::movies::create_movie_in_tx(&tx, input)?;
                rec.id
            }
            "series" => {
                let input: crate::db::series::CreateSeriesInput =
                    serde_json::from_value(entity_data)
                        .map_err(|e| AppError::Validation(format!("Invalid series data: {}", e)))?;
                let rec = crate::db::series::create_series_in_tx(&tx, input)?;
                rec.id
            }
            "anime" => {
                let input: crate::db::anime::CreateAnimeInput = serde_json::from_value(entity_data)
                    .map_err(|e| AppError::Validation(format!("Invalid anime data: {}", e)))?;
                let rec = crate::db::anime::create_anime_in_tx(&tx, input)?;
                rec.id
            }
            "book" => {
                let input: crate::db::books::CreateBookInput = serde_json::from_value(entity_data)
                    .map_err(|e| AppError::Validation(format!("Invalid book data: {}", e)))?;
                let rec = crate::db::books::create_book_in_tx(&tx, input)?;
                rec.id
            }
            unsupported => {
                return Err(AppError::Validation(format!(
                    "Unsupported entity type for conversion: '{}'. Supported types: website, project, idea, game, movie, series, anime, book.",
                    unsupported
                )));
            }
        };

        // 3. Update sync_inbox conversion tracking inside the transaction (review_status stays 'approved')
        tx.execute(
            r#"
            UPDATE sync_inbox
               SET converted_entity_type = ?1,
                   converted_entity_id = ?2,
                   user_notes = COALESCE(?3, user_notes),
                   user_tags = COALESCE(?4, user_tags)
             WHERE source = ?5 AND external_id = ?6
            "#,
            params![
                &entity_type_norm,
                &entity_id,
                user_notes,
                user_tags,
                source,
                external_id
            ],
        )?;

        tx.commit()?;

        Ok(ConvertCaptureResult {
            source: source.to_string(),
            external_id: external_id.to_string(),
            entity_type: entity_type_norm,
            entity_id,
        })
    }

    /// Commits a single page of captures into local SQLite with full transaction durability.
    ///
    /// Precondition: WAL mode and `PRAGMA synchronous = FULL` are active.
    /// Invariant: Atomically inserts captures with `ON CONFLICT DO NOTHING` and updates
    /// `last_local_durable_seq = MAX(last_local_durable_seq, page_max_seq)`.
    /// If an error occurs, the entire transaction is rolled back by SQLite.
    pub fn commit_page_atomic(
        conn: &mut Connection,
        captures: &[CaptureDto],
        starting_watermark: i64,
    ) -> Result<(usize, usize, i64), rusqlite::Error> {
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let mut page_max_seq = starting_watermark;
        let mut inserted = 0;
        let mut duplicates = 0;

        for capture in captures {
            let payload_str = serde_json::to_string(&capture.payload).unwrap_or_default();

            let affected = tx.execute(
                r#"
                INSERT INTO sync_inbox (source, external_id, payload, review_status, seq, created_at)
                VALUES (?1, ?2, ?3, 'pending_review', ?4, datetime('now'))
                ON CONFLICT(source, external_id) DO NOTHING;
                "#,
                params![capture.source, capture.external_id, payload_str, capture.seq],
            )?;

            if affected > 0 {
                inserted += 1;
            } else {
                duplicates += 1;
            }

            if capture.seq > page_max_seq {
                page_max_seq = capture.seq;
            }
        }

        // Advance local durable watermark only after all rows in the page have processed
        tx.execute(
            r#"
            INSERT INTO sync_state (key, value, updated_at)
            VALUES ('last_local_durable_seq', CAST(?1 AS TEXT), datetime('now'))
            ON CONFLICT(key) DO UPDATE SET
                value = CAST(MAX(CAST(sync_state.value AS INTEGER), CAST(excluded.value AS INTEGER)) AS TEXT),
                updated_at = excluded.updated_at;
            "#,
            params![page_max_seq],
        )?;

        tx.commit()?;
        Ok((inserted, duplicates, page_max_seq))
    }

    /// Executes a complete synchronization cycle:
    /// 1. Acquires OS-level cross-process lock (`flock`).
    /// 2. Sets `PRAGMA synchronous = FULL`.
    /// 3. Reconciles any unconfirmed local watermark from prior crashes.
    /// 4. Iteratively pulls pages, commits each atomically into SQLite, and confirms to the cloud bridge.
    /// 5. Automatically releases the OS lock on completion.
    ///
    /// Database mutex guards are acquired only for the duration of atomic SQLite statements
    /// and released before network I/O, ensuring the returned Future is `Send` and that other
    /// desktop UI queries remain unblocked while network requests are in flight.
    pub async fn sync_cycle(
        &self,
        db_mutex: &Mutex<DbManager>,
        batch_size: i64,
        max_pages: usize,
    ) -> Result<SyncSummary, SyncEngineError> {
        // 1. Acquire OS-level cross-process lock
        let _lock = match ProcessSyncLock::try_acquire(&self.lock_path)? {
            Some(l) => l,
            None => {
                return Ok(SyncSummary {
                    status: SyncStatus::SkippedLocked,
                    pulled_count: 0,
                    inserted_count: 0,
                    duplicates_count: 0,
                    previous_watermark: 0,
                    new_watermark: 0,
                    pages_processed: 0,
                    error_message: Some("Sync lock contention: active in another process".into()),
                });
            }
        };

        // 2. Read initial watermarks & enforce SQLite safety pragmas
        let (initial_watermark, last_confirmed) = {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();
            conn.pragma_update(None, "synchronous", "FULL")?;
            conn.pragma_update(None, "foreign_keys", "ON")?;
            let local_seq = Self::get_local_durable_seq(conn)?;
            let cloud_seq = Self::get_cloud_confirmed_seq(conn)?;
            (local_seq, cloud_seq)
        };

        let mut current_watermark = initial_watermark;

        // 3. Recovery check: if local watermark is ahead of cloud confirmation,
        // retry confirming local watermark before pulling new pages
        if initial_watermark > last_confirmed {
            match self.client.confirm(initial_watermark).await {
                Ok(_) => {
                    let db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                    let _ =
                        Self::record_cloud_confirmed_seq(db_guard.connection(), initial_watermark);
                }
                Err(e) => {
                    eprintln!(
                        "[SyncEngine] Warning: startup confirmation retry for seq {} failed: {}. Continuing pull loop.",
                        initial_watermark, e
                    );
                }
            }
        }

        let mut total_pulled = 0;
        let mut total_inserted = 0;
        let mut total_duplicates = 0;
        let mut pages_processed = 0;
        let mut last_error: Option<String> = None;

        // 4. Iterative page pull & atomic commit loop
        loop {
            if pages_processed >= max_pages {
                break;
            }

            let pull_res = match self.client.pull(current_watermark, batch_size).await {
                Ok(res) => res,
                Err(e) => {
                    last_error = Some(e.to_string());
                    break;
                }
            };

            let page_len = pull_res.captures.len();
            if page_len == 0 {
                break;
            }

            pages_processed += 1;
            total_pulled += page_len;

            // Commit page into local SQLite with atomic rollback protection
            let (inserted, duplicates, new_watermark) = {
                let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                Self::commit_page_atomic(
                    db_guard.connection_mut(),
                    &pull_res.captures,
                    current_watermark,
                )?
            };

            total_inserted += inserted;
            total_duplicates += duplicates;
            current_watermark = new_watermark;

            // Send confirmation to cloud bridge
            match self.client.confirm(current_watermark).await {
                Ok(_) => {
                    let db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                    let _ =
                        Self::record_cloud_confirmed_seq(db_guard.connection(), current_watermark);
                }
                Err(e) => {
                    // Non-fatal: local commit is already durable. Watermark will be retried on next sync.
                    eprintln!(
                        "[SyncEngine] Confirmation dropped for seq {}: {}. Local transaction remains committed.",
                        current_watermark, e
                    );
                    last_error = Some(format!("Confirmation pending retry: {}", e));
                }
            }

            if !pull_res.has_more {
                break;
            }
        }

        let status = if last_error.is_some() && total_pulled > 0 {
            SyncStatus::PartialSuccess
        } else if last_error.is_some() {
            SyncStatus::Failed
        } else if total_pulled == 0 {
            SyncStatus::UpToDate
        } else {
            SyncStatus::Success
        };

        Ok(SyncSummary {
            status,
            pulled_count: total_pulled,
            inserted_count: total_inserted,
            duplicates_count: total_duplicates,
            previous_watermark: initial_watermark,
            new_watermark: current_watermark,
            pages_processed,
            error_message: last_error,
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

    /// Computes key-by-key field difference between local and remote snapshots.
    pub fn compute_field_diff(
        local: &serde_json::Value,
        remote: &serde_json::Value,
    ) -> serde_json::Value {
        let mut diff = serde_json::Map::new();
        if let (serde_json::Value::Object(loc_obj), serde_json::Value::Object(rem_obj)) =
            (local, remote)
        {
            let mut all_keys: std::collections::BTreeSet<&String> = loc_obj.keys().collect();
            for k in rem_obj.keys() {
                all_keys.insert(k);
            }
            for k in all_keys {
                let loc_val = loc_obj.get(k).unwrap_or(&serde_json::Value::Null);
                let rem_val = rem_obj.get(k).unwrap_or(&serde_json::Value::Null);
                if loc_val != rem_val {
                    let mut field_entry = serde_json::Map::new();
                    field_entry.insert("local".to_string(), loc_val.clone());
                    field_entry.insert("remote".to_string(), rem_val.clone());
                    diff.insert(k.clone(), serde_json::Value::Object(field_entry));
                }
            }
        } else if local != remote {
            let mut entry = serde_json::Map::new();
            entry.insert("local".to_string(), local.clone());
            entry.insert("remote".to_string(), remote.clone());
            diff.insert("_payload".to_string(), serde_json::Value::Object(entry));
        }
        serde_json::Value::Object(diff)
    }

    /// Lists active conflicts (`resolution_status = 'pending'`).
    pub fn list_active_conflicts(
        conn: &Connection,
    ) -> Result<Vec<ActiveConflictRecord>, rusqlite::Error> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, entity_type, entity_id, base_version, local_version, remote_version,
                   local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
                   resolution_status, created_at
            FROM sync_conflicts
            WHERE resolution_status = 'pending'
            ORDER BY created_at DESC
            "#,
        )?;

        let rows = stmt.query_map([], |row| {
            let loc_str: String = row.get(6)?;
            let rem_str: String = row.get(7)?;
            let diff_str: String = row.get(8)?;

            let local_payload = serde_json::from_str(&loc_str).unwrap_or(serde_json::json!({}));
            let remote_payload = serde_json::from_str(&rem_str).unwrap_or(serde_json::json!({}));
            let field_diff = serde_json::from_str(&diff_str).unwrap_or(serde_json::json!({}));

            let b_v: i64 = row.get(3)?;
            let l_v: i64 = row.get(4)?;
            let r_v: i64 = row.get(5)?;

            Ok(ActiveConflictRecord {
                id: row.get(0)?,
                entity_type: row.get(1)?,
                entity_id: row.get(2)?,
                base_version: b_v as u64,
                local_version: l_v as u64,
                remote_version: r_v as u64,
                local_payload,
                remote_payload,
                field_diff,
                remote_device_id: row.get(9)?,
                remote_timestamp: row.get(10)?,
                resolution_status: row.get(11)?,
                created_at: row.get(12)?,
            })
        })?;

        let mut res = Vec::new();
        for r in rows {
            res.push(r?);
        }
        Ok(res)
    }

    /// Helper to insert or update a pending sync conflict row.
    pub fn upsert_sync_conflict(
        conn: &Connection,
        entity_type: &str,
        entity_id: &str,
        base_version: i64,
        local_version: i64,
        remote_version: u64,
        local_payload: &str,
        remote_payload: &str,
        field_diff: &str,
        remote_device_id: &str,
        remote_timestamp: i64,
        now: &str,
    ) -> Result<(), rusqlite::Error> {
        let existing_conflict_id: Option<String> = conn
            .query_row(
                "SELECT id FROM sync_conflicts WHERE entity_type = ?1 AND entity_id = ?2 AND resolution_status = 'pending'",
                params![entity_type, entity_id],
                |r| r.get(0),
            )
            .optional()?;

        if let Some(conf_id) = existing_conflict_id {
            // If caller passed empty local_payload but existing conflict has one, preserve existing local_payload
            let existing_local_payload: String = conn.query_row(
                "SELECT local_payload FROM sync_conflicts WHERE id = ?1",
                [&conf_id],
                |r| r.get(0),
            )?;
            let final_local_payload = if local_payload == "{}" && existing_local_payload != "{}" {
                &existing_local_payload
            } else {
                local_payload
            };

            conn.execute(
                r#"
                UPDATE sync_conflicts
                SET base_version = ?1,
                    local_version = ?2,
                    remote_version = ?3,
                    local_payload = ?4,
                    remote_payload = ?5,
                    field_diff = ?6,
                    remote_device_id = ?7,
                    remote_timestamp = ?8,
                    created_at = ?9
                WHERE id = ?10
                "#,
                params![
                    base_version,
                    local_version,
                    remote_version as i64,
                    final_local_payload,
                    remote_payload,
                    field_diff,
                    remote_device_id,
                    remote_timestamp,
                    now,
                    &conf_id,
                ],
            )?;
        } else {
            let new_conf_id = Uuid::new_v4().to_string();
            conn.execute(
                r#"
                INSERT INTO sync_conflicts (
                    id, entity_type, entity_id, base_version, local_version,
                    remote_version, local_payload, remote_payload, field_diff,
                    remote_device_id, remote_timestamp, resolution_status, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pending', ?12)
                "#,
                params![
                    &new_conf_id,
                    entity_type,
                    entity_id,
                    base_version,
                    local_version,
                    remote_version as i64,
                    local_payload,
                    remote_payload,
                    field_diff,
                    remote_device_id,
                    remote_timestamp,
                    now,
                ],
            )?;
        }
        Ok(())
    }

    /// Performs a bounded, resumable baseline bootstrap of existing untracked local entities
    /// across all eight domain entity types.
    ///
    /// For each untracked entity, atomically creates local sync metadata in `entity_sync_state`
    /// (version = 1, is_deleted = 0) and enqueues a stable-ID pending `create` mutation at
    /// base_version 0 / version 1 in `sync_outbox`.
    ///
    /// Progress is durably persisted per entity in SQLite. Interruption or restart safely resumes
    /// from where it left off without duplicating or rewriting existing mutation IDs.
    pub fn bootstrap_legacy_entities_bounded(
        conn: &mut Connection,
        batch_limit: usize,
    ) -> Result<usize, rusqlite::Error> {
        let entity_types_and_tables = [
            ("website", "websites"),
            ("idea", "ideas"),
            ("project", "projects"),
            ("game", "games"),
            ("movie", "movies"),
            ("series", "series"),
            ("anime", "anime"),
            ("book", "books"),
        ];

        let mut bootstrapped_count = 0;

        for (etype, table) in &entity_types_and_tables {
            if bootstrapped_count >= batch_limit {
                break;
            }

            let remaining_capacity = batch_limit - bootstrapped_count;
            let query = format!(
                r#"
                SELECT id FROM {table}
                WHERE NOT EXISTS (
                    SELECT 1 FROM entity_sync_state s WHERE s.entity_type = ?1 AND s.entity_id = {table}.id
                )
                AND NOT EXISTS (
                    SELECT 1 FROM sync_outbox o WHERE o.entity_type = ?1 AND o.entity_id = {table}.id
                )
                ORDER BY created_at ASC, id ASC
                LIMIT ?2
                "#,
                table = table
            );

            let mut stmt = conn.prepare(&query)?;
            let untracked_ids: Vec<String> = stmt
                .query_map(params![etype, remaining_capacity as i64], |row| row.get(0))?
                .filter_map(Result::ok)
                .collect();

            drop(stmt);

            for id in untracked_ids {
                // Execute bootstrap for this single entity in an atomic transaction
                let tx = conn.transaction()?;

                let snapshot_opt =
                    crate::db::sync_outbox::get_untracked_entity_snapshot(&tx, etype, &id)
                        .map_err(|e| {
                            rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                                std::io::ErrorKind::Other,
                                e.to_string(),
                            )))
                        })?;

                if let Some(snapshot) = snapshot_opt {
                    crate::db::sync_outbox::record_mutation_in_tx(
                        &tx,
                        etype,
                        &id,
                        crate::db::sync_outbox::OutboxOperation::Create,
                        &snapshot,
                    )
                    .map_err(|e| {
                        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                            std::io::ErrorKind::Other,
                            e.to_string(),
                        )))
                    })?;

                    tx.commit()?;
                    bootstrapped_count += 1;
                } else {
                    let _ = tx.rollback();
                }

                if bootstrapped_count >= batch_limit {
                    break;
                }
            }
        }

        Ok(bootstrapped_count)
    }

    /// Pushes pending local outbox mutations to the Cloudflare D1 entity-replication store.
    pub async fn sync_entities_push(
        &self,
        db_mutex: &Mutex<DbManager>,
        batch_size: usize,
    ) -> Result<EntityPushSummary, SyncEngineError> {
        let _lock = match ProcessSyncLock::try_acquire(&self.lock_path)? {
            Some(l) => l,
            None => {
                return Ok(EntityPushSummary {
                    status: SyncStatus::SkippedLocked,
                    pushed_count: 0,
                    applied_count: 0,
                    conflict_count: 0,
                    pending_remaining: 0,
                    error_message: Some("Sync lock contention: active in another process".into()),
                });
            }
        };

        // 1. Recover stale in_flight rows and fetch client_device_id & pending mutations
        let (device_id, pending_mutations, pending_total) = {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();
            conn.pragma_update(None, "synchronous", "FULL")?;
            conn.pragma_update(None, "foreign_keys", "ON")?;

            // Recovery: safely reset any stale in_flight items left by previous dead processes
            conn.execute(
                "UPDATE sync_outbox SET status = 'pending', updated_at = datetime('now', 'utc') WHERE status = 'in_flight'",
                [],
            )?;

            // Bounded, resumable baseline bootstrap of untracked legacy entities
            let _ = Self::bootstrap_legacy_entities_bounded(conn, 50);

            let dev_id = crate::db::sync_outbox::get_or_create_device_id(conn)?;
            let pending = crate::db::sync_outbox::list_pending_for_push(conn, batch_size)?;
            let total: i64 = conn.query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE status = 'pending'",
                [],
                |r| r.get(0),
            )?;

            (dev_id, pending, total as usize)
        };

        if pending_mutations.is_empty() {
            return Ok(EntityPushSummary {
                status: SyncStatus::UpToDate,
                pushed_count: 0,
                applied_count: 0,
                conflict_count: 0,
                pending_remaining: 0,
                error_message: None,
            });
        }

        // 2. Prepare PushMutationDtos and mark rows in_flight
        let dtos: Vec<PushMutationDto>;
        {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();
            let now = Utc::now().to_rfc3339();

            dtos = pending_mutations
                .iter()
                .map(|m| {
                    let parsed_payload: serde_json::Value = serde_json::from_str(&m.payload)
                        .unwrap_or_else(|_| serde_json::json!({}));
                    let sync_hash = crate::db::sync_outbox::compute_sync_hash(&m.payload);
                    let version: u64 = if m.operation == "create" {
                        // Cloud Worker strictly requires create mutations to have base_version=0, version=1
                        1
                    } else {
                        // If subsequent pending mutations exist for the same entity (offline multi-edit),
                        // each mutation must step cleanly from base_version -> base_version + 1.
                        let has_later_pending: i64 = conn
                            .query_row(
                                "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = ?1 AND entity_id = ?2 AND status = 'pending' AND base_version > ?3",
                                params![&m.entity_type, &m.entity_id, m.base_version as i64],
                                |r| r.get(0),
                            )
                            .unwrap_or(0);
                        if has_later_pending > 0 {
                            m.base_version + 1
                        } else {
                            let state_version = conn
                                .query_row(
                                    "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
                                    params![&m.entity_type, &m.entity_id],
                                    |r| r.get::<_, i64>(0),
                                )
                                .map(|v| v as u64)
                                .unwrap_or(m.base_version + 1);
                            std::cmp::max(state_version, m.base_version + 1)
                        }
                    };

                    PushMutationDto {
                        mutation_id: m.mutation_id.clone(),
                        entity_type: m.entity_type.clone(),
                        entity_id: m.entity_id.clone(),
                        operation: m.operation.clone(),
                        base_version: m.base_version,
                        version,
                        sync_hash,
                        payload: parsed_payload,
                    }
                })
                .collect();

            let outbox_ids: Vec<String> = pending_mutations.iter().map(|m| m.id.clone()).collect();
            for id in &outbox_ids {
                conn.execute(
                    "UPDATE sync_outbox SET status = 'in_flight', last_attempt_at = ?1, retry_count = retry_count + 1, updated_at = ?1 WHERE id = ?2",
                    params![&now, id],
                )?;
            }
        }

        // 3. Send batch to Cloudflare Worker
        let push_res = self.client.push_mutations(&device_id, &dtos).await;

        match push_res {
            Ok(PushResult::Success(succ)) => {
                let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                let conn = db_guard.connection_mut();
                let now = Utc::now().to_rfc3339();

                let applied_set: std::collections::HashSet<String> =
                    succ.applied_mutation_ids.into_iter().collect();

                for m in &pending_mutations {
                    if applied_set.contains(&m.mutation_id) {
                        conn.execute(
                            "UPDATE sync_outbox SET status = 'applied', updated_at = ?1, error_message = NULL WHERE id = ?2",
                            params![&now, &m.id],
                        )?;
                        conn.execute(
                            "UPDATE entity_sync_state SET last_synced_at = ?1 WHERE entity_type = ?2 AND entity_id = ?3",
                            params![&now, &m.entity_type, &m.entity_id],
                        )?;
                    } else {
                        // Partial batch: not confirmed by server, reset to pending
                        conn.execute(
                            "UPDATE sync_outbox SET status = 'pending', updated_at = ?1 WHERE id = ?2",
                            params![&now, &m.id],
                        )?;
                    }
                }

                let remaining: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM sync_outbox WHERE status = 'pending'",
                    [],
                    |r| r.get(0),
                )?;

                Ok(EntityPushSummary {
                    status: SyncStatus::Success,
                    pushed_count: pending_mutations.len(),
                    applied_count: applied_set.len(),
                    conflict_count: 0,
                    pending_remaining: remaining as usize,
                    error_message: None,
                })
            }
            Ok(PushResult::Conflict(conf)) => {
                let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                let conn = db_guard.connection_mut();
                let now = Utc::now().to_rfc3339();

                let mut conflict_ids = std::collections::HashSet::new();
                let applied_set: std::collections::HashSet<&String> =
                    conf.applied_mutation_ids.iter().collect();

                for c in &conf.conflicts {
                    conflict_ids.insert(c.mutation_id.clone());

                    // Find matching outbox item
                    let matched_outbox = pending_mutations
                        .iter()
                        .find(|m| m.mutation_id == c.mutation_id);
                    let (fallback_v, local_payload_val) = match matched_outbox {
                        Some(m) => {
                            let p: serde_json::Value =
                                serde_json::from_str(&m.payload).unwrap_or(serde_json::json!({}));
                            (m.base_version + 1, p)
                        }
                        None => (1, serde_json::json!({})),
                    };

                    // Query current entity_sync_state.version so conflict remains resolvable after local edits
                    let local_v: u64 = conn
                        .query_row(
                            "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
                            params![&c.entity_type, &c.entity_id],
                            |r| r.get::<_, i64>(0),
                        )
                        .map(|v| v as u64)
                        .unwrap_or(fallback_v);

                    let local_payload_str =
                        crate::db::sync_outbox::to_canonical_json_string(&local_payload_val)
                            .unwrap_or_else(|_| "{}".to_string());
                    let remote_payload_str =
                        crate::db::sync_outbox::to_canonical_json_string(&c.server_payload)
                            .unwrap_or_else(|_| "{}".to_string());

                    let diff = Self::compute_field_diff(&local_payload_val, &c.server_payload);
                    let diff_str =
                        serde_json::to_string(&diff).unwrap_or_else(|_| "{}".to_string());

                    // Mark outbox item conflict
                    conn.execute(
                        "UPDATE sync_outbox SET status = 'conflict', error_message = ?1, updated_at = ?2 WHERE mutation_id = ?3",
                        params![&c.reason, &now, &c.mutation_id],
                    )?;

                    // Upsert sync_conflicts (preserves both versions; updates active conflict if already pending)
                    Self::upsert_sync_conflict(
                        conn,
                        &c.entity_type,
                        &c.entity_id,
                        c.client_base_version as i64,
                        local_v as i64,
                        c.server_current_version,
                        &local_payload_str,
                        &remote_payload_str,
                        &diff_str,
                        &c.server_last_device_id,
                        Utc::now().timestamp(),
                        &now,
                    )?;
                }

                // Mark already-applied mutations as 'applied'; reset remaining non-conflicting items to 'pending'
                for m in &pending_mutations {
                    if conflict_ids.contains(&m.mutation_id) {
                        continue;
                    }
                    if applied_set.contains(&m.mutation_id) {
                        conn.execute(
                            "UPDATE sync_outbox SET status = 'applied', updated_at = ?1 WHERE id = ?2",
                            params![&now, &m.id],
                        )?;
                        conn.execute(
                            "UPDATE entity_sync_state SET last_synced_at = ?1 WHERE entity_type = ?2 AND entity_id = ?3",
                            params![&now, &m.entity_type, &m.entity_id],
                        )?;
                    } else {
                        conn.execute(
                            "UPDATE sync_outbox SET status = 'pending', updated_at = ?1 WHERE id = ?2",
                            params![&now, &m.id],
                        )?;
                    }
                }

                let remaining: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM sync_outbox WHERE status = 'pending'",
                    [],
                    |r| r.get(0),
                )?;

                Ok(EntityPushSummary {
                    status: SyncStatus::PartialSuccess,
                    pushed_count: pending_mutations.len(),
                    applied_count: applied_set.len(),
                    conflict_count: conflict_ids.len(),
                    pending_remaining: remaining as usize,
                    error_message: Some("One or more mutations encountered conflicts".into()),
                })
            }
            Err(e) => {
                // Network error, offline, timeout, or 5xx: restore in_flight to pending!
                let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                let conn = db_guard.connection_mut();
                let now = Utc::now().to_rfc3339();
                let err_msg = e.to_string();

                for m in &pending_mutations {
                    conn.execute(
                        "UPDATE sync_outbox SET status = 'pending', error_message = ?1, updated_at = ?2 WHERE id = ?3",
                        params![&err_msg, &now, &m.id],
                    )?;
                }

                Ok(EntityPushSummary {
                    status: SyncStatus::Failed,
                    pushed_count: pending_mutations.len(),
                    applied_count: 0,
                    conflict_count: 0,
                    pending_remaining: pending_total,
                    error_message: Some(err_msg),
                })
            }
        }
    }

    /// Pulls remote entity mutations from Cloudflare D1 and applies clean changes or records conflicts.
    pub async fn sync_entities_pull(
        &self,
        db_mutex: &Mutex<DbManager>,
        batch_size: i64,
        max_pages: usize,
    ) -> Result<EntityPullSummary, SyncEngineError> {
        let _lock = match ProcessSyncLock::try_acquire(&self.lock_path)? {
            Some(l) => l,
            None => {
                return Ok(EntityPullSummary {
                    status: SyncStatus::SkippedLocked,
                    pulled_count: 0,
                    applied_count: 0,
                    conflict_count: 0,
                    previous_watermark: 0,
                    new_watermark: 0,
                    pages_processed: 0,
                    error_message: Some("Sync lock contention: active in another process".into()),
                });
            }
        };

        // 1. Read initial state & retry unconfirmed watermark
        let (device_id, initial_watermark, last_confirmed) = {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();
            conn.pragma_update(None, "synchronous", "FULL")?;
            conn.pragma_update(None, "foreign_keys", "ON")?;

            let dev_id = crate::db::sync_outbox::get_or_create_device_id(conn)?;
            let local_seq = Self::get_last_remote_mutation_seq(conn)?;
            let conf_seq = Self::get_last_cloud_confirmed_mutation_seq(conn)?;
            (dev_id, local_seq, conf_seq)
        };

        let mut current_watermark = initial_watermark;

        // Startup recovery: if local watermark is ahead of cloud confirmation, re-confirm
        if initial_watermark > last_confirmed {
            if let Ok(_) = self
                .client
                .confirm_mutation(&device_id, initial_watermark)
                .await
            {
                let db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                let _ = Self::record_cloud_confirmed_mutation_seq(
                    db_guard.connection(),
                    initial_watermark,
                );
            }
        }

        let mut total_pulled = 0;
        let mut total_applied = 0;
        let mut total_conflicts = 0;
        let mut pages_processed = 0;
        let mut last_error: Option<String> = None;

        // 2. Iterative pull loop
        loop {
            if pages_processed >= max_pages {
                break;
            }

            let pull_res = match self
                .client
                .pull_mutations(&device_id, current_watermark, batch_size)
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    last_error = Some(e.to_string());
                    break;
                }
            };

            let count = pull_res.mutations.len();
            if count == 0 {
                // If no mutations returned, but server scanned ahead (e.g. filtered out own mutations)
                if pull_res.mutations_after > current_watermark {
                    {
                        let mut db_guard =
                            db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                        let conn = db_guard.connection_mut();
                        Self::record_last_remote_mutation_seq(conn, pull_res.mutations_after)?;
                    }
                    current_watermark = pull_res.mutations_after;

                    if let Ok(_) = self
                        .client
                        .confirm_mutation(&device_id, current_watermark)
                        .await
                    {
                        let db_guard =
                            db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                        let _ = Self::record_cloud_confirmed_mutation_seq(
                            db_guard.connection(),
                            current_watermark,
                        );
                    }
                }
                pages_processed += 1;
                if !pull_res.has_more_mutations {
                    break;
                } else {
                    continue;
                }
            }

            pages_processed += 1;
            total_pulled += count;

            // 3. Process pulled mutations in an atomic SQLite transaction
            let apply_result = {
                let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                let conn = db_guard.connection_mut();
                Self::apply_pulled_mutations_atomic(
                    conn,
                    &pull_res.mutations,
                    pull_res.mutations_after,
                )
            };

            match apply_result {
                Ok((applied, conflicts, new_seq)) => {
                    total_applied += applied;
                    total_conflicts += conflicts;
                    current_watermark = new_seq;

                    // Send confirmation for durable commit
                    match self
                        .client
                        .confirm_mutation(&device_id, current_watermark)
                        .await
                    {
                        Ok(_) => {
                            let db_guard =
                                db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
                            let _ = Self::record_cloud_confirmed_mutation_seq(
                                db_guard.connection(),
                                current_watermark,
                            );
                        }
                        Err(e) => {
                            eprintln!("[SyncEngine] Warning: mutation confirmation dropped for seq {}: {}", current_watermark, e);
                        }
                    }
                }
                Err(e) => {
                    last_error = Some(e.to_string());
                    break;
                }
            }

            if !pull_res.has_more_mutations {
                break;
            }
        }

        let status = if last_error.is_some() && (total_applied > 0 || total_conflicts > 0) {
            SyncStatus::PartialSuccess
        } else if last_error.is_some() {
            SyncStatus::Failed
        } else if total_pulled == 0 {
            SyncStatus::UpToDate
        } else {
            SyncStatus::Success
        };

        Ok(EntityPullSummary {
            status,
            pulled_count: total_pulled,
            applied_count: total_applied,
            conflict_count: total_conflicts,
            previous_watermark: initial_watermark,
            new_watermark: current_watermark,
            pages_processed,
            error_message: last_error,
        })
    }

    /// Atomically applies a batch of pulled mutations or records conflicts, advancing cursor.
    fn apply_pulled_mutations_atomic(
        conn: &mut Connection,
        mutations: &[RemoteMutationDto],
        mutations_after: i64,
    ) -> Result<(usize, usize, i64), AppError> {
        let tx = conn.transaction()?;
        let mut applied_count = 0;
        let mut conflict_count = 0;
        let mut highest_processed_seq = 0;

        for m in mutations {
            highest_processed_seq = m.mutation_seq;

            // 1. Verify hash & canonical payload
            let canonical_payload_str =
                crate::db::sync_outbox::to_canonical_json_string(&m.payload)?;
            let computed_hash = crate::db::sync_outbox::compute_sync_hash(&canonical_payload_str);
            if computed_hash != m.sync_hash {
                return Err(AppError::Validation(format!(
                    "Sync hash mismatch for remote mutation {}: computed {} vs received {}",
                    m.mutation_id, computed_hash, m.sync_hash
                )));
            }

            // 2. Check existing entity sync state: if the local entity is already at or ahead
            // of this remote mutation's version, this mutation has already been superseded
            // (e.g. by a local conflict resolution that was pushed).
            let existing_sync: Option<(i64, i64, String)> = tx
                .query_row(
                    "SELECT version, is_deleted, sync_hash FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
                    params![&m.entity_type, &m.entity_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;

            if let Some((v, _, _)) = existing_sync {
                if (v as u64) >= m.version {
                    continue;
                }
            }

            // 3. Check for dirty local outbox mutation or existing pending conflict
            let local_outbox: Option<(String, String, i64, String)> = tx
                .query_row(
                    "SELECT id, payload, base_version, operation FROM sync_outbox WHERE entity_type = ?1 AND entity_id = ?2 AND status IN ('pending', 'in_flight') ORDER BY created_at DESC LIMIT 1",
                    params![&m.entity_type, &m.entity_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;

            let active_conflict: Option<(String, String, i64, i64)> = tx
                .query_row(
                    "SELECT id, local_payload, base_version, local_version FROM sync_conflicts WHERE entity_type = ?1 AND entity_id = ?2 AND resolution_status = 'pending'",
                    params![&m.entity_type, &m.entity_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;

            if local_outbox.is_some() || active_conflict.is_some() {
                // Dirty-local conflict or repeated remote mutation while conflict is pending!
                conflict_count += 1;

                if let Some((ref outbox_id, _, _, _)) = local_outbox {
                    // Transition outbox item to conflict (if not already)
                    tx.execute(
                        "UPDATE sync_outbox SET status = 'conflict', error_message = 'remote_mutation_collided_with_pending_local_edit', updated_at = datetime('now', 'utc') WHERE id = ?1",
                        params![outbox_id],
                    )?;
                }

                let (local_payload_str, local_base_v, local_v) =
                    if let Some((_, ref p, bv, _)) = local_outbox {
                        (p.clone(), bv, bv + 1)
                    } else if let Some((_, ref p, bv, lv)) = active_conflict {
                        (p.clone(), bv, lv)
                    } else {
                        ("{}".to_string(), 0, 1)
                    };

                let local_val: serde_json::Value =
                    serde_json::from_str(&local_payload_str).unwrap_or(serde_json::json!({}));
                let diff = Self::compute_field_diff(&local_val, &m.payload);
                let diff_str = serde_json::to_string(&diff).unwrap_or_else(|_| "{}".to_string());
                let now = Utc::now().to_rfc3339();

                Self::upsert_sync_conflict(
                    &tx,
                    &m.entity_type,
                    &m.entity_id,
                    local_base_v,
                    local_v,
                    m.version,
                    &local_payload_str,
                    &canonical_payload_str,
                    &diff_str,
                    &m.device_id,
                    m.created_at,
                    &now,
                )?;

                // Preserve local domain row without change!
                continue;
            }

            // 4. Check version validity
            let is_conflict = match (m.operation.as_str(), &existing_sync) {
                ("create", Some((_, is_del, _))) if *is_del == 0 => {
                    // Local active entity already exists!
                    true
                }
                ("update", None) => {
                    // Entity does not exist locally to update
                    true
                }
                ("update", Some((_, is_del, _))) if *is_del == 1 => {
                    // Anti-resurrection: cannot update an already deleted entity!
                    true
                }
                ("update", Some((v, _, _))) if *v as u64 != m.base_version => {
                    // Version divergence
                    true
                }
                ("delete", Some((v, _, _))) if *v as u64 != m.base_version => {
                    // Version divergence on delete
                    true
                }
                _ => false,
            };

            if is_conflict {
                conflict_count += 1;
                let local_v = existing_sync.as_ref().map(|s| s.0).unwrap_or(0);
                let local_is_deleted = existing_sync.as_ref().map(|s| s.1 == 1).unwrap_or(false);
                let local_snapshot_val: serde_json::Value = if local_is_deleted {
                    serde_json::json!({})
                } else {
                    match m.entity_type.as_str() {
                        "website" => crate::db::websites::get_website(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "project" => crate::db::projects::get_project(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "idea" => crate::db::ideas::get_idea(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "game" => crate::db::games::get_game(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "movie" => crate::db::movies::get_movie(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "series" => crate::db::series::get_series(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "anime" => crate::db::anime::get_anime(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        "book" => crate::db::books::get_book(&tx, &m.entity_id)
                            .ok()
                            .flatten()
                            .and_then(|v| serde_json::to_value(v).ok())
                            .unwrap_or_else(|| serde_json::json!({})),
                        _ => serde_json::json!({}),
                    }
                };
                let local_snapshot_str =
                    crate::db::sync_outbox::to_canonical_json_string(&local_snapshot_val)
                        .unwrap_or_else(|_| "{}".to_string());
                let diff = Self::compute_field_diff(&local_snapshot_val, &m.payload);
                let diff_str = serde_json::to_string(&diff).unwrap_or_else(|_| "{}".to_string());
                let now = Utc::now().to_rfc3339();

                Self::upsert_sync_conflict(
                    &tx,
                    &m.entity_type,
                    &m.entity_id,
                    m.base_version as i64,
                    local_v,
                    m.version,
                    &local_snapshot_str,
                    &canonical_payload_str,
                    &diff_str,
                    &m.device_id,
                    m.created_at,
                    &now,
                )?;
                continue;
            }

            // 4. Clean state: Apply remote mutation to domain table!
            if m.operation == "delete" {
                crate::services::sync::domain_apply::apply_domain_delete(
                    &tx,
                    &m.entity_type,
                    &m.entity_id,
                )?;
                tx.execute(
                    r#"
                    INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, last_synced_at, is_deleted)
                    VALUES (?1, ?2, ?3, ?4, ?5, datetime('now', 'utc'), 1)
                    ON CONFLICT(entity_type, entity_id) DO UPDATE SET
                        version = excluded.version,
                        updated_by_device = excluded.updated_by_device,
                        sync_hash = excluded.sync_hash,
                        last_synced_at = excluded.last_synced_at,
                        is_deleted = 1
                    "#,
                    params![
                        &m.entity_type,
                        &m.entity_id,
                        m.version as i64,
                        &m.device_id,
                        &m.sync_hash,
                    ],
                )?;
            } else {
                crate::services::sync::domain_apply::apply_domain_create_or_update(
                    &tx,
                    &m.entity_type,
                    &m.entity_id,
                    &m.payload,
                )?;
                tx.execute(
                    r#"
                    INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, last_synced_at, is_deleted)
                    VALUES (?1, ?2, ?3, ?4, ?5, datetime('now', 'utc'), 0)
                    ON CONFLICT(entity_type, entity_id) DO UPDATE SET
                        version = excluded.version,
                        updated_by_device = excluded.updated_by_device,
                        sync_hash = excluded.sync_hash,
                        last_synced_at = excluded.last_synced_at,
                        is_deleted = 0
                    "#,
                    params![
                        &m.entity_type,
                        &m.entity_id,
                        m.version as i64,
                        &m.device_id,
                        &m.sync_hash,
                    ],
                )?;
            }

            applied_count += 1;
        }

        // Advance cursor to mutations_after (which is >= highest_processed_seq)
        let final_seq = std::cmp::max(mutations_after, highest_processed_seq);
        Self::record_last_remote_mutation_seq(&tx, final_seq)?;

        tx.commit()?;
        Ok((applied_count, conflict_count, final_seq))
    }

    /// Complete bidirectional replication cycle: pushes local outbox changes and pulls remote mutations.
    pub async fn sync_entities_cycle(
        &self,
        db_mutex: &Mutex<DbManager>,
    ) -> Result<EntitySyncSummary, SyncEngineError> {
        let push_summary = self.sync_entities_push(db_mutex, 50).await?;
        let pull_summary = self.sync_entities_pull(db_mutex, 50, 20).await?;

        let status = if push_summary.status == SyncStatus::Failed
            || pull_summary.status == SyncStatus::Failed
        {
            SyncStatus::Failed
        } else if push_summary.status == SyncStatus::PartialSuccess
            || pull_summary.status == SyncStatus::PartialSuccess
        {
            SyncStatus::PartialSuccess
        } else if push_summary.status == SyncStatus::SkippedLocked
            || pull_summary.status == SyncStatus::SkippedLocked
        {
            SyncStatus::SkippedLocked
        } else if push_summary.status == SyncStatus::UpToDate
            && pull_summary.status == SyncStatus::UpToDate
        {
            SyncStatus::UpToDate
        } else {
            SyncStatus::Success
        };

        let err = push_summary
            .error_message
            .clone()
            .or_else(|| pull_summary.error_message.clone());

        Ok(EntitySyncSummary {
            status,
            push: push_summary,
            pull: pull_summary,
            error_message: err,
        })
    }
}
