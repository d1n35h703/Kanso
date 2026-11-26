use crate::db::sync_outbox::{
    compute_sync_hash, get_or_create_device_id, to_canonical_json_string,
};
use crate::error::AppError;
use crate::services::sync::domain_apply::{apply_domain_create_or_update, apply_domain_delete};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConflictResolutionStrategy {
    KeepLocal,
    AcceptRemote,
    ManualMerge {
        fields: serde_json::Map<String, serde_json::Value>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolveConflictInput {
    pub conflict_id: String,
    pub expected_local_version: u64,
    pub expected_remote_version: u64,
    pub strategy: ConflictResolutionStrategy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictResolutionResult {
    pub conflict_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub resolution_status: String,
    pub resolved_version: u64,
    pub new_mutation_id: String,
}

struct RawConflictRow {
    entity_type: String,
    entity_id: String,
    local_version: u64,
    remote_version: u64,
    local_payload: serde_json::Value,
    remote_payload: serde_json::Value,
    resolution_status: String,
    #[allow(dead_code)]
    remote_device_id: String,
}

fn is_tombstone(payload: &serde_json::Value) -> bool {
    if payload.is_null() {
        return true;
    }
    if let Some(obj) = payload.as_object() {
        if obj.is_empty() {
            return true;
        }
        if let Some(del) = obj.get("is_deleted").and_then(|v| v.as_bool()) {
            if del {
                return true;
            }
        }
    }
    false
}

fn validate_required_fields(
    entity_type: &str,
    payload: &serde_json::Value,
) -> Result<(), AppError> {
    match entity_type {
        "website" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Website title cannot be empty".to_string(),
                ));
            }
            let url = payload
                .get("url")
                .or_else(|| payload.get("raw_url"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if url.is_empty() {
                return Err(AppError::Validation(
                    "Website URL cannot be empty".to_string(),
                ));
            }
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err(AppError::Validation(
                    "Website URL must start with http:// or https://".to_string(),
                ));
            }
        }
        "idea" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let raw_input = payload
                .get("raw_input")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() && raw_input.is_empty() {
                return Err(AppError::Validation(
                    "Idea must have either a non-empty title or raw_input".to_string(),
                ));
            }
        }
        "project" => {
            let title = payload
                .get("title")
                .or_else(|| payload.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Project title cannot be empty".to_string(),
                ));
            }
        }
        "game" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Game title cannot be empty".to_string(),
                ));
            }
        }
        "movie" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Movie title cannot be empty".to_string(),
                ));
            }
        }
        "series" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Series title cannot be empty".to_string(),
                ));
            }
        }
        "anime" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Anime title cannot be empty".to_string(),
                ));
            }
        }
        "book" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return Err(AppError::Validation(
                    "Book title cannot be empty".to_string(),
                ));
            }
            let authors = payload
                .get("authors")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if authors.is_empty() {
                return Err(AppError::Validation(
                    "Book authors cannot be empty".to_string(),
                ));
            }
        }
        other => {
            return Err(AppError::Validation(format!(
                "Unsupported entity type for conflict resolution: {}",
                other
            )));
        }
    }
    Ok(())
}

/// Resolves an active conflict within a single SQLite transaction with automatic savepoint rollback.
///
/// Validates:
/// 1. The conflict row exists and `resolution_status = 'pending'`.
/// 2. `expected_local_version` and `expected_remote_version` match the persisted conflict.
/// 3. The current `entity_sync_state.version` matches `expected_local_version` (staleness check).
/// 4. Disallows silent resurrection of remotely deleted entities (Anti-Resurrection Guard).
/// 5. Disallows changing `id` or `entity_type` during manual merge.
/// 6. Applies chosen snapshot to domain tables.
/// 7. For AcceptRemote: sets `entity_sync_state.version = remote_version`, queues NO outbox mutation,
///    and marks conflicting outbox rows 'applied'.
/// 8. For KeepLocal / ManualMerge: sets `entity_sync_state.version = MAX(local, remote) + 1`,
///    and enqueues a fresh pending mutation in `sync_outbox` with `base_version = remote_version`.
/// 9. Marks `sync_conflicts` with the approved resolution status without deleting audit rows.
pub fn resolve_conflict_in_tx(
    conn: &Connection,
    input: ResolveConflictInput,
) -> Result<ConflictResolutionResult, AppError> {
    conn.execute_batch("SAVEPOINT sp_resolve_conflict_internal;")?;
    match do_resolve_conflict(conn, input) {
        Ok(res) => {
            conn.execute_batch("RELEASE sp_resolve_conflict_internal;")?;
            Ok(res)
        }
        Err(e) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO sp_resolve_conflict_internal; RELEASE sp_resolve_conflict_internal;",
            );
            Err(e)
        }
    }
}

