use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::sync::{
    CaptureDto, ProcessSyncLock, SyncClient, SyncEngine, SyncStatus,
};
use rusqlite::params;
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_01_multi_page_synchronization() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Page 1: returns captures 1..50, has_more = true
    let page1_captures: Vec<CaptureDto> = (1..=50)
        .map(|i| CaptureDto {
            seq: i,
            source: "telegram".into(),
            external_id: format!("tg_msg_{}", i),
            payload: json!({ "text": format!("Capture number {}", i) }),
            received_at: 1700000000 + i,
        })
        .collect();

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .and(query_param("after", "0"))
        .and(query_param("limit", "50"))
        .and(header("Authorization", "Bearer test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "captures": page1_captures,
            "after": 0,
            "limit": 50,
            "server_head_seq": 75,
            "has_more": true
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    // Confirm 50
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .and(header("Authorization", "Bearer test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "laptop-main",
            "confirmed_seq": 50,
            "confirmed_at": 1700000050,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    // Page 2: returns captures 51..75, has_more = false
    let page2_captures: Vec<CaptureDto> = (51..=75)
        .map(|i| CaptureDto {
            seq: i,
            source: "telegram".into(),
            external_id: format!("tg_msg_{}", i),
            payload: json!({ "text": format!("Capture number {}", i) }),
            received_at: 1700000000 + i,
        })
        .collect();

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .and(query_param("after", "50"))
        .and(query_param("limit", "50"))
        .and(header("Authorization", "Bearer test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "captures": page2_captures,
            "after": 50,
            "limit": 50,
            "server_head_seq": 75,
            "has_more": false
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    // Confirm 75
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "laptop-main",
            "confirmed_seq": 75,
            "confirmed_at": 1700000075,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(
        mock_server.uri(),
        "test-token".into(),
        Some("laptop-main".into()),
    );
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();

    assert_eq!(summary.status, SyncStatus::Success);
    assert_eq!(summary.pulled_count, 75);
    assert_eq!(summary.inserted_count, 75);
    assert_eq!(summary.duplicates_count, 0);
    assert_eq!(summary.previous_watermark, 0);
    assert_eq!(summary.new_watermark, 75);
    assert_eq!(summary.pages_processed, 2);

    // Verify DB state
    let guard = db_mutex.lock().unwrap();
    let durable_seq = SyncEngine::get_local_durable_seq(guard.connection()).unwrap();
    let confirmed_seq = SyncEngine::get_cloud_confirmed_seq(guard.connection()).unwrap();
    assert_eq!(durable_seq, 75);
    assert_eq!(confirmed_seq, 75);

    let inbox = SyncEngine::list_inbox(guard.connection(), None, 100).unwrap();
    assert_eq!(inbox.len(), 75);
    assert_eq!(inbox[0].review_status, "pending_review");
}

#[tokio::test]
async fn test_02_duplicate_capture_ingestion_preserves_review_and_notes() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Pre-insert an item and update its review status and user notes
    {
        let guard = db_mutex.lock().unwrap();
        guard.connection().execute(
            r#"
            INSERT INTO sync_inbox (source, external_id, payload, review_status, user_notes, user_tags, seq)
            VALUES ('telegram', 'msg_existing', '{"original": true}', 'approved', 'Owner approved idea', 'rust,arch', 1)
            "#,
            [],
        ).unwrap();
    }

    // Mock returns the exact same capture with a new cloud sequence (e.g. 10)
    let duplicate_capture = vec![CaptureDto {
        seq: 10,
        source: "telegram".into(),
        external_id: "msg_existing".into(),
        payload: json!({ "overwritten": false }),
        received_at: 1700000000,
    }];

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "captures": duplicate_capture,
            "after": 0,
            "limit": 50,
            "server_head_seq": 10,
            "has_more": false
        })))
        .mount(&mock_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "laptop-main",
            "confirmed_seq": 10,
            "confirmed_at": 1700000010,
            "status": "confirmed"
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "test-token".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();

    assert_eq!(summary.status, SyncStatus::Success);
    assert_eq!(summary.pulled_count, 1);
    assert_eq!(summary.inserted_count, 0); // Not inserted because duplicate
    assert_eq!(summary.duplicates_count, 1);
    assert_eq!(summary.new_watermark, 10);

    // Verify existing triage status, notes, and tags are completely preserved
    let guard = db_mutex.lock().unwrap();
    let items = SyncEngine::list_inbox(guard.connection(), None, 10).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].external_id, "msg_existing");
    assert_eq!(items[0].review_status, "approved");
    assert_eq!(items[0].user_notes.as_deref(), Some("Owner approved idea"));
    assert_eq!(items[0].user_tags.as_deref(), Some("rust,arch"));
}

#[tokio::test]
async fn test_03_crash_before_local_commit_rolls_back_cleanly() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    // Set initial watermark to 10
    conn.execute(
        "UPDATE sync_state SET value = '10' WHERE key = 'last_local_durable_seq'",
        [],
    )
    .unwrap();

    // Pre-insert valid capture 10
    let valid_capture = vec![CaptureDto {
        seq: 10,
        source: "telegram".into(),
        external_id: "valid_10".into(),
        payload: json!({"text": "ok"}),
        received_at: 1700000010,
    }];
    SyncEngine::commit_page_atomic(conn, &valid_capture, 0).unwrap();
    assert_eq!(SyncEngine::get_local_durable_seq(conn).unwrap(), 10);

    // Simulate an aborted transaction where statement fails a constraint
    let res = (|| -> Result<(), rusqlite::Error> {
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO sync_inbox (source, external_id, payload, review_status, seq) VALUES (?, ?, ?, 'invalid_status_violating_check', ?)",
            rusqlite::params!["telegram", "bad_1", "{}", 12],
        )?;
        tx.commit()?;
        Ok(())
    })();

    assert!(res.is_err(), "Transaction should fail constraint check");

    // Verify watermark remains strictly 10 and no partial capture ('bad_1') was committed
    let local_seq = SyncEngine::get_local_durable_seq(conn).unwrap();
    assert_eq!(local_seq, 10);

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sync_inbox", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1); // Only valid_10 exists

    let bad_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_inbox WHERE external_id = 'bad_1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(bad_count, 0);
}

