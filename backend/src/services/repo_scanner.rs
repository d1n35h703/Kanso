use crate::db::repositories::{CreateFindingInput, CreateProposalInput};
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const MAX_TRAVERSAL_DEPTH: usize = 6;
pub const MAX_FILE_SIZE: u64 = 512 * 1024; // 512 KB
pub const MAX_TOTAL_FILES: usize = 10_000;

// ============================================================================
// Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageStat {
    pub language: String,
    pub file_count: usize,
    pub percentage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyInfo {
    pub name: String,
    pub version: Option<String>,
    pub source: String,
    pub is_dev: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitSummary {
    pub hash: String,
    pub author_name: String,
    pub author_email: String,
    pub date: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoScanOutput {
    pub repository_id: String,
    pub commit_hash: Option<String>,
    pub branch: Option<String>,
    pub default_branch: String,
    pub detected_languages: Vec<LanguageStat>,
    pub detected_frameworks: Vec<String>,
    pub detected_dependencies: Vec<DependencyInfo>,
    pub readme_summary: Option<String>,
    pub inferred_capabilities: Vec<String>,
    pub file_count: i64,
    pub loc_estimate: i64,
    pub scan_duration_ms: i64,
    pub recent_commits: Vec<CommitSummary>,
    pub findings: Vec<CreateFindingInput>,
    pub proposals: Vec<CreateProposalInput>,
}

// ============================================================================
// Sensitive Exclusions & Symlink Checks
// ============================================================================

const EXCLUDED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "vendor",
    ".venv",
    "venv",
    "env",
    "dist",
    "build",
    ".next",
    ".nuxt",
    "out",
    "coverage",
    ".cache",
    ".pytest_cache",
    "__pycache__",
    ".idea",
    ".vscode",
    "tmp",
    "temp",
    ".ssh",
    ".aws",
    ".docker",
    ".kube",
    ".gnupg",
];

const SENSITIVE_PREFIXES: &[&str] = &[".env", "id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"];

const SENSITIVE_EXACT: &[&str] = &[
    "credentials.json",
    "auth.json",
    ".netrc",
    "secrets.yaml",
    "secrets.yml",
    "secrets.json",
    "secrets.toml",
    ".npmrc",
    ".pypirc",
    ".git-credentials",
    ".gitconfig",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
];

const SENSITIVE_EXTENSIONS: &[&str] = &[
    "key", "pem", "p12", "pfx", "pkcs12", "kdbx", "crt", "cer", "der", "ovpn",
];

pub fn is_excluded_dir(dir_name: &str) -> bool {
    EXCLUDED_DIRS.contains(&dir_name)
}

pub fn is_sensitive_file(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();

    for prefix in SENSITIVE_PREFIXES {
        if lower.starts_with(prefix) {
            return true;
        }
    }

    if SENSITIVE_EXACT.contains(&lower.as_str()) {
        return true;
    }

    if let Some(ext) = Path::new(&lower).extension().and_then(|e| e.to_str()) {
        if SENSITIVE_EXTENSIONS.contains(&ext) {
            return true;
        }
    }

    false
}

pub fn is_sensitive_path(path: &Path, canonical_root: &Path) -> bool {
    let rel_path = path.strip_prefix(canonical_root).unwrap_or(path);
    for component in rel_path.components() {
        let comp_str = component.as_os_str().to_string_lossy();
        if is_excluded_dir(&comp_str) {
            return true;
        }
    }

    if let Some(file_name) = path.file_name().and_then(|f| f.to_str()) {
        if is_sensitive_file(file_name) {
            return true;
        }
    }

    false
}

// ============================================================================
// Local Repository Scanner
// ============================================================================

pub struct LocalRepoScanner;

impl LocalRepoScanner {
    /// Canonicalizes the path and verifies it exists.
    pub fn canonicalize_root(raw_path: &str) -> Result<PathBuf, AppError> {
        let p = Path::new(raw_path);
        if !p.exists() {
            return Err(AppError::NotFound(format!(
                "Repository path does not exist: {}",
                raw_path
            )));
        }
        let canonical = fs::canonicalize(p).map_err(|e| {
            AppError::Validation(format!("Failed to canonicalize path: {}: {}", raw_path, e))
        })?;

        if !canonical.is_dir() {
            return Err(AppError::Validation(format!(
                "Repository path is not a directory: {}",
                raw_path
            )));
        }

        Ok(canonical)
    }

    /// Verifies the directory is a valid Git repository and extracts Git metadata.
    pub fn inspect_git(
        canonical_root: &Path,
    ) -> Result<(Option<String>, Option<String>, String, Vec<CommitSummary>), AppError> {
        let repo = git2::Repository::open(canonical_root).map_err(|e| {
            AppError::Validation(format!(
                "Path is not a valid Git repository (missing or corrupted .git): {}",
                e
            ))
        })?;

        // 1. Current Branch & Commit Hash
        let mut current_branch = None;
        let mut current_commit = None;

        if let Ok(head) = repo.head() {
            if head.is_branch() {
                if let Ok(name) = head.shorthand() {
                    current_branch = Some(name.to_string());
                }
            } else {
                current_branch = Some("DETACHED_HEAD".to_string());
            }

            if let Some(target) = head.target() {
                current_commit = Some(target.to_string());
            }
        }

        // 2. Default Branch Detection
        let mut default_branch = "main".to_string();
        if let Ok(remotes) = repo.remotes() {
            for remote_opt in remotes.iter() {
                if let Ok(Some(remote_name)) = remote_opt {
                    let origin_head = format!("refs/remotes/{}/HEAD", remote_name);
                    if let Ok(reference) = repo.find_reference(&origin_head) {
                        if let Ok(Some(target)) = reference.symbolic_target() {
                            let prefix = format!("refs/remotes/{}/", remote_name);
                            if let Some(branch) = target.strip_prefix(&prefix) {
                                default_branch = branch.to_string();
                                break;
                            }
                        }
                    }
                }
            }
        }

        if default_branch == "main" {
            if let Some(ref cb) = current_branch {
                if cb == "master" {
                    default_branch = "master".to_string();
                }
            }
        }

        // 3. Recent commits (up to 5)
        let mut recent_commits = Vec::new();
        if let Ok(mut revwalk) = repo.revwalk() {
            let _ = revwalk.push_head();
            let _ = revwalk.set_sorting(git2::Sort::TIME);

            for oid_res in revwalk.take(5) {
                if let Ok(oid) = oid_res {
                    if let Ok(commit) = repo.find_commit(oid) {
                        let author = commit.author();
                        let author_name = author.name().unwrap_or("Unknown").to_string();
                        let author_email = author.email().unwrap_or("").to_string();
                        let timestamp = commit.time().seconds();
                        let dt = chrono::DateTime::from_timestamp(timestamp, 0)
                            .map(|d| d.to_rfc3339())
                            .unwrap_or_default();
                        let message = commit.summary().ok().flatten().unwrap_or("").to_string();

                        recent_commits.push(CommitSummary {
                            hash: oid.to_string(),
                            author_name,
                            author_email,
                            date: dt,
                            message,
                        });
                    }
                }
            }
        }

        Ok((
            current_commit,
            current_branch,
            default_branch,
            recent_commits,
        ))
    }

    /// Performs the complete secure read-only scan of a local repository.
    pub fn scan(
        repository_id: &str,
        raw_path: &str,
        linked_projects: &[String],
    ) -> Result<RepoScanOutput, AppError> {
        let start_time = Instant::now();
        let canonical_root = Self::canonicalize_root(raw_path)?;

        let (commit_hash, branch, default_branch, recent_commits) =
            Self::inspect_git(&canonical_root)?;

        let mut file_count: i64 = 0;
        let mut loc_estimate: i64 = 0;
        let mut extension_counts: HashMap<String, usize> = HashMap::new();
        let mut found_manifests: Vec<(String, PathBuf)> = Vec::new();
        let mut readme_path: Option<PathBuf> = None;
        let mut visited_dirs: HashSet<PathBuf> = HashSet::new();
        visited_dirs.insert(canonical_root.clone());

        // Traverse files respecting depth, symlinks, size limits, and exclusions
        Self::traverse_directory(
            &canonical_root,
            &canonical_root,
            0,
            &mut file_count,
            &mut loc_estimate,
            &mut extension_counts,
            &mut found_manifests,
            &mut readme_path,
            &mut visited_dirs,
        )?;

        // Calculate language stats
        let detected_languages = Self::calculate_language_stats(&extension_counts, file_count);

        // Parse manifests
        let mut detected_dependencies = Vec::new();
        let mut detected_frameworks = HashSet::new();
        let mut manifest_descriptions = Vec::new();

        for (manifest_type, path) in &found_manifests {
            let (deps, frameworks, desc) =
                Self::parse_manifest(manifest_type, path, &canonical_root)?;
            detected_dependencies.extend(deps);
            detected_frameworks.extend(frameworks);
            if let Some(d) = desc {
                if !d.trim().is_empty() {
                    manifest_descriptions.push(d);
                }
            }
        }

        // Framework heuristics from languages
        if detected_languages.iter().any(|l| l.language == "Rust") {
            detected_frameworks.insert("Rust".to_string());
        }
        if detected_languages
            .iter()
            .any(|l| l.language == "TypeScript")
        {
            detected_frameworks.insert("TypeScript".to_string());
        }
        if detected_languages.iter().any(|l| l.language == "Python") {
            detected_frameworks.insert("Python".to_string());
        }
        if detected_languages.iter().any(|l| l.language == "Go") {
            detected_frameworks.insert("Go".to_string());
        }

        // Extract README summary
        let mut readme_summary = None;
        if let Some(rm_path) = readme_path {
            if let Ok(canonical_rm) = fs::canonicalize(&rm_path) {
                if canonical_rm.starts_with(&canonical_root) {
                    if let Ok(meta) = canonical_rm.metadata() {
                        if meta.len() <= MAX_FILE_SIZE {
                            if let Ok(content) = fs::read_to_string(&canonical_rm) {
                                readme_summary = Some(Self::summarize_readme(&content));
                            }
                        }
                    }
                }
            }
        }

        // Capabilities inferences
        let mut inferred_capabilities = Vec::new();
        for f in &detected_frameworks {
            match f.as_str() {
                "Tauri" => {
                    inferred_capabilities.push("Desktop Application (Cross-Platform)".into())
                }
                "React" => inferred_capabilities.push("Interactive Web/Desktop UI".into()),
                "Axum" | "Actix Web" | "Rocket" | "Express" | "FastAPI" | "Django" | "Gin" => {
                    inferred_capabilities.push("HTTP Web API Backend".into())
                }
                "SQLite" | "rusqlite" | "SQLx" | "Diesel" | "SQLAlchemy" => {
                    inferred_capabilities.push("Relational SQL Persistence".into())
                }
                "Tailwind CSS" => {
                    inferred_capabilities.push("Modern Design System & Styling".into())
                }
                "Tokio" => inferred_capabilities.push("Asynchronous Multi-threaded Runtime".into()),
                _ => {}
            }
        }
        inferred_capabilities.sort();
        inferred_capabilities.dedup();

        let mut frameworks_vec: Vec<String> = detected_frameworks.into_iter().collect();
        frameworks_vec.sort();

        let scan_duration_ms = start_time.elapsed().as_millis() as i64;

        // Build findings
        let mut findings = Vec::new();

        // Finding: Tech Stack
        let tech_summary = detected_languages
            .iter()
            .take(4)
            .map(|l| format!("{} ({:.1}%)", l.language, l.percentage))
            .collect::<Vec<_>>()
            .join(", ");

        findings.push(CreateFindingInput {
            scan_id: String::new(),
            repository_id: repository_id.to_string(),
            finding_type: "tech_stack".into(),
            title: "Detected Technologies and Languages".into(),
            description: Some(format!(
                "Languages: {}. Frameworks: {}. Dependencies: {} items.",
                tech_summary,
                frameworks_vec.join(", "),
                detected_dependencies.len()
            )),
            file_path: None,
            snippet: None,
            confidence: 1.0,
        });

        // Finding: Documentation
        if let Some(ref summary) = readme_summary {
            findings.push(CreateFindingInput {
                scan_id: String::new(),
                repository_id: repository_id.to_string(),
                finding_type: "documentation".into(),
                title: "Repository Documentation".into(),
                description: Some(summary.clone()),
                file_path: Some("README.md".into()),
                snippet: None,
                confidence: 1.0,
            });
        }

        // Build Proposals for linked projects
        let mut proposals = Vec::new();
        let combined_tech_stack = frameworks_vec.join(", ");
        let proposed_desc = readme_summary
            .clone()
            .or_else(|| manifest_descriptions.first().cloned())
            .unwrap_or_default();

        for pid in linked_projects {
            if !combined_tech_stack.is_empty() {
                proposals.push(CreateProposalInput {
                    project_id: pid.clone(),
                    repository_id: repository_id.to_string(),
                    scan_id: String::new(),
                    proposal_type: "tech_stack".into(),
                    current_value: None,
                    proposed_value: combined_tech_stack.clone(),
                    evidence_summary: format!(
                        "Derived from repository inspection: {} manifest dependencies and language analysis",
                        detected_dependencies.len()
                    ),
                });
            }

            if !proposed_desc.is_empty() {
                proposals.push(CreateProposalInput {
                    project_id: pid.clone(),
                    repository_id: repository_id.to_string(),
                    scan_id: String::new(),
                    proposal_type: "description".into(),
                    current_value: None,
                    proposed_value: proposed_desc.clone(),
                    evidence_summary: "Extracted from repository README / project manifest".into(),
                });
            }

            if !inferred_capabilities.is_empty() {
                proposals.push(CreateProposalInput {
                    project_id: pid.clone(),
                    repository_id: repository_id.to_string(),
                    scan_id: String::new(),
                    proposal_type: "capabilities".into(),
                    current_value: None,
                    proposed_value: inferred_capabilities.join(", "),
                    evidence_summary: "Inferred from detected frameworks and runtime libraries"
                        .into(),
                });
            }
        }

        Ok(RepoScanOutput {
            repository_id: repository_id.to_string(),
            commit_hash,
            branch,
            default_branch,
            detected_languages,
            detected_frameworks: frameworks_vec,
            detected_dependencies,
            readme_summary,
            inferred_capabilities,
            file_count,
            loc_estimate,
            scan_duration_ms,
            recent_commits,
            findings,
            proposals,
        })
    }

    /// Recursively traverses files and folders with strict depth, size, symlink, and exclusion filters.
    fn traverse_directory(
        canonical_root: &Path,
        current_dir: &Path,
        depth: usize,
        file_count: &mut i64,
        loc_estimate: &mut i64,
        extension_counts: &mut HashMap<String, usize>,
        manifests: &mut Vec<(String, PathBuf)>,
        readme_path: &mut Option<PathBuf>,
        visited_dirs: &mut HashSet<PathBuf>,
    ) -> Result<(), AppError> {
        if depth > MAX_TRAVERSAL_DEPTH {
            return Ok(());
        }

        let entries = match fs::read_dir(current_dir) {
            Ok(e) => e,
            Err(_) => return Ok(()), // gracefully skip unreadable folders
        };

        for entry_res in entries {
            if *file_count as usize >= MAX_TOTAL_FILES {
                break;
            }

            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };

            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().to_string();
            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(_) => continue,
            };

            // 1. Symlink escape & sensitive-target check (only canonicalize symlinks!)
            let (is_dir, resolved_dir) = if file_type.is_symlink() {
                let resolved = match fs::canonicalize(&path) {
                    Ok(r) => r,
                    Err(_) => continue,
                };
                if !resolved.starts_with(canonical_root)
                    || is_sensitive_path(&resolved, canonical_root)
                {
                    // Skip symlink escaping root OR pointing to a sensitive file (e.g. .env, secrets)
                    continue;
                }
                let target_is_dir = resolved.is_dir();
                (target_is_dir, Some(resolved))
            } else {
                (file_type.is_dir(), None)
            };

            // 2. Sensitive path exclusion (checks both directory components and file name relative to root)
            if is_sensitive_path(&path, canonical_root) {
                continue;
            }

            // 3. Directory traversal
            if is_dir {
                if is_excluded_dir(&file_name) {
                    continue;
                }
                // Non-symlink children of a canonical directory are already canonical and inside canonical_root
                let next_dir = resolved_dir.unwrap_or(path);
                if !visited_dirs.insert(next_dir.clone()) {
                    // Prevent recursive symlink cycle or duplicate directory traversal!
                    continue;
                }

                Self::traverse_directory(
                    canonical_root,
                    &next_dir,
                    depth + 1,
                    file_count,
                    loc_estimate,
                    extension_counts,
                    manifests,
                    readme_path,
                    visited_dirs,
                )?;
                continue;
            }

            // 4. File size check
            if let Ok(metadata) = entry.metadata() {
                if metadata.len() > MAX_FILE_SIZE {
                    continue;
                }
            }

            *file_count += 1;

            // Track extension
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                *extension_counts.entry(ext.to_lowercase()).or_insert(0) += 1;
            }

            // Detect manifest files
            match file_name.as_str() {
                "package.json" => manifests.push(("package.json".into(), path.clone())),
                "Cargo.toml" => manifests.push(("Cargo.toml".into(), path.clone())),
                "pyproject.toml" => manifests.push(("pyproject.toml".into(), path.clone())),
                "requirements.txt" => manifests.push(("requirements.txt".into(), path.clone())),
                "go.mod" => manifests.push(("go.mod".into(), path.clone())),
                "pom.xml" => manifests.push(("pom.xml".into(), path.clone())),
                "Gemfile" => manifests.push(("Gemfile".into(), path.clone())),
                "composer.json" => manifests.push(("composer.json".into(), path.clone())),
                _ => {}
            }

            // Detect README
            if readme_path.is_none() {
                let lower = file_name.to_lowercase();
                if lower == "readme.md" || lower == "readme" || lower == "readme.txt" {
                    *readme_path = Some(path.clone());
                }
            }

            // Estimate LOC (approximate: 35 lines per file for code files)
            *loc_estimate += 35;
        }

        Ok(())
    }

    /// Aggregates file extension counts into programming language statistics.
    fn calculate_language_stats(
        extension_counts: &HashMap<String, usize>,
        _total_files: i64,
    ) -> Vec<LanguageStat> {
        let mut lang_counts: HashMap<&'static str, usize> = HashMap::new();

        for (ext, count) in extension_counts {
            let lang = match ext.as_str() {
                "rs" => "Rust",
                "ts" | "tsx" => "TypeScript",
                "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
                "py" => "Python",
                "go" => "Go",
                "java" => "Java",
                "c" | "h" => "C",
                "cpp" | "cc" | "cxx" | "hpp" => "C++",
                "rb" => "Ruby",
                "php" => "PHP",
                "cs" => "C#",
                "swift" => "Swift",
                "kt" | "kts" => "Kotlin",
                "sh" | "bash" | "zsh" => "Shell",
                "html" => "HTML",
                "css" | "scss" | "sass" | "less" => "CSS",
                "sql" => "SQL",
                "json" => "JSON",
                "toml" => "TOML",
                "yaml" | "yml" => "YAML",
                "md" | "markdown" => "Markdown",
                _ => continue,
            };
            *lang_counts.entry(lang).or_insert(0) += count;
        }

        let total_known: usize = lang_counts.values().sum();
        if total_known == 0 {
            return Vec::new();
        }

        let mut stats: Vec<LanguageStat> = lang_counts
            .into_iter()
            .map(|(lang, count)| {
                let pct = (count as f64 / total_known as f64) * 100.0;
                LanguageStat {
                    language: lang.to_string(),
                    file_count: count,
                    percentage: (pct * 10.0).round() / 10.0,
                }
            })
            .collect();

        stats.sort_by(|a, b| b.file_count.cmp(&a.file_count));
        stats
    }

    /// Parses supported manifest files into dependencies and framework hints.
    fn parse_manifest(
        manifest_type: &str,
        path: &Path,
        canonical_root: &Path,
    ) -> Result<(Vec<DependencyInfo>, HashSet<String>, Option<String>), AppError> {
        let canonical_path = match fs::canonicalize(path) {
            Ok(c) => c,
            Err(_) => return Ok((Vec::new(), HashSet::new(), None)),
        };
        if !canonical_path.starts_with(canonical_root) {
            return Ok((Vec::new(), HashSet::new(), None));
        }
        if let Ok(meta) = canonical_path.metadata() {
            if meta.len() > MAX_FILE_SIZE {
                return Ok((Vec::new(), HashSet::new(), None));
            }
        }

        let content = match fs::read_to_string(&canonical_path) {
            Ok(c) => c,
            Err(_) => return Ok((Vec::new(), HashSet::new(), None)),
        };

        let mut dependencies = Vec::new();
        let mut frameworks = HashSet::new();
        let mut description = None;

        match manifest_type {
            "package.json" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(desc) = v.get("description").and_then(|d| d.as_str()) {
                        description = Some(desc.to_string());
                    }

                    if let Some(deps) = v.get("dependencies").and_then(|d| d.as_object()) {
                        for (pkg, ver) in deps {
                            dependencies.push(DependencyInfo {
                                name: pkg.clone(),
                                version: ver.as_str().map(String::from),
                                source: "package.json".into(),
                                is_dev: false,
                            });
                            Self::check_js_framework(pkg, &mut frameworks);
                        }
                    }

                    if let Some(dev_deps) = v.get("devDependencies").and_then(|d| d.as_object()) {
                        for (pkg, ver) in dev_deps {
                            dependencies.push(DependencyInfo {
                                name: pkg.clone(),
                                version: ver.as_str().map(String::from),
                                source: "package.json".into(),
                                is_dev: true,
                            });
                            Self::check_js_framework(pkg, &mut frameworks);
                        }
                    }
                }
            }
            "Cargo.toml" => {
                if let Ok(v) = toml::from_str::<toml::Value>(&content) {
                    if let Some(pkg) = v.get("package") {
                        if let Some(desc) = pkg.get("description").and_then(|d| d.as_str()) {
                            description = Some(desc.to_string());
                        }
                    }

                    if let Some(deps) = v.get("dependencies").and_then(|d| d.as_table()) {
                        for (pkg, ver_val) in deps {
                            let ver = match ver_val {
                                toml::Value::String(s) => Some(s.clone()),
                                toml::Value::Table(t) => {
                                    t.get("version").and_then(|v| v.as_str()).map(String::from)
                                }
                                _ => None,
                            };
                            dependencies.push(DependencyInfo {
                                name: pkg.clone(),
                                version: ver,
                                source: "Cargo.toml".into(),
                                is_dev: false,
                            });
                            Self::check_rust_framework(pkg, &mut frameworks);
                        }
                    }

                    if let Some(dev_deps) = v.get("dev-dependencies").and_then(|d| d.as_table()) {
                        for (pkg, ver_val) in dev_deps {
                            let ver = match ver_val {
                                toml::Value::String(s) => Some(s.clone()),
                                toml::Value::Table(t) => {
                                    t.get("version").and_then(|v| v.as_str()).map(String::from)
                                }
                                _ => None,
                            };
                            dependencies.push(DependencyInfo {
                                name: pkg.clone(),
                                version: ver,
                                source: "Cargo.toml".into(),
                                is_dev: true,
                            });
                            Self::check_rust_framework(pkg, &mut frameworks);
                        }
                    }
                }
            }
            "pyproject.toml" => {
                if let Ok(v) = toml::from_str::<toml::Value>(&content) {
                    if let Some(proj) = v.get("project") {
                        if let Some(desc) = proj.get("description").and_then(|d| d.as_str()) {
                            description = Some(desc.to_string());
                        }
                        if let Some(deps) = proj.get("dependencies").and_then(|d| d.as_array()) {
                            for dep_val in deps {
                                if let Some(s) = dep_val.as_str() {
                                    let pkg_name = s
                                        .split(&['=', '>', '<', '~', ';'][..])
                                        .next()
                                        .unwrap_or("")
                                        .trim();
                                    if !pkg_name.is_empty() {
                                        dependencies.push(DependencyInfo {
                                            name: pkg_name.to_string(),
                                            version: None,
                                            source: "pyproject.toml".into(),
                                            is_dev: false,
                                        });
                                        Self::check_python_framework(pkg_name, &mut frameworks);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(poetry) = v.get("tool").and_then(|t| t.get("poetry")) {
                        if description.is_none() {
                            description = poetry
                                .get("description")
                                .and_then(|d| d.as_str())
                                .map(String::from);
                        }
                        if let Some(deps) = poetry.get("dependencies").and_then(|d| d.as_table()) {
                            for (pkg, _) in deps {
                                dependencies.push(DependencyInfo {
                                    name: pkg.clone(),
                                    version: None,
                                    source: "pyproject.toml".into(),
                                    is_dev: false,
                                });
                                Self::check_python_framework(pkg, &mut frameworks);
                            }
                        }
                    }
                }
            }
            "requirements.txt" => {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
                        continue;
                    }
                    let pkg_name = trimmed
                        .split(&['=', '>', '<', '~', ';'][..])
                        .next()
                        .unwrap_or("")
                        .trim();
                    if !pkg_name.is_empty() {
                        dependencies.push(DependencyInfo {
                            name: pkg_name.to_string(),
                            version: None,
                            source: "requirements.txt".into(),
                            is_dev: false,
                        });
                        Self::check_python_framework(pkg_name, &mut frameworks);
                    }
                }
            }
            "go.mod" => {
                let mut in_require = false;
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("module ") {
                        let mod_name = trimmed.strip_prefix("module ").unwrap_or("").trim();
                        description = Some(format!("Go Module: {}", mod_name));
                    } else if trimmed.starts_with("require (") {
                        in_require = true;
                    } else if in_require && trimmed == ")" {
                        in_require = false;
                    } else if in_require || trimmed.starts_with("require ") {
                        let entry = if trimmed.starts_with("require ") {
                            trimmed.strip_prefix("require ").unwrap_or("")
                        } else {
                            trimmed
                        };
                        let parts: Vec<&str> = entry.split_whitespace().collect();
                        if !parts.is_empty() {
                            let pkg = parts[0];
                            let ver = if parts.len() > 1 {
                                Some(parts[1].to_string())
                            } else {
                                None
                            };
                            dependencies.push(DependencyInfo {
                                name: pkg.to_string(),
                                version: ver,
                                source: "go.mod".into(),
                                is_dev: false,
                            });
                            Self::check_go_framework(pkg, &mut frameworks);
                        }
                    }
                }
            }
            "pom.xml" => {
                // Safe string parsing for Maven pom.xml
                let mut in_dependencies = false;
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.contains("<dependencies>") {
                        in_dependencies = true;
                    } else if trimmed.contains("</dependencies>") {
                        in_dependencies = false;
                    } else if in_dependencies {
                        if trimmed.starts_with("<artifactId>") && trimmed.ends_with("</artifactId>")
                        {
                            let current_artifact = trimmed
                                .replace("<artifactId>", "")
                                .replace("</artifactId>", "")
                                .trim()
                                .to_string();
                            dependencies.push(DependencyInfo {
                                name: current_artifact.clone(),
                                version: None,
                                source: "pom.xml".into(),
                                is_dev: false,
                            });
                            Self::check_java_framework(&current_artifact, &mut frameworks);
                        }
                    }
                }
            }
            "Gemfile" => {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("gem ") {
                        let rest = trimmed.strip_prefix("gem ").unwrap_or("").trim();
                        let gem_name = rest
                            .split(&[',', ' '][..])
                            .next()
                            .unwrap_or("")
                            .trim_matches(&['\'', '"', ' '][..]);
                        if !gem_name.is_empty() {
                            dependencies.push(DependencyInfo {
                                name: gem_name.to_string(),
                                version: None,
                                source: "Gemfile".into(),
                                is_dev: false,
                            });
                            Self::check_ruby_framework(gem_name, &mut frameworks);
                        }
                    }
                }
            }
            "composer.json" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(desc) = v.get("description").and_then(|d| d.as_str()) {
                        description = Some(desc.to_string());
                    }
                    if let Some(deps) = v.get("require").and_then(|d| d.as_object()) {
                        for (pkg, ver) in deps {
                            dependencies.push(DependencyInfo {
                                name: pkg.clone(),
                                version: ver.as_str().map(String::from),
                                source: "composer.json".into(),
                                is_dev: false,
                            });
                            Self::check_php_framework(pkg, &mut frameworks);
                        }
                    }
                }
            }
            _ => {}
        }

        Ok((dependencies, frameworks, description))
    }

    fn check_js_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        match pkg {
            "react" | "react-dom" => {
                frameworks.insert("React".into());
            }
            "@tauri-apps/api" => {
                frameworks.insert("Tauri".into());
            }
            "next" => {
                frameworks.insert("Next.js".into());
            }
            "vue" => {
                frameworks.insert("Vue".into());
            }
            "svelte" => {
                frameworks.insert("Svelte".into());
            }
            "express" => {
                frameworks.insert("Express".into());
            }
            "fastify" => {
                frameworks.insert("Fastify".into());
            }
            "tailwindcss" => {
                frameworks.insert("Tailwind CSS".into());
            }
            "vite" => {
                frameworks.insert("Vite".into());
            }
            "electron" => {
                frameworks.insert("Electron".into());
            }
            "vitest" => {
                frameworks.insert("Vitest".into());
            }
            "jest" => {
                frameworks.insert("Jest".into());
            }
            _ => {}
        }
    }

    fn check_rust_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        match pkg {
            "tauri" => {
                frameworks.insert("Tauri".into());
            }
            "axum" => {
                frameworks.insert("Axum".into());
            }
            "actix-web" => {
                frameworks.insert("Actix Web".into());
            }
            "rocket" => {
                frameworks.insert("Rocket".into());
            }
            "tokio" => {
                frameworks.insert("Tokio".into());
            }
            "rusqlite" | "sqlite" => {
                frameworks.insert("SQLite".into());
            }
            "diesel" => {
                frameworks.insert("Diesel".into());
            }
            "sqlx" => {
                frameworks.insert("SQLx".into());
            }
            "serde" => {
                frameworks.insert("Serde".into());
            }
            _ => {}
        }
    }

    fn check_python_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        let lower = pkg.to_lowercase();
        match lower.as_str() {
            "django" => {
                frameworks.insert("Django".into());
            }
            "fastapi" => {
                frameworks.insert("FastAPI".into());
            }
            "flask" => {
                frameworks.insert("Flask".into());
            }
            "sqlalchemy" => {
                frameworks.insert("SQLAlchemy".into());
            }
            "pydantic" => {
                frameworks.insert("Pydantic".into());
            }
            "torch" | "pytorch" => {
                frameworks.insert("PyTorch".into());
            }
            "tensorflow" => {
                frameworks.insert("TensorFlow".into());
            }
            "pandas" => {
                frameworks.insert("Pandas".into());
            }
            _ => {}
        }
    }

    fn check_go_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        if pkg.contains("gin-gonic/gin") {
            frameworks.insert("Gin".into());
        } else if pkg.contains("labstack/echo") {
            frameworks.insert("Echo".into());
        } else if pkg.contains("gorm.io/gorm") {
            frameworks.insert("GORM".into());
        }
    }

    fn check_java_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        let lower = pkg.to_lowercase();
        if lower.contains("spring-boot") {
            frameworks.insert("Spring Boot".into());
        } else if lower.contains("hibernate") {
            frameworks.insert("Hibernate".into());
        } else if lower.contains("junit") {
            frameworks.insert("JUnit".into());
        }
    }

    fn check_ruby_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        match pkg {
            "rails" => {
                frameworks.insert("Ruby on Rails".into());
            }
            "sinatra" => {
                frameworks.insert("Sinatra".into());
            }
            "sidekiq" => {
                frameworks.insert("Sidekiq".into());
            }
            _ => {}
        }
    }

    fn check_php_framework(pkg: &str, frameworks: &mut HashSet<String>) {
        if pkg.contains("laravel") {
            frameworks.insert("Laravel".into());
        } else if pkg.contains("symfony") {
            frameworks.insert("Symfony".into());
        }
    }

    /// Extracts clean summary from README content.
    fn summarize_readme(content: &str) -> String {
        let mut lines = Vec::new();
        for line in content.lines().take(30) {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("# ") || trimmed.starts_with("## ") {
                continue;
            }
            if trimmed.starts_with("![") || trimmed.starts_with("[![") {
                continue; // skip badge / image links
            }
            lines.push(trimmed);
            if lines.len() >= 3 {
                break;
            }
        }

        if lines.is_empty() {
            "Repository contains documentation.".to_string()
        } else {
            lines.join(" ")
        }
    }
}
