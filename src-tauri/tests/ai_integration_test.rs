use personal_desktop_hub_lib::db::projects::{create_project, get_project_detail, CreateProjectInput};
use personal_desktop_hub_lib::db::repositories::{create_proposal, list_proposals, review_proposal, CreateProposalInput};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::ai::{
    GeneratedProposal, HeuristicEngine, InferenceRequest, OllamaService, ProposalEngine,
    ProposalGenerationInput, DEFAULT_OLLAMA_MODEL,
};
use personal_desktop_hub_lib::services::repo_scanner::LanguageStat;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

#[test]
fn test_ollama_runtime_status_and_model_detection() {
    block_on(async {
        let service = OllamaService::default();
        let status = service.check_status().await;

        // Real running Ollama check on Arch Linux
        assert!(status.available, "Ollama daemon must be reachable on default endpoint");
        assert_eq!(status.model_name, DEFAULT_OLLAMA_MODEL);
        assert!(
            status.model_installed,
            "qwen3.5:0.8b must be detected among installed models"
        );
        assert!(
            status.memory_sufficient,
            "Available memory must be sufficient for 0.8B model"
        );

        // Test with nonexistent endpoint (simulating Ollama offline)
        let offline_service = OllamaService::new("http://127.0.0.1:54321", DEFAULT_OLLAMA_MODEL, 1024);
        let offline_status = offline_service.check_status().await;
        assert!(!offline_status.available);
        assert!(!offline_status.model_installed);

        // Test with nonexistent model name
        let missing_model_service = OllamaService::new(
            service.endpoint(),
            "nonexistent-fantasy-model:99b",
            1024,
        );
        let missing_status = missing_model_service.check_status().await;
        assert!(missing_status.available);
        assert!(!missing_status.model_installed);
    });
}

#[test]
fn test_real_local_inference_smoke_test() {
    block_on(async {
        let service = OllamaService::default();
        let status = service.check_status().await;
        if !status.available || !status.model_installed {
            println!("Skipping live inference test: Ollama not ready");
            return;
        }

        let req = InferenceRequest {
            system_prompt: Some("You are a concise assistant.".to_string()),
            prompt: "Return JSON with test: true".to_string(),
            temperature: Some(0.0),
            max_tokens: Some(250),
            json_format: true,
        };

        let res = service.generate(req).await;
        assert!(res.is_ok(), "Real local inference must succeed with qwen3.5:0.8b");
        let output = res.unwrap();
        assert_eq!(output.provenance, "local_model");
        assert_eq!(output.model_used, DEFAULT_OLLAMA_MODEL);
        assert!(!output.response.trim().is_empty());
        println!(
            "Live local inference verified: duration={}ms, response={}",
            output.duration_ms, output.response
        );
    });
}

#[test]
fn test_heuristic_fallback_categorization_and_metadata() {
    // 1. Desktop app categorization
    let (cat1, conf1) = HeuristicEngine::infer_category(
        &[LanguageStat { language: "Rust".into(), file_count: 10, percentage: 60.0 }],
        &["Tauri".into(), "React".into()],
        &["tauri".into()],
    );
    assert_eq!(cat1, "desktop");
    assert!(conf1 >= 0.9);

    // 2. Web Backend categorization
    let (cat2, conf2) = HeuristicEngine::infer_category(
        &[LanguageStat { language: "Rust".into(), file_count: 10, percentage: 80.0 }],
        &["Axum".into(), "Tokio".into()],
        &["axum".into()],
    );
    assert_eq!(cat2, "backend_api");
    assert!(conf2 >= 0.9);

    // 3. CLI tool categorization
    let (cat3, conf3) = HeuristicEngine::infer_category(
        &[LanguageStat { language: "Rust".into(), file_count: 5, percentage: 100.0 }],
        &[],
        &["clap".into()],
    );
    assert_eq!(cat3, "cli_tool");
    assert!(conf3 >= 0.85);

    // 4. Missing metadata / unsupported tech categorization
    let (cat4, conf4) = HeuristicEngine::infer_category(&[], &[], &[]);
    assert_eq!(cat4, "general_software");
    assert_eq!(conf4, 0.60);

    // 5. Summary generation
    let summary1 = HeuristicEngine::generate_summary(
        "my-hub",
        Some("A personal desktop application for local intelligence."),
        &["Tauri".into()],
        &[LanguageStat { language: "Rust".into(), file_count: 10, percentage: 100.0 }],
    );
    assert_eq!(summary1, "A personal desktop application for local intelligence.");

    let summary2 = HeuristicEngine::generate_summary(
        "bare-repo",
        None,
        &["React".into()],
        &[LanguageStat { language: "TypeScript".into(), file_count: 10, percentage: 100.0 }],
    );
    assert!(summary2.contains("bare-repo"));
    assert!(summary2.contains("React"));

    // 6. Deterministic proposal generation
    let input = ProposalGenerationInput {
        project_id: "proj-1".into(),
        repository_id: "repo-1".into(),
        scan_id: "scan-1".into(),
        repo_name: "personal-hub".into(),
        detected_languages: vec![
            LanguageStat { language: "Rust".into(), file_count: 20, percentage: 65.0 },
            LanguageStat { language: "TypeScript".into(), file_count: 10, percentage: 35.0 },
        ],
        detected_frameworks: vec!["Tauri".into(), "React".into()],
        detected_dependencies: vec!["rusqlite".into()],
        readme_summary: Some("Local dashboard hub for personal productivity.".into()),
        inferred_capabilities: vec!["Desktop Native Bridge".into(), "Relational SQL Persistence".into()],
        prefer_heuristics: true,
    };

    let proposals = HeuristicEngine::generate_proposals(&input);
    assert_eq!(proposals.len(), 4);
    assert!(proposals.iter().all(|p| p.provenance == "heuristic"));
    assert!(proposals.iter().any(|p| p.proposal_type == "tech_stack"));
    assert!(proposals.iter().any(|p| p.proposal_type == "capabilities"));
    assert!(proposals.iter().any(|p| p.proposal_type == "description"));
    assert!(proposals.iter().any(|p| p.proposal_type == "milestone_progress"));
}