#[tokio::test]
async fn test_04_crash_after_commit_triggers_startup_confirmation_retry() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Simulate a previous session where captures through sequence 50 committed locally,
    // but the cloud confirmed watermark is only 20
    {
        let guard = db_mutex.lock().unwrap();
        guard
            .connection()
            .execute(
                "UPDATE sync_state SET value = '50' WHERE key = 'last_local_durable_seq'",
                [],
            )
            .unwrap();
        guard.connection().execute(
            "INSERT INTO sync_state (key, value) VALUES ('last_cloud_confirmed_seq', '20') ON CONFLICT(key) DO UPDATE SET value = '20'",
            [],
        ).unwrap();
    }

    // Server expects confirmation of 50 upon startup
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .and(header("Authorization", "Bearer test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "consumer_id": "laptop-main",
            "confirmed_seq": 50,
            "confirmed_at": 1700000050,
            "status": "confirmed"
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    // Server returns empty pull for after=50
    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .and(query_param("after", "50"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "captures": [],
            "after": 50,
            "limit": 50,
            "server_head_seq": 50,
            "has_more": false
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "test-token".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();

    assert_eq!(summary.status, SyncStatus::UpToDate);

    // Verify last_cloud_confirmed_seq has reconciled to 50
    let guard = db_mutex.lock().unwrap();
    let cloud_seq = SyncEngine::get_cloud_confirmed_seq(guard.connection()).unwrap();
    assert_eq!(cloud_seq, 50);
}

#[tokio::test]
async fn test_05_lost_confirmation_retry_succeeds_without_reingesting() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Pull returns capture 1
    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .and(query_param("after", "0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "captures": [{
                "seq": 1,
                "source": "telegram",
                "external_id": "msg_drop",
                "payload": {"text": "drop test"},
                "received_at": 1700000001
            }],
            "after": 0,
            "limit": 50,
            "server_head_seq": 1,
            "has_more": false
        })))
        .mount(&mock_server)
        .await;

    // Confirmation endpoint fails with 500 Internal Server Error (simulating lost ACK/timeout)
    Mock::given(method("POST"))
        .and(path("/api/v1/sync/confirm"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Internal Error"))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "test-token".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();

    // PartialSuccess: local commit succeeded, but confirmation is pending
    assert_eq!(summary.status, SyncStatus::PartialSuccess);
    assert_eq!(summary.pulled_count, 1);
    assert_eq!(summary.inserted_count, 1);
    assert_eq!(summary.new_watermark, 1);

    // Verify local data is persisted
    let guard = db_mutex.lock().unwrap();
    let durable_seq = SyncEngine::get_local_durable_seq(guard.connection()).unwrap();
    assert_eq!(durable_seq, 1);
}

#[tokio::test]
async fn test_06_cross_process_file_lock_prevents_concurrent_sync() {
    let temp_dir = tempdir().unwrap();
    let lock_path = temp_dir.path().join("sync.lock");
    let db_path = temp_dir.path().join("test.db");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Process A acquires the OS lock
    let lock_a = ProcessSyncLock::try_acquire(&lock_path).unwrap();
    assert!(lock_a.is_some(), "Process A must acquire the lock");

    // Process B attempts to run sync_cycle
    let client = SyncClient::new("http://localhost:8787".into(), "test-token".into(), None);
    let engine = SyncEngine::new(client, &lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();
    assert_eq!(summary.status, SyncStatus::SkippedLocked);
    assert_eq!(summary.pulled_count, 0);

    // Release Process A lock
    drop(lock_a);

    // Now Process B can acquire lock
    assert!(!ProcessSyncLock::is_locked(&lock_path).unwrap());
}

#[tokio::test]
async fn test_07_empty_pull_response() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "captures": [],
            "after": 0,
            "limit": 50,
            "server_head_seq": 0,
            "has_more": false
        })))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "test-token".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();
    assert_eq!(summary.status, SyncStatus::UpToDate);
    assert_eq!(summary.pulled_count, 0);
    assert_eq!(summary.inserted_count, 0);
}

#[tokio::test]
async fn test_08_authentication_failure_handling() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "bad-token".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Failed);
    assert!(summary
        .error_message
        .unwrap()
        .contains("Authentication failed"));

    // Watermark remains 0
    let guard = db_mutex.lock().unwrap();
    assert_eq!(
        SyncEngine::get_local_durable_seq(guard.connection()).unwrap(),
        0
    );
}

