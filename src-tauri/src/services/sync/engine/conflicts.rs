use super::{ActiveConflictRecord, SyncEngine};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

impl SyncEngine {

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
}
