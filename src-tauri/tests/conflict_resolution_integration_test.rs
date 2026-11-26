use chrono::Utc;
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::sync::client::PushMutationDto;
use personal_desktop_hub_lib::services::sync::conflict_resolver::{
    resolve_conflict_in_tx, ConflictResolutionStrategy, ResolveConflictInput,
};
use personal_desktop_hub_lib::services::sync::SyncEngine;
use rusqlite::params;
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

fn setup_test_db() -> (tempfile::TempDir, DbManager) {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("conflict_test.db");
    let db = DbManager::new(&db_path).unwrap();
    (temp_dir, db)
}

#[test]
fn test_01_list_pending_conflicts_does_not_mutate_state() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Insert 2 pending conflicts
    let c1 = Uuid::new_v4().to_string();
    let c2 = Uuid::new_v4().to_string();
    let later = (Utc::now() + chrono::Duration::seconds(1)).to_rfc3339();

    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (?1, 'website', 'w1', 1, 2, 2, '{"id":"w1","title":"Local 1"}', '{"id":"w1","title":"Remote 1"}', '{"title":{"local":"Local 1","remote":"Remote 1"}}', 'dev-r1', 100, 'pending', ?2)
        "#,
        params![&c1, &now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (?1, 'idea', 'i1', 1, 2, 3, '{"id":"i1","title":"Local Idea"}', '{"id":"i1","title":"Remote Idea"}', '{"title":{"local":"Local Idea","remote":"Remote Idea"}}', 'dev-r2', 200, 'pending', ?2)
        "#,
        params![&c2, &later],
    ).unwrap();

    // Listing active conflicts
    let conflicts = SyncEngine::list_active_conflicts(conn).unwrap();
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0].id, c2); // DESC order
    assert_eq!(conflicts[1].id, c1);

    // Verify status remains strictly pending and zero writes occurred
    for c in &conflicts {
        assert_eq!(c.resolution_status, "pending");
    }

    let pending_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_conflicts WHERE resolution_status = 'pending'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pending_count, 2);
}