#[tokio::test]
async fn test_09_server_error_handling() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");
    let lock_path = temp_dir.path().join("sync.lock");

    let db_manager = DbManager::new(&db_path).unwrap();
    let db_mutex = Mutex::new(db_manager);

    Mock::given(method("GET"))
        .and(path("/api/v1/sync/pull"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Worker Exception"))
        .mount(&mock_server)
        .await;

    let client = SyncClient::new(mock_server.uri(), "test-token".into(), None);
    let engine = SyncEngine::new(client, lock_path);

    let summary = engine.sync_cycle(&db_mutex, 50, 10).await.unwrap();
    assert_eq!(summary.status, SyncStatus::Failed);
    assert!(summary.error_message.unwrap().contains("HTTP 500"));
}

#[tokio::test]
async fn test_10_inbox_triage_and_metadata_updates() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    let captures = vec![
        CaptureDto {
            seq: 1,
            source: "telegram".into(),
            external_id: "item_1".into(),
            payload: json!({"text": "Idea 1"}),
            received_at: 1700000001,
        },
        CaptureDto {
            seq: 2,
            source: "telegram".into(),
            external_id: "item_2".into(),
            payload: json!({"text": "Idea 2"}),
            received_at: 1700000002,
        },
    ];

    SyncEngine::commit_page_atomic(conn, &captures, 0).unwrap();

    // Verify initial triage status
    let pending = SyncEngine::list_inbox(conn, Some("pending_review"), 10).unwrap();
    assert_eq!(pending.len(), 2);

    // Update item 1 to approved
    let updated = SyncEngine::update_inbox_review(
        conn,
        "telegram",
        "item_1",
        "approved",
        Some("Excellent idea for Phase 7"),
        Some("architecture,ai"),
    )
    .unwrap();
    assert!(updated);

    // Update item 2 to rejected
    let updated2 = SyncEngine::update_inbox_review(
        conn,
        "telegram",
        "item_2",
        "rejected",
        Some("Duplicate item"),
        None,
    )
    .unwrap();
    assert!(updated2);

    // Verify filtered queries
    let approved = SyncEngine::list_inbox(conn, Some("approved"), 10).unwrap();
    assert_eq!(approved.len(), 1);
    assert_eq!(approved[0].external_id, "item_1");
    assert_eq!(
        approved[0].user_notes.as_deref(),
        Some("Excellent idea for Phase 7")
    );

    let rejected = SyncEngine::list_inbox(conn, Some("rejected"), 10).unwrap();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].external_id, "item_2");

    let pending_after = SyncEngine::list_inbox(conn, Some("pending_review"), 10).unwrap();
    assert_eq!(pending_after.len(), 0);
}

#[tokio::test]
async fn test_11_monotonic_watermark_advancement() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    let page1 = vec![
        CaptureDto {
            seq: 10,
            source: "tg".into(),
            external_id: "1".into(),
            payload: json!({}),
            received_at: 100,
        },
        CaptureDto {
            seq: 25,
            source: "tg".into(),
            external_id: "2".into(),
            payload: json!({}),
            received_at: 101,
        },
    ];

    SyncEngine::commit_page_atomic(conn, &page1, 0).unwrap();
    assert_eq!(SyncEngine::get_local_durable_seq(conn).unwrap(), 25);

    // Stale page with sequence 15 must NOT regress watermark below 25
    let page2 = vec![CaptureDto {
        seq: 15,
        source: "tg".into(),
        external_id: "3".into(),
        payload: json!({}),
        received_at: 102,
    }];

    SyncEngine::commit_page_atomic(conn, &page2, 25).unwrap();
    assert_eq!(SyncEngine::get_local_durable_seq(conn).unwrap(), 25);
}

#[tokio::test]
async fn test_12_flock_automatic_kernel_cleanup() {
    let temp_dir = tempdir().unwrap();
    let lock_path = temp_dir.path().join("sync.lock");

    {
        let lock = ProcessSyncLock::try_acquire(&lock_path).unwrap();
        assert!(lock.is_some());
        assert!(ProcessSyncLock::is_locked(&lock_path).unwrap());
        // lock drops here
    }

    // Immediately after drop, the lock must be free
    assert!(!ProcessSyncLock::is_locked(&lock_path).unwrap());
    let lock2 = ProcessSyncLock::try_acquire(&lock_path).unwrap();
    assert!(lock2.is_some());
}

