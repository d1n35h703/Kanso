use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_PROJECT_STATUSES: &[&str] =
    &["current", "future", "completed", "paused", "archived"];
pub const VALID_PROJECT_CATEGORIES: &[&str] = &[
    "software", "tool", "library", "research", "infra", "personal", "other",
];
pub const VALID_PROJECT_PRIORITIES: &[&str] = &["low", "medium", "high", "critical"];

pub const VALID_TASK_STATUSES: &[&str] = &["todo", "in_progress", "done", "cancelled"];
pub const VALID_TASK_PRIORITIES: &[&str] = &["low", "medium", "high"];

pub const VALID_MILESTONE_STATUSES: &[&str] = &["pending", "in_progress", "completed", "cancelled"];
pub const VALID_NOTE_TYPES: &[&str] = &[
    "general",
    "architecture",
    "meeting",
    "scratchpad",
    "decision",
];
pub const VALID_LINK_TYPES: &[&str] = &["doc", "repo", "demo", "design", "issue", "other"];

// ============================================================================
// Record Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub title: String,
    pub slug: String,
    pub description: Option<String>,
    pub problem_statement: Option<String>,
    pub goals: Option<String>,
    pub category: String,
    pub status: String,
    pub priority: String,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completion_date: Option<String>,
    pub tech_stack: Option<String>,
    pub architecture_notes: Option<String>,
    pub documentation_url: Option<String>,
    pub is_favorite: bool,
    pub progress_percentage: f64,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMilestoneRecord {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    pub target_date: Option<String>,
    pub status: String,
    pub sort_order: i64,
    pub completed_at: Option<String>,
    pub progress_percentage: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTaskRecord {
    pub id: String,
    pub project_id: String,
    pub milestone_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: String,
    pub due_date: Option<String>,
    pub completed_at: Option<String>,
    pub notes: Option<String>,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectNoteRecord {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub content: String,
    pub note_type: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectLinkRecord {
    pub id: String,
    pub project_id: String,
    pub label: String,
    pub url: String,
    pub link_type: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetailRecord {
    pub project: ProjectRecord,
    pub milestones: Vec<ProjectMilestoneRecord>,
    pub tasks: Vec<ProjectTaskRecord>,
    pub notes: Vec<ProjectNoteRecord>,
    pub links: Vec<ProjectLinkRecord>,
}

// ============================================================================
// Input Types & Filters
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateProjectInput {
    pub title: String,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub problem_statement: Option<String>,
    pub goals: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completion_date: Option<String>,
    pub tech_stack: Option<String>,
    pub architecture_notes: Option<String>,
    pub documentation_url: Option<String>,
    pub is_favorite: Option<bool>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateProjectInput {
    pub id: String,
    pub title: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub problem_statement: Option<String>,
    pub goals: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completion_date: Option<String>,
    pub tech_stack: Option<String>,
    pub architecture_notes: Option<String>,
    pub documentation_url: Option<String>,
    pub is_favorite: Option<bool>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectFilter {
    pub status: Option<String>,
    pub category: Option<String>,
    pub priority: Option<String>,
    pub is_favorite: Option<bool>,
    pub search: Option<String>,
    pub tag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateMilestoneInput {
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    pub target_date: Option<String>,
    pub status: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateMilestoneInput {
    pub id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub target_date: Option<String>,
    pub status: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateTaskInput {
    pub project_id: String,
    pub milestone_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub notes: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateTaskInput {
    pub id: String,
    pub milestone_id: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub notes: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateNoteInput {
    pub project_id: String,
    pub title: String,
    pub content: String,
    pub note_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateNoteInput {
    pub id: String,
    pub title: Option<String>,
    pub content: Option<String>,
    pub note_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreateLinkInput {
    pub project_id: String,
    pub label: String,
    pub url: String,
    pub link_type: Option<String>,
}

// ============================================================================
// Helpers
// ============================================================================

pub fn generate_slug(title: &str) -> String {
    let clean = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>();
    let dedup = clean
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if dedup.is_empty() {
        "project".to_string()
    } else {
        dedup
    }
}

// ============================================================================
// Projects Repository Functions
// ============================================================================

pub fn create_project_in_tx(
    conn: &Connection,
    input: CreateProjectInput,
) -> Result<ProjectRecord, AppError> {
    if input.title.trim().is_empty() {
        return Err(AppError::Validation("Project title cannot be empty".into()));
    }

    let status = input.status.unwrap_or_else(|| "current".to_string());
    if !VALID_PROJECT_STATUSES.contains(&status.as_str()) {
        return Err(AppError::Validation(format!("Invalid status: {}", status)));
    }

    let category = input.category.unwrap_or_else(|| "software".to_string());
    if !VALID_PROJECT_CATEGORIES.contains(&category.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid category: {}",
            category
        )));
    }

    let priority = input.priority.unwrap_or_else(|| "medium".to_string());
    if !VALID_PROJECT_PRIORITIES.contains(&priority.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid priority: {}",
            priority
        )));
    }

    let base_slug = match input.slug {
        Some(s) if !s.trim().is_empty() => generate_slug(&s),
        _ => generate_slug(&input.title),
    };

    let mut slug = base_slug.clone();
    let mut counter = 1;
    loop {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE slug = ?1",
            [&slug],
            |row| row.get(0),
        )?;
        if count == 0 {
            break;
        }
        counter += 1;
        slug = format!("{}-{}", base_slug, counter);
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let is_fav = if input.is_favorite.unwrap_or(false) {
        1
    } else {
        0
    };

    conn.execute(
        r#"
        INSERT INTO projects (
            id, title, slug, description, problem_statement, goals,
            category, status, priority, start_date, target_date, completion_date,
            tech_stack, architecture_notes, documentation_url, is_favorite,
            progress_percentage, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16,
            0.0, ?17, ?17
        )
        "#,
        params![
            id,
            input.title.trim(),
            slug,
            input.description,
            input.problem_statement,
            input.goals,
            category,
            status,
            priority,
            input.start_date,
            input.target_date,
            input.completion_date,
            input.tech_stack,
            input.architecture_notes,
            input.documentation_url,
            is_fav,
            now,
        ],
    )?;

    // Attach tags
    let mut resolved_tags = Vec::new();
    if let Some(tags) = input.tags {
        for t in tags {
            let t_clean = t.trim().to_lowercase();
            if t_clean.is_empty() {
                continue;
            }
            let tag_id: String = match conn
                .query_row(
                    "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                    [&t_clean],
                    |row| row.get(0),
                )
                .optional()?
            {
                Some(existing_id) => existing_id,
                None => {
                    let new_id = Uuid::new_v4().to_string();
                    conn.execute(
                        "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
                        params![new_id, t_clean, now],
                    )?;
                    new_id
                }
            };

            conn.execute(
                "INSERT OR IGNORE INTO project_tags (project_id, tag_id) VALUES (?1, ?2)",
                params![id, tag_id],
            )?;
            resolved_tags.push(t_clean);
        }
    }

    let record = get_project_record(conn, &id)?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Project serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        conn,
        "project",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Create,
        &payload,
    )?;

    Ok(record)
}

pub fn create_project(
    conn: &mut Connection,
    input: CreateProjectInput,
) -> Result<ProjectRecord, AppError> {
    let tx = conn.transaction()?;
    let record = create_project_in_tx(&tx, input)?;
    tx.commit()?;
    Ok(record)
}

pub fn update_project(
    conn: &mut Connection,
    input: UpdateProjectInput,
) -> Result<ProjectRecord, AppError> {
    let existing = get_project_record(conn, &input.id)?;
    let now = Utc::now().to_rfc3339();

    let title = input.title.unwrap_or(existing.title);
    if title.trim().is_empty() {
        return Err(AppError::Validation("Project title cannot be empty".into()));
    }

    let slug = match input.slug {
        Some(s) if !s.trim().is_empty() => generate_slug(&s),
        _ => existing.slug.clone(),
    };

    let mut final_slug = slug.clone();
    let mut counter = 1;
    loop {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM projects WHERE slug = ?1 AND id != ?2",
            [&final_slug, &input.id],
            |row| row.get(0),
        )?;
        if count == 0 {
            break;
        }
        counter += 1;
        final_slug = format!("{}-{}", slug, counter);
    }

    let category = input.category.unwrap_or(existing.category);
    if !VALID_PROJECT_CATEGORIES.contains(&category.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid category: {}",
            category
        )));
    }

    let status = input.status.unwrap_or(existing.status);
    if !VALID_PROJECT_STATUSES.contains(&status.as_str()) {
        return Err(AppError::Validation(format!("Invalid status: {}", status)));
    }

    let priority = input.priority.unwrap_or(existing.priority);
    if !VALID_PROJECT_PRIORITIES.contains(&priority.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid priority: {}",
            priority
        )));
    }

    let description = input.description.or(existing.description);
    let problem_statement = input.problem_statement.or(existing.problem_statement);
    let goals = input.goals.or(existing.goals);
    let start_date = input.start_date.or(existing.start_date);
    let target_date = input.target_date.or(existing.target_date);
    let completion_date = input.completion_date.or(existing.completion_date);
    let tech_stack = input.tech_stack.or(existing.tech_stack);
    let architecture_notes = input.architecture_notes.or(existing.architecture_notes);
    let documentation_url = input.documentation_url.or(existing.documentation_url);
    let is_fav = input.is_favorite.unwrap_or(existing.is_favorite);

    let tx = conn.transaction()?;

    tx.execute(
        r#"
        UPDATE projects SET
            title = ?1, slug = ?2, description = ?3, problem_statement = ?4, goals = ?5,
            category = ?6, status = ?7, priority = ?8, start_date = ?9, target_date = ?10,
            completion_date = ?11, tech_stack = ?12, architecture_notes = ?13,
            documentation_url = ?14, is_favorite = ?15, updated_at = ?16
        WHERE id = ?17
        "#,
        params![
            title.trim(),
            final_slug,
            description,
            problem_statement,
            goals,
            category,
            status,
            priority,
            start_date,
            target_date,
            completion_date,
            tech_stack,
            architecture_notes,
            documentation_url,
            if is_fav { 1 } else { 0 },
            now,
            input.id,
        ],
    )?;

    if let Some(tags) = input.tags {
        tx.execute(
            "DELETE FROM project_tags WHERE project_id = ?1",
            [&input.id],
        )?;
        for t in tags {
            let t_clean = t.trim().to_lowercase();
            if t_clean.is_empty() {
                continue;
            }
            let tag_id: String = match tx
                .query_row(
                    "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                    [&t_clean],
                    |row| row.get(0),
                )
                .optional()?
            {
                Some(existing_id) => existing_id,
                None => {
                    let new_id = Uuid::new_v4().to_string();
                    tx.execute(
                        "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
                        params![new_id, t_clean, now],
                    )?;
                    new_id
                }
            };
            tx.execute(
                "INSERT OR IGNORE INTO project_tags (project_id, tag_id) VALUES (?1, ?2)",
                params![input.id, tag_id],
            )?;
        }
    }

    let record = get_project_record(&tx, &input.id)?;
    let payload = serde_json::to_value(&record)
        .map_err(|e| AppError::System(format!("Project serialization failed: {}", e)))?;
    crate::db::sync_outbox::record_mutation_in_tx(
        &tx,
        "project",
        &record.id,
        crate::db::sync_outbox::OutboxOperation::Update,
        &payload,
    )?;

    tx.commit()?;

    Ok(record)
}

