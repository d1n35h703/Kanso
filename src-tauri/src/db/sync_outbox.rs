use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxOperation {
    Create,
    Update,
    Delete,
}

impl OutboxOperation {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxStatus {
    Pending,
    InFlight,
    Applied,
    Conflict,
    Failed,
}

impl OutboxStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InFlight => "in_flight",
            Self::Applied => "applied",
            Self::Conflict => "conflict",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntitySyncState {
    pub entity_type: String,
    pub entity_id: String,
    pub version: u64,
    pub updated_by_device: String,
    pub sync_hash: String,
    pub last_synced_at: Option<String>,
    pub is_deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxMutationRecord {
    pub id: String,
    pub mutation_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub operation: String,
    pub base_version: u64,
    pub payload: String,
    pub status: String,
    pub retry_count: u32,
    pub last_attempt_at: Option<String>,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Recursively sorts all JSON object keys lexicographically in ascending order,
/// while preserving array elements and primitive types.
pub fn canonicalize_json_value(val: &serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize_json_value(v));
            }
            serde_json::to_value(sorted).unwrap_or(serde_json::Value::Null)
        }
        serde_json::Value::Array(arr) => {
            let canonical_arr: Vec<serde_json::Value> =
                arr.iter().map(canonicalize_json_value).collect();
            serde_json::Value::Array(canonical_arr)
        }
        serde_json::Value::Number(num) => {
            if num.is_f64() {
                if let Some(f) = num.as_f64() {
                    if f.is_finite()
                        && f.fract() == 0.0
                        && f >= -9007199254740991.0
                        && f <= 9007199254740991.0
                    {
                        return serde_json::Value::Number(serde_json::Number::from(f as i64));
                    }
                }
            }
            serde_json::Value::Number(num.clone())
        }
        primitive => primitive.clone(),
    }
}

/// Converts any JSON value into a compact deterministic canonical UTF-8 string.
pub fn to_canonical_json_string(val: &serde_json::Value) -> Result<String, AppError> {
    let canonical = canonicalize_json_value(val);
    serde_json::to_string(&canonical)
        .map_err(|e| AppError::System(format!("Canonical JSON serialization failed: {}", e)))
}

/// Computes SHA-256 hash in lowercase hex of the canonical UTF-8 JSON string.
pub fn compute_sync_hash(canonical_json: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(canonical_json.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Retrieves or persists the persistent per-installation device UUID v4 in `sync_state`.
/// Preserved across application restarts.
pub fn get_or_create_device_id(conn: &Connection) -> Result<String, AppError> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT value FROM sync_state WHERE key = 'client_device_id'",
            [],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(id) = existing {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }

    let new_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    conn.execute(
        r#"
        INSERT INTO sync_state (key, value, updated_at)
        VALUES ('client_device_id', ?1, ?2)
        ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at
        "#,
        params![&new_id, &now],
    )?;

    Ok(new_id)
}

/// Atomically updates entity_sync_state and enqueues a mutation in sync_outbox.
///
/// Precondition: Must be called within the same SQLite transaction as the domain entity write.
/// Guarantees:
/// 1. New entities begin at version 1 (base_version = 0).
/// 2. Updates and Deletions increment version by exactly 1 (base_version = prior_version).
/// 3. Deletions set is_deleted = 1 and write to deletion_tombstones.
/// 4. Payloads are canonicalized and hashed via SHA-256.
/// 5. Outbox status begins as 'pending'.
/// 6. Each outbox row receives a persistent UUID v4 mutation_id.
pub fn record_mutation_in_tx(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    operation: OutboxOperation,
    raw_payload: &serde_json::Value,
) -> Result<OutboxMutationRecord, AppError> {
    let device_id = get_or_create_device_id(conn)?;
    let now = Utc::now().to_rfc3339();

    // 1. Query existing sync state to determine base_version and new_version
    let existing_state: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT version, is_deleted, sync_hash FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type, entity_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    let (effective_operation, base_version, new_version) = match (operation, &existing_state) {
        (OutboxOperation::Update, None) => {
            // First update of an untracked entity: enqueue as create at base_version 0 / version 1
            (OutboxOperation::Create, 0u64, 1u64)
        }
        (op, Some((v, _, _))) => (op, *v as u64, (*v + 1) as u64),
        (op, None) => (op, 0u64, 1u64),
    };

    let is_deleted = match effective_operation {
        OutboxOperation::Delete => 1,
        _ => 0,
    };

    // 2. Canonicalize payload and compute hash
    let canonical_payload_val = match effective_operation {
        OutboxOperation::Delete => serde_json::json!({}),
        _ => raw_payload.clone(),
    };
    let canonical_payload_str = to_canonical_json_string(&canonical_payload_val)?;
    let sync_hash = compute_sync_hash(&canonical_payload_str);

    // 3. Upsert entity_sync_state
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
            entity_type,
            entity_id,
            new_version as i64,
            &device_id,
            &sync_hash,
            is_deleted,
        ],
    )?;

    // 4. If delete operation, ensure local deletion tombstone exists
    if effective_operation == OutboxOperation::Delete {
        let existing_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type = ?1 AND entity_id = ?2",
                params![entity_type, entity_id],
                |row| row.get(0),
            )
            .unwrap_or(0);

        if existing_count == 0 {
            let tombstone_id = Uuid::new_v4().to_string();
            conn.execute(
                r#"
                INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at)
                VALUES (?1, ?2, ?3, ?4)
                "#,
                params![&tombstone_id, entity_id, entity_type, &now],
            )?;
        }
    }

    // 5. Enqueue outbox mutation
    let outbox_id = Uuid::new_v4().to_string();
    let mutation_id = Uuid::new_v4().to_string();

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
            &outbox_id,
            &mutation_id,
            entity_type,
            entity_id,
            effective_operation.as_str(),
            base_version as i64,
            &canonical_payload_str,
            &now,
        ],
    )?;

    Ok(OutboxMutationRecord {
        id: outbox_id,
        mutation_id,
        entity_type: entity_type.to_string(),
        entity_id: entity_id.to_string(),
        operation: effective_operation.as_str().to_string(),
        base_version,
        payload: canonical_payload_str,
        status: OutboxStatus::Pending.as_str().to_string(),
        retry_count: 0,
        last_attempt_at: None,
        error_message: None,
        created_at: now.clone(),
        updated_at: now,
    })
}

