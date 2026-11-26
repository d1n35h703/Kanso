use personal_desktop_hub_lib::db::DbManager;
use tempfile::NamedTempFile;

#[test]
fn test_database_initialization_and_migrations() {
    let temp_file = NamedTempFile::new().expect("Failed to create temporary file for test db");
    let path = temp_file.path();

    let db = DbManager::new(path).expect("Failed to initialize DbManager and run migrations");

    // Verify metadata seeded by V1 migration
    let metadata = db.get_metadata().expect("Failed to query metadata");
    assert_eq!(
        metadata.get("schema_version"),
        Some(&"1.0.0".to_string()),
        "Schema version must be 1.0.0 after V1 migration"
    );
    assert_eq!(
        metadata.get("app_name"),
        Some(&"Personal Desktop Hub".to_string()),
        "App name must match specification"
    );

    // Verify session was recorded
    let sessions = db.count_sessions().expect("Failed to count sessions");
    assert_eq!(sessions, 1, "Initial session must be recorded on launch");
}

#[test]
fn test_event_recording_and_persistence() {
    let temp_file = NamedTempFile::new().expect("Failed to create temporary file for test db");
    let path = temp_file.path();

    {
        let mut db = DbManager::new(path).expect("Failed to initialize DbManager");
        let event = db
            .add_event("PHASE_1_TEST", Some("Verification payload for persistence"))
            .expect("Failed to add test event");

        assert_eq!(event.event_type, "PHASE_1_TEST");
        assert_eq!(
            event.payload,
            Some("Verification payload for persistence".to_string())
        );
        assert!(!event.id.is_empty());
    }

    // Re-open database from disk to verify persistence across restarts
    {
        let db = DbManager::new(path).expect("Failed to re-open DbManager");
        let count = db.count_events().expect("Failed to count events");
        assert_eq!(
            count, 1,
            "Event count must persist across re-opening database"
        );

        let events = db.list_events(10).expect("Failed to list events");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "PHASE_1_TEST");
        assert_eq!(
            events[0].payload,
            Some("Verification payload for persistence".to_string())
        );

        // Verify session count incremented on second open
        let sessions = db.count_sessions().expect("Failed to count sessions");
        assert_eq!(
            sessions, 2,
            "Session count must increment on subsequent startup"
        );
    }
}

#[test]
fn test_resolve_database_path() {
    let temp_dir = tempfile::tempdir().expect("Failed to create temporary directory");
    let resolved = personal_desktop_hub_lib::db::resolve_database_path(temp_dir.path());
    assert_eq!(
        resolved,
        temp_dir.path().join("personal-desktop-hub.db"),
        "Resolved database path must match expected file in target data directory"
    );
}