#[test]
fn test_02_resolution_keep_local_updates_domain_outbox_and_metadata() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Seed local website at version 2
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, description, is_favorite, is_archived, created_at, updated_at)
        VALUES ('site-1', 'https://local.org', 'https://local.org', 'Local Kept Title', 'Local notes', 1, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('website', 'site-1', 2, 'dev-local', 'hash-v2', 0, ?1)
        "#,
        params![&now],
    ).unwrap();

    // Seed original conflicting mutation in outbox for audit history
    let orig_mut_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status, retry_count, created_at, updated_at)
        VALUES ('out-orig-1', ?1, 'website', 'site-1', 'update', 1, '{"id":"site-1","title":"Local Kept Title"}', 'conflict', 1, ?2, ?2)
        "#,
        params![&orig_mut_id, &now],
    ).unwrap();

    // Seed conflict record (local v2 vs remote v3)
    let conflict_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'site-1', 1, 2, 3,
            '{"id":"site-1","title":"Local Kept Title","url":"https://local.org","description":"Local notes"}',
            '{"id":"site-1","title":"Remote Title","url":"https://remote.org","description":"Remote notes"}',
            '{"title":{"local":"Local Kept Title","remote":"Remote Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id, &now],
    ).unwrap();

    // Resolve: KeepLocal
    let result = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    )
    .unwrap();

    // 1. Result summary
    assert_eq!(result.conflict_id, conflict_id);
    assert_eq!(result.resolution_status, "resolved_local");
    assert_eq!(result.resolved_version, 4); // MAX(2, 3) + 1 = 4
    assert!(!result.new_mutation_id.is_empty());
    assert_ne!(result.new_mutation_id, orig_mut_id);

    // 2. Domain row preserved
    let title: String = conn
        .query_row("SELECT title FROM websites WHERE id = 'site-1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(title, "Local Kept Title");

    // 3. Entity sync state updated to 4
    let (v, is_del): (i64, i64) = conn.query_row(
        "SELECT version, is_deleted FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'site-1'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(v, 4);
    assert_eq!(is_del, 0);

    // 4. Fresh outbox mutation: pending, base_version = 3 (server current version)
    let new_m: (String, String, i64, String) = conn.query_row(
        "SELECT operation, status, base_version, payload FROM sync_outbox WHERE mutation_id = ?1",
        [&result.new_mutation_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(new_m.0, "update");
    assert_eq!(new_m.1, "pending");
    assert_eq!(new_m.2, 3);
    assert!(new_m.3.contains("Local Kept Title"));

    // 5. Original conflicting outbox mutation preserved for audit
    let orig_status: String = conn
        .query_row(
            "SELECT status FROM sync_outbox WHERE mutation_id = ?1",
            [&orig_mut_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        orig_status, "conflict",
        "Original outbox record must remain 'conflict' for audit"
    );

    // 6. Conflict record updated to resolved_local (not deleted)
    let (res_status, res_at): (String, Option<String>) = conn
        .query_row(
            "SELECT resolution_status, resolved_at FROM sync_conflicts WHERE id = ?1",
            [&conflict_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(res_status, "resolved_local");
    assert!(res_at.is_some());
}

#[test]
fn test_03_resolution_accept_remote_updates_domain_and_creates_outbox_mutation() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Seed local idea
    conn.execute(
        r#"
        INSERT INTO ideas (id, title, raw_input, summary, status, is_favorite, created_at, updated_at)
        VALUES ('idea-1', 'Local Old Title', 'raw text', 'old summary', 'captured', 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('idea', 'idea-1', 2, 'dev-local', 'hash-v2', 0, ?1)
        "#,
        params![&now],
    ).unwrap();

    // Seed conflicting local outbox mutation
    let orig_mut_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status, retry_count, created_at, updated_at)
        VALUES ('out-orig-idea', ?1, 'idea', 'idea-1', 'update', 1, '{"id":"idea-1","title":"Local Old Title"}', 'conflict', 1, ?2, ?2)
        "#,
        params![&orig_mut_id, &now],
    ).unwrap();

    let conflict_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'idea', 'idea-1', 1, 2, 3,
            '{"id":"idea-1","title":"Local Old Title","raw_input":"raw text","summary":"old summary"}',
            '{"id":"idea-1","title":"Remote Superior Title","raw_input":"peer raw input","summary":"peer summary"}',
            '{"title":{"local":"Local Old Title","remote":"Remote Superior Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id, &now],
    ).unwrap();

    // Resolve: AcceptRemote
    let result = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();

    assert_eq!(result.resolution_status, "resolved_remote");
    assert_eq!(
        result.resolved_version, 4,
        "MAX(local_version=2, remote_version=3) + 1 must be 4"
    );
    assert!(
        !result.new_mutation_id.is_empty(),
        "AcceptRemote MUST create a fresh resolution outbox mutation"
    );

    // Verify domain row was updated with remote snapshot
    let (title, summary): (String, Option<String>) = conn
        .query_row(
            "SELECT title, summary FROM ideas WHERE id = 'idea-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(title, "Remote Superior Title");
    assert_eq!(summary.as_deref(), Some("peer summary"));

    // Verify entity_sync_state updated to resolved version 4
    let (v, is_del): (i64, i64) = conn.query_row(
        "SELECT version, is_deleted FROM entity_sync_state WHERE entity_type = 'idea' AND entity_id = 'idea-1'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(
        v, 4,
        "Entity sync state version must equal resolved version 4"
    );
    assert_eq!(is_del, 0);

    // Verify original conflicting outbox mutation is PRESERVED in status = 'conflict' for audit and lineage
    let orig_status: String = conn
        .query_row(
            "SELECT status FROM sync_outbox WHERE mutation_id = ?1",
            [&orig_mut_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        orig_status, "conflict",
        "Original outbox record must remain 'conflict' for audit and lineage"
    );

    // Verify new resolution outbox mutation is queued with status = 'pending', base_version = 3, operation = 'update'
    let (new_op, new_status, new_base_v, new_payload): (String, String, i64, String) = conn.query_row(
        "SELECT operation, status, base_version, payload FROM sync_outbox WHERE mutation_id = ?1",
        [&result.new_mutation_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(new_op, "update");
    assert_eq!(new_status, "pending");
    assert_eq!(
        new_base_v, 3,
        "New resolution mutation base_version must match server remote_version (3)"
    );
    assert!(new_payload.contains("Remote Superior Title"));

    // Verify list_pending_for_push surfaces exactly this new resolution mutation (conflict is no longer 'pending')
    let pending_outbox =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(
        pending_outbox.len(),
        1,
        "Only the new resolution mutation must be pending for push"
    );
    assert_eq!(pending_outbox[0].mutation_id, result.new_mutation_id);
    assert_eq!(pending_outbox[0].base_version, 3);
}

#[test]
fn test_04_resolution_manual_merge_validates_fields_and_prevents_identity_change() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Seed local project
    conn.execute(
        r#"
        INSERT INTO projects (id, title, slug, category, status, priority, description, created_at, updated_at)
        VALUES ('proj-1', 'Local Proj Title', 'proj-1', 'software', 'current', 'medium', 'Local description', ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('project', 'proj-1', 2, 'dev-local', 'hash-v2', 0, ?1)
        "#,
        params![&now],
    ).unwrap();

    let conflict_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'project', 'proj-1', 1, 2, 3,
            '{"id":"proj-1","title":"Local Proj Title","description":"Local description","priority":"medium","status":"current"}',
            '{"id":"proj-1","title":"Remote Proj Title","description":"Remote description","priority":"high","status":"current"}',
            '{"title":{"local":"Local Proj Title","remote":"Remote Proj Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id, &now],
    ).unwrap();

    // 1. Attempting to alter 'id' or 'entity_type' in merge MUST fail
    let mut bad_fields = serde_json::Map::new();
    bad_fields.insert("id".to_string(), json!("hacked-id"));
    let err_id = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::ManualMerge { fields: bad_fields },
        },
    );
    assert!(err_id.is_err(), "Must reject modification of 'id'");

    // 2. Attempting empty required title in merge MUST fail
    let mut empty_title_fields = serde_json::Map::new();
    empty_title_fields.insert("title".to_string(), json!("   "));
    let err_title = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::ManualMerge {
                fields: empty_title_fields,
            },
        },
    );
    assert!(err_title.is_err(), "Must reject empty required title");

    // 3. Valid manual merge: take title from remote, description from local, priority from remote
    let mut valid_fields = serde_json::Map::new();
    valid_fields.insert("title".to_string(), json!("Remote Proj Title"));
    valid_fields.insert("priority".to_string(), json!("high"));

    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::ManualMerge {
                fields: valid_fields,
            },
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_merged");
    assert_eq!(res.resolved_version, 4);

    // Verify domain table has merged values
    let (title, desc, prio): (String, Option<String>, String) = conn
        .query_row(
            "SELECT title, description, priority FROM projects WHERE id = 'proj-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(title, "Remote Proj Title");
    assert_eq!(desc.as_deref(), Some("Local description"));
    assert_eq!(prio, "high");

    // Verify outbox mutation queued with base_version = 3 (remote_version)
    let (base_v, op, status): (i64, String, String) = conn
        .query_row(
            "SELECT base_version, operation, status FROM sync_outbox WHERE mutation_id = ?1",
            [&res.new_mutation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(base_v, 3);
    assert_eq!(op, "update");
    assert_eq!(status, "pending");
}

#[test]
fn test_05_remote_tombstone_anti_resurrection_guard_and_accept_remote_delete() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Local website exists
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('tomb-site-1', 'https://tomb.org', 'https://tomb.org', 'Active Local Site', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('website', 'tomb-site-1', 2, 'dev-local', 'hash-v2', 0, ?1)
        "#,
        params![&now],
    ).unwrap();

    // Remote deleted this entity (tombstone payload = '{}')
    let conflict_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'tomb-site-1', 1, 2, 2,
            '{"id":"tomb-site-1","title":"Active Local Site","url":"https://tomb.org"}',
            '{}',
            '{"_tombstone":{"local":"active","remote":"deleted"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id, &now],
    )
    .unwrap();

    // 1. Keep Local against remote tombstone MUST be rejected (Anti-Resurrection Guard)
    let err_keep = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 2,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(
        err_keep.is_err(),
        "Must reject KeepLocal against remote tombstone"
    );
    let err_msg = err_keep.unwrap_err().to_string();
    assert!(err_msg.contains("resurrection") || err_msg.contains("tombstone"));

    // 2. ManualMerge against remote tombstone MUST be rejected
    let err_merge = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 2,
            strategy: ConflictResolutionStrategy::ManualMerge {
                fields: serde_json::Map::new(),
            },
        },
    );
    assert!(
        err_merge.is_err(),
        "Must reject ManualMerge with remote tombstone"
    );

    // 3. Accept Remote confirms the deletion locally
    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 2,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_remote");
    assert_eq!(res.resolved_version, 3, "MAX(2, 2) + 1 must be 3");
    assert!(
        !res.new_mutation_id.is_empty(),
        "AcceptRemote creates a delete outbox mutation"
    );

    // Verify domain row was deleted
    let site_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM websites WHERE id = 'tomb-site-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(site_exists, 0, "Website row must be deleted");

    // Verify deletion_tombstones entry exists
    let tombstone_exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type = 'website' AND entity_id = 'tomb-site-1'",
        [],
        |r| r.get(0),
    ).unwrap();
    assert_eq!(tombstone_exists, 1);

    // Verify entity_sync_state marked is_deleted = 1, version = 3
    let (v, is_del): (i64, i64) = conn.query_row(
        "SELECT version, is_deleted FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'tomb-site-1'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(v, 3);
    assert_eq!(is_del, 1);

    // Verify outbox mutation queued with operation = 'delete', base_version = 2
    let (op, base_v, status): (String, i64, String) = conn
        .query_row(
            "SELECT operation, base_version, status FROM sync_outbox WHERE mutation_id = ?1",
            [&res.new_mutation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(op, "delete");
    assert_eq!(base_v, 2);
    assert_eq!(status, "pending");
}

#[test]
fn test_06_local_tombstone_keep_local_and_accept_remote() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Scenario: Local was deleted, but peer updated remotely
    // Part A: AcceptRemote recreates the entity locally
    let conflict_id_a = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'book', 'b-tomb-1', 1, 2, 2,
            '{}',
            '{"id":"b-tomb-1","title":"Remote Updated Book","authors":"Peer Author","status":"Want to Read"}',
            '{"_tombstone":{"local":"deleted","remote":"active"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id_a, &now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('book', 'b-tomb-1', 2, 'dev-local', 'hash-del', 1, ?1)
        "#,
        params![&now],
    ).unwrap();

    let res_a = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id_a.clone(),
            expected_local_version: 2,
            expected_remote_version: 2,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();

    assert_eq!(res_a.resolution_status, "resolved_remote");
    assert_eq!(res_a.resolved_version, 3, "MAX(2, 2) + 1 must be 3");
    assert!(!res_a.new_mutation_id.is_empty());

    // Verify book was recreated in domain table
    let (title, authors): (String, String) = conn
        .query_row(
            "SELECT title, authors FROM books WHERE id = 'b-tomb-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(title, "Remote Updated Book");
    assert_eq!(authors, "Peer Author");

    // Sync state is_deleted = 0, version = 3
    let (v_book, is_del): (i64, i64) = conn.query_row(
        "SELECT version, is_deleted FROM entity_sync_state WHERE entity_type = 'book' AND entity_id = 'b-tomb-1'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(v_book, 3);
    assert_eq!(is_del, 0);

    // Verify outbox mutation queued with operation = 'update', base_version = 2
    let (op_a, base_v_a, status_a): (String, i64, String) = conn
        .query_row(
            "SELECT operation, base_version, status FROM sync_outbox WHERE mutation_id = ?1",
            [&res_a.new_mutation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(op_a, "update");
    assert_eq!(base_v_a, 2);
    assert_eq!(status_a, "pending");

    // Part B: KeepLocal confirms local deletion against remote update
    let conflict_id_b = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'game', 'g-tomb-2', 1, 2, 2,
            '{}',
            '{"id":"g-tomb-2","title":"Remote Updated Game","status":"Playing"}',
            '{"_tombstone":{"local":"deleted","remote":"active"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id_b, &now],
    )
    .unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('game', 'g-tomb-2', 2, 'dev-local', 'hash-del', 1, ?1)
        "#,
        params![&now],
    ).unwrap();

    let res_b = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id_b.clone(),
            expected_local_version: 2,
            expected_remote_version: 2,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    )
    .unwrap();

    assert_eq!(res_b.resolution_status, "resolved_local");
    assert_eq!(res_b.resolved_version, 3); // MAX(2, 2) + 1 = 3
    assert!(!res_b.new_mutation_id.is_empty());

    // Verify queued outbox mutation has operation = 'delete' and base_version = 2 (remote_version)
    let (op, base_v, payload): (String, i64, String) = conn
        .query_row(
            "SELECT operation, base_version, payload FROM sync_outbox WHERE mutation_id = ?1",
            [&res_b.new_mutation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(op, "delete");
    assert_eq!(base_v, 2);
    assert_eq!(payload, "{}");

    // Verify entity_sync_state version = 3, is_deleted = 1
    let (v_b, is_del_b): (i64, i64) = conn.query_row(
        "SELECT version, is_deleted FROM entity_sync_state WHERE entity_type = 'game' AND entity_id = 'g-tomb-2'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(v_b, 3);
    assert_eq!(is_del_b, 1);
}

#[test]
fn test_07_stale_submissions_and_double_resolution_guards() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-stale-1', 'https://stale.org', 'https://stale.org', 'Stale Site', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('website', 'w-stale-1', 2, 'dev-local', 'hash-v2', 0, ?1)
        "#,
        params![&now],
    ).unwrap();

    let conflict_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'w-stale-1', 1, 2, 3,
            '{"id":"w-stale-1","title":"Stale Site","url":"https://stale.org"}',
            '{"id":"w-stale-1","title":"Remote Site","url":"https://remote.org"}',
            '{"title":{"local":"Stale Site","remote":"Remote Site"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&conflict_id, &now],
    )
    .unwrap();

    // 1. Mismatched expected local version fails
    let err_stale_l = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 1, // Wrong! Actual is 2
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(err_stale_l.is_err());
    assert!(err_stale_l
        .unwrap_err()
        .to_string()
        .contains("Stale conflict data"));

    // 2. Mismatched expected remote version fails
    let err_stale_r = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 4, // Wrong! Actual is 3
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(err_stale_r.is_err());
    assert!(err_stale_r
        .unwrap_err()
        .to_string()
        .contains("Stale conflict data"));

    // 3. Stale local sync state (advanced version) fails
    conn.execute(
        "UPDATE entity_sync_state SET version = 5 WHERE entity_type = 'website' AND entity_id = 'w-stale-1'",
        [],
    ).unwrap();
    let err_stale_state = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(err_stale_state.is_err());
    assert!(err_stale_state
        .unwrap_err()
        .to_string()
        .contains("Local entity was modified"));

    // Reset back to version 2 for valid resolution
    conn.execute(
        "UPDATE entity_sync_state SET version = 2 WHERE entity_type = 'website' AND entity_id = 'w-stale-1'",
        [],
    ).unwrap();

    // 4. First resolution attempt succeeds
    let res1 = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(res1.is_ok());

    // 5. Second resolution attempt on the same conflict MUST fail
    let err_double = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: conflict_id.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(err_double.is_err());
    assert!(err_double
        .unwrap_err()
        .to_string()
        .contains("already been resolved"));
}

#[test]
fn test_08_deterministic_failure_injection_after_writes_begun_for_all_three_actions() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // --- Part A: KeepLocal failure injection ---
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-inj-1', 'https://inj1.org', 'https://inj1.org', 'Orig Title 1', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();
    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'w-inj-1', 2, 'dev-local', 'hash-1', 0, ?1)",
        params![&now],
    ).unwrap();
    let c_a = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (?1, 'website', 'w-inj-1', 1, 2, 3, '{"id":"w-inj-1","title":"Orig Title 1","url":"https://inj1.org"}', '{"id":"w-inj-1","title":"Remote 1","url":"https://inj1.org"}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&c_a, &now],
    ).unwrap();

    // Install trigger on sync_conflicts that aborts (fires after domain, entity_sync_state, and sync_outbox writes)
    conn.execute(
        &format!(
            r#"
            CREATE TRIGGER abort_on_conflict_update_a
            BEFORE UPDATE ON sync_conflicts
            WHEN NEW.id = '{}'
            BEGIN
                SELECT RAISE(ABORT, 'injected failure during KeepLocal conflict update');
            END;
            "#,
            c_a
        ),
        [],
    )
    .unwrap();

    let err_a = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_a.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    );
    assert!(err_a.is_err(), "Must fail when trigger aborts");

    // Verify complete rollback for Part A
    let title_a: String = conn
        .query_row("SELECT title FROM websites WHERE id = 'w-inj-1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(title_a, "Orig Title 1", "Domain row must roll back");
    let v_a: i64 = conn.query_row("SELECT version FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'w-inj-1'", [], |r| r.get(0)).unwrap();
    assert_eq!(v_a, 2, "Sync state version must roll back");
    let out_a: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_id = 'w-inj-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(out_a, 0, "Outbox mutation must roll back");
    let status_a: String = conn
        .query_row(
            "SELECT resolution_status FROM sync_conflicts WHERE id = ?1",
            [&c_a],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status_a, "pending", "Conflict status must remain pending");

    // --- Part B: AcceptRemote failure injection ---
    conn.execute("DROP TRIGGER abort_on_conflict_update_a", [])
        .unwrap();
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-inj-2', 'https://inj2.org', 'https://inj2.org', 'Orig Site 2', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();
    conn.execute(
        "INSERT INTO tags (id, name, created_at) VALUES ('tag-orig-id', 'orig-tag', ?1)",
        params![&now],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO website_tags (website_id, tag_id) VALUES ('w-inj-2', 'tag-orig-id')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'w-inj-2', 2, 'dev-local', 'hash-2', 0, ?1)",
        params![&now],
    ).unwrap();

    // Conflicting outbox row pre-resolution
    let orig_mut_b = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status, retry_count, created_at, updated_at)
        VALUES ('out-orig-b', ?1, 'website', 'w-inj-2', 'update', 1, '{"id":"w-inj-2","title":"Orig Site 2","url":"https://inj2.org","tags":["orig-tag"]}', 'conflict', 1, ?2, ?2)
        "#,
        params![&orig_mut_b, &now],
    ).unwrap();

    let c_b = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (?1, 'website', 'w-inj-2', 1, 2, 3, '{"id":"w-inj-2","title":"Orig Site 2","url":"https://inj2.org","tags":["orig-tag"]}', '{"id":"w-inj-2","title":"Remote Site 2","url":"https://remote2.org","tags":["remote-tag-1","remote-tag-2"]}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&c_b, &now],
    ).unwrap();

    conn.execute(
        &format!(
            r#"
            CREATE TRIGGER abort_on_conflict_update_b
            BEFORE UPDATE ON sync_conflicts
            WHEN NEW.id = '{}'
            BEGIN
                SELECT RAISE(ABORT, 'injected failure during AcceptRemote conflict update');
            END;
            "#,
            c_b
        ),
        [],
    )
    .unwrap();

    let err_b = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_b.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    );
    assert!(err_b.is_err(), "Must fail when trigger aborts");

    // Verify complete rollback for Part B
    // 1. Domain row restored
    let (title_b, url_b): (String, String) = conn
        .query_row(
            "SELECT title, raw_url FROM websites WHERE id = 'w-inj-2'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        title_b, "Orig Site 2",
        "Domain website title must roll back to pre-resolution value"
    );
    assert_eq!(
        url_b, "https://inj2.org",
        "Domain website URL must roll back to pre-resolution value"
    );

    // 2. Domain relationships restored
    let tag_count_b: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM website_tags WHERE website_id = 'w-inj-2'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        tag_count_b, 1,
        "Domain website tags relationship must roll back exactly to pre-resolution count (1)"
    );
    let tag_name_b: String = conn.query_row(
        "SELECT t.name FROM tags t JOIN website_tags wt ON t.id = wt.tag_id WHERE wt.website_id = 'w-inj-2'",
        [],
        |r| r.get(0),
    ).unwrap();
    assert_eq!(
        tag_name_b, "orig-tag",
        "Associated tag must roll back to original 'orig-tag'"
    );

    // 3. Entity sync state restored
    let (v_b, hash_b, is_del_b, dev_b): (i64, String, i64, String) = conn.query_row(
        "SELECT version, sync_hash, is_deleted, updated_by_device FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'w-inj-2'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(v_b, 2, "Sync state version must roll back to 2");
    assert_eq!(
        hash_b, "hash-2",
        "Sync state hash must roll back to pre-resolution hash"
    );
    assert_eq!(is_del_b, 0, "Sync state is_deleted must roll back to 0");
    assert_eq!(
        dev_b, "dev-local",
        "Sync state device must roll back to dev-local"
    );

    // 4. Sync outbox rows and statuses restored (original remains conflict, no new pending mutation exists)
    let outbox_rows: Vec<(String, String, i64)> = {
        let mut stmt = conn.prepare("SELECT mutation_id, status, base_version FROM sync_outbox WHERE entity_id = 'w-inj-2'").unwrap();
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert_eq!(
        outbox_rows.len(),
        1,
        "Must have exactly 1 outbox mutation after rollback"
    );
    assert_eq!(
        outbox_rows[0].0, orig_mut_b,
        "Outbox mutation ID must match original conflicting mutation"
    );
    assert_eq!(
        outbox_rows[0].1, "conflict",
        "Original outbox mutation must remain in status = 'conflict'"
    );
    assert_eq!(
        outbox_rows[0].2, 1,
        "Original outbox mutation base_version must remain 1"
    );

    // 5. Sync conflict record restored to pending and resolved_at NULL
    let (status_b, res_at_b): (String, Option<String>) = conn
        .query_row(
            "SELECT resolution_status, resolved_at FROM sync_conflicts WHERE id = ?1",
            [&c_b],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(status_b, "pending", "Conflict status must remain pending");
    assert!(res_at_b.is_none(), "Conflict resolved_at must remain NULL");

    // --- Part C: ManualMerge failure injection on outbox insert ---
    conn.execute("DROP TRIGGER abort_on_conflict_update_b", [])
        .unwrap();
    conn.execute(
        r#"
        INSERT INTO projects (id, title, slug, category, status, priority, created_at, updated_at)
        VALUES ('p-inj-3', 'Orig Proj 3', 'p-inj-3', 'software', 'current', 'low', ?1, ?1)
        "#,
        params![&now],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('project', 'p-inj-3', 2, 'dev-local', 'hash-3', 0, ?1)",
        params![&now],
    ).unwrap();
    let c_c = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (?1, 'project', 'p-inj-3', 1, 2, 3, '{"id":"p-inj-3","title":"Orig Proj 3","status":"current"}', '{"id":"p-inj-3","title":"Remote Proj 3","status":"current"}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&c_c, &now],
    ).unwrap();

    conn.execute(
        r#"
        CREATE TRIGGER abort_on_outbox_insert_c
        BEFORE INSERT ON sync_outbox
        BEGIN
            SELECT RAISE(ABORT, 'injected failure during ManualMerge outbox insert');
        END;
        "#,
        [],
    )
    .unwrap();

    let mut merge_fields = serde_json::Map::new();
    merge_fields.insert("title".to_string(), json!("Merged Title 3"));
    let err_c = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_c.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::ManualMerge {
                fields: merge_fields,
            },
        },
    );
    assert!(err_c.is_err(), "Must fail when outbox insertion aborts");

    // Verify complete rollback for Part C
    let title_c: String = conn
        .query_row("SELECT title FROM projects WHERE id = 'p-inj-3'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(title_c, "Orig Proj 3", "Domain project must roll back");
    let v_c: i64 = conn.query_row("SELECT version FROM entity_sync_state WHERE entity_type = 'project' AND entity_id = 'p-inj-3'", [], |r| r.get(0)).unwrap();
    assert_eq!(v_c, 2, "Sync state version must roll back");
    let out_c: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE entity_id = 'p-inj-3'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(out_c, 0, "Outbox mutation must roll back");
    let status_c: String = conn
        .query_row(
            "SELECT resolution_status FROM sync_conflicts WHERE id = ?1",
            [&c_c],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status_c, "pending", "Conflict status must remain pending");
}

#[test]
fn test_09_all_eight_entity_types_resolution_coverage() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    let entities = [
        (
            "website",
            "w-all",
            json!({"id":"w-all","title":"Merged Web","url":"https://merged.web","tags":["tag1"]}),
        ),
        (
            "idea",
            "i-all",
            json!({"id":"i-all","title":"Merged Idea","raw_input":"idea text","tags":["tag2"]}),
        ),
        (
            "project",
            "p-all",
            json!({"id":"p-all","title":"Merged Proj","slug":"p-all","category":"software","status":"current","priority":"high","tags":["tag3"]}),
        ),
        (
            "game",
            "g-all",
            json!({"id":"g-all","title":"Merged Game","status":"Playing","rating":9}),
        ),
        (
            "movie",
            "m-all",
            json!({"id":"m-all","title":"Merged Movie","status":"Watched","rating":8}),
        ),
        (
            "series",
            "s-all",
            json!({"id":"s-all","title":"Merged Series","status":"Watching"}),
        ),
        (
            "anime",
            "a-all",
            json!({"id":"a-all","title":"Merged Anime","status":"Plan to Watch"}),
        ),
        (
            "book",
            "b-all",
            json!({"id":"b-all","title":"Merged Book","authors":"Author All","status":"Read"}),
        ),
    ];

    for (et, id, payload) in &entities {
        let cid = format!("conf-{}", id);

        conn.execute(
            r#"
            INSERT INTO sync_conflicts (
                id, entity_type, entity_id, base_version, local_version, remote_version,
                local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
                resolution_status, created_at
            ) VALUES (?1, ?2, ?3, 1, 2, 2, ?4, ?4, '{}', 'dev-peer', 100, 'pending', ?5)
            "#,
            params![&cid, et, id, payload.to_string(), &now],
        )
        .unwrap();

        conn.execute(
            r#"
            INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
            VALUES (?1, ?2, 2, 'dev-local', 'hash', 0, ?3)
            "#,
            params![et, id, &now],
        ).unwrap();

        let res = resolve_conflict_in_tx(
            conn,
            ResolveConflictInput {
                conflict_id: cid.clone(),
                expected_local_version: 2,
                expected_remote_version: 2,
                strategy: ConflictResolutionStrategy::AcceptRemote,
            },
        )
        .unwrap();

        assert_eq!(res.resolution_status, "resolved_remote");
        assert_eq!(
            res.resolved_version, 3,
            "MAX(local_version=2, remote_version=2) + 1 must be 3"
        );
        assert!(
            !res.new_mutation_id.is_empty(),
            "AcceptRemote must create a resolution outbox mutation"
        );
    }
}

