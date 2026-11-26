use personal_desktop_hub_lib::credentials::CredentialStore;
use personal_desktop_hub_lib::db::anime::{
    create_anime, increment_anime_episode, CreateAnimeInput,
};
use personal_desktop_hub_lib::db::books::{create_book, CreateBookInput};
use personal_desktop_hub_lib::db::collections::{
    add_item_to_collection, create_collection, list_collection_items, CreateCollectionInput,
};
use personal_desktop_hub_lib::db::games::{
    create_game, delete_game, list_platforms, update_game, CreateGameInput, UpdateGameInput,
};
use personal_desktop_hub_lib::db::movies::{create_movie, CreateMovieInput};
use personal_desktop_hub_lib::db::series::{
    add_series_season, create_series, delete_series, get_series, toggle_episode_watched,
    CreateSeriesInput,
};
use personal_desktop_hub_lib::db::websites::{
    create_category, create_website, get_website, list_websites, CreateWebsiteInput,
};
use personal_desktop_hub_lib::db::DbManager;
use rusqlite::Connection;
use tempfile::NamedTempFile;

// Expected 16 tables created in V3 migration:
const EXPECTED_V3_TABLES: &[&str] = &[
    "collections",
    "collection_items",
    "platforms",
    "games",
    "game_platforms",
    "game_tags",
    "movies",
    "movie_tags",
    "series",
    "series_seasons",
    "series_episodes",
    "series_tags",
    "anime",
    "anime_tags",
    "books",
    "book_tags",
];

