use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_BOOK_STATUSES: &[&str] = &["Want to Read", "Reading", "Read", "On Hold", "Dropped"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookRecord {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub authors: String,
    pub publisher: Option<String>,
    pub publication_year: Option<i64>,
    pub isbn10: Option<String>,
    pub isbn13: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub local_artwork_path: Option<String>,
    pub artwork_provider: String,
    pub page_count: Option<i64>,
    pub current_page: i64,
    pub status: String,
    pub rating: Option<i64>,
    pub is_favorite: bool,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateBookInput {
    pub title: String,
    pub subtitle: Option<String>,
    pub authors: String,
    pub publisher: Option<String>,
    pub publication_year: Option<i64>,
    pub isbn10: Option<String>,
    pub isbn13: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub page_count: Option<i64>,
    pub current_page: Option<i64>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateBookInput {
    pub id: String,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub authors: Option<String>,
    pub publisher: Option<String>,
    pub publication_year: Option<i64>,
    pub isbn10: Option<String>,
    pub isbn13: Option<String>,
    pub remote_artwork_url: Option<String>,
    pub page_count: Option<i64>,
    pub current_page: Option<i64>,
    pub status: Option<String>,
    pub rating: Option<i64>,
    pub is_favorite: Option<bool>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BookFilter {
    pub status: Option<String>,
    pub is_favorite: Option<bool>,
    pub tag: Option<String>,
    pub query: Option<String>,
}

fn get_book_tags(conn: &Connection, book_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.name
         FROM tags t
         JOIN book_tags bt ON bt.tag_id = t.id
         WHERE bt.book_id = ?1
         ORDER BY t.name ASC",
    )?;
    let rows = stmt.query_map([book_id], |row| row.get(0))?;

    let mut tags = Vec::new();
    for r in rows {
        tags.push(r?);
    }
    Ok(tags)
}

fn sync_book_tags(
    tx: &Connection,
    book_id: &str,
    tags: &[String],
) -> Result<Vec<String>, AppError> {
    tx.execute("DELETE FROM book_tags WHERE book_id = ?1", [book_id])?;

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
            "INSERT OR IGNORE INTO book_tags (book_id, tag_id) VALUES (?1, ?2)",
            params![book_id, tag_id],
        )?;

        if !resolved_tags.contains(&clean) {
            resolved_tags.push(clean);
        }
    }

    resolved_tags.sort();
    Ok(resolved_tags)
}

pub fn get_book(conn: &Connection, id: &str) -> Result<Option<BookRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, title, subtitle, authors, publisher, publication_year,
                isbn10, isbn13, remote_artwork_url, local_artwork_path,
                artwork_provider, page_count, current_page, status, rating,
                is_favorite, started_at, finished_at, notes, created_at, updated_at
         FROM books
         WHERE id = ?1",
    )?;

    let maybe_book = stmt
        .query_row([id], |row| {
            let is_fav_int: i64 = row.get(15)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<i64>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, Option<i64>>(11)?,
                row.get::<_, i64>(12)?,
                row.get::<_, String>(13)?,
                row.get::<_, Option<i64>>(14)?,
                is_fav_int != 0,
                row.get::<_, Option<String>>(16)?,
                row.get::<_, Option<String>>(17)?,
                row.get::<_, Option<String>>(18)?,
                row.get::<_, String>(19)?,
                row.get::<_, String>(20)?,
            ))
        })
        .optional()?;

    match maybe_book {
        Some((
            id,
            title,
            subtitle,
            authors,
            publisher,
            publication_year,
            isbn10,
            isbn13,
            remote_artwork_url,
            local_artwork_path,
            artwork_provider,
            page_count,
            current_page,
            status,
            rating,
            is_favorite,
            started_at,
            finished_at,
            notes,
            created_at,
            updated_at,
        )) => {
            let tags = get_book_tags(conn, &id)?;
            Ok(Some(BookRecord {
                id,
                title,
                subtitle,
                authors,
                publisher,
                publication_year,
                isbn10,
                isbn13,
                remote_artwork_url,
                local_artwork_path,
                artwork_provider,
                page_count,
                current_page,
                status,
                rating,
                is_favorite,
                started_at,
                finished_at,
                notes,
                tags,
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn create_book_in_tx(
    conn: &Connection,
    input: CreateBookInput,
) -> Result<BookRecord, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Book title cannot be empty".to_string(),
        ));
    }

    let authors = input.authors.trim();
    if authors.is_empty() {
        return Err(AppError::Validation(
            "Author(s) cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or("Want to Read");
    if !VALID_BOOK_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid book status '{}'. Allowed: {:?}",
            status, VALID_BOOK_STATUSES
        )));
    }

    let current_page = input.current_page.unwrap_or(0);
    if current_page < 0 {
        return Err(AppError::Validation(
            "Current page cannot be negative".to_string(),
        ));
    }

    if let Some(total) = input.page_count {
        if total < 1 {
            return Err(AppError::Validation(
                "Page count must be at least 1 when specified".to_string(),
            ));
        }
        if current_page > total {
            return Err(AppError::Validation(format!(
                "Current page ({}) cannot exceed total page count ({})",
                current_page, total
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
        "INSERT INTO books (
            id, title, subtitle, authors, publisher, publication_year,
            isbn10, isbn13, remote_artwork_url, local_artwork_path,
            artwork_provider, page_count, current_page, status, rating,
            is_favorite, started_at, finished_at, notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, 'manual', ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            id,
            title,
            input.subtitle.as_deref().map(str::trim),
            authors,
            input.publisher.as_deref().map(str::trim),
            input.publication_year,
            input.isbn10.as_deref().map(str::trim),
            input.isbn13.as_deref().map(str::trim),
            input.remote_artwork_url.as_deref().map(str::trim),
            input.page_count,
            current_page,
            status,
            input.rating,
            is_fav,
            input.started_at.as_deref().map(str::trim),
            input.finished_at.as_deref().map(str::trim),
            input.notes.as_deref().map(str::trim),
            now,
            now,
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_book_tags(conn, &id, tags)?;
    }

    let record = get_book(conn, &id)?
        .ok_or_else(|| AppError::System("Failed to load created book".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Book serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "book",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(record)
}

pub fn create_book(conn: &mut Connection, input: CreateBookInput) -> Result<BookRecord, AppError> {
    let tx = conn.transaction()?;
    let record = create_book_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(record)
}

pub fn update_book(conn: &mut Connection, input: UpdateBookInput) -> Result<BookRecord, AppError> {
    let existing = get_book(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Book {} not found", input.id)))?;

    let title = input.title.as_deref().unwrap_or(&existing.title).trim();
    if title.is_empty() {
        return Err(AppError::Validation(
            "Book title cannot be empty".to_string(),
        ));
    }

    let authors = input.authors.as_deref().unwrap_or(&existing.authors).trim();
    if authors.is_empty() {
        return Err(AppError::Validation(
            "Author(s) cannot be empty".to_string(),
        ));
    }

    let status = input.status.as_deref().unwrap_or(&existing.status);
    if !VALID_BOOK_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid book status '{}'. Allowed: {:?}",
            status, VALID_BOOK_STATUSES
        )));
    }

    let current_page = input.current_page.unwrap_or(existing.current_page);
    if current_page < 0 {
        return Err(AppError::Validation(
            "Current page cannot be negative".to_string(),
        ));
    }

    let page_count = if input.page_count.is_some() {
        input.page_count
    } else {
        existing.page_count
    };
    if let Some(total) = page_count {
        if total < 1 {
            return Err(AppError::Validation(
                "Page count must be at least 1 when specified".to_string(),
            ));
        }
        if current_page > total {
            return Err(AppError::Validation(format!(
                "Current page ({}) cannot exceed total page count ({})",
                current_page, total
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
    let subtitle = input.subtitle.or(existing.subtitle);
    let publisher = input.publisher.or(existing.publisher);
    let publication_year = input.publication_year.or(existing.publication_year);
    let isbn10 = input.isbn10.or(existing.isbn10);
    let isbn13 = input.isbn13.or(existing.isbn13);
    let remote_artwork = input.remote_artwork_url.or(existing.remote_artwork_url);
    let started_at = input.started_at.or(existing.started_at);
    let finished_at = input.finished_at.or(existing.finished_at);
    let notes = input.notes.or(existing.notes);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        "UPDATE books
         SET title = ?1, subtitle = ?2, authors = ?3, publisher = ?4,
             publication_year = ?5, isbn10 = ?6, isbn13 = ?7,
             remote_artwork_url = ?8, page_count = ?9, current_page = ?10,
             status = ?11, rating = ?12, is_favorite = ?13, started_at = ?14,
             finished_at = ?15, notes = ?16, updated_at = ?17
         WHERE id = ?18",
        params![
            title,
            subtitle.as_deref().map(str::trim),
            authors,
            publisher.as_deref().map(str::trim),
            publication_year,
            isbn10.as_deref().map(str::trim),
            isbn13.as_deref().map(str::trim),
            remote_artwork.as_deref().map(str::trim),
            page_count,
            current_page,
            status,
            rating,
            is_fav,
            started_at.as_deref().map(str::trim),
            finished_at.as_deref().map(str::trim),
            notes.as_deref().map(str::trim),
            now,
            input.id
        ],
    )?;

    if let Some(ref tags) = input.tags {
        sync_book_tags(&tx, &input.id, tags)?;
    }

    let record = get_book(&tx, &input.id)?
        .ok_or_else(|| AppError::System("Failed to load updated book".to_string()))?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Book serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "book",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;
    Ok(record)
}

pub fn delete_book(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_book(conn, id)?;
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM books WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|b| serde_json::to_value(b).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "book", id, &pre_payload)?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn list_books(conn: &Connection, filter: BookFilter) -> Result<Vec<BookRecord>, AppError> {
    let mut sql = "SELECT DISTINCT b.id, b.title, b.subtitle, b.authors, b.publisher, b.publication_year,
                          b.isbn10, b.isbn13, b.remote_artwork_url, b.local_artwork_path,
                          b.artwork_provider, b.page_count, b.current_page, b.status, b.rating,
                          b.is_favorite, b.started_at, b.finished_at, b.notes, b.created_at, b.updated_at
                   FROM books b"
        .to_string();
    let mut conditions = Vec::new();
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(ref tag) = filter.tag {
        sql.push_str(" JOIN book_tags bt ON bt.book_id = b.id JOIN tags t ON t.id = bt.tag_id");
        conditions.push("lower(t.name) = lower(?)");
        params_vec.push(Box::new(tag.clone()));
    }

    if let Some(ref status) = filter.status {
        if status != "all" {
            conditions.push("b.status = ?");
            params_vec.push(Box::new(status.clone()));
        }
    }

    if let Some(fav) = filter.is_favorite {
        if fav {
            conditions.push("b.is_favorite = 1");
        }
    }

    if let Some(ref query) = filter.query {
        let q = query.trim();
        if !q.is_empty() {
            conditions.push("(b.title LIKE ? OR b.subtitle LIKE ? OR b.authors LIKE ? OR b.publisher LIKE ? OR b.isbn10 LIKE ? OR b.isbn13 LIKE ? OR b.notes LIKE ?)");
            let wildcard = format!("%{}%", q);
            params_vec.push(Box::new(wildcard.clone()));
            params_vec.push(Box::new(wildcard.clone()));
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

    sql.push_str(" ORDER BY b.updated_at DESC");

    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
    let mut stmt = conn.prepare(&sql)?;
    let mut result: Vec<BookRecord> = stmt
        .query_map(&params_slice[..], |row| {
            let is_fav_int: i64 = row.get(15)?;
            Ok(BookRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                subtitle: row.get(2)?,
                authors: row.get(3)?,
                publisher: row.get(4)?,
                publication_year: row.get(5)?,
                isbn10: row.get(6)?,
                isbn13: row.get(7)?,
                remote_artwork_url: row.get(8)?,
                local_artwork_path: row.get(9)?,
                artwork_provider: row.get(10)?,
                page_count: row.get(11)?,
                current_page: row.get(12)?,
                status: row.get(13)?,
                rating: row.get(14)?,
                is_favorite: is_fav_int != 0,
                started_at: row.get(16)?,
                finished_at: row.get(17)?,
                notes: row.get(18)?,
                tags: Vec::new(),
                created_at: row.get(19)?,
                updated_at: row.get(20)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let ids: Vec<String> = result.iter().map(|b| b.id.clone()).collect();
    let mut tags_map = crate::db::batch::batch_load_tags(conn, "book_tags", "book_id", &ids)?;
    for b in &mut result {
        if let Some(tags) = tags_map.remove(&b.id) {
            b.tags = tags;
        }
    }
    Ok(result)
}
