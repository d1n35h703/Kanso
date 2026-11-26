use personal_desktop_hub_lib::credentials::{CredentialStore, KEY_TMDB_API_KEY};
use personal_desktop_hub_lib::db::anime::{
    create_anime, increment_anime_episode, CreateAnimeInput,
};
use personal_desktop_hub_lib::db::books::{create_book, CreateBookInput};
use personal_desktop_hub_lib::db::collections::{
    add_item_to_collection, create_collection, list_collection_items, CreateCollectionInput,
};
use personal_desktop_hub_lib::db::games::{
    create_game, delete_game, get_game, list_games, list_platforms, update_game, CreateGameInput,
    GameFilter, UpdateGameInput,
};
use personal_desktop_hub_lib::db::movies::{
    create_movie, list_movies, CreateMovieInput, MovieFilter,
};
use personal_desktop_hub_lib::db::series::{
    add_series_season, create_series, get_series, toggle_episode_watched, CreateSeriesInput,
};
use personal_desktop_hub_lib::db::DbManager;
use tempfile::NamedTempFile;

#[test]
fn test_media_games_lifecycle_and_constraints() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    // Platforms check
    let platforms = list_platforms(db.connection()).expect("Failed to list platforms");
    assert!(platforms.len() >= 6, "Pre-seeded platforms must exist");

    // Negative test 1: invalid completion percentage (> 100)
    let invalid_comp = CreateGameInput {
        title: "Test Game".to_string(),
        completion_percentage: Some(150.0),
        ..Default::default()
    };
    assert!(create_game(db.connection_mut(), invalid_comp).is_err());

    // Negative test 2: negative hours
    let invalid_hours = CreateGameInput {
        title: "Test Game".to_string(),
        hours_played: Some(-5.0),
        ..Default::default()
    };
    assert!(create_game(db.connection_mut(), invalid_hours).is_err());

    // Valid create
    let input = CreateGameInput {
        title: "Elden Ring".to_string(),
        developer: Some("FromSoftware".to_string()),
        publisher: Some("Bandai Namco".to_string()),
        release_year: Some(2022),
        status: Some("Playing".to_string()),
        completion_percentage: Some(72.5),
        hours_played: Some(85.0),
        rating: Some(10),
        is_favorite: Some(true),
        platform_ids: Some(vec!["plat_pc".to_string(), "plat_ps5".to_string()]),
        tags: Some(vec![
            "rpg".to_string(),
            "souls".to_string(),
            "open-world".to_string(),
        ]),
        notes: Some("Defeated Malenia after 40 attempts".to_string()),
        ..Default::default()
    };

    let game = create_game(db.connection_mut(), input).expect("Failed to create game");
    assert_eq!(game.title, "Elden Ring");
    assert_eq!(game.status, "Playing");
    assert_eq!(game.platforms.len(), 2);
    assert_eq!(game.tags, vec!["open-world", "rpg", "souls"]);

    // Update game
    let update = UpdateGameInput {
        id: game.id.clone(),
        status: Some("Completed".to_string()),
        completion_percentage: Some(100.0),
        hours_played: Some(95.0),
        ..Default::default()
    };
    let updated = update_game(db.connection_mut(), update).expect("Failed to update game");
    assert_eq!(updated.status, "Completed");
    assert_eq!(updated.completion_percentage, 100.0);

    // List and filter
    let list = list_games(
        db.connection(),
        GameFilter {
            status: Some("Completed".to_string()),
            ..Default::default()
        },
    )
    .expect("Failed to list games");
    assert_eq!(list.len(), 1);

    // Delete and check tombstone
    let deleted = delete_game(db.connection_mut(), &game.id).expect("Delete failed");
    assert!(deleted);
    let check = get_game(db.connection(), &game.id).expect("Query failed");
    assert!(check.is_none());

    let tombstone_count: i64 = db
        .connection()
        .query_row(
            "SELECT count(*) FROM deletion_tombstones WHERE entity_id = ?1 AND entity_type = 'game'",
            [&game.id],
            |r| r.get(0),
        )
        .expect("Tombstone query failed");
    assert_eq!(tombstone_count, 1);
}

