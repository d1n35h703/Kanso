use crate::credentials::{CredentialStore, KEY_GITHUB_PAT};
use crate::db::repositories::{
    delete_repository, get_linked_projects, get_repository, link_project_repository,
    list_due_repositories, list_findings, list_project_repositories, list_proposals,
    list_repositories, list_scans, register_repository, review_proposal, save_scan,
    unlink_project_repository, update_repository_status, ProfileProposalRecord,
    RegisterRepositoryInput, RepositoryFindingRecord, RepositoryRecord, RepositoryScanRecord,
    SaveScanInput,
};
use crate::services::github::GitHubService;
use crate::services::repo_scanner::{LocalRepoScanner, RepoScanOutput};
use crate::state::AppState;
use serde_json::to_string;
use tauri::State;

// ============================================================================
// Repository Registration & Listing Commands
// ============================================================================

#[tauri::command]
pub async fn register_repository_cmd(
    state: State<'_, AppState>,
    input: RegisterRepositoryInput,
) -> Result<RepositoryRecord, String> {
    // Perform filesystem canonicalization & git inspection BEFORE acquiring the DB Mutex
    let mut sanitized_input = input.clone();
    if sanitized_input.repo_type == "local" {
        if let Some(path) = sanitized_input.local_path.clone() {
            let canonical_str = tokio::task::spawn_blocking(move || {
                let canonical =
                    LocalRepoScanner::canonicalize_root(&path).map_err(|e| e.to_string())?;
                LocalRepoScanner::inspect_git(&canonical).map_err(|e| e.to_string())?;
                Ok::<String, String>(canonical.to_string_lossy().to_string())
            })
            .await
            .map_err(|e| format!("Repository inspection task failed: {}", e))??;
            sanitized_input.local_path = Some(canonical_str);
        }
    }

    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    register_repository(db.connection_mut(), sanitized_input).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_repository_cmd(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<RepositoryRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    get_repository(db.connection(), &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_repositories_cmd(state: State<'_, AppState>) -> Result<Vec<RepositoryRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_repositories(db.connection()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_repository_cmd(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    delete_repository(db.connection(), &id).map_err(|e| e.to_string())
}

// ============================================================================
// Project-Repository Junction Commands
// ============================================================================

#[tauri::command]
pub fn link_project_repository_cmd(
    state: State<'_, AppState>,
    project_id: String,
    repository_id: String,
    relationship_type: Option<String>,
) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    link_project_repository(
        db.connection(),
        &project_id,
        &repository_id,
        relationship_type.as_deref(),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn unlink_project_repository_cmd(
    state: State<'_, AppState>,
    project_id: String,
    repository_id: String,
) -> Result<bool, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    unlink_project_repository(db.connection(), &project_id, &repository_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_project_repositories_cmd(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<RepositoryRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_project_repositories(db.connection(), &project_id).map_err(|e| e.to_string())
}

// ============================================================================
// Scanning Commands
// ============================================================================

#[tauri::command]
pub async fn scan_local_repository_cmd(
    state: State<'_, AppState>,
    repository_id: String,
) -> Result<RepositoryScanRecord, String> {
    let (local_path, linked_projects) = {
        let db = state
            .db
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let repo = get_repository(db.connection(), &repository_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Repository not found: {}", repository_id))?;

        if repo.repo_type != "local" {
            return Err("Repository is not a local repository".into());
        }

        let path = repo
            .local_path
            .ok_or_else(|| "Local path is not set on repository".to_string())?;

        let projects =
            get_linked_projects(db.connection(), &repository_id).map_err(|e| e.to_string())?;

        update_repository_status(db.connection(), &repository_id, "scanning", None, None)
            .map_err(|e| e.to_string())?;

        (path, projects)
    };

    let repo_id_for_scan = repository_id.clone();
    let scan_res = tokio::task::spawn_blocking(move || {
        LocalRepoScanner::scan(&repo_id_for_scan, &local_path, &linked_projects)
    })
    .await
    .map_err(|e| format!("Repository scan task failed: {}", e))?;

    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;

    match scan_res {
        Ok(scan_output) => persist_scan_output(db.connection_mut(), &scan_output),
        Err(err) => {
            let err_msg = err.to_string();
            let _ = update_repository_status(
                db.connection(),
                &repository_id,
                "failed",
                None,
                Some(&err_msg),
            );
            Err(err_msg)
        }
    }
}

#[tauri::command]
pub async fn scan_github_repository_cmd(
    state: State<'_, AppState>,
    repository_id: String,
) -> Result<RepositoryScanRecord, String> {
    let (owner, repo, linked_projects) = {
        let db = state
            .db
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        let repo = get_repository(db.connection(), &repository_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Repository not found: {}", repository_id))?;

        if repo.repo_type != "github" {
            return Err("Repository is not a GitHub repository".into());
        }

        let owner = repo
            .github_owner
            .ok_or_else(|| "GitHub owner is not set on repository".to_string())?;
        let r_name = repo
            .github_repo
            .ok_or_else(|| "GitHub repo is not set on repository".to_string())?;

        let projects =
            get_linked_projects(db.connection(), &repository_id).map_err(|e| e.to_string())?;

        update_repository_status(db.connection(), &repository_id, "scanning", None, None)
            .map_err(|e| e.to_string())?;

        (owner, r_name, projects)
    };

    let scan_res =
        GitHubService::scan_github_repository(&repository_id, &owner, &repo, &linked_projects)
            .await;

    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;

    match scan_res {
        Ok(scan_output) => persist_scan_output(db.connection_mut(), &scan_output),
        Err(err) => {
            let err_msg = err.to_string();
            let _ = update_repository_status(
                db.connection(),
                &repository_id,
                "failed",
                None,
                Some(&err_msg),
            );
            Err(err_msg)
        }
    }
}

#[tauri::command]
pub async fn check_and_run_due_scans_cmd(state: State<'_, AppState>) -> Result<usize, String> {
    let due_repos = {
        let db = state
            .db
            .lock()
            .map_err(|_| "Database lock poisoned".to_string())?;
        list_due_repositories(db.connection()).map_err(|e| e.to_string())?
    };

    let mut count = 0;
    for repo in due_repos {
        if repo.repo_type == "local" {
            if let Some(ref path) = repo.local_path {
                let projects = {
                    let db = state
                        .db
                        .lock()
                        .map_err(|_| "Database lock poisoned".to_string())?;
                    get_linked_projects(db.connection(), &repo.id).unwrap_or_default()
                };
                let repo_id = repo.id.clone();
                let scan_path = path.clone();
                let scan_res = tokio::task::spawn_blocking(move || {
                    LocalRepoScanner::scan(&repo_id, &scan_path, &projects)
                })
                .await
                .map_err(|e| format!("Due scan task failed: {}", e))?;
                match scan_res {
                    Ok(scan_output) => {
                        let mut db = state
                            .db
                            .lock()
                            .map_err(|_| "Database lock poisoned".to_string())?;
                        if persist_scan_output(db.connection_mut(), &scan_output).is_ok() {
                            count += 1;
                        } else {
                            let _ = update_repository_status(
                                db.connection(),
                                &repo.id,
                                "failed",
                                None,
                                Some("Failed to persist scan output"),
                            );
                        }
                    }
                    Err(e) => {
                        if let Ok(db) = state.db.lock() {
                            let _ = update_repository_status(
                                db.connection(),
                                &repo.id,
                                "failed",
                                None,
                                Some(&e.to_string()),
                            );
                        }
                    }
                }
            }
        }
    }

    Ok(count)
}

fn persist_scan_output(
    conn: &mut rusqlite::Connection,
    scan_output: &RepoScanOutput,
) -> Result<RepositoryScanRecord, String> {
    let languages_json = to_string(&scan_output.detected_languages).ok();
    let frameworks_json = to_string(&scan_output.detected_frameworks).ok();
    let dependencies_json = to_string(&scan_output.detected_dependencies).ok();
    let capabilities_json = to_string(&scan_output.inferred_capabilities).ok();

    let scan_input = SaveScanInput {
        repository_id: scan_output.repository_id.clone(),
        commit_hash: scan_output.commit_hash.clone(),
        branch: scan_output.branch.clone(),
        detected_languages: languages_json,
        detected_frameworks: frameworks_json,
        detected_dependencies: dependencies_json,
        readme_summary: scan_output.readme_summary.clone(),
        inferred_capabilities: capabilities_json,
        file_count: scan_output.file_count,
        loc_estimate: scan_output.loc_estimate,
        scan_duration_ms: scan_output.scan_duration_ms,
    };

    save_scan(
        conn,
        scan_input,
        &scan_output.findings,
        &scan_output.proposals,
    )
    .map_err(|e| e.to_string())
}

// ============================================================================
// Scans, Findings, Proposals Query Commands
// ============================================================================

#[tauri::command]
pub fn list_repository_scans_cmd(
    state: State<'_, AppState>,
    repository_id: String,
) -> Result<Vec<RepositoryScanRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_scans(db.connection(), &repository_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_repository_findings_cmd(
    state: State<'_, AppState>,
    repository_id: String,
) -> Result<Vec<RepositoryFindingRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_findings(db.connection(), &repository_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_profile_proposals_cmd(
    state: State<'_, AppState>,
    project_id: Option<String>,
    repository_id: Option<String>,
) -> Result<Vec<ProfileProposalRecord>, String> {
    let db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    list_proposals(
        db.connection(),
        project_id.as_deref(),
        repository_id.as_deref(),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn review_profile_proposal_cmd(
    state: State<'_, AppState>,
    proposal_id: String,
    approved: bool,
) -> Result<ProfileProposalRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    review_proposal(db.connection_mut(), &proposal_id, approved).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_profile_proposal_cmd(
    state: State<'_, AppState>,
    input: crate::db::repositories::CreateProposalInput,
) -> Result<ProfileProposalRecord, String> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| "Database lock poisoned".to_string())?;
    crate::db::repositories::create_proposal(db.connection_mut(), input).map_err(|e| e.to_string())
}

// ============================================================================
// GitHub Keyring PAT Commands
// ============================================================================

#[tauri::command]
pub fn set_github_pat_cmd(token: String) -> Result<(), String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err("GitHub token cannot be empty".into());
    }
    CredentialStore::set_secret(KEY_GITHUB_PAT, trimmed).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_github_pat_status_cmd() -> Result<bool, String> {
    let status = CredentialStore::get_secret(KEY_GITHUB_PAT).map_err(|e| e.to_string())?;
    Ok(status.is_some())
}

#[tauri::command]
pub fn delete_github_pat_cmd() -> Result<(), String> {
    CredentialStore::delete_secret(KEY_GITHUB_PAT).map_err(|e| e.to_string())
}
