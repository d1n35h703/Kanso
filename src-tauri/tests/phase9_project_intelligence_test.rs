use personal_desktop_hub_lib::db::ideas::{
    create_idea, review_idea_analysis, save_idea_analysis, CreateIdeaInput,
};
use personal_desktop_hub_lib::db::projects::{
    create_project, get_project_detail, list_projects, CreateProjectInput, ProjectFilter,
};
use personal_desktop_hub_lib::db::repositories::{
    list_proposals, register_repository, review_proposal, save_scan, RegisterRepositoryInput,
    SaveScanInput,
};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::ai::ollama::OllamaService;
use personal_desktop_hub_lib::services::ai::overlap_engine::OverlapEngine;
use personal_desktop_hub_lib::services::ai::proposals::ProposalEngine;
use personal_desktop_hub_lib::services::ai::types::ProposalGenerationInput;
use personal_desktop_hub_lib::services::github::GitHubService;
use personal_desktop_hub_lib::services::repo_scanner::{
    is_sensitive_file, is_sensitive_path, LocalRepoScanner,
};
use std::fs;
use std::path::Path;
use tempfile::{NamedTempFile, TempDir};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn create_test_db() -> (DbManager, NamedTempFile) {
    let temp_file = NamedTempFile::new().expect("Failed to create temp database file");
    let db_path = temp_file.path().to_path_buf();
    let manager = DbManager::new(db_path).expect("Failed to init DbManager");
    (manager, temp_file)
}

fn init_git_repo_with_files(dir: &Path, files: &[(&str, &str)]) {
    let repo = git2::Repository::init(dir).expect("Failed to init git repo");
    let mut config = repo.config().expect("Failed to get config");
    config.set_str("user.name", "PDH Test").unwrap();
    config.set_str("user.email", "test@pdh.internal").unwrap();

    for (file_name, content) in files {
        let fpath = dir.join(file_name);
        if let Some(parent) = fpath.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&fpath, content).unwrap();
    }

    let mut index = repo.index().expect("Index failed");
    for (file_name, _) in files {
        index.add_path(Path::new(file_name)).unwrap();
    }
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    {
        let tree = repo.find_tree(tree_id).unwrap();
        let sig = repo.signature().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Initial test commit", &tree, &[])
            .unwrap();
    }
}

// ============================================================================
// Deliverable 9.1: Local Repository Scanner & Security Sandboxing
// ============================================================================

#[test]
fn test_phase9_local_scanner_read_only_and_security_exclusions() {
    let temp_dir = TempDir::new().unwrap();
    let repo_dir = temp_dir.path();

    // Setup git repo with Cargo.toml, package.json, src files, and sensitive files
    init_git_repo_with_files(
        repo_dir,
        &[
            (
                "Cargo.toml",
                r#"[package]
name = "phase9-sample"
version = "0.1.0"
edition = "2021"

[dependencies]
tauri = "2.0"
serde = { version = "1.0", features = ["derive"] }
rusqlite = "0.31"
"#,
            ),
            (
                "package.json",
                r#"{
  "name": "phase9-ui",
  "dependencies": {
    "react": "^18.2.0",
    "tailwindcss": "^3.4.0"
  }
}"#,
            ),
            (
                "README.md",
                "# Phase 9 Project\n\nA local-first desktop application combining Tauri and React.",
            ),
            ("src/main.rs", "fn main() { println!(\"Hello Phase 9\"); }"),
        ],
    );

    // Write untracked sensitive files and build artifacts that MUST be excluded
    fs::write(repo_dir.join(".env"), "SECRET_API_KEY=supersecret123").unwrap();
    fs::write(repo_dir.join("id_rsa"), "-----BEGIN RSA PRIVATE KEY-----").unwrap();
    fs::write(repo_dir.join("credentials.json"), "{\"token\": \"abc\"}").unwrap();
    fs::create_dir_all(repo_dir.join("target/debug")).unwrap();
    fs::write(repo_dir.join("target/debug/sample.bin"), "binary data").unwrap();

    let canonical = LocalRepoScanner::canonicalize_root(repo_dir.to_str().unwrap()).unwrap();

    // Verify sensitive exclusion helpers directly
    assert!(is_sensitive_file(".env"));
    assert!(is_sensitive_file(".env.local"));
    assert!(is_sensitive_file("id_rsa"));
    assert!(is_sensitive_file("credentials.json"));
    assert!(is_sensitive_path(
        &canonical.join("target/debug/sample.bin"),
        &canonical
    ));
    assert!(is_sensitive_path(
        &canonical.join("node_modules/react/index.js"),
        &canonical
    ));

    // Run LocalRepoScanner
    let scan_output =
        LocalRepoScanner::scan("repo-901", &canonical.to_string_lossy(), &[]).unwrap();

    assert_eq!(scan_output.repository_id, "repo-901");
    assert!(scan_output.commit_hash.is_some());
    assert_eq!(
        scan_output
            .detected_languages
            .iter()
            .any(|l| l.language == "Rust"),
        true
    );

    // Framework detection from both Cargo.toml and package.json
    assert!(scan_output
        .detected_frameworks
        .contains(&"Tauri".to_string()));
    assert!(scan_output
        .detected_frameworks
        .contains(&"React".to_string()));
    assert!(scan_output
        .detected_frameworks
        .contains(&"Tailwind CSS".to_string()));

    // Verify README summary extracted
    assert!(scan_output.readme_summary.is_some());
    let readme = scan_output.readme_summary.unwrap();
    assert!(readme.contains("local-first desktop application"));

    // Verify Read-Only invariant: ensure sensitive files still exist untouched
    assert!(repo_dir.join(".env").exists());
    assert!(repo_dir.join("id_rsa").exists());
}

