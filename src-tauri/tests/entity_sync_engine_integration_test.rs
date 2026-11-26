use chrono::Utc;
use personal_desktop_hub_lib::db::websites::{create_website, CreateWebsiteInput};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::sync::client::SyncClient;
use personal_desktop_hub_lib::services::sync::{ProcessSyncLock, SyncEngine, SyncStatus};
use rusqlite::params;
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;
use uuid::Uuid;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_01_push_success_and_outbox_state_transition() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("push_success.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://crates.io".into(),
            title: "Rust Crates".into(),
            description: Some("Package registry".into()),
            category_id: None,
            is_favorite: Some(true),
            notes: Some("Essential for Rust".into()),
            tags: Some(vec!["rust".into(), "crates".into()]),
        },
    )
    .unwrap();

    let outbox = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_manager.connection(),
        Some("pending"),
        None,
    )
    .unwrap();
    assert_eq!(outbox.len(), 1);
    let mut_id = outbox[0].mutation_id.clone();

    // Mock Worker push returning 200 OK
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .and(header("Authorization", "Bearer token-123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [mut_id],
            "server_head_mutation_seq": 1
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    let summary = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Success);
    assert_eq!(summary.pushed_count, 1);
    assert_eq!(summary.applied_count, 1);
    assert_eq!(summary.conflict_count, 0);

    // Verify outbox row transitioned to 'applied'
    let db_guard = db_mutex.lock().unwrap();
    let outbox_after =
        personal_desktop_hub_lib::db::sync_outbox::list_outbox(db_guard.connection(), None, None)
            .unwrap();
    assert_eq!(outbox_after[0].status, "applied");
    assert!(outbox_after[0].last_attempt_at.is_some());

    // Verify entity_sync_state last_synced_at was updated
    let sync_state = personal_desktop_hub_lib::db::sync_outbox::get_entity_sync_state(
        db_guard.connection(),
        "website",
        &site.id,
    )
    .unwrap()
    .unwrap();
    assert!(sync_state.last_synced_at.is_some());
}

#[tokio::test]
async fn test_02_push_partial_batch_handling() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("push_partial.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let site1 = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://site1.com".into(),
            title: "Site 1".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let site2 = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://site2.com".into(),
            title: "Site 2".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let outbox = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_manager.connection(),
        Some("pending"),
        None,
    )
    .unwrap();
    assert_eq!(outbox.len(), 2);
    let mut_id1 = outbox
        .iter()
        .find(|m| m.entity_id == site1.id)
        .unwrap()
        .mutation_id
        .clone();

    // Server only confirms mutation 1; mutation 2 is omitted from applied_mutation_ids
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [mut_id1],
            "server_head_mutation_seq": 1
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    let summary = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(summary.applied_count, 1);
    assert_eq!(summary.pending_remaining, 1);

    // Mutation 1 is applied, Mutation 2 remains pending
    let db_guard = db_mutex.lock().unwrap();
    let m1 = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_guard.connection(),
        Some("applied"),
        None,
    )
    .unwrap();
    let m2 = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_guard.connection(),
        Some("pending"),
        None,
    )
    .unwrap();
    assert_eq!(m1.len(), 1);
    assert_eq!(m1[0].entity_id, site1.id);
    assert_eq!(m2.len(), 1);
    assert_eq!(m2[0].entity_id, site2.id);
}

#[tokio::test]
async fn test_03_idempotent_retry_after_ambiguous_timeout() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("push_timeout.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let _site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://timeout-test.org".into(),
            title: "Timeout Test".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let outbox_before = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_manager.connection(),
        Some("pending"),
        None,
    )
    .unwrap();
    let original_mutation_id = outbox_before[0].mutation_id.clone();

    // 1. First push attempt fails with 504 Gateway Timeout
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(504).set_body_string("Gateway Timeout"))
        .up_to_n_times(1)
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client.clone(), lock_path.clone());
    let db_mutex = Mutex::new(db_manager);

    let summary1 = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(summary1.status, SyncStatus::Failed);

    // Verify mutation is still pending with exact same mutation_id and retry_count = 1
    {
        let db_guard = db_mutex.lock().unwrap();
        let pending = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
            db_guard.connection(),
            Some("pending"),
            None,
        )
        .unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].mutation_id, original_mutation_id);
        assert_eq!(pending[0].retry_count, 1);
    }

    // 2. Retry succeeds (server idempotently accepts the replay)
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [original_mutation_id],
            "server_head_mutation_seq": 1
        })))
        .mount(&mock_server)
        .await;

    let summary2 = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(summary2.status, SyncStatus::Success);
    assert_eq!(summary2.applied_count, 1);

    let db_guard = db_mutex.lock().unwrap();
    let applied = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_guard.connection(),
        Some("applied"),
        None,
    )
    .unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].mutation_id, original_mutation_id);
}

#[tokio::test]
async fn test_04_server_409_conflict_handling_preserves_local_entity() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("push_conflict.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://conflict-site.com".into(),
            title: "Local Title Version".into(),
            description: Some("Local notes".into()),
            category_id: None,
            is_favorite: Some(false),
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let outbox = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_manager.connection(),
        Some("pending"),
        None,
    )
    .unwrap();
    let mut_id = outbox[0].mutation_id.clone();

    // Server returns 409 Conflict with remote snapshot
    let remote_payload = json!({
        "url": "https://conflict-site.com",
        "title": "Remote Conflicting Title",
        "description": "Remote notes modified by device B",
        "is_favorite": true
    });

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "status": "conflict_detected",
            "applied_mutation_ids": [],
            "conflicts": [{
                "mutation_id": mut_id,
                "entity_type": "website",
                "entity_id": site.id,
                "client_base_version": 0,
                "server_current_version": 2,
                "server_last_device_id": "00000000-0000-4000-8000-000000000099",
                "server_payload": remote_payload,
                "reason": "version_mismatch"
            }],
            "server_head_mutation_seq": 2
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    let summary = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(summary.conflict_count, 1);

    let db_guard = db_mutex.lock().unwrap();

    // 1. Local domain entity MUST BE PRESERVED unchanged!
    let local_site =
        personal_desktop_hub_lib::db::websites::get_website(db_guard.connection(), &site.id)
            .unwrap()
            .unwrap();
    assert_eq!(local_site.title, "Local Title Version");

    // 2. Outbox item status marked 'conflict'
    let outbox_rows = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_guard.connection(),
        Some("conflict"),
        None,
    )
    .unwrap();
    assert_eq!(outbox_rows.len(), 1);
    assert_eq!(
        outbox_rows[0].error_message.as_deref(),
        Some("version_mismatch")
    );

    // 3. Row created in sync_conflicts with both snapshots and calculated field_diff
    let conflicts = SyncEngine::list_active_conflicts(db_guard.connection()).unwrap();
    assert_eq!(conflicts.len(), 1);
    let c = &conflicts[0];
    assert_eq!(c.entity_type, "website");
    assert_eq!(c.entity_id, site.id);
    assert_eq!(c.base_version, 0);
    assert_eq!(c.remote_version, 2);
    assert_eq!(c.resolution_status, "pending");
    assert_eq!(c.remote_device_id, "00000000-0000-4000-8000-000000000099");

    // Verify field_diff identified the differing fields
    assert!(c.field_diff.get("title").is_some());
    assert_eq!(c.field_diff["title"]["local"], "Local Title Version");
    assert_eq!(c.field_diff["title"]["remote"], "Remote Conflicting Title");
}

