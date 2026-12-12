use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_ENTITY_TYPES: &[&str] = &["game", "movie", "series", "anime", "book", "website"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub item_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionItemRecord {
    pub id: String,
    pub collection_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub sort_order: i64,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCollectionInput {
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCollectionInput {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
}

pub fn list_collections(conn: &Connection) -> Result<Vec<CollectionRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.description, c.icon, c.color,
                (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.id) AS item_count,
                c.created_at, c.updated_at
         FROM collections c
         ORDER BY c.name ASC",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(CollectionRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            icon: row.get(3)?,
            color: row.get(4)?,
            item_count: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    })?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

pub fn get_collection(conn: &Connection, id: &str) -> Result<Option<CollectionRecord>, AppError> {
    conn.query_row(
        "SELECT c.id, c.name, c.description, c.icon, c.color,
                (SELECT COUNT(*) FROM collection_items ci WHERE ci.collection_id = c.id) AS item_count,
                c.created_at, c.updated_at
         FROM collections c
         WHERE c.id = ?1",
        [id],
        |row| {
            Ok(CollectionRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                icon: row.get(3)?,
                color: row.get(4)?,
                item_count: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

pub fn create_collection(
    conn: &mut Connection,
    input: CreateCollectionInput,
) -> Result<CollectionRecord, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation(
            "Collection name cannot be empty".to_string(),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO collections (id, name, description, icon, color, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            name,
            input.description.as_deref().map(str::trim),
            input.icon.as_deref().map(str::trim),
            input.color.as_deref().map(str::trim),
            now,
            now
        ],
    )?;

    get_collection(conn, &id)?
        .ok_or_else(|| AppError::System("Failed to load created collection".to_string()))
}

pub fn update_collection(
    conn: &mut Connection,
    input: UpdateCollectionInput,
) -> Result<CollectionRecord, AppError> {
    let existing = get_collection(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Collection {} not found", input.id)))?;

    let name = input.name.as_deref().unwrap_or(&existing.name).trim();
    if name.is_empty() {
        return Err(AppError::Validation(
            "Collection name cannot be empty".to_string(),
        ));
    }

    let description = input.description.or(existing.description);
    let icon = input.icon.or(existing.icon);
    let color = input.color.or(existing.color);
    let now = Utc::now().to_rfc3339();

    conn.execute(
        "UPDATE collections
         SET name = ?1, description = ?2, icon = ?3, color = ?4, updated_at = ?5
         WHERE id = ?6",
        params![name, description, icon, color, now, input.id],
    )?;

    get_collection(conn, &input.id)?
        .ok_or_else(|| AppError::System("Failed to load updated collection".to_string()))
}

pub fn delete_collection(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let tx = conn.transaction()?;

    let rows_affected = tx.execute("DELETE FROM collections WHERE id = ?1", [id])?;
    if rows_affected > 0 {
        let tombstone_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO deletion_tombstones (id, entity_id, entity_type, deleted_at) VALUES (?1, ?2, 'collection', ?3)",
            params![tombstone_id, id, now],
        )?;
    }

    tx.commit()?;
    Ok(rows_affected > 0)
}

pub fn verify_entity_exists(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
) -> Result<bool, AppError> {
    let query = match entity_type {
        "game" => "SELECT 1 FROM games WHERE id = ?1",
        "movie" => "SELECT 1 FROM movies WHERE id = ?1",
        "series" => "SELECT 1 FROM series WHERE id = ?1",
        "anime" => "SELECT 1 FROM anime WHERE id = ?1",
        "book" => "SELECT 1 FROM books WHERE id = ?1",
        "website" => "SELECT 1 FROM websites WHERE id = ?1",
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported entity type: {}",
                entity_type
            )))
        }
    };

    let exists: Option<i64> = conn
        .query_row(query, [entity_id], |row| row.get(0))
        .optional()?;

    Ok(exists.is_some())
}

pub fn add_item_to_collection(
    conn: &mut Connection,
    collection_id: &str,
    entity_type: &str,
    entity_id: &str,
) -> Result<CollectionItemRecord, AppError> {
    let entity_type = entity_type.trim().to_lowercase();
    if !VALID_ENTITY_TYPES.contains(&entity_type.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid entity type '{}'. Allowed types: {:?}",
            entity_type, VALID_ENTITY_TYPES
        )));
    }

    let tx = conn.transaction()?;

    // 1. Verify collection exists
    let col_exists: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM collections WHERE id = ?1",
            [collection_id],
            |r| r.get(0),
        )
        .optional()?;
    if col_exists.is_none() {
        return Err(AppError::NotFound(format!(
            "Collection {} not found",
            collection_id
        )));
    }

    // 2. Transactionally verify referenced entity exists in its domain table
    if !verify_entity_exists(&tx, &entity_type, entity_id)? {
        return Err(AppError::NotFound(format!(
            "Referenced entity of type '{}' with id '{}' does not exist",
            entity_type, entity_id
        )));
    }

    // 3. Compute next sort order
    let max_sort: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) FROM collection_items WHERE collection_id = ?1",
            [collection_id],
            |r| r.get(0),
        )
        .unwrap_or(-1);

    let item_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    tx.execute(
        "INSERT INTO collection_items (id, collection_id, entity_type, entity_id, sort_order, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(collection_id, entity_type, entity_id) DO NOTHING",
        params![item_id, collection_id, entity_type, entity_id, max_sort + 1, now],
    )?;

    let record = tx.query_row(
        "SELECT id, collection_id, entity_type, entity_id, sort_order, added_at
         FROM collection_items
         WHERE collection_id = ?1 AND entity_type = ?2 AND entity_id = ?3",
        params![collection_id, entity_type, entity_id],
        |row| {
            Ok(CollectionItemRecord {
                id: row.get(0)?,
                collection_id: row.get(1)?,
                entity_type: row.get(2)?,
                entity_id: row.get(3)?,
                sort_order: row.get(4)?,
                added_at: row.get(5)?,
            })
        },
    )?;

    tx.commit()?;
    Ok(record)
}

pub fn remove_item_from_collection(
    conn: &mut Connection,
    collection_id: &str,
    entity_type: &str,
    entity_id: &str,
) -> Result<bool, AppError> {
    let normalized_type = entity_type.trim().to_lowercase();
    let rows_affected = conn.execute(
        "DELETE FROM collection_items
         WHERE collection_id = ?1 AND entity_type = ?2 AND entity_id = ?3",
        params![collection_id, normalized_type, entity_id],
    )?;

    Ok(rows_affected > 0)
}

pub fn list_collection_items(
    conn: &Connection,
    collection_id: &str,
) -> Result<Vec<CollectionItemRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, collection_id, entity_type, entity_id, sort_order, added_at
         FROM collection_items
         WHERE collection_id = ?1
         ORDER BY sort_order ASC",
    )?;

    let rows = stmt.query_map([collection_id], |row| {
        Ok(CollectionItemRecord {
            id: row.get(0)?,
            collection_id: row.get(1)?,
            entity_type: row.get(2)?,
            entity_id: row.get(3)?,
            sort_order: row.get(4)?,
            added_at: row.get(5)?,
        })
    })?;

    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}
