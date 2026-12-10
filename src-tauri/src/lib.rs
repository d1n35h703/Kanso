pub mod commands;
pub mod credentials;
pub mod db;
pub mod error;
pub mod metadata;
pub mod services;
pub mod state;

use db::DbManager;
use state::AppState;
use std::sync::Mutex;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");

            std::fs::create_dir_all(&app_data_dir).expect("Failed to create app data directory");

            let db_path = db::resolve_database_path(&app_data_dir);
            println!(
                "[Tauri Setup] XDG resolved data directory: {:?} | Database: {:?}",
                app_data_dir, db_path
            );

            let db_manager = DbManager::new(&db_path)
                .expect("Failed to initialize SQLite database and run migrations");

            let ollama = services::ai::OllamaService::default();
            let ai_router = services::ai::AiRouter::new(ollama.clone());

            app.manage(AppState {
                db: Mutex::new(db_manager),
                db_path,
                ollama,
                ai_router,
            });

            if let Some(window) = app.get_webview_window("main") {
                if let Some(icon) = app.default_window_icon().cloned() {
                    let _ = window.set_icon(icon);
                }
            }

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
            commands::media::get_credential_status,
            commands::media::set_provider_credential,
            commands::media::delete_provider_credential,
            commands::media::list_collections_cmd,
            commands::media::get_collection_cmd,
            commands::media::create_collection_cmd,
            commands::media::update_collection_cmd,
            commands::media::delete_collection_cmd,
            commands::media::add_item_to_collection_cmd,
            commands::media::remove_item_from_collection_cmd,
            commands::media::list_collection_items_cmd,
            commands::media::list_games_cmd,
            commands::media::get_game_cmd,
            commands::media::create_game_cmd,
            commands::media::update_game_cmd,
            commands::media::delete_game_cmd,
            commands::media::list_game_platforms_cmd,
            commands::media::list_movies_cmd,
            commands::media::get_movie_cmd,
            commands::media::create_movie_cmd,
            commands::media::update_movie_cmd,
            commands::media::delete_movie_cmd,
            commands::media::list_series_cmd,
            commands::media::get_series_cmd,
            commands::media::create_series_cmd,
            commands::media::update_series_cmd,
            commands::media::delete_series_cmd,
            commands::media::add_series_season_cmd,
            commands::media::toggle_episode_watched_cmd,
            commands::media::list_anime_cmd,
            commands::media::get_anime_cmd,
            commands::media::create_anime_cmd,
            commands::media::update_anime_cmd,
            commands::media::delete_anime_cmd,
            commands::media::increment_anime_episode_cmd,
            commands::media::search_anime_metadata_cmd,
            commands::media::list_books_cmd,
            commands::media::get_book_cmd,
            commands::media::create_book_cmd,
            commands::media::update_book_cmd,
            commands::media::delete_book_cmd,
            commands::media::search_book_metadata_cmd,
            commands::media::search_movie_metadata_cmd,
            commands::media::get_movie_details_cmd,
            commands::media::enrich_existing_movie_cmd,
            commands::media::search_series_metadata_cmd,
            commands::media::search_game_metadata_cmd,
            commands::media::download_and_cache_artwork_cmd,
            commands::projects::list_projects_cmd,
            commands::projects::get_project_cmd,
            commands::projects::create_project_cmd,
            commands::projects::update_project_cmd,
            commands::projects::delete_project_cmd,
            commands::projects::list_project_milestones_cmd,
            commands::projects::create_project_milestone_cmd,
            commands::projects::update_project_milestone_cmd,
            commands::projects::delete_project_milestone_cmd,
            commands::projects::list_project_tasks_cmd,
            commands::projects::create_project_task_cmd,
            commands::projects::update_project_task_cmd,
            commands::projects::toggle_project_task_cmd,
            commands::projects::delete_project_task_cmd,
            commands::projects::list_project_notes_cmd,
            commands::projects::create_project_note_cmd,
            commands::projects::update_project_note_cmd,
            commands::projects::delete_project_note_cmd,
            commands::projects::list_project_links_cmd,
            commands::projects::create_project_link_cmd,
            commands::projects::delete_project_link_cmd,
            commands::repositories::register_repository_cmd,
            commands::repositories::get_repository_cmd,
            commands::repositories::list_repositories_cmd,
            commands::repositories::delete_repository_cmd,
            commands::repositories::link_project_repository_cmd,
            commands::repositories::unlink_project_repository_cmd,
            commands::repositories::list_project_repositories_cmd,
            commands::repositories::scan_local_repository_cmd,
            commands::repositories::scan_github_repository_cmd,
            commands::repositories::check_and_run_due_scans_cmd,
            commands::repositories::list_repository_scans_cmd,
            commands::repositories::list_repository_findings_cmd,
            commands::repositories::list_profile_proposals_cmd,
            commands::repositories::review_profile_proposal_cmd,
            commands::repositories::create_profile_proposal_cmd,
            commands::repositories::set_github_pat_cmd,
            commands::repositories::get_github_pat_status_cmd,
            commands::repositories::delete_github_pat_cmd,
            commands::ai::check_ollama_status_cmd,
            commands::ai::generate_project_proposals_cmd,
            commands::ai::test_ai_inference_cmd,
            commands::ai::get_ai_platform_status_cmd,
            commands::ai::classify_text_sensitivity_cmd,
            commands::ai::execute_routed_prompt_cmd,
            commands::ai::generate_ai_action_proposal_cmd,
            commands::ai::confirm_ai_action_proposal_cmd,
            commands::ai::get_openrouter_config_cmd,
            commands::ai::set_openrouter_config_cmd,
            commands::ideas::create_idea_cmd,
            commands::ideas::get_idea_cmd,
            commands::ideas::list_ideas_cmd,
            commands::ideas::update_idea_cmd,
            commands::ideas::delete_idea_cmd,
            commands::ideas::analyze_idea_overlap_cmd,
            commands::ideas::get_latest_idea_analysis_cmd,
            commands::ideas::list_idea_analyses_cmd,
            commands::ideas::review_idea_analysis_cmd,
            commands::ideas::compare_projects_cmd,
            commands::ideas::compare_project_against_all_cmd,
            commands::sync::sync_now,
            commands::sync::get_sync_status,
            commands::sync::get_sync_bridge_config_cmd,
            commands::sync::save_sync_bridge_config_cmd,
            commands::sync::delete_sync_bridge_config_cmd,
            commands::sync::list_sync_inbox,
            commands::sync::update_sync_inbox_item,
            commands::sync::clear_inbox_history,
            commands::sync::auto_sort_inbox,
            commands::sync::convert_capture_to_entity,
            commands::sync::sync_entities_now,
            commands::sync::list_sync_conflicts,
            commands::sync::resolve_sync_conflict,
            commands::sync::list_sync_outbox,
            commands::backup::create_database_backup_cmd,
            commands::backup::restore_database_from_backup_cmd,
            commands::backup::export_full_library_json_cmd,
            commands::backup::import_full_library_json_cmd,
            commands::backup::export_library_csv_cmd,
            commands::backup::import_library_csv_cmd,
            commands::backup::run_database_integrity_check_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