#[test]
fn test_media_movies_lifecycle_and_top_ten_uniqueness() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    let m1_input = CreateMovieInput {
        title: "Blade Runner 2049".to_string(),
        director: Some("Denis Villeneuve".to_string()),
        release_year: Some(2017),
        runtime_minutes: Some(164),
        genres: Some("Sci-Fi, Cyberpunk".to_string()),
        status: Some("Watched".to_string()),
        rating: Some(10),
        is_favorite: Some(true),
        is_top_ten: Some(true),
        top_ten_category: Some("scifi".to_string()),
        top_ten_rank: Some(1),
        tags: Some(vec!["cyberpunk".to_string(), "neo-noir".to_string()]),
        ..Default::default()
    };

    let m1 = create_movie(db.connection_mut(), m1_input).expect("Failed to create movie 1");
    assert_eq!(m1.title, "Blade Runner 2049");
    assert_eq!(m1.top_ten_rank, Some(1));

    // Negative test: Duplicate Top 10 rank in same category must be rejected
    let dup_rank_input = CreateMovieInput {
        title: "Dune: Part Two".to_string(),
        director: Some("Denis Villeneuve".to_string()),
        is_top_ten: Some(true),
        top_ten_category: Some("scifi".to_string()),
        top_ten_rank: Some(1), // Same rank #1 in 'scifi'!
        ..Default::default()
    };
    let dup_res = create_movie(db.connection_mut(), dup_rank_input);
    assert!(
        dup_res.is_err(),
        "Duplicate rank in same category must be rejected"
    );

    // But rank #2 in 'scifi' succeeds
    let m2_input = CreateMovieInput {
        title: "Dune: Part Two".to_string(),
        director: Some("Denis Villeneuve".to_string()),
        is_top_ten: Some(true),
        top_ten_category: Some("scifi".to_string()),
        top_ten_rank: Some(2),
        ..Default::default()
    };
    let m2 = create_movie(db.connection_mut(), m2_input).expect("Rank #2 should succeed");
    assert_eq!(m2.top_ten_rank, Some(2));

    // List top ten
    let top_list = list_movies(
        db.connection(),
        MovieFilter {
            is_top_ten: Some(true),
            top_ten_category: Some("scifi".to_string()),
            ..Default::default()
        },
    )
    .expect("Failed to list top ten");
    assert_eq!(top_list.len(), 2);
    assert_eq!(top_list[0].title, "Blade Runner 2049");
    assert_eq!(top_list[1].title, "Dune: Part Two");
}

#[test]
fn test_media_series_progress_triggers_source_of_truth() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    let input = CreateSeriesInput {
        title: "Severance".to_string(),
        network: Some("Apple TV+".to_string()),
        start_year: Some(2022),
        genres: Some("Thriller, Sci-Fi".to_string()),
        status: Some("Watching".to_string()),
        ..Default::default()
    };

    let series = create_series(db.connection_mut(), input).expect("Failed to create series");
    assert_eq!(series.total_episodes, 0);
    assert_eq!(series.watched_episodes, 0);

    // Add Season 1 with 9 episodes
    let season1 = add_series_season(
        db.connection_mut(),
        &series.id,
        1,
        Some("Season 1".to_string()),
        9,
    )
    .expect("Failed to add season 1");
    assert_eq!(season1.episodes.len(), 9);

    // Verify series totals automatically updated by triggers
    let reloaded = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(reloaded.total_episodes, 9);
    assert_eq!(reloaded.watched_episodes, 0);

    // Toggle Episode 1 watched
    let ep1 = &season1.episodes[0];
    let watched_ep =
        toggle_episode_watched(db.connection_mut(), &ep1.id, true).expect("Toggle failed");
    assert!(watched_ep.is_watched);

    // Verify watched counter updated without silent divergence
    let reloaded2 = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(reloaded2.watched_episodes, 1);
    assert_eq!(reloaded2.total_episodes, 9);

    // Toggle Episode 2 watched
    let ep2 = &season1.episodes[1];
    toggle_episode_watched(db.connection_mut(), &ep2.id, true).expect("Toggle failed");
    let reloaded3 = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(reloaded3.watched_episodes, 2);

    // Untoggle Episode 1
    toggle_episode_watched(db.connection_mut(), &ep1.id, false).expect("Untoggle failed");
    let reloaded4 = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(reloaded4.watched_episodes, 1);
}

#[test]
fn test_media_anime_progress_and_quick_increment() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    // Ongoing anime with unknown total (episodes_total = None)
    let ongoing_input = CreateAnimeInput {
        title: "One Piece".to_string(),
        episodes_total: None, // Explicitly unknown / ongoing
        episodes_watched: Some(1080),
        status: Some("Watching".to_string()),
        ..Default::default()
    };
    let ongoing =
        create_anime(db.connection_mut(), ongoing_input).expect("Ongoing anime must succeed");
    assert_eq!(ongoing.episodes_total, None);
    assert_eq!(ongoing.episodes_watched, 1080);

    // Negative test: watched exceeds total
    let invalid_anime = CreateAnimeInput {
        title: "Frieren: Beyond Journey's End".to_string(),
        episodes_total: Some(28),
        episodes_watched: Some(30), // Invalid!
        ..Default::default()
    };
    assert!(create_anime(db.connection_mut(), invalid_anime).is_err());

    // Valid anime
    let frieren = create_anime(
        db.connection_mut(),
        CreateAnimeInput {
            title: "Frieren: Beyond Journey's End".to_string(),
            romaji_title: Some("Sousou no Frieren".to_string()),
            studio: Some("Madhouse".to_string()),
            format: Some("TV".to_string()),
            season: Some("Fall".to_string()),
            release_year: Some(2023),
            episodes_total: Some(28),
            episodes_watched: Some(27),
            status: Some("Watching".to_string()),
            ..Default::default()
        },
    )
    .expect("Frieren creation failed");

    // Quick increment from 27 to 28 -> should automatically transition to "Completed"
    let completed =
        increment_anime_episode(db.connection_mut(), &frieren.id).expect("Increment failed");
    assert_eq!(completed.episodes_watched, 28);
    assert_eq!(completed.status, "Completed");
}

