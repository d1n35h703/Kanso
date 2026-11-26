use personal_desktop_hub_lib::credentials::{CredentialStore, KEY_GITHUB_PAT};
use personal_desktop_hub_lib::db::projects::{create_project, CreateProjectInput};
use personal_desktop_hub_lib::db::repositories::{
    get_repository, list_due_repositories, list_findings, list_proposals, list_scans,
    register_repository, review_proposal, save_scan, RegisterRepositoryInput, SaveScanInput,
};
use personal_desktop_hub_lib::db::DbManager;
use personal_desktop_hub_lib::services::repo_scanner::{
    is_sensitive_file, is_sensitive_path, LocalRepoScanner, MAX_FILE_SIZE,
};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use tempfile::{NamedTempFile, TempDir};

fn init_test_git_repo(dir: &Path) {
    let repo = git2::Repository::init(dir).expect("Failed to init test git repo");

    // Configure user
    let mut config = repo.config().expect("Failed to get config");
    config
        .set_str("user.name", "Test Author")
        .expect("Set user.name failed");
    config
        .set_str("user.email", "author@example.com")
        .expect("Set user.email failed");

    // Create initial commit with a README
    let readme_path = dir.join("README.md");
    fs::write(
        &readme_path,
        "# Test Project\n\nThis is a test project for safe repository scanning.",
    )
    .expect("Write README failed");

    let mut index = repo.index().expect("Get index failed");
    index
        .add_path(Path::new("README.md"))
        .expect("Index add failed");
    index.write().expect("Index write failed");
    let tree_id = index.write_tree().expect("Write tree failed");
    {
        let tree = repo.find_tree(tree_id).expect("Find tree failed");
        let sig = repo.signature().expect("Signature failed");
        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])
            .expect("Initial commit failed");
    }
}

#[test]
fn test_valid_local_git_repository_detection_and_metadata() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_path = temp.path();

    init_test_git_repo(repo_path);

    // Canonicalize
    let canonical = LocalRepoScanner::canonicalize_root(repo_path.to_str().unwrap())
        .expect("Canonicalize failed");
    assert!(canonical.exists());

    // Inspect git
    let (commit_hash, branch, default_branch, recent_commits) =
        LocalRepoScanner::inspect_git(&canonical).expect("Inspect git failed");

    assert!(commit_hash.is_some());
    let hash = commit_hash.unwrap();
    assert_eq!(hash.len(), 40, "Git commit hash must be 40-char SHA");

    assert!(branch.is_some());
    let current_branch = branch.unwrap();
    assert!(
        current_branch == "main" || current_branch == "master",
        "Branch should be main or master"
    );
    assert_eq!(default_branch, current_branch);

    assert_eq!(recent_commits.len(), 1);
    assert_eq!(recent_commits[0].author_name, "Test Author");
    assert_eq!(recent_commits[0].message, "Initial commit");
}

#[test]
fn test_non_git_folder_rejection() {
    let temp = TempDir::new().expect("TempDir failed");
    let ordinary_dir = temp.path();

    // Create non-git files
    fs::write(ordinary_dir.join("hello.txt"), "Hello").expect("Write failed");

    let canonical = LocalRepoScanner::canonicalize_root(ordinary_dir.to_str().unwrap())
        .expect("Canonicalize failed");

    let git_res = LocalRepoScanner::inspect_git(&canonical);
    assert!(git_res.is_err(), "Non-git directory must be rejected");
    let err_str = git_res.err().unwrap().to_string();
    assert!(err_str.contains("not a valid Git repository"));
}

#[test]
fn test_symlink_escape_rejection() {
    let temp_root = TempDir::new().expect("TempDir failed");
    let repo_dir = temp_root.path().join("repo");
    let secret_dir = temp_root.path().join("secret_outside");

    fs::create_dir_all(&repo_dir).expect("create repo dir failed");
    fs::create_dir_all(&secret_dir).expect("create secret dir failed");

    init_test_git_repo(&repo_dir);

    // Create external secret file outside the repo
    let secret_file = secret_dir.join("outside_credentials.txt");
    fs::write(&secret_file, "SUPER_SECRET_KEY=12345").expect("write secret failed");

    // Create symlink inside repo pointing to outside directory
    let symlink_in_repo = repo_dir.join("symlink_to_outside");
    symlink(&secret_dir, &symlink_in_repo).expect("Create symlink failed");

    // Perform scan
    let scan_output = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[])
        .expect("Scan failed");

    // Verify the file inside the outside directory was NOT traversed
    assert_eq!(
        scan_output.file_count, 1,
        "Only README.md should be counted, symlinked outside folder must be skipped"
    );
}