#[test]
fn test_10_offline_local_resolution_and_push_readiness() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // 1. Seed website with existing conflict and conflicting outbox mutation
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-off-1', 'https://offline.org', 'https://offline.org', 'Offline Site', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        r#"
        INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at)
        VALUES ('website', 'w-off-1', 2, 'dev-local', 'hash-v2', 0, ?1)
        "#,
        params![&now],
    ).unwrap();

    let old_mut_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status, retry_count, created_at, updated_at)
        VALUES ('out-old-1', ?1, 'website', 'w-off-1', 'update', 1, '{"id":"w-off-1","title":"Offline Site"}', 'conflict', 1, ?2, ?2)
        "#,
        params![&old_mut_id, &now],
    ).unwrap();

    let cid = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'w-off-1', 1, 2, 3,
            '{"id":"w-off-1","title":"Offline Site","url":"https://offline.org"}',
            '{"id":"w-off-1","title":"Remote Peer Site","url":"https://peer.org"}',
            '{"title":{"local":"Offline Site","remote":"Remote Peer Site"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&cid, &now],
    )
    .unwrap();

    // Before resolution, list_pending_for_push should be empty because of the pending conflict
    let pending_pre =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(
        pending_pre.len(),
        0,
        "Pending outbox must be blocked by active conflict"
    );

    // Resolve conflict offline via KeepLocal
    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_local");
    assert_eq!(res.resolved_version, 4);

    // After resolution, list_pending_for_push immediately surfaces the new mutation!
    let pending_post =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(
        pending_post.len(),
        1,
        "New resolution mutation must be immediately eligible for push"
    );
    assert_eq!(pending_post[0].mutation_id, res.new_mutation_id);
    assert_eq!(pending_post[0].base_version, 3);
}

