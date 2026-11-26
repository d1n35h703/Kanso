use personal_desktop_hub_lib::db::ideas::list_ideas;
use personal_desktop_hub_lib::db::projects::{
    create_project, get_project_detail, list_projects, CreateProjectInput, ProjectFilter,
};
use personal_desktop_hub_lib::db::repositories::{
    create_proposal, list_proposals, review_proposal, CreateProposalInput,
};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::ai::{
    AiRouter, AssistantEngine, GeneratedProposal, HeuristicEngine, InferenceRequest, OllamaService,
    PrivacyGate, ProposalEngine, ProposalGenerationInput, SensitivityLevel, ZeroCostQuotaManager,
    DEFAULT_OLLAMA_MODEL,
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
        assert!(
            status.available,
            "Ollama daemon must be reachable on default endpoint"
        );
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
        let offline_service =
            OllamaService::new("http://127.0.0.1:54321", DEFAULT_OLLAMA_MODEL, 1024);
        let offline_status = offline_service.check_status().await;
        assert!(!offline_status.available);
        assert!(!offline_status.model_installed);

        // Test with nonexistent model name
        let missing_model_service =
            OllamaService::new(service.endpoint(), "nonexistent-fantasy-model:99b", 1024);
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
        assert!(
            res.is_ok(),
            "Real local inference must succeed with qwen3.5:0.8b"
        );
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
        &[LanguageStat {
            language: "Rust".into(),
            file_count: 10,
            percentage: 60.0,
        }],
        &["Tauri".into(), "React".into()],
        &["tauri".into()],
    );
    assert_eq!(cat1, "desktop");
    assert!(conf1 >= 0.9);

    // 2. Web Backend categorization
    let (cat2, conf2) = HeuristicEngine::infer_category(
        &[LanguageStat {
            language: "Rust".into(),
            file_count: 10,
            percentage: 80.0,
        }],
        &["Axum".into(), "Tokio".into()],
        &["axum".into()],
    );
    assert_eq!(cat2, "backend_api");
    assert!(conf2 >= 0.9);

    // 3. CLI tool categorization
    let (cat3, conf3) = HeuristicEngine::infer_category(
        &[LanguageStat {
            language: "Rust".into(),
            file_count: 5,
            percentage: 100.0,
        }],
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
        &[LanguageStat {
            language: "Rust".into(),
            file_count: 10,
            percentage: 100.0,
        }],
    );
    assert_eq!(
        summary1,
        "A personal desktop application for local intelligence."
    );

    let summary2 = HeuristicEngine::generate_summary(
        "bare-repo",
        None,
        &["React".into()],
        &[LanguageStat {
            language: "TypeScript".into(),
            file_count: 10,
            percentage: 100.0,
        }],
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
            LanguageStat {
                language: "Rust".into(),
                file_count: 20,
                percentage: 65.0,
            },
            LanguageStat {
                language: "TypeScript".into(),
                file_count: 10,
                percentage: 35.0,
            },
        ],
        detected_frameworks: vec!["Tauri".into(), "React".into()],
        detected_dependencies: vec!["rusqlite".into()],
        readme_summary: Some("Local dashboard hub for personal productivity.".into()),
        inferred_capabilities: vec![
            "Desktop Native Bridge".into(),
            "Relational SQL Persistence".into(),
        ],
        prefer_heuristics: true,
    };

    let proposals = HeuristicEngine::generate_proposals(&input);
    assert_eq!(proposals.len(), 4);
    assert!(proposals.iter().all(|p| p.provenance == "heuristic"));
    assert!(proposals.iter().any(|p| p.proposal_type == "tech_stack"));
    assert!(proposals.iter().any(|p| p.proposal_type == "capabilities"));
    assert!(proposals.iter().any(|p| p.proposal_type == "description"));
    assert!(proposals
        .iter()
        .any(|p| p.proposal_type == "milestone_progress"));
}