#[test]
fn test_directory_traversal_depth_limit() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // Create nested directories:
    // depth 1: d1
    // depth 2: d1/d2
    // depth 3: d1/d2/d3
    // depth 4: d1/d2/d3/d4
    // depth 5: d1/d2/d3/d4/d5
    // depth 6: d1/d2/d3/d4/d5/d6 (file inside: allowed)
    // depth 7: d1/d2/d3/d4/d5/d6/d7 (file inside: rejected because depth > MAX_TRAVERSAL_DEPTH 6)
    let deep_allowed_dir = repo_dir.join("d1/d2/d3/d4/d5/d6");
    let deep_rejected_dir = repo_dir.join("d1/d2/d3/d4/d5/d6/d7");

    fs::create_dir_all(&deep_rejected_dir).expect("create deep dirs failed");

    let allowed_file = deep_allowed_dir.join("allowed.rs");
    fs::write(&allowed_file, "fn allowed() {}").expect("write allowed failed");

    let rejected_file = deep_rejected_dir.join("rejected.rs");
    fs::write(&rejected_file, "fn rejected() {}").expect("write rejected failed");

    let scan_output = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[])
        .expect("Scan failed");

    // Allowed file should be scanned (Rust language detected), rejected file at depth 7 skipped
    let rust_stat = scan_output
        .detected_languages
        .iter()
        .find(|l| l.language == "Rust");
    assert!(rust_stat.is_some(), "Rust file at depth 6 must be counted");
    assert_eq!(
        rust_stat.unwrap().file_count,
        1,
        "Only 1 rust file (at depth 6) should be counted; depth 7 file must be ignored"
    );
}

#[test]
fn test_file_size_limit_rejection() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // File 1: small file (10 KB)
    let small_file = repo_dir.join("small.rs");
    fs::write(&small_file, "fn small() {}".repeat(500)).expect("write small failed");

    // File 2: oversized file (600 KB > 512 KB)
    let large_file = repo_dir.join("oversized.rs");
    let large_data = vec![b'a'; (MAX_FILE_SIZE + 50 * 1024) as usize];
    fs::write(&large_file, &large_data).expect("write large failed");

    let scan_output = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[])
        .expect("Scan failed");

    let rust_stat = scan_output
        .detected_languages
        .iter()
        .find(|l| l.language == "Rust");
    assert!(rust_stat.is_some());
    assert_eq!(
        rust_stat.unwrap().file_count,
        1,
        "Oversized file (>512KB) must be excluded from file count and language stats"
    );
}

#[test]
fn test_sensitive_file_exclusion() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // Sensitive files
    fs::write(
        repo_dir.join(".env"),
        "DATABASE_URL=postgres://root:password@localhost/db",
    )
    .unwrap();
    fs::write(repo_dir.join(".env.production"), "SECRET_KEY=12345").unwrap();
    fs::write(repo_dir.join("id_rsa"), "-----BEGIN RSA PRIVATE KEY-----").unwrap();
    fs::write(repo_dir.join("id_ed25519"), "private_key_data").unwrap();
    fs::write(
        repo_dir.join("credentials.json"),
        "{\"private_key\": \"secret\"}",
    )
    .unwrap();
    fs::write(repo_dir.join("ssl.key"), "private_key").unwrap();
    fs::write(repo_dir.join("cert.pem"), "certificate_data").unwrap();

    // Normal safe file
    fs::write(repo_dir.join("main.py"), "print('hello world')").unwrap();

    // Check helper
    assert!(is_sensitive_file(".env"));
    assert!(is_sensitive_file(".env.local"));
    assert!(is_sensitive_file("id_rsa"));
    assert!(is_sensitive_file("credentials.json"));
    assert!(is_sensitive_file("server.key"));
    assert!(is_sensitive_file("ca.pem"));
    assert!(!is_sensitive_file("main.py"));
    assert!(!is_sensitive_file("README.md"));

    let scan_output = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[])
        .expect("Scan failed");

    // Verify sensitive files do not appear in file counts
    let py_stat = scan_output
        .detected_languages
        .iter()
        .find(|l| l.language == "Python");
    assert!(py_stat.is_some());
    assert_eq!(py_stat.unwrap().file_count, 1);

    // Total files should only be README.md and main.py = 2
    assert_eq!(
        scan_output.file_count, 2,
        "Sensitive files must not be counted in scan results"
    );
}

