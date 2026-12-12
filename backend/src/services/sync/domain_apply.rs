use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use uuid::Uuid;

fn ensure_tag(conn: &Connection, tag_name: &str, now: &str) -> Result<String, rusqlite::Error> {
    let clean = tag_name.trim().to_lowercase();
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            params![&clean],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(id) = existing {
        Ok(id)
    } else {
        let new_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![&new_id, &clean, now],
        )?;
        Ok(new_id)
    }
}

fn sync_tags(
    conn: &Connection,
    table: &str,
    fk_col: &str,
    entity_id: &str,
    tags_val: Option<&Value>,
    now: &str,
) -> Result<(), rusqlite::Error> {
    if let Some(Value::Array(tags)) = tags_val {
        let del_query = format!("DELETE FROM {} WHERE {} = ?1", table, fk_col);
        conn.execute(&del_query, params![entity_id])?;

        let ins_query = format!(
            "INSERT OR IGNORE INTO {} ({}, tag_id) VALUES (?1, ?2)",
            table, fk_col
        );
        for t in tags {
            if let Some(tag_str) = t.as_str() {
                if !tag_str.trim().is_empty() {
                    let tag_id = ensure_tag(conn, tag_str, now)?;
                    conn.execute(&ins_query, params![entity_id, tag_id])?;
                }
            }
        }
    }
    Ok(())
}

