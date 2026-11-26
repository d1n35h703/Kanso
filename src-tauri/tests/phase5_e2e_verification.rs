use personal_desktop_hub_lib::db::ideas::{
    create_idea, get_idea, review_idea_analysis, update_idea, CreateIdeaInput, UpdateIdeaInput,
};
use personal_desktop_hub_lib::db::projects::{
    create_milestone, create_project, create_task, get_project_detail, list_tasks, toggle_task,
    CreateMilestoneInput, CreateProjectInput, CreateTaskInput,
};
use personal_desktop_hub_lib::db::repositories::{register_repository, RegisterRepositoryInput};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::ai::{OllamaService, OverlapEngine};
use personal_desktop_hub_lib::services::repo_scanner::LocalRepoScanner;
use std::fs;
use std::process::Command;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

/// Helper: initializes a sample git repository in a temp directory
fn init_sample_git_repo(temp_dir: &TempDir, name: &str) -> std::path::PathBuf {
    let repo_path = temp_dir.path().join(name);
    fs::create_dir_all(&repo_path).unwrap();

    // Initialize git
    let status = Command::new("git")
        .args(["init"])
        .current_dir(&repo_path)
        .status()
        .expect("git init must succeed");
    assert!(status.success());

    // Configure user for commits
    Command::new("git")
        .args(["config", "user.name", "Test User"])
        .current_dir(&repo_path)
        .status()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "test@example.com"])
        .current_dir(&repo_path)
        .status()
        .unwrap();

    // Add Cargo.toml manifest
    let cargo_toml = r#"[package]
name = "sample-service"
version = "0.1.0"
edition = "2021"

[dependencies]
tokio = "1.0"
axum = "0.7"
serde = "1.0"
"#;
    fs::write(repo_path.join("Cargo.toml"), cargo_toml).unwrap();

    // Add README.md
    fs::write(
        repo_path.join("README.md"),
        "# Sample Microservice\nHigh performance backend microservice built with Axum and Tokio.\n",
    )
    .unwrap();

    // Add a sensitive .env file that MUST be excluded
    fs::write(
        repo_path.join(".env"),
        "SECRET_DATABASE_PASSWORD=supersecret_do_not_leak\nAPI_KEY=sensitive_12345\n",
    )
    .unwrap();

    // Add src/main.rs
    fs::create_dir_all(repo_path.join("src")).unwrap();
    fs::write(
        repo_path.join("src/main.rs"),
        "fn main() { println!(\"Hello microservice\"); }\n",
    )
    .unwrap();

    // Commit files to git
    Command::new("git")
        .args(["add", "Cargo.toml", "README.md", "src/main.rs"])
        .current_dir(&repo_path)
        .status()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "Initial commit"])
        .current_dir(&repo_path)
        .status()
        .unwrap();

    repo_path
}

#[test]
fn test_phase5_workflow_1_repository_discovery_and_safe_scanning() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    let repo_dir = init_sample_git_repo(&temp, "sample-repo");

    // 1. Register repository
    let registered = register_repository(
        db.connection_mut(),
        RegisterRepositoryInput {
            name: "sample-repo".into(),
            repo_type: "local".into(),
            local_path: Some(repo_dir.to_string_lossy().to_string()),
            github_owner: None,
            github_repo: None,
            default_branch: Some("main".into()),
            project_id: None,
        },
    )
    .unwrap();

    assert_eq!(registered.name, "sample-repo");
    assert_eq!(registered.repo_type, "local");

    // 2. Scan repository using LocalRepoScanner
    let scan_output =
        LocalRepoScanner::scan(&registered.id, &registered.local_path.unwrap(), &[]).unwrap();

    // 3. Verify extracted metadata
    assert!(scan_output
        .detected_languages
        .iter()
        .any(|l| l.language == "Rust"));
    assert!(scan_output
        .detected_dependencies
        .iter()
        .any(|d| d.name == "axum"));
    assert!(scan_output
        .readme_summary
        .unwrap()
        .contains("backend microservice"));
    assert!(scan_output.commit_hash.is_some());

    // 4. Verify sensitive .env file was NOT parsed or included in findings
    for finding in &scan_output.findings {
        assert!(!finding.finding_type.contains("secret"));
        assert!(!finding.file_path.as_deref().unwrap_or("").contains(".env"));
    }

    // 5. Verify read-only guarantee: README and Cargo.toml content is intact
    let readme_content = fs::read_to_string(repo_dir.join("README.md")).unwrap();
    assert!(readme_content.contains("Sample Microservice"));
}

