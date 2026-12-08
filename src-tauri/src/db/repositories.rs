use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ============================================================================
// Record Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryRecord {
    pub id: String,
    pub name: String,
    pub repo_type: String,
    pub local_path: Option<String>,
    pub github_owner: Option<String>,
    pub github_repo: Option<String>,
    pub default_branch: String,
    pub last_scanned_at: Option<String>,
    pub scan_status: String,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRepositoryInput {
    pub name: String,
    pub repo_type: String,
    pub local_path: Option<String>,
    pub github_owner: Option<String>,
    pub github_repo: Option<String>,
    pub default_branch: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryScanRecord {
    pub id: String,
    pub repository_id: String,
    pub commit_hash: Option<String>,
    pub branch: Option<String>,
    pub detected_languages: Option<String>,
    pub detected_frameworks: Option<String>,
    pub detected_dependencies: Option<String>,
    pub readme_summary: Option<String>,
    pub inferred_capabilities: Option<String>,
    pub file_count: i64,
    pub loc_estimate: i64,
    pub scan_duration_ms: i64,
    pub scanned_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryFindingRecord {
    pub id: String,
    pub scan_id: String,
    pub repository_id: String,
    pub finding_type: String,
    pub title: String,
    pub description: Option<String>,
    pub file_path: Option<String>,
    pub snippet: Option<String>,
    pub confidence: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileProposalRecord {
    pub id: String,
    pub project_id: String,
    pub repository_id: String,
    pub scan_id: String,
    pub proposal_type: String,
    pub current_value: Option<String>,
    pub proposed_value: String,
    pub evidence_summary: String,
    pub status: String,
    pub reviewed_at: Option<String>,
    pub created_at: String,
}

// ============================================================================
// Repository CRUD
// ============================================================================

pub const VALID_REPO_TYPES: &[&str] = &["local", "github"];
pub const VALID_SCAN_STATUSES: &[&str] = &["unscanned", "scanning", "scanned", "failed"];

pub fn register_repository(
    conn: &mut Connection,
    input: RegisterRepositoryInput,
) -> Result<RepositoryRecord, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Validation(
            "Repository name cannot be empty".into(),
        ));
    }

    let repo_type = input.repo_type.trim().to_lowercase();
    if !VALID_REPO_TYPES.contains(&repo_type.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid repo_type: {}. Allowed: {:?}",
            repo_type, VALID_REPO_TYPES
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let default_branch = input.default_branch.unwrap_or_else(|| "main".to_string());

    let (local_path, github_owner, github_repo) = match repo_type.as_str() {
        "local" => {
            let path = input
                .local_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::Validation("local_path is required for local repositories".into())
                })?;
            (Some(path.to_string()), None, None)
        }
        "github" => {
            let owner = input
                .github_owner
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::Validation("github_owner is required for github repositories".into())
                })?;
            let repo = input
                .github_repo
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::Validation("github_repo is required for github repositories".into())
                })?;
            (None, Some(owner.to_string()), Some(repo.to_string()))
        }
        _ => unreachable!(),
    };

    let tx = conn.transaction()?;

    tx.execute(
        r#"
        INSERT INTO repositories (
            id, name, repo_type, local_path, github_owner, github_repo,
            default_branch, last_scanned_at, scan_status, error_message,
            created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, NULL, 'unscanned', NULL,
            ?8, ?8
        )
        "#,
        params![
            id,
            name,
            repo_type,
            local_path,
            github_owner,
            github_repo,
            default_branch,
            now,
        ],
    )?;

    if let Some(project_id) = input.project_id {
        tx.execute(
            r#"
            INSERT OR IGNORE INTO project_repositories (project_id, repository_id, relationship_type)
            VALUES (?1, ?2, 'primary')
            "#,
            params![project_id, id],
        )?;
    }

    tx.commit()?;

    get_repository_record(conn, &id)
}

