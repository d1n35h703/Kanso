use personal_desktop_hub_lib::db::anime::{create_anime, delete_anime, CreateAnimeInput};
use personal_desktop_hub_lib::db::books::{create_book, delete_book, CreateBookInput};
use personal_desktop_hub_lib::db::games::{create_game, delete_game, CreateGameInput};
use personal_desktop_hub_lib::db::ideas::{
    create_idea, delete_idea, update_idea, CreateIdeaInput, UpdateIdeaInput,
};
use personal_desktop_hub_lib::db::movies::{create_movie, delete_movie, CreateMovieInput};
use personal_desktop_hub_lib::db::projects::{create_project, delete_project, CreateProjectInput};
use personal_desktop_hub_lib::db::series::{create_series, delete_series, CreateSeriesInput};
use personal_desktop_hub_lib::db::websites::{
    create_website, delete_website, update_website, CreateWebsiteInput, UpdateWebsiteInput,
};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::sync::client::SyncClient;
use personal_desktop_hub_lib::services::sync::conflict_resolver::{
    resolve_conflict_in_tx, ConflictResolutionStrategy, ResolveConflictInput,
};
use personal_desktop_hub_lib::services::sync::{SyncEngine, SyncStatus};
use rusqlite::params;
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;
use url::Url;
use uuid::Uuid;