#[tokio::test]
async fn test_05_remote_create_update_delete_all_eight_entities_no_outbox_echo() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("all_eight_remote.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    // ========================================================================
    // Part 1: Remote CREATE for all 8 entities
    // ========================================================================
    let entity_types = [
        "website", "idea", "project", "game", "movie", "series", "anime", "book",
    ];

    let mut create_mutations = Vec::new();
    let mut seq = 1;

    for et in &entity_types {
        let ent_id = format!("remote-{}-1", et);
        let payload = match *et {
            "website" => {
                json!({ "id": ent_id, "url": "https://remote.org", "title": "Remote Site" })
            }
            "idea" => {
                json!({ "id": ent_id, "title": "Remote Idea", "raw_input": "An idea from peer" })
            }
            "project" => {
                json!({ "id": ent_id, "title": "Remote Project", "slug": format!("remote-proj-{}", ent_id), "category": "software", "status": "future", "priority": "high" })
            }
            "game" => {
                json!({ "id": ent_id, "title": "Remote Game", "developer": "Indie Dev", "status": "Playing" })
            }
            "movie" => {
                json!({ "id": ent_id, "title": "Remote Movie", "director": "Great Director", "status": "Plan to Watch" })
            }
            "series" => {
                json!({ "id": ent_id, "title": "Remote Series", "network": "HBO", "status": "Watching" })
            }
            "anime" => {
                json!({ "id": ent_id, "title": "Remote Anime", "studio": "Kyoto Animation", "status": "Plan to Watch" })
            }
            "book" => {
                json!({ "id": ent_id, "title": "Remote Book", "authors": "Great Author", "status": "Want to Read" })
            }
            _ => unreachable!(),
        };

        let canon_str =
            personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(&payload).unwrap();
        let hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&canon_str);

        create_mutations.push(json!({
            "mutation_seq": seq,
            "mutation_id": Uuid::new_v4().to_string(),
            "device_id": "00000000-0000-4000-8000-0000000000aa",
            "entity_type": et,
            "entity_id": ent_id,
            "operation": "create",
            "base_version": 0,
            "version": 1,
            "sync_hash": hash,
            "payload": payload,
            "created_at": 1732500000 + seq
        }));
        seq += 1;
    }

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": create_mutations,
            "mutations_after": 8,
            "server_head_mutation_seq": 8,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 8,
            "confirmed_at": 1732500010,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let pull_summary = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull_summary.status, SyncStatus::Success);
    assert_eq!(pull_summary.applied_count, 8);
    assert_eq!(pull_summary.new_watermark, 8);

    // Verify all 8 entities exist in their domain tables
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let site =
            personal_desktop_hub_lib::db::websites::get_website(conn, "remote-website-1").unwrap();
        assert!(site.is_some(), "Website must be created");

        let idea = personal_desktop_hub_lib::db::ideas::get_idea(conn, "remote-idea-1").unwrap();
        assert!(idea.is_some(), "Idea must be created");

        let proj =
            personal_desktop_hub_lib::db::projects::get_project(conn, "remote-project-1").unwrap();
        assert!(proj.is_some(), "Project must be created");

        let game = personal_desktop_hub_lib::db::games::get_game(conn, "remote-game-1").unwrap();
        assert!(game.is_some(), "Game must be created");

        let movie =
            personal_desktop_hub_lib::db::movies::get_movie(conn, "remote-movie-1").unwrap();
        assert!(movie.is_some(), "Movie must be created");

        let series =
            personal_desktop_hub_lib::db::series::get_series(conn, "remote-series-1").unwrap();
        assert!(series.is_some(), "Series must be created");

        let anime = personal_desktop_hub_lib::db::anime::get_anime(conn, "remote-anime-1").unwrap();
        assert!(anime.is_some(), "Anime must be created");

        let book = personal_desktop_hub_lib::db::books::get_book(conn, "remote-book-1").unwrap();
        assert!(book.is_some(), "Book must be created");

        // CRITICAL INVARIANT: Zero outbox echo!
        let outbox =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, None, None).unwrap();
        assert_eq!(
            outbox.len(),
            0,
            "Remote apply must NEVER generate local outbox echo mutations!"
        );
    }

    // ========================================================================
    // Part 2: Remote UPDATE for all 8 entities
    // ========================================================================
    mock_server.reset().await;
    let mut update_mutations = Vec::new();

    for et in &entity_types {
        let ent_id = format!("remote-{}-1", et);
        let payload = match *et {
            "website" => {
                json!({ "id": ent_id, "url": "https://remote.org", "title": "Remote Site (Updated)" })
            }
            "idea" => {
                json!({ "id": ent_id, "title": "Remote Idea (Updated)", "raw_input": "An idea updated by peer" })
            }
            "project" => {
                json!({ "id": ent_id, "title": "Remote Project (Updated)", "slug": format!("remote-proj-{}", ent_id), "category": "software", "status": "current", "priority": "high" })
            }
            "game" => {
                json!({ "id": ent_id, "title": "Remote Game (Updated)", "status": "Completed" })
            }
            "movie" => {
                json!({ "id": ent_id, "title": "Remote Movie (Updated)", "status": "Watched" })
            }
            "series" => {
                json!({ "id": ent_id, "title": "Remote Series (Updated)", "status": "Completed" })
            }
            "anime" => {
                json!({ "id": ent_id, "title": "Remote Anime (Updated)", "status": "Completed" })
            }
            "book" => json!({ "id": ent_id, "title": "Remote Book (Updated)", "status": "Read" }),
            _ => unreachable!(),
        };

        let canon_str =
            personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(&payload).unwrap();
        let hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&canon_str);

        update_mutations.push(json!({
            "mutation_seq": seq,
            "mutation_id": Uuid::new_v4().to_string(),
            "device_id": "00000000-0000-4000-8000-0000000000aa",
            "entity_type": et,
            "entity_id": ent_id,
            "operation": "update",
            "base_version": 1,
            "version": 2,
            "sync_hash": hash,
            "payload": payload,
            "created_at": 1732500000 + seq
        }));
        seq += 1;
    }

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": update_mutations,
            "mutations_after": 16,
            "server_head_mutation_seq": 16,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 16,
            "confirmed_at": 1732500020,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let pull_summary2 = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull_summary2.applied_count, 8);
    assert_eq!(pull_summary2.new_watermark, 16);

    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();
        let site = personal_desktop_hub_lib::db::websites::get_website(conn, "remote-website-1")
            .unwrap()
            .unwrap();
        assert_eq!(site.title, "Remote Site (Updated)");
        let outbox =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, None, None).unwrap();
        assert_eq!(outbox.len(), 0, "No echo on update!");
    }

    // ========================================================================
    // Part 3: Remote DELETE for all 8 entities
    // ========================================================================
    mock_server.reset().await;
    let mut delete_mutations = Vec::new();

    for et in &entity_types {
        let ent_id = format!("remote-{}-1", et);
        let canon_str = "{}";
        let hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(canon_str);

        delete_mutations.push(json!({
            "mutation_seq": seq,
            "mutation_id": Uuid::new_v4().to_string(),
            "device_id": "00000000-0000-4000-8000-0000000000aa",
            "entity_type": et,
            "entity_id": ent_id,
            "operation": "delete",
            "base_version": 2,
            "version": 3,
            "sync_hash": hash,
            "payload": {},
            "created_at": 1732500000 + seq
        }));
        seq += 1;
    }

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": delete_mutations,
            "mutations_after": 24,
            "server_head_mutation_seq": 24,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 24,
            "confirmed_at": 1732500030,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let pull_summary3 = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull_summary3.applied_count, 8);
    assert_eq!(pull_summary3.new_watermark, 24);

    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let site =
            personal_desktop_hub_lib::db::websites::get_website(conn, "remote-website-1").unwrap();
        assert!(site.is_none(), "Website must be deleted");

        let tombstone_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_id LIKE 'remote-%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            tombstone_count, 8,
            "Deletion tombstones must exist for all 8 entities"
        );

        let outbox =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, None, None).unwrap();
        assert_eq!(outbox.len(), 0, "No echo on delete!");
    }
}

#[tokio::test]
async fn test_06_dirty_local_versus_remote_update_conflict() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("dirty_local.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();

    // 1. Create a local website. It has a pending outbox create mutation.
    let site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://dirty.local".into(),
            title: "Local Offline Title".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    // 2. Peer sends a remote update for the exact same entity_id
    let peer_payload = json!({
        "url": "https://dirty.local",
        "title": "Peer Conflicting Title",
        "description": "Peer added description"
    });
    let canon_str =
        personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(&peer_payload).unwrap();
    let hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&canon_str);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 1,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-000000000099",
                "entity_type": "website",
                "entity_id": site.id,
                "operation": "update",
                "base_version": 1,
                "version": 2,
                "sync_hash": hash,
                "payload": peer_payload,
                "created_at": 1732500050
            }],
            "mutations_after": 1,
            "server_head_mutation_seq": 1,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 1,
            "confirmed_at": 1732500055,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    let pull_summary = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull_summary.conflict_count, 1);
    assert_eq!(pull_summary.applied_count, 0);

    let db_guard = db_mutex.lock().unwrap();

    // Local entity is PRESERVED
    let local_site =
        personal_desktop_hub_lib::db::websites::get_website(db_guard.connection(), &site.id)
            .unwrap()
            .unwrap();
    assert_eq!(local_site.title, "Local Offline Title");

    // Local outbox is marked 'conflict'
    let outbox = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_guard.connection(),
        Some("conflict"),
        None,
    )
    .unwrap();
    assert_eq!(outbox.len(), 1);

    // Conflict is recorded
    let conflicts = SyncEngine::list_active_conflicts(db_guard.connection()).unwrap();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].entity_id, site.id);
    assert_eq!(
        conflicts[0].field_diff["title"]["local"],
        "Local Offline Title"
    );
    assert_eq!(
        conflicts[0].field_diff["title"]["remote"],
        "Peer Conflicting Title"
    );
}