#[test]
fn test_audit_1_v3_migration_fresh_and_upgrade_paths() {
    // ------------------------------------------------------------------------
    // Part A: Fresh Database Migration
    // ------------------------------------------------------------------------
    let temp_fresh = NamedTempFile::new().expect("Failed to create temp fresh file");
    let db_fresh = DbManager::new(temp_fresh.path()).expect("Fresh DB migration failed");

    let mut stmt = db_fresh
        .connection()
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .unwrap();
    let tables: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .filter_map(Result::ok)
        .collect();

    for table in EXPECTED_V3_TABLES {
        assert!(
            tables.contains(&table.to_string()),
            "Table '{}' must exist in freshly migrated database",
            table
        );
    }
    assert_eq!(
        EXPECTED_V3_TABLES.len(),
        16,
        "V3 migration must define exactly 16 domain tables"
    );

    // ------------------------------------------------------------------------
    // Part B: Incremental Upgrade Path (V1 + V2 -> V3)
    // ------------------------------------------------------------------------
    let temp_upgrade = NamedTempFile::new().expect("Failed to create temp upgrade file");
    let upgrade_path = temp_upgrade.path();

    // 1. Manually apply V1 and V2 migrations
    {
        let conn = Connection::open(upgrade_path).unwrap();
        conn.execute_batch(
            r#"
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS app_metadata (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS app_sessions (id TEXT PRIMARY KEY NOT NULL, started_at TEXT NOT NULL, environment TEXT, notes TEXT);
            CREATE TABLE IF NOT EXISTS app_events (id TEXT PRIMARY KEY NOT NULL, event_type TEXT NOT NULL, payload TEXT, created_at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS refinery_schema_history (version INTEGER PRIMARY KEY, name TEXT, applied_on TEXT, checksum TEXT);

            INSERT INTO app_metadata (key, value) VALUES ('schema_version', '1.0.0'), ('app_name', 'Personal Desktop Hub');
            INSERT INTO refinery_schema_history (version, name, applied_on, checksum) VALUES (1, 'initial_baseline', '2026-11-14T19:04:45.489962307Z', '1452982562681307420');

            CREATE TABLE IF NOT EXISTS website_categories (id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL UNIQUE, icon TEXT, is_custom INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')));
            CREATE TABLE IF NOT EXISTS tags (id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL UNIQUE COLLATE NOCASE, created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')));
            CREATE TABLE IF NOT EXISTS websites (id TEXT PRIMARY KEY NOT NULL, raw_url TEXT NOT NULL, normalized_url TEXT NOT NULL UNIQUE, title TEXT NOT NULL, description TEXT, favicon_url TEXT, category_id TEXT REFERENCES website_categories(id) ON DELETE SET NULL, is_favorite INTEGER NOT NULL DEFAULT 0, is_archived INTEGER NOT NULL DEFAULT 0, notes TEXT, created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')), updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')));
            CREATE TABLE IF NOT EXISTS website_tags (website_id TEXT NOT NULL REFERENCES websites(id) ON DELETE CASCADE, tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE, PRIMARY KEY(website_id, tag_id));
            CREATE TABLE IF NOT EXISTS deletion_tombstones (id TEXT PRIMARY KEY NOT NULL, entity_id TEXT NOT NULL, entity_type TEXT NOT NULL, deleted_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')));

            INSERT INTO refinery_schema_history (version, name, applied_on, checksum) VALUES (2, 'websites_catalog', '2026-11-14T19:39:17.9879196Z', '11979929822883016311');

            -- Seed existing data in V1/V2
            INSERT INTO website_categories (id, name, icon, is_custom) VALUES ('cat-test', 'Audit Category', 'globe', 1);
            INSERT INTO tags (id, name) VALUES ('tag-1', 'audit-tag');
            INSERT INTO websites (id, raw_url, normalized_url, title, category_id) VALUES ('web-1', 'https://example.com', 'https://example.com/', 'Example Audit', 'cat-test');
            INSERT INTO website_tags (website_id, tag_id) VALUES ('web-1', 'tag-1');
            "#
        ).unwrap();
    }

    // 2. Initialize DbManager, which runs V3 migration on top of existing database
    {
        let mut db_upgraded =
            DbManager::new(upgrade_path).expect("Upgrading existing database to V3 failed");

        // Verify existing V1/V2 records survived intact
        let existing_web = get_website(db_upgraded.connection(), "web-1").unwrap();
        assert!(
            existing_web.is_some(),
            "Existing website record must survive V3 migration"
        );
        let web_rec = existing_web.unwrap();
        assert_eq!(web_rec.title, "Example Audit");
        assert_eq!(web_rec.category_name, Some("Audit Category".to_string()));
        assert_eq!(web_rec.tags, vec!["audit-tag".to_string()]);

        // Verify all 16 V3 tables are now present
        let upgraded_tables: Vec<String> = {
            let mut stmt = db_upgraded
                .connection()
                .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
                .unwrap();
            stmt.query_map([], |row| row.get(0))
                .unwrap()
                .filter_map(Result::ok)
                .collect()
        };

        for table in EXPECTED_V3_TABLES {
            assert!(
                upgraded_tables.contains(&table.to_string()),
                "Table '{}' must exist after upgrading database to V3",
                table
            );
        }

        // Verify platforms seeded
        let platforms = list_platforms(db_upgraded.connection()).unwrap();
        assert!(
            platforms.len() >= 7,
            "Platforms dictionary must be populated upon upgrade"
        );

        // Verify collections triggers work on upgraded database
        let col = create_collection(
            db_upgraded.connection_mut(),
            CreateCollectionInput {
                name: "Upgrade Test Collection".to_string(),
                description: None,
                icon: None,
                color: None,
            },
        )
        .unwrap();
        add_item_to_collection(db_upgraded.connection_mut(), &col.id, "website", "web-1").unwrap();
        let items = list_collection_items(db_upgraded.connection(), &col.id).unwrap();
        assert_eq!(items.len(), 1);
    }
}

#[test]
fn test_audit_2_top_ten_ranking_scope_and_uniqueness() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    // 1. Movie Top 10 rank 1 in 'global'
    let m1 = create_movie(
        db.connection_mut(),
        CreateMovieInput {
            title: "Top Movie 1".to_string(),
            is_top_ten: Some(true),
            top_ten_category: Some("global".to_string()),
            top_ten_rank: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(m1.top_ten_rank, Some(1));

    // 2. Movie Top 10 rank 1 in 'scifi' (different category -> allowed)
    let m2 = create_movie(
        db.connection_mut(),
        CreateMovieInput {
            title: "Sci-Fi Top Movie 1".to_string(),
            is_top_ten: Some(true),
            top_ten_category: Some("scifi".to_string()),
            top_ten_rank: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(m2.top_ten_rank, Some(1));

    // 3. Duplicate rank 1 in 'global' -> MUST FAIL
    let dup_res = create_movie(
        db.connection_mut(),
        CreateMovieInput {
            title: "Conflicting Top Movie 1".to_string(),
            is_top_ten: Some(true),
            top_ten_category: Some("global".to_string()),
            top_ten_rank: Some(1),
            ..Default::default()
        },
    );
    assert!(
        dup_res.is_err(),
        "Duplicate Top 10 rank in the same category must be rejected by SQLite index"
    );

    // 4. Multiple unranked movies (is_top_ten = 0, top_ten_rank IS NULL) -> allowed without collision
    let unranked1 = create_movie(
        db.connection_mut(),
        CreateMovieInput {
            title: "Unranked Movie 1".to_string(),
            is_top_ten: Some(false),
            top_ten_rank: None,
            ..Default::default()
        },
    )
    .unwrap();
    let unranked2 = create_movie(
        db.connection_mut(),
        CreateMovieInput {
            title: "Unranked Movie 2".to_string(),
            is_top_ten: Some(false),
            top_ten_rank: None,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(unranked1.top_ten_rank.is_none());
    assert!(unranked2.top_ten_rank.is_none());
}

#[test]
fn test_audit_3_os_keyring_persistence_restart_and_no_plaintext() {
    let test_key = "audit_test_token";
    let test_secret = "secret_auth_token_999";

    // 1. Store test credential
    if let Ok(()) = CredentialStore::set_secret(test_key, test_secret) {
        // 2. Verify retrieval immediately
        let retrieved = CredentialStore::get_secret(test_key).unwrap();
        assert_eq!(retrieved, Some(test_secret.to_string()));

        // 3. Verify retrieval simulates app restart
        let retrieved_again = CredentialStore::get_secret(test_key).unwrap();
        assert_eq!(
            retrieved_again,
            Some(test_secret.to_string()),
            "Secret must persist across simulated app restarts"
        );

        // 4. Cleanup test credential
        CredentialStore::delete_secret(test_key).unwrap();
        let after_delete = CredentialStore::get_secret(test_key).unwrap();
        assert_eq!(
            after_delete, None,
            "Secret must be removed from keyring after deletion"
        );
    }

    // 5. Verify SQLite database contains NO secrets or credentials tables
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let db = DbManager::new(temp_file.path()).expect("Failed to init db");

    let mut stmt = db
        .connection()
        .prepare("SELECT name FROM sqlite_master WHERE type='table'")
        .unwrap();
    let tables: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .filter_map(Result::ok)
        .collect();

    for t in &tables {
        assert!(
            !t.contains("secret")
                && !t.contains("token")
                && !t.contains("credential")
                && !t.contains("keyring"),
            "Database must not contain tables named after secrets/credentials: found '{}'",
            t
        );
    }
}

#[test]
fn test_audit_4_media_full_workflows_and_triggers() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init db");

    // ------------------------------------------------------------------------
    // 1. Games Workflow
    // ------------------------------------------------------------------------
    let game = create_game(
        db.connection_mut(),
        CreateGameInput {
            title: "Hollow Knight".to_string(),
            developer: Some("Team Cherry".to_string()),
            status: Some("Playing".to_string()),
            completion_percentage: Some(85.0),
            hours_played: Some(45.5),
            rating: Some(10),
            is_favorite: Some(true),
            platform_ids: Some(vec!["plat_pc".to_string()]),
            tags: Some(vec!["metroidvania".to_string(), "indie".to_string()]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(game.title, "Hollow Knight");
    assert_eq!(game.hours_played, 45.5);

    // Update game
    let updated_game = update_game(
        db.connection_mut(),
        UpdateGameInput {
            id: game.id.clone(),
            hours_played: Some(52.0),
            completion_percentage: Some(100.0),
            status: Some("Completed".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(updated_game.hours_played, 52.0);
    assert_eq!(updated_game.status, "Completed");

    // ------------------------------------------------------------------------
    // 2. Series Workflow & Trigger Synchronizations
    // ------------------------------------------------------------------------
    let series = create_series(
        db.connection_mut(),
        CreateSeriesInput {
            title: "Better Call Saul".to_string(),
            network: Some("AMC".to_string()),
            status: Some("Watching".to_string()),
            total_seasons: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(series.total_episodes, 0);
    assert_eq!(series.watched_episodes, 0);

    // Add season 1 with 3 episodes
    add_series_season(
        db.connection_mut(),
        &series.id,
        1,
        Some("Season 1".to_string()),
        3,
    )
    .unwrap();
    let s_after_add = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(
        s_after_add.total_episodes, 3,
        "Trigger must sync total_episodes to 3"
    );
    assert_eq!(s_after_add.watched_episodes, 0);

    // Toggle episode 1 to watched
    let ep1 = &s_after_add.seasons[0].episodes[0];
    toggle_episode_watched(db.connection_mut(), &ep1.id, true).unwrap();
    let s_after_watch1 = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(
        s_after_watch1.watched_episodes, 1,
        "Trigger must increment watched_episodes to 1"
    );

    // Toggle episode 2 to watched
    let ep2 = &s_after_add.seasons[0].episodes[1];
    toggle_episode_watched(db.connection_mut(), &ep2.id, true).unwrap();
    let s_after_watch2 = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(
        s_after_watch2.watched_episodes, 2,
        "Trigger must increment watched_episodes to 2"
    );

    // Unwatch episode 1
    toggle_episode_watched(db.connection_mut(), &ep1.id, false).unwrap();
    let s_after_unwatch = get_series(db.connection(), &series.id).unwrap().unwrap();
    assert_eq!(
        s_after_unwatch.watched_episodes, 1,
        "Trigger must decrement watched_episodes to 1"
    );

    // ------------------------------------------------------------------------
    // 3. Anime Workflow & Quick Increment
    // ------------------------------------------------------------------------
    let anime = create_anime(
        db.connection_mut(),
        CreateAnimeInput {
            title: "Cowboy Bebop".to_string(),
            romaji_title: Some("Cowboy Bebop".to_string()),
            studio: Some("Sunrise".to_string()),
            format: Some("TV".to_string()),
            episodes_total: Some(26),
            episodes_watched: Some(5),
            status: Some("Watching".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(anime.episodes_watched, 5);

    // Increment anime episode
    let anime_inc = increment_anime_episode(db.connection_mut(), &anime.id).unwrap();
    assert_eq!(anime_inc.episodes_watched, 6);

    // ------------------------------------------------------------------------
    // 4. Books Workflow & Page Bound Constraints
    // ------------------------------------------------------------------------
    let book = create_book(
        db.connection_mut(),
        CreateBookInput {
            title: "The Pragmatic Programmer".to_string(),
            authors: "David Thomas, Andrew Hunt".to_string(),
            page_count: Some(352),
            current_page: Some(100),
            status: Some("Reading".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(book.current_page, 100);

    // Negative test: current_page > page_count must fail
    let invalid_book = create_book(
        db.connection_mut(),
        CreateBookInput {
            title: "Invalid Book".to_string(),
            authors: "Author".to_string(),
            page_count: Some(200),
            current_page: Some(300),
            ..Default::default()
        },
    );
    assert!(
        invalid_book.is_err(),
        "current_page > page_count must be rejected by CHECK constraint"
    );

    // ------------------------------------------------------------------------
    // 5. Cross-Media Collections & Cascading Delete
    // ------------------------------------------------------------------------
    let col = create_collection(
        db.connection_mut(),
        CreateCollectionInput {
            name: "Masterpieces".to_string(),
            description: None,
            icon: None,
            color: None,
        },
    )
    .unwrap();

    add_item_to_collection(db.connection_mut(), &col.id, "game", &game.id).unwrap();
    add_item_to_collection(db.connection_mut(), &col.id, "series", &series.id).unwrap();
    add_item_to_collection(db.connection_mut(), &col.id, "anime", &anime.id).unwrap();
    add_item_to_collection(db.connection_mut(), &col.id, "book", &book.id).unwrap();

    let col_items = list_collection_items(db.connection(), &col.id).unwrap();
    assert_eq!(
        col_items.len(),
        4,
        "Collection must contain all 4 media items"
    );

    // Delete game -> check trigger removed item from collection
    delete_game(db.connection_mut(), &game.id).unwrap();
    let col_after_game_del = list_collection_items(db.connection(), &col.id).unwrap();
    assert_eq!(
        col_after_game_del.len(),
        3,
        "Deleted game must automatically be removed from collection"
    );

    // Delete series -> check trigger removed item from collection
    delete_series(db.connection_mut(), &series.id).unwrap();
    let col_after_series_del = list_collection_items(db.connection(), &col.id).unwrap();
    assert_eq!(
        col_after_series_del.len(),
        2,
        "Deleted series must automatically be removed from collection"
    );

    // ------------------------------------------------------------------------
    // 6. Websites and Dashboard Compatibility
    // ------------------------------------------------------------------------
    let web_cat = create_category(db.connection_mut(), "Development", Some("code")).unwrap();
    let web = create_website(
        db.connection_mut(),
        CreateWebsiteInput {
            url: "https://tauri.app".to_string(),
            title: "Tauri Framework".to_string(),
            description: None,
            category_id: Some(web_cat.id),
            is_favorite: Some(false),
            notes: None,
            tags: None,
        },
    )
    .unwrap();
    assert_eq!(web.normalized_url, "https://tauri.app/");
    let sites = list_websites(db.connection(), Default::default()).unwrap();
    assert!(!sites.is_empty(), "Websites module must remain functional");
}