pub fn apply_domain_create_or_update(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    payload: &Value,
) -> Result<(), AppError> {
    let now = Utc::now().to_rfc3339();
    let created_at = payload
        .get("created_at")
        .and_then(|v| v.as_str())
        .unwrap_or(&now);
    let updated_at = payload
        .get("updated_at")
        .and_then(|v| v.as_str())
        .unwrap_or(&now);

    match entity_type {
        "website" => {
            let raw_url = payload
                .get("raw_url")
                .or_else(|| payload.get("url"))
                .and_then(|v| v.as_str())
                .unwrap_or("https://example.com");
            let normalized_url = payload
                .get("normalized_url")
                .and_then(|v| v.as_str())
                .unwrap_or(raw_url);
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Website");
            let description = payload.get("description").and_then(|v| v.as_str());
            let favicon_url = payload.get("favicon_url").and_then(|v| v.as_str());
            let category_id = payload.get("category_id").and_then(|v| v.as_str());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let is_archived = payload
                .get("is_archived")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let notes = payload.get("notes").and_then(|v| v.as_str());

            conn.execute(
                r#"
                INSERT INTO websites (
                    id, raw_url, normalized_url, title, description, favicon_url,
                    category_id, is_favorite, is_archived, notes, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                ON CONFLICT(id) DO UPDATE SET
                    raw_url = excluded.raw_url,
                    normalized_url = excluded.normalized_url,
                    title = excluded.title,
                    description = excluded.description,
                    favicon_url = excluded.favicon_url,
                    category_id = excluded.category_id,
                    is_favorite = excluded.is_favorite,
                    is_archived = excluded.is_archived,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    raw_url,
                    normalized_url,
                    title,
                    description,
                    favicon_url,
                    category_id,
                    is_favorite,
                    is_archived,
                    notes,
                    created_at,
                    updated_at,
                ],
            )?;

            sync_tags(
                conn,
                "website_tags",
                "website_id",
                entity_id,
                payload.get("tags"),
                &now,
            )?;
        }
        "idea" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Idea");
            let raw_input = payload
                .get("raw_input")
                .or_else(|| payload.get("description"))
                .and_then(|v| v.as_str())
                .unwrap_or(title);
            let summary = payload.get("summary").and_then(|v| v.as_str());
            let problem_statement = payload.get("problem_statement").and_then(|v| v.as_str());
            let target_audience = payload.get("target_audience").and_then(|v| v.as_str());
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("captured");
            let converted_project_id = payload.get("converted_project_id").and_then(|v| v.as_str());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);

            conn.execute(
                r#"
                INSERT INTO ideas (
                    id, title, raw_input, summary, problem_statement, target_audience,
                    status, converted_project_id, is_favorite, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    raw_input = excluded.raw_input,
                    summary = excluded.summary,
                    problem_statement = excluded.problem_statement,
                    target_audience = excluded.target_audience,
                    status = excluded.status,
                    converted_project_id = excluded.converted_project_id,
                    is_favorite = excluded.is_favorite,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
                    raw_input,
                    summary,
                    problem_statement,
                    target_audience,
                    status,
                    converted_project_id,
                    is_favorite,
                    created_at,
                    updated_at,
                ],
            )?;
        }
        "project" => {
            let title = payload
                .get("title")
                .or_else(|| payload.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Project");
            let slug = payload
                .get("slug")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("proj-{}", entity_id));
            let description = payload.get("description").and_then(|v| v.as_str());
            let problem_statement = payload.get("problem_statement").and_then(|v| v.as_str());
            let goals = payload.get("goals").and_then(|v| v.as_str());
            let category = payload
                .get("category")
                .and_then(|v| v.as_str())
                .unwrap_or("software");
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("current");
            let priority = payload
                .get("priority")
                .and_then(|v| v.as_str())
                .unwrap_or("medium");
            let start_date = payload.get("start_date").and_then(|v| v.as_str());
            let target_date = payload.get("target_date").and_then(|v| v.as_str());
            let completion_date = payload.get("completion_date").and_then(|v| v.as_str());
            let tech_stack = payload.get("tech_stack").and_then(|v| v.as_str());
            let architecture_notes = payload.get("architecture_notes").and_then(|v| v.as_str());
            let documentation_url = payload.get("documentation_url").and_then(|v| v.as_str());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let progress_percentage = payload
                .get("progress_percentage")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);

            conn.execute(
                r#"
                INSERT INTO projects (
                    id, title, slug, description, problem_statement, goals, category,
                    status, priority, start_date, target_date, completion_date,
                    tech_stack, architecture_notes, documentation_url, is_favorite,
                    progress_percentage, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    slug = excluded.slug,
                    description = excluded.description,
                    problem_statement = excluded.problem_statement,
                    goals = excluded.goals,
                    category = excluded.category,
                    status = excluded.status,
                    priority = excluded.priority,
                    start_date = excluded.start_date,
                    target_date = excluded.target_date,
                    completion_date = excluded.completion_date,
                    tech_stack = excluded.tech_stack,
                    architecture_notes = excluded.architecture_notes,
                    documentation_url = excluded.documentation_url,
                    is_favorite = excluded.is_favorite,
                    progress_percentage = excluded.progress_percentage,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
                    slug,
                    description,
                    problem_statement,
                    goals,
                    category,
                    status,
                    priority,
                    start_date,
                    target_date,
                    completion_date,
                    tech_stack,
                    architecture_notes,
                    documentation_url,
                    is_favorite,
                    progress_percentage,
                    created_at,
                    updated_at,
                ],
            )?;

            sync_tags(
                conn,
                "project_tags",
                "project_id",
                entity_id,
                payload.get("tags"),
                &now,
            )?;
        }
        "game" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Game");
            let developer = payload.get("developer").and_then(|v| v.as_str());
            let publisher = payload.get("publisher").and_then(|v| v.as_str());
            let release_year = payload.get("release_year").and_then(|v| v.as_i64());
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("Backlog");
            let completion_percentage = payload
                .get("completion_percentage")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let hours_played = payload
                .get("hours_played")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let rating = payload.get("rating").and_then(|v| v.as_i64());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let notes = payload.get("notes").and_then(|v| v.as_str());

            conn.execute(
                r#"
                INSERT INTO games (
                    id, title, developer, publisher, release_year, status,
                    completion_percentage, hours_played, rating, is_favorite,
                    notes, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    developer = excluded.developer,
                    publisher = excluded.publisher,
                    release_year = excluded.release_year,
                    status = excluded.status,
                    completion_percentage = excluded.completion_percentage,
                    hours_played = excluded.hours_played,
                    rating = excluded.rating,
                    is_favorite = excluded.is_favorite,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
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
                ],
            )?;
        }
        "movie" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Movie");
            let director = payload.get("director").and_then(|v| v.as_str());
            let release_year = payload
                .get("release_year")
                .or_else(|| payload.get("year"))
                .and_then(|v| v.as_i64());
            let runtime_minutes = payload.get("runtime_minutes").and_then(|v| v.as_i64());
            let genres = payload.get("genres").and_then(|v| v.as_str());
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("Plan to Watch");
            let rating = payload.get("rating").and_then(|v| v.as_i64());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let notes = payload.get("notes").and_then(|v| v.as_str());

            conn.execute(
                r#"
                INSERT INTO movies (
                    id, title, director, release_year, runtime_minutes, genres,
                    status, rating, is_favorite, notes, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    director = excluded.director,
                    release_year = excluded.release_year,
                    runtime_minutes = excluded.runtime_minutes,
                    genres = excluded.genres,
                    status = excluded.status,
                    rating = excluded.rating,
                    is_favorite = excluded.is_favorite,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
                    director,
                    release_year,
                    runtime_minutes,
                    genres,
                    status,
                    rating,
                    is_favorite,
                    notes,
                    created_at,
                    updated_at,
                ],
            )?;
        }
        "series" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Series");
            let network = payload.get("network").and_then(|v| v.as_str());
            let start_year = payload.get("start_year").and_then(|v| v.as_i64());
            let end_year = payload.get("end_year").and_then(|v| v.as_i64());
            let genres = payload.get("genres").and_then(|v| v.as_str());
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("Plan to Watch");
            let rating = payload.get("rating").and_then(|v| v.as_i64());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let total_seasons = payload
                .get("total_seasons")
                .or_else(|| payload.get("seasons_count"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            let notes = payload.get("notes").and_then(|v| v.as_str());

            conn.execute(
                r#"
                INSERT INTO series (
                    id, title, network, start_year, end_year, genres, status,
                    rating, is_favorite, total_seasons, notes, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    network = excluded.network,
                    start_year = excluded.start_year,
                    end_year = excluded.end_year,
                    genres = excluded.genres,
                    status = excluded.status,
                    rating = excluded.rating,
                    is_favorite = excluded.is_favorite,
                    total_seasons = excluded.total_seasons,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
                    network,
                    start_year,
                    end_year,
                    genres,
                    status,
                    rating,
                    is_favorite,
                    total_seasons,
                    notes,
                    created_at,
                    updated_at,
                ],
            )?;
        }
        "anime" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Anime");
            let studio = payload.get("studio").and_then(|v| v.as_str());
            let format = payload
                .get("format")
                .and_then(|v| v.as_str())
                .unwrap_or("TV");
            let season = payload.get("season").and_then(|v| v.as_str());
            let release_year = payload.get("release_year").and_then(|v| v.as_i64());
            let episodes_total = payload
                .get("episodes_total")
                .or_else(|| payload.get("episodes_count"))
                .and_then(|v| v.as_i64());
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("Plan to Watch");
            let rating = payload.get("rating").and_then(|v| v.as_i64());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let genres = payload.get("genres").and_then(|v| v.as_str());
            let notes = payload.get("notes").and_then(|v| v.as_str());

            conn.execute(
                r#"
                INSERT INTO anime (
                    id, title, studio, format, season, release_year, episodes_total,
                    status, rating, is_favorite, genres, notes, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    studio = excluded.studio,
                    format = excluded.format,
                    season = excluded.season,
                    release_year = excluded.release_year,
                    episodes_total = excluded.episodes_total,
                    status = excluded.status,
                    rating = excluded.rating,
                    is_favorite = excluded.is_favorite,
                    genres = excluded.genres,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
                    studio,
                    format,
                    season,
                    release_year,
                    episodes_total,
                    status,
                    rating,
                    is_favorite,
                    genres,
                    notes,
                    created_at,
                    updated_at,
                ],
            )?;
        }
        "book" => {
            let title = payload
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled Book");
            let subtitle = payload.get("subtitle").and_then(|v| v.as_str());
            let authors = payload
                .get("authors")
                .or_else(|| payload.get("author"))
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Author");
            let publisher = payload.get("publisher").and_then(|v| v.as_str());
            let publication_year = payload.get("publication_year").and_then(|v| v.as_i64());
            let page_count = payload
                .get("page_count")
                .or_else(|| payload.get("total_pages"))
                .and_then(|v| v.as_i64());
            let status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("Want to Read");
            let rating = payload.get("rating").and_then(|v| v.as_i64());
            let is_favorite = payload
                .get("is_favorite")
                .map(|v| {
                    if v.as_bool().unwrap_or(false) || v.as_i64().unwrap_or(0) == 1 {
                        1
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let notes = payload.get("notes").and_then(|v| v.as_str());

            conn.execute(
                r#"
                INSERT INTO books (
                    id, title, subtitle, authors, publisher, publication_year,
                    page_count, status, rating, is_favorite, notes, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    subtitle = excluded.subtitle,
                    authors = excluded.authors,
                    publisher = excluded.publisher,
                    publication_year = excluded.publication_year,
                    page_count = excluded.page_count,
                    status = excluded.status,
                    rating = excluded.rating,
                    is_favorite = excluded.is_favorite,
                    notes = excluded.notes,
                    updated_at = excluded.updated_at
                "#,
                params![
                    entity_id,
                    title,
                    subtitle,
                    authors,
                    publisher,
                    publication_year,
                    page_count,
                    status,
                    rating,
                    is_favorite,
                    notes,
                    created_at,
                    updated_at,
                ],
            )?;
        }
        unsupported => {
            return Err(AppError::Validation(format!(
                "Unsupported entity type for remote sync apply: {}",
                unsupported
            )));
        }
    }

    Ok(())
}

pub fn apply_domain_delete(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> Result<(), AppError> {
    let now = Utc::now().to_rfc3339();

    match entity_type {
        "website" => {
            conn.execute("DELETE FROM websites WHERE id = ?1", params![entity_id])?;
        }
        "idea" => {
            conn.execute("DELETE FROM ideas WHERE id = ?1", params![entity_id])?;
        }
        "project" => {
            conn.execute("DELETE FROM projects WHERE id = ?1", params![entity_id])?;
        }
        "game" => {
            conn.execute("DELETE FROM games WHERE id = ?1", params![entity_id])?;
        }
        "movie" => {
            conn.execute("DELETE FROM movies WHERE id = ?1", params![entity_id])?;
        }
        "series" => {
            conn.execute("DELETE FROM series WHERE id = ?1", params![entity_id])?;
        }
        "anime" => {
            conn.execute("DELETE FROM anime WHERE id = ?1", params![entity_id])?;
        }
        "book" => {
            conn.execute("DELETE FROM books WHERE id = ?1", params![entity_id])?;
        }
        unsupported => {
            return Err(AppError::Validation(format!(
                "Unsupported entity type for remote delete: {}",
                unsupported
            )));
        }
    }

    // Insert deletion tombstone if not already present
    let existing: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type, entity_id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if existing == 0 {
        let tombstone_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at) VALUES (?1, ?2, ?3, ?4)",
            params![&tombstone_id, entity_id, entity_type, &now],
        )?;
    }

    Ok(())
}