#[tokio::test]
#[ignore = "Live D1 test requiring remote environment and explicit authorization"]
async fn stage_7_5_live_e2e_full_campaign() {
    let live_test_enabled = std::env::var("ENABLE_LIVE_D1_TESTS")
        .map(|value| value == "1")
        .unwrap_or(false);
    assert!(
        live_test_enabled,
        "Refusing live D1 test: explicit ENABLE_LIVE_D1_TESTS=1 is required"
    );

    let bridge_url_raw = std::env::var("SYNC_BRIDGE_URL")
        .unwrap_or_default()
        .trim()
        .to_string();
    assert!(
        !bridge_url_raw.is_empty(),
        "Refusing live D1 test: explicit SYNC_BRIDGE_URL environment variable is required"
    );

    let parsed_url = Url::parse(&bridge_url_raw).expect("SYNC_BRIDGE_URL must be a valid URL");
    assert_eq!(
        parsed_url.scheme(),
        "https",
        "SYNC_BRIDGE_URL must use https scheme"
    );
    assert_eq!(
        parsed_url.host_str(),
        Some("personal-hub-api.dineshdibbada7.workers.dev"),
        "SYNC_BRIDGE_URL must target personal-hub-api.dineshdibbada7.workers.dev"
    );

    let bearer_token = std::env::var("SYNC_BEARER_TOKEN")
        .unwrap_or_default()
        .trim()
        .to_string();
    assert!(
        !bearer_token.is_empty(),
        "Refusing live D1 test: explicit SYNC_BEARER_TOKEN environment variable is required"
    );
    let worker_url = bridge_url_raw;

    // Verify live worker connectivity
    let http = reqwest::Client::new();
    let health_res = http.get(format!("{}/health", worker_url)).send().await;
    match health_res {
        Ok(res) if res.status().is_success() => {
            println!(
                "[stage_7_5_live_e2e] Live Worker health check OK: {}",
                worker_url
            );
        }
        other => {
            panic!(
                "[stage_7_5_live_e2e] Live Worker health check failed: {:?}",
                other
            );
        }
    }

    let run_id = Uuid::new_v4().to_string();
    let run_tag = format!("live-7.5-{}", &run_id[..8]);
    println!(
        "[stage_7_5_live_e2e] Starting bounded live campaign with run_tag: {}",
        run_tag
    );

    // Initialize Client A
    let dir_a = tempdir().unwrap();
    let db_path_a = dir_a.path().join("desktop_a.db");
    let lock_a = dir_a.path().join("sync_a.lock");
    let dev_id_a = Uuid::new_v4().to_string();
    let db_mgr_a = DbManager::new(&db_path_a).unwrap();
    db_mgr_a.connection().execute(
        "INSERT INTO sync_state (key, value) VALUES ('client_device_id', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![&dev_id_a],
    ).unwrap();
    let client_a = SyncClient::new(
        worker_url.clone(),
        bearer_token.clone(),
        Some(dev_id_a.clone()),
    );
    let engine_a = SyncEngine::new(client_a, lock_a);
    let mutex_a = Mutex::new(db_mgr_a);

    // Initialize Client B
    let dir_b = tempdir().unwrap();
    let db_path_b = dir_b.path().join("desktop_b.db");
    let lock_b = dir_b.path().join("sync_b.lock");
    let dev_id_b = Uuid::new_v4().to_string();
    let db_mgr_b = DbManager::new(&db_path_b).unwrap();
    db_mgr_b.connection().execute(
        "INSERT INTO sync_state (key, value) VALUES ('client_device_id', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![&dev_id_b],
    ).unwrap();
    let client_b = SyncClient::new(
        worker_url.clone(),
        bearer_token.clone(),
        Some(dev_id_b.clone()),
    );
    let engine_b = SyncEngine::new(client_b, lock_b);
    let mutex_b = Mutex::new(db_mgr_b);

    println!(
        "[stage_7_5_live_e2e] Initialized Client A ({}) and Client B ({})",
        dev_id_a, dev_id_b
    );

    // Catch up both clients to existing server watermark before running the test campaign
    let baseline_a = engine_a.sync_entities_pull(&mutex_a, 50, 10).await.unwrap();
    let baseline_b = engine_b.sync_entities_pull(&mutex_b, 50, 10).await.unwrap();
    println!("[stage_7_5_live_e2e] Baseline sync: Client A caught up (pulled: {}), Client B caught up (pulled: {})",
        baseline_a.pulled_count, baseline_b.pulled_count);

    // =========================================================================
    // STEP 1: Client A creates all eight entity types locally
    // =========================================================================
    let (w_id, i_id, p_id, g_id, m_id, s_id, a_id, b_id) = {
        let mut db_guard = mutex_a.lock().unwrap();
        let conn = db_guard.connection_mut();

        // 1. Website
        let site = create_website(
            conn,
            CreateWebsiteInput {
                url: format!("https://syn-web-{}.test", run_tag),
                title: format!("Synthetic Web {}", run_tag),
                description: Some("Stage 7.5 Synthetic Website".into()),
                category_id: None,
                is_favorite: Some(true),
                notes: Some("Live verification site".into()),
                tags: Some(vec!["synthetic".into(), "test".into()]),
            },
        )
        .unwrap();

        // 2. Idea
        let idea = {
            let tx = conn.transaction().unwrap();
            let rec = create_idea(
                &tx,
                CreateIdeaInput {
                    title: Some(format!("Synthetic Idea {}", run_tag)),
                    raw_input: format!("Synthetic Raw Input {}", run_tag),
                    summary: Some("Synthetic Idea Summary".into()),
                    problem_statement: Some("Sync verification test".into()),
                    target_audience: Some("Automated test harness".into()),
                },
            )
            .unwrap();
            tx.commit().unwrap();
            rec
        };

        // 3. Project
        let proj = create_project(
            conn,
            CreateProjectInput {
                title: format!("Synthetic Proj {}", run_tag),
                slug: Some(format!("syn-proj-{}", run_tag)),
                description: Some("Stage 7.5 Synthetic Project".into()),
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
                tags: Some(vec!["live-e2e".into()]),
            },
        )
        .unwrap();

        // 4. Game
        let game = create_game(
            conn,
            CreateGameInput {
                title: format!("Synthetic Game {}", run_tag),
                developer: Some("Synthetic Studio".into()),
                publisher: Some("Synthetic Pub".into()),
                release_year: Some(2026),
                status: Some("Backlog".into()),
                rating: Some(9),
                hours_played: Some(0.0),
                notes: Some("Live verification".into()),
                is_favorite: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

        // 5. Movie
        let movie = create_movie(
            conn,
            CreateMovieInput {
                title: format!("Synthetic Movie {}", run_tag),
                director: Some("Synthetic Director".into()),
                release_year: Some(2026),
                runtime_minutes: Some(120),
                genres: Some("Sci-Fi".into()),
                status: Some("Plan to Watch".into()),
                rating: Some(8),
                notes: Some("Live verification".into()),
                is_favorite: Some(false),
                ..Default::default()
            },
        )
        .unwrap();

        // 6. Series
        let series = create_series(
            conn,
            CreateSeriesInput {
                title: format!("Synthetic Series {}", run_tag),
                network: Some("Synthetic Network".into()),
                total_seasons: Some(3),
                status: Some("Watching".into()),
                rating: Some(9),
                notes: Some("Live verification".into()),
                is_favorite: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

        // 7. Anime
        let anime = create_anime(
            conn,
            CreateAnimeInput {
                title: format!("Synthetic Anime {}", run_tag),
                studio: Some("Synthetic Mappa".into()),
                episodes_total: Some(24),
                episodes_watched: Some(1),
                status: Some("Watching".into()),
                rating: Some(10),
                notes: Some("Live verification".into()),
                is_favorite: Some(true),
                ..Default::default()
            },
        )
        .unwrap();

        // 8. Book
        let book = create_book(
            conn,
            CreateBookInput {
                title: format!("Synthetic Book {}", run_tag),
                authors: "Synthetic Author".into(),
                publisher: Some("Synthetic Press".into()),
                publication_year: Some(2026),
                page_count: Some(350),
                current_page: Some(0),
                status: Some("Want to Read".into()),
                rating: None,
                notes: Some("Live verification".into()),
                is_favorite: Some(false),
                ..Default::default()
            },
        )
        .unwrap();

        (
            site.id, idea.id, proj.id, game.id, movie.id, series.id, anime.id, book.id,
        )
    };

    println!("[stage_7_5_live_e2e] Step 1 complete. Created 8 entities locally on Client A.");
    println!("  website: {}", w_id);
    println!("  idea:    {}", i_id);
    println!("  project: {}", p_id);
    println!("  game:    {}", g_id);
    println!("  movie:   {}", m_id);
    println!("  series:  {}", s_id);
    println!("  anime:   {}", a_id);
    println!("  book:    {}", b_id);

    // =========================================================================
    // STEP 2: Client A pushes all eight entities to live Cloudflare Worker
    // =========================================================================
    let push_res_a = engine_a.sync_entities_push(&mutex_a, 50).await.unwrap();
    println!("[stage_7_5_live_e2e] Step 2 complete. Client A push status: {:?}, pushed: {}, applied: {}, error: {:?}",
        push_res_a.status, push_res_a.pushed_count, push_res_a.applied_count, push_res_a.error_message);
    {
        let db_guard = mutex_a.lock().unwrap();
        let rows = personal_desktop_hub_lib::db::sync_outbox::list_outbox(
            db_guard.connection(),
            None,
            None,
        )
        .unwrap();
        for r in rows {
            println!(
                "  outbox row: id={} mut_id={} type={} entity_id={} op={} status={} payload={}",
                r.id, r.mutation_id, r.entity_type, r.entity_id, r.operation, r.status, r.payload
            );
        }
    }
    assert_eq!(push_res_a.status, SyncStatus::Success);
    assert_eq!(push_res_a.pushed_count, 8);
    assert_eq!(push_res_a.applied_count, 8);
    assert_eq!(push_res_a.conflict_count, 0);

    // Verify all 8 outbox rows on Client A transitioned to 'applied'
    {
        let db_guard = mutex_a.lock().unwrap();
        let pending = personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(
            db_guard.connection(),
            50,
        )
        .unwrap();
        assert_eq!(
            pending.len(),
            0,
            "Client A must have zero pending outbox mutations after push"
        );
    }

    // =========================================================================
    // STEP 3: Client B pulls from live Cloudflare Worker
    // =========================================================================
    let pull_res_b = engine_b.sync_entities_pull(&mutex_b, 50, 10).await.unwrap();
    println!(
        "[stage_7_5_live_e2e] Step 3 complete. Client B pull status: {:?}, pulled: {}, applied: {}",
        pull_res_b.status, pull_res_b.pulled_count, pull_res_b.applied_count
    );
    assert_eq!(pull_res_b.status, SyncStatus::Success);
    assert_eq!(pull_res_b.pulled_count, 8);
    assert_eq!(pull_res_b.applied_count, 8);
    assert_eq!(pull_res_b.conflict_count, 0);

    // Verify domain records exist on Client B with matching titles and snapshots
    {
        let db_guard = mutex_b.lock().unwrap();
        let conn = db_guard.connection();

        let w_title: String = conn
            .query_row("SELECT title FROM websites WHERE id = ?1", [&w_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(w_title.contains(&run_tag));

        let i_title: String = conn
            .query_row("SELECT title FROM ideas WHERE id = ?1", [&i_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(i_title.contains(&run_tag));

        let p_title: String = conn
            .query_row("SELECT title FROM projects WHERE id = ?1", [&p_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(p_title.contains(&run_tag));

        let g_title: String = conn
            .query_row("SELECT title FROM games WHERE id = ?1", [&g_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(g_title.contains(&run_tag));

        let m_title: String = conn
            .query_row("SELECT title FROM movies WHERE id = ?1", [&m_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(m_title.contains(&run_tag));

        let s_title: String = conn
            .query_row("SELECT title FROM series WHERE id = ?1", [&s_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(s_title.contains(&run_tag));

        let a_title: String = conn
            .query_row("SELECT title FROM anime WHERE id = ?1", [&a_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(a_title.contains(&run_tag));

        let b_title: String = conn
            .query_row("SELECT title FROM books WHERE id = ?1", [&b_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(b_title.contains(&run_tag));

        // Verify outbox on Client B has ZERO records (NO OUTBOX ECHO)
        let outbox_b_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            outbox_b_count, 0,
            "Pulling peer mutations must NOT create local outbox echo records"
        );
    }

    // =========================================================================
    // STEP 4: Own-device filtering verification
    // =========================================================================
    let pull_res_a = engine_a.sync_entities_pull(&mutex_a, 50, 10).await.unwrap();
    println!(
        "[stage_7_5_live_e2e] Step 4 complete. Client A pull status: {:?}, pulled: {}",
        pull_res_a.status, pull_res_a.pulled_count
    );
    assert!(
        pull_res_a.status == SyncStatus::Success || pull_res_a.status == SyncStatus::UpToDate,
        "Pull status should be Success or UpToDate when own-device mutations are filtered out"
    );
    assert_eq!(
        pull_res_a.pulled_count, 0,
        "Client A must filter out its own mutations during pull"
    );

    // =========================================================================
    // STEP 5: Cross-device update without outbox echo
    // =========================================================================
    {
        let mut db_guard = mutex_b.lock().unwrap();
        let conn = db_guard.connection_mut();
        update_website(
            conn,
            UpdateWebsiteInput {
                id: w_id.clone(),
                url: None,
                title: Some(format!("Synthetic Web {} (Updated by B)", run_tag)),
                description: None,
                category_id: None,
                is_favorite: None,
                is_archived: None,
                notes: Some("Updated by Client B".into()),
                tags: None,
            },
        )
        .unwrap();
    }

    let push_b_up = engine_b.sync_entities_push(&mutex_b, 50).await.unwrap();
    assert_eq!(push_b_up.pushed_count, 1);
    assert_eq!(push_b_up.applied_count, 1);

    let pull_a_up = engine_a.sync_entities_pull(&mutex_a, 50, 10).await.unwrap();
    assert_eq!(pull_a_up.pulled_count, 1);
    assert_eq!(pull_a_up.applied_count, 1);

    {
        let db_guard = mutex_a.lock().unwrap();
        let conn = db_guard.connection();
        let w_title_a: String = conn
            .query_row("SELECT title FROM websites WHERE id = ?1", [&w_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(w_title_a.contains("Updated by B"));

        let pending_a =
            personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 50).unwrap();
        assert_eq!(
            pending_a.len(),
            0,
            "Applying remote update must NOT enqueue echo outbox mutation on peer"
        );
    }
    println!(
        "[stage_7_5_live_e2e] Step 5 complete. Cross-device update propagated without outbox echo."
    );

    // =========================================================================
    // STEP 6: Concurrent-edit conflict and safe local resolution
    // =========================================================================
    // Client A edits Idea locally
    {
        let mut db_guard = mutex_a.lock().unwrap();
        let conn = db_guard.connection_mut();
        let tx = conn.transaction().unwrap();
        update_idea(
            &tx,
            UpdateIdeaInput {
                id: i_id.clone(),
                title: Some(format!("Idea Concur Edit A {}", run_tag)),
                summary: Some("Summary edited by A".into()),
                ..Default::default()
            },
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Client B edits Idea locally concurrently
    {
        let mut db_guard = mutex_b.lock().unwrap();
        let conn = db_guard.connection_mut();
        let tx = conn.transaction().unwrap();
        update_idea(
            &tx,
            UpdateIdeaInput {
                id: i_id.clone(),
                title: Some(format!("Idea Concur Edit B {}", run_tag)),
                summary: Some("Summary edited by B".into()),
                ..Default::default()
            },
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Client A pushes first -> succeeds
    let push_a_concur = engine_a.sync_entities_push(&mutex_a, 50).await.unwrap();
    assert_eq!(push_a_concur.pushed_count, 1);
    assert_eq!(push_a_concur.applied_count, 1);

    // Client B pushes second -> fails with 409 conflict (PartialSuccess with conflict_count = 1)
    let push_b_concur = engine_b.sync_entities_push(&mutex_b, 50).await.unwrap();
    assert_eq!(push_b_concur.status, SyncStatus::PartialSuccess);
    assert_eq!(push_b_concur.conflict_count, 1);
    assert_eq!(push_b_concur.applied_count, 0);

    // Verify Client B has conflict record
    let conflict_id = {
        let db_guard = mutex_b.lock().unwrap();
        let conn = db_guard.connection();

        let (cid, res_status): (String, String) = conn.query_row(
            "SELECT id, resolution_status FROM sync_conflicts WHERE entity_type = 'idea' AND entity_id = ?1",
            [&i_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ).unwrap();
        assert_eq!(res_status, "pending");

        // Verify local entity was NOT overwritten
        let b_title: String = conn
            .query_row("SELECT title FROM ideas WHERE id = ?1", [&i_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(
            b_title.contains("Edit B"),
            "Local entity must NOT be overwritten by remote conflict"
        );

        cid
    };

    // Client B resolves conflict using Stage 7.4 workflow (ManualMerge)
    {
        let db_guard = mutex_b.lock().unwrap();
        let conn = db_guard.connection();

        let mut merged_fields = serde_json::Map::new();
        merged_fields.insert(
            "title".to_string(),
            json!(format!("Idea Resolved Merged A+B {}", run_tag)),
        );
        merged_fields.insert(
            "summary".to_string(),
            json!("Merged summary from both devices"),
        );

        let res_result = resolve_conflict_in_tx(
            conn,
            ResolveConflictInput {
                conflict_id,
                expected_local_version: 2,
                expected_remote_version: 2,
                strategy: ConflictResolutionStrategy::ManualMerge {
                    fields: merged_fields,
                },
            },
        )
        .unwrap();

        assert_eq!(res_result.resolution_status, "resolved_merged");
        assert_eq!(res_result.resolved_version, 3); // MAX(2, 2) + 1 = 3
    }

    // Client B pushes resolution mutation -> succeeds on live Worker
    let push_b_res = engine_b.sync_entities_push(&mutex_b, 50).await.unwrap();
    assert_eq!(push_b_res.status, SyncStatus::Success);
    assert_eq!(push_b_res.pushed_count, 1);
    assert_eq!(push_b_res.applied_count, 1);

    // Client A pulls resolved state
    let pull_a_res = engine_a.sync_entities_pull(&mutex_a, 50, 10).await.unwrap();
    assert_eq!(pull_a_res.pulled_count, 1);
    assert_eq!(pull_a_res.applied_count, 1);

    // Client B pulls to catch up to server watermark
    let _ = engine_b.sync_entities_pull(&mutex_b, 50, 10).await.unwrap();

    {
        let db_guard = mutex_a.lock().unwrap();
        let conn = db_guard.connection();
        let a_idea_title: String = conn
            .query_row("SELECT title FROM ideas WHERE id = ?1", [&i_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(a_idea_title.contains("Idea Resolved Merged A+B"));
    }
    println!("[stage_7_5_live_e2e] Step 6 complete. Concurrent-edit conflict detected, safely resolved, and verified on peer.");

    // =========================================================================
    // STEP 7: Deletion / tombstone propagation & anti-resurrection guard
    // =========================================================================
    // Client A deletes Movie
    {
        let mut db_guard = mutex_a.lock().unwrap();
        let conn = db_guard.connection_mut();
        let deleted = delete_movie(conn, &m_id).unwrap();
        assert!(deleted);
    }

    let push_a_del = engine_a.sync_entities_push(&mutex_a, 50).await.unwrap();
    assert_eq!(push_a_del.pushed_count, 1);
    assert_eq!(push_a_del.applied_count, 1);

    // Client B pulls tombstone
    let pull_b_del = engine_b.sync_entities_pull(&mutex_b, 50, 10).await.unwrap();
    assert_eq!(pull_b_del.pulled_count, 1);
    assert_eq!(pull_b_del.applied_count, 1);

    {
        let db_guard = mutex_b.lock().unwrap();
        let conn = db_guard.connection();
        let m_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM movies WHERE id = ?1", [&m_id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            m_count, 0,
            "Movie must be deleted from domain table on Client B"
        );

        let tomb_count: i64 = conn.query_row("SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type = 'movie' AND entity_id = ?1", [&m_id], |r| r.get(0)).unwrap();
        assert_eq!(tomb_count, 1, "Tombstone must exist on Client B");
    }
    println!("[stage_7_5_live_e2e] Step 7 complete. Deletion and tombstone propagated to peer.");

    // =========================================================================
    // STEP 8: Clean up synthetic active entities through normal sync/delete workflow
    // =========================================================================
    // Client A deletes all remaining 7 active synthetic entities
    {
        let mut db_guard = mutex_a.lock().unwrap();
        let conn = db_guard.connection_mut();

        assert!(delete_website(conn, &w_id).unwrap());
        {
            let tx = conn.transaction().unwrap();
            assert!(delete_idea(&tx, &i_id).unwrap());
            tx.commit().unwrap();
        }
        assert!(delete_project(conn, &p_id).unwrap());
        assert!(delete_game(conn, &g_id).unwrap());
        assert!(delete_series(conn, &s_id).unwrap());
        assert!(delete_anime(conn, &a_id).unwrap());
        assert!(delete_book(conn, &b_id).unwrap());
    }

    let push_a_cleanup = engine_a.sync_entities_push(&mutex_a, 50).await.unwrap();
    println!(
        "[stage_7_5_live_e2e] Cleanup push status: {:?}, pushed: {}, applied: {}",
        push_a_cleanup.status, push_a_cleanup.pushed_count, push_a_cleanup.applied_count
    );
    assert_eq!(push_a_cleanup.pushed_count, 7);
    assert_eq!(push_a_cleanup.applied_count, 7);

    // Client B pulls the deletions
    let pull_b_cleanup = engine_b.sync_entities_pull(&mutex_b, 50, 10).await.unwrap();
    println!(
        "[stage_7_5_live_e2e] Cleanup pull on Client B: pulled: {}, applied: {}",
        pull_b_cleanup.pulled_count, pull_b_cleanup.applied_count
    );
    assert_eq!(pull_b_cleanup.pulled_count, 7);
    assert_eq!(pull_b_cleanup.applied_count, 7);

    // Verify ZERO synthetic test entities remain active on Client A or Client B
    {
        let db_guard_a = mutex_a.lock().unwrap();
        let conn_a = db_guard_a.connection();
        let active_count_a: i64 = conn_a.query_row(
            "SELECT COUNT(*) FROM entity_sync_state WHERE is_deleted = 0 AND entity_id IN (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![&w_id, &i_id, &p_id, &g_id, &m_id, &s_id, &a_id, &b_id],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(
            active_count_a, 0,
            "No synthetic entities should remain active on Client A"
        );

        let db_guard_b = mutex_b.lock().unwrap();
        let conn_b = db_guard_b.connection();
        let active_count_b: i64 = conn_b.query_row(
            "SELECT COUNT(*) FROM entity_sync_state WHERE is_deleted = 0 AND entity_id IN (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![&w_id, &i_id, &p_id, &g_id, &m_id, &s_id, &a_id, &b_id],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(
            active_count_b, 0,
            "No synthetic entities should remain active on Client B"
        );
    }

    println!("[stage_7_5_live_e2e] Step 8 complete. All 8 synthetic entities cleanly deleted and tombstoned via normal sync.");
    println!(
        "[stage_7_5_live_e2e] Full campaign finished successfully with run_tag: {}",
        run_tag
    );
}