#[test]
fn test_phase5_workflow_2_idea_lifecycle_and_overlap_review() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    // 1. Create active project
    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Personal Desktop Hub".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            tech_stack: Some("Rust, Tauri, React, SQLite".into()),
            description: Some(
                "Offline-first desktop hub for media, catalog, and project intelligence".into(),
            ),
            ..Default::default()
        },
    )
    .unwrap();

    // 2. Capture an idea without explicit title (auto-derivation test)
    let idea = create_idea(
        db.connection(),
        CreateIdeaInput {
            title: None,
            raw_input:
                "Add an offline RSS news feed reader to the desktop hub using Rust and React."
                    .into(),
            summary: Some("Desktop news reader".into()),
            problem_statement: Some("Consolidating technical RSS feeds in hub".into()),
            target_audience: Some("Desktop users".into()),
        },
    )
    .unwrap();

    assert_eq!(idea.status, "captured");
    assert!(!idea.title.is_empty());

    // 3. Refine idea
    let refined = update_idea(
        db.connection(),
        UpdateIdeaInput {
            id: idea.id.clone(),
            title: Some("Desktop RSS Feed Reader".into()),
            status: Some("refining".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(refined.title, "Desktop RSS Feed Reader");
    assert_eq!(refined.status, "refining");

    // 4. Run overlap analysis (deterministic path)
    let ollama = OllamaService::new("http://127.0.0.1:54321", "none", 1024);
    let analysis_res = block_on(async {
        OverlapEngine::analyze_idea_overlap(&ollama, &refined, &[project.clone()], false).await
    })
    .unwrap();

    assert!(
        analysis_res.recommendation == "feature" || analysis_res.recommendation == "extend",
        "Expected architectural recommendation ('feature' or 'extend'), got: {}",
        analysis_res.recommendation
    );
    assert_eq!(
        analysis_res.primary_matched_project_id.as_deref(),
        Some(project.id.as_str())
    );

    // 5. Persist analysis in database
    let saved_analysis =
        personal_desktop_hub_lib::db::ideas::save_idea_analysis(db.connection_mut(), analysis_res)
            .unwrap();
    assert_eq!(saved_analysis.status, "pending");

    // Verify parent idea transitioned to 'analyzed'
    let reloaded_idea = get_idea(db.connection(), &idea.id).unwrap().unwrap();
    assert_eq!(reloaded_idea.status, "analyzed");

    // 6. Review decision: Accept recommendation
    let reviewed =
        review_idea_analysis(db.connection_mut(), &saved_analysis.id, "accepted").unwrap();
    assert_eq!(reviewed.status, "accepted");

    // 7. Review transition: Dismiss
    let dismissed =
        review_idea_analysis(db.connection_mut(), &saved_analysis.id, "dismissed").unwrap();
    assert_eq!(dismissed.status, "dismissed");
}

#[test]
fn test_phase5_workflow_3_project_intelligence_cross_comparison() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    // Create Project A (Desktop Hub: Rust, Tauri, React)
    let p_a = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Personal Desktop Hub".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            tech_stack: Some("Rust, Tauri, React, SQLite, Docker".into()),
            description: Some("Local dashboard catalog for personal media and projects".into()),
            problem_statement: Some("Managing personal notes and media offline".into()),
            goals: Some("Sub-100ms response times".into()),
            ..Default::default()
        },
    )
    .unwrap();

    // Create Project B (Crypto Tracker: Python, FastAPI, Docker)
    let p_b = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Crypto Tracker".into(),
            category: Some("software".into()),
            status: Some("future".into()),
            tech_stack: Some("Python, FastAPI, Docker, PostgreSQL".into()),
            description: Some("Real-time cryptocurrency portfolio alerts and webhooks".into()),
            problem_statement: Some(
                "High frequency price tracking across centralized exchanges".into(),
            ),
            goals: Some("Real-time arbitrage notification".into()),
            ..Default::default()
        },
    )
    .unwrap();

    // Perform pairwise comparison
    let comparison = OverlapEngine::compare_projects(&p_a, &p_b);

    // Verify shared tech is detected (Docker)
    assert!(comparison
        .shared_technologies
        .contains(&"docker".to_string()));

    // Verify that shared tech alone is NOT treated as proof of duplicate functionality
    // Recommendation should be 'independent' because problem domains and architectures are orthogonal
    assert_eq!(comparison.recommendation, "independent");
    assert!(comparison.reasoning.contains("independent projects"));
}

