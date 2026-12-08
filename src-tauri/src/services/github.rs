use crate::credentials::{CredentialStore, KEY_GITHUB_PAT};
use crate::db::repositories::{CreateFindingInput, CreateProposalInput};
use crate::error::AppError;
use crate::services::repo_scanner::{CommitSummary, LanguageStat, RepoScanOutput};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use std::time::Duration;

pub struct GitHubService;

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct GitHubRepoResponse {
    name: String,
    full_name: String,
    description: Option<String>,
    default_branch: Option<String>,
    language: Option<String>,
    topics: Option<Vec<String>>,
    stargazers_count: Option<i64>,
    open_issues_count: Option<i64>,
    pushed_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubCommitResponse {
    sha: String,
    commit: GitHubCommitDetails,
}

#[derive(Debug, Deserialize)]
struct GitHubCommitDetails {
    author: Option<GitHubCommitAuthor>,
    message: String,
}

#[derive(Debug, Deserialize)]
struct GitHubCommitAuthor {
    name: Option<String>,
    email: Option<String>,
    date: Option<String>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct GitHubReadmeResponse {
    content: Option<String>,
    encoding: Option<String>,
}

impl GitHubService {
    fn build_client() -> Result<reqwest::Client, AppError> {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| AppError::System(format!("Failed to build HTTP client: {}", e)))
    }

    #[allow(dead_code)]
    fn build_headers() -> Result<HeaderMap, AppError> {
        Self::build_headers_with_optional_token(None)
    }

    fn build_headers_with_optional_token(
        override_token: Option<&str>,
    ) -> Result<HeaderMap, AppError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("PersonalDesktopHub-Scanner/1.0"),
        );
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github.v3+json"),
        );

        let token_opt = match override_token {
            Some(t) => Some(t.to_string()),
            None => CredentialStore::get_secret(KEY_GITHUB_PAT).ok().flatten(),
        };

        if let Some(pat) = token_opt {
            let token = pat.trim();
            if !token.is_empty() {
                if let Ok(mut val) = HeaderValue::from_str(&format!("Bearer {}", token)) {
                    val.set_sensitive(true);
                    headers.insert(AUTHORIZATION, val);
                }
            }
        }

        Ok(headers)
    }

    /// Validates a GitHub owner or repository name segment to prevent URL path traversal
    fn validate_github_segment(segment: &str, label: &str) -> Result<(), AppError> {
        let s = segment.trim();
        if s.is_empty()
            || s == "."
            || s == ".."
            || !s
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            return Err(AppError::Validation(format!(
                "Invalid GitHub {} identifier: '{}'",
                label, segment
            )));
        }
        Ok(())
    }

    /// Checks rate limits from GitHub response headers (only rejects when status is 403/429)
    fn check_rate_limit(resp: &reqwest::Response) -> Result<(), AppError> {
        let status = resp.status();
        if status != reqwest::StatusCode::FORBIDDEN
            && status != reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            return Ok(());
        }
        if let Some(remaining) = resp.headers().get("x-ratelimit-remaining") {
            if let Ok(rem_str) = remaining.to_str() {
                if let Ok(rem_count) = rem_str.parse::<u64>() {
                    if rem_count == 0 {
                        let reset_time = resp
                            .headers()
                            .get("x-ratelimit-reset")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse::<i64>().ok())
                            .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                            .map(|dt| dt.to_rfc3339())
                            .unwrap_or_else(|| "soon".to_string());

                        return Err(AppError::Validation(format!(
                            "GitHub API rate limit exceeded. Resets at UTC {}",
                            reset_time
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    pub async fn scan_github_repository(
        repository_id: &str,
        owner: &str,
        repo: &str,
        linked_projects: &[String],
    ) -> Result<RepoScanOutput, AppError> {
        Self::scan_github_repository_with_options(
            "https://api.github.com",
            None,
            repository_id,
            owner,
            repo,
            linked_projects,
        )
        .await
    }

    pub async fn scan_github_repository_with_base_url(
        base_url: &str,
        repository_id: &str,
        owner: &str,
        repo: &str,
        linked_projects: &[String],
    ) -> Result<RepoScanOutput, AppError> {
        Self::scan_github_repository_with_options(
            base_url,
            None,
            repository_id,
            owner,
            repo,
            linked_projects,
        )
        .await
    }

    pub async fn scan_github_repository_with_options(
        base_url: &str,
        override_token: Option<&str>,
        repository_id: &str,
        owner: &str,
        repo: &str,
        linked_projects: &[String],
    ) -> Result<RepoScanOutput, AppError> {
        Self::validate_github_segment(owner, "owner")?;
        Self::validate_github_segment(repo, "repo")?;

        let client = Self::build_client()?;
        let headers = Self::build_headers_with_optional_token(override_token)?;

        let clean_base = base_url.trim_end_matches('/');

        // 1. Fetch Repository Details
        let repo_url = format!("{}/repos/{}/{}", clean_base, owner, repo);
        let resp = client
            .get(&repo_url)
            .headers(headers.clone())
            .send()
            .await
            .map_err(|e| {
                AppError::System(format!("Network error fetching GitHub repository: {}", e))
            })?;

        Self::check_rate_limit(&resp)?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(AppError::NotFound(format!(
                "GitHub repository '{}/{}' not found or private without token",
                owner, repo
            )));
        } else if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(AppError::Validation(
                "GitHub authentication failed. Check GitHub PAT in settings.".into(),
            ));
        } else if !resp.status().is_success() {
            return Err(AppError::System(format!(
                "GitHub API returned error: HTTP {}",
                resp.status()
            )));
        }

        let repo_data = resp.json::<GitHubRepoResponse>().await.map_err(|e| {
            AppError::System(format!("Failed to parse GitHub repository response: {}", e))
        })?;

        let default_branch = repo_data
            .default_branch
            .unwrap_or_else(|| "main".to_string());
        let description = repo_data.description;

        // 2. Fetch Latest Commit
        let commit_url = format!(
            "{}/repos/{}/{}/commits/{}",
            clean_base, owner, repo, default_branch
        );
        let mut latest_commit_hash = None;
        let mut recent_commits = Vec::new();

        if let Ok(c_resp) = client
            .get(&commit_url)
            .headers(headers.clone())
            .send()
            .await
        {
            if c_resp.status().is_success() {
                if let Ok(c_data) = c_resp.json::<GitHubCommitResponse>().await {
                    latest_commit_hash = Some(c_data.sha.clone());
                    let author = c_data.commit.author.unwrap_or(GitHubCommitAuthor {
                        name: Some("Unknown".into()),
                        email: None,
                        date: None,
                    });
                    recent_commits.push(CommitSummary {
                        hash: c_data.sha,
                        author_name: author.name.unwrap_or_default(),
                        author_email: author.email.unwrap_or_default(),
                        date: author.date.unwrap_or_default(),
                        message: c_data
                            .commit
                            .message
                            .lines()
                            .next()
                            .unwrap_or("")
                            .to_string(),
                    });
                }
            }
        }

        // 3. Fetch README
        let readme_url = format!("{}/repos/{}/{}/readme", clean_base, owner, repo);
        let mut readme_summary = None;
        if let Ok(rm_resp) = client
            .get(&readme_url)
            .headers(headers.clone())
            .send()
            .await
        {
            if rm_resp.status().is_success() {
                if let Ok(rm_data) = rm_resp.json::<GitHubReadmeResponse>().await {
                    if let Some(content_b64) = rm_data.content {
                        let clean_b64 = content_b64.replace('\n', "").replace('\r', "");
                        if let Ok(bytes) = base64_decode(&clean_b64) {
                            if let Ok(text) = String::from_utf8(bytes) {
                                let lines: Vec<&str> = text
                                    .lines()
                                    .map(str::trim)
                                    .filter(|l| {
                                        !l.is_empty() && !l.starts_with('#') && !l.starts_with("![")
                                    })
                                    .take(3)
                                    .collect();
                                if !lines.is_empty() {
                                    readme_summary = Some(lines.join(" "));
                                }
                            }
                        }
                    }
                }
            }
        }

        // 4. Languages and Frameworks from topics & primary language
        let mut detected_languages = Vec::new();
        if let Some(ref lang) = repo_data.language {
            detected_languages.push(LanguageStat {
                language: lang.clone(),
                file_count: 1,
                percentage: 100.0,
            });
        }

        let mut detected_frameworks = Vec::new();
        if let Some(topics) = repo_data.topics {
            for t in topics {
                let clean = t.trim().to_lowercase();
                match clean.as_str() {
                    "react" => detected_frameworks.push("React".into()),
                    "tauri" => detected_frameworks.push("Tauri".into()),
                    "vue" => detected_frameworks.push("Vue".into()),
                    "nextjs" | "next" => detected_frameworks.push("Next.js".into()),
                    "fastapi" => detected_frameworks.push("FastAPI".into()),
                    "django" => detected_frameworks.push("Django".into()),
                    "rust" => detected_frameworks.push("Rust".into()),
                    "typescript" => detected_frameworks.push("TypeScript".into()),
                    "python" => detected_frameworks.push("Python".into()),
                    _ => {}
                }
            }
        }
        if let Some(ref l) = repo_data.language {
            if !detected_frameworks.contains(l) {
                detected_frameworks.push(l.clone());
            }
        }
        detected_frameworks.sort();
        detected_frameworks.dedup();

        // 5. Findings
        let mut findings = Vec::new();
        findings.push(CreateFindingInput {
            scan_id: String::new(),
            repository_id: repository_id.to_string(),
            finding_type: "tech_stack".into(),
            title: "GitHub Repository Metadata".into(),
            description: Some(format!(
                "Primary Language: {}. Frameworks/Topics: {}. Stars: {}.",
                repo_data.language.as_deref().unwrap_or("None"),
                detected_frameworks.join(", "),
                repo_data.stargazers_count.unwrap_or(0)
            )),
            file_path: None,
            snippet: None,
            confidence: 1.0,
        });

        if let Some(ref summary) = readme_summary {
            findings.push(CreateFindingInput {
                scan_id: String::new(),
                repository_id: repository_id.to_string(),
                finding_type: "documentation".into(),
                title: "GitHub Repository Readme".into(),
                description: Some(summary.clone()),
                file_path: Some("README.md".into()),
                snippet: None,
                confidence: 1.0,
            });
        }

        // 6. Proposals
        let mut proposals = Vec::new();
        let proposed_desc = description
            .clone()
            .or_else(|| readme_summary.clone())
            .unwrap_or_default();
        let tech_stack_str = detected_frameworks.join(", ");

        for pid in linked_projects {
            if !tech_stack_str.is_empty() {
                proposals.push(CreateProposalInput {
                    project_id: pid.clone(),
                    repository_id: repository_id.to_string(),
                    scan_id: String::new(),
                    proposal_type: "tech_stack".into(),
                    current_value: None,
                    proposed_value: tech_stack_str.clone(),
                    evidence_summary: "Derived from GitHub repository language and topic tags"
                        .into(),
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
                    evidence_summary: "Extracted from GitHub repository description / README"
                        .into(),
                });
            }
        }

        Ok(RepoScanOutput {
            repository_id: repository_id.to_string(),
            commit_hash: latest_commit_hash,
            branch: Some(default_branch.clone()),
            default_branch,
            detected_languages,
            detected_frameworks,
            detected_dependencies: Vec::new(),
            readme_summary,
            inferred_capabilities: Vec::new(),
            file_count: 0,
            loc_estimate: 0,
            scan_duration_ms: 0,
            recent_commits,
            findings,
            proposals,
        })
    }
}

fn base64_decode(input: &str) -> Result<Vec<u8>, AppError> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut map = [0xFFu8; 256];
    for (i, &b) in TABLE.iter().enumerate() {
        map[b as usize] = i as u8;
    }

    let clean = input.trim_end_matches('=');
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0;

    for &b in clean.as_bytes() {
        let val = map[b as usize];
        if val == 0xFF {
            continue;
        }
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }

    Ok(out)
}