// ============================================================================
// Deliverable 9.2: GitHub Read-Only Repository Integration (Wiremock Mocked)
// ============================================================================

#[tokio::test]
async fn test_phase9_github_read_only_mock_integration_and_rate_limiting() {
    let mock_server = MockServer::start().await;
    let base_url = mock_server.uri();

    // Mock 1: GET /repos/owner/hub-project (Repository details)
    Mock::given(method("GET"))
        .and(path("/repos/owner/hub-project"))
        .and(header("user-agent", "PersonalDesktopHub-Scanner/1.0"))
        .and(header("accept", "application/vnd.github.v3+json"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("x-ratelimit-remaining", "4995")
                .set_body_json(serde_json::json!({
                    "name": "hub-project",
                    "full_name": "owner/hub-project",
                    "description": "Next-generation personal workspace desktop application.",
                    "default_branch": "main",
                    "language": "Rust",
                    "topics": ["tauri", "react", "sqlite", "desktop"],
                    "stargazers_count": 142,
                    "open_issues_count": 3
                })),
        )
        .mount(&mock_server)
        .await;

    // Mock 2: GET /repos/owner/hub-project/commits/main (Latest commit)
    Mock::given(method("GET"))
        .and(path("/repos/owner/hub-project/commits/main"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "sha": "a1b2c3d4e5f678901234567890abcdef12345678",
            "commit": {
                "author": {
                    "name": "Core Dev",
                    "email": "core@example.com",
                    "date": "2026-11-26T12:00:00Z"
                },
                "message": "feat(core): add phase 9 project intelligence"
            }
        })))
        .mount(&mock_server)
        .await;

    // Mock 3: GET /repos/owner/hub-project/readme (Base64 encoded README)
    let readme_b64 = "IyBIdWIgUHJvamVjdAoKUGVyc29uYWwgaHViIGFwcGxpY2F0aW9uIHdpdGggbG9jYWwtZmlyc3QgZGF0YSBhcmNoaXRlY3R1cmUu";

    Mock::given(method("GET"))
        .and(path("/repos/owner/hub-project/readme"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "README.md",
            "content": readme_b64,
            "encoding": "base64"
        })))
        .mount(&mock_server)
        .await;

    // 1. Scan GitHub repository using mock server URL
    let linked_project_id = "proj-901".to_string();
    let scan_output = GitHubService::scan_github_repository_with_options(
        &base_url,
        Some("ghp_mock_token_for_tests_only"),
        "repo-gh-1",
        "owner",
        "hub-project",
        &[linked_project_id.clone()],
    )
    .await
    .expect("GitHub mock scan should succeed");

    assert_eq!(scan_output.repository_id, "repo-gh-1");
    assert_eq!(
        scan_output.commit_hash.as_deref(),
        Some("a1b2c3d4e5f678901234567890abcdef12345678")
    );
    assert_eq!(scan_output.default_branch, "main");
    assert!(scan_output
        .detected_frameworks
        .contains(&"Tauri".to_string()));
    assert!(scan_output
        .detected_frameworks
        .contains(&"React".to_string()));
    assert!(scan_output
        .detected_frameworks
        .contains(&"Rust".to_string()));

    // Verify proposals generated for linked project
    assert!(!scan_output.proposals.is_empty());
    let tech_proposal = scan_output
        .proposals
        .iter()
        .find(|p| p.proposal_type == "tech_stack")
        .expect("Tech stack proposal should be present");
    assert_eq!(tech_proposal.project_id, linked_project_id);
    assert!(tech_proposal.proposed_value.contains("Tauri"));

    // 2. Test Rate-Limit Backoff Handling (x-ratelimit-remaining = 0)
    Mock::given(method("GET"))
        .and(path("/repos/owner/rate-limited-repo"))
        .respond_with(
            ResponseTemplate::new(403)
                .insert_header("x-ratelimit-remaining", "0")
                .insert_header("x-ratelimit-reset", "1795780000"),
        )
        .mount(&mock_server)
        .await;

    let rate_limit_res = GitHubService::scan_github_repository_with_options(
        &base_url,
        None,
        "repo-gh-2",
        "owner",
        "rate-limited-repo",
        &[],
    )
    .await;

    assert!(rate_limit_res.is_err());
    let err_msg = rate_limit_res.err().unwrap().to_string();
    assert!(err_msg.contains("rate limit exceeded"));

    // 3. Test 404 Not Found error handling
    Mock::given(method("GET"))
        .and(path("/repos/owner/missing-repo"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&mock_server)
        .await;

    let not_found_res = GitHubService::scan_github_repository_with_options(
        &base_url,
        None,
        "repo-gh-3",
        "owner",
        "missing-repo",
        &[],
    )
    .await;

    assert!(not_found_res.is_err());
    assert!(not_found_res
        .err()
        .unwrap()
        .to_string()
        .contains("not found"));
}