#[test]
fn test_evidence_validation_rejects_unsubstantiated_claims_and_injection() {
    let evidence = ProposalGenerationInput {
        project_id: "proj-1".into(),
        repository_id: "repo-1".into(),
        scan_id: "scan-1".into(),
        repo_name: "test-repo".into(),
        detected_languages: vec![LanguageStat {
            language: "Rust".into(),
            file_count: 10,
            percentage: 100.0,
        }],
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
            evidence_summary: "[Provenance: local_model (qwen3.5:0.8b)] Inferred from Cargo.toml"
                .into(),
        },
    )
    .unwrap();

    assert_eq!(prop1.status, "pending");

    // 3. Verify INVARIANT: Pending proposal does NOT modify project profile!
    let proj_after_pending = get_project_detail(db.connection(), &project.id)
        .unwrap()
        .unwrap();
    assert!(
        proj_after_pending.project.tech_stack.is_none(),
        "Pending proposal must never alter project profile"
    );

    // 4. Test Rejection: Rejecting proposal leaves project unchanged
    let prop1_rejected = review_proposal(db.connection(), &prop1.id, false).unwrap();
    assert_eq!(prop1_rejected.status, "rejected");

    let proj_after_rejection = get_project_detail(db.connection(), &project.id)
        .unwrap()
        .unwrap();
    assert!(
        proj_after_rejection.project.tech_stack.is_none(),
        "Rejected proposal must leave project profile untouched"
    );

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
        assert!(
            !status.memory_sufficient,
            "Memory check must report insufficient RAM when threshold exceeds available RAM"
        );

        let res = service
            .generate(InferenceRequest {
                system_prompt: None,
                prompt: "Test prompt".into(),
                temperature: None,
                max_tokens: Some(50),
                json_format: false,
            })
            .await;

        assert!(
            res.is_err(),
            "Inference must be rejected when available memory is below safety threshold"
        );
        let err_str = res.err().unwrap().to_string();
        assert!(
            err_str.contains("below safe threshold"),
            "Error must explain memory safety rejection: {}",
            err_str
        );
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
            detected_languages: vec![LanguageStat {
                language: "Go".into(),
                file_count: 10,
                percentage: 100.0,
            }],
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
        let offline_service =
            OllamaService::new("http://127.0.0.1:54321", DEFAULT_OLLAMA_MODEL, 1024);
        let proposals_offline =
            ProposalEngine::generate_profile_proposals(&offline_service, &input, true)
                .await
                .unwrap();
        assert!(!proposals_offline.is_empty());
        assert!(proposals_offline
            .iter()
            .all(|p| p.provenance == "heuristic"));
    });
}

