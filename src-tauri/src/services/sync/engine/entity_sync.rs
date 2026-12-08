use super::{
    EntityPullSummary, EntityPushSummary, EntitySyncSummary, SyncEngine, SyncEngineError,
    SyncPragmaGuard, SyncStatus,
};
use crate::db::DbManager;
use crate::error::AppError;
use crate::services::sync::client::{PushMutationDto, PushResult, RemoteMutationDto};
use crate::services::sync::lock::ProcessSyncLock;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;

impl SyncEngine {
    /// Performs a bounded, resumable baseline bootstrap of existing untracked local entities
    /// across all eight domain entity types.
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

        // 1. Enforce FULL sync during push (auto-restored to NORMAL on exit) and recover stale in_flight rows
        let _pragma_guard = SyncPragmaGuard::enter(db_mutex)?;
        let (device_id, pending_mutations, pending_total) = {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();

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

        // 1. Enforce FULL sync during pull (auto-restored to NORMAL on exit) and read initial state
        let _pragma_guard = SyncPragmaGuard::enter(db_mutex)?;
        let (device_id, initial_watermark, last_confirmed) = {
            let mut db_guard = db_mutex.lock().map_err(|_| SyncEngineError::LockPoisoned)?;
            let conn = db_guard.connection_mut();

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
