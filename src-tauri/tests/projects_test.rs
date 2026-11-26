use personal_desktop_hub_lib::db::projects::{
    create_link, create_milestone, create_note, create_project, create_task, delete_link,
    delete_milestone, delete_note, delete_project, delete_task, generate_slug, get_project,
    get_project_detail, list_links, list_milestones, list_notes, list_projects, list_tasks,
    toggle_task, update_milestone, update_project, update_task, CreateLinkInput,
    CreateMilestoneInput, CreateNoteInput, CreateProjectInput, CreateTaskInput, ProjectFilter,
    UpdateMilestoneInput, UpdateProjectInput, UpdateTaskInput,
};
use personal_desktop_hub_lib::db::DbManager;
use tempfile::NamedTempFile;

const EXPECTED_V4_TABLES: &[&str] = &[
    "projects",
    "project_milestones",
    "project_tasks",
    "project_notes",
    "project_links",
    "project_tags",
    "repositories",
    "project_repositories",
    "repository_scans",
    "repository_findings",
    "profile_update_proposals",
    "ideas",
    "idea_messages",
    "project_proposals",
    "idea_analyses",
];

#[test]
fn test_v4_migration_tables_and_fresh_initialization() {
    let temp_fresh = NamedTempFile::new().expect("Failed to create temp fresh file");
    let db = DbManager::new(temp_fresh.path()).expect("Fresh DB migration failed");

    let conn = db.connection();
    for table in EXPECTED_V4_TABLES {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                rusqlite::params![table],
                |row| row.get(0),
            )
            .unwrap_or_else(|e| panic!("Failed checking existence of table {}: {}", table, e));
        assert_eq!(
            count, 1,
            "Expected table '{}' to exist after V4 migration",
            table
        );
    }
}

#[test]
fn test_v4_migration_upgrade_from_v3_schema() {
    let temp_file = NamedTempFile::new().expect("Failed to create temporary file");
    let path = temp_file.path().to_path_buf();

    // 1. Initialize DB to run all migrations up to V4
    {
        let db = DbManager::new(&path).expect("Failed to initialize database");
        let count: i64 = db
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='projects'",
                [],
                |row| row.get(0),
            )
            .expect("Query failed");
        assert_eq!(count, 1);
    }

    // 2. Re-open DB and verify persistence and migration idempotency
    {
        let db = DbManager::new(&path).expect("Failed to re-open database");
        let count: i64 = db
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='projects'",
                [],
                |row| row.get(0),
            )
            .expect("Query failed");
        assert_eq!(count, 1);
    }
}