/// Atomically records a deletion for an entity.
/// If the entity was already tracked in entity_sync_state, enqueues a standard delete at (version + 1).
/// If the entity was untracked (legacy pre-V7 entity), atomically enqueues:
///   1. A full-snapshot `create` at base_version 0 / version 1 using `pre_delete_payload`; then
///   2. The explicit delete/tombstone mutation at base_version 1 / version 2.
/// Persists the final local sync state as deleted (version = 2, is_deleted = 1).
pub fn record_delete_mutation_in_tx(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    pre_delete_payload: &serde_json::Value,
) -> Result<OutboxMutationRecord, AppError> {
    let device_id = get_or_create_device_id(conn)?;
    let now = Utc::now().to_rfc3339();

    let existing_state: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT version, is_deleted, sync_hash FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type, entity_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    // Ensure tombstone exists
    let existing_tombstone: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type, entity_id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if existing_tombstone == 0 {
        let tombstone_id = Uuid::new_v4().to_string();
        conn.execute(
            r#"
            INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at)
            VALUES (?1, ?2, ?3, ?4)
            "#,
            params![&tombstone_id, entity_id, entity_type, &now],
        )?;
    }

    match existing_state {
        Some((v, _, _)) => {
            let new_version = (v + 1) as u64;
            let canonical_payload_str = "{}";
            let sync_hash = compute_sync_hash(canonical_payload_str);

            conn.execute(
                r#"
                INSERT INTO entity_sync_state (
                    entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, 1, NULL)
                ON CONFLICT(entity_type, entity_id) DO UPDATE SET
                    version = excluded.version,
                    updated_by_device = excluded.updated_by_device,
                    sync_hash = excluded.sync_hash,
                    is_deleted = 1
                "#,
                params![
                    entity_type,
                    entity_id,
                    new_version as i64,
                    &device_id,
                    &sync_hash,
                ],
            )?;

            let delete_outbox_id = Uuid::new_v4().to_string();
            let delete_mutation_id = Uuid::new_v4().to_string();

            conn.execute(
                r#"
                INSERT INTO sync_outbox (
                    id, mutation_id, entity_type, entity_id, operation,
                    base_version, payload, status, retry_count, last_attempt_at,
                    error_message, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, 'delete', ?5, ?6, 'pending', 0, NULL, NULL, ?7, ?7
                )
                "#,
                params![
                    &delete_outbox_id,
                    &delete_mutation_id,
                    entity_type,
                    entity_id,
                    v,
                    canonical_payload_str,
                    &now,
                ],
            )?;

            Ok(OutboxMutationRecord {
                id: delete_outbox_id,
                mutation_id: delete_mutation_id,
                entity_type: entity_type.to_string(),
                entity_id: entity_id.to_string(),
                operation: "delete".to_string(),
                base_version: v as u64,
                payload: canonical_payload_str.to_string(),
                status: OutboxStatus::Pending.as_str().to_string(),
                retry_count: 0,
                last_attempt_at: None,
                error_message: None,
                created_at: now.clone(),
                updated_at: now,
            })
        }
        None => {
            // Untracked legacy entity:
            // a. Enqueue a `create` at base_version 0 / version 1 with pre-delete snapshot.
            let create_outbox_id = Uuid::new_v4().to_string();
            let create_mutation_id = Uuid::new_v4().to_string();
            let create_canonical_str = to_canonical_json_string(pre_delete_payload)?;
            let _create_hash = compute_sync_hash(&create_canonical_str);

            conn.execute(
                r#"
                INSERT INTO sync_outbox (
                    id, mutation_id, entity_type, entity_id, operation,
                    base_version, payload, status, retry_count, last_attempt_at,
                    error_message, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, 'create', 0, ?5, 'pending', 0, NULL, NULL, ?6, ?6
                )
                "#,
                params![
                    &create_outbox_id,
                    &create_mutation_id,
                    entity_type,
                    entity_id,
                    &create_canonical_str,
                    &now,
                ],
            )?;

            // b. Enqueue a `delete` mutation at base_version 1 / version 2 with payload `{}`.
            let delete_time = (Utc::now() + chrono::Duration::milliseconds(1)).to_rfc3339();
            let delete_outbox_id = Uuid::new_v4().to_string();
            let delete_mutation_id = Uuid::new_v4().to_string();
            let delete_canonical_str = "{}";
            let delete_hash = compute_sync_hash(delete_canonical_str);

            conn.execute(
                r#"
                INSERT INTO sync_outbox (
                    id, mutation_id, entity_type, entity_id, operation,
                    base_version, payload, status, retry_count, last_attempt_at,
                    error_message, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, 'delete', 1, ?5, 'pending', 0, NULL, NULL, ?6, ?6
                )
                "#,
                params![
                    &delete_outbox_id,
                    &delete_mutation_id,
                    entity_type,
                    entity_id,
                    delete_canonical_str,
                    &delete_time,
                ],
            )?;

            // Final local sync state is deleted at version 2
            conn.execute(
                r#"
                INSERT INTO entity_sync_state (
                    entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at
                ) VALUES (?1, ?2, 2, ?3, ?4, 1, NULL)
                ON CONFLICT(entity_type, entity_id) DO UPDATE SET
                    version = 2,
                    updated_by_device = excluded.updated_by_device,
                    sync_hash = excluded.sync_hash,
                    is_deleted = 1
                "#,
                params![
                    entity_type,
                    entity_id,
                    &device_id,
                    &delete_hash,
                ],
            )?;

            Ok(OutboxMutationRecord {
                id: delete_outbox_id,
                mutation_id: delete_mutation_id,
                entity_type: entity_type.to_string(),
                entity_id: entity_id.to_string(),
                operation: "delete".to_string(),
                base_version: 1,
                payload: delete_canonical_str.to_string(),
                status: OutboxStatus::Pending.as_str().to_string(),
                retry_count: 0,
                last_attempt_at: None,
                error_message: None,
                created_at: delete_time.clone(),
                updated_at: delete_time,
            })
        }
    }
}

