use personal_desktop_hub_lib::db::books::{list_books, BookFilter};
use personal_desktop_hub_lib::db::movies::{list_movies, MovieFilter};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::ai::{InboxClassifier, OpenRouterClient};
use personal_desktop_hub_lib::services::sync::{CaptureDto, SyncEngine};
use serde_json::json;
use std::sync::Mutex;
use tempfile::tempdir;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

#[tokio::test]
async fn test_autosort_high_confidence_saves_and_ambiguous_or_project_stays_in_inbox() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("autosort.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let captures = vec![
        CaptureDto {
            seq: 1,
            source: "telegram".to_string(),
            external_id: "msg_movie".to_string(),
            payload: json!({"raw_text": "Interstellar"}),
            received_at: 1700000001,
        },
        CaptureDto {
            seq: 2,
            source: "telegram".to_string(),
            external_id: "msg_book".to_string(),
            payload: json!({"raw_text": "Atomic Habits"}),
            received_at: 1700000002,
        },
        CaptureDto {
            seq: 3,
            source: "telegram".to_string(),
            external_id: "msg_ambiguous".to_string(),
            payload: json!({"raw_text": "Dune"}),
            received_at: 1700000003,
        },
        CaptureDto {
            seq: 4,
            source: "telegram".to_string(),
            external_id: "msg_project".to_string(),
            payload: json!({"raw_text": "/project Build private Rust daemon at /home/user/secret"}),
            received_at: 1700000004,
        },
    ];
    SyncEngine::commit_page_atomic(db_manager.connection_mut(), &captures, 4).unwrap();
    let db_mutex = Mutex::new(db_manager);

    // Mock OpenRouter chat completions endpoint
    Mock::given(method("POST"))
        .and(path("/api/v1/chat/completions"))
        .and(header("Authorization", "Bearer test-free-key"))
        .respond_with(|req: &Request| {
            let parsed: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            let user_msg = parsed["messages"][1]["content"]
                .as_str()
                .unwrap_or("");
            // Privacy invariant: project message must NEVER be sent to OpenRouter
            assert!(
                !user_msg.contains("/home/user/secret"),
                "Project capture must never be sent to cloud AI!"
            );

            let content = if user_msg.contains("Interstellar") {
                r#"{"entity_type":"movie","title":"Interstellar","creator":"Christopher Nolan","year":2014,"confidence":0.97,"reason":"Well-known sci-fi feature film.","alternatives":[]}"#
            } else if user_msg.contains("Atomic Habits") {
                r#"{"entity_type":"book","title":"Atomic Habits","creator":"James Clear","year":2018,"confidence":0.98,"reason":"Bestselling self-help book.","alternatives":[]}"#
            } else {
                r#"{"entity_type":"book","title":"Dune","creator":"Frank Herbert","year":1965,"confidence":0.60,"reason":"Famous as both a sci-fi novel and film.","alternatives":["movie"]}"#
            };

            ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{
                    "message": {
                        "content": content
                    }
                }]
            }))
        })
        .expect(3) // Exactly 3 calls (movie, book, dune) — project must NOT call OpenRouter
        .mount(&mock_server)
        .await;

    let endpoint = format!("{}/api/v1/chat/completions", mock_server.uri());
    let client =
        OpenRouterClient::with_endpoint(endpoint, "test-free-key".to_string(), None).unwrap();

    let summary = InboxClassifier::auto_sort_pending(&db_mutex, Some(&client))
        .await
        .unwrap();

    assert_eq!(summary.processed_count, 4);
    assert_eq!(summary.auto_saved_count, 2);
    assert_eq!(summary.needs_review_count, 2);
    assert!(summary.used_openrouter);
    assert!(summary.openrouter_error.is_none());

    let guard = db_mutex.lock().unwrap();
    let conn = guard.connection();

    // High-confidence movie and book were auto-saved to domain tables
    let movies = list_movies(conn, MovieFilter::default()).unwrap();
    assert_eq!(movies.len(), 1);
    assert_eq!(movies[0].title, "Interstellar");
    assert_eq!(movies[0].director.as_deref(), Some("Christopher Nolan"));

    let books = list_books(conn, BookFilter::default()).unwrap();
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].title, "Atomic Habits");
    assert_eq!(books[0].authors, "James Clear");

    // Only Dune and the private project remain in pending_review
    let pending = SyncEngine::list_inbox(conn, Some("pending_review"), 50).unwrap();
    assert_eq!(pending.len(), 2);

    let dune = pending
        .iter()
        .find(|i| i.external_id == "msg_ambiguous")
        .expect("Dune should wait in Inbox");
    let suggestion = dune
        .payload
        .get("ai_suggestion")
        .expect("ai_suggestion should be saved on payload");
    assert_eq!(suggestion.get("entity_type").and_then(|v| v.as_str()), Some("book"));
    assert_eq!(
        suggestion
            .get("alternatives")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(1)
    );
}

#[test]
fn test_openrouter_rejects_paid_models() {
    let res = OpenRouterClient::with_endpoint(
        "https://openrouter.ai/api/v1/chat/completions".to_string(),
        "test-key".to_string(),
        Some("openai/gpt-4o".to_string()),
    );
    assert!(res.is_err());
    let err_msg = res.err().unwrap().to_string();
    assert!(err_msg.contains("₹0/month"));
}

#[tokio::test]
async fn test_autosort_handles_rate_limit_gracefully() {
    let mock_server = MockServer::start().await;
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("autosort_429.db");

    let mut db_manager = DbManager::new(&db_path).unwrap();
    let captures = vec![CaptureDto {
        seq: 1,
        source: "telegram".to_string(),
        external_id: "msg_1".to_string(),
        payload: json!({"raw_text": "Inception"}),
        received_at: 1700000001,
    }];
    SyncEngine::commit_page_atomic(db_manager.connection_mut(), &captures, 1).unwrap();
    let db_mutex = Mutex::new(db_manager);

    Mock::given(method("POST"))
        .and(path("/api/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_string("Too Many Requests"))
        .expect(1)
        .mount(&mock_server)
        .await;

    let endpoint = format!("{}/api/v1/chat/completions", mock_server.uri());
    let client =
        OpenRouterClient::with_endpoint(endpoint, "test-free-key".to_string(), None).unwrap();

    let summary = InboxClassifier::auto_sort_pending(&db_mutex, Some(&client))
        .await
        .unwrap();

    assert_eq!(summary.auto_saved_count, 0);
    assert_eq!(summary.needs_review_count, 1);
    assert!(summary
        .openrouter_error
        .as_deref()
        .unwrap_or("")
        .contains("rate limit"));
}