pub fn delete_project(conn: &mut Connection, id: &str) -> Result<bool, AppError> {
    let pre_snapshot = get_project(conn, id)?;
    let tx = conn.transaction()?;
    let affected = tx.execute("DELETE FROM projects WHERE id = ?1", [id])?;
    if affected > 0 {
        let pre_payload = pre_snapshot
            .and_then(|p| serde_json::to_value(p).ok())
            .unwrap_or(serde_json::json!({}));
        crate::db::sync_outbox::record_delete_mutation_in_tx(&tx, "project", id, &pre_payload)?;
    }
    tx.commit()?;
    Ok(affected > 0)
}

pub fn get_project_record(conn: &Connection, id: &str) -> Result<ProjectRecord, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, title, slug, description, problem_statement, goals,
            category, status, priority, start_date, target_date, completion_date,
            tech_stack, architecture_notes, documentation_url, is_favorite,
            progress_percentage, created_at, updated_at
        FROM projects WHERE id = ?1
        "#,
    )?;

    let project = stmt
        .query_row([id], |row| {
            Ok(ProjectRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                slug: row.get(2)?,
                description: row.get(3)?,
                problem_statement: row.get(4)?,
                goals: row.get(5)?,
                category: row.get(6)?,
                status: row.get(7)?,
                priority: row.get(8)?,
                start_date: row.get(9)?,
                target_date: row.get(10)?,
                completion_date: row.get(11)?,
                tech_stack: row.get(12)?,
                architecture_notes: row.get(13)?,
                documentation_url: row.get(14)?,
                is_favorite: row.get::<_, i64>(15)? == 1,
                progress_percentage: row.get(16)?,
                tags: Vec::new(),
                created_at: row.get(17)?,
                updated_at: row.get(18)?,
            })
        })
        .optional()?;

    let mut record =
        project.ok_or_else(|| AppError::NotFound(format!("Project not found: {}", id)))?;

    // Load tags
    let mut tag_stmt = conn.prepare(
        r#"
        SELECT t.name FROM tags t
        JOIN project_tags pt ON pt.tag_id = t.id
        WHERE pt.project_id = ?1
        ORDER BY t.name ASC
        "#,
    )?;
    let tags = tag_stmt
        .query_map([id], |row| row.get(0))?
        .filter_map(Result::ok)
        .collect();
    record.tags = tags;

    Ok(record)
}