#[tokio::test]
async fn test_07_dirty_local_versus_remote_tombstone_conflict() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("dirty_tombstone.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();

    // Local edit queued
    let site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://tombstone.test".into(),
            title: "Local Unsaved Work".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    // Peer deleted this entity remotely
    let canon_str = "{}";
    let hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(canon_str);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 1,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-000000000099",
                "entity_type": "website",
                "entity_id": site.id,
                "operation": "delete",
                "base_version": 1,
                "version": 2,
                "sync_hash": hash,
                "payload": {},
                "created_at": 1732500050
            }],
            "mutations_after": 1,
            "server_head_mutation_seq": 1,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 1,
            "confirmed_at": 1732500055,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    let summary = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(summary.conflict_count, 1);

    // Entity is NOT deleted locally! Local row preserved.
    let db_guard = db_mutex.lock().unwrap();
    let local =
        personal_desktop_hub_lib::db::websites::get_website(db_guard.connection(), &site.id)
            .unwrap();
    assert!(
        local.is_some(),
        "Local entity must NOT be deleted on conflict with remote tombstone!"
    );
}

#[tokio::test]
async fn test_08_canonical_hash_mismatch_aborts_pull_and_rolls_back() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("hash_mismatch.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Mutation with forged/tampered hash
    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 1,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-000000000099",
                "entity_type": "website",
                "entity_id": "tampered-site-1",
                "operation": "create",
                "base_version": 0,
                "version": 1,
                "sync_hash": "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
                "payload": { "url": "https://legit.org", "title": "Tampered" },
                "created_at": 1732500050
            }],
            "mutations_after": 1,
            "server_head_mutation_seq": 1,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Failed);
    assert!(summary
        .error_message
        .unwrap()
        .contains("Sync hash mismatch"));

    let db_guard = db_mutex.lock().unwrap();
    // Domain row was rolled back
    let site = personal_desktop_hub_lib::db::websites::get_website(
        db_guard.connection(),
        "tampered-site-1",
    )
    .unwrap();
    assert!(site.is_none());

    // Cursor remains at 0
    let cursor = SyncEngine::get_last_remote_mutation_seq(db_guard.connection()).unwrap();
    assert_eq!(cursor, 0);
}

#[tokio::test]
async fn test_09_ordered_pull_pagination_own_mutation_filtering_and_cursor_advancement() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("pull_pagination.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Page 1: Mutations 1 and 3 (seq 2 was caller's own mutation and filtered out by Worker)
    let p1_canon = personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(
        &json!({ "url": "https://p1.org", "title": "P1" }),
    )
    .unwrap();
    let p1_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&p1_canon);
    let p3_canon = personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(
        &json!({ "url": "https://p3.org", "title": "P3" }),
    )
    .unwrap();
    let p3_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&p3_canon);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [
                {
                    "mutation_seq": 1,
                    "mutation_id": Uuid::new_v4().to_string(),
                    "device_id": "00000000-0000-4000-8000-0000000000aa",
                    "entity_type": "website",
                    "entity_id": "p-1",
                    "operation": "create",
                    "base_version": 0,
                    "version": 1,
                    "sync_hash": p1_hash,
                    "payload": { "url": "https://p1.org", "title": "P1" },
                    "created_at": 1732500001
                },
                {
                    "mutation_seq": 3,
                    "mutation_id": Uuid::new_v4().to_string(),
                    "device_id": "00000000-0000-4000-8000-0000000000aa",
                    "entity_type": "website",
                    "entity_id": "p-3",
                    "operation": "create",
                    "base_version": 0,
                    "version": 1,
                    "sync_hash": p3_hash,
                    "payload": { "url": "https://p3.org", "title": "P3" },
                    "created_at": 1732500003
                }
            ],
            "mutations_after": 3,
            "server_head_mutation_seq": 3,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 3,
            "confirmed_at": 1732500010,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Success);
    assert_eq!(summary.applied_count, 2);
    assert_eq!(summary.new_watermark, 3);

    // Verify cursor in SQLite is durably 3
    let db_guard = db_mutex.lock().unwrap();
    let cursor = SyncEngine::get_last_remote_mutation_seq(db_guard.connection()).unwrap();
    assert_eq!(cursor, 3);
}

#[tokio::test]
async fn test_10_durable_commit_before_cloud_ack_and_retry_on_network_failure() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("durable_ack_retry.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    let p1_canon = personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(
        &json!({ "url": "https://ack.org", "title": "Ack Site" }),
    )
    .unwrap();
    let p1_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&p1_canon);

    // Pull succeeds
    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 1,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-0000000000aa",
                "entity_type": "website",
                "entity_id": "ack-1",
                "operation": "create",
                "base_version": 0,
                "version": 1,
                "sync_hash": p1_hash,
                "payload": { "url": "https://ack.org", "title": "Ack Site" },
                "created_at": 1732500001
            }],
            "mutations_after": 1,
            "server_head_mutation_seq": 1,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    // Confirmation drops / fails with 500
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(500).set_body_string("D1 error on confirm"))
        .up_to_n_times(1)
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client.clone(), lock_path.clone());

    let summary1 = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(summary1.applied_count, 1);
    assert_eq!(summary1.new_watermark, 1);

    // Invariant: The local transaction is ALREADY committed in SQLite!
    {
        let db_guard = db_mutex.lock().unwrap();
        let site =
            personal_desktop_hub_lib::db::websites::get_website(db_guard.connection(), "ack-1")
                .unwrap();
        assert!(
            site.is_some(),
            "Domain entity must remain committed despite dropped cloud confirmation!"
        );
        let durable_seq = SyncEngine::get_last_remote_mutation_seq(db_guard.connection()).unwrap();
        assert_eq!(durable_seq, 1);
        let cloud_seq =
            SyncEngine::get_last_cloud_confirmed_mutation_seq(db_guard.connection()).unwrap();
        assert_eq!(
            cloud_seq, 0,
            "Cloud confirmed sequence has not advanced yet"
        );
    }

    // Next cycle: confirm succeeds and pull returns no new mutations (since=1)
    mock_server.reset().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 1,
            "confirmed_at": 1732500015,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [],
            "mutations_after": 1,
            "server_head_mutation_seq": 1,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    let summary2 = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(summary2.status, SyncStatus::UpToDate);

    // Cloud confirmed sequence now caught up
    {
        let db_guard = db_mutex.lock().unwrap();
        let cloud_seq =
            SyncEngine::get_last_cloud_confirmed_mutation_seq(db_guard.connection()).unwrap();
        assert_eq!(cloud_seq, 1);
    }
}

#[tokio::test]
async fn test_11_injected_local_sqlite_failure_rolls_back_atomically() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("sqlite_abort.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();

    // Create a failure injection trigger on entity_sync_state
    {
        let conn = db_manager.connection();
        conn.execute(
            r#"
            CREATE TRIGGER trg_inject_abort_on_sync_state
            BEFORE INSERT ON entity_sync_state
            FOR EACH ROW
            WHEN NEW.entity_id = 'abort-site-1'
            BEGIN
                SELECT RAISE(ABORT, 'injected_sqlite_failure_on_sync_state');
            END;
            "#,
            [],
        )
        .unwrap();
    }

    let db_mutex = Mutex::new(db_manager);

    let canon = personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(
        &json!({ "url": "https://abort.org", "title": "Abort" }),
    )
    .unwrap();
    let hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&canon);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 1,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-0000000000aa",
                "entity_type": "website",
                "entity_id": "abort-site-1",
                "operation": "create",
                "base_version": 0,
                "version": 1,
                "sync_hash": hash,
                "payload": { "url": "https://abort.org", "title": "Abort" },
                "created_at": 1732500001
            }],
            "mutations_after": 1,
            "server_head_mutation_seq": 1,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Failed);

    let db_guard = db_mutex.lock().unwrap();
    // Domain row rolled back
    let site =
        personal_desktop_hub_lib::db::websites::get_website(db_guard.connection(), "abort-site-1")
            .unwrap();
    assert!(site.is_none());

    // Cursor remains 0
    let cursor = SyncEngine::get_last_remote_mutation_seq(db_guard.connection()).unwrap();
    assert_eq!(cursor, 0);
}

