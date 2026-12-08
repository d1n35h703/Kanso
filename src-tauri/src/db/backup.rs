use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub backup_path: String,
    pub byte_size: u64,
    pub created_at: String,
    pub integrity_status: String,
    pub tables_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreInfo {
    pub restored_path: String,
    pub safety_snapshot_path: String,
    pub restored_at: String,
    pub integrity_status: String,
}

/// Validates that a path does not target sensitive system roots or directory traversal escapes.
fn validate_safe_storage_path(path: &Path) -> Result<(), AppError> {
    use std::path::Component;

    // 1. Reject any parent-directory traversal components (`..`)
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppError::Validation(
                "Security violation: directory traversal ('..') is not permitted in storage paths"
                    .to_string(),
            ));
        }
    }

    // 2. Walk upward to canonicalize the nearest existing ancestor and re-append suffix components
    //    so symlinked ancestors pointing into restricted directories are caught BEFORE create_dir_all
    let check_path = if path.exists() {
        std::fs::canonicalize(path).map_err(|e| {
            AppError::Validation(format!("Failed to resolve storage path: {}", e))
        })?
    } else {
        let mut cursor = path.to_path_buf();
        let mut missing_suffix: Vec<std::ffi::OsString> = Vec::new();
        while !cursor.exists() {
            if let Some(name) = cursor.file_name() {
                missing_suffix.push(name.to_os_string());
            }
            if !cursor.pop() {
                break;
            }
        }
        let mut resolved = if cursor.exists() {
            std::fs::canonicalize(&cursor).map_err(|e| {
                AppError::Validation(format!("Failed to resolve ancestor directory: {}", e))
            })?
        } else {
            cursor
        };
        for seg in missing_suffix.into_iter().rev() {
            resolved.push(seg);
        }
        resolved
    };

    let path_str = check_path.to_string_lossy().to_string();

    let forbidden_prefixes = [
        "/etc", "/usr", "/boot", "/sys", "/proc", "/dev", "/root", "/bin", "/sbin",
    ];
    for prefix in &forbidden_prefixes {
        if path_str == *prefix || path_str.starts_with(&format!("{}/", prefix)) {
            return Err(AppError::Validation(format!(
                "Security violation: path '{}' targets restricted system root directory '{}'",
                path_str, prefix
            )));
        }
    }

    for comp in check_path.components() {
        if let Component::Normal(seg) = comp {
            let s = seg.to_string_lossy();
            if s == ".ssh" || s == ".gnupg" {
                return Err(AppError::Validation(
                    "Security violation: path targets sensitive credential directory".to_string(),
                ));
            }
        }
    }

    Ok(())
}

/// Creates a transactionally consistent, online SQLite backup using VACUUM INTO.
/// Requires explicit confirmation if the destination file already exists.
pub fn create_backup(
    conn: &Connection,
    db_path: &Path,
    destination_path: Option<&Path>,
    confirm_overwrite: bool,
) -> Result<BackupInfo, AppError> {
    let dest: PathBuf = match destination_path {
        Some(p) => p.to_path_buf(),
        None => {
            let parent = db_path.parent().unwrap_or_else(|| Path::new("."));
            let backup_dir = parent.join("backups");
            std::fs::create_dir_all(&backup_dir).map_err(|e| {
                AppError::System(format!("Failed to create backup directory: {}", e))
            })?;
            backup_dir.join(format!(
                "personal-desktop-hub_backup_{}.db",
                Utc::now().format("%Y%m%d_%H%M%S")
            ))
        }
    };

    validate_safe_storage_path(&dest)?;

    if dest.exists() && !confirm_overwrite {
        return Err(AppError::Validation(format!(
            "Destination backup file '{}' already exists. Explicit confirmation required to overwrite.",
            dest.display()
        )));
    }

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::System(format!(
                "Failed to create parent directory for backup: {}",
                e
            ))
        })?;
    }

    // Re-validate after parent creation in case of symlinked ancestors
    validate_safe_storage_path(&dest)?;

    // 1. Execute VACUUM INTO a temporary sibling file so existing backups are preserved on failure
    let tmp_dest = dest.with_file_name(format!(
        ".{}.{}.tmp",
        dest.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("backup"),
        uuid::Uuid::new_v4()
    ));
    let tmp_dest_str = tmp_dest.to_string_lossy().to_string();
    conn.execute("VACUUM INTO ?1", params![&tmp_dest_str])
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp_dest);
            AppError::System(format!("SQLite VACUUM INTO backup failed: {}", e))
        })?;

    // 2. Perform verification integrity check on newly generated temporary backup
    let (integrity_status, tables_count) = {
        let backup_conn =
            Connection::open_with_flags(&tmp_dest, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(
                |e| {
                    let _ = std::fs::remove_file(&tmp_dest);
                    AppError::System(format!("Failed to open backup for verification: {}", e))
                },
            )?;

        let integrity_status: String = backup_conn
            .query_row("PRAGMA integrity_check;", [], |row| row.get(0))
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp_dest);
                AppError::System(format!(
                    "Integrity check on backup failed to execute: {}",
                    e
                ))
            })?;

        if integrity_status != "ok" {
            drop(backup_conn);
            let _ = std::fs::remove_file(&tmp_dest);
            return Err(AppError::Validation(format!(
                "Backup failed verification integrity check: {}",
                integrity_status
            )));
        }

        let tables_count: i64 = backup_conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%';",
                [],
                |row| row.get(0),
            )
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp_dest);
                AppError::System(format!("Failed to count backup tables: {}", e))
            })?;

        (integrity_status, tables_count as usize)
    };

    // 3. Atomically replace destination only after integrity check succeeds
    std::fs::rename(&tmp_dest, &dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_dest);
        AppError::System(format!("Failed to finalize backup file: {}", e))
    })?;

    let dest_str = dest.to_string_lossy().to_string();
    let byte_size = std::fs::metadata(&dest)
        .map_err(|e| AppError::System(format!("Failed to read backup file size: {}", e)))?
        .len();

    Ok(BackupInfo {
        backup_path: dest_str,
        byte_size,
        created_at: Utc::now().to_rfc3339(),
        integrity_status,
        tables_count,
    })
}

