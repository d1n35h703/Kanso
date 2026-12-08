use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WebsiteCategory {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub is_custom: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Website {
    pub id: String,
    pub raw_url: String,
    pub normalized_url: String,
    pub title: String,
    pub description: Option<String>,
    pub favicon_url: Option<String>,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateWebsiteInput {
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    pub category_id: Option<String>,
    pub is_favorite: Option<bool>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateWebsiteInput {
    pub id: String,
    pub url: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub category_id: Option<String>,
    pub is_favorite: Option<bool>,
    pub is_archived: Option<bool>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct WebsiteFilter {
    pub query: Option<String>,
    pub category_id: Option<String>,
    pub favorites_only: Option<bool>,
    pub tag: Option<String>,
}

pub fn validate_and_normalize_url(raw: &str) -> Result<(String, String), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("URL cannot be empty".to_string()));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|e| AppError::InvalidUrl(format!("Invalid URL syntax: {}", e)))?;

    let scheme = parsed.scheme().to_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(AppError::InvalidUrl(format!(
            "Only HTTP and HTTPS protocols are permitted (got '{}')",
            scheme
        )));
    }

    if parsed.host_str().is_none() {
        return Err(AppError::InvalidUrl(
            "URL must contain a valid domain hostname".to_string(),
        ));
    }

    let mut normalized = parsed.clone();
    normalized.set_fragment(None);
    let normalized_str = normalized.to_string();

    Ok((trimmed.to_string(), normalized_str))
}