#[test]
fn test_phase8_privacy_gate_classification_and_blocking() {
    // 1. Secret / Credential detection
    let secret_prompts = vec![
        "Here is my api key: sk-ant-api03-abcdef123456789012345678 please help",
        "Export token: ghp_1111222233334444555566667777888899990000",
        "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.abcdef1234567890",
        "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA0...",
    ];

    for prompt in secret_prompts {
        let analysis = PrivacyGate::analyze(prompt);
        assert_eq!(
            analysis.level,
            SensitivityLevel::Secret,
            "Expected Secret classification for: {}",
            prompt
        );
        assert!(!analysis.cloud_eligible_with_consent);
        assert!(!analysis.cloud_eligible_without_consent);

        let err = PrivacyGate::enforce_cloud_policy(prompt, true);
        assert!(
            err.is_err(),
            "Secrets must be blocked even with explicit consent"
        );
    }

    // 2. Private data / Code / Local path detection
    let private_prompts = vec![
        "Inspect file /home/r3ge/Projects/dash_comb/src-tauri/src/main.rs for bugs",
        "Review this code: pub fn calculate_total(a: i32) -> i32 { a + 1 }",
        "Here is a private note [private] regarding system architecture",
    ];

    for prompt in private_prompts {
        let analysis = PrivacyGate::analyze(prompt);
        assert_eq!(
            analysis.level,
            SensitivityLevel::Private,
            "Expected Private classification for: {}",
            prompt
        );
        assert!(analysis.cloud_eligible_with_consent);
        assert!(!analysis.cloud_eligible_without_consent);

        // Without consent: blocked
        let err_no_consent = PrivacyGate::enforce_cloud_policy(prompt, false);
        assert!(
            err_no_consent.is_err(),
            "Private data must be blocked without consent"
        );

        // With consent: allowed
        let ok_with_consent = PrivacyGate::enforce_cloud_policy(prompt, true);
        assert!(
            ok_with_consent.is_ok(),
            "Private data must be allowed with explicit consent"
        );
    }

    // 3. Public queries
    let public_prompts = vec![
        "What are the best sci-fi movies of 2024?",
        "Explain the difference between synchronous and asynchronous I/O",
        "Recommend a good book on distributed systems",
    ];

    for prompt in public_prompts {
        let analysis = PrivacyGate::analyze(prompt);
        assert_eq!(
            analysis.level,
            SensitivityLevel::Public,
            "Expected Public classification for: {}",
            prompt
        );
        assert!(analysis.cloud_eligible_without_consent);
        assert!(analysis.cloud_eligible_with_consent);

        let res = PrivacyGate::enforce_cloud_policy(prompt, false);
        assert!(
            res.is_ok(),
            "Public data must be allowed without special consent"
        );
    }
}

#[test]
fn test_phase8_zero_cost_quota_manager_enforcement() {
    // Test strict ₹0 limit: 3 requests per day, 2 per minute
    let quota = ZeroCostQuotaManager::new(3, 2);
    let status0 = quota.get_status();
    assert_eq!(status0.requests_today, 0);
    assert_eq!(status0.daily_limit, 3);
    assert_eq!(status0.cost_incurred_inr, 0.0);
    assert!(!status0.is_exhausted);

    // Consume request 1
    assert!(quota.check_and_consume().is_ok());
    // Consume request 2
    assert!(quota.check_and_consume().is_ok());

    // RPM limit hit (limit was 2)
    let rpm_err = quota.check_and_consume();
    assert!(rpm_err.is_err());
    let err_msg = rpm_err.err().unwrap().to_string();
    assert!(err_msg.contains("RPM") || err_msg.contains("rate limit"));

    // Verify rate limit backoff tracking
    quota.record_rate_limit_backoff(30);
    let status_backoff = quota.get_status();
    assert!(status_backoff.is_rate_limited);
    assert!(status_backoff.rate_limited_seconds_remaining > 0);
    assert_eq!(status_backoff.cost_incurred_inr, 0.0);
}

#[test]
fn test_phase8_ai_router_policy_routing() {
    block_on(async {
        let ollama = OllamaService::new("http://127.0.0.1:54321", DEFAULT_OLLAMA_MODEL, 1024);
        let router = AiRouter::with_custom_quota(ollama, 5, 5);

        // 1. Prompt with Secret: Forced away from cloud unconditionally
        let secret_prompt = "Help debug sk-ant-api03-abcdef123456789012345678 error";
        let res_secret = router
            .execute(secret_prompt, None, true, Some("cloud"))
            .await
            .expect("Router should execute safely with fallback");
        assert_ne!(res_secret.provider_used, "cloud_free");
        assert!(
            res_secret.routing_rationale.contains("Privacy Gate")
                || res_secret.routing_rationale.contains("blocked")
        );
        assert_eq!(res_secret.privacy_analysis.level, SensitivityLevel::Secret);

        // 2. Private prompt without consent: Routed to local
        let private_prompt = "Refactor this function: fn run_worker() { todo!() }";
        let res_private_no_consent = router
            .execute(private_prompt, None, false, Some("cloud"))
            .await
            .expect("Router should execute safely");
        assert_ne!(res_private_no_consent.provider_used, "cloud_free");
        assert_eq!(
            res_private_no_consent.privacy_analysis.level,
            SensitivityLevel::Private
        );

        // 3. Private prompt with explicit consent: Cloud allowed
        let res_private_consented = router
            .execute(private_prompt, None, true, Some("cloud"))
            .await
            .expect("Router should execute safely");
        assert_eq!(res_private_consented.provider_used, "cloud_free");

        // 4. Quota exhaustion fallback to local/deterministic
        let exhausted_router = AiRouter::with_custom_quota(
            OllamaService::new("http://127.0.0.1:54321", DEFAULT_OLLAMA_MODEL, 1024),
            0,
            0,
        );
        let res_exhausted = exhausted_router
            .execute("Public query: recommend a movie", None, true, Some("cloud"))
            .await
            .expect("Router should safely fallback");
        assert_ne!(res_exhausted.provider_used, "cloud_free");
        assert!(
            res_exhausted.routing_rationale.contains("quota exhausted")
                || res_exhausted.provider_used == "local_ollama"
                || res_exhausted.provider_used == "deterministic_fallback"
        );
    });
}

