pub mod commands;
pub mod db;
pub mod error;
pub mod metadata;
pub mod state;

use db::DbManager;
use state::AppState;
use std::sync::Mutex;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");

            std::fs::create_dir_all(&app_data_dir)
                .expect("Failed to create app data directory");

            let db_path = db::resolve_database_path(&app_data_dir);
            println!(
                "[Tauri Setup] XDG resolved data directory: {:?} | Database: {:?}",
                app_data_dir, db_path
            );

            let db_manager = DbManager::new(&db_path)
                .expect("Failed to initialize SQLite database and run migrations");

            app.manage(AppState {
                db: Mutex::new(db_manager),
                db_path,
            });

            println!("[Tauri Setup] Phase 1 Desktop Foundation initialization complete");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_app_info,
            commands::system::check_health,
            commands::database::get_database_status,
            commands::database::record_session_event,
            commands::database::list_session_events,
            commands::websites::list_websites,
            commands::websites::get_website,
            commands::websites::create_website,
            commands::websites::update_website,
            commands::websites::delete_website,
            commands::websites::list_website_categories,
            commands::websites::create_website_category,
            commands::websites::list_website_tags,
            commands::websites::open_website_url,
            commands::websites::extract_website_preview,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
