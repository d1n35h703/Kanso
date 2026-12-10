use crate::credentials::{CredentialStatus, CredentialStore};
use crate::db::anime::{
    create_anime, delete_anime, get_anime, increment_anime_episode, list_anime, update_anime,
    AnimeFilter, AnimeRecord, CreateAnimeInput, UpdateAnimeInput,
};
use crate::db::books::{
    create_book, delete_book, get_book, list_books, update_book, BookFilter, BookRecord,
    CreateBookInput, UpdateBookInput,
};
use crate::db::collections::{
    add_item_to_collection, create_collection, delete_collection, get_collection,
    list_collection_items, list_collections, remove_item_from_collection, update_collection,
    CollectionItemRecord, CollectionRecord, CreateCollectionInput, UpdateCollectionInput,
};
use crate::db::games::{
    create_game, delete_game, get_game, list_games, list_platforms, update_game, CreateGameInput,
    GameFilter, GameRecord, PlatformRecord, UpdateGameInput,
};
use crate::db::movies::{
    create_movie, delete_movie, get_movie, list_movies, update_movie, CreateMovieInput,
    MovieFilter, MovieRecord, UpdateMovieInput,
};
use crate::db::series::{
    add_series_season, create_series, delete_series, get_series, list_series,
    toggle_episode_watched, update_series, CreateSeriesInput, SeriesEpisodeRecord, SeriesFilter,
    SeriesRecord, SeriesSeasonRecord, UpdateSeriesInput,
};
use crate::metadata::{
    enrich_entity_data, enrich_movie_details, search_anilist, search_openlibrary,
    AnimeMetadataItem, ArtworkDownloader, BookMetadataItem, GameMetadataItem, MovieDetails,
    MovieMetadataItem, SeriesMetadataItem, SteamService, TmdbService,
};
use crate::state::AppState;
use tauri::State;

// ============================================================================
// Credentials Commands
// ============================================================================

#[tauri::command]
pub fn get_credential_status() -> Result<CredentialStatus, String> {
    CredentialStore::get_status().map_err(|e| e.to_string())
}

const ALLOWED_PROVIDER_CREDENTIAL_KEYS: &[&str] = &[
    "tmdb_api_key",
    "igdb_client_id",
    "igdb_client_secret",
    "steam_api_key",
    "openrouter_api_key",
];

fn validate_provider_credential_key(key: &str) -> Result<&str, String> {
    let trimmed = key.trim();
    if ALLOWED_PROVIDER_CREDENTIAL_KEYS.contains(&trimmed) {
        Ok(trimmed)
    } else {
        Err(format!(
            "Unsupported or restricted provider credential key: '{}'",
            trimmed
        ))
    }
}