#[test]
fn test_evidence_validation_rejects_unsubstantiated_claims_and_injection() {
    let evidence = ProposalGenerationInput {
        project_id: "proj-1".into(),
        repository_id: "repo-1".into(),
        scan_id: "scan-1".into(),
        repo_name: "test-repo".into(),
        detected_languages: vec![LanguageStat { language: "Rust".into(), file_count: 10, percentage: 100.0 }],
        detected_frameworks: vec!["Tauri".into()],
        detected_dependencies: vec!["rusqlite".into()],
        readme_summary: Some("Valid description".into()),
        inferred_capabilities: vec!["Desktop App".into()],
        prefer_heuristics: false,
    };

    // Valid proposal
    let valid_prop = GeneratedProposal {
        proposal_type: "tech_stack".into(),
        current_value: None,
        proposed_value: "Rust, Tauri, rusqlite".into(),
        evidence_summary: "Valid evidence".into(),
        provenance: "local_model".into(),
        confidence: 0.9,
    };
    let res_valid = HeuristicEngine::validate_proposal(&valid_prop, &evidence);
    assert!(res_valid.is_valid);

    // Unsubstantiated claims (claiming Ruby and Django for a pure Rust repo)
    let fake_prop = GeneratedProposal {
        proposal_type: "tech_stack".into(),
        current_value: None,
        proposed_value: "Ruby, Django, Kubernetes, Hadoop".into(),
        evidence_summary: "Fake".into(),
        provenance: "local_model".into(),
        confidence: 0.9,
    };
    let res_fake = HeuristicEngine::validate_proposal(&fake_prop, &evidence);
    assert!(!res_fake.is_valid);
    assert!(res_fake.errors[0].contains("None of the proposed technologies could be verified"));

    // Dangerous script/injection payload
    let dangerous_prop = GeneratedProposal {
        proposal_type: "description".into(),
        current_value: None,
        proposed_value: "<script>alert('xss')</script>".into(),
        evidence_summary: "Dangerous".into(),
        provenance: "local_model".into(),
        confidence: 0.9,
    };
    let res_dang = HeuristicEngine::validate_proposal(&dangerous_prop, &evidence);
    assert!(!res_dang.is_valid);
    assert!(res_dang.errors[0].contains("Dangerous payload"));

    // Invalid proposal type
    let invalid_type_prop = GeneratedProposal {
        proposal_type: "arbitrary_backdoor".into(),
        current_value: None,
        proposed_value: "Some value".into(),
        evidence_summary: "Evidence".into(),
        provenance: "local_model".into(),
        confidence: 0.9,
    };
    let res_type = HeuristicEngine::validate_proposal(&invalid_type_prop, &evidence);
    assert!(!res_type.is_valid);
}