/// Lists outbox mutations with optional status filter and limit.
pub fn list_outbox(
    conn: &Connection,
    status: Option<&str>,
    limit: Option<usize>,
) -> Result<Vec<OutboxMutationRecord>, AppError> {
    let limit_val = limit.unwrap_or(50) as i64;
    let mut stmt = if status.is_some() {
        conn.prepare(
            r#"
            SELECT id, mutation_id, entity_type, entity_id, operation,
                   base_version, payload, status, retry_count, last_attempt_at,
                   error_message, created_at, updated_at
            FROM sync_outbox
            WHERE status = ?1
            ORDER BY created_at ASC
            LIMIT ?2
            "#,
        )?
    } else {
        conn.prepare(
            r#"
            SELECT id, mutation_id, entity_type, entity_id, operation,
                   base_version, payload, status, retry_count, last_attempt_at,
                   error_message, created_at, updated_at
            FROM sync_outbox
            ORDER BY created_at ASC
            LIMIT ?1
            "#,
        )?
    };

    let map_row = |row: &rusqlite::Row| {
        let base_v: i64 = row.get(5)?;
        Ok(OutboxMutationRecord {
            id: row.get(0)?,
            mutation_id: row.get(1)?,
            entity_type: row.get(2)?,
            entity_id: row.get(3)?,
            operation: row.get(4)?,
            base_version: base_v as u64,
            payload: row.get(6)?,
            status: row.get(7)?,
            retry_count: row.get(8)?,
            last_attempt_at: row.get(9)?,
            error_message: row.get(10)?,
            created_at: row.get(11)?,
            updated_at: row.get(12)?,
        })
    };

    let records = if let Some(st) = status {
        let rows = stmt.query_map(params![st, limit_val], map_row)?;
        rows.collect::<Result<Vec<_>, _>>()?
    } else {
        let rows = stmt.query_map(params![limit_val], map_row)?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    Ok(records)
}

/// Reads a specific entity's sync state.
pub fn get_entity_sync_state(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> Result<Option<EntitySyncState>, AppError> {
    conn.query_row(
        r#"
        SELECT entity_type, entity_id, version, updated_by_device, sync_hash, last_synced_at, is_deleted
        FROM entity_sync_state
        WHERE entity_type = ?1 AND entity_id = ?2
        "#,
        params![entity_type, entity_id],
        |row| {
            let v: i64 = row.get(2)?;
            let is_del_int: i64 = row.get(6)?;
            Ok(EntitySyncState {
                entity_type: row.get(0)?,
                entity_id: row.get(1)?,
                version: v as u64,
                updated_by_device: row.get(3)?,
                sync_hash: row.get(4)?,
                last_synced_at: row.get(5)?,
                is_deleted: is_del_int != 0,
            })
        },
    )
    .optional()
    .map_err(AppError::Database)
}

/// Lists pending mutations eligible for pushing to Cloudflare D1.
/// Enforces strict per-entity dependency ordering:
/// At most ONE mutation per (entity_type, entity_id) is selected in any batch,
/// and only if no earlier mutation for that entity is in_flight, conflict, or failed.
pub fn list_pending_for_push(
    conn: &Connection,
    limit: usize,
) -> Result<Vec<OutboxMutationRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT o.id, o.mutation_id, o.entity_type, o.entity_id, o.operation,
               o.base_version, o.payload, o.status, o.retry_count, o.last_attempt_at,
               o.error_message, o.created_at, o.updated_at
        FROM sync_outbox o
        WHERE o.status = 'pending'
          AND NOT EXISTS (
              SELECT 1 FROM sync_outbox prev
              WHERE prev.entity_type = o.entity_type
                AND prev.entity_id = o.entity_id
                AND (
                    prev.status = 'in_flight'
                    OR prev.status = 'failed'
                    OR (prev.status = 'conflict' AND EXISTS (
                        SELECT 1 FROM sync_conflicts sc
                        WHERE sc.entity_type = prev.entity_type
                          AND sc.entity_id = prev.entity_id
                          AND sc.resolution_status = 'pending'
                    ))
                    OR (prev.status = 'pending' AND (prev.created_at < o.created_at OR (prev.created_at = o.created_at AND prev.id < o.id)))
                )
          )
        ORDER BY o.created_at ASC, o.id ASC
        LIMIT ?1
        "#,
    )?;

    let rows = stmt.query_map([limit as i64], |row| {
        let b_v: i64 = row.get(5)?;

        Ok(OutboxMutationRecord {
            id: row.get(0)?,
            mutation_id: row.get(1)?,
            entity_type: row.get(2)?,
            entity_id: row.get(3)?,
            operation: row.get(4)?,
            base_version: b_v as u64,
            payload: row.get(6)?,
            status: row.get(7)?,
            retry_count: row.get(8)?,
            last_attempt_at: row.get(9)?,
            error_message: row.get(10)?,
            created_at: row.get(11)?,
            updated_at: row.get(12)?,
        })
    })?;

    let mut res = Vec::new();
    for r in rows {
        res.push(r?);
    }
    Ok(res)
}