// ============================================================================
// Deliverable 9.3: Project Profile Generator & Proposal Review Lifecycle
// ============================================================================

#[tokio::test]
async fn test_phase9_project_profile_generator_and_proposal_review_lifecycle() {
    let (mut db, _file) = create_test_db();
    let conn = db.connection_mut();

    // 1. Create a Project in SQLite
    let project = create_project(
        conn,
        CreateProjectInput {
            title: "Project Alpha Intelligence".into(),
            slug: None,
            description: Some("Initial skeleton description".into()),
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
            tags: Some(vec!["intelligence".into()]),
        },
    )
    .expect("Project creation failed");

    // 2. Register Repository
    let repo = register_repository(
        conn,
        RegisterRepositoryInput {
            name: "alpha-repo".into(),
            repo_type: "local".into(),
            local_path: Some("/home/user/projects/alpha-repo".into()),
            github_owner: None,
            github_repo: None,
            default_branch: Some("main".into()),
            project_id: Some(project.id.clone()),
        },
    )
    .expect("Register repo failed");

    // 3. Prepare ProposalGenerationInput from scan evidence
    let input = ProposalGenerationInput {
        project_id: project.id.clone(),
        repository_id: repo.id.clone(),
        scan_id: "scan-901".into(),
        repo_name: "alpha-repo".into(),
        detected_languages: vec![
            personal_desktop_hub_lib::services::repo_scanner::LanguageStat {
                language: "Rust".into(),
                file_count: 45,
                percentage: 75.0,
            },
            personal_desktop_hub_lib::services::repo_scanner::LanguageStat {
                language: "TypeScript".into(),
                file_count: 15,
                percentage: 25.0,
            },
        ],
        detected_frameworks: vec!["Tauri".into(), "React".into(), "SQLite".into()],
        detected_dependencies: vec!["rusqlite".into(), "serde".into(), "tokio".into()],
        readme_summary: Some("Alpha platform for intelligent personal cataloging.".into()),
        inferred_capabilities: vec!["Local Persistence".into(), "Cross-Process Locking".into()],
        prefer_heuristics: true,
    };

    // 4. Generate Profile Proposals using ProposalEngine
    let dummy_ollama = OllamaService::new("http://127.0.0.1:54321", "qwen3.5:0.8b", 1024);
    let proposals = ProposalEngine::generate_profile_proposals(&dummy_ollama, &input, false)
        .await
        .expect("Proposal generation should succeed");

    assert!(!proposals.is_empty());
    assert!(proposals.iter().any(|p| p.proposal_type == "tech_stack"));
    assert!(proposals.iter().any(|p| p.proposal_type == "capabilities"));
    assert!(proposals.iter().any(|p| p.proposal_type == "description"));
    assert!(proposals
        .iter()
        .any(|p| p.proposal_type == "milestone_progress"));

    // 5. Save Scan and Proposals in SQLite (with status = 'pending')
    let scan_record = save_scan(
        conn,
        SaveScanInput {
            repository_id: repo.id.clone(),
            commit_hash: Some("commit123".into()),
            branch: Some("main".into()),
            detected_languages: Some("Rust, TypeScript".into()),
            detected_frameworks: Some("Tauri, React, SQLite".into()),
            detected_dependencies: Some("rusqlite, serde".into()),
            readme_summary: input.readme_summary.clone(),
            inferred_capabilities: Some("Local Persistence".into()),
            file_count: 60,
            loc_estimate: 4500,
            scan_duration_ms: 120,
        },
        &[],
        &proposals
            .iter()
            .map(
                |p| personal_desktop_hub_lib::db::repositories::CreateProposalInput {
                    project_id: project.id.clone(),
                    repository_id: repo.id.clone(),
                    scan_id: "scan-901".into(),
                    proposal_type: p.proposal_type.clone(),
                    current_value: p.current_value.clone(),
                    proposed_value: p.proposed_value.clone(),
                    evidence_summary: p.evidence_summary.clone(),
                },
            )
            .collect::<Vec<_>>(),
    )
    .expect("Save scan failed");

    assert_eq!(scan_record.repository_id, repo.id);

    // 6. Verify Proposals are in 'pending' status
    let pending_proposals = list_proposals(conn, Some(&project.id), None).unwrap();
    assert_eq!(pending_proposals.len(), proposals.len());
    for p in &pending_proposals {
        assert_eq!(p.status, "pending");
    }

    // Verify project has NOT yet changed (Preview-First Invariant)
    let proj_before = get_project_detail(conn, &project.id).unwrap().unwrap();
    assert_eq!(proj_before.project.tech_stack, None);

    // 7. Approve the tech_stack proposal
    let tech_proposal = pending_proposals
        .iter()
        .find(|p| p.proposal_type == "tech_stack")
        .unwrap();

    let reviewed = review_proposal(conn, &tech_proposal.id, true).unwrap();
    assert_eq!(reviewed.status, "approved");

    // 8. Verify Project profile updated transactionally
    let proj_after = get_project_detail(conn, &project.id).unwrap().unwrap();
    assert!(proj_after.project.tech_stack.is_some());
    let updated_stack = proj_after.project.tech_stack.unwrap();
    assert!(updated_stack.contains("Tauri"));
    assert!(updated_stack.contains("Rust"));
}

