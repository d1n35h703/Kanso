use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_ANIME_STATUSES: &[&str] = &[
    "Plan to Watch",
    "Watching",
    "Completed",
    "Dropped",
    "On Hold",
];
pub const VALID_ANIME_FORMATS: &[&str] = &["TV", "Movie", "OVA", "ONA", "Special"];
pub const VALID_ANIME_SEASONS: &[&str] = &["Winter", "Spring", "Summer", "Fall"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimeRecord {
    pub id: String,
    pub title: String,
    pub romaji_title: Option<String>,
    pub english_title: Option<String>,
    pub native_title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub local_artwork_path: Option<String>,
    pub artwork_provider: String,
    pub studio: Option<String>,
    pub format: String,
    pub season: Option<String>,
    pub release_year: Option<i64>,
    pub episodes_total: Option<i64>,
    pub episodes_watched: i64,
    pub status: String,
    pub rating: Option<i64>,
    pub is_favorite: bool,
    pub genres: Option<String>,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateAnimeInput {
    pub title: String,
    pub romaji_title: Option<String>,
    pub english_title: Option<String>,
    pub native_title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub studio: Option<String>,
    pub format: Option<String>,
    pub season: Option<String>,
    pub release_year: Option<i64>,
    pub episodes_total: Option<i64>,
    pub episodes_watched: Option<i64>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub genres: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateAnimeInput {
    pub id: String,
    pub title: Option<String>,
    pub romaji_title: Option<String>,
    pub english_title: Option<String>,
    pub native_title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub studio: Option<String>,
    pub format: Option<String>,
    pub season: Option<String>,
    pub release_year: Option<i64>,
    pub episodes_total: Option<i64>,
    pub episodes_watched: Option<i64>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub genres: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AnimeFilter {
    pub status: Option<String>,
    pub format: Option<String>,
    pub is_favorite: Option<bool>,
    pub tag: Option<String>,
    pub query: Option<String>,
}

fn get_anime_tags(conn: &Connection, anime_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.name
         FROM tags t
         JOIN anime_tags at ON at.tag_id = t.id
         WHERE at.anime_id = ?1
         ORDER BY t.name ASC",
    )?;
    let rows = stmt.query_map([anime_id], |row| row.get(0))?;

    let mut tags = Vec::new();
    for r in rows {
        tags.push(r?);
    }
    Ok(tags)
}

fn sync_anime_tags(
    tx: &Connection,
    anime_id: &str,
    tags: &[String],
) -> Result<Vec<String>, AppError> {
    tx.execute("DELETE FROM anime_tags WHERE anime_id = ?1", [anime_id])?;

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
            "INSERT OR IGNORE INTO anime_tags (anime_id, tag_id) VALUES (?1, ?2)",
            params![anime_id, tag_id],
        )?;

        if !resolved_tags.contains(&clean) {
            resolved_tags.push(clean);
        }
    }

    resolved_tags.sort();
    Ok(resolved_tags)
}

pub fn get_anime(conn: &Connection, id: &str) -> Result<Option<AnimeRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, romaji_title, english_title, native_title,
                remote_artwork_url, local_artwork_path, artwork_provider,
                studio, format, season, release_year, episodes_total,
                episodes_watched, status, rating, is_favorite, genres,
                notes, created_at, updated_at
         FROM anime
         WHERE id = ?1",
    )?;

    let maybe_anime = stmt
        .query_row([id], |row| {
            let is_fav_int: i64 = row.get(16)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, Option<i64>>(11)?,
                row.get::<_, Option<i64>>(12)?,
                row.get::<_, i64>(13)?,
                row.get::<_, String>(14)?,
                row.get::<_, Option<i64>>(15)?,
                is_fav_int != 0,
                row.get::<_, Option<String>>(17)?,
                row.get::<_, Option<String>>(18)?,
                row.get::<_, String>(19)?,
                row.get::<_, String>(20)?,
            ))
        })
        .optional()?;

    match maybe_anime {
        Some((
            id,
            title,
            romaji_title,
            english_title,
            native_title,
            remote_artwork_url,
            local_artwork_path,
            artwork_provider,
            studio,
            format,
            season,
            release_year,
            episodes_total,
            episodes_watched,
            status,
            rating,
            is_favorite,
            genres,
            notes,
            created_at,
            updated_at,
        )) => {
            let tags = get_anime_tags(conn, &id)?;
            Ok(Some(AnimeRecord {
                id,
                title,
                romaji_title,
                english_title,
                native_title,
                remote_artwork_url,
                local_artwork_path,
                artwork_provider,
                studio,
                format,
                season,
                release_year,
                episodes_total,
                episodes_watched,
                status,
                rating,
                is_favorite,
                genres,
                notes,
                tags,
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn create_anime_in_tx(
    conn: &Connection,
    input: CreateAnimeInput,
) -> Result<AnimeRecord, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Anime title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or("Plan to Watch");
    if !VALID_ANIME_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid anime status '{}'. Allowed: {:?}",
            status, VALID_ANIME_STATUSES
        )));
    }

    let format = input.format.as_deref().unwrap_or("TV");
    if !VALID_ANIME_FORMATS.contains(&format) {
        return Err(AppError::Validation(format!(
            "Invalid anime format '{}'. Allowed: {:?}",
            format, VALID_ANIME_FORMATS
        )));
    }

    if let Some(ref s) = input.season {
        if !VALID_ANIME_SEASONS.contains(&s.as_str()) {
            return Err(AppError::Validation(format!(
                "Invalid anime season '{}'. Allowed: {:?}",
                s, VALID_ANIME_SEASONS
            )));
        }
    }

    let watched = input.episodes_watched.unwrap_or(0);
    if watched < 0 {
        return Err(AppError::Validation(
            "Watched episodes cannot be negative".to_string(),
        ));
    }

    if let Some(total) = input.episodes_total {
        if total < 1 {
            return Err(AppError::Validation(
                "Total episodes must be at least 1 when specified".to_string(),
            ));
        }
        if watched > total {
            return Err(AppError::Validation(format!(
                "Watched episodes ({}) cannot exceed total episodes ({})",
                watched, total
            )));
        }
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
        "INSERT INTO anime (
            id, title, romaji_title, english_title, native_title,
            remote_artwork_url, local_artwork_path, artwork_provider,
            studio, format, season, release_year, episodes_total,
            episodes_watched, status, rating, is_favorite, genres,
            notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 'manual', ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            id,
            title,
            input.romaji_title.as_deref().map(str::trim),
            input.english_title.as_deref().map(str::trim),
            input.native_title.as_deref().map(str::trim),
            input.remote_artwork_url.as_deref().map(str::trim),
            input.studio.as_deref().map(str::trim),
            format,
            input.season.as_deref().map(str::trim),
            input.release_year,
            input.episodes_total,
            watched,
            status,
            input.rating,
            is_fav,
            input.genres.as_deref().map(str::trim),
            input.notes.as_deref().map(str::trim),
            now,
            now,
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_anime_tags(conn, &id, tags)?;
    }

    let record = get_anime(conn, &id)?
        .ok_or_else(|| AppError::System("Failed to load created anime".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Anime serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "anime",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(record)
}

pub fn create_anime(
    conn: &mut Connection,
    input: CreateAnimeInput,
) -> Result<AnimeRecord, AppError> {
    let tx = conn.transaction()?;
    let record = create_anime_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(record)
}

pub fn update_anime(
    conn: &mut Connection,
    input: UpdateAnimeInput,
) -> Result<AnimeRecord, AppError> {
    let existing = get_anime(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Anime {} not found", input.id)))?;

    let title = input.title.as_deref().unwrap_or(&existing.title).trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Anime title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or(&existing.status);
    if !VALID_ANIME_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid anime status '{}'. Allowed: {:?}",
            status, VALID_ANIME_STATUSES
        )));
    }

    let format = input.format.as_deref().unwrap_or(&existing.format);
    if !VALID_ANIME_FORMATS.contains(&format) {
        return Err(AppError::Validation(format!(
            "Invalid anime format '{}'. Allowed: {:?}",
            format, VALID_ANIME_FORMATS
        )));
    }

    let season = input.season.or(existing.season);
    if let Some(ref s) = season {
        if !VALID_ANIME_SEASONS.contains(&s.as_str()) {
            return Err(AppError::Validation(format!(
                "Invalid anime season '{}'. Allowed: {:?}",
                s, VALID_ANIME_SEASONS
            )));
        }
    }

    let watched = input.episodes_watched.unwrap_or(existing.episodes_watched);
    if watched < 0 {
        return Err(AppError::Validation(
            "Watched episodes cannot be negative".to_string(),
        ));
    }

    let total = if input.episodes_total.is_some() {
        input.episodes_total
    } else {
        existing.episodes_total
    };
    if let Some(tot) = total {
        if tot < 1 {
            return Err(AppError::Validation(
                "Total episodes must be at least 1 when specified".to_string(),
            ));
        }
        if watched > tot {
            return Err(AppError::Validation(format!(
                "Watched episodes ({}) cannot exceed total episodes ({})",
                watched, tot
            )));
        }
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
    let romaji = input.romaji_title.or(existing.romaji_title);
    let english = input.english_title.or(existing.english_title);
    let native = input.native_title.or(existing.native_title);
    let remote_artwork = input.remote_artwork_url.or(existing.remote_artwork_url);
    let studio = input.studio.or(existing.studio);
    let release_year = input.release_year.or(existing.release_year);
    let genres = input.genres.or(existing.genres);
    let notes = input.notes.or(existing.notes);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        "UPDATE anime
         SET title = ?1, romaji_title = ?2, english_title = ?3, native_title = ?4,
             remote_artwork_url = ?5, studio = ?6, format = ?7, season = ?8,
             release_year = ?9, episodes_total = ?10, episodes_watched = ?11,
             status = ?12, rating = ?13, is_favorite = ?14, genres = ?15,
             notes = ?16, updated_at = ?17
         WHERE id = ?18",
        params![
            title,
            romaji.as_deref().map(str::trim),
            english.as_deref().map(str::trim),
            native.as_deref().map(str::trim),
            remote_artwork.as_deref().map(str::trim),
            studio.as_deref().map(str::trim),
            format,
            season.as_deref().map(str::trim),
            release_year,
            total,
            watched,
            status,
            rating,
            is_fav,
            genres.as_deref().map(str::trim),
            notes.as_deref().map(str::trim),
            now,
            input.id
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_anime_tags(&tx, &input.id, tags)?;
    }

    let record = get_anime(&tx, &input.id)?
        .ok_or_else(|| AppError::System("Failed to load updated anime".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Anime serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "anime",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;
    Ok(record)
}

pub fn increment_anime_episode(conn: &mut Connection, id: &str) -> Result<AnimeRecord, AppError> {
    let existing = get_anime(conn, id)?
        .ok_or_else(|| AppError::NotFound(format!("Anime {} not found", id)))?;

    if let Some(total) = existing.episodes_total {
        if existing.episodes_watched >= total {
            return Ok(existing); // already maxed
        }
    }

    let next_watched = existing.episodes_watched + 1;
    let next_status = if let Some(total) = existing.episodes_total {
        if next_watched >= total {
            "Completed".to_string()
        } else if existing.status == "Plan to Watch" {
            "Watching".to_string()
        } else {
            existing.status.clone()
        }
    } else if existing.status == "Plan to Watch" {
        "Watching".to_string()
    } else {
        existing.status.clone()
    };

    update_anime(
        conn,
        UpdateAnimeInput {
            id: id.to_string(),
            episodes_watched: Some(next_watched),
            status: Some(next_status),
            ..Default::default()
        },
    )
}

pub fn delete_anime(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_anime(conn, id)?;
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM anime WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|a| serde_json::to_value(a).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "anime", id, &pre_payload)?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn list_anime(conn: &Connection, filter: AnimeFilter) -> Result<Vec<AnimeRecord>, AppError> {
    let mut sql = "SELECT DISTINCT a.id, a.title, a.romaji_title, a.english_title, a.native_title,
                          a.remote_artwork_url, a.local_artwork_path, a.artwork_provider,
                          a.studio, a.format, a.season, a.release_year, a.episodes_total,
                          a.episodes_watched, a.status, a.rating, a.is_favorite, a.genres,
                          a.notes, a.created_at, a.updated_at
                   FROM anime a"
        .to_string();
    let mut conditions = Vec::new();
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(ref tag) = filter.tag {
        sql.push_str(" JOIN anime_tags at ON at.anime_id = a.id JOIN tags t ON t.id = at.tag_id");
        conditions.push("lower(t.name) = lower(?)");
        params_vec.push(Box::new(tag.clone()));
    }

    if let Some(ref status) = filter.status {
        if status != "all" {
            conditions.push("a.status = ?");
            params_vec.push(Box::new(status.clone()));
        }
    }

    if let Some(ref fmt) = filter.format {
        if fmt != "all" {
            conditions.push("a.format = ?");
            params_vec.push(Box::new(fmt.clone()));
        }
    }

    if let Some(fav) = filter.is_favorite {
        if fav {
            conditions.push("a.is_favorite = 1");
        }
    }

    if let Some(ref query) = filter.query {
        let q = query.trim();
        if !q.is_empty() {
            conditions.push("(a.title LIKE ? OR a.romaji_title LIKE ? OR a.english_title LIKE ? OR a.studio LIKE ? OR a.notes LIKE ?)");
            let wildcard = format!("%{}%", q);
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard));
        }
    }

    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }

    sql.push_str(" ORDER BY a.updated_at DESC");

    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
    let mut stmt = conn.prepare(&sql)?;
    let mut result: Vec<AnimeRecord> = stmt
        .query_map(&params_slice[..], |row| {
            let is_fav_int: i64 = row.get(16)?;
            Ok(AnimeRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                romaji_title: row.get(2)?,
                english_title: row.get(3)?,
                native_title: row.get(4)?,
                remote_artwork_url: row.get(5)?,
                local_artwork_path: row.get(6)?,
                artwork_provider: row.get(7)?,
                studio: row.get(8)?,
                format: row.get(9)?,
                season: row.get(10)?,
                release_year: row.get(11)?,
                episodes_total: row.get(12)?,
                episodes_watched: row.get(13)?,
                status: row.get(14)?,
                rating: row.get(15)?,
                is_favorite: is_fav_int != 0,
                genres: row.get(17)?,
                notes: row.get(18)?,
                tags: Vec::new(),
                created_at: row.get(19)?,
                updated_at: row.get(20)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let ids: Vec<String> = result.iter().map(|a| a.id.clone()).collect();
    let mut tags_map = crate::db::batch::batch_load_tags(conn, "anime_tags", "anime_id", &ids)?;
    for a in &mut result {
        if let Some(tags) = tags_map.remove(&a.id) {
            a.tags = tags;
        }
    }
    Ok(result)
}