pub fn get_project(conn: &Connection, id: &str) -> Result<Option<ProjectRecord>, AppError> {
    match get_project_record(conn, id) {
        Ok(p) => Ok(Some(p)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn get_project_detail(
    conn: &Connection,
    id: &str,
) -> Result<Option<ProjectDetailRecord>, AppError> {
    let project = match get_project_record(conn, id) {
        Ok(p) => p,
        Err(AppError::NotFound(_)) => return Ok(None),
        Err(e) => return Err(e),
    };

    let milestones = list_milestones(conn, id)?;
    let tasks = list_tasks(conn, id)?;
    let notes = list_notes(conn, id)?;
    let links = list_links(conn, id)?;

    Ok(Some(ProjectDetailRecord {
        project,
        milestones,
        tasks,
        notes,
        links,
    }))
}

pub fn list_projects(
    conn: &Connection,
    filter: ProjectFilter,
) -> Result<Vec<ProjectRecord>, AppError> {
    let mut query = String::from(
        r#"
        SELECT
            id, title, slug, description, problem_statement, goals,
            category, status, priority, start_date, target_date, completion_date,
            tech_stack, architecture_notes, documentation_url, is_favorite,
            progress_percentage, created_at, updated_at
        FROM projects
        WHERE 1=1
        "#,
    );

    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

    if let Some(status) = filter.status {
        if status != "all" {
            query.push_str(" AND status = ?");
            params_vec.push(Box::new(status));
        }
    }

    if let Some(category) = filter.category {
        if category != "all" {
            query.push_str(" AND category = ?");
            params_vec.push(Box::new(category));
        }
    }

    if let Some(priority) = filter.priority {
        if priority != "all" {
            query.push_str(" AND priority = ?");
            params_vec.push(Box::new(priority));
        }
    }

    if let Some(is_fav) = filter.is_favorite {
        query.push_str(" AND is_favorite = ?");
        params_vec.push(Box::new(if is_fav { 1 } else { 0 }));
    }

    if let Some(search) = filter.search {
        if !search.trim().is_empty() {
            query.push_str(
                " AND (title LIKE ? OR description LIKE ? OR problem_statement LIKE ? OR tech_stack LIKE ?)",
            );
            let s_pattern = format!("%{}%", search.trim());
            params_vec.push(Box::new(s_pattern.clone()));
            params_vec.push(Box::new(s_pattern.clone()));
            params_vec.push(Box::new(s_pattern.clone()));
            params_vec.push(Box::new(s_pattern));
        }
    }

    if let Some(tag) = filter.tag {
        if !tag.trim().is_empty() {
            query.push_str(
                " AND id IN (SELECT pt.project_id FROM project_tags pt JOIN tags t ON t.id = pt.tag_id WHERE t.name = ? COLLATE NOCASE)",
            );
            params_vec.push(Box::new(tag.trim().to_lowercase()));
        }
    }

    query.push_str(" ORDER BY is_favorite DESC, updated_at DESC");

    let mut stmt = conn.prepare(&query)?;
    let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();

    let project_iter = stmt.query_map(params_slice.as_slice(), |row| {
        Ok(ProjectRecord {
            id: row.get(0)?,
            title: row.get(1)?,
            slug: row.get(2)?,
            description: row.get(3)?,
            problem_statement: row.get(4)?,
            goals: row.get(5)?,
            category: row.get(6)?,
            status: row.get(7)?,
            priority: row.get(8)?,
            start_date: row.get(9)?,
            target_date: row.get(10)?,
            completion_date: row.get(11)?,
            tech_stack: row.get(12)?,
            architecture_notes: row.get(13)?,
            documentation_url: row.get(14)?,
            is_favorite: row.get::<_, i64>(15)? == 1,
            progress_percentage: row.get(16)?,
            tags: Vec::new(),
            created_at: row.get(17)?,
            updated_at: row.get(18)?,
        })
    })?;

    let mut projects: Vec<ProjectRecord> = project_iter.collect::<Result<_, _>>()?;
    let ids: Vec<String> = projects.iter().map(|p| p.id.clone()).collect();
    let mut tags_map =
        crate::db::batch::batch_load_tags(conn, "project_tags", "project_id", &ids)?;
    for proj in &mut projects {
        if let Some(tags) = tags_map.remove(&proj.id) {
            proj.tags = tags;
        }
    }

    Ok(projects)
}

// ============================================================================
// Milestones Repository Functions
// ============================================================================

pub fn create_milestone(
    conn: &Connection,
    input: CreateMilestoneInput,
) -> Result<ProjectMilestoneRecord, AppError> {
    if input.title.trim().is_empty() {
        return Err(AppError::Validation(
            "Milestone title cannot be empty".into(),
        ));
    }
    let status = input.status.unwrap_or_else(|| "pending".to_string());
    if !VALID_MILESTONE_STATUSES.contains(&status.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid milestone status: {}",
            status
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let completed_at = if status == "completed" {
        Some(now.clone())
    } else {
        None
    };

    conn.execute(
        r#"
        INSERT INTO project_milestones (
            id, project_id, title, description, target_date, status, sort_order, completed_at, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
        "#,
        params![
            id,
            input.project_id,
            input.title.trim(),
            input.description,
            input.target_date,
            status,
            input.sort_order.unwrap_or(0),
            completed_at,
            now,
        ],
    )?;

    get_milestone(conn, &id)
}

pub fn update_milestone(
    conn: &Connection,
    input: UpdateMilestoneInput,
) -> Result<ProjectMilestoneRecord, AppError> {
    let existing = get_milestone(conn, &input.id)?;
    let now = Utc::now().to_rfc3339();

    let title = input.title.unwrap_or(existing.title);
    if title.trim().is_empty() {
        return Err(AppError::Validation(
            "Milestone title cannot be empty".into(),
        ));
    }

    let status = input.status.unwrap_or(existing.status);
    if !VALID_MILESTONE_STATUSES.contains(&status.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid milestone status: {}",
            status
        )));
    }

    let completed_at = match status.as_str() {
        "completed" => existing.completed_at.or_else(|| Some(now.clone())),
        _ => None,
    };

    let description = input.description.or(existing.description);
    let target_date = input.target_date.or(existing.target_date);
    let sort_order = input.sort_order.unwrap_or(existing.sort_order);

    conn.execute(
        r#"
        UPDATE project_milestones SET
            title = ?1, description = ?2, target_date = ?3, status = ?4,
            sort_order = ?5, completed_at = ?6, updated_at = ?7
        WHERE id = ?8
        "#,
        params![
            title.trim(),
            description,
            target_date,
            status,
            sort_order,
            completed_at,
            now,
            input.id,
        ],
    )?;

    get_milestone(conn, &input.id)
}

pub fn delete_milestone(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let affected = conn.execute("DELETE FROM project_milestones WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

pub fn get_milestone(conn: &Connection, id: &str) -> Result<ProjectMilestoneRecord, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            m.id, m.project_id, m.title, m.description, m.target_date, m.status,
            m.sort_order, m.completed_at, m.created_at, m.updated_at,
            (SELECT COUNT(*) FROM project_tasks WHERE milestone_id = m.id AND status != 'cancelled') AS total_tasks,
            (SELECT COUNT(*) FROM project_tasks WHERE milestone_id = m.id AND status = 'done') AS done_tasks
        FROM project_milestones m
        WHERE m.id = ?1
        "#,
    )?;

    stmt.query_row([id], |row| {
        let total: i64 = row.get(10)?;
        let done: i64 = row.get(11)?;
        let progress = if total == 0 {
            0.0
        } else {
            ((done as f64) / (total as f64) * 100.0).round()
        };

        Ok(ProjectMilestoneRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            description: row.get(3)?,
            target_date: row.get(4)?,
            status: row.get(5)?,
            sort_order: row.get(6)?,
            completed_at: row.get(7)?,
            progress_percentage: progress,
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        })
    })
    .map_err(|e| AppError::NotFound(format!("Milestone not found: {}: {}", id, e)))
}

pub fn list_milestones(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<ProjectMilestoneRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            m.id, m.project_id, m.title, m.description, m.target_date, m.status,
            m.sort_order, m.completed_at, m.created_at, m.updated_at,
            (SELECT COUNT(*) FROM project_tasks WHERE milestone_id = m.id AND status != 'cancelled') AS total_tasks,
            (SELECT COUNT(*) FROM project_tasks WHERE milestone_id = m.id AND status = 'done') AS done_tasks
        FROM project_milestones m
        WHERE m.project_id = ?1
        ORDER BY m.sort_order ASC, m.created_at ASC
        "#,
    )?;

    let iter = stmt.query_map([project_id], |row| {
        let total: i64 = row.get(10)?;
        let done: i64 = row.get(11)?;
        let progress = if total == 0 {
            0.0
        } else {
            ((done as f64) / (total as f64) * 100.0).round()
        };

        Ok(ProjectMilestoneRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            description: row.get(3)?,
            target_date: row.get(4)?,
            status: row.get(5)?,
            sort_order: row.get(6)?,
            completed_at: row.get(7)?,
            progress_percentage: progress,
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        })
    })?;

    let mut res = Vec::new();
    for item in iter {
        res.push(item?);
    }
    Ok(res)
}

