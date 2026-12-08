pub mod anime;
pub mod backup;
pub mod batch;
pub mod books;
pub mod collections;
pub mod export_import;
pub mod games;
pub mod ideas;
pub mod migrations;
pub mod movies;
pub mod projects;
pub mod repositories;
pub mod series;
pub mod sync_outbox;
pub mod websites;

use crate::error::AppError;
use chrono::Utc;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Resolves the database file path within the app data directory, automatically
/// migrating any existing database from alternative XDG locations if necessary.
pub fn resolve_database_path<P: AsRef<Path>>(app_data_dir: P) -> PathBuf {
    let dir = app_data_dir.as_ref();
    let target_db = dir.join("personal-desktop-hub.db");

    if target_db.exists() {
        return target_db;
    }

    // If target doesn't exist, check alternative XDG data locations to preserve existing user data
    if let Some(home) = std::env::var_os("HOME") {
        let home_path = PathBuf::from(home);
        let alternatives = [
            home_path.join(".local/data/com.personaldesktophub.app/personal-desktop-hub.db"),
            home_path.join(".local/share/com.personaldesktophub.app/personal-desktop-hub.db"),
        ];

        for alt in &alternatives {
            if alt.exists() && alt != &target_db {
                println!(
                    "[Database Resolver] Preserving existing database from alternative XDG location: {:?}",
                    alt
                );
                if let Err(e) = std::fs::create_dir_all(dir) {
                    eprintln!("[Database Resolver] Failed to create target dir: {}", e);
                    return alt.clone();
                }
                if let Err(e) = std::fs::copy(alt, &target_db) {
                    eprintln!(
                        "[Database Resolver] Failed to copy existing database: {}",
                        e
                    );
                    return alt.clone();
                } else {
                    println!(
                        "[Database Resolver] Successfully migrated database to active XDG location: {:?}",
                        target_db
                    );
                    return target_db;
                }
            }
        }
    }

    target_db
}

pub struct DbManager {
    conn: Connection,
}

impl DbManager {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, AppError> {
        let mut conn = Connection::open(path)?;

        // Enforce SQLite resilience and performance pragmas
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;

        // Run embedded database migrations
        let report = migrations::run_migrations(&mut conn)?;
        println!(
            "[Database] Migrations applied: {} new migrations",
            report.applied_migrations().len()
        );

        // Ensure persistent client device ID is initialized and preserved
        let _ = sync_outbox::get_or_create_device_id(&conn)?;

        // Record startup session
        let session_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO app_sessions (id, started_at, environment, notes) VALUES (?1, ?2, ?3, ?4)",
            (
                &session_id,
                &now,
                "Arch Linux / KDE Plasma / Wayland",
                "Phase 1 Desktop Foundation Startup",
            ),
        )?;

        Ok(Self { conn })
    }

    pub fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn get_metadata(&self) -> Result<HashMap<String, String>, AppError> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM app_metadata")?;
        let rows = stmt.query_map([], |row| {
            let key: String = row.get(0)?;
            let value: String = row.get(1)?;
            Ok((key, value))
        })?;

        let mut map = HashMap::new();
        for item in rows {
            let (k, v) = item?;
            map.insert(k, v);
        }
        Ok(map)
    }

    pub fn count_sessions(&self) -> Result<u64, AppError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM app_sessions", [], |row| row.get(0))?;
        Ok(count as u64)
    }

    pub fn count_events(&self) -> Result<u64, AppError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM app_events", [], |row| row.get(0))?;
        Ok(count as u64)
    }

    pub fn add_event(
        &mut self,
        event_type: &str,
        payload: Option<&str>,
    ) -> Result<EventRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();

        self.conn.execute(
            "INSERT INTO app_events (id, event_type, payload, created_at) VALUES (?1, ?2, ?3, ?4)",
            (&id, event_type, payload, &created_at),
        )?;

        Ok(EventRecord {
            id,
            event_type: event_type.to_string(),
            payload: payload.map(String::from),
            created_at,
        })
    }

    pub fn list_events(&self, limit: usize) -> Result<Vec<EventRecord>, AppError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, event_type, payload, created_at FROM app_events ORDER BY created_at DESC LIMIT ?1",
        )?;

        let rows = stmt.query_map([limit as i64], |row| {
            Ok(EventRecord {
                id: row.get(0)?,
                event_type: row.get(1)?,
                payload: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;

        let mut events = Vec::new();
        for item in rows {
            events.push(item?);
        }
        Ok(events)
    }

    // Websites Catalog Delegation
    pub fn create_website(
        &mut self,
        input: websites::CreateWebsiteInput,
    ) -> Result<websites::Website, AppError> {
        websites::create_website(&mut self.conn, input)
    }

    pub fn update_website(
        &mut self,
        input: websites::UpdateWebsiteInput,
    ) -> Result<websites::Website, AppError> {
        websites::update_website(&mut self.conn, input)
    }

    pub fn delete_website(&mut self, id: &str) -> Result<bool, AppError> {
        websites::delete_website(&mut self.conn, id)
    }

    pub fn get_website(&self, id: &str) -> Result<Option<websites::Website>, AppError> {
        websites::get_website(&self.conn, id)
    }

    pub fn list_websites(
        &self,
        filter: websites::WebsiteFilter,
    ) -> Result<Vec<websites::Website>, AppError> {
        websites::list_websites(&self.conn, filter)
    }

    pub fn list_categories(&self) -> Result<Vec<websites::WebsiteCategory>, AppError> {
        websites::list_categories(&self.conn)
    }

    pub fn create_category(
        &mut self,
        name: &str,
        icon: Option<&str>,
    ) -> Result<websites::WebsiteCategory, AppError> {
        websites::create_category(&mut self.conn, name, icon)
    }

    pub fn list_tags(&self) -> Result<Vec<websites::Tag>, AppError> {
        websites::list_tags(&self.conn)
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Clone)]
pub struct EventRecord {
    pub id: String,
    pub event_type: String,
    pub payload: Option<String>,
    pub created_at: String,
}
