use personal_desktop_hub_lib::db::ideas::{
    create_idea, delete_idea, get_idea, get_latest_idea_analysis, list_idea_analyses, list_ideas,
    review_idea_analysis, update_idea, CreateIdeaInput, UpdateIdeaInput,
};
use personal_desktop_hub_lib::db::projects::{create_project, CreateProjectInput, ProjectRecord};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::ai::{OllamaService, OverlapEngine};
use tauri::async_runtime::block_on;
use tempfile::TempDir;

fn create_sample_projects(db: &mut DbManager) -> Vec<ProjectRecord> {
    let p1 = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Personal Desktop Hub".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("high".into()),
            tech_stack: Some("Rust, Tauri, React, SQLite, TypeScript".into()),
            description: Some("Local-first personal desktop dashboard for managing personal catalog, media, and project intelligence.".into()),
            problem_statement: Some("Consolidating personal media, websites, and technical repositories in an offline-capable desktop application.".into()),
            goals: Some("Fast, private, local catalog with zero cloud dependency.".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let p2 = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Crypto Investment Tracker".into(),
            category: Some("software".into()),
            status: Some("future".into()),
            priority: Some("medium".into()),
            tech_stack: Some("Python, FastAPI, Postgres, Docker".into()),
            description: Some("Automated cryptocurrency and stock portfolio tracking dashboard with live pricing feeds.".into()),
            problem_statement: Some("Tracking real-time asset prices across multiple exchanges and computing capital gains.".into()),
            goals: Some("Automated portfolio rebalancing alerts.".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let p3 = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Rust CLI File Utility".into(),
            category: Some("tool".into()),
            status: Some("completed".into()),
            priority: Some("low".into()),
            tech_stack: Some("Rust, clap, tokio".into()),
            description: Some("High-performance command-line utility for batch file renaming and checksum verification.".into()),
            problem_statement: Some("Batch hashing gigabytes of media assets quickly on Linux.".into()),
            goals: Some("Sub-second hashing of local directories.".into()),
            ..Default::default()
        },
    )
    .unwrap();

    vec![p1, p2, p3]
}