// ============================================================================
// Tasks Repository Functions
// ============================================================================

pub fn create_task(
    conn: &Connection,
    input: CreateTaskInput,
) -> Result<ProjectTaskRecord, AppError> {
    if input.title.trim().is_empty() {
        return Err(AppError::Validation("Task title cannot be empty".into()));
    }

    let status = input.status.unwrap_or_else(|| "todo".to_string());
    if !VALID_TASK_STATUSES.contains(&status.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid task status: {}",
            status
        )));
    }

    let priority = input.priority.unwrap_or_else(|| "medium".to_string());
    if !VALID_TASK_PRIORITIES.contains(&priority.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid task priority: {}",
            priority
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let completed_at = if status == "done" {
        Some(now.clone())
    } else {
        None
    };

    conn.execute(
        r#"
        INSERT INTO project_tasks (
            id, project_id, milestone_id, title, description, status, priority,
            due_date, completed_at, notes, sort_order, created_at, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)
        "#,
        params![
            id,
            input.project_id,
            input.milestone_id,
            input.title.trim(),
            input.description,
            status,
            priority,
            input.due_date,
            completed_at,
            input.notes,
            input.sort_order.unwrap_or(0),
            now,
        ],
    )?;

    get_task(conn, &id)
}

pub fn update_task(
    conn: &Connection,
    input: UpdateTaskInput,
) -> Result<ProjectTaskRecord, AppError> {
    let existing = get_task(conn, &input.id)?;
    let now = Utc::now().to_rfc3339();

    let title = input.title.unwrap_or(existing.title);
    if title.trim().is_empty() {
        return Err(AppError::Validation("Task title cannot be empty".into()));
    }

    let status = input.status.unwrap_or(existing.status);
    if !VALID_TASK_STATUSES.contains(&status.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid task status: {}",
            status
        )));
    }

    let priority = input.priority.unwrap_or(existing.priority);
    if !VALID_TASK_PRIORITIES.contains(&priority.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid task priority: {}",
            priority
        )));
    }

    let completed_at = match status.as_str() {
        "done" => existing.completed_at.or_else(|| Some(now.clone())),
        _ => None,
    };

    let milestone_id = input.milestone_id.or(existing.milestone_id);
    let description = input.description.or(existing.description);
    let due_date = input.due_date.or(existing.due_date);
    let notes = input.notes.or(existing.notes);
    let sort_order = input.sort_order.unwrap_or(existing.sort_order);

    conn.execute(
        r#"
        UPDATE project_tasks SET
            milestone_id = ?1, title = ?2, description = ?3, status = ?4,
            priority = ?5, due_date = ?6, completed_at = ?7, notes = ?8,
            sort_order = ?9, updated_at = ?10
        WHERE id = ?11
        "#,
        params![
            milestone_id,
            title.trim(),
            description,
            status,
            priority,
            due_date,
            completed_at,
            notes,
            sort_order,
            now,
            input.id,
        ],
    )?;

    get_task(conn, &input.id)
}

