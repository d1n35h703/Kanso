use personal_desktop_hub_lib::db::anime::{
    create_anime, delete_anime, increment_anime_episode, update_anime, CreateAnimeInput,
    UpdateAnimeInput,
};
use personal_desktop_hub_lib::db::books::{
    create_book, delete_book, update_book, CreateBookInput, UpdateBookInput,
};
use personal_desktop_hub_lib::db::games::{
    create_game, delete_game, update_game, CreateGameInput, UpdateGameInput,
};
use personal_desktop_hub_lib::db::ideas::{
    create_idea, delete_idea, update_idea, CreateIdeaInput, UpdateIdeaInput,
};
use personal_desktop_hub_lib::db::movies::{
    create_movie, delete_movie, update_movie, CreateMovieInput, UpdateMovieInput,
};
use personal_desktop_hub_lib::db::projects::{
    create_project, delete_project, update_project, CreateProjectInput, UpdateProjectInput,
};
use personal_desktop_hub_lib::db::series::{
    add_series_season, create_series, delete_series, toggle_episode_watched, update_series,
    CreateSeriesInput, UpdateSeriesInput,
};
use personal_desktop_hub_lib::db::sync_outbox::{
    compute_sync_hash, get_entity_sync_state, list_outbox, to_canonical_json_string, OutboxStatus,
};
use personal_desktop_hub_lib::db::websites::{
    create_website, delete_website, update_website, CreateWebsiteInput, UpdateWebsiteInput,
};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::sync::{CaptureDto, SyncEngine};
use rusqlite::params;
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

#[test]
fn test_01_v7_migration_fresh_and_legacy_upgrades() {
    let temp_dir = tempdir().unwrap();

    // 1. Fresh Database
    let fresh_path = temp_dir.path().join("fresh.db");
    {
        let db = DbManager::new(&fresh_path).expect("Failed to initialize fresh database");
        let conn = db.connection();

        let table_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('entity_sync_state', 'sync_outbox', 'sync_conflicts')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            table_count, 3,
            "Fresh DB must have entity_sync_state, sync_outbox, and sync_conflicts"
        );

        let device_id: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'client_device_id'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            !device_id.trim().is_empty(),
            "client_device_id must be populated"
        );
        assert!(
            Uuid::parse_str(&device_id).is_ok(),
            "client_device_id must be a valid UUID v4"
        );

        let cursor_val: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'last_remote_mutation_seq'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            cursor_val, "0",
            "last_remote_mutation_seq must default to 0"
        );
    }

    // 2. Upgraded Database from V1..V6
    let upgrade_path = temp_dir.path().join("upgrade.db");
    {
        let conn = rusqlite::Connection::open(&upgrade_path).unwrap();
        conn.execute_batch(include_str!("../migrations/V1__initial_baseline.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V2__websites_catalog.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V3__media_libraries.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V4__projects_and_ideas.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V5__sync_inbox_and_state.sql"))
            .unwrap();
        conn.execute_batch(include_str!(
            "../migrations/V6__sync_inbox_conversion_tracking.sql"
        ))
        .unwrap();

        // Seed refinery history 1..6
        conn.execute(
            r#"
            CREATE TABLE refinery_schema_history(
                version int4 PRIMARY KEY,
                name VARCHAR(255),
                applied_on VARCHAR(255),
                checksum VARCHAR(255)
            );
            "#,
            [],
        )
        .unwrap();

        conn.execute("INSERT INTO refinery_schema_history VALUES (1, 'initial_baseline', '2026-01-01T00:00:00.000000000Z', '1452982562681307420')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (2, 'websites_catalog', '2026-01-01T00:00:00.000000000Z', '11979929822883016311')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (3, 'media_libraries', '2026-01-01T00:00:00.000000000Z', '3224906334304212829')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (4, 'projects_and_ideas', '2026-01-01T00:00:00.000000000Z', '9875916871201026411')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (5, 'sync_inbox_and_state', '2026-01-01T00:00:00.000000000Z', '2178096183067383201')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (6, 'sync_inbox_conversion_tracking', '2026-01-01T00:00:00.000000000Z', '11617520278148626385')", []).unwrap();

        // Seed existing legacy data
        conn.execute(
            "INSERT INTO websites (id, raw_url, normalized_url, title) VALUES ('w_legacy', 'https://legacy.org', 'https://legacy.org', 'Legacy Web')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO sync_inbox (source, external_id, payload, review_status) VALUES ('telegram', 'tg_legacy', '{\"text\":\"old\"}', 'approved')",
            [],
        ).unwrap();
    }

    // Open via DbManager, triggering V7 migration
    {
        let db = DbManager::new(&upgrade_path).expect("Failed to upgrade database from V6 to V7");
        let conn = db.connection();

        let table_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('entity_sync_state', 'sync_outbox', 'sync_conflicts')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 3, "Upgraded DB must have V7 tables");

        // Verify existing data preserved
        let web_title: String = conn
            .query_row(
                "SELECT title FROM websites WHERE id = 'w_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(web_title, "Legacy Web");

        let inbox_status: String = conn
            .query_row(
                "SELECT review_status FROM sync_inbox WHERE external_id = 'tg_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(inbox_status, "approved");

        // Verify device ID initialized
        let dev_id: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'client_device_id'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!dev_id.is_empty());
    }
}

#[test]
fn test_02_v7_migration_atomic_rollback_on_failure() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("fail_upgrade.db");

    // Build database up to V6
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(include_str!("../migrations/V1__initial_baseline.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V2__websites_catalog.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V3__media_libraries.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V4__projects_and_ideas.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V5__sync_inbox_and_state.sql"))
            .unwrap();
        conn.execute_batch(include_str!(
            "../migrations/V6__sync_inbox_conversion_tracking.sql"
        ))
        .unwrap();

        conn.execute(
            r#"
            CREATE TABLE refinery_schema_history(
                version int4 PRIMARY KEY,
                name VARCHAR(255),
                applied_on VARCHAR(255),
                checksum VARCHAR(255)
            );
            "#,
            [],
        )
        .unwrap();
        for v in 1..=6 {
            let chk = match v {
                1 => "1452982562681307420",
                2 => "11979929822883016311",
                3 => "3224906334304212829",
                4 => "9875916871201026411",
                5 => "2178096183067383201",
                6 => "11617520278148626385",
                _ => "0",
            };
            conn.execute(&format!("INSERT INTO refinery_schema_history VALUES ({}, 'v{}', '2026-01-01T00:00:00.000000000Z', '{}')", v, v, chk), []).unwrap();
        }

        // Create a pre-existing view with conflicting name 'sync_outbox' that causes table creation to fail
        conn.execute_batch("CREATE VIEW sync_outbox AS SELECT 1 AS dummy;")
            .unwrap();
    }

    // Attempting to open DbManager should fail because V7 CREATE TABLE sync_outbox conflicts with view
    let res = DbManager::new(&db_path);
    assert!(res.is_err(), "Migration must fail due to conflicting view");

    // Verify rollback: refinery_schema_history is still at version 6, not 7
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let max_v: i64 = conn
        .query_row(
            "SELECT MAX(version) FROM refinery_schema_history",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        max_v, 6,
        "Schema version must remain at 6 after rolled-back migration"
    );
}