#[test]
fn test_ideas_crud_lifecycle_and_status() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let db = DbManager::new(&db_path).unwrap();

    // 1. Create Idea with auto-generated title
    let idea = create_idea(
        db.connection(),
        CreateIdeaInput {
            title: None,
            raw_input: "I want to build a personal finance dashboard for tracking expenses and bank transactions.".into(),
            summary: Some("Personal expense and finance manager".into()),
            problem_statement: Some("Tracking personal money flow offline".into()),
            target_audience: Some("Self".into()),
        },
    )
    .unwrap();

    assert_eq!(idea.status, "captured");
    assert!(!idea.title.is_empty());
    assert!(idea.title.contains("personal finance dashboard"));

    // 2. Get Idea
    let fetched = get_idea(db.connection(), &idea.id).unwrap().unwrap();
    assert_eq!(fetched.id, idea.id);
    assert_eq!(fetched.raw_input, idea.raw_input);

    // 3. Update Idea
    let updated = update_idea(
        db.connection(),
        UpdateIdeaInput {
            id: idea.id.clone(),
            title: Some("Personal Finance Manager".into()),
            status: Some("refining".into()),
            is_favorite: Some(true),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(updated.title, "Personal Finance Manager");
    assert_eq!(updated.status, "refining");
    assert!(updated.is_favorite);

    // 4. List Ideas
    let list = list_ideas(db.connection()).unwrap();
    assert_eq!(list.len(), 1);

    // 5. Delete Idea
    let deleted = delete_idea(db.connection(), &idea.id).unwrap();
    assert!(deleted);

    let after_delete = get_idea(db.connection(), &idea.id).unwrap();
    assert!(after_delete.is_none());
}

#[test]
fn test_deterministic_tokenization_and_jaccard_similarity() {
    let text1 = "A local-first personal dashboard application built with Rust and React";
    let text2 = "Personal desktop application using Rust, Tauri, and React UI";

    let tokens1 = OverlapEngine::tokenize(text1);
    let tokens2 = OverlapEngine::tokenize(text2);

    // Verify stop words were removed
    assert!(!tokens1.contains("a"));
    assert!(!tokens1.contains("with"));
    assert!(!tokens1.contains("and"));

    // Verify content tokens exist
    assert!(tokens1.contains("local-first"));
    assert!(tokens1.contains("personal"));
    assert!(tokens1.contains("dashboard"));

    // Verify Jaccard similarity is positive and bounded
    let sim = OverlapEngine::jaccard_similarity(&tokens1, &tokens2);
    assert!(
        sim > 0.20 && sim < 1.0,
        "Shared keywords must yield positive similarity: {}",
        sim
    );

    // Identical sets
    assert_eq!(OverlapEngine::jaccard_similarity(&tokens1, &tokens1), 1.0);

    // Completely disjoint sets
    let disjoint = OverlapEngine::tokenize("Completely unrelated culinary recipe book with pasta");
    assert_eq!(OverlapEngine::jaccard_similarity(&tokens1, &disjoint), 0.0);
}

#[test]
fn test_overlap_engine_deterministic_recommendations() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    let projects = create_sample_projects(&mut db);
    let ollama = OllamaService::new("http://127.0.0.1:54321", "none", 1024); // offline service forces deterministic fallback

    block_on(async {
        // 1. Test "need_info" for very brief input
        let brief_idea = create_idea(
            db.connection(),
            CreateIdeaInput {
                title: Some("Tiny".into()),
                raw_input: "cool app".into(),
                ..Default::default()
            },
        )
        .unwrap();

        let analysis_brief =
            OverlapEngine::analyze_idea_overlap(&ollama, &brief_idea, &projects, false)
                .await
                .unwrap();
        assert_eq!(analysis_brief.recommendation, "need_info");

        // 2. Test "feature" for strong overlap with active "Personal Desktop Hub"
        let feature_idea = create_idea(
            db.connection(),
            CreateIdeaInput {
                title: Some("Desktop Hub RSS Feed Reader".into()),
                raw_input: "Add an offline RSS news feed reader to my personal desktop hub using Rust, Tauri, and React with SQLite storage.".into(),
                summary: Some("RSS reader for desktop hub".into()),
                problem_statement: Some("Reading articles offline in the desktop catalog".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let analysis_feature =
            OverlapEngine::analyze_idea_overlap(&ollama, &feature_idea, &projects, false)
                .await
                .unwrap();
        assert_eq!(analysis_feature.recommendation, "feature");
        assert_eq!(
            analysis_feature.primary_matched_project_id.as_deref(),
            Some(projects[0].id.as_str())
        );
        assert!(analysis_feature.deterministic_score >= 0.50);

        // 3. Test "merge" for overlap with future "Crypto Investment Tracker"
        let merge_idea = create_idea(
            db.connection(),
            CreateIdeaInput {
                title: Some("Crypto Price Alert Bot".into()),
                raw_input: "A cryptocurrency and stock portfolio tracking system with automated pricing feeds built with Python, FastAPI, and Docker.".into(),
                summary: Some("Crypto tracking bot".into()),
                problem_statement: Some("Tracking real-time asset prices across multiple exchanges".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let analysis_merge =
            OverlapEngine::analyze_idea_overlap(&ollama, &merge_idea, &projects, false)
                .await
                .unwrap();
        assert_eq!(analysis_merge.recommendation, "merge");
        assert_eq!(
            analysis_merge.primary_matched_project_id.as_deref(),
            Some(projects[1].id.as_str())
        );

        // 4. Test "standalone" for orthogonal concept
        let standalone_idea = create_idea(
            db.connection(),
            CreateIdeaInput {
                title: Some("Gardening Plant Water Scheduler".into()),
                raw_input: "An automated IoT microcontroller sensor firmware written in C for monitoring soil moisture and plant watering schedules.".into(),
                summary: Some("Plant watering IoT system".into()),
                problem_statement: Some("Automatic soil watering for balcony greenhouse".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let analysis_standalone =
            OverlapEngine::analyze_idea_overlap(&ollama, &standalone_idea, &projects, false)
                .await
                .unwrap();
        assert_eq!(analysis_standalone.recommendation, "standalone");
        assert!(analysis_standalone.primary_matched_project_id.is_none());
    });
}

#[test]
fn test_analysis_persistence_and_review_workflow() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    let projects = create_sample_projects(&mut db);
    let ollama = OllamaService::new("http://127.0.0.1:54321", "none", 1024);

    let idea = create_idea(
        db.connection(),
        CreateIdeaInput {
            title: Some("Personal Desktop Hub Plugins".into()),
            raw_input: "Add a plugin system to Personal Desktop Hub allowing dynamic extensions using Rust and React.".into(),
            ..Default::default()
        },
    )
    .unwrap();

    block_on(async {
        // Run analysis (deterministic path)
        let analysis_input = OverlapEngine::analyze_idea_overlap(&ollama, &idea, &projects, false)
            .await
            .unwrap();

        // Save analysis to DB
        let saved = personal_desktop_hub_lib::db::ideas::save_idea_analysis(
            db.connection_mut(),
            analysis_input,
        )
        .unwrap();

        assert_eq!(saved.status, "pending");

        // Verify idea status transitioned to 'analyzed'
        let refreshed_idea = get_idea(db.connection(), &idea.id).unwrap().unwrap();
        assert_eq!(refreshed_idea.status, "analyzed");

        // Fetch latest analysis
        let latest = get_latest_idea_analysis(db.connection(), &idea.id)
            .unwrap()
            .unwrap();
        assert_eq!(latest.id, saved.id);

        // Review analysis: accept recommendation
        let reviewed = review_idea_analysis(db.connection_mut(), &saved.id, "accepted").unwrap();
        assert_eq!(reviewed.status, "accepted");

        // List analyses
        let all_analyses = list_idea_analyses(db.connection(), &idea.id).unwrap();
        assert_eq!(all_analyses.len(), 1);
    });
}

#[test]
fn test_project_to_project_comparison() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    let projects = create_sample_projects(&mut db);

    // Compare Project 1 (Desktop Hub: Rust, Tauri, React) with Project 3 (Rust CLI: Rust, clap)
    let comp1_3 = OverlapEngine::compare_projects(&projects[0], &projects[2]);
    assert!(comp1_3.shared_technologies.contains(&"rust".to_string()));
    assert!(comp1_3.similarity_score > 0.0);
    assert_eq!(comp1_3.recommendation, "independent");

    // Compare Project 1 (Desktop Hub) with Project 2 (Crypto Tracker: Python, FastAPI)
    let comp1_2 = OverlapEngine::compare_projects(&projects[0], &projects[1]);
    assert_eq!(comp1_2.recommendation, "independent");

    // Compare identical projects
    let comp_self = OverlapEngine::compare_projects(&projects[0], &projects[0]);
    assert_eq!(comp_self.similarity_score, 1.0);
    assert_eq!(comp_self.recommendation, "merge_or_consolidate");
}