pub fn toggle_task(
    conn: &Connection,
    task_id: &str,
    is_done: bool,
) -> Result<ProjectTaskRecord, AppError> {
    let now = Utc::now().to_rfc3339();
    let status = if is_done { "done" } else { "todo" };
    let completed_at = if is_done { Some(now.clone()) } else { None };

    conn.execute(
        "UPDATE project_tasks SET status = ?1, completed_at = ?2, updated_at = ?3 WHERE id = ?4",
        params![status, completed_at, now, task_id],
    )?;

    get_task(conn, task_id)
}

pub fn delete_task(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let affected = conn.execute("DELETE FROM project_tasks WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

pub fn get_task(conn: &Connection, id: &str) -> Result<ProjectTaskRecord, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, project_id, milestone_id, title, description, status, priority,
            due_date, completed_at, notes, sort_order, created_at, updated_at
        FROM project_tasks WHERE id = ?1
        "#,
    )?;

    stmt.query_row([id], |row| {
        Ok(ProjectTaskRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            milestone_id: row.get(2)?,
            title: row.get(3)?,
            description: row.get(4)?,
            status: row.get(5)?,
            priority: row.get(6)?,
            due_date: row.get(7)?,
            completed_at: row.get(8)?,
            notes: row.get(9)?,
            sort_order: row.get(10)?,
            created_at: row.get(11)?,
            updated_at: row.get(12)?,
        })
    })
    .map_err(|e| AppError::NotFound(format!("Task not found: {}: {}", id, e)))
}

