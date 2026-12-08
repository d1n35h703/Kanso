use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_MOVIE_STATUSES: &[&str] = &["Plan to Watch", "Watching", "Watched"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovieRecord {
    pub id: String,
    pub title: String,
    pub remote_artwork_url: Option<String>,
    pub local_artwork_path: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub local_backdrop_path: Option<String>,
    pub artwork_provider: String,
    pub director: Option<String>,
    pub release_year: Option<i64>,
    pub runtime_minutes: Option<i64>,
    pub genres: Option<String>,
    pub cast_summary: Option<String>,
    pub status: String,
    pub watched_date: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: bool,
    pub is_top_ten: bool,
    pub top_ten_category: String,
    pub top_ten_rank: Option<i64>,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateMovieInput {
    pub title: String,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub director: Option<String>,
    pub release_year: Option<i64>,
    pub runtime_minutes: Option<i64>,
    pub genres: Option<String>,
    pub cast_summary: Option<String>,
    pub status: Option<String>,
    pub watched_date: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub is_top_ten: Option<bool>,
    pub top_ten_category: Option<String>,
    pub top_ten_rank: Option<i64>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateMovieInput {
    pub id: String,
    pub title: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub remote_backdrop_url: Option<String>,
    pub director: Option<String>,
    pub release_year: Option<i64>,
    pub runtime_minutes: Option<i64>,
    pub genres: Option<String>,
    pub cast_summary: Option<String>,
    pub status: Option<String>,
    pub watched_date: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub is_top_ten: Option<bool>,
    pub top_ten_category: Option<String>,
    pub top_ten_rank: Option<i64>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MovieFilter {
    pub status: Option<String>,
    pub is_favorite: Option<bool>,
    pub is_top_ten: Option<bool>,
    pub top_ten_category: Option<String>,
    pub tag: Option<String>,
    pub query: Option<String>,
}

fn get_movie_tags(conn: &Connection, movie_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.name
         FROM tags t
         JOIN movie_tags mt ON mt.tag_id = t.id
         WHERE mt.movie_id = ?1
         ORDER BY t.name ASC",
    )?;
    let rows = stmt.query_map([movie_id], |row| row.get(0))?;

    let mut tags = Vec::new();
    for r in rows {
        tags.push(r?);
    }
    Ok(tags)
}

fn sync_movie_tags(
    tx: &Connection,
    movie_id: &str,
    tags: &[String],
) -> Result<Vec<String>, AppError> {
    tx.execute("DELETE FROM movie_tags WHERE movie_id = ?1", [movie_id])?;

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
            "INSERT OR IGNORE INTO movie_tags (movie_id, tag_id) VALUES (?1, ?2)",
            params![movie_id, tag_id],
        )?;

        if !resolved_tags.contains(&clean) {
            resolved_tags.push(clean);
        }
    }

    resolved_tags.sort();
    Ok(resolved_tags)
}

pub fn get_movie(conn: &Connection, id: &str) -> Result<Option<MovieRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, remote_artwork_url, local_artwork_path, remote_backdrop_url,
                local_backdrop_path, artwork_provider, director, release_year,
                runtime_minutes, genres, cast_summary, status, watched_date,
                rating, is_favorite, is_top_ten, top_ten_category, top_ten_rank,
                notes, created_at, updated_at
         FROM movies
         WHERE id = ?1",
    )?;

    let maybe_movie = stmt
        .query_row([id], |row| {
            let is_fav_int: i64 = row.get(15)?;
            let is_top_int: i64 = row.get(16)?;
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
                row.get::<_, Option<String>>(11)?,
                row.get::<_, String>(12)?,
                row.get::<_, Option<String>>(13)?,
                row.get::<_, Option<i64>>(14)?,
                is_fav_int != 0,
                is_top_int != 0,
                row.get::<_, String>(17)?,
                row.get::<_, Option<i64>>(18)?,
                row.get::<_, Option<String>>(19)?,
                row.get::<_, String>(20)?,
                row.get::<_, String>(21)?,
            ))
        })
        .optional()?;

    match maybe_movie {
        Some((
            id,
            title,
            remote_artwork_url,
            local_artwork_path,
            remote_backdrop_url,
            local_backdrop_path,
            artwork_provider,
            director,
            release_year,
            runtime_minutes,
            genres,
            cast_summary,
            status,
            watched_date,
            rating,
            is_favorite,
            is_top_ten,
            top_ten_category,
            top_ten_rank,
            notes,
            created_at,
            updated_at,
        )) => {
            let tags = get_movie_tags(conn, &id)?;
            Ok(Some(MovieRecord {
                id,
                title,
                remote_artwork_url,
                local_artwork_path,
                remote_backdrop_url,
                local_backdrop_path,
                artwork_provider,
                director,
                release_year,
                runtime_minutes,
                genres,
                cast_summary,
                status,
                watched_date,
                rating,
                is_favorite,
                is_top_ten,
                top_ten_category,
                top_ten_rank,
                notes,
                tags,
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn create_movie_in_tx(
    conn: &Connection,
    input: CreateMovieInput,
) -> Result<MovieRecord, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Movie title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or("Plan to Watch");
    if !VALID_MOVIE_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid movie status '{}'. Allowed: {:?}",
            status, VALID_MOVIE_STATUSES
        )));
    }

    if let Some(r) = input.rating {
        if !(1..=10).contains(&r) {
            return Err(AppError::Validation(
                "Rating must be between 1 and 10".to_string(),
            ));
        }
    }

    if let Some(rt) = input.runtime_minutes {
        if rt < 0 {
            return Err(AppError::Validation(
                "Runtime cannot be negative".to_string(),
            ));
        }
    }

    let is_top_ten = input.is_top_ten.unwrap_or(false);
    let top_ten_cat = input
        .top_ten_category
        .unwrap_or_else(|| "global".to_string());
    let top_ten_rank = if is_top_ten { input.top_ten_rank } else { None };

    if is_top_ten {
        if let Some(rank) = top_ten_rank {
            if !(1..=10).contains(&rank) {
                return Err(AppError::Validation(
                    "Top 10 rank must be between 1 and 10".to_string(),
                ));
            }
            // Check uniqueness in category
            let existing: Option<String> = conn
                .query_row(
                    "SELECT title FROM movies WHERE is_top_ten = 1 AND top_ten_category = ?1 AND top_ten_rank = ?2",
                    params![top_ten_cat, rank],
                    |row| row.get(0),
                )
                .optional()?;

            if let Some(other_title) = existing {
                return Err(AppError::Validation(format!(
                    "Rank #{} in category '{}' is already assigned to movie '{}'",
                    rank, top_ten_cat, other_title
                )));
            }
        }
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let is_fav = if input.is_favorite.unwrap_or(false) {
        1
    } else {
        0
    };
    let is_top = if is_top_ten { 1 } else { 0 };

    conn.execute(
        "INSERT INTO movies (
            id, title, remote_artwork_url, local_artwork_path, remote_backdrop_url,
            local_backdrop_path, artwork_provider, director, release_year,
            runtime_minutes, genres, cast_summary, status, watched_date,
            rating, is_favorite, is_top_ten, top_ten_category, top_ten_rank,
            notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, NULL, ?4, NULL, 'manual', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            id,
            title,
            input.remote_artwork_url.as_deref().map(str::trim),
            input.remote_backdrop_url.as_deref().map(str::trim),
            input.director.as_deref().map(str::trim),
            input.release_year,
            input.runtime_minutes,
            input.genres.as_deref().map(str::trim),
            input.cast_summary.as_deref().map(str::trim),
            status,
            input.watched_date.as_deref().map(str::trim),
            input.rating,
            is_fav,
            is_top,
            top_ten_cat,
            top_ten_rank,
            input.notes.as_deref().map(str::trim),
            now,
            now,
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_movie_tags(conn, &id, tags)?;
    }

    let record = get_movie(conn, &id)?
        .ok_or_else(|| AppError::System("Failed to load created movie".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Movie serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "movie",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(record)
}

pub fn create_movie(
    conn: &mut Connection,
    input: CreateMovieInput,
) -> Result<MovieRecord, AppError> {
    let tx = conn.transaction()?;
    let record = create_movie_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(record)
}

pub fn update_movie(
    conn: &mut Connection,
    input: UpdateMovieInput,
) -> Result<MovieRecord, AppError> {
    let existing = get_movie(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Movie {} not found", input.id)))?;

    let title = input.title.as_deref().unwrap_or(&existing.title).trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Movie title cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or(&existing.status);
    if !VALID_MOVIE_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid movie status '{}'. Allowed: {:?}",
            status, VALID_MOVIE_STATUSES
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

    let runtime = input.runtime_minutes.or(existing.runtime_minutes);
    if let Some(rt) = runtime {
        if rt < 0 {
            return Err(AppError::Validation(
                "Runtime cannot be negative".to_string(),
            ));
        }
    }

    let is_top_ten = input.is_top_ten.unwrap_or(existing.is_top_ten);
    let top_ten_cat = input.top_ten_category.unwrap_or(existing.top_ten_category);
    let top_ten_rank = if is_top_ten {
        input.top_ten_rank.or(existing.top_ten_rank)
    } else {
        None
    };

    if is_top_ten {
        if let Some(rank) = top_ten_rank {
            if !(1..=10).contains(&rank) {
                return Err(AppError::Validation(
                    "Top 10 rank must be between 1 and 10".to_string(),
                ));
            }
            let duplicate: Option<String> = conn
                .query_row(
                    "SELECT title FROM movies WHERE is_top_ten = 1 AND top_ten_category = ?1 AND top_ten_rank = ?2 AND id != ?3",
                    params![top_ten_cat, rank, input.id],
                    |row| row.get(0),
                )
                .optional()?;

            if let Some(other_title) = duplicate {
                return Err(AppError::Validation(format!(
                    "Rank #{} in category '{}' is already assigned to movie '{}'",
                    rank, top_ten_cat, other_title
                )));
            }
        }
    }

    let is_fav = if input.is_favorite.unwrap_or(existing.is_favorite) {
        1
    } else {
        0
    };
    let is_top = if is_top_ten { 1 } else { 0 };
    let remote_artwork = input.remote_artwork_url.or(existing.remote_artwork_url);
    let remote_backdrop = input.remote_backdrop_url.or(existing.remote_backdrop_url);
    let director = input.director.or(existing.director);
    let release_year = input.release_year.or(existing.release_year);
    let genres = input.genres.or(existing.genres);
    let cast = input.cast_summary.or(existing.cast_summary);
    let watched_date = input.watched_date.or(existing.watched_date);
    let notes = input.notes.or(existing.notes);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        "UPDATE movies
         SET title = ?1, remote_artwork_url = ?2, remote_backdrop_url = ?3,
             director = ?4, release_year = ?5, runtime_minutes = ?6,
             genres = ?7, cast_summary = ?8, status = ?9, watched_date = ?10,
             rating = ?11, is_favorite = ?12, is_top_ten = ?13, top_ten_category = ?14,
             top_ten_rank = ?15, notes = ?16, updated_at = ?17
         WHERE id = ?18",
        params![
            title,
            remote_artwork.as_deref().map(str::trim),
            remote_backdrop.as_deref().map(str::trim),
            director.as_deref().map(str::trim),
            release_year,
            runtime,
            genres.as_deref().map(str::trim),
            cast.as_deref().map(str::trim),
            status,
            watched_date.as_deref().map(str::trim),
            rating,
            is_fav,
            is_top,
            top_ten_cat,
            top_ten_rank,
            notes.as_deref().map(str::trim),
            now,
            input.id
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_movie_tags(&tx, &input.id, tags)?;
    }

    let record = get_movie(&tx, &input.id)?
        .ok_or_else(|| AppError::System("Failed to load updated movie".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Movie serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "movie",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;
    Ok(record)
}

pub fn delete_movie(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_movie(conn, id)?;
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM movies WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|m| serde_json::to_value(m).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "movie", id, &pre_payload)?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn list_movies(conn: &Connection, filter: MovieFilter) -> Result<Vec<MovieRecord>, AppError> {
    let mut sql = "SELECT DISTINCT m.id, m.title, m.remote_artwork_url, m.local_artwork_path, m.remote_backdrop_url,
                          m.local_backdrop_path, m.artwork_provider, m.director, m.release_year,
                          m.runtime_minutes, m.genres, m.cast_summary, m.status, m.watched_date,
                          m.rating, m.is_favorite, m.is_top_ten, m.top_ten_category, m.top_ten_rank,
                          m.notes, m.created_at, m.updated_at
                   FROM movies m"
        .to_string();
    let mut conditions = Vec::new();
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(ref tag) = filter.tag {
        sql.push_str(" JOIN movie_tags mt ON mt.movie_id = m.id JOIN tags t ON t.id = mt.tag_id");
        conditions.push("lower(t.name) = lower(?)");
        params_vec.push(Box::new(tag.clone()));
    }

    if let Some(ref status) = filter.status {
        if status != "all" {
            conditions.push("m.status = ?");
            params_vec.push(Box::new(status.clone()));
        }
    }

    if let Some(fav) = filter.is_favorite {
        if fav {
            conditions.push("m.is_favorite = 1");
        }
    }

    if let Some(top) = filter.is_top_ten {
        if top {
            conditions.push("m.is_top_ten = 1");
            if let Some(ref cat) = filter.top_ten_category {
                conditions.push("m.top_ten_category = ?");
                params_vec.push(Box::new(cat.clone()));
            }
        }
    }

    if let Some(ref query) = filter.query {
        let q = query.trim();
        if !q.is_empty() {
            conditions
                .push("(m.title LIKE ? OR m.director LIKE ? OR m.genres LIKE ? OR m.notes LIKE ?)");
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

    if filter.is_top_ten.unwrap_or(false) {
        sql.push_str(" ORDER BY m.top_ten_rank ASC, m.updated_at DESC");
    } else {
        sql.push_str(" ORDER BY m.updated_at DESC");
    }

    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
    let mut stmt = conn.prepare(&sql)?;
    let mut result: Vec<MovieRecord> = stmt
        .query_map(&params_slice[..], |row| {
            let is_fav_int: i64 = row.get(15)?;
            let is_top_int: i64 = row.get(16)?;
            Ok(MovieRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                remote_artwork_url: row.get(2)?,
                local_artwork_path: row.get(3)?,
                remote_backdrop_url: row.get(4)?,
                local_backdrop_path: row.get(5)?,
                artwork_provider: row.get(6)?,
                director: row.get(7)?,
                release_year: row.get(8)?,
                runtime_minutes: row.get(9)?,
                genres: row.get(10)?,
                cast_summary: row.get(11)?,
                status: row.get(12)?,
                watched_date: row.get(13)?,
                rating: row.get(14)?,
                is_favorite: is_fav_int != 0,
                is_top_ten: is_top_int != 0,
                top_ten_category: row.get(17)?,
                top_ten_rank: row.get(18)?,
                notes: row.get(19)?,
                tags: Vec::new(),
                created_at: row.get(20)?,
                updated_at: row.get(21)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let ids: Vec<String> = result.iter().map(|m| m.id.clone()).collect();
    let mut tags_map = crate::db::batch::batch_load_tags(conn, "movie_tags", "movie_id", &ids)?;
    for m in &mut result {
        if let Some(tags) = tags_map.remove(&m.id) {
            m.tags = tags;
        }
    }
    Ok(result)
}
