use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_GAME_STATUSES: &[&str] = &["Backlog", "Playing", "Completed", "Dropped", "On Hold"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformRecord {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRecord {
    pub id: String,
    pub title: String,
    pub remote_artwork_url: Option<String>,
    pub local_artwork_path: Option<String>,
    pub artwork_provider: String,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_year: Option<i64>,
    pub status: String,
    pub completion_percentage: f64,
    pub hours_played: f64,
    pub rating: Option<i64>,
    pub is_favorite: bool,
    pub notes: Option<String>,
    pub platforms: Vec<PlatformRecord>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateGameInput {
    pub title: String,
    pub remote_artwork_url: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_year: Option<i64>,
    pub status: Option<String>,
    pub completion_percentage: Option<f64>,
    pub hours_played: Option<f64>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub notes: Option<String>,
    pub platform_ids: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateGameInput {
    pub id: String,
    pub title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_year: Option<i64>,
    pub status: Option<String>,
    pub completion_percentage: Option<f64>,
    pub hours_played: Option<f64>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub notes: Option<String>,
    pub platform_ids: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GameFilter {
    pub status: Option<String>,
    pub platform_id: Option<String>,
    pub is_favorite: Option<bool>,
    pub tag: Option<String>,
    pub query: Option<String>,
}

pub fn list_platforms(conn: &Connection) -> Result<Vec<PlatformRecord>, AppError> {
    let mut stmt = conn.prepare("SELECT id, name, slug, icon FROM platforms ORDER BY name ASC")?;
    let rows = stmt.query_map([], |row| {
        Ok(PlatformRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            slug: row.get(2)?,
            icon: row.get(3)?,
        })
    })?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

fn get_game_platforms(conn: &Connection, game_id: &str) -> Result<Vec<PlatformRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.slug, p.icon
         FROM platforms p
         JOIN game_platforms gp ON gp.platform_id = p.id
         WHERE gp.game_id = ?1
         ORDER BY p.name ASC",
    )?;
    let rows = stmt.query_map([game_id], |row| {
        Ok(PlatformRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            slug: row.get(2)?,
            icon: row.get(3)?,
        })
    })?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

fn get_game_tags(conn: &Connection, game_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.name
         FROM tags t
         JOIN game_tags gt ON gt.tag_id = t.id
         WHERE gt.game_id = ?1
         ORDER BY t.name ASC",
    )?;
    let rows = stmt.query_map([game_id], |row| row.get(0))?;

    let mut tags = Vec::new();
    for r in rows {
        tags.push(r?);
    }
    Ok(tags)
}

fn sync_game_tags(
    tx: &Connection,
    game_id: &str,
    tags: &[String],
) -> Result<Vec<String>, AppError> {
    tx.execute("DELETE FROM game_tags WHERE game_id = ?1", [game_id])?;

    let mut resolved_tags = Vec::new();
    let now = Utc::now().to_rfc3339();

    for tag in tags {
        let clean = tag.trim().to_lowercase();
        if clean.is_empty() {
            continue;
        }

        let tag_id: Option<String> = tx
            .query_row(
                "SELECT id FROM tags WHERE lower(name) = ?1",
                [&clean],
                |row| row.get(0),
            )
            .optional()?;

        let tag_id = match tag_id {
            Some(id) => id,
            None => {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
                    params![new_id, clean, now],
                )?;
                new_id
            }
        };

        tx.execute(
            "INSERT OR IGNORE INTO game_tags (game_id, tag_id) VALUES (?1, ?2)",
            params![game_id, tag_id],
        )?;

        if !resolved_tags.contains(&clean) {
            resolved_tags.push(clean);
        }
    }

    resolved_tags.sort();
    Ok(resolved_tags)
}

fn sync_game_platforms(
    tx: &Connection,
    game_id: &str,
    platform_ids: &[String],
) -> Result<(), AppError> {
    tx.execute("DELETE FROM game_platforms WHERE game_id = ?1", [game_id])?;
    for pid in platform_ids {
        let clean = pid.trim();
        if !clean.is_empty() {
            tx.execute(
                "INSERT OR IGNORE INTO game_platforms (game_id, platform_id) VALUES (?1, ?2)",
                params![game_id, clean],
            )?;
        }
    }
    Ok(())
}

pub fn get_game(conn: &Connection, id: &str) -> Result<Option<GameRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, remote_artwork_url, local_artwork_path, artwork_provider,
                developer, publisher, release_year, status, completion_percentage,
                hours_played, rating, is_favorite, notes, created_at, updated_at
         FROM games
         WHERE id = ?1",
    )?;

    let maybe_game = stmt
        .query_row([id], |row| {
            let is_fav_int: i64 = row.get(12)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<i64>>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, f64>(9)?,
                row.get::<_, f64>(10)?,
                row.get::<_, Option<i64>>(11)?,
                is_fav_int != 0,
                row.get::<_, Option<String>>(13)?,
                row.get::<_, String>(14)?,
                row.get::<_, String>(15)?,
            ))
        })
        .optional()?;

    match maybe_game {
        Some((
            id,
            title,
            remote_artwork_url,
            local_artwork_path,
            artwork_provider,
            developer,
            publisher,
            release_year,
            status,
            completion_percentage,
            hours_played,
            rating,
            is_favorite,
            notes,
            created_at,
            updated_at,
        )) => {
            let platforms = get_game_platforms(conn, &id)?;
            let tags = get_game_tags(conn, &id)?;
            Ok(Some(GameRecord {
                id,
                title,
                remote_artwork_url,
                local_artwork_path,
                artwork_provider,
                developer,
                publisher,
                release_year,
                status,
                completion_percentage,
                hours_played,
                rating,
                is_favorite,
                notes,
                platforms,
                tags,
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn create_game_in_tx(
    conn: &Connection,
    input: CreateGameInput,
) -> Result<GameRecord, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Game title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or("Backlog");
    if !VALID_GAME_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid game status '{}'. Allowed: {:?}",
            status, VALID_GAME_STATUSES
        )));
    }

    let completion = input.completion_percentage.unwrap_or(0.0);
    if !(0.0..=100.0).contains(&completion) {
        return Err(AppError::Validation(format!(
            "Completion percentage must be between 0.0 and 100.0, got {}",
            completion
        )));
    }

    let hours = input.hours_played.unwrap_or(0.0);
    if !hours.is_finite() || hours < 0.0 {
        return Err(AppError::Validation(
            "Hours played must be a finite non-negative number".to_string(),
        ));
    }

    if let Some(r) = input.rating {
        if !(1..=10).contains(&r) {
            return Err(AppError::Validation(
                "Rating must be between 1 and 10".to_string(),
            ));
        }
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let is_fav = if input.is_favorite.unwrap_or(false) {
        1
    } else {
        0
    };

    conn.execute(
        "INSERT INTO games (
            id, title, remote_artwork_url, local_artwork_path, artwork_provider,
            developer, publisher, release_year, status, completion_percentage,
            hours_played, rating, is_favorite, notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, NULL, 'manual', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id,
            title,
            input.remote_artwork_url.as_deref().map(str::trim),
            input.developer.as_deref().map(str::trim),
            input.publisher.as_deref().map(str::trim),
            input.release_year,
            status,
            completion,
            hours,
            input.rating,
            is_fav,
            input.notes.as_deref().map(str::trim),
            now,
            now,
        ],
    )?;

    if let Some(ref pids) = input.platform_ids {
        sync_game_platforms(conn, &id, pids)?;
    }

    if let Some(ref tags) = input.tags {
        sync_game_tags(conn, &id, tags)?;
    }

    let record = get_game(conn, &id)?
        .ok_or_else(|| AppError::System("Failed to load created game".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Game serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "game",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(record)
}

pub fn create_game(conn: &mut Connection, input: CreateGameInput) -> Result<GameRecord, AppError> {
    let tx = conn.transaction()?;
    let record = create_game_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(record)
}

pub fn update_game(conn: &mut Connection, input: UpdateGameInput) -> Result<GameRecord, AppError> {
    let existing = get_game(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Game {} not found", input.id)))?;

    let title = input.title.as_deref().unwrap_or(&existing.title).trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Game title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or(&existing.status);
    if !VALID_GAME_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid game status '{}'. Allowed: {:?}",
            status, VALID_GAME_STATUSES
        )));
    }

    let completion = input
        .completion_percentage
        .unwrap_or(existing.completion_percentage);
    if !(0.0..=100.0).contains(&completion) {
        return Err(AppError::Validation(format!(
            "Completion percentage must be between 0.0 and 100.0, got {}",
            completion
        )));
    }

    let hours = input.hours_played.unwrap_or(existing.hours_played);
    if !hours.is_finite() || hours < 0.0 {
        return Err(AppError::Validation(
            "Hours played must be a finite non-negative number".to_string(),
        ));
    }

    let rating = input.rating.or(existing.rating);
    if let Some(r) = rating {
        if !(1..=10).contains(&r) {
            return Err(AppError::Validation(
                "Rating must be between 1 and 10".to_string(),
            ));
        }
    }

    let is_fav = if input.is_favorite.unwrap_or(existing.is_favorite) {
        1
    } else {
        0
    };
    let remote_artwork = input.remote_artwork_url.or(existing.remote_artwork_url);
    let developer = input.developer.or(existing.developer);
    let publisher = input.publisher.or(existing.publisher);
    let release_year = input.release_year.or(existing.release_year);
    let notes = input.notes.or(existing.notes);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        "UPDATE games
         SET title = ?1, remote_artwork_url = ?2, developer = ?3, publisher = ?4,
             release_year = ?5, status = ?6, completion_percentage = ?7, hours_played = ?8,
             rating = ?9, is_favorite = ?10, notes = ?11, updated_at = ?12
         WHERE id = ?13",
        params![
            title,
            remote_artwork.as_deref().map(str::trim),
            developer.as_deref().map(str::trim),
            publisher.as_deref().map(str::trim),
            release_year,
            status,
            completion,
            hours,
            rating,
            is_fav,
            notes.as_deref().map(str::trim),
            now,
            input.id
        ],
    )?;

    if let Some(ref pids) = input.platform_ids {
        sync_game_platforms(&tx, &input.id, pids)?;
    }

    if let Some(ref tags) = input.tags {
        sync_game_tags(&tx, &input.id, tags)?;
    }

    let record = get_game(&tx, &input.id)?
        .ok_or_else(|| AppError::System("Failed to load updated game".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Game serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "game",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;
    Ok(record)
}

pub fn delete_game(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_game(conn, id)?;
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM games WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|g| serde_json::to_value(g).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "game", id, &pre_payload)?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn list_games(conn: &Connection, filter: GameFilter) -> Result<Vec<GameRecord>, AppError> {
    let mut sql = "SELECT DISTINCT g.id, g.title, g.remote_artwork_url, g.local_artwork_path, g.artwork_provider,
                          g.developer, g.publisher, g.release_year, g.status, g.completion_percentage,
                          g.hours_played, g.rating, g.is_favorite, g.notes, g.created_at, g.updated_at
                   FROM games g"
        .to_string();
    let mut conditions = Vec::new();
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(ref plat) = filter.platform_id {
        sql.push_str(" JOIN game_platforms gp ON gp.game_id = g.id");
        conditions.push("gp.platform_id = ?");
        params_vec.push(Box::new(plat.clone()));
    }

    if let Some(ref tag) = filter.tag {
        sql.push_str(" JOIN game_tags gt ON gt.game_id = g.id JOIN tags t ON t.id = gt.tag_id");
        conditions.push("lower(t.name) = lower(?)");
        params_vec.push(Box::new(tag.clone()));
    }

    if let Some(ref status) = filter.status {
        if status != "all" {
            conditions.push("g.status = ?");
            params_vec.push(Box::new(status.clone()));
        }
    }

    if let Some(fav) = filter.is_favorite {
        if fav {
            conditions.push("g.is_favorite = 1");
        }
    }

    if let Some(ref query) = filter.query {
        let q = query.trim();
        if !q.is_empty() {
            conditions.push("(g.title LIKE ? OR g.developer LIKE ? OR g.notes LIKE ?)");
            let wildcard = format!("%{}%", q);
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard));
        }
    }

    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }

    sql.push_str(" ORDER BY g.updated_at DESC");

    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
    let mut stmt = conn.prepare(&sql)?;
    let mut result: Vec<GameRecord> = stmt
        .query_map(&params_slice[..], |row| {
            let is_fav_int: i64 = row.get(12)?;
            Ok(GameRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                remote_artwork_url: row.get(2)?,
                local_artwork_path: row.get(3)?,
                artwork_provider: row.get(4)?,
                developer: row.get(5)?,
                publisher: row.get(6)?,
                release_year: row.get(7)?,
                status: row.get(8)?,
                completion_percentage: row.get(9)?,
                hours_played: row.get(10)?,
                rating: row.get(11)?,
                is_favorite: is_fav_int != 0,
                notes: row.get(13)?,
                platforms: Vec::new(),
                tags: Vec::new(),
                created_at: row.get(14)?,
                updated_at: row.get(15)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let ids: Vec<String> = result.iter().map(|g| g.id.clone()).collect();
    let mut plats_map = crate::db::batch::batch_load_game_platforms(conn, &ids)?;
    let mut tags_map = crate::db::batch::batch_load_tags(conn, "game_tags", "game_id", &ids)?;
    for g in &mut result {
        if let Some(plats) = plats_map.remove(&g.id) {
            g.platforms = plats;
        }
        if let Some(tags) = tags_map.remove(&g.id) {
            g.tags = tags;
        }
    }
    Ok(result)
}