#[tokio::test]
async fn test_12_process_locking_and_stale_in_flight_recovery() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("locking_recovery.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();

    // 1. Verify locking prevents concurrent run
    let held_lock = ProcessSyncLock::try_acquire(&lock_path).unwrap().unwrap();

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client.clone(), lock_path.clone());
    let db_mutex = Mutex::new(db_manager);

    let push_res = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(push_res.status, SyncStatus::SkippedLocked);

    let pull_res = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull_res.status, SyncStatus::SkippedLocked);

    // Release lock
    drop(held_lock);

    // 2. Simulate prior process crash leaving mutation in 'in_flight' status
    let mut_id = Uuid::new_v4().to_string();
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            r#"
            INSERT INTO sync_outbox (
                id, mutation_id, entity_type, entity_id, operation,
                base_version, payload, status, retry_count, last_attempt_at, created_at, updated_at
            ) VALUES (?1, ?2, 'website', 'stale-1', 'create', 0, '{}', 'in_flight', 1, ?3, ?3, ?3)
            "#,
            params![Uuid::new_v4().to_string(), mut_id, now],
        )
        .unwrap();
    }

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [mut_id],
            "server_head_mutation_seq": 1
        })))
        .mount(&mock_server)
        .await;

    // Running push recovers the stale in_flight row, submits it with original mutation_id, and marks applied
    let summary = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Success);
    assert_eq!(summary.applied_count, 1);

    let db_guard = db_mutex.lock().unwrap();
    let applied = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_guard.connection(),
        Some("applied"),
        None,
    )
    .unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].mutation_id, mut_id);
}

#[tokio::test]
async fn test_13_bootstrap_legacy_records_across_all_eight_entity_types() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("legacy_bootstrap_8.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let now = Utc::now().to_rfc3339();

    // Insert untracked legacy entities across all 8 entity types
    {
        let conn = db_manager.connection();

        // 1. Website
        conn.execute(
            "INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at) VALUES ('leg-site-1', 'https://legacy-site.org', 'https://legacy-site.org', 'Legacy Site', 0, 0, ?1, ?1)",
            params![&now],
        ).unwrap();

        // 2. Idea
        conn.execute(
            "INSERT INTO ideas (id, title, raw_input, is_favorite, created_at, updated_at) VALUES ('leg-idea-1', 'Legacy Idea', 'Some raw idea text', 0, ?1, ?1)",
            params![&now],
        ).unwrap();

        // 3. Project
        conn.execute(
            "INSERT INTO projects (id, title, slug, category, status, priority, created_at, updated_at) VALUES ('leg-proj-1', 'Legacy Proj', 'legacy-proj', 'software', 'current', 'medium', ?1, ?1)",
            params![&now],
        ).unwrap();

        // 4. Game
        conn.execute(
            "INSERT INTO games (id, title, status, created_at, updated_at) VALUES ('leg-game-1', 'Legacy Game', 'Playing', ?1, ?1)",
            params![&now],
        ).unwrap();

        // 5. Movie
        conn.execute(
            "INSERT INTO movies (id, title, status, created_at, updated_at) VALUES ('leg-movie-1', 'Legacy Movie', 'Plan to Watch', ?1, ?1)",
            params![&now],
        ).unwrap();

        // 6. Series
        conn.execute(
            "INSERT INTO series (id, title, status, created_at, updated_at) VALUES ('leg-series-1', 'Legacy Series', 'Watching', ?1, ?1)",
            params![&now],
        ).unwrap();

        // 7. Anime
        conn.execute(
            "INSERT INTO anime (id, title, status, created_at, updated_at) VALUES ('leg-anime-1', 'Legacy Anime', 'Plan to Watch', ?1, ?1)",
            params![&now],
        ).unwrap();

        // 8. Book
        conn.execute(
            "INSERT INTO books (id, title, authors, status, created_at, updated_at) VALUES ('leg-book-1', 'Legacy Book', 'Author Name', 'Want to Read', ?1, ?1)",
            params![&now],
        ).unwrap();
    }

    // Run bounded bootstrap across all 8 types
    let bootstrapped =
        SyncEngine::bootstrap_legacy_entities_bounded(db_manager.connection_mut(), 50).unwrap();
    assert_eq!(
        bootstrapped, 8,
        "Must bootstrap all 8 untracked legacy entities"
    );

    // Verify all 8 entities now have valid entity_sync_state and pending create outbox rows
    {
        let conn = db_manager.connection();
        let entity_types = [
            "website", "idea", "project", "game", "movie", "series", "anime", "book",
        ];

        for et in &entity_types {
            let (v, is_del, hash): (i64, i64, String) = conn
                .query_row(
                    "SELECT version, is_deleted, sync_hash FROM entity_sync_state WHERE entity_type = ?1",
                    params![et],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .unwrap();
            assert_eq!(v, 1, "Initial bootstrap version must be 1 for {}", et);
            assert_eq!(
                is_del, 0,
                "Initial bootstrap is_deleted must be 0 for {}",
                et
            );
            assert!(
                !hash.is_empty(),
                "Initial bootstrap hash must not be empty for {}",
                et
            );

            let outbox =
                personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                    .unwrap();
            let mut_row = outbox
                .iter()
                .find(|m| m.entity_type == *et)
                .expect("Outbox row must exist");
            assert_eq!(mut_row.operation, "create");
            assert_eq!(mut_row.base_version, 0);
            assert_eq!(mut_row.status, "pending");
            assert!(!mut_row.mutation_id.is_empty());
        }
    }

    // Running bootstrap again is an idempotent no-op: zero additional rows
    let second_run =
        SyncEngine::bootstrap_legacy_entities_bounded(db_manager.connection_mut(), 50).unwrap();
    assert_eq!(
        second_run, 0,
        "Subsequent bootstrap must find 0 untracked entities"
    );
}

#[tokio::test]
async fn test_14_exact_stage_7_2_pull_contract_and_cursor_advancement_across_filtered_pages() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("pull_contract.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let device_id = {
        let db_guard = db_mutex.lock().unwrap();
        personal_desktop_hub_lib::db::sync_outbox::get_or_create_device_id(db_guard.connection())
            .unwrap()
    };

    // Page 1: Server returns mutations_after = 5, has_more_mutations = true, but mutations = []
    // because all 5 mutations were from this device (own-device mutations filtered by server)
    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .and(query_param("mutations_after", "0"))
        .and(query_param("mutations_limit", "2"))
        .and(query_param("device_id", &device_id))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [],
            "mutations_after": 5,
            "server_head_mutation_seq": 10,
            "has_more_mutations": true
        })))
        .mount(&mock_server)
        .await;

    // Acknowledgement for page 1 watermark (5)
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": device_id,
            "confirmed_mutation_seq": 5,
            "confirmed_at": 1732500005,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    // Page 2: Client queries with mutations_after = 5. Server returns peer mutation at seq 7.
    let payload2 = json!({ "id": "peer-site-page2", "url": "https://peer.page2", "title": "Peer Page 2 Site" });
    let canon2 =
        personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(&payload2).unwrap();
    let hash2 = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&canon2);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .and(query_param("mutations_after", "5"))
        .and(query_param("mutations_limit", "2"))
        .and(query_param("device_id", &device_id))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 7,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-0000000000bb",
                "entity_type": "website",
                "entity_id": "peer-site-page2",
                "operation": "create",
                "base_version": 0,
                "version": 1,
                "sync_hash": hash2,
                "payload": payload2,
                "created_at": 1732500007
            }],
            "mutations_after": 7,
            "server_head_mutation_seq": 7,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    // Acknowledgement for page 2 watermark (7)
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": device_id,
            "confirmed_mutation_seq": 7,
            "confirmed_at": 1732500007,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let summary = engine.sync_entities_pull(&db_mutex, 2, 5).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Success);
    assert_eq!(summary.applied_count, 1);
    assert_eq!(summary.new_watermark, 7);
    assert_eq!(summary.pages_processed, 2);

    // Verify cursor in SQLite is at 7
    {
        let db_guard = db_mutex.lock().unwrap();
        let durable_seq = SyncEngine::get_last_remote_mutation_seq(db_guard.connection()).unwrap();
        assert_eq!(durable_seq, 7);

        let peer_site = personal_desktop_hub_lib::db::websites::get_website(
            db_guard.connection(),
            "peer-site-page2",
        )
        .unwrap();
        assert!(peer_site.is_some());
    }
}