#[test]
fn test_proposal_workflow_pending_approval_rejection_invariants() {
    let temp = TempDir::new().unwrap();
    let db_path = temp.path().join("test.db");
    let mut db = DbManager::new(&db_path).unwrap();

    // 1. Create test project
    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Finance Tracker".into(),
            category: Some("software".into()),
            status: Some("current".into()),
            priority: Some("medium".into()),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(project.tech_stack.is_none());
    assert!(project.description.is_none());

    // 1b. Register repository and scan to satisfy foreign keys
    let repo = personal_desktop_hub_lib::db::repositories::register_repository(
        db.connection_mut(),
        personal_desktop_hub_lib::db::repositories::RegisterRepositoryInput {
            name: "test-repo".into(),
            repo_type: "github".into(),
            local_path: None,
            github_owner: Some("owner".into()),
            github_repo: Some("repo".into()),
            default_branch: None,
            project_id: Some(project.id.clone()),
        },
    )
    .unwrap();

    let scan = personal_desktop_hub_lib::db::repositories::save_scan(
        db.connection_mut(),
        personal_desktop_hub_lib::db::repositories::SaveScanInput {
            repository_id: repo.id.clone(),
            commit_hash: Some("abc1234".into()),
            branch: Some("main".into()),
            detected_languages: None,
            detected_frameworks: None,
            detected_dependencies: None,
            readme_summary: None,
            inferred_capabilities: None,
            file_count: 10,
            loc_estimate: 200,
            scan_duration_ms: 50,
        },
        &[],
        &[],
    )
    .unwrap();

    // 2. Insert pending proposal
    let prop1 = create_proposal(
        db.connection(),
        CreateProposalInput {
            project_id: project.id.clone(),
            repository_id: repo.id.clone(),
            scan_id: scan.id.clone(),
            proposal_type: "tech_stack".into(),
            current_value: None,
            proposed_value: "Rust, Tauri, React".into(),
            evidence_summary: "[Provenance: local_model (qwen3.5:0.8b)] Inferred from Cargo.toml".into(),
        },
    )
    .unwrap();

    assert_eq!(prop1.status, "pending");

    // 3. Verify INVARIANT: Pending proposal does NOT modify project profile!
    let proj_after_pending = get_project_detail(db.connection(), &project.id)
        .unwrap()
        .unwrap();
    assert!(proj_after_pending.project.tech_stack.is_none(), "Pending proposal must never alter project profile");

    // 4. Test Rejection: Rejecting proposal leaves project unchanged
    let prop1_rejected = review_proposal(db.connection(), &prop1.id, false).unwrap();
    assert_eq!(prop1_rejected.status, "rejected");

    let proj_after_rejection = get_project_detail(db.connection(), &project.id)
        .unwrap()
        .unwrap();
    assert!(proj_after_rejection.project.tech_stack.is_none(), "Rejected proposal must leave project profile untouched");

    // 5. Test Approval: Explicit user approval applies permitted changes
    let prop2 = create_proposal(
        db.connection(),
        CreateProposalInput {
            project_id: project.id.clone(),
            repository_id: repo.id.clone(),
            scan_id: scan.id.clone(),
            proposal_type: "description".into(),
            current_value: None,
            proposed_value: "Comprehensive offline personal finance manager".into(),
            evidence_summary: "[Provenance: heuristic] Extracted from README".into(),
        },
    )
    .unwrap();

    let prop2_approved = review_proposal(db.connection(), &prop2.id, true).unwrap();
    assert_eq!(prop2_approved.status, "approved");

    let proj_after_approval = get_project_detail(db.connection(), &project.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        proj_after_approval.project.description.as_deref(),
        Some("Comprehensive offline personal finance manager"),
        "Approved proposal must update the permitted project field"
    );

    // List proposals check
    let proposals_list = list_proposals(db.connection(), Some(&project.id), None).unwrap();
    assert_eq!(proposals_list.len(), 2);
}

#[test]
fn test_resource_safeguards_memory_check() {
    block_on(async {
        // Service configured with impossible memory threshold: 999,999 MB
        let service = OllamaService::new("http://127.0.0.1:11434", DEFAULT_OLLAMA_MODEL, 999_999);
        let status = service.check_status().await;
        assert!(!status.memory_sufficient, "Memory check must report insufficient RAM when threshold exceeds available RAM");

        let res = service
            .generate(InferenceRequest {
                system_prompt: None,
                prompt: "Test prompt".into(),
                temperature: None,
                max_tokens: Some(50),
                json_format: false,
            })
            .await;

        assert!(res.is_err(), "Inference must be rejected when available memory is below safety threshold");
        let err_str = res.err().unwrap().to_string();
        assert!(err_str.contains("below safe threshold"), "Error must explain memory safety rejection: {}", err_str);
    });
}

#[test]
fn test_ai_disabled_and_unavailable_fallback_e2e() {
    block_on(async {
        let service = OllamaService::default();
        let input = ProposalGenerationInput {
            project_id: "proj-1".into(),
            repository_id: "repo-1".into(),
            scan_id: "scan-1".into(),
            repo_name: "test-app".into(),
            detected_languages: vec![LanguageStat { language: "Go".into(), file_count: 10, percentage: 100.0 }],
            detected_frameworks: vec!["Gin".into()],
            detected_dependencies: vec!["gorm".into()],
            readme_summary: Some("Go REST API".into()),
            inferred_capabilities: vec!["HTTP Web API Backend".into()],
            prefer_heuristics: false,
        };

        // When ai_enabled is false, must return heuristic proposals directly
        let proposals_no_ai = ProposalEngine::generate_profile_proposals(&service, &input, false)
            .await
            .unwrap();
        assert!(!proposals_no_ai.is_empty());
        assert!(proposals_no_ai.iter().all(|p| p.provenance == "heuristic"));

        // When Ollama is offline, must fall back gracefully to heuristics
        let offline_service = OllamaService::new("http://127.0.0.1:54321", DEFAULT_OLLAMA_MODEL, 1024);
        let proposals_offline = ProposalEngine::generate_profile_proposals(&offline_service, &input, true)
            .await
            .unwrap();
        assert!(!proposals_offline.is_empty());
        assert!(proposals_offline.iter().all(|p| p.provenance == "heuristic"));
    });
}