pub fn list_tasks(conn: &Connection, project_id: &str) -> Result<Vec<ProjectTaskRecord>, AppError> {
    let mut stmt = conn.prepare(
        r#"
        SELECT
            id, project_id, milestone_id, title, description, status, priority,
            due_date, completed_at, notes, sort_order, created_at, updated_at
        FROM project_tasks
        WHERE project_id = ?1
        ORDER BY sort_order ASC, created_at ASC
        "#,
    )?;

    let iter = stmt.query_map([project_id], |row| {
        Ok(ProjectTaskRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            milestone_id: row.get(2)?,
            title: row.get(3)?,
            description: row.get(4)?,
            status: row.get(5)?,
            priority: row.get(6)?,
            due_date: row.get(7)?,
            completed_at: row.get(8)?,
            notes: row.get(9)?,
            sort_order: row.get(10)?,
            created_at: row.get(11)?,
            updated_at: row.get(12)?,
        })
    })?;

    let mut tasks = Vec::new();
    for t in iter {
        tasks.push(t?);
    }
    Ok(tasks)
}

// ============================================================================
// Notes Repository Functions
// ============================================================================

pub fn create_note(
    conn: &Connection,
    input: CreateNoteInput,
) -> Result<ProjectNoteRecord, AppError> {
    if input.title.trim().is_empty() {
        return Err(AppError::Validation("Note title cannot be empty".into()));
    }

    let note_type = input.note_type.unwrap_or_else(|| "general".to_string());
    if !VALID_NOTE_TYPES.contains(&note_type.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid note type: {}",
            note_type
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        r#"
        INSERT INTO project_notes (id, project_id, title, content, note_type, created_at, updated_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
        "#,
        params![id, input.project_id, input.title.trim(), input.content, note_type, now],
    )?;

    get_note(conn, &id)
}

pub fn update_note(
    conn: &Connection,
    input: UpdateNoteInput,
) -> Result<ProjectNoteRecord, AppError> {
    let existing = get_note(conn, &input.id)?;
    let now = Utc::now().to_rfc3339();

    let title = input.title.unwrap_or(existing.title);
    if title.trim().is_empty() {
        return Err(AppError::Validation("Note title cannot be empty".into()));
    }

    let content = input.content.unwrap_or(existing.content);
    let note_type = input.note_type.unwrap_or(existing.note_type);
    if !VALID_NOTE_TYPES.contains(&note_type.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid note type: {}",
            note_type
        )));
    }

    conn.execute(
        "UPDATE project_notes SET title = ?1, content = ?2, note_type = ?3, updated_at = ?4 WHERE id = ?5",
        params![title.trim(), content, note_type, now, input.id],
    )?;

    get_note(conn, &input.id)
}