/// Safely restores the active database from a verified backup file.
/// Enforces explicit confirmation, verifies backup integrity prior to restore,
/// creates a safety snapshot of the active database before replacing it,
/// and restores transactionally using the SQLite Online Backup API.
pub fn restore_from_backup(
    conn: &mut Connection,
    backup_path: &Path,
    current_db_path: &Path,
    confirm_overwrite_active_db: bool,
) -> Result<RestoreInfo, AppError> {
    if !confirm_overwrite_active_db {
        return Err(AppError::Validation(
            "Explicit confirmation required to restore and overwrite the active database."
                .to_string(),
        ));
    }

    if !backup_path.exists() {
        return Err(AppError::Validation(format!(
            "Backup file does not exist: '{}'",
            backup_path.display()
        )));
    }

    validate_safe_storage_path(backup_path)?;

    // 1. Pre-restore Integrity Check on backup file
    let backup_conn = Connection::open_with_flags(backup_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| {
            AppError::Validation(format!(
                "Cannot open backup file (not a valid SQLite database): {}",
                e
            ))
        })?;

    let backup_integrity: String = backup_conn
        .query_row("PRAGMA integrity_check;", [], |row| row.get(0))
        .map_err(|e| {
            AppError::Validation(format!("Failed to run integrity check on backup: {}", e))
        })?;

    if backup_integrity != "ok" {
        return Err(AppError::Validation(format!(
            "Corrupted backup rejected: integrity check failed with '{}'",
            backup_integrity
        )));
    }

    // Verify backup contains valid application schema
    let has_schema_history: bool = backup_conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='refinery_schema_history';",
            [],
            |row| {
                let cnt: i64 = row.get(0)?;
                Ok(cnt > 0)
            },
        )
        .unwrap_or(false);

    if !has_schema_history {
        return Err(AppError::Validation(
            "Backup rejected: missing 'refinery_schema_history' table (incompatible or alien database schema).".to_string(),
        ));
    }

    // 2. Create Pre-Restore Safety Snapshot of Current Database
    let parent = current_db_path.parent().unwrap_or_else(|| Path::new("."));
    let safety_snapshot_path = parent.join(format!(
        "personal-desktop-hub_prerestore_{}.bak",
        Utc::now().format("%Y%m%d_%H%M%S")
    ));
    let safety_str = safety_snapshot_path.to_string_lossy().to_string();

    conn.execute("VACUUM INTO ?1", params![&safety_str])
        .map_err(|e| {
            AppError::System(format!(
                "Failed to create pre-restore safety snapshot of active database: {}",
                e
            ))
        })?;

    // 3. Restore using SQLite Online Backup API (pages copied transactionally into active connection)
    {
        let backup_op = rusqlite::backup::Backup::new(&backup_conn, conn)
            .map_err(|e| AppError::System(format!("Failed to initialize online restore: {}", e)))?;

        backup_op
            .run_to_completion(100, Duration::from_millis(1), None)
            .map_err(|e| {
                AppError::System(format!(
                    "Failed while streaming pages during database restore: {}",
                    e
                ))
            })?;
    }

    // 4. Verify Restored Database Integrity
    let active_integrity: String = conn
        .query_row("PRAGMA integrity_check;", [], |row| row.get(0))
        .map_err(|e| {
            AppError::System(format!(
                "Failed to verify integrity check on restored database: {}",
                e
            ))
        })?;

    if active_integrity != "ok" {
        // Rollback from safety snapshot
        let safety_conn =
            Connection::open_with_flags(&safety_snapshot_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| {
                    AppError::System(format!(
                        "Fatal: restored DB failed integrity check ('{}') and failed to open safety snapshot '{}' for rollback: {}",
                        active_integrity, safety_str, e
                    ))
                })?;
        let rollback_op = rusqlite::backup::Backup::new(&safety_conn, conn).map_err(|e| {
            AppError::System(format!(
                "Fatal: restored DB failed integrity check ('{}') and rollback init failed: {}. Manual recovery required from '{}'",
                active_integrity, e, safety_str
            ))
        })?;
        rollback_op
            .run_to_completion(100, Duration::from_millis(1), None)
            .map_err(|e| {
                AppError::System(format!(
                    "Fatal: restored DB failed integrity check ('{}') and rollback failed: {}. Manual recovery required from '{}'",
                    active_integrity, e, safety_str
                ))
            })?;
        return Err(AppError::Validation(format!(
            "Restored database failed integrity check ('{}'). Successfully rolled back to safety snapshot.",
            active_integrity
        )));
    }

    Ok(RestoreInfo {
        restored_path: current_db_path.to_string_lossy().to_string(),
        safety_snapshot_path: safety_str,
        restored_at: Utc::now().to_rfc3339(),
        integrity_status: active_integrity,
    })
}

/// Runs PRAGMA integrity_check on the current active connection.
pub fn run_integrity_check(conn: &Connection) -> Result<String, AppError> {
    let result: String = conn
        .query_row("PRAGMA integrity_check;", [], |row| row.get(0))
        .map_err(|e| AppError::System(format!("Integrity check execution failed: {}", e)))?;
    Ok(result)
}