#[test]
fn subproc_worker() {
    let role = match std::env::var("TEST_SUBPROCESS_ROLE") {
        Ok(r) => r,
        Err(_) => return, // Normal cargo test run, no-op
    };
    let lock_path = std::env::var("TEST_LOCK_PATH").expect("TEST_LOCK_PATH must be set");
    match role.as_str() {
        "hold_lock" => {
            let lock = ProcessSyncLock::try_acquire(&lock_path).expect("failed try_acquire");
            assert!(lock.is_some(), "subproc hold_lock must acquire lock");
            if let Ok(ready_file) = std::env::var("TEST_READY_FILE") {
                std::fs::write(ready_file, "ACQUIRED").unwrap();
            }
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
        "try_lock" => {
            let lock = ProcessSyncLock::try_acquire(&lock_path).expect("failed try_acquire");
            if lock.is_some() {
                std::process::exit(0); // Acquired
            } else {
                std::process::exit(42); // Contended
            }
        }
        _ => panic!("unknown role: {}", role),
    }
}

#[test]
fn test_13_genuine_cross_process_flock_with_real_subprocesses() {
    use std::process::{Command, Stdio};

    let temp_dir = tempdir().unwrap();
    let lock_path = temp_dir.path().join("sync.lock");
    let ready_file = temp_dir.path().join("child_a_ready.txt");
    let current_exe = std::env::current_exe().unwrap();

    // 1. Spawn Child Process A to acquire and hold the lock
    let mut child_a = Command::new(&current_exe)
        .arg("subproc_worker")
        .arg("--exact")
        .arg("--nocapture")
        .env("TEST_SUBPROCESS_ROLE", "hold_lock")
        .env("TEST_LOCK_PATH", &lock_path)
        .env("TEST_READY_FILE", &ready_file)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("Failed to spawn Child Process A");

    // Wait until Child Process A has acquired the lock
    let mut acquired = false;
    for _ in 0..50 {
        if ready_file.exists() {
            acquired = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(
        acquired,
        "Child Process A must signal acquisition within 5s"
    );

    // 2. Spawn Child Process B to attempt acquiring the same lock independently
    let output_b = Command::new(&current_exe)
        .arg("subproc_worker")
        .arg("--exact")
        .arg("--nocapture")
        .env("TEST_SUBPROCESS_ROLE", "try_lock")
        .env("TEST_LOCK_PATH", &lock_path)
        .output()
        .expect("Failed to run Child Process B");

    // Exit code 42 means lock contention (Ok(None))
    assert_eq!(
        output_b.status.code(),
        Some(42),
        "Child Process B must receive lock contention while Child Process A is running"
    );

    // 3. Terminate Child Process A unexpectedly (SIGKILL)
    child_a.kill().expect("Failed to kill Child Process A");
    let _ = child_a.wait();

    // 4. Spawn Child Process C to verify the Linux kernel automatically released the lock
    let output_c = Command::new(&current_exe)
        .arg("subproc_worker")
        .arg("--exact")
        .arg("--nocapture")
        .env("TEST_SUBPROCESS_ROLE", "try_lock")
        .env("TEST_LOCK_PATH", &lock_path)
        .output()
        .expect("Failed to run Child Process C");

    // Exit code 0 means lock was successfully acquired
    assert_eq!(
        output_c.status.code(),
        Some(0),
        "Child Process C must acquire lock immediately after Child Process A termination"
    );
}

#[tokio::test]
async fn test_14_live_local_worker_and_d1_integration() {
    let worker_url = "http://127.0.0.1:8787";
    let bearer_token = "local-sync-token-12345";

    // Verify local worker is running
    let http = reqwest::Client::new();
    let health_check = http.get(format!("{}/health", worker_url)).send().await;
    let is_running = match health_check {
        Ok(res) => res.status().is_success(),
        Err(_) => false,
    };

    if !is_running {
        eprintln!(
            "[test_14] Local Cloudflare Worker is not running on {}; skipping live test.",
            worker_url
        );
        return;
    }

    // 1. Ingest a capture through the Worker's generic capture API
    let external_id = format!(
        "live_msg_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let ingest_payload = json!({
        "source": "telegram",
        "external_id": external_id,
        "payload": {
            "raw_text": "Live Worker Test Capture: Rust Desktop Ingestion",
            "detected_url": "https://example.com/live"
        }
    });

    let ingest_res = http
        .post(format!("{}/api/v1/captures", worker_url))
        .header("Authorization", format!("Bearer {}", bearer_token))
        .json(&ingest_payload)
        .send()
        .await
        .expect("Failed to send ingestion request to local worker");

    assert_eq!(ingest_res.status(), reqwest::StatusCode::OK);

    // 2. Set up a real local SQLite database
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("live_test.db");
    let lock_path = temp_dir.path().join("live_sync.lock");

    let db_manager = DbManager::new(&db_path).expect("Failed to init SQLite DB");
    let db_mutex = Mutex::new(db_manager);

    // 3. Pull capture using the Rust synchronization engine
    let client = SyncClient::new(
        worker_url.into(),
        bearer_token.into(),
        Some("laptop-main".into()),
    );
    let engine = SyncEngine::new(client.clone(), lock_path);

    let summary = engine
        .sync_cycle(&db_mutex, 50, 10)
        .await
        .expect("sync_cycle failed");
    assert!(summary.status == SyncStatus::Success || summary.status == SyncStatus::UpToDate);
    assert!(summary.pulled_count >= 1);

    // 4. Verify capture was committed into local sync_inbox
    {
        let guard = db_mutex.lock().unwrap();
        let items = SyncEngine::list_inbox(guard.connection(), None, 10).unwrap();
        let found = items.iter().find(|i| i.external_id == external_id);
        assert!(found.is_some(), "Ingested capture must exist in sync_inbox");
        let item = found.unwrap();
        assert_eq!(item.review_status, "pending_review");

        // 5. Triage decision: owner approves the capture and adds notes
        let updated = SyncEngine::update_inbox_review(
            guard.connection(),
            "telegram",
            &external_id,
            "approved",
            Some("Approved by owner in live verification"),
            Some("live,verified"),
        )
        .unwrap();
        assert!(updated);
    }

    // 6. Pull again (or simulate re-pull) and verify triage decisions are preserved
    let summary2 = engine
        .sync_cycle(&db_mutex, 50, 10)
        .await
        .expect("second sync_cycle failed");
    assert_eq!(summary2.status, SyncStatus::UpToDate);

    {
        let guard = db_mutex.lock().unwrap();
        let items = SyncEngine::list_inbox(guard.connection(), None, 10).unwrap();
        let item = items.iter().find(|i| i.external_id == external_id).unwrap();
        assert_eq!(
            item.review_status, "approved",
            "Review status must remain approved"
        );
        assert_eq!(
            item.user_notes.as_deref(),
            Some("Approved by owner in live verification")
        );
        assert_eq!(item.user_tags.as_deref(), Some("live,verified"));
    }
}

#[test]
fn test_15_sqlite_wal_and_synchronous_full_verification() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("wal_test.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    // 1. Verify WAL journal mode is active
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        journal_mode.to_lowercase(),
        "wal",
        "Database must operate in WAL journal mode"
    );

    // 2. Commit a page through atomic sync engine and verify PRAGMA synchronous = FULL (value 2)
    let captures = vec![CaptureDto {
        seq: 1,
        source: "telegram".into(),
        external_id: "test_sync_pragma".into(),
        payload: json!({"test": true}),
        received_at: 1700000000,
    }];

    SyncEngine::commit_page_atomic(conn, &captures, 0).unwrap();

    let sync_val: i64 = conn
        .query_row("PRAGMA synchronous;", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        sync_val, 2,
        "PRAGMA synchronous must be 2 (FULL) during sync operations"
    );
}

#[test]
fn test_16_migration_v5_fresh_and_upgraded_database() {
    let temp_dir = tempdir().unwrap();

    // Case 1: Fresh Database Initialization
    let fresh_path = temp_dir.path().join("fresh.db");
    {
        let db = DbManager::new(&fresh_path).expect("Failed to initialize fresh database");
        let conn = db.connection();

        let table_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('sync_inbox', 'sync_state')",
            [],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(
            table_count, 2,
            "Fresh DB must have sync_inbox and sync_state"
        );

        let seq_val: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'last_local_durable_seq'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(seq_val, "0", "Fresh DB must initialize durable seq to 0");
    }

    // Case 2: Upgraded Database (Simulating pre-existing database with V1..V4 tables)
    let upgrade_path = temp_dir.path().join("upgrade.db");
    {
        // Run V1..V4 SQL to build a pre-V5 database
        let conn = rusqlite::Connection::open(&upgrade_path).unwrap();
        conn.execute_batch(include_str!("../migrations/V1__initial_baseline.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V2__websites_catalog.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V3__media_libraries.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/V4__projects_and_ideas.sql"))
            .unwrap();

        // Seed refinery_schema_history table with versions 1..4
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

        conn.execute("INSERT INTO refinery_schema_history VALUES (1, 'initial_baseline', '2026-01-01T00:00:00Z', '1452982562681307420')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (2, 'websites_catalog', '2026-01-01T00:00:00Z', '11979929822883016311')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (3, 'media_libraries', '2026-01-01T00:00:00Z', '3224906334304212829')", []).unwrap();
        conn.execute("INSERT INTO refinery_schema_history VALUES (4, 'projects_and_ideas', '2026-01-01T00:00:00Z', '9875916871201026411')", []).unwrap();

        // Seed existing user data
        conn.execute(
            "INSERT INTO projects (id, title, slug, description, status) VALUES ('p_1', 'Legacy Project', 'legacy', 'Existing project before V5', 'current')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO websites (id, raw_url, normalized_url, title) VALUES ('w_1', 'https://example.com', 'https://example.com', 'Legacy Website')",
            [],
        ).unwrap();
    }

    // Open via DbManager: runs refinery migrations, detecting V5 as the single pending migration
    {
        let db = DbManager::new(&upgrade_path).expect("Failed to open and upgrade database");
        let conn = db.connection();

        // Verify pre-existing data is completely preserved
        let proj_title: String = conn
            .query_row("SELECT title FROM projects WHERE id = 'p_1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            proj_title, "Legacy Project",
            "Pre-existing project data must be preserved"
        );

        let web_title: String = conn
            .query_row("SELECT title FROM websites WHERE id = 'w_1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            web_title, "Legacy Website",
            "Pre-existing website data must be preserved"
        );

        // Verify V5 tables were created by the upgrade
        let inbox_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sync_inbox", [], |r| r.get(0))
            .unwrap();
        assert_eq!(inbox_count, 0);

        let seq_val: String = conn
            .query_row(
                "SELECT value FROM sync_state WHERE key = 'last_local_durable_seq'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(seq_val, "0");
    }
}

#[test]
fn test_17_entity_conversion_atomic_and_duplicate_prevention() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("conversion_test.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    // 1. Seed captures in sync_inbox
    conn.execute(
        r#"
        INSERT INTO sync_inbox (source, external_id, payload, review_status, seq)
        VALUES
            ('telegram', 'cap_web', '{"raw_text": "GitHub https://github.com", "detected_url": "https://github.com"}', 'pending_review', 1),
            ('telegram', 'cap_proj', '{"raw_text": "New Hub Project", "command": "/project"}', 'pending_review', 2),
            ('telegram', 'cap_bad', '{"raw_text": "Bad URL", "detected_url": "invalid://url"}', 'pending_review', 3)
        "#,
        [],
    ).unwrap();

    // 2. Conversion on pending capture must be rejected: must approve first
    let premature_conv = SyncEngine::convert_capture(
        conn,
        "telegram",
        "cap_web",
        "website",
        json!({
            "url": "https://github.com",
            "title": "GitHub Platform"
        }),
        None,
        None,
    );
    assert!(
        premature_conv.is_err(),
        "Conversion of pending capture must be rejected"
    );
    let err_msg = premature_conv.err().unwrap().to_string();
    assert!(
        err_msg.contains("must be approved before conversion"),
        "Expected approval requirement error, got: {}",
        err_msg
    );

    // 3. Approve capture cap_web
    let approved = SyncEngine::update_inbox_review(
        conn,
        "telegram",
        "cap_web",
        "approved",
        Some("Owner notes: excellent site"),
        Some("dev,git"),
    )
    .expect("Approval must succeed");
    assert!(approved);

    // 4. Successful conversion of approved capture to Website
    let web_res = SyncEngine::convert_capture(
        conn,
        "telegram",
        "cap_web",
        "website",
        json!({
            "url": "https://github.com",
            "title": "GitHub Platform",
            "description": "Code hosting platform"
        }),
        Some("Owner approved website"),
        Some("dev,git"),
    )
    .expect("Conversion to website must succeed");

    assert_eq!(web_res.entity_type, "website");
    assert!(!web_res.entity_id.is_empty());

    // Verify inbox record updated: status remains 'approved', converted info recorded
    let inbox_item = SyncEngine::list_inbox(conn, None, 10)
        .unwrap()
        .into_iter()
        .find(|i| i.external_id == "cap_web")
        .unwrap();
    assert_eq!(inbox_item.review_status, "approved");
    assert_eq!(inbox_item.converted_entity_type.as_deref(), Some("website"));
    assert_eq!(
        inbox_item.converted_entity_id.as_deref(),
        Some(web_res.entity_id.as_str())
    );
    assert_eq!(
        inbox_item.user_notes.as_deref(),
        Some("Owner approved website")
    );

    // Verify permanent website entity created
    let web_title: String = conn
        .query_row(
            "SELECT title FROM websites WHERE id = ?1",
            [&web_res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(web_title, "GitHub Platform");

    // 5. Attempt duplicate conversion of already-converted capture
    let dup_res = SyncEngine::convert_capture(
        conn,
        "telegram",
        "cap_web",
        "website",
        json!({
            "url": "https://github.com/duplicate",
            "title": "Duplicate Try"
        }),
        None,
        None,
    );
    assert!(dup_res.is_err(), "Duplicate conversion must be rejected");
    let err_msg = dup_res.err().unwrap().to_string();
    assert!(
        err_msg.contains("duplicate conversion prevented"),
        "Expected duplicate prevention error, got: {}",
        err_msg
    );

    // 6. Failed conversion preserves approved state and does not create untracked entity
    // Approve cap_bad first
    SyncEngine::update_inbox_review(conn, "telegram", "cap_bad", "approved", None, None).unwrap();

    let fail_res = SyncEngine::convert_capture(
        conn,
        "telegram",
        "cap_bad",
        "website",
        json!({
            "url": "invalid://not-http-url",
            "title": "Invalid Site"
        }),
        None,
        None,
    );
    assert!(fail_res.is_err(), "Invalid URL must fail validation");

    // Verify cap_bad remains approved, converted_entity_id is still NULL, and no entity was created
    let bad_item = SyncEngine::list_inbox(conn, None, 10)
        .unwrap()
        .into_iter()
        .find(|i| i.external_id == "cap_bad")
        .unwrap();
    assert_eq!(
        bad_item.review_status, "approved",
        "Failed conversion must preserve approved state"
    );
    assert!(bad_item.converted_entity_id.is_none());
    assert!(bad_item.converted_entity_type.is_none());

    let site_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM websites WHERE title = 'Invalid Site'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        site_count, 0,
        "No untracked website must be created on failure"
    );

    // 7. Successful approval and conversion to Project
    SyncEngine::update_inbox_review(conn, "telegram", "cap_proj", "approved", None, None).unwrap();

    let proj_res = SyncEngine::convert_capture(
        conn,
        "telegram",
        "cap_proj",
        "project",
        json!({
            "title": "Personal Hub V2",
            "slug": "personal-hub-v2",
            "category": "software",
            "status": "current"
        }),
        Some("Converted to core project"),
        Some("rust,tauri"),
    )
    .expect("Conversion to project must succeed");

    assert_eq!(proj_res.entity_type, "project");

    let proj_slug: String = conn
        .query_row(
            "SELECT slug FROM projects WHERE id = ?1",
            [&proj_res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(proj_slug, "personal-hub-v2");
}

#[test]
fn test_18_all_eight_entity_types_conversion_and_validation() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("all_eight_types_test.db");
    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    // Helper macro / lambda to seed, approve, and verify
    let seed_and_approve = |conn: &mut rusqlite::Connection, ext_id: &str, text: &str| {
        conn.execute(
            "INSERT INTO sync_inbox (source, external_id, payload, review_status, seq) VALUES ('test', ?1, ?2, 'approved', 1)",
            params![ext_id, json!({"raw_text": text}).to_string()],
        ).unwrap();
    };

    // 1. Websites: Valid + Validation Rejection
    seed_and_approve(conn, "c_web_ok", "Website capture");
    let res = SyncEngine::convert_capture(
        conn,
        "test",
        "c_web_ok",
        "website",
        json!({"url": "https://rust-lang.org", "title": "Rust Programming Language"}),
        None,
        None,
    )
    .expect("Website conversion must succeed");
    assert_eq!(res.entity_type, "website");
    let title: String = conn
        .query_row(
            "SELECT title FROM websites WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Rust Programming Language");

    // Website validation rejection (empty title)
    seed_and_approve(conn, "c_web_fail", "Fail website");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_web_fail",
        "website",
        json!({"url": "https://rust-lang.org/fail", "title": "   "}),
        None,
        None,
    );
    assert!(err.is_err(), "Empty website title must be rejected");

    // 2. Projects: Valid + Validation Rejection
    seed_and_approve(conn, "c_proj_ok", "Project capture");
    let res = SyncEngine::convert_capture(
        conn,
        "test",
        "c_proj_ok",
        "project",
        json!({"title": "Engine Architecture", "category": "software", "status": "current"}),
        None,
        None,
    )
    .expect("Project conversion must succeed");
    assert_eq!(res.entity_type, "project");
    let title: String = conn
        .query_row(
            "SELECT title FROM projects WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Engine Architecture");

    // Project validation rejection (invalid category)
    seed_and_approve(conn, "c_proj_fail", "Fail project");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_proj_fail",
        "project",
        json!({"title": "Invalid Category Project", "category": "invalid_cat", "status": "current"}),
        None,
        None,
    );
    assert!(err.is_err(), "Invalid project category must be rejected");

    // 3. Ideas: Valid + Validation Rejection
    seed_and_approve(conn, "c_idea_ok", "Idea capture");
    let res = SyncEngine::convert_capture(
        conn, "test", "c_idea_ok", "idea",
        json!({"title": "Offline-First Mobile Ingress", "raw_input": "Explore offline caching for mobile Telegram client"}),
        None, None,
    ).expect("Idea conversion must succeed");
    assert_eq!(res.entity_type, "idea");
    let raw: String = conn
        .query_row(
            "SELECT raw_input FROM ideas WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(raw, "Explore offline caching for mobile Telegram client");

    // Idea validation rejection (empty raw_input)
    seed_and_approve(conn, "c_idea_fail", "Fail idea");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_idea_fail",
        "idea",
        json!({"title": "Empty raw input idea", "raw_input": "   "}),
        None,
        None,
    );
    assert!(err.is_err(), "Empty idea raw input must be rejected");

    // 4. Games: Valid + Validation Rejection
    seed_and_approve(conn, "c_game_ok", "Game capture");
    let res = SyncEngine::convert_capture(
        conn, "test", "c_game_ok", "game",
        json!({"title": "Celeste", "status": "Playing", "completion_percentage": 75.0, "hours_played": 15.5, "rating": 10}),
        None, None,
    ).expect("Game conversion must succeed");
    assert_eq!(res.entity_type, "game");
    let title: String = conn
        .query_row(
            "SELECT title FROM games WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Celeste");

    // Game validation rejection (rating out of bounds)
    seed_and_approve(conn, "c_game_fail", "Fail game");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_game_fail",
        "game",
        json!({"title": "Invalid Game", "status": "Playing", "rating": 99}),
        None,
        None,
    );
    assert!(err.is_err(), "Rating out of bounds must be rejected");

    // 5. Movies: Valid + Validation Rejection
    seed_and_approve(conn, "c_mov_ok", "Movie capture");
    let res = SyncEngine::convert_capture(
        conn,
        "test",
        "c_mov_ok",
        "movie",
        json!({"title": "Interstellar", "status": "Watched", "release_year": 2014, "rating": 10}),
        None,
        None,
    )
    .expect("Movie conversion must succeed");
    assert_eq!(res.entity_type, "movie");
    let title: String = conn
        .query_row(
            "SELECT title FROM movies WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Interstellar");

    // Movie validation rejection (invalid status)
    seed_and_approve(conn, "c_mov_fail", "Fail movie");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_mov_fail",
        "movie",
        json!({"title": "Invalid Movie", "status": "NonexistentStatus"}),
        None,
        None,
    );
    assert!(err.is_err(), "Invalid movie status must be rejected");

    // 6. Series: Valid + Validation Rejection
    seed_and_approve(conn, "c_ser_ok", "Series capture");
    let res = SyncEngine::convert_capture(
        conn,
        "test",
        "c_ser_ok",
        "series",
        json!({"title": "Dark", "status": "Completed", "total_seasons": 3, "rating": 10}),
        None,
        None,
    )
    .expect("Series conversion must succeed");
    assert_eq!(res.entity_type, "series");
    let seasons: i64 = conn
        .query_row(
            "SELECT total_seasons FROM series WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(seasons, 3);

    // Series validation rejection (total_seasons < 1)
    seed_and_approve(conn, "c_ser_fail", "Fail series");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_ser_fail",
        "series",
        json!({"title": "Invalid Series", "status": "Watching", "total_seasons": 0}),
        None,
        None,
    );
    assert!(err.is_err(), "Total seasons < 1 must be rejected");

    // 7. Anime: Valid + Validation Rejection
    seed_and_approve(conn, "c_ani_ok", "Anime capture");
    let res = SyncEngine::convert_capture(
        conn, "test", "c_ani_ok", "anime",
        json!({"title": "Frieren: Beyond Journey's End", "status": "Completed", "episodes_total": 28, "episodes_watched": 28, "rating": 10}),
        None, None,
    ).expect("Anime conversion must succeed");
    assert_eq!(res.entity_type, "anime");
    let title: String = conn
        .query_row(
            "SELECT title FROM anime WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, "Frieren: Beyond Journey's End");

    // Anime validation rejection (episodes_watched > episodes_total)
    seed_and_approve(conn, "c_ani_fail", "Fail anime");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_ani_fail",
        "anime",
        json!({"title": "Invalid Anime", "status": "Watching", "episodes_total": 12, "episodes_watched": 24}),
        None,
        None,
    );
    assert!(err.is_err(), "Watched exceeding total must be rejected");

    // 8. Books: Valid + Validation Rejection
    seed_and_approve(conn, "c_book_ok", "Book capture");
    let res = SyncEngine::convert_capture(
        conn, "test", "c_book_ok", "book",
        json!({"title": "Rust in Action", "authors": "Tim McNamara", "status": "Reading", "page_count": 450, "current_page": 120}),
        None, None,
    ).expect("Book conversion must succeed");
    assert_eq!(res.entity_type, "book");
    let author: String = conn
        .query_row(
            "SELECT authors FROM books WHERE id = ?1",
            [&res.entity_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(author, "Tim McNamara");

    // Book validation rejection (empty authors)
    seed_and_approve(conn, "c_book_fail", "Fail book");
    let err = SyncEngine::convert_capture(
        conn,
        "test",
        "c_book_fail",
        "book",
        json!({"title": "Book without Author", "authors": "   ", "status": "Want to Read"}),
        None,
        None,
    );
    assert!(err.is_err(), "Empty authors must be rejected");
}

#[test]
fn test_19_atomic_conversion_rollback_on_simulated_failure() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("atomic_rollback_test.db");
    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    // Seed approved capture
    conn.execute(
        "INSERT INTO sync_inbox (source, external_id, payload, review_status, seq) VALUES ('telegram', 'cap_atomic', '{\"raw_text\": \"Atomic Test\"}', 'approved', 1)",
        [],
    ).unwrap();

    // Verify simulating a failure between entity creation and conversion tracking rolls back everything
    {
        let tx = conn.transaction().unwrap();

        // Step 1: Create entity inside tx
        let website = personal_desktop_hub_lib::db::websites::create_website_in_tx(
            &tx,
            personal_desktop_hub_lib::db::websites::CreateWebsiteInput {
                url: "https://atomic-rollback-example.org".to_string(),
                title: "Atomic Rollback Site".to_string(),
                description: None,
                category_id: None,
                is_favorite: None,
                notes: None,
                tags: None,
            },
        )
        .unwrap();

        // Verify entity exists inside the uncommitted transaction
        let in_tx_count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM websites WHERE id = ?1",
                [&website.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(in_tx_count, 1);

        // Step 2: Simulate failure before tx.commit() — tx drops here without commit
    }

    // Verify after rollback that website was NOT created
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM websites WHERE title = 'Atomic Rollback Site'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        count, 0,
        "Rolled back transaction must leave zero created entities in database"
    );

    // Verify capture in sync_inbox remains strictly approved with NULL converted reference
    let item = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
    assert_eq!(item.external_id, "cap_atomic");
    assert_eq!(item.review_status, "approved");
    assert!(item.converted_entity_id.is_none());
    assert!(item.converted_entity_type.is_none());
}

#[test]
fn test_20_review_status_lifecycle_and_invariants() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("review_lifecycle_test.db");
    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    // 1. Seed pending capture
    conn.execute(
        "INSERT INTO sync_inbox (source, external_id, payload, review_status, seq) VALUES ('test', 'cap_life', '{\"raw_text\": \"Lifecycle Test\"}', 'pending_review', 1)",
        [],
    ).unwrap();

    // Invariant: Invalid status string is rejected by Rust validation
    let invalid_res =
        SyncEngine::update_inbox_review(conn, "test", "cap_life", "invalid_status", None, None);
    assert!(
        invalid_res.is_err(),
        "Invalid review status string must be rejected"
    );

    // Invariant: Pending capture cannot be converted
    let pending_conv = SyncEngine::convert_capture(
        conn,
        "test",
        "cap_life",
        "idea",
        json!({"raw_input": "Some idea"}),
        None,
        None,
    );
    assert!(pending_conv.is_err(), "Pending capture cannot be converted");

    // 2. Pending -> Rejected transition
    SyncEngine::update_inbox_review(
        conn,
        "test",
        "cap_life",
        "rejected",
        Some("Initial rejection"),
        None,
    )
    .unwrap();
    let item = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
    assert_eq!(item.review_status, "rejected");
    assert_eq!(item.user_notes.as_deref(), Some("Initial rejection"));

    // Invariant: Rejected capture cannot be converted
    let rejected_conv = SyncEngine::convert_capture(
        conn,
        "test",
        "cap_life",
        "idea",
        json!({"raw_input": "Some idea"}),
        None,
        None,
    );
    assert!(
        rejected_conv.is_err(),
        "Rejected capture cannot be converted"
    );
    assert!(rejected_conv
        .err()
        .unwrap()
        .to_string()
        .contains("Rejected capture cannot be converted"));

    // 3. Rejected -> Approved transition (owner correction)
    SyncEngine::update_inbox_review(
        conn,
        "test",
        "cap_life",
        "approved",
        Some("Reconsidered & approved"),
        Some("life,cycle"),
    )
    .unwrap();
    let item = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
    assert_eq!(item.review_status, "approved");
    assert_eq!(item.user_notes.as_deref(), Some("Reconsidered & approved"));
    assert_eq!(item.user_tags.as_deref(), Some("life,cycle"));

    // 4. Approved -> Conversion succeeds
    let conv = SyncEngine::convert_capture(
        conn,
        "test",
        "cap_life",
        "idea",
        json!({"title": "Lifecycle Idea", "raw_input": "Lifecycle raw idea input"}),
        None,
        None,
    )
    .unwrap();
    assert_eq!(conv.entity_type, "idea");

    // 5. Invariant: Already converted capture cannot be converted again
    let dup_conv = SyncEngine::convert_capture(
        conn,
        "test",
        "cap_life",
        "idea",
        json!({"title": "Duplicate", "raw_input": "Duplicate"}),
        None,
        None,
    );
    assert!(dup_conv.is_err(), "Duplicate conversion must be rejected");

    // 6. Invariant: Already converted capture cannot change review status away from approved
    let demote_res =
        SyncEngine::update_inbox_review(conn, "test", "cap_life", "rejected", None, None);
    assert!(
        demote_res.is_err(),
        "Cannot change review status of already converted capture"
    );

    // But notes and tags CAN still be updated on converted items without demoting status
    SyncEngine::update_inbox_review(
        conn,
        "test",
        "cap_life",
        "approved",
        Some("Updated notes after conversion"),
        None,
    )
    .unwrap();
    let item = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
    assert_eq!(
        item.user_notes.as_deref(),
        Some("Updated notes after conversion")
    );
    assert_eq!(item.review_status, "approved");
    assert_eq!(
        item.converted_entity_id.as_deref(),
        Some(conv.entity_id.as_str())
    );

    // 7. Invariant: Notes and tags survive subsequent duplicate synchronization pulls
    let dup_dto = CaptureDto {
        seq: 1,
        source: "test".to_string(),
        external_id: "cap_life".to_string(),
        payload: json!({"raw_text": "Updated remote text"}),
        received_at: 1700000000,
    };
    let (ins, dups, _) = SyncEngine::commit_page_atomic(conn, &[dup_dto], 1).unwrap();
    assert_eq!(ins, 0);
    assert_eq!(dups, 1);

    let item_after_dup = SyncEngine::list_inbox(conn, None, 1).unwrap().remove(0);
    assert_eq!(
        item_after_dup.user_notes.as_deref(),
        Some("Updated notes after conversion")
    );
    assert_eq!(item_after_dup.user_tags.as_deref(), Some("life,cycle"));
    assert_eq!(item_after_dup.review_status, "approved");
    assert_eq!(
        item_after_dup.converted_entity_id.as_deref(),
        Some(conv.entity_id.as_str())
    );
}