/// Retrieves the complete canonical snapshot for an untracked local entity.
pub fn get_untracked_entity_snapshot(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> Result<Option<serde_json::Value>, AppError> {
    match entity_type {
        "website" => crate::db::websites::get_website(conn, entity_id)
            .map(|opt| opt.and_then(|w| serde_json::to_value(w).ok())),
        "idea" => crate::db::ideas::get_idea(conn, entity_id)
            .map(|opt| opt.and_then(|i| serde_json::to_value(i).ok())),
        "project" => crate::db::projects::get_project(conn, entity_id)
            .map(|opt| opt.and_then(|p| serde_json::to_value(p).ok())),
        "game" => crate::db::games::get_game(conn, entity_id)
            .map(|opt| opt.and_then(|g| serde_json::to_value(g).ok())),
        "movie" => crate::db::movies::get_movie(conn, entity_id)
            .map(|opt| opt.and_then(|m| serde_json::to_value(m).ok())),
        "series" => crate::db::series::get_series(conn, entity_id)
            .map(|opt| opt.and_then(|s| serde_json::to_value(s).ok())),
        "anime" => crate::db::anime::get_anime(conn, entity_id)
            .map(|opt| opt.and_then(|a| serde_json::to_value(a).ok())),
        "book" => crate::db::books::get_book(conn, entity_id)
            .map(|opt| opt.and_then(|b| serde_json::to_value(b).ok())),
        _ => Ok(None),
    }
}