#[tokio::test]
async fn test_15_v7_schema_check_constraints_and_resolution_status_reconciliation() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("v7_schema_check.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();

    // 1. Verify schema CHECK constraint rejects invalid outbox status such as 'conflict_held' or 'rejected'
    {
        let conn = db_manager.connection();
        let err1 = conn.execute(
            r#"
            INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status)
            VALUES ('out-bad-1', '00000000-0000-4000-8000-000000000001', 'website', 'w1', 'create', 0, '{}', 'conflict_held')
            "#,
            [],
        );
        assert!(err1.is_err(), "Must reject status 'conflict_held'");

        let err2 = conn.execute(
            r#"
            INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status)
            VALUES ('out-bad-2', '00000000-0000-4000-8000-000000000002', 'website', 'w2', 'create', 0, '{}', 'rejected')
            "#,
            [],
        );
        assert!(err2.is_err(), "Must reject status 'rejected'");

        // Rejects invalid resolution_status such as 'active'
        let err3 = conn.execute(
            r#"
            INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status)
            VALUES ('conf-bad-1', 'website', 'w1', 0, 1, 1, '{}', '{}', '{}', 'dev-1', 100, 'active')
            "#,
            [],
        );
        assert!(err3.is_err(), "Must reject resolution_status 'active'");
    }

    // 2. Perform local create and simulate push 409 conflict
    let site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://schema-test.org".into(),
            title: "Local Schema Title".into(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let outbox = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
        db_manager.connection(),
        Some("pending"),
        None,
    )
    .unwrap();
    let mut_id = outbox[0].mutation_id.clone();

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "status": "conflict_detected",
            "applied_mutation_ids": [],
            "server_head_mutation_seq": 10,
            "conflicts": [{
                "mutation_id": mut_id,
                "entity_type": "website",
                "entity_id": site.id,
                "client_base_version": 0,
                "server_current_version": 2,
                "server_last_device_id": "00000000-0000-4000-8000-0000000000cc",
                "server_payload": { "id": site.id, "title": "Server Remote Title" },
                "reason": "base_version_mismatch"
            }]
        })))
        .mount(&mock_server)
        .await;

    let push_res = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(push_res.conflict_count, 1);

    // 3. Inspect actual database columns and values:
    // sync_outbox.status must be exactly 'conflict'
    // sync_conflicts.resolution_status must be exactly 'pending'
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let outbox_status: String = conn
            .query_row(
                "SELECT status FROM sync_outbox WHERE entity_id = ?1",
                [&site.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            outbox_status, "conflict",
            "Outbox status must be 'conflict'"
        );

        let conflict_resolution: String = conn
            .query_row(
                "SELECT resolution_status FROM sync_conflicts WHERE entity_id = ?1",
                [&site.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            conflict_resolution, "pending",
            "Conflict resolution_status must be 'pending'"
        );

        let active_conflicts = SyncEngine::list_active_conflicts(conn).unwrap();
        assert_eq!(active_conflicts.len(), 1);
        assert_eq!(active_conflicts[0].entity_id, site.id);
        assert_eq!(active_conflicts[0].resolution_status, "pending");
    }
}

#[tokio::test]
async fn test_16_repeated_remote_mutations_while_conflict_is_pending() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("repeated_conflict.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();

    // 1. Create a local website. It has a pending outbox create mutation.
    let site = create_website(
        db_manager.connection_mut(),
        CreateWebsiteInput {
            url: "https://repeated-conflict.org".into(),
            title: "Local Offline Work".into(),
            description: Some("Initial local notes".into()),
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path);
    let db_mutex = Mutex::new(db_manager);

    // ========================================================================
    // Cycle 1: First remote mutation arrives (seq 10, v2)
    // ========================================================================
    let p1 = json!({
        "id": site.id,
        "url": "https://repeated-conflict.org",
        "title": "Remote Version 2"
    });
    let p1_canon =
        personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(&p1).unwrap();
    let p1_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&p1_canon);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 10,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-0000000000aa",
                "entity_type": "website",
                "entity_id": site.id,
                "operation": "update",
                "base_version": 1,
                "version": 2,
                "sync_hash": p1_hash,
                "payload": p1,
                "created_at": 1732500010
            }],
            "mutations_after": 10,
            "server_head_mutation_seq": 10,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 10,
            "confirmed_at": 1732500012,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let pull1 = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull1.conflict_count, 1);
    assert_eq!(pull1.applied_count, 0);
    assert_eq!(pull1.new_watermark, 10);

    // Verify Cycle 1 state:
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        // Local domain row preserved
        let local = personal_desktop_hub_lib::db::websites::get_website(conn, &site.id)
            .unwrap()
            .unwrap();
        assert_eq!(local.title, "Local Offline Work");

        // Conflict recorded with remote v2
        let conflicts = SyncEngine::list_active_conflicts(conn).unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].remote_version, 2);
        assert_eq!(conflicts[0].remote_payload["title"], "Remote Version 2");
        assert_eq!(conflicts[0].local_payload["title"], "Local Offline Work");

        // Outbox row in conflict
        let outbox_status: String = conn
            .query_row(
                "SELECT status FROM sync_outbox WHERE entity_id = ?1",
                [&site.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(outbox_status, "conflict");
    }

    // ========================================================================
    // Cycle 2: Second remote mutation arrives for the SAME entity (seq 20, v3)
    // while the local conflict is STILL pending!
    // ========================================================================
    mock_server.reset().await;

    let p2 = json!({
        "id": site.id,
        "url": "https://repeated-conflict.org",
        "title": "Remote Version 3 (Even Newer)"
    });
    let p2_canon =
        personal_desktop_hub_lib::db::sync_outbox::to_canonical_json_string(&p2).unwrap();
    let p2_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&p2_canon);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "mutations": [{
                "mutation_seq": 20,
                "mutation_id": Uuid::new_v4().to_string(),
                "device_id": "00000000-0000-4000-8000-0000000000aa",
                "entity_type": "website",
                "entity_id": site.id,
                "operation": "update",
                "base_version": 2,
                "version": 3,
                "sync_hash": p2_hash,
                "payload": p2,
                "created_at": 1732500020
            }],
            "mutations_after": 20,
            "server_head_mutation_seq": 20,
            "has_more_mutations": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "00000000-0000-4000-8000-000000000001",
            "confirmed_mutation_seq": 20,
            "confirmed_at": 1732500022,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let pull2 = engine.sync_entities_pull(&db_mutex, 50, 5).await.unwrap();
    assert_eq!(pull2.conflict_count, 1);
    assert_eq!(pull2.applied_count, 0);
    assert_eq!(pull2.new_watermark, 20);

    // ========================================================================
    // Assert Invariants on Repeated Conflict:
    // 1. No remote mutation silently discarded.
    // 2. Local entity remains preserved.
    // 3. Conflict record retains latest remote state (v3, new payload).
    // 4. Cursor advances to 20 (no stalling, no unrecorded work).
    // 5. Partial unique index respected (exactly 1 pending conflict row).
    // ========================================================================
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        // 1. Local entity unaltered
        let local = personal_desktop_hub_lib::db::websites::get_website(conn, &site.id)
            .unwrap()
            .unwrap();
        assert_eq!(
            local.title, "Local Offline Work",
            "Local domain entity must remain preserved!"
        );

        // 2. Exactly 1 active conflict row in sync_conflicts (uq_active_sync_conflicts respected)
        let total_conflicts: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_conflicts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total_conflicts, 1, "Exactly one conflict row must exist");

        // 3. Conflict record retains the updated remote state (v3) and diff against local
        let conflicts = SyncEngine::list_active_conflicts(conn).unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(
            conflicts[0].remote_version, 3,
            "Remote version must update to 3"
        );
        assert_eq!(
            conflicts[0].remote_payload["title"],
            "Remote Version 3 (Even Newer)"
        );
        assert_eq!(conflicts[0].local_payload["title"], "Local Offline Work");
        assert_eq!(
            conflicts[0].field_diff["title"]["remote"],
            "Remote Version 3 (Even Newer)"
        );
        assert_eq!(
            conflicts[0].field_diff["title"]["local"],
            "Local Offline Work"
        );

        // 4. Cursor advanced to 20
        let watermark = SyncEngine::get_last_remote_mutation_seq(conn).unwrap();
        assert_eq!(
            watermark, 20,
            "Durable sequence watermark must advance to 20"
        );
    }
}