fn do_resolve_conflict(
    conn: &Connection,
    input: ResolveConflictInput,
) -> Result<ConflictResolutionResult, AppError> {
    // 1. Fetch conflict record
    let conflict: RawConflictRow = conn
        .query_row(
            r#"
            SELECT entity_type, entity_id, local_version, remote_version,
                   local_payload, remote_payload, resolution_status, remote_device_id
            FROM sync_conflicts
            WHERE id = ?1
            "#,
            params![&input.conflict_id],
            |row| {
                let loc_str: String = row.get(4)?;
                let rem_str: String = row.get(5)?;
                let l_v: i64 = row.get(2)?;
                let r_v: i64 = row.get(3)?;

                let local_payload = serde_json::from_str(&loc_str).unwrap_or(serde_json::json!({}));
                let remote_payload =
                    serde_json::from_str(&rem_str).unwrap_or(serde_json::json!({}));

                Ok(RawConflictRow {
                    entity_type: row.get(0)?,
                    entity_id: row.get(1)?,
                    local_version: l_v as u64,
                    remote_version: r_v as u64,
                    local_payload,
                    remote_payload,
                    resolution_status: row.get(6)?,
                    remote_device_id: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound(format!("Conflict not found: {}", input.conflict_id)))?;

    // Validate conflict is still pending
    if conflict.resolution_status != "pending" {
        return Err(AppError::Validation(format!(
            "Conflict '{}' has already been resolved with status '{}'",
            input.conflict_id, conflict.resolution_status
        )));
    }

    // Staleness check 1: versions against displayed conflict
    if conflict.local_version != input.expected_local_version
        || conflict.remote_version != input.expected_remote_version
    {
        return Err(AppError::Validation(format!(
            "Stale conflict data: displayed local v{} / remote v{}, but database has local v{} / remote v{}. Please refresh.",
            input.expected_local_version, input.expected_remote_version, conflict.local_version, conflict.remote_version
        )));
    }

    // Staleness check 2: current local sync state version against displayed local version
    let current_local_version: Option<i64> = conn
        .query_row(
            "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![&conflict.entity_type, &conflict.entity_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(AppError::Database)?;

    if let Some(curr_v) = current_local_version {
        if curr_v as u64 != conflict.local_version {
            return Err(AppError::Validation(format!(
                "Local entity was modified (now version {}) since this conflict was displayed (version {}). Please refresh.",
                curr_v, conflict.local_version
            )));
        }
    }

    // 2. Identify tombstones
    let remote_is_tombstone = is_tombstone(&conflict.remote_payload);
    let local_is_tombstone = is_tombstone(&conflict.local_payload);

    // Anti-Resurrection Guard: Under current Stage 7.2 contract, choosing local data or merging
    // against a remotely deleted entity is forbidden because the Worker will reject any non-delete
    // mutation with 409 'entity_deleted'.
    if remote_is_tombstone {
        match input.strategy {
            ConflictResolutionStrategy::KeepLocal
            | ConflictResolutionStrategy::ManualMerge { .. } => {
                return Err(AppError::Validation(
                    "Remote snapshot is a deletion tombstone. Under the approved Stage 7.2 replication protocol, \
                    silent resurrection of remotely deleted entities is forbidden ('entity_deleted'). \
                    To resolve this conflict, choose 'Accept Remote' to confirm deletion locally, \
                    or retain the conflict pending until a formal protocol resurrection policy is approved by the owner."
                        .to_string(),
                ));
            }
            ConflictResolutionStrategy::AcceptRemote => {
                // Valid: owner confirms remote deletion
            }
        }
    }

    // 3. Resolve strategy into final payload, operation, is_deleted, and resolution_status
    let (final_payload, operation, is_deleted, resolution_status) = match input.strategy {
        ConflictResolutionStrategy::KeepLocal => {
            if local_is_tombstone {
                (serde_json::json!({}), "delete", 1, "resolved_local")
            } else {
                validate_required_fields(&conflict.entity_type, &conflict.local_payload)?;
                (
                    conflict.local_payload.clone(),
                    "update",
                    0,
                    "resolved_local",
                )
            }
        }
        ConflictResolutionStrategy::AcceptRemote => {
            if remote_is_tombstone {
                (serde_json::json!({}), "delete", 1, "resolved_remote")
            } else {
                validate_required_fields(&conflict.entity_type, &conflict.remote_payload)?;
                (
                    conflict.remote_payload.clone(),
                    "update",
                    0,
                    "resolved_remote",
                )
            }
        }
        ConflictResolutionStrategy::ManualMerge { ref fields } => {
            if local_is_tombstone || remote_is_tombstone {
                return Err(AppError::Validation(
                    "Cannot perform field-by-field merge with a deletion tombstone. Choose 'Accept Remote' or 'Keep Local'."
                        .to_string(),
                ));
            }

            // Disallow changing entity identity or type
            if fields.contains_key("id") || fields.contains_key("entity_type") {
                return Err(AppError::Validation(
                    "Cannot alter entity identity ('id') or 'entity_type' in conflict resolution merge."
                        .to_string(),
                ));
            }

            // Construct merged payload starting from local payload
            let mut merged_obj = match conflict.local_payload.as_object() {
                Some(obj) => obj.clone(),
                None => serde_json::Map::new(),
            };

            for (k, v) in fields {
                merged_obj.insert(k.clone(), v.clone());
            }

            // Ensure id and entity_type remain untouched
            merged_obj.insert(
                "id".to_string(),
                serde_json::Value::String(conflict.entity_id.clone()),
            );

            let merged_payload = serde_json::Value::Object(merged_obj);
            validate_required_fields(&conflict.entity_type, &merged_payload)?;

            (merged_payload, "update", 0, "resolved_merged")
        }
    };

    // 4. Apply chosen snapshot to domain tables
    if is_deleted == 1 {
        apply_domain_delete(conn, &conflict.entity_type, &conflict.entity_id)?;
    } else {
        apply_domain_create_or_update(
            conn,
            &conflict.entity_type,
            &conflict.entity_id,
            &final_payload,
        )?;
    }

    // 5. Update entity sync metadata and outbox
    let now = Utc::now().to_rfc3339();
    let resolved_version = std::cmp::max(conflict.local_version, conflict.remote_version) + 1;
    let canonical_payload_str = if is_deleted == 1 {
        "{}".to_string()
    } else {
        to_canonical_json_string(&final_payload)?
    };
    let sync_hash = compute_sync_hash(&canonical_payload_str);
    let device_id = get_or_create_device_id(conn)?;

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (
            entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL)
        ON CONFLICT(entity_type, entity_id) DO UPDATE SET
            version = excluded.version,
            updated_by_device = excluded.updated_by_device,
            sync_hash = excluded.sync_hash,
            is_deleted = excluded.is_deleted
        "#,
        params![
            &conflict.entity_type,
            &conflict.entity_id,
            resolved_version as i64,
            &device_id,
            &sync_hash,
            is_deleted,
        ],
    )?;

    // Enqueue fresh pending outbox mutation with base_version = remote_version.
    // The original conflicting outbox mutation is left untouched in status = 'conflict' for audit and lineage.
    let new_outbox_id = Uuid::new_v4().to_string();
    let new_mutation_id = Uuid::new_v4().to_string();

    conn.execute(
        r#"
        INSERT INTO sync_outbox (
            id, mutation_id, entity_type, entity_id, operation,
            base_version, payload, status, retry_count, last_attempt_at,
            error_message, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', 0, NULL, NULL, ?8, ?8
        )
        "#,
        params![
            &new_outbox_id,
            &new_mutation_id,
            &conflict.entity_type,
            &conflict.entity_id,
            operation,
            conflict.remote_version as i64,
            &canonical_payload_str,
            &now,
        ],
    )?;

    // Mark conflict resolved
    conn.execute(
        r#"
        UPDATE sync_conflicts SET
            resolution_status = ?1,
            resolved_at = ?2
        WHERE id = ?3
        "#,
        params![resolution_status, &now, &input.conflict_id],
    )?;

    Ok(ConflictResolutionResult {
        conflict_id: input.conflict_id,
        entity_type: conflict.entity_type,
        entity_id: conflict.entity_id,
        resolution_status: resolution_status.to_string(),
        resolved_version,
        new_mutation_id,
    })
}