#[test]
fn test_clear_inbox_history_removes_only_reviewed_and_preserves_watermark() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test_clear_history.db");
    let mut db_manager = DbManager::new(&db_path).unwrap();
    let conn = db_manager.connection_mut();

    let captures = vec![
        CaptureDto {
            seq: 1,
            source: "telegram".to_string(),
            external_id: "pending_1".to_string(),
            payload: json!({"raw_text": "Waiting message"}),
            received_at: 1700000001,
        },
        CaptureDto {
            seq: 2,
            source: "telegram".to_string(),
            external_id: "approved_2".to_string(),
            payload: json!({"raw_text": "Accepted message"}),
            received_at: 1700000002,
        },
        CaptureDto {
            seq: 3,
            source: "telegram".to_string(),
            external_id: "rejected_3".to_string(),
            payload: json!({"raw_text": "Rejected message"}),
            received_at: 1700000003,
        },
    ];

    SyncEngine::commit_page_atomic(conn, &captures, 3).unwrap();
    SyncEngine::update_inbox_review(conn, "telegram", "approved_2", "approved", None, None)
        .unwrap();
    SyncEngine::update_inbox_review(conn, "telegram", "rejected_3", "rejected", None, None)
        .unwrap();

    // Clear history must remove only approved and rejected rows
    let deleted = SyncEngine::clear_inbox_history(conn).unwrap();
    assert_eq!(deleted, 2);

    // Waiting message remains intact
    let remaining = SyncEngine::list_inbox(conn, None, 100).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].external_id, "pending_1");
    assert_eq!(remaining[0].review_status, "pending_review");

    // Durable watermark is preserved so cleared items are never re-pulled
    let durable_seq = SyncEngine::get_local_durable_seq(conn).unwrap();
    assert_eq!(durable_seq, 3);
}