#[test]
fn test_03_all_eight_entity_types_create_update_delete_outbox_coverage() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("all_eight.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Website
    {
        let site = create_website(
            conn,
            CreateWebsiteInput {
                url: "https://example.com/stage7".into(),
                title: "Example Stage 7".into(),
                description: Some("Description".into()),
                category_id: None,
                is_favorite: Some(false),
                notes: Some("Initial note".into()),
                tags: Some(vec!["web".into(), "test".into()]),
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "website", &site.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);
        assert!(!s1.is_deleted);

        let outbox = list_outbox(conn, None, None).unwrap();
        let m1 = outbox
            .iter()
            .find(|m| m.entity_id == site.id && m.operation == "create")
            .unwrap();
        assert_eq!(m1.base_version, 0);
        assert_eq!(m1.status, OutboxStatus::Pending.as_str());

        // Update
        let site_up = update_website(
            conn,
            UpdateWebsiteInput {
                id: site.id.clone(),
                url: None,
                title: Some("Example Stage 7 Updated".into()),
                description: None,
                category_id: None,
                is_favorite: Some(true),
                is_archived: None,
                notes: None,
                tags: None,
            },
        )
        .unwrap();
        assert_eq!(site_up.title, "Example Stage 7 Updated");

        let s2 = get_entity_sync_state(conn, "website", &site.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        // Delete
        let deleted = delete_website(conn, &site.id).unwrap();
        assert!(deleted);

        let s3 = get_entity_sync_state(conn, "website", &site.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);

        let outbox_after_del = list_outbox(conn, None, None).unwrap();
        let m_del = outbox_after_del
            .iter()
            .find(|m| m.entity_id == site.id && m.operation == "delete")
            .unwrap();
        assert_eq!(m_del.base_version, 2);
        assert_eq!(m_del.payload, "{}");
    }

    // 2. Idea
    {
        let idea = {
            let tx = conn.transaction().unwrap();
            let r = create_idea(
                &tx,
                CreateIdeaInput {
                    title: Some("Idea Alpha".into()),
                    raw_input: "A novel idea for Phase 7".into(),
                    summary: Some("Summary".into()),
                    problem_statement: None,
                    target_audience: None,
                },
            )
            .unwrap();
            tx.commit().unwrap();
            r
        };

        let s1 = get_entity_sync_state(conn, "idea", &idea.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        // Update
        {
            let tx = conn.transaction().unwrap();
            update_idea(
                &tx,
                UpdateIdeaInput {
                    id: idea.id.clone(),
                    title: Some("Idea Alpha Updated".into()),
                    ..Default::default()
                },
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let s2 = get_entity_sync_state(conn, "idea", &idea.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        // Delete
        {
            let tx = conn.transaction().unwrap();
            delete_idea(&tx, &idea.id).unwrap();
            tx.commit().unwrap();
        }
        let s3 = get_entity_sync_state(conn, "idea", &idea.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }

    // 3. Project
    {
        let proj = create_project(
            conn,
            CreateProjectInput {
                title: "Project Phoenix".into(),
                slug: None,
                description: Some("Test project".into()),
                problem_statement: None,
                goals: None,
                category: Some("software".into()),
                status: Some("current".into()),
                priority: Some("high".into()),
                start_date: None,
                target_date: None,
                completion_date: None,
                tech_stack: None,
                architecture_notes: None,
                documentation_url: None,
                is_favorite: Some(false),
                tags: Some(vec!["rust".into()]),
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "project", &proj.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        // Update
        update_project(
            conn,
            UpdateProjectInput {
                id: proj.id.clone(),
                title: Some("Project Phoenix Renamed".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let s2 = get_entity_sync_state(conn, "project", &proj.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        // Delete
        delete_project(conn, &proj.id).unwrap();
        let s3 = get_entity_sync_state(conn, "project", &proj.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }

    // 4. Game
    {
        let game = create_game(
            conn,
            CreateGameInput {
                title: "Chrono Trigger".into(),
                developer: Some("Square".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "game", &game.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        update_game(
            conn,
            UpdateGameInput {
                id: game.id.clone(),
                title: Some("Chrono Trigger SNES".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let s2 = get_entity_sync_state(conn, "game", &game.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        delete_game(conn, &game.id).unwrap();
        let s3 = get_entity_sync_state(conn, "game", &game.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }

    // 5. Movie
    {
        let movie = create_movie(
            conn,
            CreateMovieInput {
                title: "Inception".into(),
                director: Some("Christopher Nolan".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "movie", &movie.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        update_movie(
            conn,
            UpdateMovieInput {
                id: movie.id.clone(),
                title: Some("Inception (2010)".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let s2 = get_entity_sync_state(conn, "movie", &movie.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        delete_movie(conn, &movie.id).unwrap();
        let s3 = get_entity_sync_state(conn, "movie", &movie.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }

    // 6. Series
    {
        let series = create_series(
            conn,
            CreateSeriesInput {
                title: "Severance".into(),
                network: Some("Apple TV+".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "series", &series.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        update_series(
            conn,
            UpdateSeriesInput {
                id: series.id.clone(),
                title: Some("Severance Season 1".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let s2 = get_entity_sync_state(conn, "series", &series.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        delete_series(conn, &series.id).unwrap();
        let s3 = get_entity_sync_state(conn, "series", &series.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }

    // 7. Anime
    {
        let anime = create_anime(
            conn,
            CreateAnimeInput {
                title: "Steins;Gate".into(),
                studio: Some("White Fox".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "anime", &anime.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        update_anime(
            conn,
            UpdateAnimeInput {
                id: anime.id.clone(),
                title: Some("Steins;Gate (Original)".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let s2 = get_entity_sync_state(conn, "anime", &anime.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        delete_anime(conn, &anime.id).unwrap();
        let s3 = get_entity_sync_state(conn, "anime", &anime.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }

    // 8. Book
    {
        let book = create_book(
            conn,
            CreateBookInput {
                title: "Clean Code".into(),
                authors: "Robert C. Martin".into(),
                ..Default::default()
            },
        )
        .unwrap();

        let s1 = get_entity_sync_state(conn, "book", &book.id)
            .unwrap()
            .unwrap();
        assert_eq!(s1.version, 1);

        update_book(
            conn,
            UpdateBookInput {
                id: book.id.clone(),
                title: Some("Clean Code Handbook".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let s2 = get_entity_sync_state(conn, "book", &book.id)
            .unwrap()
            .unwrap();
        assert_eq!(s2.version, 2);

        delete_book(conn, &book.id).unwrap();
        let s3 = get_entity_sync_state(conn, "book", &book.id)
            .unwrap()
            .unwrap();
        assert_eq!(s3.version, 3);
        assert!(s3.is_deleted);
    }
}

#[test]
fn test_04_atomic_transactional_rollback_on_failure() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("rollback_test.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Transactional rollback in manual domain write
    {
        let tx = conn.transaction().unwrap();
        // Domain insert
        let website_input = CreateWebsiteInput {
            url: "https://fail.test/1".into(),
            title: "Fail Site".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        };
        let site = personal_desktop_hub_lib::db::websites::create_website_in_tx(&tx, website_input)
            .unwrap();

        // Verify that inside the transaction, rows are visible
        let in_tx_state = get_entity_sync_state(&tx, "website", &site.id).unwrap();
        assert!(in_tx_state.is_some());

        // Explicitly drop transaction without commit (simulating crash or error)
        drop(tx);

        // Outside transaction, verify NOTHING was committed
        let outside_state = get_entity_sync_state(conn, "website", &site.id).unwrap();
        assert!(
            outside_state.is_none(),
            "Entity sync state must not exist after rollback"
        );

        let outbox = list_outbox(conn, None, None).unwrap();
        assert!(
            outbox.iter().all(|m| m.entity_id != site.id),
            "Outbox mutation must not exist after rollback"
        );
    }

    // 2. Capture conversion rollback
    {
        // Commit a capture in sync_inbox
        let cap = CaptureDto {
            seq: 1,
            source: "telegram".into(),
            external_id: "tg_atom_1".into(),
            payload: json!({ "url": "https://atomic.conversion.test", "title": "Atomic Capture" }),
            received_at: 1700000000,
        };
        SyncEngine::commit_page_atomic(conn, &[cap], 0).unwrap();

        // Update to approved so it is eligible for conversion
        SyncEngine::update_inbox_review(conn, "telegram", "tg_atom_1", "approved", None, None)
            .unwrap();

        // Attempt conversion with INVALID data for project (empty title and invalid category)
        let invalid_entity_data = json!({ "title": "", "category": "invalid_cat" });
        let conv_res = SyncEngine::convert_capture(
            conn,
            "telegram",
            "tg_atom_1",
            "project",
            invalid_entity_data,
            None,
            None,
        );

        assert!(conv_res.is_err(), "Conversion with invalid data must fail");

        // Verify sync_inbox item remains in 'approved' review_status, converted_entity_id is NULL
        let item = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
        assert_eq!(item.review_status, "approved");
        assert_eq!(
            item.converted_entity_id, None,
            "converted_entity_id must remain None after failure"
        );

        // Verify no outbox rows created for project
        let outbox = list_outbox(conn, None, None).unwrap();
        assert!(
            outbox.iter().all(|m| m.entity_type != "project"),
            "No outbox mutation should exist after conversion failure"
        );
    }
}

#[test]
fn test_05_canonical_json_and_hash_determinism() {
    // 1. Key Order Independence in Objects
    let obj_a = json!({
        "zebra": "stripes",
        "apple": 42,
        "mango": {
            "origin": "India",
            "color": "yellow"
        }
    });

    let obj_b = json!({
        "mango": {
            "color": "yellow",
            "origin": "India"
        },
        "apple": 42,
        "zebra": "stripes"
    });

    let str_a = to_canonical_json_string(&obj_a).unwrap();
    let str_b = to_canonical_json_string(&obj_b).unwrap();
    assert_eq!(
        str_a, str_b,
        "Canonical JSON string must be identical regardless of key order"
    );

    let hash_a = compute_sync_hash(&str_a);
    let hash_b = compute_sync_hash(&str_b);
    assert_eq!(hash_a, hash_b, "SHA-256 sync hash must match exactly");

    // 2. Arrays preserve ordering
    let arr_1 = json!([1, 2, 3]);
    let arr_2 = json!([3, 2, 1]);
    let str_arr1 = to_canonical_json_string(&arr_1).unwrap();
    let str_arr2 = to_canonical_json_string(&arr_2).unwrap();
    assert_ne!(
        str_arr1, str_arr2,
        "Array order is semantically significant and must be preserved"
    );

    // 3. Compact formatting (no extraneous space)
    assert!(
        !str_a.contains(": "),
        "Canonical JSON must not contain space after colon"
    );
    assert!(
        !str_a.contains(", "),
        "Canonical JSON must not contain space after comma"
    );

    // 4. Shared Cross-Platform Golden Fixtures (Rust <-> Cloudflare Worker D1)
    // Fixture 1: Nested object with unordered keys, arrays, booleans, and null
    let fixture1 = json!({
        "d": true,
        "b": {
            "z": 9,
            "a": [3, 2, 1]
        },
        "c": null,
        "a": "hello"
    });
    let f1_str = to_canonical_json_string(&fixture1).unwrap();
    assert_eq!(
        f1_str,
        r#"{"a":"hello","b":{"a":[3,2,1],"z":9},"c":null,"d":true}"#
    );
    let f1_hash = compute_sync_hash(&f1_str);
    assert_eq!(
        f1_hash,
        "6d14d63f6ddae530751a702e2e6745ed01083c6fa16b597be7b20767cd926701"
    );

    // Fixture 2: Unicode and escaped control characters
    let fixture2 = json!({
        "unicode": "日本語 & हिन्दी & 🦀",
        "text": "Line1\nLine2\t\"Quotes\" & \\Backslash\\",
        "symbols": "<>&'\""
    });
    let f2_str = to_canonical_json_string(&fixture2).unwrap();
    assert_eq!(
        f2_str,
        r#"{"symbols":"<>&'\"","text":"Line1\nLine2\t\"Quotes\" & \\Backslash\\","unicode":"日本語 & हिन्दी & 🦀"}"#
    );
    let f2_hash = compute_sync_hash(&f2_str);
    assert_eq!(
        f2_hash,
        "14280e19ef80f5e653a4a3e6e959a7d004a2c5825e1e04d267bcf15708028ba8"
    );

    // Fixture 3: Numerical values (integers, negative numbers, floats, zero)
    let fixture3 = json!({
        "int": 100,
        "float": 3.14159,
        "neg": -50,
        "zero": 0
    });
    let f3_str = to_canonical_json_string(&fixture3).unwrap();
    assert_eq!(f3_str, r#"{"float":3.14159,"int":100,"neg":-50,"zero":0}"#);
    let f3_hash = compute_sync_hash(&f3_str);
    assert_eq!(
        f3_hash,
        "b9bd9ca8daf2d92278a067e2145ffa561a2aa0dd9dafb8d0d138ce154934526a"
    );
}

#[test]
fn test_06_mutation_id_persistence_and_uniqueness() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("mutation_id.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // Create 3 websites
    let mut mutation_ids = Vec::new();
    for i in 1..=3 {
        let site = create_website(
            conn,
            CreateWebsiteInput {
                url: format!("https://site-{}.org", i),
                title: format!("Site {}", i),
                description: None,
                category_id: None,
                is_favorite: None,
                notes: None,
                tags: None,
            },
        )
        .unwrap();

        let outbox = list_outbox(conn, None, None).unwrap();
        let m = outbox.iter().find(|x| x.entity_id == site.id).unwrap();
        mutation_ids.push(m.mutation_id.clone());
    }

    // Verify all 3 mutation IDs are distinct UUIDs
    assert_eq!(mutation_ids.len(), 3);
    assert_ne!(mutation_ids[0], mutation_ids[1]);
    assert_ne!(mutation_ids[1], mutation_ids[2]);
    for mid in &mutation_ids {
        assert!(Uuid::parse_str(mid).is_ok());
    }

    // Verify repeated query returns the exact same mutation_ids without regeneration
    let outbox_again = list_outbox(conn, None, None).unwrap();
    let refetched_ids: Vec<String> = outbox_again.iter().map(|x| x.mutation_id.clone()).collect();
    assert_eq!(
        mutation_ids, refetched_ids,
        "mutation_id must be persistent and never regenerated on read"
    );
}

#[test]
fn test_07_offline_local_mutations_remain_queued_as_pending() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("offline_queue.db");

    // 1. Perform mutations offline (zero network, zero mock server)
    let site_id = {
        let mut db = DbManager::new(&db_path).unwrap();
        let conn = db.connection_mut();

        let site = create_website(
            conn,
            CreateWebsiteInput {
                url: "https://offline-test.org".into(),
                title: "Offline Test".into(),
                description: Some("Created purely offline".into()),
                category_id: None,
                is_favorite: None,
                notes: None,
                tags: None,
            },
        )
        .unwrap();

        update_website(
            conn,
            UpdateWebsiteInput {
                id: site.id.clone(),
                url: None,
                title: Some("Offline Test Renamed".into()),
                description: None,
                category_id: None,
                is_favorite: None,
                is_archived: None,
                notes: None,
                tags: None,
            },
        )
        .unwrap();

        site.id
    };

    // 2. Simulate application restart: open new DbManager instance from disk
    {
        let db = DbManager::new(&db_path).unwrap();
        let conn = db.connection();

        let pending_mutations = list_outbox(conn, Some("pending"), None).unwrap();
        assert_eq!(
            pending_mutations.len(),
            2,
            "Both offline mutations must remain queued as pending across restarts"
        );

        assert_eq!(pending_mutations[0].entity_id, site_id);
        assert_eq!(pending_mutations[0].operation, "create");
        assert_eq!(pending_mutations[0].base_version, 0);

        assert_eq!(pending_mutations[1].entity_id, site_id);
        assert_eq!(pending_mutations[1].operation, "update");
        assert_eq!(pending_mutations[1].base_version, 1);
    }
}

// ============================================================================
// Stage 7.1 Verification & Audit Expansion: Tests 08 - 20
// ============================================================================

fn seed_migration_up_to(conn: &rusqlite::Connection, up_to_version: usize) {
    let migrations = [
        (
            1,
            "initial_baseline",
            include_str!("../migrations/V1__initial_baseline.sql"),
            "1452982562681307420",
        ),
        (
            2,
            "websites_catalog",
            include_str!("../migrations/V2__websites_catalog.sql"),
            "11979929822883016311",
        ),
        (
            3,
            "media_libraries",
            include_str!("../migrations/V3__media_libraries.sql"),
            "3224906334304212829",
        ),
        (
            4,
            "projects_and_ideas",
            include_str!("../migrations/V4__projects_and_ideas.sql"),
            "9875916871201026411",
        ),
        (
            5,
            "sync_inbox_and_state",
            include_str!("../migrations/V5__sync_inbox_and_state.sql"),
            "2178096183067383201",
        ),
        (
            6,
            "sync_inbox_conversion_tracking",
            include_str!("../migrations/V6__sync_inbox_conversion_tracking.sql"),
            "11617520278148626385",
        ),
    ];

    conn.execute(
        r#"
        CREATE TABLE refinery_schema_history(
            version int4 PRIMARY KEY,
            name VARCHAR(255),
            applied_on VARCHAR(255),
            checksum VARCHAR(255)
        );
        "#,
        [],
    )
    .unwrap();

    for (v, name, sql, chk) in &migrations[..up_to_version] {
        conn.execute_batch(sql).unwrap();
        conn.execute(
            &format!("INSERT INTO refinery_schema_history VALUES ({}, '{}', '2026-01-01T00:00:00.000000000Z', '{}')", v, name, chk),
            [],
        ).unwrap();
    }
}

fn install_outbox_abort_trigger(conn: &rusqlite::Connection) {
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS trg_fail_outbox BEFORE INSERT ON sync_outbox
         BEGIN
             SELECT RAISE(ABORT, 'SIMULATED_OUTBOX_FAILURE');
         END;",
    )
    .unwrap();
}

fn remove_outbox_abort_trigger(conn: &rusqlite::Connection) {
    conn.execute_batch("DROP TRIGGER IF EXISTS trg_fail_outbox;")
        .unwrap();
}

#[test]
fn test_08_migration_upgrade_from_v1_to_v7() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v1_to_v7.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        seed_migration_up_to(&conn, 1);
        conn.execute(
            "INSERT INTO app_metadata (key, value, updated_at) VALUES ('legacy_key', 'legacy_val_v1', datetime('now', 'utc'))",
            [],
        ).unwrap();
    }

    {
        let db = DbManager::new(&db_path).expect("Upgrade from V1 to V7 must succeed");
        let conn = db.connection();

        let val: String = conn
            .query_row(
                "SELECT value FROM app_metadata WHERE key = 'legacy_key'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(val, "legacy_val_v1");

        let device_id: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'client_device_id'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(Uuid::parse_str(&device_id).is_ok());
    }
}

#[test]
fn test_09_migration_upgrade_from_v2_to_v7() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v2_to_v7.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        seed_migration_up_to(&conn, 2);
        conn.execute(
            "INSERT INTO website_categories (id, name, is_custom) VALUES ('cat_v2', 'Design', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO websites (id, raw_url, normalized_url, title, category_id) VALUES ('w_v2', 'https://v2.dev', 'https://v2.dev', 'V2 Dev', 'cat_v2')",
            [],
        ).unwrap();
    }

    {
        let db = DbManager::new(&db_path).expect("Upgrade from V2 to V7 must succeed");
        let conn = db.connection();

        let title: String = conn
            .query_row("SELECT title FROM websites WHERE id = 'w_v2'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(title, "V2 Dev");

        let cat_name: String = conn
            .query_row(
                "SELECT name FROM website_categories WHERE id = 'cat_v2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cat_name, "Design");
    }
}

#[test]
fn test_10_migration_upgrade_from_v3_to_v7() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v3_to_v7.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        seed_migration_up_to(&conn, 3);
        conn.execute("INSERT INTO games (id, title, status) VALUES ('g_v3', 'Super Mario World', 'Completed')", []).unwrap();
        conn.execute(
            "INSERT INTO movies (id, title, status) VALUES ('m_v3', 'Interstellar', 'Watched')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO series (id, title, status) VALUES ('s_v3', 'Dark', 'Completed')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO anime (id, title, status) VALUES ('a_v3', 'Cowboy Bebop', 'Completed')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO books (id, title, authors, status) VALUES ('b_v3', 'Refactoring', 'Martin Fowler', 'Read')", []).unwrap();
    }

    {
        let db = DbManager::new(&db_path).expect("Upgrade from V3 to V7 must succeed");
        let conn = db.connection();

        let g: String = conn
            .query_row("SELECT title FROM games WHERE id = 'g_v3'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(g, "Super Mario World");

        let m: String = conn
            .query_row("SELECT title FROM movies WHERE id = 'm_v3'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(m, "Interstellar");

        let s: String = conn
            .query_row("SELECT title FROM series WHERE id = 's_v3'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(s, "Dark");

        let a: String = conn
            .query_row("SELECT title FROM anime WHERE id = 'a_v3'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(a, "Cowboy Bebop");

        let b: String = conn
            .query_row("SELECT title FROM books WHERE id = 'b_v3'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(b, "Refactoring");
    }
}

#[test]
fn test_11_migration_upgrade_from_v4_to_v7() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v4_to_v7.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        seed_migration_up_to(&conn, 4);
        conn.execute(
            "INSERT INTO projects (id, title, slug, category, status, priority) VALUES ('p_v4', 'Project Aurora', 'project-aurora', 'software', 'current', 'high')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO ideas (id, title, raw_input, status) VALUES ('i_v4', 'Aurora Idea', 'Idea raw text', 'captured')",
            [],
        ).unwrap();
    }

    {
        let db = DbManager::new(&db_path).expect("Upgrade from V4 to V7 must succeed");
        let conn = db.connection();

        let p: String = conn
            .query_row("SELECT title FROM projects WHERE id = 'p_v4'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(p, "Project Aurora");

        let i: String = conn
            .query_row("SELECT raw_input FROM ideas WHERE id = 'i_v4'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(i, "Idea raw text");
    }
}

#[test]
fn test_12_migration_upgrade_from_v5_to_v7() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v5_to_v7.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        seed_migration_up_to(&conn, 5);
        conn.execute(
            "INSERT INTO sync_inbox (source, external_id, payload, review_status, seq) VALUES ('telegram', 'tg_v5_msg', '{\"text\":\"v5 payload\"}', 'pending_review', 123)",
            [],
        ).unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO sync_state (key, value, updated_at) VALUES ('last_local_durable_seq', '123', datetime('now', 'utc'))",
            [],
        ).unwrap();
    }

    {
        let db = DbManager::new(&db_path).expect("Upgrade from V5 to V7 must succeed");
        let conn = db.connection();

        let seq_val: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'last_local_durable_seq'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(seq_val, "123");

        let status: String = conn
            .query_row(
                "SELECT review_status FROM sync_inbox WHERE external_id = 'tg_v5_msg'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "pending_review");
    }
}

#[test]
fn test_13_migration_upgrade_from_v6_to_v7() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v6_to_v7.db");

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        seed_migration_up_to(&conn, 6);
        conn.execute(
            r#"
            INSERT INTO sync_inbox (
                source, external_id, payload, review_status, seq, converted_entity_type, converted_entity_id
            ) VALUES (
                'telegram', 'tg_v6_conv', '{"text":"converted"}', 'approved', 456, 'website', 'w_converted_v6'
            )
            "#,
            [],
        ).unwrap();
    }

    {
        let db = DbManager::new(&db_path).expect("Upgrade from V6 to V7 must succeed");
        let conn = db.connection();

        let (c_type, c_id): (Option<String>, Option<String>) = conn.query_row(
            "SELECT converted_entity_type, converted_entity_id FROM sync_inbox WHERE external_id = 'tg_v6_conv'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ).unwrap();

        assert_eq!(c_type.as_deref(), Some("website"));
        assert_eq!(c_id.as_deref(), Some("w_converted_v6"));
    }
}

#[test]
fn test_14_conflict_partial_unique_index_and_lifecycle() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("conflict_lifecycle.db");
    let db = DbManager::new(&db_path).unwrap();
    let conn = db.connection();

    let id1 = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status
        ) VALUES (
            ?1, 'website', 'site-alpha', 1, 2, 2,
            '{"title":"Local"}', '{"title":"Remote"}', '{"title":{"local":"Local","remote":"Remote"}}',
            'dev-remote-1', 1700000000, 'pending'
        )
        "#,
        params![id1],
    ).unwrap();

    let id2 = Uuid::new_v4().to_string();
    let res_dup = conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status
        ) VALUES (
            ?1, 'website', 'site-alpha', 2, 3, 3,
            '{"title":"Local 2"}', '{"title":"Remote 2"}', '{"title":{"local":"Local 2","remote":"Remote 2"}}',
            'dev-remote-2', 1700001000, 'pending'
        )
        "#,
        params![id2],
    );
    assert!(
        res_dup.is_err(),
        "Duplicate pending conflict for the same entity must be rejected by partial unique index"
    );

    conn.execute(
        "UPDATE sync_conflicts SET resolution_status = 'resolved_local', resolved_at = datetime('now', 'utc') WHERE id = ?1",
        params![id1],
    ).unwrap();

    let res_subsequent = conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status
        ) VALUES (
            ?1, 'website', 'site-alpha', 2, 3, 3,
            '{"title":"Local 2"}', '{"title":"Remote 2"}', '{"title":{"local":"Local 2","remote":"Remote 2"}}',
            'dev-remote-2', 1700001000, 'pending'
        )
        "#,
        params![id2],
    );
    assert!(
        res_subsequent.is_ok(),
        "Subsequent pending conflict must succeed once prior conflict is resolved"
    );

    conn.execute(
        "UPDATE sync_conflicts SET resolution_status = 'resolved_merged', resolved_at = datetime('now', 'utc') WHERE id = ?1",
        params![id2],
    ).unwrap();

    let total_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_conflicts WHERE entity_type = 'website' AND entity_id = 'site-alpha'",
        [],
        |r| r.get(0),
    ).unwrap();
    assert_eq!(
        total_count, 2,
        "Both resolved conflicts must be retained for audit"
    );

    let pending_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_conflicts WHERE resolution_status = 'pending'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pending_count, 0, "No pending conflicts should remain");
}

#[test]
fn test_15_failure_injection_atomicity_websites() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atom_website.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Create with outbox failure
    install_outbox_abort_trigger(conn);
    let res_create = create_website(
        conn,
        CreateWebsiteInput {
            url: "https://fail-create.site".into(),
            title: "Fail Site".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    );
    assert!(
        res_create.is_err(),
        "create_website must fail when outbox insertion fails"
    );

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM websites WHERE raw_url = 'https://fail-create.site'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "Domain row must be rolled back on outbox failure");
    let outbox_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(outbox_count, 0, "Outbox must remain empty on failed create");
    remove_outbox_abort_trigger(conn);

    // Create successfully
    let site = create_website(
        conn,
        CreateWebsiteInput {
            url: "https://ok.site".into(),
            title: "Initial Title".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let outbox_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    // 2. Update with outbox failure
    install_outbox_abort_trigger(conn);
    let res_update = update_website(
        conn,
        UpdateWebsiteInput {
            id: site.id.clone(),
            url: None,
            title: Some("Should Not Persist".into()),
            description: None,
            category_id: None,
            is_favorite: None,
            is_archived: None,
            notes: None,
            tags: None,
        },
    );
    assert!(
        res_update.is_err(),
        "update_website must fail when outbox insertion fails"
    );

    let title: String = conn
        .query_row(
            "SELECT title FROM websites WHERE id = ?1",
            [&site.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        title, "Initial Title",
        "Domain entity title must be rolled back to original"
    );

    let s = get_entity_sync_state(conn, "website", &site.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        s.version, 1,
        "Sync state version must not advance on failed update"
    );

    let outbox_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        outbox_after_up, outbox_before_up,
        "Outbox count must remain unchanged after failed update"
    );
    let has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&site.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !has_up,
        "No update mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    let outbox_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    // 3. Delete with outbox failure
    install_outbox_abort_trigger(conn);
    let res_delete = delete_website(conn, &site.id);
    assert!(
        res_delete.is_err(),
        "delete_website must fail when outbox insertion fails"
    );

    let exists: bool = conn
        .query_row("SELECT 1 FROM websites WHERE id = ?1", [&site.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(
        exists,
        "Website row must still exist in domain table on failed delete"
    );

    let s_after = get_entity_sync_state(conn, "website", &site.id)
        .unwrap()
        .unwrap();
    assert!(!s_after.is_deleted, "Sync state must not be marked deleted");

    let outbox_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        outbox_after_del, outbox_before_del,
        "Outbox count must remain unchanged after failed delete"
    );
    let has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&site.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);
}

#[test]
fn test_16_failure_injection_atomicity_ideas() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atom_idea.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Create with outbox failure
    install_outbox_abort_trigger(conn);
    let res_create = create_idea(
        conn,
        CreateIdeaInput {
            title: Some("Fail Idea".into()),
            raw_input: "Fail raw input".into(),
            summary: None,
            problem_statement: None,
            target_audience: None,
        },
    );
    assert!(
        res_create.is_err(),
        "create_idea must fail when outbox insertion fails"
    );

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ideas WHERE raw_input = 'Fail raw input'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "Domain row must be rolled back on outbox failure");
    let outbox_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(outbox_count, 0, "Outbox must remain empty on failed create");
    remove_outbox_abort_trigger(conn);

    let idea = create_idea(
        conn,
        CreateIdeaInput {
            title: Some("Initial Idea".into()),
            raw_input: "Initial raw input".into(),
            summary: None,
            problem_statement: None,
            target_audience: None,
        },
    )
    .unwrap();

    let outbox_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    // 2. Update with outbox failure
    install_outbox_abort_trigger(conn);
    let res_update = update_idea(
        conn,
        UpdateIdeaInput {
            id: idea.id.clone(),
            title: Some("Updated Fail Title".into()),
            ..Default::default()
        },
    );
    assert!(
        res_update.is_err(),
        "update_idea must fail when outbox insertion fails"
    );

    let title: String = conn
        .query_row("SELECT title FROM ideas WHERE id = ?1", [&idea.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        title, "Initial Idea",
        "Domain entity title must be rolled back to original"
    );

    let s = get_entity_sync_state(conn, "idea", &idea.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        s.version, 1,
        "Sync state version must not advance on failed update"
    );

    let outbox_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        outbox_after_up, outbox_before_up,
        "Outbox count must remain unchanged after failed update"
    );
    let has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&idea.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !has_up,
        "No update mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    let outbox_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    // 3. Delete with outbox failure
    install_outbox_abort_trigger(conn);
    let res_delete = delete_idea(conn, &idea.id);
    assert!(
        res_delete.is_err(),
        "delete_idea must fail when outbox insertion fails"
    );

    let exists: bool = conn
        .query_row("SELECT 1 FROM ideas WHERE id = ?1", [&idea.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(
        exists,
        "Idea row must still exist in domain table on failed delete"
    );

    let s_after = get_entity_sync_state(conn, "idea", &idea.id)
        .unwrap()
        .unwrap();
    assert!(!s_after.is_deleted, "Sync state must not be marked deleted");

    let outbox_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        outbox_after_del, outbox_before_del,
        "Outbox count must remain unchanged after failed delete"
    );
    let has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&idea.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);
}

#[test]
fn test_17_failure_injection_atomicity_projects() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atom_project.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Create with outbox failure
    install_outbox_abort_trigger(conn);
    let res_create = create_project(
        conn,
        CreateProjectInput {
            title: "Fail Project".into(),
            ..Default::default()
        },
    );
    assert!(
        res_create.is_err(),
        "create_project must fail when outbox insertion fails"
    );

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE title = 'Fail Project'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "Domain row must be rolled back on outbox failure");
    let outbox_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(outbox_count, 0, "Outbox must remain empty on failed create");
    remove_outbox_abort_trigger(conn);

    let proj = create_project(
        conn,
        CreateProjectInput {
            title: "Initial Project".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("medium".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let outbox_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    // 2. Update with outbox failure
    install_outbox_abort_trigger(conn);
    let res_update = update_project(
        conn,
        UpdateProjectInput {
            id: proj.id.clone(),
            title: Some("Updated Fail Title".into()),
            ..Default::default()
        },
    );
    assert!(
        res_update.is_err(),
        "update_project must fail when outbox insertion fails"
    );

    let title: String = conn
        .query_row(
            "SELECT title FROM projects WHERE id = ?1",
            [&proj.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        title, "Initial Project",
        "Domain entity title must be rolled back to original"
    );

    let s = get_entity_sync_state(conn, "project", &proj.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        s.version, 1,
        "Sync state version must not advance on failed update"
    );

    let outbox_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        outbox_after_up, outbox_before_up,
        "Outbox count must remain unchanged after failed update"
    );
    let has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&proj.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !has_up,
        "No update mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    let outbox_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    // 3. Delete with outbox failure
    install_outbox_abort_trigger(conn);
    let res_delete = delete_project(conn, &proj.id);
    assert!(
        res_delete.is_err(),
        "delete_project must fail when outbox insertion fails"
    );

    let exists: bool = conn
        .query_row("SELECT 1 FROM projects WHERE id = ?1", [&proj.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(
        exists,
        "Project row must still exist in domain table on failed delete"
    );

    let s_after = get_entity_sync_state(conn, "project", &proj.id)
        .unwrap()
        .unwrap();
    assert!(!s_after.is_deleted, "Sync state must not be marked deleted");

    let outbox_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        outbox_after_del, outbox_before_del,
        "Outbox count must remain unchanged after failed delete"
    );
    let has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&proj.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);
}

#[test]
fn test_18_failure_injection_atomicity_media_entities() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atom_media.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Game create/update/delete failure
    install_outbox_abort_trigger(conn);
    let res_game = create_game(
        conn,
        CreateGameInput {
            title: "Fail Game".into(),
            ..Default::default()
        },
    );
    assert!(res_game.is_err());
    let g_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM games WHERE title = 'Fail Game'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(g_count, 0);
    let g_outbox_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = 'game'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        g_outbox_count, 0,
        "Outbox must remain empty on failed game create"
    );
    remove_outbox_abort_trigger(conn);

    let game = create_game(
        conn,
        CreateGameInput {
            title: "OK Game".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let g_ob_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    install_outbox_abort_trigger(conn);
    let res_g_up = update_game(
        conn,
        UpdateGameInput {
            id: game.id.clone(),
            title: Some("Fail Up Game".into()),
            ..Default::default()
        },
    );
    assert!(res_g_up.is_err());
    let g_title: String = conn
        .query_row("SELECT title FROM games WHERE id = ?1", [&game.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(g_title, "OK Game");
    let g_ob_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        g_ob_after_up, g_ob_before_up,
        "Outbox count must remain unchanged after failed game update"
    );
    let g_has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&game.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !g_has_up,
        "No update mutation should be written to outbox on failure"
    );

    let g_ob_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    let res_g_del = delete_game(conn, &game.id);
    assert!(res_g_del.is_err());
    let g_exists: bool = conn
        .query_row("SELECT 1 FROM games WHERE id = ?1", [&game.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(g_exists);
    let g_ob_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        g_ob_after_del, g_ob_before_del,
        "Outbox count must remain unchanged after failed game delete"
    );
    let g_has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&game.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !g_has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    // 2. Movie create/update/delete failure
    install_outbox_abort_trigger(conn);
    let res_movie = create_movie(
        conn,
        CreateMovieInput {
            title: "Fail Movie".into(),
            ..Default::default()
        },
    );
    assert!(res_movie.is_err());
    let m_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM movies WHERE title = 'Fail Movie'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(m_count, 0);
    let m_outbox_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = 'movie'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        m_outbox_count, 0,
        "Outbox must remain empty on failed movie create"
    );
    remove_outbox_abort_trigger(conn);

    let movie = create_movie(
        conn,
        CreateMovieInput {
            title: "OK Movie".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let m_ob_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    install_outbox_abort_trigger(conn);
    let res_m_up = update_movie(
        conn,
        UpdateMovieInput {
            id: movie.id.clone(),
            title: Some("Fail Up Movie".into()),
            ..Default::default()
        },
    );
    assert!(res_m_up.is_err());
    let m_title: String = conn
        .query_row("SELECT title FROM movies WHERE id = ?1", [&movie.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(m_title, "OK Movie");
    let m_ob_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        m_ob_after_up, m_ob_before_up,
        "Outbox count must remain unchanged after failed movie update"
    );
    let m_has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&movie.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !m_has_up,
        "No update mutation should be written to outbox on failure"
    );

    let m_ob_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    let res_m_del = delete_movie(conn, &movie.id);
    assert!(res_m_del.is_err());
    let m_exists: bool = conn
        .query_row("SELECT 1 FROM movies WHERE id = ?1", [&movie.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(m_exists);
    let m_ob_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        m_ob_after_del, m_ob_before_del,
        "Outbox count must remain unchanged after failed movie delete"
    );
    let m_has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&movie.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !m_has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    // 3. Book create/update/delete failure
    install_outbox_abort_trigger(conn);
    let res_book = create_book(
        conn,
        CreateBookInput {
            title: "Fail Book".into(),
            authors: "Fail Author".into(),
            ..Default::default()
        },
    );
    assert!(res_book.is_err());
    let b_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM books WHERE title = 'Fail Book'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(b_count, 0);
    let b_outbox_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = 'book'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        b_outbox_count, 0,
        "Outbox must remain empty on failed book create"
    );
    remove_outbox_abort_trigger(conn);

    let book = create_book(
        conn,
        CreateBookInput {
            title: "OK Book".into(),
            authors: "Author OK".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let b_ob_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();

    install_outbox_abort_trigger(conn);
    let res_b_up = update_book(
        conn,
        UpdateBookInput {
            id: book.id.clone(),
            title: Some("Fail Up Book".into()),
            ..Default::default()
        },
    );
    assert!(res_b_up.is_err());
    let b_title: String = conn
        .query_row("SELECT title FROM books WHERE id = ?1", [&book.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(b_title, "OK Book");
    let b_ob_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        b_ob_after_up, b_ob_before_up,
        "Outbox count must remain unchanged after failed book update"
    );
    let b_has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&book.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !b_has_up,
        "No update mutation should be written to outbox on failure"
    );

    let b_ob_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    let res_b_del = delete_book(conn, &book.id);
    assert!(res_b_del.is_err());
    let b_exists: bool = conn
        .query_row("SELECT 1 FROM books WHERE id = ?1", [&book.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(b_exists);
    let b_ob_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        b_ob_after_del, b_ob_before_del,
        "Outbox count must remain unchanged after failed book delete"
    );
    let b_has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&book.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !b_has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);
}

#[test]
fn test_19_failure_injection_atomicity_series_and_mutators() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atom_series_mut.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    // 1. Series create/update/delete failure
    install_outbox_abort_trigger(conn);
    let res_series = create_series(
        conn,
        CreateSeriesInput {
            title: "Fail Series".into(),
            ..Default::default()
        },
    );
    assert!(res_series.is_err());
    let s_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM series WHERE title = 'Fail Series'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(s_count, 0);
    let s_outbox_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = 'series'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        s_outbox_count, 0,
        "Outbox must remain empty on failed series create"
    );
    remove_outbox_abort_trigger(conn);

    let series = create_series(
        conn,
        CreateSeriesInput {
            title: "OK Series".into(),
            ..Default::default()
        },
    )
    .unwrap();

    // 2. Mutator: add_series_season failure
    // Series already has Season 1 seeded by default. Attempting to add Season 2 with outbox failure:
    let ob_before_season: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_season = add_series_season(conn, &series.id, 2, Some("Season 2".into()), 8);
    assert!(
        res_season.is_err(),
        "add_series_season must fail and roll back when outbox fails"
    );

    let season2_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM series_seasons WHERE series_id = ?1 AND season_number = 2",
            [&series.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        season2_count, 0,
        "Season 2 row must not be persisted after rollback"
    );
    let ob_after_season: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        ob_after_season, ob_before_season,
        "Outbox must remain unchanged after failed add_series_season"
    );
    remove_outbox_abort_trigger(conn);

    let season2 = add_series_season(conn, &series.id, 2, Some("Season 2".into()), 1).unwrap();
    let ep_id: String = conn
        .query_row(
            "SELECT id FROM series_episodes WHERE season_id = ?1 AND episode_number = 1",
            [&season2.id],
            |r| r.get(0),
        )
        .unwrap();

    // 3. Mutator: toggle_episode_watched failure
    let ob_before_toggle: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_toggle = toggle_episode_watched(conn, &ep_id, true);
    assert!(
        res_toggle.is_err(),
        "toggle_episode_watched must fail and roll back when outbox fails"
    );

    let is_watched: i64 = conn
        .query_row(
            "SELECT is_watched FROM series_episodes WHERE id = ?1",
            [&ep_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        is_watched, 0,
        "Episode watched state must remain 0 after rollback"
    );
    let ob_after_toggle: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        ob_after_toggle, ob_before_toggle,
        "Outbox must remain unchanged after failed toggle_episode_watched"
    );
    remove_outbox_abort_trigger(conn);

    // 4. Mutator: increment_anime_episode failure
    let anime = create_anime(
        conn,
        CreateAnimeInput {
            title: "Anime Mutator".into(),
            episodes_total: Some(12),
            ..Default::default()
        },
    )
    .unwrap();

    let ob_before_inc: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_inc = increment_anime_episode(conn, &anime.id);
    assert!(
        res_inc.is_err(),
        "increment_anime_episode must fail and roll back when outbox fails"
    );

    let ep_watched: i64 = conn
        .query_row(
            "SELECT episodes_watched FROM anime WHERE id = ?1",
            [&anime.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        ep_watched, 0,
        "Anime episodes watched must remain 0 after rollback"
    );
    let ob_after_inc: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        ob_after_inc, ob_before_inc,
        "Outbox must remain unchanged after failed increment_anime_episode"
    );
    remove_outbox_abort_trigger(conn);

    // 5. Series update and delete failure injection
    let s_ob_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    let s_up_before: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&series.id],
            |r| r.get(0),
        )
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_s_up = update_series(
        conn,
        UpdateSeriesInput {
            id: series.id.clone(),
            title: Some("Fail Series Update".into()),
            ..Default::default()
        },
    );
    assert!(
        res_s_up.is_err(),
        "update_series must fail when outbox insertion fails"
    );
    let s_title: String = conn
        .query_row(
            "SELECT title FROM series WHERE id = ?1",
            [&series.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        s_title, "OK Series",
        "Series title must remain unchanged after rollback"
    );
    let s_ob_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        s_ob_after_up, s_ob_before_up,
        "Outbox count must remain unchanged after failed series update"
    );
    let s_up_after: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&series.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        s_up_after, s_up_before,
        "No additional update mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    let s_ob_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_s_del = delete_series(conn, &series.id);
    assert!(
        res_s_del.is_err(),
        "delete_series must fail when outbox insertion fails"
    );
    let s_exists: bool = conn
        .query_row("SELECT 1 FROM series WHERE id = ?1", [&series.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(s_exists, "Series row must still exist after failed delete");
    let s_ob_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        s_ob_after_del, s_ob_before_del,
        "Outbox count must remain unchanged after failed series delete"
    );
    let s_has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&series.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !s_has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    // 6. Anime create, update, and delete failure injection
    let a_ob_before_create: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_anime_create = create_anime(
        conn,
        CreateAnimeInput {
            title: "Fail Anime".into(),
            ..Default::default()
        },
    );
    assert!(
        res_anime_create.is_err(),
        "create_anime must fail when outbox insertion fails"
    );
    let a_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM anime WHERE title = 'Fail Anime'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(a_count, 0, "No anime row must exist after failed create");
    let a_ob_after_create: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        a_ob_after_create, a_ob_before_create,
        "Outbox count must remain unchanged after failed anime create"
    );
    remove_outbox_abort_trigger(conn);

    let a_ob_before_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_a_up = update_anime(
        conn,
        UpdateAnimeInput {
            id: anime.id.clone(),
            title: Some("Fail Anime Update".into()),
            ..Default::default()
        },
    );
    assert!(
        res_a_up.is_err(),
        "update_anime must fail when outbox insertion fails"
    );
    let a_title: String = conn
        .query_row("SELECT title FROM anime WHERE id = ?1", [&anime.id], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(
        a_title, "Anime Mutator",
        "Anime title must remain unchanged after rollback"
    );
    let a_ob_after_up: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        a_ob_after_up, a_ob_before_up,
        "Outbox count must remain unchanged after failed anime update"
    );
    let a_has_up: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'update'",
            [&anime.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !a_has_up,
        "No update mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);

    let a_ob_before_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    install_outbox_abort_trigger(conn);
    let res_a_del = delete_anime(conn, &anime.id);
    assert!(
        res_a_del.is_err(),
        "delete_anime must fail when outbox insertion fails"
    );
    let a_exists: bool = conn
        .query_row("SELECT 1 FROM anime WHERE id = ?1", [&anime.id], |_| {
            Ok(true)
        })
        .unwrap();
    assert!(a_exists, "Anime row must still exist after failed delete");
    let a_ob_after_del: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        a_ob_after_del, a_ob_before_del,
        "Outbox count must remain unchanged after failed anime delete"
    );
    let a_has_del: bool = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE entity_id = ?1 AND operation = 'delete'",
            [&anime.id],
            |_| Ok(true),
        )
        .unwrap_or(false);
    assert!(
        !a_has_del,
        "No delete mutation should be written to outbox on failure"
    );
    remove_outbox_abort_trigger(conn);
}

#[test]
fn test_20_failure_injection_atomicity_capture_conversion() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atom_conv.db");
    let mut db = DbManager::new(&db_path).unwrap();
    let conn = db.connection_mut();

    let cap = CaptureDto {
        seq: 1,
        source: "telegram".into(),
        external_id: "tg_atom_conv_1".into(),
        payload: json!({ "url": "https://conv-atomic-fail.test", "title": "Conv Atomic Fail" }),
        received_at: 1700000000,
    };
    SyncEngine::commit_page_atomic(conn, &[cap], 0).unwrap();
    SyncEngine::update_inbox_review(conn, "telegram", "tg_atom_conv_1", "approved", None, None)
        .unwrap();

    install_outbox_abort_trigger(conn);
    let conv_res = SyncEngine::convert_capture(
        conn,
        "telegram",
        "tg_atom_conv_1",
        "website",
        json!({ "url": "https://conv-atomic-fail.test", "title": "Conv Atomic Fail" }),
        None,
        None,
    );
    assert!(
        conv_res.is_err(),
        "convert_capture must fail when outbox insertion fails"
    );

    let item = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
    assert_eq!(
        item.review_status, "approved",
        "Capture review_status must remain approved after conversion failure"
    );
    assert_eq!(
        item.converted_entity_id, None,
        "Capture converted_entity_id must remain None after conversion failure"
    );

    let site_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM websites WHERE raw_url = 'https://conv-atomic-fail.test'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(site_count, 0, "Website row must not exist in domain table");

    let sync_state_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM entity_sync_state WHERE entity_type = 'website'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(sync_state_count, 0, "No entity_sync_state row should exist");

    let outbox = list_outbox(conn, None, None).unwrap();
    assert!(outbox.is_empty(), "No sync_outbox rows should exist");
    remove_outbox_abort_trigger(conn);
}
