use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_SERIES_STATUSES: &[&str] = &[
    "Plan to Watch",
    "Watching",
    "Completed",
    "Dropped",
    "On Hold",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesEpisodeRecord {
    pub id: String,
    pub series_id: String,
    pub season_id: String,
    pub episode_number: i64,
    pub title: Option<String>,
    pub air_date: Option<String>,
    pub is_watched: bool,
    pub watched_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesSeasonRecord {
    pub id: String,
    pub series_id: String,
    pub season_number: i64,
    pub title: Option<String>,
    pub episode_count: i64,
    pub episodes: Vec<SeriesEpisodeRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesRecord {
    pub id: String,
    pub title: String,
    pub remote_artwork_url: Option<String>,
    pub local_artwork_path: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub local_backdrop_path: Option<String>,
    pub artwork_provider: String,
    pub network: Option<String>,
    pub start_year: Option<i64>,
    pub end_year: Option<i64>,
    pub genres: Option<String>,
    pub status: String,
    pub rating: Option<i64>,
    pub is_favorite: bool,
    pub total_seasons: i64,
    pub total_episodes: i64,
    pub watched_episodes: i64,
    pub notes: Option<String>,
    pub seasons: Vec<SeriesSeasonRecord>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateSeriesInput {
    pub title: String,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub network: Option<String>,
    pub start_year: Option<i64>,
    pub end_year: Option<i64>,
    pub genres: Option<String>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub total_seasons: Option<i64>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateSeriesInput {
    pub id: String,
    pub title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub network: Option<String>,
    pub start_year: Option<i64>,
    pub end_year: Option<i64>,
    pub genres: Option<String>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeriesFilter {
    pub status: Option<String>,
    pub is_favorite: Option<bool>,
    pub tag: Option<String>,
    pub query: Option<String>,
}

fn get_series_tags(conn: &Connection, series_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.name
         FROM tags t
         JOIN series_tags st ON st.tag_id = t.id
         WHERE st.series_id = ?1
         ORDER BY t.name ASC",
    )?;
    let rows = stmt.query_map([series_id], |row| row.get(0))?;

    let mut tags = Vec::new();
    for r in rows {
        tags.push(r?);
    }
    Ok(tags)
}

fn sync_series_tags(
    tx: &Connection,
    series_id: &str,
    tags: &[String],
) -> Result<Vec<String>, AppError> {
    tx.execute("DELETE FROM series_tags WHERE series_id = ?1", [series_id])?;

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
            "INSERT OR IGNORE INTO series_tags (series_id, tag_id) VALUES (?1, ?2)",
            params![series_id, tag_id],
        )?;

        if !resolved_tags.contains(&clean) {
            resolved_tags.push(clean);
        }
    }

    resolved_tags.sort();
    Ok(resolved_tags)
}

pub fn get_series_seasons(
    conn: &Connection,
    series_id: &str,
) -> Result<Vec<SeriesSeasonRecord>, AppError> {
    let mut season_stmt = conn.prepare(
        "SELECT id, series_id, season_number, title, episode_count
         FROM series_seasons
         WHERE series_id = ?1
         ORDER BY season_number ASC",
    )?;

    let seasons_data = season_stmt.query_map([series_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, i64>(4)?,
        ))
    })?;

    let mut seasons = Vec::new();
    for s in seasons_data {
        let (id, s_id, s_num, title, ep_count) = s?;

        let mut ep_stmt = conn.prepare(
            "SELECT id, series_id, season_id, episode_number, title, air_date, is_watched, watched_at
             FROM series_episodes
             WHERE season_id = ?1
             ORDER BY episode_number ASC",
        )?;

        let episodes = ep_stmt
            .query_map([&id], |row| {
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
            })?
            .collect::<Result<Vec<_>, _>>()?;

        seasons.push(SeriesSeasonRecord {
            id,
            series_id: s_id,
            season_number: s_num,
            title,
            episode_count: ep_count,
            episodes,
        });
    }

    Ok(seasons)
}

pub fn get_series(conn: &Connection, id: &str) -> Result<Option<SeriesRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, remote_artwork_url, local_artwork_path, remote_backdrop_url,
                local_backdrop_path, artwork_provider, network, start_year, end_year,
                genres, status, rating, is_favorite, total_seasons, total_episodes,
                watched_episodes, notes, created_at, updated_at
         FROM series
         WHERE id = ?1",
    )?;

    let maybe_series = stmt
        .query_row([id], |row| {
            let is_fav_int: i64 = row.get(13)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, Option<i64>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, Option<i64>>(12)?,
                is_fav_int != 0,
                row.get::<_, i64>(14)?,
                row.get::<_, i64>(15)?,
                row.get::<_, i64>(16)?,
                row.get::<_, Option<String>>(17)?,
                row.get::<_, String>(18)?,
                row.get::<_, String>(19)?,
            ))
        })
        .optional()?;

    match maybe_series {
        Some((
            id,
            title,
            remote_artwork_url,
            local_artwork_path,
            remote_backdrop_url,
            local_backdrop_path,
            artwork_provider,
            network,
            start_year,
            end_year,
            genres,
            status,
            rating,
            is_favorite,
            total_seasons,
            total_episodes,
            watched_episodes,
            notes,
            created_at,
            updated_at,
        )) => {
            let seasons = get_series_seasons(conn, &id)?;
            let tags = get_series_tags(conn, &id)?;
            Ok(Some(SeriesRecord {
                id,
                title,
                remote_artwork_url,
                local_artwork_path,
                remote_backdrop_url,
                local_backdrop_path,
                artwork_provider,
                network,
                start_year,
                end_year,
                genres,
                status,
                rating,
                is_favorite,
                total_seasons,
                total_episodes,
                watched_episodes,
                notes,
                seasons,
                tags,
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn create_series_in_tx(
    conn: &Connection,
    input: CreateSeriesInput,
) -> Result<SeriesRecord, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Series title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or("Plan to Watch");
    if !VALID_SERIES_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid series status '{}'. Allowed: {:?}",
            status, VALID_SERIES_STATUSES
        )));
    }

    if let Some(r) = input.rating {
        if !(1..=10).contains(&r) {
            return Err(AppError::Validation(
                "Rating must be between 1 and 10".to_string(),
            ));
        }
    }

    let total_seasons = input.total_seasons.unwrap_or(1);
    if total_seasons < 1 {
        return Err(AppError::Validation(
            "Total seasons must be at least 1".to_string(),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let is_fav = if input.is_favorite.unwrap_or(false) {
        1
    } else {
        0
    };

    conn.execute(
        "INSERT INTO series (
            id, title, remote_artwork_url, local_artwork_path, remote_backdrop_url,
            local_backdrop_path, artwork_provider, network, start_year, end_year,
            genres, status, rating, is_favorite, total_seasons, total_episodes,
            watched_episodes, notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, NULL, ?4, NULL, 'manual', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, 0, ?13, ?14, ?15)",
        params![
            id,
            title,
            input.remote_artwork_url.as_deref().map(str::trim),
            input.remote_backdrop_url.as_deref().map(str::trim),
            input.network.as_deref().map(str::trim),
            input.start_year,
            input.end_year,
            input.genres.as_deref().map(str::trim),
            status,
            input.rating,
            is_fav,
            total_seasons,
            input.notes.as_deref().map(str::trim),
            now,
            now,
        ],
    )?;

    // Automatically seed Season 1
    let s1_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO series_seasons (id, series_id, season_number, title, episode_count)
         VALUES (?1, ?2, 1, 'Season 1', 0)",
        params![s1_id, id],
    )?;

    if let Some(ref tags) = input.tags {
        sync_series_tags(conn, &id, tags)?;
    }

    let record = get_series(conn, &id)?
        .ok_or_else(|| AppError::System("Failed to load created series".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Series serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "series",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(record)
}

pub fn create_series(
    conn: &mut Connection,
    input: CreateSeriesInput,
) -> Result<SeriesRecord, AppError> {
    let tx = conn.transaction()?;
    let record = create_series_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(record)
}

pub fn update_series(
    conn: &mut Connection,
    input: UpdateSeriesInput,
) -> Result<SeriesRecord, AppError> {
    let existing = get_series(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Series {} not found", input.id)))?;

    let title = input.title.as_deref().unwrap_or(&existing.title).trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Series title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or(&existing.status);
    if !VALID_SERIES_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid series status '{}'. Allowed: {:?}",
            status, VALID_SERIES_STATUSES
        )));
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
    let remote_backdrop = input.remote_backdrop_url.or(existing.remote_backdrop_url);
    let network = input.network.or(existing.network);
    let start_year = input.start_year.or(existing.start_year);
    let end_year = input.end_year.or(existing.end_year);
    let genres = input.genres.or(existing.genres);
    let notes = input.notes.or(existing.notes);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        "UPDATE series
         SET title = ?1, remote_artwork_url = ?2, remote_backdrop_url = ?3,
             network = ?4, start_year = ?5, end_year = ?6, genres = ?7,
             status = ?8, rating = ?9, is_favorite = ?10, notes = ?11, updated_at = ?12
         WHERE id = ?13",
        params![
            title,
            remote_artwork.as_deref().map(str::trim),
            remote_backdrop.as_deref().map(str::trim),
            network.as_deref().map(str::trim),
            start_year,
            end_year,
            genres.as_deref().map(str::trim),
            status,
            rating,
            is_fav,
            notes.as_deref().map(str::trim),
            now,
            input.id
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_series_tags(&tx, &input.id, tags)?;
    }

    let record = get_series(&tx, &input.id)?
        .ok_or_else(|| AppError::System("Failed to load updated series".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Series serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "series",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;
    Ok(record)
}

pub fn add_series_season(
    conn: &mut Connection,
    series_id: &str,
    season_number: i64,
    title: Option<String>,
    episode_count: i64,
) -> Result<SeriesSeasonRecord, AppError> {
    if season_number < 0 {
        return Err(AppError::Validation(
            "Season number cannot be negative".to_string(),
        ));
    }
    if episode_count < 0 {
        return Err(AppError::Validation(
            "Episode count cannot be negative".to_string(),
        ));
    }

    let title = title.unwrap_or_else(|| format!("Season {}", season_number));

    let tx = conn.transaction()?;

    let existing_season_id: Option<String> = tx
        .query_row(
            "SELECT id FROM series_seasons WHERE series_id = ?1 AND season_number = ?2",
            params![series_id, season_number],
            |row| row.get(0),
        )
        .optional()?;

    let season_id = match existing_season_id {
        Some(existing_id) => {
            tx.execute(
                "UPDATE series_seasons SET title = ?1, episode_count = ?2 WHERE id = ?3",
                params![title, episode_count, existing_id],
            )?;
            existing_id
        }
        None => {
            let new_id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO series_seasons (id, series_id, season_number, title, episode_count)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![new_id, series_id, season_number, title, episode_count],
            )?;
            new_id
        }
    };

    // Update total_seasons count on series using RFC 3339 timestamp for consistent sorting
    let now_rfc3339 = Utc::now().to_rfc3339();
    tx.execute(
        "UPDATE series
         SET total_seasons = (SELECT COUNT(*) FROM series_seasons WHERE series_id = ?1),
             updated_at = ?2
         WHERE id = ?1",
        params![series_id, &now_rfc3339],
    )?;

    // Create episodes if episode_count > 0
    for ep in 1..=episode_count {
        let ep_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO series_episodes (id, series_id, season_id, episode_number, title, is_watched)
             VALUES (?1, ?2, ?3, ?4, ?5, 0)
             ON CONFLICT(season_id, episode_number) DO NOTHING",
            params![ep_id, series_id, season_id, ep, format!("Episode {}", ep)],
        )?;
    }

    let series_rec = get_series(&tx, series_id)?
        .ok_or_else(|| AppError::NotFound(format!("Series {} not found", series_id)))?;
    let payload = serde_json::to_value(&series_rec)
        .map_err(|e| AppError::System(format!("Series serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "series",
        &series_rec.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;

    let seasons = get_series_seasons(conn, series_id)?;
    seasons
        .into_iter()
        .find(|s| s.id == season_id)
        .ok_or_else(|| AppError::System("Failed to load created season".to_string()))
}

pub fn toggle_episode_watched(
    conn: &mut Connection,
    episode_id: &str,
    is_watched: bool,
) -> Result<SeriesEpisodeRecord, AppError> {
    let now = if is_watched {
        Some(Utc::now().to_rfc3339())
    } else {
        None
    };
    let watched_int = if is_watched { 1 } else { 0 };

    let tx = conn.transaction()?;

    tx.execute(
        "UPDATE series_episodes
         SET is_watched = ?1, watched_at = ?2
         WHERE id = ?3",
        params![watched_int, now, episode_id],
    )?;

    let ep_rec: SeriesEpisodeRecord = tx.query_row(
        "SELECT id, series_id, season_id, episode_number, title, air_date, is_watched, watched_at
         FROM series_episodes
         WHERE id = ?1",
        [episode_id],
        |row| {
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
        },
    )?;

    let now_rfc3339 = Utc::now().to_rfc3339();
    tx.execute(
        "UPDATE series SET updated_at = ?1 WHERE id = ?2",
        params![&now_rfc3339, &ep_rec.series_id],
    )?;

    let series_rec = get_series(&tx, &ep_rec.series_id)?
        .ok_or_else(|| AppError::NotFound(format!("Series {} not found", ep_rec.series_id)))?;
    let payload = serde_json::to_value(&series_rec)
        .map_err(|e| AppError::System(format!("Series serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "series",
        &series_rec.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;
    Ok(ep_rec)
}

pub fn delete_series(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_series(conn, id)?;
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM series WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|s| serde_json::to_value(s).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "series", id, &pre_payload)?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn list_series(conn: &Connection, filter: SeriesFilter) -> Result<Vec<SeriesRecord>, AppError> {
    let mut sql = "SELECT DISTINCT s.id, s.title, s.remote_artwork_url, s.local_artwork_path, s.remote_backdrop_url,
                          s.local_backdrop_path, s.artwork_provider, s.network, s.start_year, s.end_year,
                          s.genres, s.status, s.rating, s.is_favorite, s.total_seasons, s.total_episodes,
                          s.watched_episodes, s.notes, s.created_at, s.updated_at
                   FROM series s"
        .to_string();
    let mut conditions = Vec::new();
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(ref tag) = filter.tag {
        sql.push_str(" JOIN series_tags st ON st.series_id = s.id JOIN tags t ON t.id = st.tag_id");
        conditions.push("lower(t.name) = lower(?)");
        params_vec.push(Box::new(tag.clone()));
    }

    if let Some(ref status) = filter.status {
        if status != "all" {
            conditions.push("s.status = ?");
            params_vec.push(Box::new(status.clone()));
        }
    }

    if let Some(fav) = filter.is_favorite {
        if fav {
            conditions.push("s.is_favorite = 1");
        }
    }

    if let Some(ref query) = filter.query {
        let q = query.trim();
        if !q.is_empty() {
            conditions
                .push("(s.title LIKE ? OR s.network LIKE ? OR s.genres LIKE ? OR s.notes LIKE ?)");
            let wildcard = format!("%{}%", q);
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

    sql.push_str(" ORDER BY s.updated_at DESC");

    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
    let mut stmt = conn.prepare(&sql)?;
    let mut result: Vec<SeriesRecord> = stmt
        .query_map(&params_slice[..], |row| {
            let is_fav_int: i64 = row.get(13)?;
            Ok(SeriesRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                remote_artwork_url: row.get(2)?,
                local_artwork_path: row.get(3)?,
                remote_backdrop_url: row.get(4)?,
                local_backdrop_path: row.get(5)?,
                artwork_provider: row.get(6)?,
                network: row.get(7)?,
                start_year: row.get(8)?,
                end_year: row.get(9)?,
                genres: row.get(10)?,
                status: row.get(11)?,
                rating: row.get(12)?,
                is_favorite: is_fav_int != 0,
                total_seasons: row.get(14)?,
                total_episodes: row.get(15)?,
                watched_episodes: row.get(16)?,
                notes: row.get(17)?,
                seasons: Vec::new(),
                tags: Vec::new(),
                created_at: row.get(18)?,
                updated_at: row.get(19)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let ids: Vec<String> = result.iter().map(|s| s.id.clone()).collect();
    let mut seasons_map = crate::db::batch::batch_load_series_seasons(conn, &ids)?;
    let mut tags_map = crate::db::batch::batch_load_tags(conn, "series_tags", "series_id", &ids)?;
    for s in &mut result {
        if let Some(seasons) = seasons_map.remove(&s.id) {
            s.seasons = seasons;
        }
        if let Some(tags) = tags_map.remove(&s.id) {
            s.tags = tags;
        }
    }
    Ok(result)
}