#[test]
fn test_all_8_manifest_formats_and_framework_detection() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // 1. package.json
    fs::write(
        repo_dir.join("package.json"),
        r#"{
            "name": "my-app",
            "description": "Awesome frontend app",
            "dependencies": {
                "react": "^19.0.0",
                "@tauri-apps/api": "^2.0.0"
            },
            "devDependencies": {
                "tailwindcss": "^4.0.0",
                "vite": "^6.0.0"
            }
        }"#,
    )
    .unwrap();

    // 2. Cargo.toml
    fs::write(
        repo_dir.join("Cargo.toml"),
        r#"[package]
name = "my-crate"
version = "0.1.0"
description = "Rust backend service"

[dependencies]
tauri = "2"
axum = "0.7"
tokio = { version = "1", features = ["full"] }
rusqlite = "0.31"
"#,
    )
    .unwrap();

    // 3. pyproject.toml
    fs::write(
        repo_dir.join("pyproject.toml"),
        r#"[project]
name = "my-python-lib"
description = "Python AI Service"
dependencies = [
    "fastapi>=0.110.0",
    "sqlalchemy>=2.0.0"
]
"#,
    )
    .unwrap();

    // 4. requirements.txt
    fs::write(
        repo_dir.join("requirements.txt"),
        "# Core requirements\ndjango>=5.0\npydantic>=2.0\n",
    )
    .unwrap();

    // 5. go.mod
    fs::write(
        repo_dir.join("go.mod"),
        "module github.com/example/goservice\n\ngo 1.22\n\nrequire (\n\tgithub.com/gin-gonic/gin v1.9.1\n)\n",
    )
    .unwrap();

    // 6. pom.xml
    fs::write(
        repo_dir.join("pom.xml"),
        r#"<project>
    <dependencies>
        <dependency>
            <groupId>org.springframework.boot</groupId>
            <artifactId>spring-boot-starter-web</artifactId>
        </dependency>
    </dependencies>
</project>"#,
    )
    .unwrap();

    // 7. Gemfile
    fs::write(
        repo_dir.join("Gemfile"),
        "source 'https://rubygems.org'\ngem 'rails', '~> 7.1'\n",
    )
    .unwrap();

    // 8. composer.json
    fs::write(
        repo_dir.join("composer.json"),
        r#"{
            "require": {
                "laravel/framework": "^11.0"
            }
        }"#,
    )
    .unwrap();

    let scan_output = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[])
        .expect("Scan failed");

    let frameworks = &scan_output.detected_frameworks;

    // Verify frameworks detected across all 8 ecosystems
    assert!(
        frameworks.contains(&"React".to_string()),
        "React detected from package.json"
    );
    assert!(
        frameworks.contains(&"Tauri".to_string()),
        "Tauri detected from package.json/Cargo.toml"
    );
    assert!(
        frameworks.contains(&"Tailwind CSS".to_string()),
        "Tailwind detected from package.json"
    );
    assert!(
        frameworks.contains(&"Axum".to_string()),
        "Axum detected from Cargo.toml"
    );
    assert!(
        frameworks.contains(&"Tokio".to_string()),
        "Tokio detected from Cargo.toml"
    );
    assert!(
        frameworks.contains(&"SQLite".to_string()),
        "SQLite detected from Cargo.toml"
    );
    assert!(
        frameworks.contains(&"FastAPI".to_string()),
        "FastAPI detected from pyproject.toml"
    );
    assert!(
        frameworks.contains(&"Django".to_string()),
        "Django detected from requirements.txt"
    );
    assert!(
        frameworks.contains(&"Gin".to_string()),
        "Gin detected from go.mod"
    );
    assert!(
        frameworks.contains(&"Spring Boot".to_string()),
        "Spring Boot detected from pom.xml"
    );
    assert!(
        frameworks.contains(&"Ruby on Rails".to_string()),
        "Rails detected from Gemfile"
    );
    assert!(
        frameworks.contains(&"Laravel".to_string()),
        "Laravel detected from composer.json"
    );

    assert!(scan_output.detected_dependencies.len() >= 10);
}

