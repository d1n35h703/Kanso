use super::{ConvertCaptureResult, SyncEngine, SyncInboxItem};
use crate::error::AppError;
use rusqlite::{params, Connection, OptionalExtension};

impl SyncEngine {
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

}