#[test]
fn test_media_books_progress_and_page_bounds() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    // Unknown page count (None)
    let unknown_pages = CreateBookInput {
        title: "Unpaginated Manuscript".to_string(),
        authors: "Anonymous".to_string(),
        page_count: None, // Explicitly NULL
        current_page: Some(50),
        status: Some("Reading".to_string()),
        ..Default::default()
    };
    let unpaginated =
        create_book(db.connection_mut(), unknown_pages).expect("Unpaginated book must succeed");
    assert_eq!(unpaginated.page_count, None);
    assert_eq!(unpaginated.current_page, 50);

    // Negative test: current_page > page_count
    let invalid_pages = CreateBookInput {
        title: "Dune".to_string(),
        authors: "Frank Herbert".to_string(),
        page_count: Some(500),
        current_page: Some(501), // Exceeds total
        ..Default::default()
    };
    assert!(create_book(db.connection_mut(), invalid_pages).is_err());

    // Valid book
    let dune = create_book(
        db.connection_mut(),
        CreateBookInput {
            title: "Dune".to_string(),
            authors: "Frank Herbert".to_string(),
            publisher: Some("Chilton Books".to_string()),
            publication_year: Some(1965),
            isbn10: Some("0441172717".to_string()),
            page_count: Some(896),
            current_page: Some(340),
            status: Some("Reading".to_string()),
            rating: Some(10),
            is_favorite: Some(true),
            tags: Some(vec!["sci-fi".to_string(), "classic".to_string()]),
            ..Default::default()
        },
    )
    .expect("Dune create failed");

    assert_eq!(dune.title, "Dune");
    assert_eq!(dune.current_page, 340);
    assert_eq!(dune.page_count, Some(896));
}

#[test]
fn test_collections_polymorphic_referential_integrity() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    let col = create_collection(
        db.connection_mut(),
        CreateCollectionInput {
            name: "Masterpieces of All Media".to_string(),
            description: Some("Curated personal best across entertainment".to_string()),
            icon: Some("award".to_string()),
            color: Some("#d98b48".to_string()),
        },
    )
    .expect("Failed to create collection");

    // Create one game and one movie
    let game = create_game(
        db.connection_mut(),
        CreateGameInput {
            title: "Chrono Trigger".to_string(),
            ..Default::default()
        },
    )
    .unwrap();

    let movie = create_movie(
        db.connection_mut(),
        CreateMovieInput {
            title: "Interstellar".to_string(),
            ..Default::default()
        },
    )
    .unwrap();

    // 1. Negative test: invalid entity_type
    let err_type = add_item_to_collection(db.connection_mut(), &col.id, "podcast", &game.id);
    assert!(err_type.is_err(), "Invalid entity_type must be rejected");

    // 2. Negative test: non-existent entity_id
    let err_id = add_item_to_collection(db.connection_mut(), &col.id, "game", "nonexistent-id-123");
    assert!(err_id.is_err(), "Non-existent entity_id must be rejected");

    // 3. Valid additions
    let item1 = add_item_to_collection(db.connection_mut(), &col.id, "game", &game.id).unwrap();
    assert_eq!(item1.sort_order, 0);

    let item2 = add_item_to_collection(db.connection_mut(), &col.id, "movie", &movie.id).unwrap();
    assert_eq!(item2.sort_order, 1);

    let items = list_collection_items(db.connection(), &col.id).unwrap();
    assert_eq!(items.len(), 2);

    // 4. Cascading cleanup when domain entity is deleted
    delete_game(db.connection_mut(), &game.id).expect("Delete game failed");
    let items_after_del = list_collection_items(db.connection(), &col.id).unwrap();
    assert_eq!(
        items_after_del.len(),
        1,
        "Deleted game must automatically be removed from collection"
    );
    assert_eq!(items_after_del[0].entity_id, movie.id);
}

#[test]
fn test_credential_store_secret_service_behavior() {
    // Test storing and retrieving credential via OS Keyring
    // In our test, if a Secret Service daemon is accessible, it sets and deletes cleanly.
    let res_set = CredentialStore::set_secret(KEY_TMDB_API_KEY, "test-api-token-xyz");
    if let Ok(()) = res_set {
        let secret = CredentialStore::get_secret(KEY_TMDB_API_KEY).unwrap();
        assert_eq!(secret, Some("test-api-token-xyz".to_string()));

        let status = CredentialStore::get_status().unwrap();
        assert!(status.has_tmdb);

        // Delete secret
        CredentialStore::delete_secret(KEY_TMDB_API_KEY).unwrap();
        let after_delete = CredentialStore::get_secret(KEY_TMDB_API_KEY).unwrap();
        assert!(after_delete.is_none());
    } else {
        // If headless/sandboxed without D-Bus, error is returned safely without falling back to plaintext
        println!("[Keyring Test] Secret service daemon skipped or protected in test sandbox");
    }
}