#[test]
fn test_malformed_manifest_resilience() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // Write completely broken manifest contents
    fs::write(repo_dir.join("package.json"), "{ invalid json: broken ").unwrap();
    fs::write(repo_dir.join("Cargo.toml"), "[[[ this is not valid toml").unwrap();
    fs::write(repo_dir.join("pom.xml"), "<unclosed-xml><tags>").unwrap();

    // Scanner must not crash or fail
    let scan_res = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[]);
    assert!(
        scan_res.is_ok(),
        "Malformed manifests must be handled gracefully without crashing scanner"
    );
}

#[test]
fn test_read_only_invariant_no_modifications() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    fs::write(repo_dir.join("app.js"), "console.log('test')").unwrap();

    // Capture file inventory and modification times before scan
    let mut files_before = std::collections::BTreeMap::new();
    for entry in fs::read_dir(repo_dir).unwrap() {
        let entry = entry.unwrap();
        let meta = entry.metadata().unwrap();
        files_before.insert(entry.file_name(), meta.modified().unwrap());
    }

    // Run scanner
    let _ = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[]).unwrap();

    // Capture file inventory and modification times after scan
    let mut files_after = std::collections::BTreeMap::new();
    for entry in fs::read_dir(repo_dir).unwrap() {
        let entry = entry.unwrap();
        let meta = entry.metadata().unwrap();
        files_after.insert(entry.file_name(), meta.modified().unwrap());
    }

    assert_eq!(
        files_before, files_after,
        "Repository files and modification times must be strictly unchanged after scan"
    );
}

#[test]
fn test_keyring_pat_storage_and_no_plaintext_leak() {
    // Test storing PAT
    CredentialStore::set_secret(KEY_GITHUB_PAT, "ghp_secure_test_token_abcdef123456")
        .expect("Set secret failed");

    let status = CredentialStore::get_status().expect("Get status failed");
    assert!(
        status.has_github_pat,
        "Status must report PAT is configured"
    );

    // Verify serialized status has only booleans, zero secrets
    let json_status = serde_json::to_string(&status).expect("Serialize failed");
    assert!(!json_status.contains("ghp_secure_test_token_abcdef123456"));
    assert!(json_status.contains("\"has_github_pat\":true"));

    // Clean up
    CredentialStore::delete_secret(KEY_GITHUB_PAT).expect("Delete secret failed");
    let status_after = CredentialStore::get_status().expect("Get status failed");
    assert!(!status_after.has_github_pat);
}