#[tokio::test]
async fn test_17_first_update_and_delete_of_untracked_entity_and_ordered_push() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("first_update_delete_legacy.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();

    // Insert two pre-V7 legacy entities directly into `websites` without any entity_sync_state or sync_outbox rows
    let now = Utc::now().to_rfc3339();
    {
        let conn = db_manager.connection();
        conn.execute(
            r#"
            INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
            VALUES ('legacy-site-update', 'https://legacy-update.org', 'https://legacy-update.org', 'Pre-V7 Update Site', 0, 0, ?1, ?1)
            "#,
            params![&now],
        )
        .unwrap();

        conn.execute(
            r#"
            INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
            VALUES ('legacy-site-delete', 'https://legacy-delete.org', 'https://legacy-delete.org', 'Pre-V7 Delete Site', 0, 0, ?1, ?1)
            "#,
            params![&now],
        )
        .unwrap();

        let sync_state_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entity_sync_state WHERE entity_id IN ('legacy-site-update', 'legacy-site-delete')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            sync_state_count, 0,
            "No sync metadata must exist for legacy entities initially"
        );
    }

    // ========================================================================
    // Path A: User updates a pre-V7 legacy entity for the first time
    // Must generate a full-snapshot `create` mutation at base_version = 0, version = 1
    // ========================================================================
    let updated_website = personal_desktop_hub_lib::db::websites::update_website(
        db_manager.connection_mut(),
        personal_desktop_hub_lib::db::websites::UpdateWebsiteInput {
            id: "legacy-site-update".into(),
            url: None,
            title: Some("Updated Pre-V7 Site".into()),
            description: Some("Added notes on legacy entity".into()),
            category_id: None,
            is_favorite: None,
            is_archived: None,
            notes: None,
            tags: None,
        },
    )
    .unwrap();
    assert_eq!(updated_website.title, "Updated Pre-V7 Site");

    // Inspect the generated outbox row for the legacy update
    let update_mutation = {
        let conn = db_manager.connection();
        let outbox =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(outbox.len(), 1);
        let m = &outbox[0];
        assert_eq!(m.entity_id, "legacy-site-update");
        assert_eq!(
            m.operation, "create",
            "First update on untracked entity must enqueue 'create'"
        );
        assert_eq!(m.base_version, 0, "Base version must be 0");
        let payload: serde_json::Value = serde_json::from_str(&m.payload).unwrap();
        assert_eq!(payload["title"], "Updated Pre-V7 Site");
        m.clone()
    };

    // ========================================================================
    // Path B: User deletes a pre-V7 legacy entity for the first time
    // Must atomically enqueue:
    // (a) create at base_version = 0, version = 1 with pre-delete snapshot
    // (b) delete at base_version = 1, version = 2 with {} payload
    // and set entity_sync_state version = 2, is_deleted = 1
    // ========================================================================
    let deleted = personal_desktop_hub_lib::db::websites::delete_website(
        db_manager.connection_mut(),
        "legacy-site-delete",
    )
    .unwrap();
    assert!(deleted);

    let (del_create_mut, del_delete_mut) = {
        let conn = db_manager.connection();
        let outbox =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(
            outbox.len(),
            3,
            "Total pending outbox mutations must be 3 (1 from update, 2 from delete)"
        );

        let del_create = outbox
            .iter()
            .find(|o| o.entity_id == "legacy-site-delete" && o.operation == "create")
            .expect("Pre-delete create mutation must exist");
        assert_eq!(del_create.base_version, 0);
        let del_create_payload: serde_json::Value =
            serde_json::from_str(&del_create.payload).unwrap();
        assert_eq!(del_create_payload["title"], "Pre-V7 Delete Site");

        let del_delete = outbox
            .iter()
            .find(|o| o.entity_id == "legacy-site-delete" && o.operation == "delete")
            .expect("Delete mutation must exist");
        assert_eq!(del_delete.base_version, 1);
        assert_eq!(del_delete.payload, "{}");

        let state: (i64, i64) = conn
            .query_row(
                "SELECT version, is_deleted FROM entity_sync_state WHERE entity_id = 'legacy-site-delete'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(state.0, 2, "Local version must be 2 after delete");
        assert_eq!(state.1, 1, "is_deleted must be 1");

        (del_create.clone(), del_delete.clone())
    };

    // ========================================================================
    // Push Cycle 1: Engine must only push the two `create` mutations.
    // The dependent `delete` mutation must NOT be sent in the same batch.
    // ========================================================================
    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path.clone());
    let db_mutex = Mutex::new(db_manager);

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [update_mutation.mutation_id, del_create_mut.mutation_id],
            "server_head_mutation_seq": 2
        })))
        .mount(&mock_server)
        .await;

    let push_summary1 = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(
        push_summary1.pushed_count, 2,
        "Cycle 1 must push exactly 2 create mutations"
    );
    assert_eq!(push_summary1.conflict_count, 0);

    // Verify Cycle 1 state in outbox:
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let applied =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("applied"), None)
                .unwrap();
        assert_eq!(applied.len(), 2);

        let pending =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(pending.len(), 1, "Dependent delete must still be pending");
        assert_eq!(pending[0].mutation_id, del_delete_mut.mutation_id);
    }

    // ========================================================================
    // Push Cycle 2: Now that `create` is applied, engine pushes the dependent `delete`.
    // ========================================================================
    mock_server.reset().await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [del_delete_mut.mutation_id],
            "server_head_mutation_seq": 3
        })))
        .mount(&mock_server)
        .await;

    let push_summary2 = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(
        push_summary2.pushed_count, 1,
        "Cycle 2 must push the 1 dependent delete mutation"
    );
    assert_eq!(push_summary2.conflict_count, 0);

    // Verify all 3 mutations are now applied
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let applied =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("applied"), None)
                .unwrap();
        assert_eq!(applied.len(), 3, "All 3 mutations must be applied");

        let pending =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(pending.len(), 0, "No pending mutations remain");
    }
}

