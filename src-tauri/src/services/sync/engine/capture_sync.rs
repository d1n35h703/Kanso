use super::{SyncEngine, SyncEngineError, SyncPragmaGuard, SyncStatus, SyncSummary};
use crate::db::DbManager;
use crate::services::sync::client::CaptureDto;
use crate::services::sync::lock::ProcessSyncLock;
use rusqlite::{params, Connection, TransactionBehavior};
use std::sync::Mutex;

impl SyncEngine {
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

        // 2. Enforce SQLite safety pragmas for the sync cycle (auto-restored to NORMAL on drop)
        let _pragma_guard = SyncPragmaGuard::enter(db_mutex)?;
        let (initial_watermark, last_confirmed) = {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();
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

}