// ============================================================================
// Deliverable 9.4: Idea Similarity & Overlap Comparison with Cited Evidence
// ============================================================================

#[tokio::test]
async fn test_phase9_idea_similarity_and_overlap_recommendations() {
    let (mut db, _file) = create_test_db();
    let conn = db.connection_mut();

    // 1. Seed two projects: one active (current), one unstarted (future)
    let active_proj = create_project(
        conn,
        CreateProjectInput {
            title: "Tauri Desktop Hub".into(),
            slug: None,
            description: Some(
                "Single-user desktop system with Tauri, React, Rust, and SQLite local storage."
                    .into(),
            ),
            problem_statement: None,
            goals: None,
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("high".into()),
            start_date: None,
            target_date: None,
            completion_date: None,
            tech_stack: Some("Tauri, React, Rust, SQLite".into()),
            architecture_notes: None,
            documentation_url: None,
            is_favorite: Some(true),
            tags: Some(vec!["desktop".into(), "tauri".into()]),
        },
    )
    .unwrap();

    let _future_proj = create_project(
        conn,
        CreateProjectInput {
            title: "Cloud Backup Sync Service".into(),
            slug: None,
            description: Some("Remote Cloudflare Workers bridge for periodic background data backup and replication.".into()),
            problem_statement: None,
            goals: None,
            category: Some("infra".into()),
            status: Some("future".into()),
            priority: Some("medium".into()),
            start_date: None,
            target_date: None,
            completion_date: None,
            tech_stack: Some("Cloudflare Workers, D1, TypeScript".into()),
            architecture_notes: None,
            documentation_url: None,
            is_favorite: Some(false),
            tags: Some(vec!["cloud".into(), "sync".into()]),
        },
    )
    .unwrap();

    let all_projects = list_projects(conn, ProjectFilter::default()).unwrap();
    assert_eq!(all_projects.len(), 2);

    let dummy_ollama = OllamaService::new("http://127.0.0.1:54321", "qwen3.5:0.8b", 1024);

    // Scenario A: Captured idea highly overlapping with active project -> Recommendation: 'feature'
    let idea_feature = create_idea(
        conn,
        CreateIdeaInput {
            title: Some("Add command palette shortcuts".into()),
            raw_input:
                "Implement keyboard shortcuts for Tauri Desktop Hub using React and Rust IPC."
                    .into(),
            summary: None,
            problem_statement: None,
            target_audience: None,
        },
    )
    .unwrap();

    let analysis_a = OverlapEngine::analyze_idea_overlap(
        &dummy_ollama,
        &idea_feature,
        &all_projects,
        false, // Deterministic heuristic mode
    )
    .await
    .expect("Overlap analysis A should succeed");

    assert_eq!(
        analysis_a.primary_matched_project_id.as_deref(),
        Some(active_proj.id.as_str())
    );
    assert!(analysis_a.deterministic_score >= 0.30);
    assert!(analysis_a.recommendation == "feature" || analysis_a.recommendation == "extend");
    assert!(!analysis_a.reasoning.is_empty());
    assert!(analysis_a
        .matched_features
        .as_deref()
        .unwrap_or_default()
        .to_lowercase()
        .contains("tauri"));

    // Persist analysis in SQLite and verify review workflow
    let saved_analysis = save_idea_analysis(conn, analysis_a).unwrap();
    assert_eq!(saved_analysis.status, "pending");

    let reviewed_analysis = review_idea_analysis(conn, &saved_analysis.id, "accepted").unwrap();
    assert_eq!(reviewed_analysis.status, "accepted");

    // Scenario B: Completely disjoint idea -> Recommendation: 'standalone'
    let idea_standalone = create_idea(
        conn,
        CreateIdeaInput {
            title: Some("Baking Bread Recipe Book".into()),
            raw_input:
                "Sourdough fermentation times and flour hydration percentages for artisanal baking."
                    .into(),
            summary: None,
            problem_statement: None,
            target_audience: None,
        },
    )
    .unwrap();

    let analysis_b =
        OverlapEngine::analyze_idea_overlap(&dummy_ollama, &idea_standalone, &all_projects, false)
            .await
            .expect("Overlap analysis B should succeed");

    assert_eq!(analysis_b.recommendation, "standalone");
    assert!(analysis_b.deterministic_score < 0.15);

    // Scenario C: Short input < 12 characters -> Recommendation: 'need_info'
    let idea_short = create_idea(
        conn,
        CreateIdeaInput {
            title: Some("AI tool".into()),
            raw_input: "do ai stuff".into(),
            summary: None,
            problem_statement: None,
            target_audience: None,
        },
    )
    .unwrap();

    let analysis_c =
        OverlapEngine::analyze_idea_overlap(&dummy_ollama, &idea_short, &all_projects, false)
            .await
            .expect("Overlap analysis C should succeed");

    assert_eq!(analysis_c.recommendation, "need_info");
    assert_eq!(analysis_c.confidence, 0.95);
}