#[test]
fn test_phase5_workflow_4_project_management_tasks_and_progress_recalculation() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    // 1. Create Project
    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Task Management Test Project".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(project.progress_percentage, 0.0);

    // 2. Create Milestone
    let milestone = create_milestone(
        db.connection(),
        CreateMilestoneInput {
            project_id: project.id.clone(),
            title: "Milestone 1".into(),
            description: Some("First milestone".into()),
            target_date: None,
            ..Default::default()
        },
    )
    .unwrap();

    // 3. Create 2 tasks
    let task1 = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: Some(milestone.id.clone()),
            title: "Task 1".into(),
            description: None,
            priority: None,
            due_date: None,
            notes: None,
            ..Default::default()
        },
    )
    .unwrap();

    let _task2 = create_task(
        db.connection(),
        CreateTaskInput {
            project_id: project.id.clone(),
            milestone_id: Some(milestone.id),
            title: "Task 2".into(),
            description: None,
            priority: None,
            due_date: None,
            notes: None,
            ..Default::default()
        },
    )
    .unwrap();

    // 4. Toggle Task 1 to done
    let updated_task1 = toggle_task(db.connection(), &task1.id, true).unwrap();
    assert_eq!(updated_task1.status, "done");

    // 5. Verify SQLite trigger auto-recalculated project progress percentage to 50.0%
    let detail = get_project_detail(db.connection(), &project.id)
        .unwrap()
        .unwrap();
    assert_eq!(detail.project.progress_percentage, 50.0);

    // 6. Verify task list reflects updated state
    let tasks = list_tasks(db.connection(), &project.id).unwrap();
    assert_eq!(tasks.len(), 2);
    let done_count = tasks.iter().filter(|t| t.status == "done").count();
    assert_eq!(done_count, 1);
}

#[test]
fn test_phase5_workflow_5_ai_fallback_and_provenance_invariants() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "CLI Tool".into(),
            category: Some("tool".into()),
            status: Some("current".into()),
            tech_stack: Some("Rust, clap".into()),
            description: Some("Command line utility".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let idea = create_idea(
        db.connection(),
        CreateIdeaInput {
            title: Some("CLI Parser Extension".into()),
            raw_input: "Add JSON output format to CLI tool using Rust and serde.".into(),
            ..Default::default()
        },
    )
    .unwrap();

    // Provide an unreachable Ollama endpoint to simulate Ollama being offline
    let offline_ollama = OllamaService::new("http://127.0.0.1:59999", "none", 1024);

    let analysis = block_on(async {
        // allow_ai: true but service is unreachable
        OverlapEngine::analyze_idea_overlap(&offline_ollama, &idea, &[project], true).await
    })
    .unwrap();

    // Verify graceful fallback to deterministic engine
    assert_eq!(analysis.provider_used, "deterministic");
    assert!(analysis.deterministic_score > 0.0);
    assert!(analysis.semantic_score.is_none());
    assert!(!analysis.reasoning.is_empty());
}
