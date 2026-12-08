use crate::db::games::PlatformRecord;
use crate::db::series::{SeriesEpisodeRecord, SeriesSeasonRecord};
use crate::error::AppError;
use rusqlite::Connection;
use std::collections::HashMap;

const CHUNK_SIZE: usize = 500;

/// Batch-loads tag names for a slice of entity IDs from an allowlisted join table.
/// Eliminates N+1 per-row tag queries across all 7 catalog list endpoints.
pub fn batch_load_tags(
    conn: &Connection,
    join_table: &str,
    fk_column: &str,
    ids: &[String],
) -> Result<HashMap<String, Vec<String>>, AppError> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    if ids.is_empty() {
        return Ok(map);
    }

    // Strict allowlist for dynamic SQL table/column identifiers
    let allowed = matches!(
        (join_table, fk_column),
        ("movie_tags", "movie_id")
            | ("book_tags", "book_id")
            | ("anime_tags", "anime_id")
            | ("game_tags", "game_id")
            | ("series_tags", "series_id")
            | ("website_tags", "website_id")
            | ("project_tags", "project_id")
    );
    if !allowed {
        return Err(AppError::Validation(format!(
            "Unsupported tag join table: {}.{}",
            join_table, fk_column
        )));
    }

    for chunk in ids.chunks(CHUNK_SIZE) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let sql = format!(
            "SELECT jt.{fk}, t.name
             FROM {jt} jt
             JOIN tags t ON t.id = jt.tag_id
             WHERE jt.{fk} IN ({ph})
             ORDER BY t.name ASC",
            fk = fk_column,
            jt = join_table,
            ph = placeholders
        );
        let mut stmt = conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> =
            chunk.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(params.as_slice(), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (entity_id, tag_name) = row?;
            map.entry(entity_id).or_default().push(tag_name);
        }
    }

    Ok(map)
}

/// Batch-loads platforms for a slice of game IDs in 1 query per 500 games.
pub fn batch_load_game_platforms(
    conn: &Connection,
    game_ids: &[String],
) -> Result<HashMap<String, Vec<PlatformRecord>>, AppError> {
    let mut map: HashMap<String, Vec<PlatformRecord>> = HashMap::new();
    if game_ids.is_empty() {
        return Ok(map);
    }

    for chunk in game_ids.chunks(CHUNK_SIZE) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let sql = format!(
            "SELECT gp.game_id, p.id, p.name, p.slug, p.icon
             FROM game_platforms gp
             JOIN platforms p ON p.id = gp.platform_id
             WHERE gp.game_id IN ({})
             ORDER BY p.name ASC",
            placeholders
        );
        let mut stmt = conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> =
            chunk.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(params.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                PlatformRecord {
                    id: row.get(1)?,
                    name: row.get(2)?,
                    slug: row.get(3)?,
                    icon: row.get(4)?,
                },
            ))
        })?;
        for row in rows {
            let (game_id, plat) = row?;
            map.entry(game_id).or_default().push(plat);
        }
    }

    Ok(map)
}