#[tauri::command]
pub fn set_provider_credential(key: String, secret: String) -> Result<(), String> {
    let valid_key = validate_provider_credential_key(&key)?;
    CredentialStore::set_secret(valid_key, &secret).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_provider_credential(key: String) -> Result<(), String> {
    let valid_key = validate_provider_credential_key(&key)?;
    CredentialStore::delete_secret(valid_key).map_err(|e| e.to_string())
}

// ============================================================================
// Collections Commands
// ============================================================================

#[tauri::command]
pub fn list_collections_cmd(state: State<'_, AppState>) -> Result<Vec<CollectionRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_collections(db.connection()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_collection_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<CollectionRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_collection(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_collection_cmd(
    state: State<'_, AppState>,
    input: CreateCollectionInput,
) -> Result<CollectionRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_collection(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_collection_cmd(
    state: State<'_, AppState>,
    input: UpdateCollectionInput,
) -> Result<CollectionRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_collection(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_collection_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_collection(db.connection_mut(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_item_to_collection_cmd(
    state: State<'_, AppState>,
    collection_id: String,
    entity_type: String,
    entity_id: String,
) -> Result<CollectionItemRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    add_item_to_collection(
        db.connection_mut(),
        &collection_id,
        &entity_type,
        &entity_id,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_item_from_collection_cmd(
    state: State<'_, AppState>,
    collection_id: String,
    entity_type: String,
    entity_id: String,
) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    remove_item_from_collection(
        db.connection_mut(),
        &collection_id,
        &entity_type,
        &entity_id,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_collection_items_cmd(
    state: State<'_, AppState>,
    collection_id: String,
) -> Result<Vec<CollectionItemRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_collection_items(db.connection(), &collection_id).map_err(|e| e.to_string())
}

// ============================================================================
// Games Commands
// ============================================================================

#[tauri::command]
pub fn list_games_cmd(
    state: State<'_, AppState>,
    filter: Option<GameFilter>,
) -> Result<Vec<GameRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_games(db.connection(), filter.unwrap_or_default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_game_cmd(state: State<'_, AppState>, id: String) -> Result<Option<GameRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_game(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_game_cmd(
    state: State<'_, AppState>,
    input: CreateGameInput,
) -> Result<GameRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_game(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_game_cmd(
    state: State<'_, AppState>,
    input: UpdateGameInput,
) -> Result<GameRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_game(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_game_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_game(db.connection_mut(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_game_platforms_cmd(state: State<'_, AppState>) -> Result<Vec<PlatformRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_platforms(db.connection()).map_err(|e| e.to_string())
}

// ============================================================================
// Movies Commands
// ============================================================================

#[tauri::command]
pub fn list_movies_cmd(
    state: State<'_, AppState>,
    filter: Option<MovieFilter>,
) -> Result<Vec<MovieRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_movies(db.connection(), filter.unwrap_or_default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_movie_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<MovieRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_movie(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_movie_cmd(
    state: State<'_, AppState>,
    input: CreateMovieInput,
) -> Result<MovieRecord, String> {
    let openrouter = crate::commands::ai::resolve_openrouter_client(&state)
        .ok()
        .flatten();
    let mut enriched_input = input;
    if let Ok(mut entity_data) = serde_json::to_value(&enriched_input) {
        enrich_entity_data("movie", &mut entity_data, openrouter.as_ref()).await;
        if let Ok(updated) = serde_json::from_value::<CreateMovieInput>(entity_data) {
            enriched_input = updated;
        }
    }

    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_movie(db.connection_mut(), enriched_input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_movie_cmd(
    state: State<'_, AppState>,
    input: UpdateMovieInput,
) -> Result<MovieRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_movie(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_movie_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_movie(db.connection_mut(), &id).map_err(|e| e.to_string())
}

// ============================================================================
// Series Commands
// ============================================================================

#[tauri::command]
pub fn list_series_cmd(
    state: State<'_, AppState>,
    filter: Option<SeriesFilter>,
) -> Result<Vec<SeriesRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_series(db.connection(), filter.unwrap_or_default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_series_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<SeriesRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_series(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_series_cmd(
    state: State<'_, AppState>,
    input: CreateSeriesInput,
) -> Result<SeriesRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_series(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_series_cmd(
    state: State<'_, AppState>,
    input: UpdateSeriesInput,
) -> Result<SeriesRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_series(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_series_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_series(db.connection_mut(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_series_season_cmd(
    state: State<'_, AppState>,
    series_id: String,
    season_number: i64,
    title: Option<String>,
    episode_count: i64,
) -> Result<SeriesSeasonRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    add_series_season(
        db.connection_mut(),
        &series_id,
        season_number,
        title,
        episode_count,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_episode_watched_cmd(
    state: State<'_, AppState>,
    episode_id: String,
    is_watched: bool,
) -> Result<SeriesEpisodeRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    toggle_episode_watched(db.connection_mut(), &episode_id, is_watched).map_err(|e| e.to_string())
}

// ============================================================================
// Anime Commands
// ============================================================================

#[tauri::command]
pub fn list_anime_cmd(
    state: State<'_, AppState>,
    filter: Option<AnimeFilter>,
) -> Result<Vec<AnimeRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_anime(db.connection(), filter.unwrap_or_default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_anime_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<AnimeRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_anime(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_anime_cmd(
    state: State<'_, AppState>,
    input: CreateAnimeInput,
) -> Result<AnimeRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_anime(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_anime_cmd(
    state: State<'_, AppState>,
    input: UpdateAnimeInput,
) -> Result<AnimeRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_anime(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_anime_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_anime(db.connection_mut(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn increment_anime_episode_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<AnimeRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    increment_anime_episode(db.connection_mut(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_anime_metadata_cmd(query: String) -> Result<Vec<AnimeMetadataItem>, String> {
    search_anilist(&query).await.map_err(|e| e.to_string())
}

// ============================================================================
// Books Commands
// ============================================================================

#[tauri::command]
pub fn list_books_cmd(
    state: State<'_, AppState>,
    filter: Option<BookFilter>,
) -> Result<Vec<BookRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_books(db.connection(), filter.unwrap_or_default()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_book_cmd(state: State<'_, AppState>, id: String) -> Result<Option<BookRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_book(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_book_cmd(
    state: State<'_, AppState>,
    input: CreateBookInput,
) -> Result<BookRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    create_book(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_book_cmd(
    state: State<'_, AppState>,
    input: UpdateBookInput,
) -> Result<BookRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_book(db.connection_mut(), input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_book_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_book(db.connection_mut(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_book_metadata_cmd(query: String) -> Result<Vec<BookMetadataItem>, String> {
    search_openlibrary(&query).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_movie_metadata_cmd(query: String) -> Result<Vec<MovieMetadataItem>, String> {
    TmdbService::search_movies(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_movie_details_cmd(
    state: State<'_, AppState>,
    tmdb_id: i64,
) -> Result<MovieDetails, String> {
    crate::metadata::wait_for_rate_limit("tmdb").await;
    let mut details = TmdbService::get_movie_details(tmdb_id)
        .await
        .map_err(|e| e.to_string())?;
    let openrouter = crate::commands::ai::resolve_openrouter_client(&state)
        .ok()
        .flatten();
    enrich_movie_details(&mut details, openrouter.as_ref()).await;
    Ok(details)
}

#[tauri::command]
pub async fn enrich_existing_movie_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<MovieRecord, String> {
    let existing = {
        let db = state
            .db
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        get_movie(db.connection(), &id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Movie not found: {}", id))?
    };

    let openrouter = crate::commands::ai::resolve_openrouter_client(&state)
        .ok()
        .flatten();

    let mut entity_data = serde_json::json!({
        "title": existing.title,
        "remote_artwork_url": existing.remote_artwork_url,
        "remote_backdrop_url": existing.remote_backdrop_url,
        "director": existing.director,
        "release_year": existing.release_year,
        "runtime_minutes": existing.runtime_minutes,
        "genres": existing.genres,
        "cast_summary": existing.cast_summary,
        "notes": existing.notes,
    });

    enrich_entity_data("movie", &mut entity_data, openrouter.as_ref()).await;

    let update_input = UpdateMovieInput {
        id: existing.id,
        remote_artwork_url: entity_data
            .get("remote_artwork_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        remote_backdrop_url: entity_data
            .get("remote_backdrop_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        director: entity_data
            .get("director")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        release_year: entity_data.get("release_year").and_then(|v| v.as_i64()),
        runtime_minutes: entity_data.get("runtime_minutes").and_then(|v| v.as_i64()),
        genres: entity_data
            .get("genres")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        cast_summary: entity_data
            .get("cast_summary")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        notes: entity_data
            .get("notes")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        ..Default::default()
    };

    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    update_movie(db.connection_mut(), update_input).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_series_metadata_cmd(query: String) -> Result<Vec<SeriesMetadataItem>, String> {
    TmdbService::search_series(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_game_metadata_cmd(query: String) -> Result<Vec<GameMetadataItem>, String> {
    SteamService::search_games(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_and_cache_artwork_cmd(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
    remote_url: String,
    provider: Option<String>,
) -> Result<String, String> {
    // Verify target entity exists BEFORE downloading artwork to avoid orphaned cached files
    {
        let db = state
            .db
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let exists = crate::db::batch::media_entity_exists(db.connection(), &entity_type, &entity_id)
            .map_err(|e| e.to_string())?;
        if !exists {
            return Err(format!("Media entity {}/{} not found", entity_type, entity_id));
        }
    }

    let artwork_dir = state
        .db_path
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join("artwork");

    let (relative_path, _) =
        ArtworkDownloader::download_and_cache(&remote_url, &artwork_dir, false)
            .await
            .map_err(|e| e.to_string())?;

    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    let provider_name = provider.unwrap_or_else(|| "manual".to_string());

    crate::db::batch::update_media_artwork(
        db.connection_mut(),
        &entity_type,
        &entity_id,
        &relative_path,
        &remote_url,
        &provider_name,
    )
    .map_err(|e| e.to_string())?;

    Ok(relative_path)
}
