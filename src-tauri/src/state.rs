use crate::db::DbManager;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    pub db: Mutex<DbManager>,
    pub db_path: PathBuf,
}
