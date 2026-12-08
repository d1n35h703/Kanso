use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_IDEA_STATUSES: &[&str] = &[
    "captured",
    "refining",
    "analyzed",
    "converted",
    "archived",
    "discarded",
];

pub const VALID_RECOMMENDATIONS: &[&str] = &[
    "standalone",
    "feature",
    "extend",
    "merge",
    "reuse",
    "save_for_later",
    "need_info",
];

pub const VALID_ANALYSIS_STATUSES: &[&str] = &["pending", "accepted", "overridden", "dismissed"];

// ============================================================================
// Record Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeaRecord {
    pub id: String,
    pub title: String,
    pub raw_input: String,
    pub summary: Option<String>,
    pub problem_statement: Option<String>,
    pub target_audience: Option<String>,
    pub status: String,
    pub converted_project_id: Option<String>,
    pub is_favorite: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateIdeaInput {
    pub title: Option<String>,
    pub raw_input: String,
    pub summary: Option<String>,
    pub problem_statement: Option<String>,
    pub target_audience: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateIdeaInput {
    pub id: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub problem_statement: Option<String>,
    pub target_audience: Option<String>,
    pub status: Option<String>,
    pub is_favorite: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeaAnalysisRecord {
    pub id: String,
    pub idea_id: String,
    pub recommendation: String,
    pub primary_matched_project_id: Option<String>,
    pub confidence: f64,
    pub reasoning: String,
    pub matched_features: Option<String>, // JSON array of strings
    pub deterministic_score: f64,
    pub semantic_score: Option<f64>,
    pub provider_used: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveIdeaAnalysisInput {
    pub idea_id: String,
    pub recommendation: String,
    pub primary_matched_project_id: Option<String>,
    pub confidence: f64,
    pub reasoning: String,
    pub matched_features: Option<String>,
    pub deterministic_score: f64,
    pub semantic_score: Option<f64>,
    pub provider_used: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectComparisonResult {
    pub project_a_id: String,
    pub project_a_title: String,
    pub project_b_id: String,
    pub project_b_title: String,
    pub similarity_score: f64,
    pub shared_technologies: Vec<String>,
    pub shared_capabilities: Vec<String>,
    pub overlapping_keywords: Vec<String>,
    pub recommendation: String,
    pub reasoning: String,
}

// ============================================================================
// Ideas Repository Functions
// ============================================================================

pub fn create_idea_in_tx(
    conn: &Connection,
    input: CreateIdeaInput,
) -> Result<IdeaRecord, AppError> {
    let raw = input.raw_input.trim();
    if raw.is_empty() {
        return Err(AppError::Validation(
            "Idea raw input cannot be empty".into(),
        ));
    }

    let title = match input.title {
        Some(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ => {
            // Generate title from first sentence or up to 60 Unicode scalar values of raw input
            let first_line = raw.lines().next().unwrap_or(raw);
            if first_line.chars().count() > 60 {
                let truncated: String = first_line.chars().take(57).collect();
                format!("{}...", truncated)
            } else {
                first_line.to_string()
            }
        }
    };

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        r#"
        INSERT INTO ideas (
            id, title, raw_input, summary, problem_statement,
            target_audience, status, converted_project_id, is_favorite,
            created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, 'captured', NULL, 0, ?7, ?7
        )
        "#,
        params![
            id,
            title,
            raw,
            input.summary,
            input.problem_statement,
            input.target_audience,
            now,
        ],
    )?;

    let idea = IdeaRecord {
        id,
        title,
        raw_input: raw.to_string(),
        summary: input.summary,
        problem_statement: input.problem_statement,
        target_audience: input.target_audience,
        status: "captured".to_string(),
        converted_project_id: None,
        is_favorite: false,
        created_at: now.clone(),
        updated_at: now,
    };

    let payload = serde_json::to_value(&idea)
        .map_err(|e| AppError::System(format!("Idea serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "idea",
        &idea.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(idea)
}

pub fn create_idea(conn: &Connection, input: CreateIdeaInput) -> Result<IdeaRecord, AppError> {
    conn.execute_batch("SAVEPOINT sp_create_idea;")?;
    match create_idea_in_tx(conn, input) {
        Ok(record) => {
            conn.execute_batch("RELEASE sp_create_idea;")?;
            Ok(record)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK TO sp_create_idea; RELEASE sp_create_idea;");
            Err(e)
        }
    }
}

pub fn get_idea(conn: &Connection, id: &str) -> Result<Option<IdeaRecord>, AppError> {
    conn.query_row(
        r#"
        SELECT
            id, title, raw_input, summary, problem_statement,
            target_audience, status, converted_project_id, is_favorite,
            created_at, updated_at
        FROM ideas WHERE id = ?1
        "#,
        params![id],
        |row| {
            Ok(IdeaRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                raw_input: row.get(2)?,
                summary: row.get(3)?,
                problem_statement: row.get(4)?,
                target_audience: row.get(5)?,
                status: row.get(6)?,
                converted_project_id: row.get(7)?,
                is_favorite: row.get::<_, i64>(8)? != 0,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

pub fn list_ideas(conn: &Connection) -> Result<Vec<IdeaRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, title, raw_input, summary, problem_statement,
            target_audience, status, converted_project_id, is_favorite,
            created_at, updated_at
        FROM ideas
        ORDER BY updated_at DESC
        "#,
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(IdeaRecord {
            id: row.get(0)?,
            title: row.get(1)?,
            raw_input: row.get(2)?,
            summary: row.get(3)?,
            problem_statement: row.get(4)?,
            target_audience: row.get(5)?,
            status: row.get(6)?,
            converted_project_id: row.get(7)?,
            is_favorite: row.get::<_, i64>(8)? != 0,
            created_at: row.get(9)?,
            updated_at: row.get(10)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn update_idea_in_tx(
    conn: &Connection,
    input: UpdateIdeaInput,
) -> Result<IdeaRecord, AppError> {
    let mut idea = get_idea(conn, &input.id)?
        .ok_or_else(|| AppError::NotFound(format!("Idea not found: {}", input.id)))?;

    let now = Utc::now().to_rfc3339();

    if let Some(t) = input.title {
        if !t.trim().is_empty() {
            idea.title = t.trim().to_string();
        }
    }
    if let Some(s) = input.summary {
        idea.summary = Some(s);
    }
    if let Some(p) = input.problem_statement {
        idea.problem_statement = Some(p);
    }
    if let Some(a) = input.target_audience {
        idea.target_audience = Some(a);
    }
    if let Some(st) = input.status {
        if VALID_IDEA_STATUSES.contains(&st.as_str()) {
            idea.status = st;
        }
    }
    if let Some(fav) = input.is_favorite {
        idea.is_favorite = fav;
    }
    idea.updated_at = now.clone();

    conn.execute(
        r#"
        UPDATE ideas SET
            title = ?1,
            summary = ?2,
            problem_statement = ?3,
            target_audience = ?4,
            status = ?5,
            is_favorite = ?6,
            updated_at = ?7
        WHERE id = ?8
        "#,
        params![
            idea.title,
            idea.summary,
            idea.problem_statement,
            idea.target_audience,
            idea.status,
            if idea.is_favorite { 1 } else { 0 },
            now,
            idea.id,
        ],
    )?;

    let payload = serde_json::to_value(&idea)
        .map_err(|e| AppError::System(format!("Idea serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "idea",
        &idea.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    Ok(idea)
}

pub fn update_idea(conn: &Connection, input: UpdateIdeaInput) -> Result<IdeaRecord, AppError> {
    conn.execute_batch("SAVEPOINT sp_update_idea;")?;
    match update_idea_in_tx(conn, input) {
        Ok(record) => {
            conn.execute_batch("RELEASE sp_update_idea;")?;
            Ok(record)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK TO sp_update_idea; RELEASE sp_update_idea;");
            Err(e)
        }
    }
}

pub fn delete_idea_in_tx(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_idea(conn, id)?;
    let affected = conn.execute("DELETE FROM ideas WHERE id = ?1", params![id])?;
    if affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|i| serde_json::to_value(i).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(conn, "idea", id, &pre_payload)?;
    }
    Ok(affected > 0)
}

pub fn delete_idea(conn: &Connection, id: &str) -> Result<bool, AppError> {
    conn.execute_batch("SAVEPOINT sp_delete_idea;")?;
    match delete_idea_in_tx(conn, id) {
        Ok(res) => {
            conn.execute_batch("RELEASE sp_delete_idea;")?;
            Ok(res)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK TO sp_delete_idea; RELEASE sp_delete_idea;");
            Err(e)
        }
    }
}

// ============================================================================
// Idea Analyses Repository Functions
// ============================================================================

pub fn save_idea_analysis(
    conn: &Connection,
    input: SaveIdeaAnalysisInput,
) -> Result<IdeaAnalysisRecord, AppError> {
    if !VALID_RECOMMENDATIONS.contains(&input.recommendation.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid recommendation: {}. Allowed: {:?}",
            input.recommendation, VALID_RECOMMENDATIONS
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute_batch("SAVEPOINT sp_save_idea_analysis;")?;
    let res = (|| -> Result<IdeaAnalysisRecord, AppError> {
        conn.execute(
            r#"
            INSERT INTO idea_analyses (
                id, idea_id, recommendation, primary_matched_project_id,
                confidence, reasoning, matched_features, deterministic_score,
                semantic_score, provider_used, status, created_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'pending', ?11
            )
            "#,
            params![
                id,
                input.idea_id,
                input.recommendation,
                input.primary_matched_project_id,
                input.confidence,
                input.reasoning,
                input.matched_features,
                input.deterministic_score,
                input.semantic_score,
                input.provider_used,
                now,
            ],
        )?;

        // Transition idea status to 'analyzed' if it was captured or refining
        let updated_rows = conn.execute(
            "UPDATE ideas SET status = 'analyzed', updated_at = ?1 WHERE id = ?2 AND status IN ('captured', 'refining')",
            params![now, input.idea_id],
        )?;

        if updated_rows > 0 {
            if let Some(updated_idea) = get_idea(conn, &input.idea_id)? {
                let payload = serde_json::to_value(&updated_idea)
                    .map_err(|e| AppError::System(format!("Idea serialization failed: {}", e)))?;
                crate::db::sync_outbox::record_mutation_in_tx(
                    conn,
                    "idea",
                    &updated_idea.id,
                    crate::db::sync_outbox::OutboxOperation::Update,
                    &payload,
                )?;
            }
        }

        Ok(IdeaAnalysisRecord {
            id,
            idea_id: input.idea_id,
            recommendation: input.recommendation,
            primary_matched_project_id: input.primary_matched_project_id,
            confidence: input.confidence,
            reasoning: input.reasoning,
            matched_features: input.matched_features,
            deterministic_score: input.deterministic_score,
            semantic_score: input.semantic_score,
            provider_used: input.provider_used,
            status: "pending".to_string(),
            created_at: now,
        })
    })();

    match res {
        Ok(rec) => {
            conn.execute_batch("RELEASE sp_save_idea_analysis;")?;
            Ok(rec)
        }
        Err(e) => {
            let _ = conn.execute_batch(
                "ROLLBACK TO sp_save_idea_analysis; RELEASE sp_save_idea_analysis;",
            );
            Err(e)
        }
    }
}

pub fn get_latest_idea_analysis(
    conn: &Connection,
    idea_id: &str,
) -> Result<Option<IdeaAnalysisRecord>, AppError> {
    conn.query_row(
        r#"
        SELECT
            id, idea_id, recommendation, primary_matched_project_id,
            confidence, reasoning, matched_features, deterministic_score,
            semantic_score, provider_used, status, created_at
        FROM idea_analyses
        WHERE idea_id = ?1
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        params![idea_id],
        |row| {
            Ok(IdeaAnalysisRecord {
                id: row.get(0)?,
                idea_id: row.get(1)?,
                recommendation: row.get(2)?,
                primary_matched_project_id: row.get(3)?,
                confidence: row.get(4)?,
                reasoning: row.get(5)?,
                matched_features: row.get(6)?,
                deterministic_score: row.get(7)?,
                semantic_score: row.get(8)?,
                provider_used: row.get(9)?,
                status: row.get(10)?,
                created_at: row.get(11)?,
            })
        },
    )
    .optional()
    .map_err(AppError::from)
}

pub fn list_idea_analyses(
    conn: &Connection,
    idea_id: &str,
) -> Result<Vec<IdeaAnalysisRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, idea_id, recommendation, primary_matched_project_id,
            confidence, reasoning, matched_features, deterministic_score,
            semantic_score, provider_used, status, created_at
        FROM idea_analyses
        WHERE idea_id = ?1
        ORDER BY created_at DESC
        "#,
    )?;

    let rows = stmt.query_map([idea_id], |row| {
        Ok(IdeaAnalysisRecord {
            id: row.get(0)?,
            idea_id: row.get(1)?,
            recommendation: row.get(2)?,
            primary_matched_project_id: row.get(3)?,
            confidence: row.get(4)?,
            reasoning: row.get(5)?,
            matched_features: row.get(6)?,
            deterministic_score: row.get(7)?,
            semantic_score: row.get(8)?,
            provider_used: row.get(9)?,
            status: row.get(10)?,
            created_at: row.get(11)?,
        })
    })?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn review_idea_analysis(
    conn: &Connection,
    analysis_id: &str,
    status: &str,
) -> Result<IdeaAnalysisRecord, AppError> {
    if !VALID_ANALYSIS_STATUSES.contains(&status) {
        return Err(AppError::Validation(format!(
            "Invalid analysis status: {}. Allowed: {:?}",
            status, VALID_ANALYSIS_STATUSES
        )));
    }

    let rows_affected = conn.execute(
        "UPDATE idea_analyses SET status = ?1 WHERE id = ?2",
        params![status, analysis_id],
    )?;

    if rows_affected == 0 {
        return Err(AppError::NotFound(format!(
            "Analysis not found: {}",
            analysis_id
        )));
    }

    conn.query_row(
        r#"
        SELECT
            id, idea_id, recommendation, primary_matched_project_id,
            confidence, reasoning, matched_features, deterministic_score,
            semantic_score, provider_used, status, created_at
        FROM idea_analyses WHERE id = ?1
        "#,
        params![analysis_id],
        |row| {
            Ok(IdeaAnalysisRecord {
                id: row.get(0)?,
                idea_id: row.get(1)?,
                recommendation: row.get(2)?,
                primary_matched_project_id: row.get(3)?,
                confidence: row.get(4)?,
                reasoning: row.get(5)?,
                matched_features: row.get(6)?,
                deterministic_score: row.get(7)?,
                semantic_score: row.get(8)?,
                provider_used: row.get(9)?,
                status: row.get(10)?,
                created_at: row.get(11)?,
            })
        },
    )
    .map_err(AppError::from)
}