/// (replacing the N+M+1 nested loop in `list_series` -> `get_series` -> `get_series_seasons`).
pub fn batch_load_series_seasons(
    conn: &Connection,
    series_ids: &[String],
) -> Result<HashMap<String, Vec<SeriesSeasonRecord>>, AppError> {
    let mut map: HashMap<String, Vec<SeriesSeasonRecord>> = HashMap::new();
    if series_ids.is_empty() {
        return Ok(map);
    }

    for chunk in series_ids.chunks(CHUNK_SIZE) {
        let placeholders = vec!["?"; chunk.len()].join(", ");
        let params: Vec<&dyn rusqlite::ToSql> =
            chunk.iter().map(|s| s as &dyn rusqlite::ToSql).collect();

        // 1. Load all episodes for these series in one query, grouped by season_id
        let ep_sql = format!(
            "SELECT id, series_id, season_id, episode_number, title, air_date, is_watched, watched_at
             FROM series_episodes
             WHERE series_id IN ({})
             ORDER BY episode_number ASC",
            placeholders
        );
        let mut ep_stmt = conn.prepare(&ep_sql)?;
        let mut episodes_by_season: HashMap<String, Vec<SeriesEpisodeRecord>> = HashMap::new();
        let ep_rows = ep_stmt.query_map(params.as_slice(), |row| {
            let is_w: i64 = row.get(6)?;
            Ok(SeriesEpisodeRecord {
                id: row.get(0)?,
                series_id: row.get(1)?,
                season_id: row.get(2)?,
                episode_number: row.get(3)?,
                title: row.get(4)?,
                air_date: row.get(5)?,
                is_watched: is_w != 0,
                watched_at: row.get(7)?,
            })
        })?;
        for ep in ep_rows {
            let ep = ep?;
            episodes_by_season
                .entry(ep.season_id.clone())
                .or_default()
                .push(ep);
        }

        // 2. Load all seasons for these series in one query and attach pre-loaded episodes
        let season_sql = format!(
            "SELECT id, series_id, season_number, title, episode_count
             FROM series_seasons
             WHERE series_id IN ({})
             ORDER BY season_number ASC",
            placeholders
        );
        let mut season_stmt = conn.prepare(&season_sql)?;
        let season_rows = season_stmt.query_map(params.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        for s in season_rows {
            let (id, s_id, season_number, title, episode_count) = s?;
            let episodes = episodes_by_season.remove(&id).unwrap_or_default();
            map.entry(s_id.clone()).or_default().push(SeriesSeasonRecord {
                id,
                series_id: s_id,
                season_number,
                title,
                episode_count,
                episodes,
            });
        }
    }

    Ok(map)
}

fn resolve_media_table(entity_type: &str) -> Result<(&'static str, &'static str), AppError> {
    match entity_type.trim().to_lowercase().as_str() {
        "game" => Ok(("game", "games")),
        "movie" => Ok(("movie", "movies")),
        "series" => Ok(("series", "series")),
        "anime" => Ok(("anime", "anime")),
        "book" => Ok(("book", "books")),
        other => Err(AppError::Validation(format!(
            "Unsupported media entity type: {}",
            other
        ))),
    }
}

pub fn media_entity_exists(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> Result<bool, AppError> {
    let (_, table) = resolve_media_table(entity_type)?;
    let query = format!("SELECT 1 FROM {} WHERE id = ?1", table);
    let exists: Option<i64> = conn
        .query_row(&query, rusqlite::params![entity_id], |r| r.get(0))
        .ok();
    Ok(exists.is_some())
}

/// Updates cached artwork fields on a media entity and atomically records the
/// corresponding `sync_outbox` update mutation so artwork changes replicate cleanly.
pub fn update_media_artwork(
    conn: &mut Connection,
    entity_type: &str,
    entity_id: &str,
    relative_path: &str,
    remote_url: &str,
    provider_name: &str,
) -> Result<(), AppError> {
    let (canonical_type, table) = resolve_media_table(entity_type)?;
    let now = chrono::Utc::now().to_rfc3339();
    let tx = conn.transaction()?;

    let query = format!(
        "UPDATE {} SET local_artwork_path = ?1, remote_artwork_url = ?2, artwork_provider = ?3, updated_at = ?4 WHERE id = ?5",
        table
    );
    let affected = tx.execute(
        &query,
        rusqlite::params![relative_path, remote_url, provider_name, now, entity_id],
    )?;
    if affected == 0 {
        return Err(AppError::NotFound(format!(
            "Media entity {}/{} not found during update",
            table, entity_id
        )));
    }

    let payload: Option<serde_json::Value> = match canonical_type {
        "game" => crate::db::games::get_game(&tx, entity_id)?
            .map(|r| serde_json::to_value(r).map_err(|e| AppError::System(e.to_string())))
            .transpose()?,
        "movie" => crate::db::movies::get_movie(&tx, entity_id)?
            .map(|r| serde_json::to_value(r).map_err(|e| AppError::System(e.to_string())))
            .transpose()?,
        "series" => crate::db::series::get_series(&tx, entity_id)?
            .map(|r| serde_json::to_value(r).map_err(|e| AppError::System(e.to_string())))
            .transpose()?,
        "anime" => crate::db::anime::get_anime(&tx, entity_id)?
            .map(|r| serde_json::to_value(r).map_err(|e| AppError::System(e.to_string())))
            .transpose()?,
        "book" => crate::db::books::get_book(&tx, entity_id)?
            .map(|r| serde_json::to_value(r).map_err(|e| AppError::System(e.to_string())))
            .transpose()?,
        _ => None,
    };

    if let Some(payload_val) = payload {
        crate::db::sync_outbox::record_mutation_in_tx(
            &tx,
            canonical_type,
            entity_id,
            crate::db::sync_outbox::OutboxOperation::Update,
            &payload_val,
        )?;
    }

    tx.commit()?;
    Ok(())
}
