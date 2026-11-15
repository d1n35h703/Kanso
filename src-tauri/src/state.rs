use crate::db::DbManager;
use crate::services::ai::OllamaService;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    pub db: Mutex<DbManager>,
    pub db_path: PathBuf,
    pub ollama: OllamaService,
}