// ============================================================================
// Deliverable 9.5: Project-to-Project Cross-Comparison Engine
// ============================================================================

#[test]
fn test_phase9_project_to_project_cross_comparison() {
    let (mut db, _file) = create_test_db();
    let conn = db.connection_mut();

    let proj_a = create_project(
        conn,
        CreateProjectInput {
            title: "Hub Desktop Client".into(),
            slug: None,
            description: Some("Desktop client using Tauri, React, Rust, and SQLite.".into()),
            problem_statement: None,
            goals: None,
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("high".into()),
            start_date: None,
            target_date: None,
            completion_date: None,
            tech_stack: Some("Tauri, React, Rust, SQLite".into()),
            architecture_notes: None,
            documentation_url: None,
            is_favorite: Some(false),
            tags: Some(vec!["desktop".into()]),
        },
    )
    .unwrap();

    let proj_b = create_project(
        conn,
        CreateProjectInput {
            title: "Hub CLI Tool".into(),
            slug: None,
            description: Some("Command line tool using Rust, SQLite, and clap.".into()),
            problem_statement: None,
            goals: None,
            category: Some("tool".into()),
            status: Some("current".into()),
            priority: Some("medium".into()),
            start_date: None,
            target_date: None,
            completion_date: None,
            tech_stack: Some("Rust, SQLite, clap".into()),
            architecture_notes: None,
            documentation_url: None,
            is_favorite: Some(false),
            tags: Some(vec!["cli".into()]),
        },
    )
    .unwrap();

    // Compare Proj A and Proj B (shared Rust and SQLite)
    let comp = OverlapEngine::compare_projects(&proj_a, &proj_b);
    assert!(comp.shared_technologies.contains(&"rust".to_string()));
    assert!(comp.shared_technologies.contains(&"sqlite".to_string()));
    assert!(comp.similarity_score > 0.0);

    // Self-comparison
    let self_comp = OverlapEngine::compare_projects(&proj_a, &proj_a);
    assert_eq!(self_comp.similarity_score, 1.0);
    assert_eq!(self_comp.recommendation, "merge_or_consolidate");
}