pub fn delete_note(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let affected = conn.execute("DELETE FROM project_notes WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

pub fn get_note(conn: &Connection, id: &str) -> Result<ProjectNoteRecord, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, title, content, note_type, created_at, updated_at FROM project_notes WHERE id = ?1"
    )?;

    stmt.query_row([id], |row| {
        Ok(ProjectNoteRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            content: row.get(3)?,
            note_type: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    })
    .map_err(|e| AppError::NotFound(format!("Note not found: {}: {}", id, e)))
}

pub fn list_notes(conn: &Connection, project_id: &str) -> Result<Vec<ProjectNoteRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, title, content, note_type, created_at, updated_at FROM project_notes WHERE project_id = ?1 ORDER BY updated_at DESC"
    )?;

    let iter = stmt.query_map([project_id], |row| {
        Ok(ProjectNoteRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            content: row.get(3)?,
            note_type: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    })?;

    let mut notes = Vec::new();
    for n in iter {
        notes.push(n?);
    }
    Ok(notes)
}

// ============================================================================
// Links Repository Functions
// ============================================================================

pub fn create_link(
    conn: &Connection,
    input: CreateLinkInput,
) -> Result<ProjectLinkRecord, AppError> {
    if input.label.trim().is_empty() {
        return Err(AppError::Validation("Link label cannot be empty".into()));
    }
    if input.url.trim().is_empty() {
        return Err(AppError::Validation("Link URL cannot be empty".into()));
    }

    let link_type = input.link_type.unwrap_or_else(|| "doc".to_string());
    if !VALID_LINK_TYPES.contains(&link_type.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid link type: {}",
            link_type
        )));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO project_links (id, project_id, label, url, link_type, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, input.project_id, input.label.trim(), input.url.trim(), link_type, now],
    )?;

    Ok(ProjectLinkRecord {
        id,
        project_id: input.project_id,
        label: input.label.trim().to_string(),
        url: input.url.trim().to_string(),
        link_type,
        created_at: now,
    })
}