#[test]
fn test_phase8_assistant_action_proposal_requires_explicit_confirmation() {
    block_on(async {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("phase8_assistant_test.db");
        let mut db = DbManager::new(&db_path).unwrap();

        let ollama = OllamaService::default();
        let router = AiRouter::new(ollama);

        // 1. Generate an Idea proposal
        let prompt = "Create idea: High-Performance GPU Monitor for Linux";
        let (proposal, _routed) = AssistantEngine::generate_proposal(&router, prompt, false)
            .await
            .expect("Proposal generation must succeed");

        assert_eq!(proposal.action_type, "create_idea");
        assert_eq!(proposal.status, "pending");

        // Verify INVARIANT: Database has NOT been modified!
        let ideas_before = list_ideas(db.connection()).unwrap();
        assert_eq!(
            ideas_before.len(),
            0,
            "AI must NOT write directly to database!"
        );

        // 2. Explicit confirmation by owner
        let confirmed = AssistantEngine::apply_confirmed_proposal(db.connection_mut(), &proposal)
            .expect("Confirmation must apply proposal transactionally");

        assert_eq!(confirmed.entity_type, "idea");
        assert_eq!(confirmed.status, "applied");

        // Verify idea is now in database
        let ideas_after = list_ideas(db.connection()).unwrap();
        assert_eq!(ideas_after.len(), 1);
        assert!(ideas_after[0].title.contains("GPU Monitor"));

        // 3. Repeated confirmation fails cleanly (idempotency guard)
        let mut duplicate_proposal = proposal.clone();
        duplicate_proposal.status = "applied".to_string();
        let dup_err =
            AssistantEngine::apply_confirmed_proposal(db.connection_mut(), &duplicate_proposal);
        assert!(
            dup_err.is_err(),
            "Already applied proposal must be rejected"
        );

        // 4. Generate a Project proposal
        let proj_prompt = "Create project: Zero-Cost Assistant";
        let (proj_proposal, _) = AssistantEngine::generate_proposal(&router, proj_prompt, false)
            .await
            .expect("Project proposal generation must succeed");
        assert_eq!(proj_proposal.action_type, "create_project");
        assert_eq!(proj_proposal.status, "pending");

        // Verify no projects created yet
        let projs_before = list_projects(db.connection(), ProjectFilter::default()).unwrap();
        assert_eq!(projs_before.len(), 0);

        // Explicitly confirm project creation
        let confirmed_proj =
            AssistantEngine::apply_confirmed_proposal(db.connection_mut(), &proj_proposal)
                .expect("Project proposal must be applied");
        assert_eq!(confirmed_proj.entity_type, "project");

        let projs_after = list_projects(db.connection(), ProjectFilter::default()).unwrap();
        assert_eq!(projs_after.len(), 1);
        assert_eq!(projs_after[0].id, confirmed_proj.entity_id);
    });
}