#[test]
fn test_scan_persistence_and_due_scan_scheduling() {
    let temp_db_file = NamedTempFile::new().expect("temp file failed");
    let mut db = DbManager::new(temp_db_file.path()).expect("DB init failed");

    // 1. Create a Project
    let project = create_project(
        db.connection_mut(),
        CreateProjectInput {
            title: "Scanner Target Project".into(),
            category: Some("software".into()),
            ..Default::default()
        },
    )
    .expect("Create project failed");

    // 2. Register Repository
    let temp_repo = TempDir::new().expect("TempDir failed");
    init_test_git_repo(temp_repo.path());

    let repo = register_repository(
        db.connection_mut(),
        RegisterRepositoryInput {
            name: "test-repo".into(),
            repo_type: "local".into(),
            local_path: Some(temp_repo.path().to_string_lossy().to_string()),
            github_owner: None,
            github_repo: None,
            default_branch: Some("main".into()),
            project_id: Some(project.id.clone()),
        },
    )
    .expect("Register repo failed");

    assert_eq!(repo.scan_status, "unscanned");
    assert_eq!(repo.last_scanned_at, None);

    // Initial check: unscanned repo is due for scan
    let due = list_due_repositories(db.connection()).expect("Query due failed");
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].id, repo.id);

    // 3. Scan local repository
    let scan_output = LocalRepoScanner::scan(
        &repo.id,
        temp_repo.path().to_str().unwrap(),
        &[project.id.clone()],
    )
    .expect("Scan failed");

    // 4. Persist scan
    let scan_input = SaveScanInput {
        repository_id: repo.id.clone(),
        commit_hash: scan_output.commit_hash.clone(),
        branch: scan_output.branch.clone(),
        detected_languages: Some("[\"Markdown\"]".into()),
        detected_frameworks: Some("[]".into()),
        detected_dependencies: Some("[]".into()),
        readme_summary: scan_output.readme_summary.clone(),
        inferred_capabilities: Some("[]".into()),
        file_count: scan_output.file_count,
        loc_estimate: scan_output.loc_estimate,
        scan_duration_ms: scan_output.scan_duration_ms,
    };

    let scan_record = save_scan(
        db.connection_mut(),
        scan_input,
        &scan_output.findings,
        &scan_output.proposals,
    )
    .expect("Save scan failed");

    assert_eq!(scan_record.repository_id, repo.id);

    // Verify repository status updated to 'scanned'
    let updated_repo = get_repository(db.connection(), &repo.id)
        .expect("Query failed")
        .unwrap();
    assert_eq!(updated_repo.scan_status, "scanned");
    assert!(updated_repo.last_scanned_at.is_some());

    // Verify scans listed
    let scans = list_scans(db.connection(), &repo.id).expect("Query failed");
    assert_eq!(scans.len(), 1);

    // Verify findings listed
    let findings = list_findings(db.connection(), &repo.id).expect("Query failed");
    assert!(!findings.is_empty());

    // Verify proposals created for linked project
    let proposals =
        list_proposals(db.connection(), Some(&project.id), None).expect("Query proposals failed");
    assert!(!proposals.is_empty());
    let first_prop = &proposals[0];
    assert_eq!(first_prop.status, "pending");

    // Test proposal review
    let approved_prop =
        review_proposal(db.connection(), &first_prop.id, true).expect("Review proposal failed");
    assert_eq!(approved_prop.status, "approved");
    assert!(approved_prop.reviewed_at.is_some());

    // Due check: fresh scan means repo is no longer due!
    let due_after = list_due_repositories(db.connection()).expect("Query due failed");
    assert!(
        due_after.is_empty(),
        "Scanned repository is not due within 24 hours"
    );

    // Simulate time elapsed: update last_scanned_at to 2 days ago
    db.connection()
        .execute(
            "UPDATE repositories SET last_scanned_at = datetime('now', '-2 days') WHERE id = ?1",
            rusqlite::params![repo.id],
        )
        .expect("Update failed");

    let due_elapsed = list_due_repositories(db.connection()).expect("Query due failed");
    assert_eq!(
        due_elapsed.len(),
        1,
        "Repository scanned > 24 hours ago must be marked due"
    );
}

#[test]
fn test_deleted_or_inaccessible_repository_handling() {
    let res = LocalRepoScanner::canonicalize_root("/path/does/not/exist/for/sure/12345");
    assert!(res.is_err());
    let err = res.err().unwrap().to_string();
    assert!(err.contains("does not exist"));
}

#[test]
fn test_symlink_internal_cycle_prevention() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // Create sub directory
    let sub_a = repo_dir.join("sub_a");
    fs::create_dir_all(&sub_a).expect("create sub_a failed");

    // Create recursive symlink loop: sub_a/loop -> repo_dir (points to parent ancestor!)
    let loop_link = sub_a.join("loop");
    symlink(repo_dir, &loop_link).expect("create cycle symlink failed");

    // Add safe file in sub_a
    fs::write(sub_a.join("valid.rs"), "fn valid() {}").expect("write valid failed");

    // Scan should terminate cleanly and NOT loop forever
    let scan_res = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[]);
    assert!(
        scan_res.is_ok(),
        "Scanner must terminate cleanly without entering infinite symlink loop"
    );
    let output = scan_res.unwrap();
    // Only README.md and valid.rs counted
    assert_eq!(
        output.file_count, 2,
        "Scanner must count each file once and skip cycling directories"
    );
}