#[test]
fn test_11_version_skew_local_greater_than_remote() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Scenario: local_version (3) > remote_version (2)
    // Server is at version 2 (remote_version).
    // Local is ahead at version 3.
    // Resolution must use base_version = 2 (matches server current_version),
    // and version = MAX(3, 2) + 1 = 4.
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-skew-1', 'https://skew.org', 'https://skew.org', 'Local v3 Title', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'w-skew-1', 3, 'dev-local', 'hash-v3', 0, ?1)",
        params![&now],
    ).unwrap();

    let c_skew = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'w-skew-1', 1, 3, 2,
            '{"id":"w-skew-1","title":"Local v3 Title","url":"https://skew.org"}',
            '{"id":"w-skew-1","title":"Remote v2 Title","url":"https://remote-v2.org"}',
            '{"title":{"local":"Local v3 Title","remote":"Remote v2 Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&c_skew, &now],
    )
    .unwrap();

    // Resolve via KeepLocal
    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_skew.clone(),
            expected_local_version: 3,
            expected_remote_version: 2,
            strategy: ConflictResolutionStrategy::KeepLocal,
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_local");
    assert_eq!(res.resolved_version, 4, "MAX(3, 2) + 1 must be 4");

    // 1. Assert persisted outbox mutation operation, base_version, status, payload, canonical hash
    let (op, base_v, status, payload): (String, i64, String, String) = conn.query_row(
        "SELECT operation, base_version, status, payload FROM sync_outbox WHERE mutation_id = ?1",
        [&res.new_mutation_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(op, "update", "Mutation operation must be update");
    assert_eq!(
        base_v, 2,
        "base_version must equal remote_version (2) to satisfy server optimistic lock"
    );
    assert_eq!(status, "pending", "Outbox mutation status must be pending");
    let expected_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&payload);

    // 2. Assert entity_sync_state has version = 4 and matching canonical sync_hash
    let (v_state, hash_state): (i64, String) = conn.query_row(
        "SELECT version, sync_hash FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'w-skew-1'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(
        v_state, 4,
        "entity_sync_state version must be MAX(3, 2) + 1 = 4"
    );
    assert_eq!(
        hash_state, expected_hash,
        "entity_sync_state sync_hash must match canonical payload hash"
    );

    // 3. Verify PushMutationDto prepared for server uses base_version = 2 and version = 4
    let pending_records =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(pending_records.len(), 1);
    let m = &pending_records[0];
    let dto_version: u64 = conn
        .query_row(
            "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![&m.entity_type, &m.entity_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v as u64)
        .unwrap_or(m.base_version + 1);

    let dto = PushMutationDto {
        mutation_id: m.mutation_id.clone(),
        entity_type: m.entity_type.clone(),
        entity_id: m.entity_id.clone(),
        operation: m.operation.clone(),
        base_version: m.base_version,
        version: dto_version,
        sync_hash: personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&m.payload),
        payload: serde_json::from_str(&m.payload).unwrap(),
    };
    assert_eq!(dto.base_version, 2, "DTO base_version must be 2");
    assert_eq!(dto.version, 4, "DTO target version must be 4");
}