pub fn get_repository_record(conn: &Connection, id: &str) -> Result<RepositoryRecord, AppError> {
    conn.query_row(
        r#"
        SELECT
            id, name, repo_type, local_path, github_owner, github_repo,
            default_branch, last_scanned_at, scan_status, error_message,
            created_at, updated_at
        FROM repositories WHERE id = ?1
        "#,
        params![id],
        |row| {
            Ok(RepositoryRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                repo_type: row.get(2)?,
                local_path: row.get(3)?,
                github_owner: row.get(4)?,
                github_repo: row.get(5)?,
                default_branch: row.get(6)?,
                last_scanned_at: row.get(7)?,
                scan_status: row.get(8)?,
                error_message: row.get(9)?,
                created_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound(format!("Repository not found: {}", id)))
}

pub fn get_repository(conn: &Connection, id: &str) -> Result<Option<RepositoryRecord>, AppError> {
    match get_repository_record(conn, id) {
        Ok(r) => Ok(Some(r)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn get_repository_by_path(
    conn: &Connection,
    local_path: &str,
) -> Result<Option<RepositoryRecord>, AppError> {
    conn.query_row(
        r#"
        SELECT
            id, name, repo_type, local_path, github_owner, github_repo,
            default_branch, last_scanned_at, scan_status, error_message,
            created_at, updated_at
        FROM repositories WHERE local_path = ?1
        "#,
        params![local_path],
        |row| {
            Ok(RepositoryRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                repo_type: row.get(2)?,
                local_path: row.get(3)?,
                github_owner: row.get(4)?,
                github_repo: row.get(5)?,
                default_branch: row.get(6)?,
                last_scanned_at: row.get(7)?,
                scan_status: row.get(8)?,
                error_message: row.get(9)?,
                created_at: row.get(10)?,
                updated_at: row.get(11)?,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

pub fn list_repositories(conn: &Connection) -> Result<Vec<RepositoryRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, name, repo_type, local_path, github_owner, github_repo,
            default_branch, last_scanned_at, scan_status, error_message,
            created_at, updated_at
        FROM repositories
        ORDER BY updated_at DESC
        "#,
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(RepositoryRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            repo_type: row.get(2)?,
            local_path: row.get(3)?,
            github_owner: row.get(4)?,
            github_repo: row.get(5)?,
            default_branch: row.get(6)?,
            last_scanned_at: row.get(7)?,
            scan_status: row.get(8)?,
            error_message: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    })?;

    let mut repos = Vec::new();
    for r in rows {
        repos.push(r?);
    }
    Ok(repos)
}

pub fn update_repository_status(
    conn: &Connection,
    id: &str,
    status: &str,
    last_scanned_at: Option<&str>,
    error_message: Option<&str>,
) -> Result<(), AppError> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        r#"
        UPDATE repositories SET
            scan_status = ?1,
            last_scanned_at = COALESCE(?2, last_scanned_at),
            error_message = ?3,
            updated_at = ?4
        WHERE id = ?5
        "#,
        params![status, last_scanned_at, error_message, now, id],
    )?;
    Ok(())
}

pub fn delete_repository(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let count = conn.execute("DELETE FROM repositories WHERE id = ?1", params![id])?;
    Ok(count > 0)
}

// ============================================================================
// Project-Repository Junctions
// ============================================================================

pub fn link_project_repository(
    conn: &Connection,
    project_id: &str,
    repository_id: &str,
    relationship_type: Option<&str>,
) -> Result<bool, AppError> {
    let rel_type = relationship_type.unwrap_or("primary");
    let count = conn.execute(
        r#"
        INSERT INTO project_repositories (project_id, repository_id, relationship_type)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(project_id, repository_id) DO UPDATE SET relationship_type = excluded.relationship_type
        "#,
        params![project_id, repository_id, rel_type],
    )?;
    Ok(count > 0)
}

pub fn unlink_project_repository(
    conn: &Connection,
    project_id: &str,
    repository_id: &str,
) -> Result<bool, AppError> {
    let count = conn.execute(
        "DELETE FROM project_repositories WHERE project_id = ?1 AND repository_id = ?2",
        params![project_id, repository_id],
    )?;
    Ok(count > 0)
}

pub fn list_project_repositories(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<RepositoryRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            r.id, r.name, r.repo_type, r.local_path, r.github_owner, r.github_repo,
            r.default_branch, r.last_scanned_at, r.scan_status, r.error_message,
            r.created_at, r.updated_at
        FROM repositories r
        JOIN project_repositories pr ON pr.repository_id = r.id
        WHERE pr.project_id = ?1
        ORDER BY r.name ASC
        "#,
    )?;

    let rows = stmt.query_map([project_id], |row| {
        Ok(RepositoryRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            repo_type: row.get(2)?,
            local_path: row.get(3)?,
            github_owner: row.get(4)?,
            github_repo: row.get(5)?,
            default_branch: row.get(6)?,
            last_scanned_at: row.get(7)?,
            scan_status: row.get(8)?,
            error_message: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    })?;

    let mut repos = Vec::new();
    for r in rows {
        repos.push(r?);
    }
    Ok(repos)
}

pub fn get_linked_projects(
    conn: &Connection,
    repository_id: &str,
) -> Result<Vec<String>, AppError> {
    let mut stmt =
        conn.prepare("SELECT project_id FROM project_repositories WHERE repository_id = ?1")?;
    let rows = stmt.query_map([repository_id], |row| row.get(0))?;
    let mut pids = Vec::new();
    for p in rows {
        pids.push(p?);
    }
    Ok(pids)
}

// ============================================================================
// Scans, Findings, Proposals Persistence
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SaveScanInput {
    pub repository_id: String,
    pub commit_hash: Option<String>,
    pub branch: Option<String>,
    pub detected_languages: Option<String>,
    pub detected_frameworks: Option<String>,
    pub detected_dependencies: Option<String>,
    pub readme_summary: Option<String>,
    pub inferred_capabilities: Option<String>,
    pub file_count: i64,
    pub loc_estimate: i64,
    pub scan_duration_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFindingInput {
    pub scan_id: String,
    pub repository_id: String,
    pub finding_type: String,
    pub title: String,
    pub description: Option<String>,
    pub file_path: Option<String>,
    pub snippet: Option<String>,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProposalInput {
    pub project_id: String,
    pub repository_id: String,
    pub scan_id: String,
    pub proposal_type: String,
    pub current_value: Option<String>,
    pub proposed_value: String,
    pub evidence_summary: String,
}

pub fn save_scan(
    conn: &mut Connection,
    input: SaveScanInput,
    findings: &[CreateFindingInput],
    proposals: &[CreateProposalInput],
) -> Result<RepositoryScanRecord, AppError> {
    let scan_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;

    tx.execute(
        r#"
        INSERT INTO repository_scans (
            id, repository_id, commit_hash, branch, detected_languages,
            detected_frameworks, detected_dependencies, readme_summary,
            inferred_capabilities, file_count, loc_estimate, scan_duration_ms,
            scanned_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13
        )
        "#,
        params![
            scan_id,
            input.repository_id,
            input.commit_hash,
            input.branch,
            input.detected_languages,
            input.detected_frameworks,
            input.detected_dependencies,
            input.readme_summary,
            input.inferred_capabilities,
            input.file_count,
            input.loc_estimate,
            input.scan_duration_ms,
            now,
        ],
    )?;

    for f in findings {
        let f_id = Uuid::new_v4().to_string();
        tx.execute(
            r#"
            INSERT INTO repository_findings (
                id, scan_id, repository_id, finding_type, title,
                description, file_path, snippet, confidence, created_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10
            )
            "#,
            params![
                f_id,
                scan_id,
                f.repository_id,
                f.finding_type,
                f.title,
                f.description,
                f.file_path,
                f.snippet,
                f.confidence,
                now,
            ],
        )?;
    }

    for p in proposals {
        let p_id = Uuid::new_v4().to_string();
        tx.execute(
            r#"
            INSERT INTO profile_update_proposals (
                id, project_id, repository_id, scan_id, proposal_type,
                current_value, proposed_value, evidence_summary, status,
                reviewed_at, created_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', NULL, ?9
            )
            "#,
            params![
                p_id,
                p.project_id,
                p.repository_id,
                scan_id,
                p.proposal_type,
                p.current_value,
                p.proposed_value,
                p.evidence_summary,
                now,
            ],
        )?;
    }

    // Update repository record
    tx.execute(
        r#"
        UPDATE repositories SET
            last_scanned_at = ?1,
            scan_status = 'scanned',
            error_message = NULL,
            updated_at = ?1
        WHERE id = ?2
        "#,
        params![now, input.repository_id],
    )?;

    tx.commit()?;

    Ok(RepositoryScanRecord {
        id: scan_id,
        repository_id: input.repository_id,
        commit_hash: input.commit_hash,
        branch: input.branch,
        detected_languages: input.detected_languages,
        detected_frameworks: input.detected_frameworks,
        detected_dependencies: input.detected_dependencies,
        readme_summary: input.readme_summary,
        inferred_capabilities: input.inferred_capabilities,
        file_count: input.file_count,
        loc_estimate: input.loc_estimate,
        scan_duration_ms: input.scan_duration_ms,
        scanned_at: now,
    })
}

pub fn list_scans(
    conn: &Connection,
    repository_id: &str,
) -> Result<Vec<RepositoryScanRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, repository_id, commit_hash, branch, detected_languages,
            detected_frameworks, detected_dependencies, readme_summary,
            inferred_capabilities, file_count, loc_estimate, scan_duration_ms,
            scanned_at
        FROM repository_scans
        WHERE repository_id = ?1
        ORDER BY scanned_at DESC
        "#,
    )?;

    let rows = stmt.query_map([repository_id], |row| {
        Ok(RepositoryScanRecord {
            id: row.get(0)?,
            repository_id: row.get(1)?,
            commit_hash: row.get(2)?,
            branch: row.get(3)?,
            detected_languages: row.get(4)?,
            detected_frameworks: row.get(5)?,
            detected_dependencies: row.get(6)?,
            readme_summary: row.get(7)?,
            inferred_capabilities: row.get(8)?,
            file_count: row.get(9)?,
            loc_estimate: row.get(10)?,
            scan_duration_ms: row.get(11)?,
            scanned_at: row.get(12)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn list_findings(
    conn: &Connection,
    repository_id: &str,
) -> Result<Vec<RepositoryFindingRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, scan_id, repository_id, finding_type, title,
            description, file_path, snippet, confidence, created_at
        FROM repository_findings
        WHERE repository_id = ?1
        ORDER BY created_at DESC
        "#,
    )?;

    let rows = stmt.query_map([repository_id], |row| {
        Ok(RepositoryFindingRecord {
            id: row.get(0)?,
            scan_id: row.get(1)?,
            repository_id: row.get(2)?,
            finding_type: row.get(3)?,
            title: row.get(4)?,
            description: row.get(5)?,
            file_path: row.get(6)?,
            snippet: row.get(7)?,
            confidence: row.get(8)?,
            created_at: row.get(9)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn list_proposals(
    conn: &Connection,
    project_id: Option<&str>,
    repository_id: Option<&str>,
) -> Result<Vec<ProfileProposalRecord>, AppError> {
    let mut query = String::from(
        r#"
        SELECT
            id, project_id, repository_id, scan_id, proposal_type,
            current_value, proposed_value, evidence_summary, status,
            reviewed_at, created_at
        FROM profile_update_proposals
        WHERE 1=1
        "#,
    );

    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(pid) = project_id {
        query.push_str(" AND project_id = ?");
        params_vec.push(Box::new(pid.to_string()));
    }
    if let Some(rid) = repository_id {
        query.push_str(" AND repository_id = ?");
        params_vec.push(Box::new(rid.to_string()));
    }

    query.push_str(" ORDER BY created_at DESC");

    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
    let mut stmt = conn.prepare(&query)?;
    let rows = stmt.query_map(params_slice.as_slice(), |row| {
        Ok(ProfileProposalRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            repository_id: row.get(2)?,
            scan_id: row.get(3)?,
            proposal_type: row.get(4)?,
            current_value: row.get(5)?,
            proposed_value: row.get(6)?,
            evidence_summary: row.get(7)?,
            status: row.get(8)?,
            reviewed_at: row.get(9)?,
            created_at: row.get(10)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn review_proposal(
    conn: &Connection,
    proposal_id: &str,
    approved: bool,
) -> Result<ProfileProposalRecord, AppError> {
    let new_status = if approved { "approved" } else { "rejected" };
    let now = Utc::now().to_rfc3339();

    // 1. Fetch current proposal to get proposal_type, project_id, and proposed_value
    let proposal: ProfileProposalRecord = conn
        .query_row(
            r#"
            SELECT
                id, project_id, repository_id, scan_id, proposal_type,
                current_value, proposed_value, evidence_summary, status,
                reviewed_at, created_at
            FROM profile_update_proposals WHERE id = ?1
            "#,
            params![proposal_id],
            |row| {
                Ok(ProfileProposalRecord {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    repository_id: row.get(2)?,
                    scan_id: row.get(3)?,
                    proposal_type: row.get(4)?,
                    current_value: row.get(5)?,
                    proposed_value: row.get(6)?,
                    evidence_summary: row.get(7)?,
                    status: row.get(8)?,
                    reviewed_at: row.get(9)?,
                    created_at: row.get(10)?,
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AppError::NotFound(format!("Proposal not found: {}", proposal_id))
            }
            other => AppError::from(other),
        })?;

    if proposal.status != "pending" {
        return Err(AppError::Validation(format!(
            "Proposal '{}' has already been reviewed (status: {})",
            proposal_id, proposal.status
        )));
    }

    conn.execute_batch("SAVEPOINT sp_review_proposal;")?;
    let res = (|| -> Result<ProfileProposalRecord, AppError> {
        // 2. If approved, apply permitted changes to the project profile
        if approved {
            let affected = match proposal.proposal_type.as_str() {
                "tech_stack" => conn.execute(
                    "UPDATE projects SET tech_stack = ?1, updated_at = ?2 WHERE id = ?3",
                    params![proposal.proposed_value, now, proposal.project_id],
                )?,
                "description" => conn.execute(
                    "UPDATE projects SET description = ?1, updated_at = ?2 WHERE id = ?3",
                    params![proposal.proposed_value, now, proposal.project_id],
                )?,
                "capabilities" => conn.execute(
                    r#"
                    UPDATE projects SET
                        architecture_notes = CASE
                            WHEN architecture_notes IS NULL OR architecture_notes = '' THEN ?1
                            ELSE architecture_notes || '\n\n' || ?1
                        END,
                        updated_at = ?2
                    WHERE id = ?3
                    "#,
                    params![proposal.proposed_value, now, proposal.project_id],
                )?,
                _ => 0,
            };

            if affected > 0 {
                if let Some(updated_project) =
                    crate::db::projects::get_project(conn, &proposal.project_id)?
                {
                    let payload = serde_json::to_value(&updated_project).map_err(|e| {
                        AppError::System(format!("Project serialization failed: {}", e))
                    })?;
                    crate::db::sync_outbox::record_mutation_in_tx(
                        conn,
                        "project",
                        &updated_project.id,
                        crate::db::sync_outbox::OutboxOperation::Update,
                        &payload,
                    )?;
                }
            }
        }

        // 3. Update proposal status
        conn.execute(
            r#"
            UPDATE profile_update_proposals SET
                status = ?1,
                reviewed_at = ?2
            WHERE id = ?3
            "#,
            params![new_status, now, proposal_id],
        )?;

        // 4. Return updated record
        let mut updated_proposal = proposal;
        updated_proposal.status = new_status.to_string();
        updated_proposal.reviewed_at = Some(now);
        Ok(updated_proposal)
    })();

    match res {
        Ok(rec) => {
            conn.execute_batch("RELEASE sp_review_proposal;")?;
            Ok(rec)
        }
        Err(e) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO sp_review_proposal; RELEASE sp_review_proposal;",
            );
            Err(e)
        }
    }
}

pub fn create_proposal(
    conn: &Connection,
    input: CreateProposalInput,
) -> Result<ProfileProposalRecord, AppError> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        r#"
        INSERT INTO profile_update_proposals (
            id, project_id, repository_id, scan_id, proposal_type,
            current_value, proposed_value, evidence_summary, status,
            reviewed_at, created_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', NULL, ?9
        )
        "#,
        params![
            id,
            input.project_id,
            input.repository_id,
            input.scan_id,
            input.proposal_type,
            input.current_value,
            input.proposed_value,
            input.evidence_summary,
            now,
        ],
    )?;

    Ok(ProfileProposalRecord {
        id,
        project_id: input.project_id,
        repository_id: input.repository_id,
        scan_id: input.scan_id,
        proposal_type: input.proposal_type,
        current_value: input.current_value,
        proposed_value: input.proposed_value,
        evidence_summary: input.evidence_summary,
        status: "pending".to_string(),
        reviewed_at: None,
        created_at: now,
    })
}

pub fn list_due_repositories(conn: &Connection) -> Result<Vec<RepositoryRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, name, repo_type, local_path, github_owner, github_repo,
            default_branch, last_scanned_at, scan_status, error_message,
            created_at, updated_at
        FROM repositories
        WHERE last_scanned_at IS NULL
           OR datetime(last_scanned_at, '+1 day') <= datetime('now', 'utc')
        ORDER BY last_scanned_at ASC NULLS FIRST
        "#,
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(RepositoryRecord {
            id: row.get(0)?,
            name: row.get(1)?,
            repo_type: row.get(2)?,
            local_path: row.get(3)?,
            github_owner: row.get(4)?,
            github_repo: row.get(5)?,
            default_branch: row.get(6)?,
            last_scanned_at: row.get(7)?,
            scan_status: row.get(8)?,
            error_message: row.get(9)?,
            created_at: row.get(10)?,
            updated_at: row.get(11)?,
        })
    })?;

    let mut repos = Vec::new();
    for r in rows {
        repos.push(r?);
    }
    Ok(repos)
}