#[test]
fn test_extended_sensitive_exclusions_and_paths() {
    let temp = TempDir::new().expect("TempDir failed");
    let repo_dir = temp.path();
    init_test_git_repo(repo_dir);

    // Create sensitive directories and files
    let ssh_dir = repo_dir.join(".ssh");
    let aws_dir = repo_dir.join(".aws");
    let docker_dir = repo_dir.join(".docker");

    fs::create_dir_all(&ssh_dir).unwrap();
    fs::create_dir_all(&aws_dir).unwrap();
    fs::create_dir_all(&docker_dir).unwrap();

    // Files inside sensitive directories
    fs::write(ssh_dir.join("id_rsa"), "ssh private key").unwrap();
    fs::write(ssh_dir.join("authorized_keys"), "keys").unwrap();
    fs::write(
        aws_dir.join("credentials"),
        "[default]\naws_access_key_id=X",
    )
    .unwrap();
    fs::write(docker_dir.join("config.json"), "{\"auths\":{}}").unwrap();

    // Sensitive files in root
    fs::write(
        repo_dir.join(".npmrc"),
        "//registry.npmjs.org/:_authToken=secret",
    )
    .unwrap();
    fs::write(repo_dir.join(".pypirc"), "[pypi]\npassword=secret").unwrap();
    fs::write(
        repo_dir.join(".git-credentials"),
        "https://user:pass@github.com",
    )
    .unwrap();
    fs::write(repo_dir.join(".gitconfig"), "[user]\nname=me").unwrap();
    fs::write(repo_dir.join("server.crt"), "cert").unwrap();
    fs::write(repo_dir.join("ca.cer"), "cert").unwrap();
    fs::write(repo_dir.join("client.der"), "der").unwrap();
    fs::write(repo_dir.join("vpn.ovpn"), "client\nkey-direction 1").unwrap();
    fs::write(repo_dir.join("secrets.yml"), "api_key: secret").unwrap();

    // Safe file
    fs::write(repo_dir.join("safe_service.rs"), "pub fn safe() {}").unwrap();

    let scan_output = LocalRepoScanner::scan("test-repo-id", repo_dir.to_str().unwrap(), &[])
        .expect("Scan failed");

    // Only README.md and safe_service.rs must be counted!
    assert_eq!(
        scan_output.file_count, 2,
        "All sensitive directories (.ssh, .aws, .docker) and sensitive files (.npmrc, .pypirc, .git-credentials, certs, keys) must be excluded"
    );
}

#[test]
fn test_sensitive_path_helper_unit_tests() {
    let root = Path::new("");
    assert!(is_sensitive_path(Path::new(".ssh/id_rsa"), root));
    assert!(is_sensitive_path(
        Path::new("deep/.ssh/authorized_keys"),
        root
    ));
    assert!(is_sensitive_path(Path::new(".aws/credentials"), root));
    assert!(is_sensitive_path(Path::new(".docker/config.json"), root));
    assert!(is_sensitive_path(
        Path::new("deep/folder/.docker/config.json"),
        root
    ));
    assert!(is_sensitive_path(Path::new(".git-credentials"), root));
    assert!(is_sensitive_path(Path::new("nested/.npmrc"), root));
    assert!(is_sensitive_path(Path::new("nested/.pypirc"), root));
    assert!(is_sensitive_path(Path::new("certs/server.crt"), root));
    assert!(is_sensitive_path(Path::new("certs/ca.cer"), root));
    assert!(is_sensitive_path(Path::new("vpn/client.ovpn"), root));
    assert!(!is_sensitive_path(Path::new("src/main.rs"), root));
    assert!(!is_sensitive_path(Path::new("package.json"), root));
    assert!(!is_sensitive_path(Path::new("README.md"), root));

    // Also verify when full path is prefixed with a repository root
    let repo_root = Path::new("/tmp/test_workspace/project");
    assert!(is_sensitive_path(
        Path::new("/tmp/test_workspace/project/.ssh/id_rsa"),
        repo_root
    ));
    assert!(is_sensitive_path(
        Path::new("/tmp/test_workspace/project/secrets/.env"),
        repo_root
    ));
    assert!(!is_sensitive_path(
        Path::new("/tmp/test_workspace/project/src/index.ts"),
        repo_root
    ));
}