#[tokio::test]
async fn test_18_engine_does_not_send_dependent_delete_when_create_conflicts() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("dependent_delete_conflict.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let mut db_manager = DbManager::new(&db_path).unwrap();

    let now = Utc::now().to_rfc3339();
    {
        let conn = db_manager.connection();
        conn.execute(
            r#"
            INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
            VALUES ('legacy-conflict-del', 'https://conflict-del.org', 'https://conflict-del.org', 'Pre-V7 Site', 0, 0, ?1, ?1)
            "#,
            params![&now],
        )
        .unwrap();
    }

    // First delete on untracked entity: enqueues create (v1) and delete (v2)
    personal_desktop_hub_lib::db::websites::delete_website(
        db_manager.connection_mut(),
        "legacy-conflict-del",
    )
    .unwrap();

    let (create_mut, delete_mut) = {
        let conn = db_manager.connection();
        let outbox =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        let c = outbox
            .iter()
            .find(|o| o.operation == "create")
            .unwrap()
            .clone();
        let d = outbox
            .iter()
            .find(|o| o.operation == "delete")
            .unwrap()
            .clone();
        (c, d)
    };

    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path.clone());
    let db_mutex = Mutex::new(db_manager);

    // Push Cycle 1: Server rejects the `create` mutation with 409 conflict
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "status": "conflict_detected",
            "applied_mutation_ids": [],
            "server_head_mutation_seq": 10,
            "conflicts": [{
                "mutation_id": create_mut.mutation_id,
                "entity_type": "website",
                "entity_id": "legacy-conflict-del",
                "client_base_version": 0,
                "server_current_version": 2,
                "server_last_device_id": "00000000-0000-4000-8000-0000000000cc",
                "server_payload": { "id": "legacy-conflict-del", "title": "Server Existing Site" },
                "reason": "base_version_mismatch"
            }]
        })))
        .mount(&mock_server)
        .await;

    let push_summary1 = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(push_summary1.conflict_count, 1);

    // Verify create mutation transitioned to 'conflict'
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let s_create: String = conn
            .query_row(
                "SELECT status FROM sync_outbox WHERE id = ?1",
                [&create_mut.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(s_create, "conflict");

        let s_delete: String = conn
            .query_row(
                "SELECT status FROM sync_outbox WHERE id = ?1",
                [&delete_mut.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            s_delete, "pending",
            "Dependent delete must remain in pending"
        );

        let conflicts = SyncEngine::list_active_conflicts(conn).unwrap();
        assert_eq!(conflicts.len(), 1);
    }

    // Push Cycle 2: list_pending_for_push must NOT select the dependent delete while create is in conflict!
    // Therefore, pushed_count must be 0 and no push HTTP request should even be needed.
    mock_server.reset().await;

    let push_summary2 = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(
        push_summary2.pushed_count, 0,
        "No mutations should be pushed while dependency is in conflict"
    );
    assert_eq!(push_summary2.conflict_count, 0);

    // Verify delete mutation is still safely pending and unchanged
    {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let s_delete: String = conn
            .query_row(
                "SELECT status FROM sync_outbox WHERE id = ?1",
                [&delete_mut.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(s_delete, "pending");
    }
}

#[tokio::test]
async fn test_19_bounded_bootstrap_resumes_after_restart_without_duplicates() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("resumable_bootstrap.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let now = Utc::now().to_rfc3339();

    // Insert 5 untracked websites
    {
        let conn = db_manager.connection();
        for i in 1..=5 {
            conn.execute(
                r#"
                INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
                VALUES (?1, ?2, ?2, ?3, 0, 0, ?4, ?4)
                "#,
                params![
                    format!("resumable-site-{}", i),
                    format!("https://resumable-{}.org", i),
                    format!("Resumable Site {}", i),
                    &now
                ],
            )
            .unwrap();
        }
    }

    // Batch 1: limit 2
    let count1 =
        SyncEngine::bootstrap_legacy_entities_bounded(db_manager.connection_mut(), 2).unwrap();
    assert_eq!(count1, 2, "Batch 1 must bootstrap exactly 2 entities");

    {
        let conn = db_manager.connection();
        let sync_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM entity_sync_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sync_count, 2);
        let outbox_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(outbox_count, 2);
    }

    // Simulate restart: drop connection and re-open from same file
    drop(db_manager);
    let mut db_manager2 = DbManager::new(&db_path).unwrap();

    // Batch 2: limit 2
    let count2 =
        SyncEngine::bootstrap_legacy_entities_bounded(db_manager2.connection_mut(), 2).unwrap();
    assert_eq!(count2, 2, "Batch 2 must bootstrap next 2 entities");

    {
        let conn = db_manager2.connection();
        let sync_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM entity_sync_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sync_count, 4);
        let outbox_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(outbox_count, 4);
    }

    // Batch 3: limit 2 (only 1 remaining)
    let count3 =
        SyncEngine::bootstrap_legacy_entities_bounded(db_manager2.connection_mut(), 2).unwrap();
    assert_eq!(count3, 1, "Batch 3 must bootstrap the final 1 entity");

    {
        let conn = db_manager2.connection();
        let sync_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM entity_sync_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sync_count, 5);
        let outbox_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(outbox_count, 5);
    }

    // Batch 4: limit 2 (0 remaining) - idempotent
    let count4 =
        SyncEngine::bootstrap_legacy_entities_bounded(db_manager2.connection_mut(), 2).unwrap();
    assert_eq!(count4, 0, "Batch 4 must bootstrap 0 entities");

    // Verify all 5 mutation IDs are unique UUIDs v4
    {
        let conn = db_manager2.connection();
        let mut stmt = conn.prepare("SELECT mutation_id FROM sync_outbox").unwrap();
        let mut ids: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(ids.len(), 5);
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 5, "All 5 mutation IDs must be unique");
    }
}

#[tokio::test]
async fn test_20_injected_sqlite_failure_atomically_rolls_back_bootstrap() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("rollback_bootstrap.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let now = Utc::now().to_rfc3339();

    // Insert an untracked website
    {
        let conn = db_manager.connection();
        conn.execute(
            r#"
            INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
            VALUES ('rollback-site-1', 'https://rollback-test.org', 'https://rollback-test.org', 'Rollback Site', 0, 0, ?1, ?1)
            "#,
            params![&now],
        )
        .unwrap();

        // Install failure trigger on sync_outbox to simulate mid-transaction failure
        conn.execute(
            r#"
            CREATE TRIGGER fail_outbox_insert
            BEFORE INSERT ON sync_outbox
            BEGIN
                SELECT RAISE(ABORT, 'injected outbox insert failure');
            END;
            "#,
            [],
        )
        .unwrap();
    }

    // Run bootstrap: must fail due to trigger
    let res = SyncEngine::bootstrap_legacy_entities_bounded(db_manager.connection_mut(), 10);
    assert!(
        res.is_err(),
        "Bootstrap must fail when trigger aborts insertion"
    );

    // Verify atomic rollback: neither entity_sync_state nor sync_outbox row exists for rollback-site-1
    {
        let conn = db_manager.connection();

        let sync_state_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entity_sync_state WHERE entity_id = 'rollback-site-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(sync_state_count, 0, "entity_sync_state must be rolled back");

        let outbox_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE entity_id = 'rollback-site-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(outbox_count, 0, "sync_outbox must be rolled back");

        // The domain entity itself remains intact
        let site =
            personal_desktop_hub_lib::db::websites::get_website(conn, "rollback-site-1").unwrap();
        assert!(site.is_some(), "Domain entity must remain intact");

        // Remove trigger and retry: bootstrap must succeed
        conn.execute("DROP TRIGGER fail_outbox_insert", []).unwrap();
    }

    let res2 = SyncEngine::bootstrap_legacy_entities_bounded(db_manager.connection_mut(), 10);
    assert_eq!(
        res2.unwrap(),
        1,
        "Bootstrap must succeed after removing failure trigger"
    );

    {
        let conn = db_manager.connection();

        let sync_state_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM entity_sync_state WHERE entity_id = 'rollback-site-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            sync_state_count, 1,
            "entity_sync_state exists after successful bootstrap"
        );

        let outbox_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE entity_id = 'rollback-site-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            outbox_count, 1,
            "sync_outbox exists after successful bootstrap"
        );
    }
}

