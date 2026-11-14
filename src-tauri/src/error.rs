use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Migration error: {0}")]
    Migration(#[from] refinery::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Lock error: mutex poisoned")]
    LockPoisoned,

    #[error("System error: {0}")]
    System(String),
}

#[derive(Serialize)]
pub struct SerializedAppError {
    pub code: String,
    pub message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let serialized = SerializedAppError {
            code: match self {
                AppError::Database(_) => "DATABASE_ERROR".to_string(),
                AppError::Migration(_) => "MIGRATION_ERROR".to_string(),
                AppError::Io(_) => "IO_ERROR".to_string(),
                AppError::LockPoisoned => "LOCK_POISONED".to_string(),
                AppError::System(_) => "SYSTEM_ERROR".to_string(),
            },
            message: self.to_string(),
        };
        serialized.serialize(serializer)
    }
}