#[test]
fn test_12_version_skew_remote_greater_than_local() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Scenario: local_version (2) < remote_version (3)
    // Server is at version 3 (remote_version).
    // Local is behind at version 2.
    // Resolution via ManualMerge must use base_version = 3 (matches server current_version),
    // and version = MAX(2, 3) + 1 = 4.
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-skew-2', 'https://skew2.org', 'https://skew2.org', 'Local v2 Title', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'w-skew-2', 2, 'dev-local', 'hash-v2', 0, ?1)",
        params![&now],
    ).unwrap();

    let c_skew = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'w-skew-2', 1, 2, 3,
            '{"id":"w-skew-2","title":"Local v2 Title","url":"https://skew2.org"}',
            '{"id":"w-skew-2","title":"Remote v3 Title","url":"https://remote-v3.org"}',
            '{"title":{"local":"Local v2 Title","remote":"Remote v3 Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&c_skew, &now],
    )
    .unwrap();

    // Resolve via ManualMerge
    let mut merge_fields = serde_json::Map::new();
    merge_fields.insert("title".to_string(), json!("Merged Title (v2+v3)"));

    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_skew.clone(),
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::ManualMerge {
                fields: merge_fields,
            },
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_merged");
    assert_eq!(res.resolved_version, 4, "MAX(2, 3) + 1 must be 4");

    // 1. Assert persisted outbox mutation operation, base_version, status, payload, canonical hash
    let (op, base_v, status, payload): (String, i64, String, String) = conn.query_row(
        "SELECT operation, base_version, status, payload FROM sync_outbox WHERE mutation_id = ?1",
        [&res.new_mutation_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(op, "update", "Mutation operation must be update");
    assert_eq!(
        base_v, 3,
        "base_version must equal remote_version (3) to satisfy server optimistic lock"
    );
    assert_eq!(status, "pending", "Outbox mutation status must be pending");
    let expected_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&payload);

    // 2. Assert entity_sync_state has version = 4 and matching canonical sync_hash
    let (v_state, hash_state): (i64, String) = conn.query_row(
        "SELECT version, sync_hash FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'w-skew-2'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(
        v_state, 4,
        "entity_sync_state version must be MAX(2, 3) + 1 = 4"
    );
    assert_eq!(
        hash_state, expected_hash,
        "entity_sync_state sync_hash must match canonical payload hash"
    );

    // 3. Verify PushMutationDto prepared for server uses base_version = 3 and version = 4
    let pending_records =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(pending_records.len(), 1);
    let m = &pending_records[0];
    let dto_version: u64 = conn
        .query_row(
            "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![&m.entity_type, &m.entity_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v as u64)
        .unwrap_or(m.base_version + 1);

    let dto = PushMutationDto {
        mutation_id: m.mutation_id.clone(),
        entity_type: m.entity_type.clone(),
        entity_id: m.entity_id.clone(),
        operation: m.operation.clone(),
        base_version: m.base_version,
        version: dto_version,
        sync_hash: personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&m.payload),
        payload: serde_json::from_str(&m.payload).unwrap(),
    };
    assert_eq!(dto.base_version, 3, "DTO base_version must be 3");
    assert_eq!(dto.version, 4, "DTO target version must be 4");
}