#[tokio::test]
async fn test_21_delete_already_synchronized_entity_queues_only_delete_without_rebootstrap() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("delete_synced.db");
    let mut db_manager = DbManager::new(&db_path).unwrap();
    let now = Utc::now().to_rfc3339();

    // 1. Insert domain rows and preexisting sync state (version = 5, clean) across all 8 entity types
    let entity_types = [
        ("website", "sync-site-1"),
        ("idea", "sync-idea-1"),
        ("project", "sync-proj-1"),
        ("game", "sync-game-1"),
        ("movie", "sync-movie-1"),
        ("series", "sync-series-1"),
        ("anime", "sync-anime-1"),
        ("book", "sync-book-1"),
    ];

    {
        let conn = db_manager.connection_mut();
        // Insert domain records
        conn.execute("INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at) VALUES ('sync-site-1', 'https://sync.org', 'https://sync.org', 'Sync Site', 0, 0, ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO ideas (id, title, raw_input, is_favorite, created_at, updated_at) VALUES ('sync-idea-1', 'Sync Idea', 'Idea text', 0, ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO projects (id, title, slug, category, status, priority, created_at, updated_at) VALUES ('sync-proj-1', 'Sync Proj', 'sync-proj', 'software', 'current', 'high', ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO games (id, title, status, created_at, updated_at) VALUES ('sync-game-1', 'Sync Game', 'Playing', ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO movies (id, title, status, created_at, updated_at) VALUES ('sync-movie-1', 'Sync Movie', 'Plan to Watch', ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO series (id, title, status, created_at, updated_at) VALUES ('sync-series-1', 'Sync Series', 'Watching', ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO anime (id, title, status, created_at, updated_at) VALUES ('sync-anime-1', 'Sync Anime', 'Plan to Watch', ?1, ?1)", params![&now]).unwrap();
        conn.execute("INSERT INTO books (id, title, authors, status, created_at, updated_at) VALUES ('sync-book-1', 'Sync Book', 'Author Sync', 'Reading', ?1, ?1)", params![&now]).unwrap();

        // Establish preexisting synchronized state at version N = 5 for all 8 entities
        for (et, id) in &entity_types {
            conn.execute(
                r#"
                INSERT INTO entity_sync_state (
                    entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at
                ) VALUES (?1, ?2, 5, 'dev-peer', 'hash-v5', 0, ?3)
                "#,
                params![et, id, &now],
            ).unwrap();
        }

        // Verify outbox starts empty
        let initial_outbox_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(initial_outbox_count, 0, "Outbox must initially be empty");
    }

    // 2. Perform domain delete through each entity's domain delete path
    {
        personal_desktop_hub_lib::db::websites::delete_website(
            db_manager.connection_mut(),
            "sync-site-1",
        )
        .unwrap();
        personal_desktop_hub_lib::db::ideas::delete_idea(db_manager.connection(), "sync-idea-1")
            .unwrap();
        personal_desktop_hub_lib::db::projects::delete_project(
            db_manager.connection_mut(),
            "sync-proj-1",
        )
        .unwrap();
        personal_desktop_hub_lib::db::games::delete_game(
            db_manager.connection_mut(),
            "sync-game-1",
        )
        .unwrap();
        personal_desktop_hub_lib::db::movies::delete_movie(
            db_manager.connection_mut(),
            "sync-movie-1",
        )
        .unwrap();
        personal_desktop_hub_lib::db::series::delete_series(
            db_manager.connection_mut(),
            "sync-series-1",
        )
        .unwrap();
        personal_desktop_hub_lib::db::anime::delete_anime(
            db_manager.connection_mut(),
            "sync-anime-1",
        )
        .unwrap();
        personal_desktop_hub_lib::db::books::delete_book(
            db_manager.connection_mut(),
            "sync-book-1",
        )
        .unwrap();
    }

    // 3. Named test assertions verifying:
    // - only the correct delete mutation (base_version = 5, version = 6) is queued
    // - does NOT re-bootstrap as create+delete
    // - preserves per-entity ordering
    {
        let conn = db_manager.connection();

        for (et, id) in &entity_types {
            // Verify sync state advanced from 5 to 6 and marked is_deleted = 1
            let state: (i64, i64) = conn.query_row(
                "SELECT version, is_deleted FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
                params![et, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ).unwrap();
            assert_eq!(
                state.0, 6,
                "Version must advance from N=5 to N+1=6 for {}",
                et
            );
            assert_eq!(state.1, 1, "is_deleted must be 1 for {}", et);

            // In sync_outbox: exactly ONE mutation exists for this entity
            let count_for_entity: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = ?1 AND entity_id = ?2",
                    params![et, id],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(
                count_for_entity, 1,
                "Exactly one outbox mutation must exist for {}",
                et
            );

            // Mutation must be delete with base_version = 5 and payload = '{}'
            let (op, base_v, payload, status): (String, i64, String, String) = conn.query_row(
                "SELECT operation, base_version, payload, status FROM sync_outbox WHERE entity_type = ?1 AND entity_id = ?2",
                params![et, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            ).unwrap();
            assert_eq!(op, "delete", "Operation must be delete for {}", et);
            assert_eq!(base_v, 5, "base_version must be N=5 for {}", et);
            assert_eq!(
                payload, "{}",
                "Payload must be empty object for delete of {}",
                et
            );
            assert_eq!(status, "pending", "Status must be pending for {}", et);

            // Explicitly assert NO create mutation was generated (proving no create+delete re-bootstrap)
            let create_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = ?1 AND entity_id = ?2 AND operation = 'create'",
                params![et, id],
                |r| r.get(0),
            ).unwrap();
            assert_eq!(
                create_count, 0,
                "No create mutation must be generated for already-synchronized {}",
                et
            );
        }

        // Verify total outbox count is exactly 8 (one delete per entity)
        let total_outbox: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total_outbox, 8, "Total outbox mutations must be 8");

        // Verify list_pending_for_push preserves single-mutation-per-entity batch ordering
        let pending =
            personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 50).unwrap();
        assert_eq!(
            pending.len(),
            8,
            "list_pending_for_push must return all 8 delete mutations"
        );
    }
}

#[tokio::test]
async fn test_22_explicit_legacy_bootstrap_push_failure_retryable_with_same_ids_after_restart() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("retryable_bootstrap_restart.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let now = Utc::now().to_rfc3339();

    // 1. Seed database with 2 legacy untracked entities lacking sync metadata
    {
        let mut db_manager = DbManager::new(&db_path).unwrap();
        let conn = db_manager.connection_mut();
        conn.execute(
            "INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at) VALUES ('legacy-site-retry', 'https://retry.org', 'https://retry.org', 'Retry Site', 0, 0, ?1, ?1)",
            params![&now],
        ).unwrap();
        conn.execute(
            "INSERT INTO ideas (id, title, raw_input, is_favorite, created_at, updated_at) VALUES ('legacy-idea-retry', 'Retry Idea', 'Some retry idea', 0, ?1, ?1)",
            params![&now],
        ).unwrap();
    }

    // 2. Mock server returns transient 500 error on push
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({
            "error": "Transient Internal Server Error"
        })))
        .mount(&mock_server)
        .await;

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);
    let client = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine = SyncEngine::new(client, lock_path.clone());

    // Explicit sync push runs bounded bootstrap, then attempts push and fails with server 500
    let push_res = engine.sync_entities_push(&db_mutex, 50).await.unwrap();
    assert_eq!(
        push_res.status,
        SyncStatus::Failed,
        "Push status must be Failed on server 500"
    );
    assert!(
        push_res.error_message.is_some(),
        "Error message must be recorded"
    );

    // 3. Inspect durable state before restart and capture mutation IDs
    let (mut_id_site, mut_id_idea) = {
        let db_guard = db_mutex.lock().unwrap();
        let conn = db_guard.connection();

        let pending =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(pending.len(), 2, "Both create mutations must be pending");

        let m1 = pending
            .iter()
            .find(|m| m.entity_id == "legacy-site-retry")
            .unwrap();
        assert_eq!(m1.operation, "create");
        assert_eq!(m1.base_version, 0);

        let m2 = pending
            .iter()
            .find(|m| m.entity_id == "legacy-idea-retry")
            .unwrap();
        assert_eq!(m2.operation, "create");
        assert_eq!(m2.base_version, 0);

        (m1.mutation_id.clone(), m2.mutation_id.clone())
    };

    // 4. Simulate application restart: drop all objects and re-open DB from disk
    drop(engine);
    drop(db_mutex);

    let db_manager2 = DbManager::new(&db_path).unwrap();

    // Verify mutations remain durable and unchanged across restart
    {
        let conn = db_manager2.connection();
        let pending_after =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(
            pending_after.len(),
            2,
            "Exact same 2 pending mutations must survive restart"
        );

        let m1_after = pending_after
            .iter()
            .find(|m| m.entity_id == "legacy-site-retry")
            .unwrap();
        assert_eq!(
            m1_after.mutation_id, mut_id_site,
            "Mutation ID for website must be identical"
        );
        assert_eq!(m1_after.base_version, 0);

        let m2_after = pending_after
            .iter()
            .find(|m| m.entity_id == "legacy-idea-retry")
            .unwrap();
        assert_eq!(
            m2_after.mutation_id, mut_id_idea,
            "Mutation ID for idea must be identical"
        );
        assert_eq!(m2_after.base_version, 0);
    }

    // 5. Server recovers: mock server returns 200 OK accepting the exact mutation IDs
    mock_server.reset().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/push"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "success",
            "applied_mutation_ids": [mut_id_site, mut_id_idea],
            "server_head_mutation_seq": 5
        })))
        .mount(&mock_server)
        .await;

    let db_mutex2 = Mutex::new(db_manager2);
    let client2 = SyncClient::new(mock_server.uri(), "token-123".into(), None);
    let engine2 = SyncEngine::new(client2, lock_path);

    // 6. Retry push after restart: must succeed with the same mutation IDs
    let push_summary = engine2.sync_entities_push(&db_mutex2, 50).await.unwrap();
    assert_eq!(
        push_summary.pushed_count, 2,
        "Must retry and push the 2 mutations successfully"
    );
    assert_eq!(push_summary.conflict_count, 0);

    // 7. Verify outbox marked applied
    {
        let db_guard = db_mutex2.lock().unwrap();
        let conn = db_guard.connection();

        let applied =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("applied"), None)
                .unwrap();
        assert_eq!(applied.len(), 2, "Both mutations must now be applied");

        let pending_final =
            personal_desktop_hub_lib::db::sync_outbox::list_outbox(conn, Some("pending"), None)
                .unwrap();
        assert_eq!(pending_final.len(), 0, "Zero pending mutations remain");
    }
}