pub fn create_website_in_tx(
    conn: &Connection,
    input: CreateWebsiteInput,
) -> Result<Website, AppError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Validation("Title cannot be empty".to_string()));
    }

    let (raw_url, normalized_url) = validate_and_normalize_url(&input.url)?;

    // Check duplicate normalized URL
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM websites WHERE normalized_url = ?1",
            [&normalized_url],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(existing_id) = existing {
        return Err(AppError::DuplicateUrl(format!(
            "A bookmark with this URL already exists (id: {})",
            existing_id
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let is_fav = if input.is_favorite.unwrap_or(false) {
        1
    } else {
        0
    };

    conn.execute(
        r#"INSERT INTO websites (
            id, raw_url, normalized_url, title, description, favicon_url, category_id,
            is_favorite, is_archived, notes, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"#,
        params![
            &id,
            &raw_url,
            &normalized_url,
            title,
            input.description.as_deref(),
            Option::<String>::None,
            input.category_id.as_deref(),
            is_fav,
            0,
            input.notes.as_deref(),
            &now,
            &now,
        ],
    )?;

    // Handle tags
    let mut resolved_tags = Vec::new();
    if let Some(tags) = input.tags {
        for tag_name in tags {
            let clean_name = tag_name.trim().to_lowercase();
            if clean_name.is_empty() {
                continue;
            }

            let tag_id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT OR IGNORE INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
                params![&tag_id, &clean_name, &now],
            )?;

            let actual_tag_id: String = conn.query_row(
                "SELECT id FROM tags WHERE name = ?1",
                [&clean_name],
                |row| row.get(0),
            )?;

            conn.execute(
                "INSERT OR IGNORE INTO website_tags (website_id, tag_id) VALUES (?1, ?2)",
                params![&id, &actual_tag_id],
            )?;

            resolved_tags.push(clean_name);
        }
    }
    resolved_tags.sort();
    resolved_tags.dedup();

    // Fetch category name
    let category_name: Option<String> = if let Some(cat_id) = &input.category_id {
        conn.query_row(
            "SELECT name FROM website_categories WHERE id = ?1",
            [cat_id],
            |row| row.get(0),
        )
        .optional()?
    } else {
        None
    };

    let website = Website {
        id,
        raw_url,
        normalized_url,
        title: title.to_string(),
        description: input.description,
        favicon_url: None,
        category_id: input.category_id,
        category_name,
        is_favorite: is_fav == 1,
        is_archived: false,
        notes: input.notes,
        tags: resolved_tags,
        created_at: now.clone(),
        updated_at: now,
    };

    let payload = serde_json::to_value(&website)
        .map_err(|e| AppError::System(format!("Website serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "website",
        &website.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(website)
}

pub fn create_website(
    conn: &mut Connection,
    input: CreateWebsiteInput,
) -> Result<Website, AppError> {
    let tx = conn.transaction()?;
    let website = create_website_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(website)
}

pub fn update_website(
    conn: &mut Connection,
    input: UpdateWebsiteInput,
) -> Result<Website, AppError> {
    let existing = get_website(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Website not found: {}", input.id)))?;

    let (raw_url, normalized_url) = if let Some(new_url) = input.url {
        let (raw, norm) = validate_and_normalize_url(&new_url)?;
        if norm != existing.normalized_url {
            let dup: Option<String> = conn
                .query_row(
                    "SELECT id FROM websites WHERE normalized_url = ?1 AND id != ?2",
                    params![&norm, &input.id],
                    |row| row.get(0),
                )
                .optional()?;

            if let Some(dup_id) = dup {
                return Err(AppError::DuplicateUrl(format!(
                    "A bookmark with this URL already exists (id: {})",
                    dup_id
                )));
            }
        }
        (raw, norm)
    } else {
        (existing.raw_url, existing.normalized_url)
    };

    let title = input.title.as_deref().unwrap_or(&existing.title).trim();
    if title.is_empty() {
        return Err(AppError::Validation("Title cannot be empty".to_string()));
    }

    let description = input.description.or(existing.description);
    let category_id = input.category_id.or(existing.category_id);
    let is_favorite = input.is_favorite.unwrap_or(existing.is_favorite);
    let is_archived = input.is_archived.unwrap_or(existing.is_archived);
    let notes = input.notes.or(existing.notes);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        r#"UPDATE websites SET
            raw_url = ?1,
            normalized_url = ?2,
            title = ?3,
            description = ?4,
            category_id = ?5,
            is_favorite = ?6,
            is_archived = ?7,
            notes = ?8,
            updated_at = ?9
        WHERE id = ?10"#,
        params![
            &raw_url,
            &normalized_url,
            title,
            description.as_deref(),
            category_id.as_deref(),
            if is_favorite { 1 } else { 0 },
            if is_archived { 1 } else { 0 },
            notes.as_deref(),
            &now,
            &input.id,
        ],
    )?;

    // Update tags if provided
    let mut resolved_tags = existing.tags;
    if let Some(new_tags) = input.tags {
        tx.execute(
            "DELETE FROM website_tags WHERE website_id = ?1",
            [&input.id],
        )?;
        resolved_tags.clear();

        for tag_name in new_tags {
            let clean_name = tag_name.trim().to_lowercase();
            if clean_name.is_empty() {
                continue;
            }

            let tag_id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT OR IGNORE INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
                params![&tag_id, &clean_name, &now],
            )?;

            let actual_tag_id: String = tx.query_row(
                "SELECT id FROM tags WHERE name = ?1",
                [&clean_name],
                |row| row.get(0),
            )?;

            tx.execute(
                "INSERT OR IGNORE INTO website_tags (website_id, tag_id) VALUES (?1, ?2)",
                params![&input.id, &actual_tag_id],
            )?;

            resolved_tags.push(clean_name);
        }
    }
    resolved_tags.sort();
    resolved_tags.dedup();

    let category_name: Option<String> = if let Some(cat_id) = &category_id {
        tx.query_row(
            "SELECT name FROM website_categories WHERE id = ?1",
            [cat_id],
            |row| row.get(0),
        )
        .optional()?
    } else {
        None
    };

    let website = Website {
        id: input.id,
        raw_url,
        normalized_url,
        title: title.to_string(),
        description,
        favicon_url: existing.favicon_url,
        category_id,
        category_name,
        is_favorite,
        is_archived,
        notes,
        tags: resolved_tags,
        created_at: existing.created_at,
        updated_at: now,
    };

    let payload = serde_json::to_value(&website)
        .map_err(|e| AppError::System(format!("Website serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "website",
        &website.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;

    Ok(website)
}

pub fn delete_website(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_website(conn, id)?;
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM websites WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|w| serde_json::to_value(w).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "website", id, &pre_payload)?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn get_website(conn: &Connection, id: &str) -> Result<Option<Website>, AppError> {
    let result = conn
        .query_row(
            r#"SELECT w.id, w.raw_url, w.normalized_url, w.title, w.description, w.favicon_url,
                      w.category_id, c.name, w.is_favorite, w.is_archived, w.notes,
                      w.created_at, w.updated_at
               FROM websites w
               LEFT JOIN website_categories c ON w.category_id = c.id
               WHERE w.id = ?1"#,
            [id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, i64>(8)? == 1,
                    row.get::<_, i64>(9)? == 1,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                ))
            },
        )
        .optional()?;

    match result {
        Some((
            id,
            raw_url,
            normalized_url,
            title,
            description,
            favicon_url,
            category_id,
            category_name,
            is_favorite,
            is_archived,
            notes,
            created_at,
            updated_at,
        )) => {
            let mut stmt = conn.prepare(
                "SELECT t.name FROM tags t
                 JOIN website_tags wt ON t.id = wt.tag_id
                 WHERE wt.website_id = ?1 ORDER BY t.name ASC",
            )?;
            let tag_rows = stmt.query_map([&id], |row| row.get::<_, String>(0))?;
            let mut tags = Vec::new();
            for tag in tag_rows {
                tags.push(tag?);
            }

            Ok(Some(Website {
                id,
                raw_url,
                normalized_url,
                title,
                description,
                favicon_url,
                category_id,
                category_name,
                is_favorite,
                is_archived,
                notes,
                tags,
                created_at,
                updated_at,
            }))
        }
        None => Ok(None),
    }
}

pub fn list_websites(conn: &Connection, filter: WebsiteFilter) -> Result<Vec<Website>, AppError> {
    let mut sql = String::from(
        r#"SELECT DISTINCT w.id, w.raw_url, w.normalized_url, w.title, w.description, w.favicon_url,
                           w.category_id, c.name, w.is_favorite, w.is_archived, w.notes,
                           w.created_at, w.updated_at
            FROM websites w
            LEFT JOIN website_categories c ON w.category_id = c.id
            LEFT JOIN website_tags wt ON w.id = wt.website_id
            LEFT JOIN tags t ON wt.tag_id = t.id
            WHERE w.is_archived = 0"#,
    );

    let mut param_values: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(cat_id) = filter.category_id {
        if !cat_id.is_empty() && cat_id != "all" {
            sql.push_str(" AND w.category_id = ?");
            param_values.push(Box::new(cat_id));
        }
    }

    if let Some(favs) = filter.favorites_only {
        if favs {
            sql.push_str(" AND w.is_favorite = 1");
        }
    }

    if let Some(tag) = filter.tag {
        if !tag.is_empty() {
            sql.push_str(" AND t.name = ?");
            param_values.push(Box::new(tag.to_lowercase()));
        }
    }

    if let Some(q) = filter.query {
        let trimmed_q = q.trim();
        if !trimmed_q.is_empty() {
            sql.push_str(" AND (w.title LIKE ? OR w.raw_url LIKE ? OR w.description LIKE ? OR w.notes LIKE ?)");
            let pattern = format!("%{}%", trimmed_q);
            param_values.push(Box::new(pattern.clone()));
            param_values.push(Box::new(pattern.clone()));
            param_values.push(Box::new(pattern.clone()));
            param_values.push(Box::new(pattern));
        }
    }

    sql.push_str(" ORDER BY w.is_favorite DESC, w.updated_at DESC");

    let mut stmt = conn.prepare(&sql)?;
    let params_slice: Vec<&dyn rusqlite::ToSql> = param_values.iter().map(|b| b.as_ref()).collect();

    let rows = stmt.query_map(params_slice.as_slice(), |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, i64>(8)? == 1,
            row.get::<_, i64>(9)? == 1,
            row.get::<_, Option<String>>(10)?,
            row.get::<_, String>(11)?,
            row.get::<_, String>(12)?,
        ))
    })?;

    let mut websites = Vec::new();
    for item in rows {
        let (
            id,
            raw_url,
            normalized_url,
            title,
            description,
            favicon_url,
            category_id,
            category_name,
            is_favorite,
            is_archived,
            notes,
            created_at,
            updated_at,
        ) = item?;

        // Query tags for website
        let mut tag_stmt = conn.prepare(
            "SELECT t.name FROM tags t
             JOIN website_tags wt ON t.id = wt.tag_id
             WHERE wt.website_id = ?1 ORDER BY t.name ASC",
        )?;
        let tag_rows = tag_stmt.query_map([&id], |row| row.get::<_, String>(0))?;
        let mut tags = Vec::new();
        for t in tag_rows {
            tags.push(t?);
        }

        websites.push(Website {
            id,
            raw_url,
            normalized_url,
            title,
            description,
            favicon_url,
            category_id,
            category_name,
            is_favorite,
            is_archived,
            notes,
            tags,
            created_at,
            updated_at,
        });
    }

    Ok(websites)
}

pub fn list_categories(conn: &Connection) -> Result<Vec<WebsiteCategory>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, icon, is_custom, created_at FROM website_categories ORDER BY is_custom ASC, name ASC",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(WebsiteCategory {
            id: row.get(0)?,
            name: row.get(1)?,
            icon: row.get(2)?,
            is_custom: row.get::<_, i64>(3)? == 1,
            created_at: row.get(4)?,
        })
    })?;

    let mut list = Vec::new();
    for cat in rows {
        list.push(cat?);
    }
    Ok(list)
}

pub fn create_category(
    conn: &mut Connection,
    name: &str,
    icon: Option<&str>,
) -> Result<WebsiteCategory, AppError> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(AppError::Validation(
            "Category name cannot be empty".to_string(),
        ));
    }

    let id = format!("cat_{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO website_categories (id, name, icon, is_custom, created_at) VALUES (?1, ?2, ?3, 1, ?4)",
        params![&id, clean_name, icon, &now],
    )?;

    Ok(WebsiteCategory {
        id,
        name: clean_name.to_string(),
        icon: icon.map(String::from),
        is_custom: true,
        created_at: now,
    })
}

pub fn list_tags(conn: &Connection) -> Result<Vec<Tag>, AppError> {
    let mut stmt = conn.prepare("SELECT id, name, created_at FROM tags ORDER BY name ASC")?;
    let rows = stmt.query_map([], |row| {
        Ok(Tag {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
        })
    })?;

    let mut list = Vec::new();
    for t in rows {
        list.push(t?);
    }
    Ok(list)
}