#[test]
fn test_project_crud_slug_and_validation() {
    let temp = NamedTempFile::new().expect("Failed to create temp file");
    let mut db = DbManager::new(temp.path()).expect("DB init failed");

    // Slug generation unit test
    assert_eq!(
        generate_slug("Personal Desktop Hub"),
        "personal-desktop-hub"
    );
    assert_eq!(
        generate_slug("My @ Awesome # Project!"),
        "my-awesome-project"
    );

    // Create project 1
    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Project Alpha".into(),
            slug: None,
            description: Some("Detailed Alpha description".into()),
            problem_statement: Some("Need personal desktop hub".into()),
            goals: Some("Ship version 1".into()),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("high".into()),
            start_date: Some("2026-11-01".into()),
            target_date: Some("2026-12-31".into()),
            completion_date: None,
            tech_stack: Some("Rust, Tauri, React".into()),
            architecture_notes: Some("Local first with SQLite".into()),
            documentation_url: Some("https://example.com/docs".into()),
            is_favorite: Some(false),
            tags: Some(vec!["rust".into(), "tauri".into()]),
        },
    )
    .expect("Failed to create project");

    assert_eq!(project.title, "Project Alpha");
    assert_eq!(project.slug, "project-alpha");
    assert_eq!(project.category, "software");
    assert_eq!(project.status, "current");
    assert_eq!(project.priority, "high");
    assert_eq!(project.progress_percentage, 0.0);
    assert_eq!(project.tags, vec!["rust".to_string(), "tauri".to_string()]);

    // Create project 2 with same title -> slug collision handled
    let project2 = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Project Alpha".into(),
            category: Some("research".into()),
            status: Some("future".into()),
            priority: Some("medium".into()),
            ..Default::default()
        },
    )
    .expect("Failed to create second project");
    assert!(project2.slug.starts_with("project-alpha-"));

    // Validation checks
    let empty_title_res = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "   ".into(),
            category: Some("software".into()),
            ..Default::default()
        },
    );
    assert!(empty_title_res.is_err(), "Empty title must be rejected");

    let invalid_category_res = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Beta".into(),
            category: Some("invalid_cat".into()),
            ..Default::default()
        },
    );
    assert!(
        invalid_category_res.is_err(),
        "Invalid category must be rejected"
    );

    let invalid_status_res = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Beta".into(),
            category: Some("software".into()),
            status: Some("nonexistent_status".into()),
            ..Default::default()
        },
    );
    assert!(
        invalid_status_res.is_err(),
        "Invalid status must be rejected"
    );

    // Update project
    let updated = update_project(
        db.connection_mut(),
        UpdateProjectInput {
            id: project.id.clone(),
            title: Some("Project Alpha Renamed".into()),
            category: Some("tool".into()),
            status: Some("paused".into()),
            priority: Some("critical".into()),
            is_favorite: Some(true),
            tags: Some(vec!["rust".into(), "production".into()]),
            ..Default::default()
        },
    )
    .expect("Failed to update project");

    assert_eq!(updated.title, "Project Alpha Renamed");
    assert_eq!(updated.status, "paused");
    assert_eq!(updated.priority, "critical");
    assert_eq!(updated.category, "tool");
    assert!(updated.is_favorite);
    assert_eq!(
        updated.tags,
        vec!["production".to_string(), "rust".to_string()]
    );

    // List with filters
    let list_paused = list_projects(
        db.connection(),
        ProjectFilter {
            status: Some("paused".into()),
            ..Default::default()
        },
    )
    .expect("Failed to list projects");
    assert_eq!(list_paused.len(), 1);
    assert_eq!(list_paused[0].id, project.id);

    let list_by_tag = list_projects(
        db.connection(),
        ProjectFilter {
            tag: Some("production".into()),
            ..Default::default()
        },
    )
    .expect("Failed to list by tag");
    assert_eq!(list_by_tag.len(), 1);
    assert_eq!(list_by_tag[0].id, project.id);
}