#[test]
fn test_11b_version_skew_local_greater_than_remote_accept_remote() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Scenario: local_version (5) > remote_version (3)
    // Server is at version 3 (remote_version).
    // Local is ahead at version 5.
    // Resolution via AcceptRemote:
    // - base_version = 3 (matches server current_version)
    // - version = MAX(5, 3) + 1 = 6
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-skew-11b', 'https://skew11b.org', 'https://skew11b.org', 'Local v5 Title', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'w-skew-11b', 5, 'dev-local', 'hash-v5', 0, ?1)",
        params![&now],
    ).unwrap();

    let orig_mut_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status, retry_count, created_at, updated_at)
        VALUES ('out-orig-11b', ?1, 'website', 'w-skew-11b', 'update', 4, '{"id":"w-skew-11b","title":"Local v5 Title","url":"https://skew11b.org"}', 'conflict', 1, ?2, ?2)
        "#,
        params![&orig_mut_id, &now],
    ).unwrap();

    let c_skew = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'w-skew-11b', 2, 5, 3,
            '{"id":"w-skew-11b","title":"Local v5 Title","url":"https://skew11b.org"}',
            '{"id":"w-skew-11b","title":"Remote v3 Title","url":"https://remote-v3.org"}',
            '{"title":{"local":"Local v5 Title","remote":"Remote v3 Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&c_skew, &now],
    )
    .unwrap();

    // Resolve via AcceptRemote
    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_skew.clone(),
            expected_local_version: 5,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_remote");
    assert_eq!(res.resolved_version, 6, "MAX(5, 3) + 1 must be 6");

    // 1. Assert original conflicting mutation is preserved in status = 'conflict'
    let orig_status: String = conn
        .query_row(
            "SELECT status FROM sync_outbox WHERE mutation_id = ?1",
            [&orig_mut_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        orig_status, "conflict",
        "Original outbox record must remain 'conflict' for audit and lineage"
    );

    // 2. Assert persisted new outbox mutation operation, base_version, status, payload, canonical hash
    let (op, base_v, status, payload): (String, i64, String, String) = conn.query_row(
        "SELECT operation, base_version, status, payload FROM sync_outbox WHERE mutation_id = ?1",
        [&res.new_mutation_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(op, "update", "Mutation operation must be update");
    assert_eq!(
        base_v, 3,
        "base_version must equal remote_version (3) to satisfy server optimistic lock"
    );
    assert_eq!(status, "pending", "Outbox mutation status must be pending");
    assert!(
        payload.contains("Remote v3 Title"),
        "Payload must be the remote snapshot"
    );
    let expected_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&payload);

    // 3. Assert entity_sync_state has version = 6 and matching canonical sync_hash
    let (v_state, hash_state): (i64, String) = conn.query_row(
        "SELECT version, sync_hash FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'w-skew-11b'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(
        v_state, 6,
        "entity_sync_state version must be MAX(5, 3) + 1 = 6"
    );
    assert_eq!(
        hash_state, expected_hash,
        "entity_sync_state sync_hash must match canonical payload hash"
    );

    // 4. Verify PushMutationDto prepared for server uses base_version = 3 and version = 6
    let pending_records =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(pending_records.len(), 1);
    let m = &pending_records[0];
    let dto_version: u64 = conn
        .query_row(
            "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![&m.entity_type, &m.entity_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v as u64)
        .unwrap_or(m.base_version + 1);

    let dto = PushMutationDto {
        mutation_id: m.mutation_id.clone(),
        entity_type: m.entity_type.clone(),
        entity_id: m.entity_id.clone(),
        operation: m.operation.clone(),
        base_version: m.base_version,
        version: dto_version,
        sync_hash: personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&m.payload),
        payload: serde_json::from_str(&m.payload).unwrap(),
    };
    assert_eq!(dto.base_version, 3, "DTO base_version must be 3");
    assert_eq!(
        dto.version, 6,
        "DTO target version must be 6 (optimistic lock satisfied: base=3, target=6 > base)"
    );
}

#[test]
fn test_12b_version_skew_remote_greater_than_local_accept_remote() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // Scenario: local_version (3) < remote_version (7)
    // Server is at version 7 (remote_version).
    // Local is behind at version 3.
    // Resolution via AcceptRemote:
    // - base_version = 7 (matches server current_version)
    // - version = MAX(3, 7) + 1 = 8
    conn.execute(
        r#"
        INSERT INTO websites (id, raw_url, normalized_url, title, is_favorite, is_archived, created_at, updated_at)
        VALUES ('w-skew-12b', 'https://skew12b.org', 'https://skew12b.org', 'Local v3 Title', 0, 0, ?1, ?1)
        "#,
        params![&now],
    ).unwrap();

    conn.execute(
        "INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'w-skew-12b', 3, 'dev-local', 'hash-v3', 0, ?1)",
        params![&now],
    ).unwrap();

    let orig_mut_id = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_outbox (id, mutation_id, entity_type, entity_id, operation, base_version, payload, status, retry_count, created_at, updated_at)
        VALUES ('out-orig-12b', ?1, 'website', 'w-skew-12b', 'update', 2, '{"id":"w-skew-12b","title":"Local v3 Title","url":"https://skew12b.org"}', 'conflict', 1, ?2, ?2)
        "#,
        params![&orig_mut_id, &now],
    ).unwrap();

    let c_skew = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (
            id, entity_type, entity_id, base_version, local_version, remote_version,
            local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp,
            resolution_status, created_at
        ) VALUES (
            ?1, 'website', 'w-skew-12b', 2, 3, 7,
            '{"id":"w-skew-12b","title":"Local v3 Title","url":"https://skew12b.org"}',
            '{"id":"w-skew-12b","title":"Remote v7 Title","url":"https://remote-v7.org"}',
            '{"title":{"local":"Local v3 Title","remote":"Remote v7 Title"}}',
            'dev-peer', 100, 'pending', ?2
        )
        "#,
        params![&c_skew, &now],
    )
    .unwrap();

    // Resolve via AcceptRemote
    let res = resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: c_skew.clone(),
            expected_local_version: 3,
            expected_remote_version: 7,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();

    assert_eq!(res.resolution_status, "resolved_remote");
    assert_eq!(res.resolved_version, 8, "MAX(3, 7) + 1 must be 8");

    // 1. Assert original conflicting mutation is preserved in status = 'conflict'
    let orig_status: String = conn
        .query_row(
            "SELECT status FROM sync_outbox WHERE mutation_id = ?1",
            [&orig_mut_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        orig_status, "conflict",
        "Original outbox record must remain 'conflict' for audit and lineage"
    );

    // 2. Assert persisted new outbox mutation operation, base_version, status, payload, canonical hash
    let (op, base_v, status, payload): (String, i64, String, String) = conn.query_row(
        "SELECT operation, base_version, status, payload FROM sync_outbox WHERE mutation_id = ?1",
        [&res.new_mutation_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).unwrap();
    assert_eq!(op, "update", "Mutation operation must be update");
    assert_eq!(
        base_v, 7,
        "base_version must equal remote_version (7) to satisfy server optimistic lock"
    );
    assert_eq!(status, "pending", "Outbox mutation status must be pending");
    assert!(
        payload.contains("Remote v7 Title"),
        "Payload must be the remote snapshot"
    );
    let expected_hash = personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&payload);

    // 3. Assert entity_sync_state has version = 8 and matching canonical sync_hash
    let (v_state, hash_state): (i64, String) = conn.query_row(
        "SELECT version, sync_hash FROM entity_sync_state WHERE entity_type = 'website' AND entity_id = 'w-skew-12b'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).unwrap();
    assert_eq!(
        v_state, 8,
        "entity_sync_state version must be MAX(3, 7) + 1 = 8"
    );
    assert_eq!(
        hash_state, expected_hash,
        "entity_sync_state sync_hash must match canonical payload hash"
    );

    // 4. Verify PushMutationDto prepared for server uses base_version = 7 and version = 8
    let pending_records =
        personal_desktop_hub_lib::db::sync_outbox::list_pending_for_push(conn, 10).unwrap();
    assert_eq!(pending_records.len(), 1);
    let m = &pending_records[0];
    let dto_version: u64 = conn
        .query_row(
            "SELECT version FROM entity_sync_state WHERE entity_type = ?1 AND entity_id = ?2",
            params![&m.entity_type, &m.entity_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v as u64)
        .unwrap_or(m.base_version + 1);

    let dto = PushMutationDto {
        mutation_id: m.mutation_id.clone(),
        entity_type: m.entity_type.clone(),
        entity_id: m.entity_id.clone(),
        operation: m.operation.clone(),
        base_version: m.base_version,
        version: dto_version,
        sync_hash: personal_desktop_hub_lib::db::sync_outbox::compute_sync_hash(&m.payload),
        payload: serde_json::from_str(&m.payload).unwrap(),
    };
    assert_eq!(dto.base_version, 7, "DTO base_version must be 7");
    assert_eq!(
        dto.version, 8,
        "DTO target version must be 8 (optimistic lock satisfied: base=7, target=8 > base)"
    );
}

#[test]
fn test_13_associated_rows_and_relationships_for_all_eight_entity_types() {
    let (_dir, mut db) = setup_test_db();
    let conn = db.connection_mut();
    let now = Utc::now().to_rfc3339();

    // 1. Website with associated tags
    let cid_w = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'website', 'rel-w-1', 1, 2, 3, '{"id":"rel-w-1","title":"Local W","url":"https://w.org","tags":["rust"]}', '{"id":"rel-w-1","title":"Remote W","url":"https://w.org","tags":["rust","tauri","desktop"]}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_w, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('website', 'rel-w-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_w,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let tag_count_w: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM website_tags WHERE website_id = 'rel-w-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        tag_count_w, 3,
        "Website must have 3 associated tags from remote payload"
    );

    // 2. Project with associated tags
    let cid_p = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'project', 'rel-p-1', 1, 2, 3, '{"id":"rel-p-1","title":"Local P","tags":["alpha"]}', '{"id":"rel-p-1","title":"Remote P","category":"software","status":"current","tags":["alpha","beta"]}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_p, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('project', 'rel-p-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_p,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let tag_count_p: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM project_tags WHERE project_id = 'rel-p-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        tag_count_p, 2,
        "Project must have 2 associated tags from remote payload"
    );

    // 3. Idea
    let cid_i = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'idea', 'rel-i-1', 1, 2, 3, '{"id":"rel-i-1","title":"Local I","raw_input":"r1"}', '{"id":"rel-i-1","title":"Remote I","raw_input":"r2","summary":"s2"}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_i, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('idea', 'rel-i-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_i,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let idea_summary: Option<String> = conn
        .query_row("SELECT summary FROM ideas WHERE id = 'rel-i-1'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(idea_summary.as_deref(), Some("s2"));

    // 4. Game
    let cid_g = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'game', 'rel-g-1', 1, 2, 3, '{"id":"rel-g-1","title":"Local G","status":"Backlog"}', '{"id":"rel-g-1","title":"Remote G","developer":"FromSoftware","status":"Playing","rating":10}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_g, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('game', 'rel-g-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_g,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let (dev_g, rating_g): (Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT developer, rating FROM games WHERE id = 'rel-g-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(dev_g.as_deref(), Some("FromSoftware"));
    assert_eq!(rating_g, Some(10));

    // 5. Movie
    let cid_m = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'movie', 'rel-m-1', 1, 2, 3, '{"id":"rel-m-1","title":"Local M"}', '{"id":"rel-m-1","title":"Remote M","director":"Christopher Nolan","release_year":2023,"rating":9}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_m, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('movie', 'rel-m-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_m,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let (dir_m, year_m): (Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT director, release_year FROM movies WHERE id = 'rel-m-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(dir_m.as_deref(), Some("Christopher Nolan"));
    assert_eq!(year_m, Some(2023));

    // 6. Series
    let cid_s = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'series', 'rel-s-1', 1, 2, 3, '{"id":"rel-s-1","title":"Local S"}', '{"id":"rel-s-1","title":"Remote S","network":"HBO","total_seasons":5,"status":"Completed"}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_s, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('series', 'rel-s-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_s,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let (net_s, seasons_s): (Option<String>, i64) = conn
        .query_row(
            "SELECT network, total_seasons FROM series WHERE id = 'rel-s-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(net_s.as_deref(), Some("HBO"));
    assert_eq!(seasons_s, 5);

    // 7. Anime
    let cid_a = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'anime', 'rel-a-1', 1, 2, 3, '{"id":"rel-a-1","title":"Local A"}', '{"id":"rel-a-1","title":"Remote A","studio":"MAPPA","episodes_total":24,"status":"Watching"}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_a, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('anime', 'rel-a-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_a,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let (studio_a, ep_a): (Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT studio, episodes_total FROM anime WHERE id = 'rel-a-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(studio_a.as_deref(), Some("MAPPA"));
    assert_eq!(ep_a, Some(24));

    // 8. Book (with authors)
    let cid_b = Uuid::new_v4().to_string();
    conn.execute(
        r#"
        INSERT INTO sync_conflicts (id, entity_type, entity_id, base_version, local_version, remote_version, local_payload, remote_payload, field_diff, remote_device_id, remote_timestamp, resolution_status, created_at)
        VALUES (?1, 'book', 'rel-b-1', 1, 2, 3, '{"id":"rel-b-1","title":"Local B","authors":"Old Author"}', '{"id":"rel-b-1","title":"Remote B","authors":"Robert C. Martin","publisher":"Prentice Hall","page_count":464,"status":"Read"}', '{}', 'dev-peer', 100, 'pending', ?2)
        "#,
        params![&cid_b, &now],
    ).unwrap();
    conn.execute("INSERT INTO entity_sync_state (entity_type, entity_id, version, updated_by_device, sync_hash, is_deleted, last_synced_at) VALUES ('book', 'rel-b-1', 2, 'dev-local', 'hash', 0, ?1)", params![&now]).unwrap();
    resolve_conflict_in_tx(
        conn,
        ResolveConflictInput {
            conflict_id: cid_b,
            expected_local_version: 2,
            expected_remote_version: 3,
            strategy: ConflictResolutionStrategy::AcceptRemote,
        },
    )
    .unwrap();
    let (auth_b, pub_b, pages_b): (String, Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT authors, publisher, page_count FROM books WHERE id = 'rel-b-1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(auth_b, "Robert C. Martin");
    assert_eq!(pub_b.as_deref(), Some("Prentice Hall"));
    assert_eq!(pages_b, Some(464));
}