pub fn delete_link(conn: &Connection, id: &str) -> Result<bool, AppError> {
    let affected = conn.execute("DELETE FROM project_links WHERE id = ?1", [id])?;
    Ok(affected > 0)
}

pub fn list_links(conn: &Connection, project_id: &str) -> Result<Vec<ProjectLinkRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, label, url, link_type, created_at FROM project_links WHERE project_id = ?1 ORDER BY created_at ASC"
    )?;

    let iter = stmt.query_map([project_id], |row| {
        Ok(ProjectLinkRecord {
            id: row.get(0)?,
            project_id: row.get(1)?,
            label: row.get(2)?,
            url: row.get(3)?,
            link_type: row.get(4)?,
            created_at: row.get(5)?,
        })
    })?;

    let mut links = Vec::new();
    for l in iter {
        links.push(l?);
    }
    Ok(links)
}

/// Applies an approved repository profile proposal to a project and records the
/// corresponding `sync_outbox` mutation inside the caller's active transaction/savepoint.
pub fn apply_profile_proposal_in_tx(
    conn: &Connection,
    project_id: &str,
    proposal_type: &str,
    proposed_value: &str,
    now: &str,
) -> Result<bool, AppError> {
    let affected = match proposal_type {
        "tech_stack" => conn.execute(
            "UPDATE projects SET tech_stack = ?1, updated_at = ?2 WHERE id = ?3",
            params![proposed_value, now, project_id],
        )?,
        "description" => conn.execute(
            "UPDATE projects SET description = ?1, updated_at = ?2 WHERE id = ?3",
            params![proposed_value, now, project_id],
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
            params![proposed_value, now, project_id],
        )?,
        _ => 0,
    };

    if affected > 0 {
        if let Some(updated_project) = get_project(conn, project_id)? {
            let payload = serde_json::to_value(&updated_project)
                .map_err(|e| AppError::System(format!("Project serialization failed: {}", e)))?;
            crate::db::sync_outbox::record_mutation_in_tx(
                conn,
                "project",
                &updated_project.id,
                crate::db::sync_outbox::OutboxOperation::Update,
                &payload,
            )?;
        }
    }

    Ok(affected > 0)
}