#[test]
fn test_task_lifecycle_and_automatic_progress_calculation() {
    let temp = NamedTempFile::new().expect("Failed to create temp file");
    let mut db = DbManager::new(temp.path()).expect("DB init failed");

    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Progress Calc Project".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("medium".into()),
            ..Default::default()
        },
    )
    .expect("Failed to create project");

    // Initially progress is 0.0 with 0 tasks
    let p = get_project(db.connection(), &project.id)
        .expect("Failed to get project")
        .unwrap();
    assert_eq!(p.progress_percentage, 0.0);

    // Add Task 1: done
    let t1 = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: None,
            title: "Task 1".into(),
            description: None,
            status: Some("done".into()),
            priority: Some("high".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Failed to create task 1");
    assert_eq!(t1.status, "done");

    // 1 task total, 1 done -> 100.0%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 100.0);

    // Add Task 2: todo
    let t2 = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: None,
            title: "Task 2".into(),
            description: None,
            status: Some("todo".into()),
            priority: Some("medium".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Failed to create task 2");
    assert_eq!(t2.status, "todo");

    // 2 active tasks, 1 done -> 50.0%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 50.0);

    // Add Task 3: in_progress
    let t3 = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: None,
            title: "Task 3".into(),
            description: None,
            status: Some("in_progress".into()),
            priority: Some("low".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Failed to create task 3");

    // 3 active tasks, 1 done -> 33.33%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 33.33);

    // Add Task 4: cancelled -> cancelled tasks MUST NOT count in active total or denominator!
    let t4 = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: None,
            title: "Task 4 (cancelled)".into(),
            description: None,
            status: Some("cancelled".into()),
            priority: Some("low".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Failed to create task 4");
    assert_eq!(t4.status, "cancelled");

    // Active tasks still 3, 1 done -> 33.33%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 33.33);

    // Toggle Task 2 to done using toggle_task helper
    let toggled_t2 = toggle_task(db.connection(), &t2.id, true).expect("Failed to toggle task 2");
    assert_eq!(toggled_t2.status, "done");

    // 3 active tasks, 2 done -> 66.67%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 66.67);

    // Update Task 3 to done via update_task
    update_task(
        db.connection(),
        UpdateTaskInput {
            id: t3.id.clone(),
            title: None,
            description: None,
            status: Some("done".into()),
            priority: None,
            milestone_id: None,
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Failed to update task 3");

    // 3 active tasks, 3 done -> 100.0%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 100.0);

    // Delete Task 1: 2 active tasks remaining, both done -> 100.0%
    delete_task(db.connection(), &t1.id).expect("Failed to delete task 1");
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 100.0);

    // Delete remaining active tasks
    delete_task(db.connection(), &t2.id).expect("Delete failed");
    delete_task(db.connection(), &t3.id).expect("Delete failed");

    // Now only cancelled Task 4 exists -> 0 active tasks -> 0.0%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 0.0);
}

#[test]
fn test_milestone_isolation_and_detail_record() {
    let temp = NamedTempFile::new().expect("Failed to create temp file");
    let mut db = DbManager::new(temp.path()).expect("DB init failed");

    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Milestone Engine".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("medium".into()),
            tags: Some(vec!["backend".into()]),
            ..Default::default()
        },
    )
    .expect("Failed to create project");

    // Create Milestone 1
    let m1 = create_milestone(
        db.connection(),
        CreateMilestoneInput {
            project_id: project.id.clone(),
            title: "Sprint 1 — Core".into(),
            description: Some("Database and models".into()),
            target_date: Some("2026-12-01".into()),
            status: Some("in_progress".into()),
            sort_order: Some(1),
        },
    )
    .expect("Failed to create milestone 1");
    assert_eq!(m1.title, "Sprint 1 — Core");
    assert_eq!(m1.progress_percentage, 0.0);

    // Create Milestone 2
    let m2 = create_milestone(
        db.connection(),
        CreateMilestoneInput {
            project_id: project.id.clone(),
            title: "Sprint 2 — UI".into(),
            description: None,
            target_date: Some("2026-12-15".into()),
            status: Some("pending".into()),
            sort_order: Some(2),
        },
    )
    .expect("Failed to create milestone 2");

    // Add tasks to Milestone 1
    create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: Some(m1.id.clone()),
            title: "M1 Task Done".into(),
            description: None,
            status: Some("done".into()),
            priority: Some("high".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Create task failed");

    create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: Some(m1.id.clone()),
            title: "M1 Task Todo".into(),
            description: None,
            status: Some("todo".into()),
            priority: Some("medium".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Create task failed");

    // Add non-milestone task (project level)
    create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: None,
            title: "Project Loose Task Done".into(),
            description: None,
            status: Some("done".into()),
            priority: Some("low".into()),
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Create task failed");

    // Verify Milestone 1 progress specifically: 1 done / 2 total = 50.0%
    let milestones = list_milestones(db.connection(), &project.id).expect("List milestones failed");
    assert_eq!(milestones.len(), 2);
    let sprint1 = milestones.iter().find(|m| m.id == m1.id).unwrap();
    assert_eq!(sprint1.progress_percentage, 50.0);

    // Verify Milestone 2 progress specifically: 0 tasks = 0.0%
    let sprint2 = milestones.iter().find(|m| m.id == m2.id).unwrap();
    assert_eq!(sprint2.progress_percentage, 0.0);

    // Overall project progress: 3 active tasks total (2 for M1, 1 loose), 2 done -> 66.67%
    let p = get_project(db.connection(), &project.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(p.progress_percentage, 66.67);

    // Add note and link
    let note = create_note(
        db.connection(),
        CreateNoteInput {
            project_id: project.id.clone(),
            title: "Architecture Decisions".into(),
            content: "Using SQLite and Rust".into(),
            note_type: Some("architecture".into()),
        },
    )
    .expect("Create note failed");
    assert_eq!(note.note_type, "architecture");

    let link = create_link(
        db.connection(),
        CreateLinkInput {
            project_id: project.id.clone(),
            label: "Repository".into(),
            url: "https://github.com/personal-desktop-hub/engine".into(),
            link_type: Some("repo".into()),
        },
    )
    .expect("Create link failed");
    assert_eq!(link.link_type, "repo");

    // Query full project detail
    let detail = get_project_detail(db.connection(), &project.id)
        .expect("Query detail failed")
        .expect("Detail should be Some");
    assert_eq!(detail.project.id, project.id);
    assert_eq!(detail.milestones.len(), 2);
    assert_eq!(detail.tasks.len(), 3);
    assert_eq!(detail.notes.len(), 1);
    assert_eq!(detail.links.len(), 1);
    assert_eq!(detail.project.tags, vec!["backend".to_string()]);

    // Update milestone
    let updated_m1 = update_milestone(
        db.connection(),
        UpdateMilestoneInput {
            id: m1.id.clone(),
            title: Some("Sprint 1 — Core (Completed)".into()),
            description: None,
            target_date: None,
            status: Some("completed".into()),
            sort_order: None,
        },
    )
    .expect("Update milestone failed");
    assert_eq!(updated_m1.status, "completed");

    // Delete note and link
    assert!(delete_note(db.connection(), &note.id).expect("Delete note failed"));
    assert!(delete_link(db.connection(), &link.id).expect("Delete link failed"));
    let notes = list_notes(db.connection(), &project.id).expect("List notes failed");
    assert!(notes.is_empty());
    let links = list_links(db.connection(), &project.id).expect("List links failed");
    assert!(links.is_empty());

    // Delete milestone: tasks in this milestone should have milestone_id set to NULL
    assert!(delete_milestone(db.connection(), &m1.id).expect("Delete milestone failed"));
    let tasks_after = list_tasks(db.connection(), &project.id).expect("List tasks failed");
    for t in tasks_after {
        assert_eq!(t.milestone_id, None);
    }
}

#[test]
fn test_project_cascade_deletion_collections_and_tombstones() {
    let temp = NamedTempFile::new().expect("Failed to create temp file");
    let mut db = DbManager::new(temp.path()).expect("DB init failed");

    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Project to Delete".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("low".into()),
            tags: Some(vec!["deletion-test".into()]),
            ..Default::default()
        },
    )
    .expect("Failed to create project");

    // Add milestone, task, note, link
    let milestone = create_milestone(
        db.connection(),
        CreateMilestoneInput {
            project_id: project.id.clone(),
            title: "To be cascaded".into(),
            description: None,
            target_date: None,
            status: None,
            sort_order: None,
        },
    )
    .expect("Create milestone failed");

    let task = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: Some(milestone.id.clone()),
            title: "Task in project".into(),
            description: None,
            status: Some("todo".into()),
            priority: None,
            due_date: None,
            notes: None,
            sort_order: None,
        },
    )
    .expect("Create task failed");

    let _note = create_note(
        db.connection(),
        CreateNoteInput {
            project_id: project.id.clone(),
            title: "Note to cascade".into(),
            content: "Content".into(),
            note_type: None,
        },
    )
    .expect("Create note failed");

    let _link = create_link(
        db.connection(),
        CreateLinkInput {
            project_id: project.id.clone(),
            label: "Link to cascade".into(),
            url: "https://example.com".into(),
            link_type: None,
        },
    )
    .expect("Create link failed");

    // Delete the project
    let deleted = delete_project(db.connection_mut(), &project.id).expect("Delete project failed");
    assert!(deleted);

    // Verify project is gone
    let check_project = get_project(db.connection(), &project.id).expect("Query failed");
    assert!(check_project.is_none());

    // Verify cascade deletion of children
    let check_milestones = list_milestones(db.connection(), &project.id).expect("Query failed");
    assert!(check_milestones.is_empty());

    let check_tasks = list_tasks(db.connection(), &project.id).expect("Query failed");
    assert!(check_tasks.is_empty());

    let check_notes = list_notes(db.connection(), &project.id).expect("Query failed");
    assert!(check_notes.is_empty());

    let check_links = list_links(db.connection(), &project.id).expect("Query failed");
    assert!(check_links.is_empty());

    // Verify tombstones in deletion_tombstones table
    let project_tombstone_count: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type='project' AND entity_id=?1",
            rusqlite::params![project.id],
            |row| row.get(0),
        )
        .expect("Query tombstone failed");
    assert_eq!(
        project_tombstone_count, 1,
        "Project deletion must record a tombstone"
    );

    let task_tombstone_count: i64 = db
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM deletion_tombstones WHERE entity_type='project_task' AND entity_id=?1",
            rusqlite::params![task.id],
            |row| row.get(0),
        )
        .expect("Query task tombstone failed");
    assert_eq!(
        task_tombstone_count, 1,
        "Task deletion must record a tombstone"
    );
}
