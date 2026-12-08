use crate::db::anime::{self, AnimeFilter, AnimeRecord};
use crate::db::books::{self, BookFilter, BookRecord};
use crate::db::games::{self, GameFilter, GameRecord};
use crate::db::ideas::{self, IdeaRecord};
use crate::db::movies::{self, MovieFilter, MovieRecord};
use crate::db::projects::{self, ProjectFilter, ProjectRecord};
use crate::db::series::{self, SeriesFilter, SeriesRecord};
use crate::db::websites::{self, Website, WebsiteFilter};
use crate::error::AppError;
use crate::services::sync::domain_apply::apply_domain_create_or_update;
use chrono::Utc;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullLibraryExport {
    pub format_version: u32,
    pub app_identifier: String,
    pub exported_at: String,
    pub websites: Vec<Website>,
    pub games: Vec<GameRecord>,
    pub movies: Vec<MovieRecord>,
    pub series: Vec<SeriesRecord>,
    pub anime: Vec<AnimeRecord>,
    pub books: Vec<BookRecord>,
    pub projects: Vec<ProjectRecord>,
    pub ideas: Vec<IdeaRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub websites_imported: usize,
    pub games_imported: usize,
    pub movies_imported: usize,
    pub series_imported: usize,
    pub anime_imported: usize,
    pub books_imported: usize,
    pub projects_imported: usize,
    pub ideas_imported: usize,
    pub total_imported: usize,
}

/// Helper to escape CSV field values according to RFC 4180
pub fn escape_csv_field(val: &str) -> String {
    if val.contains(',') || val.contains('"') || val.contains('\n') || val.contains('\r') {
        let escaped = val.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    } else {
        val.to_string()
    }
}

/// Helper to parse standard CSV lines, respecting quoted fields
pub fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    // Escaped quote
                    current.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(current.trim().to_string());
            current = String::new();
        } else {
            current.push(c);
        }
    }
    fields.push(current.trim().to_string());
    fields
}

/// Exports all 8 libraries into a comprehensive JSON envelope.
pub fn export_full_library_json(conn: &Connection) -> Result<FullLibraryExport, AppError> {
    let websites = websites::list_websites(conn, WebsiteFilter::default())?;
    let games = games::list_games(conn, GameFilter::default())?;
    let movies = movies::list_movies(conn, MovieFilter::default())?;
    let series = series::list_series(conn, SeriesFilter::default())?;
    let anime = anime::list_anime(conn, AnimeFilter::default())?;
    let books = books::list_books(conn, BookFilter::default())?;
    let projects = projects::list_projects(conn, ProjectFilter::default())?;
    let ideas = ideas::list_ideas(conn)?;

    Ok(FullLibraryExport {
        format_version: 1,
        app_identifier: "com.personaldesktophub.app".to_string(),
        exported_at: Utc::now().to_rfc3339(),
        websites,
        games,
        movies,
        series,
        anime,
        books,
        projects,
        ideas,
    })
}

/// Imports all 8 libraries from a JSON envelope transactionally.
pub fn import_full_library_json(
    conn: &mut Connection,
    export_data: &FullLibraryExport,
) -> Result<ImportSummary, AppError> {
    if export_data.format_version == 0 {
        return Err(AppError::Validation(
            "Invalid import payload: missing or zero format_version".to_string(),
        ));
    }

    let tx = conn
        .transaction()
        .map_err(|e| AppError::System(format!("Failed to begin import transaction: {}", e)))?;

    let mut summary = ImportSummary {
        websites_imported: 0,
        games_imported: 0,
        movies_imported: 0,
        series_imported: 0,
        anime_imported: 0,
        books_imported: 0,
        projects_imported: 0,
        ideas_imported: 0,
        total_imported: 0,
    };

    // 1. Websites
    for w in &export_data.websites {
        let val = serde_json::to_value(w)
            .map_err(|e| AppError::Validation(format!("Website serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "website", &w.id, &val)?;
        summary.websites_imported += 1;
    }

    // 2. Games
    for g in &export_data.games {
        let val = serde_json::to_value(g)
            .map_err(|e| AppError::Validation(format!("Game serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "game", &g.id, &val)?;
        summary.games_imported += 1;
    }

    // 3. Movies
    for m in &export_data.movies {
        let val = serde_json::to_value(m)
            .map_err(|e| AppError::Validation(format!("Movie serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "movie", &m.id, &val)?;
        summary.movies_imported += 1;
    }

    // 4. Series
    for s in &export_data.series {
        let val = serde_json::to_value(s)
            .map_err(|e| AppError::Validation(format!("Series serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "series", &s.id, &val)?;
        summary.series_imported += 1;
    }

    // 5. Anime
    for a in &export_data.anime {
        let val = serde_json::to_value(a)
            .map_err(|e| AppError::Validation(format!("Anime serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "anime", &a.id, &val)?;
        summary.anime_imported += 1;
    }

    // 6. Books
    for b in &export_data.books {
        let val = serde_json::to_value(b)
            .map_err(|e| AppError::Validation(format!("Book serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "book", &b.id, &val)?;
        summary.books_imported += 1;
    }

    // 7. Projects
    for p in &export_data.projects {
        let val = serde_json::to_value(p)
            .map_err(|e| AppError::Validation(format!("Project serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "project", &p.id, &val)?;
        summary.projects_imported += 1;
    }

    // 8. Ideas
    for i in &export_data.ideas {
        let val = serde_json::to_value(i)
            .map_err(|e| AppError::Validation(format!("Idea serialization failed: {}", e)))?;
        apply_domain_create_or_update(&tx, "idea", &i.id, &val)?;
        summary.ideas_imported += 1;
    }

    tx.commit()
        .map_err(|e| AppError::System(format!("Failed to commit import transaction: {}", e)))?;

    summary.total_imported = summary.websites_imported
        + summary.games_imported
        + summary.movies_imported
        + summary.series_imported
        + summary.anime_imported
        + summary.books_imported
        + summary.projects_imported
        + summary.ideas_imported;

    Ok(summary)
}

/// Exports a single entity library as standard RFC 4180 CSV.
pub fn export_library_csv(conn: &Connection, entity_type: &str) -> Result<String, AppError> {
    let mut csv = String::new();

    match entity_type {
        "website" | "websites" => {
            csv.push_str("id,title,raw_url,category,tags,is_favorite,is_archived,created_at\n");
            let items = websites::list_websites(conn, WebsiteFilter::default())?;
            for item in items {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{}\n",
                    escape_csv_field(&item.id),
                    escape_csv_field(&item.title),
                    escape_csv_field(&item.raw_url),
                    escape_csv_field(item.category_name.as_deref().unwrap_or("")),
                    escape_csv_field(&item.tags.join(";")),
                    item.is_favorite,
                    item.is_archived,
                    escape_csv_field(&item.created_at)
                ));
            }
        }
        "book" | "books" => {
            csv.push_str(
                "id,title,authors,isbn10,publication_year,current_page,page_count,status,rating\n",
            );
            let items = books::list_books(conn, BookFilter::default())?;
            for item in items {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{}\n",
                    escape_csv_field(&item.id),
                    escape_csv_field(&item.title),
                    escape_csv_field(&item.authors),
                    escape_csv_field(item.isbn10.as_deref().unwrap_or("")),
                    item.publication_year.map(|v| v.to_string()).unwrap_or_default(),
                    item.current_page,
                    item.page_count.map(|v| v.to_string()).unwrap_or_default(),
                    escape_csv_field(&item.status),
                    item.rating.map(|v| v.to_string()).unwrap_or_default()
                ));
            }
        }
        "movie" | "movies" => {
            csv.push_str("id,title,release_year,director,status,rating,duration_minutes\n");
            let items = movies::list_movies(conn, MovieFilter::default())?;
            for item in items {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    escape_csv_field(&item.id),
                    escape_csv_field(&item.title),
                    item.release_year.map(|v| v.to_string()).unwrap_or_default(),
                    escape_csv_field(item.director.as_deref().unwrap_or("")),
                    escape_csv_field(&item.status),
                    item.rating.map(|v| v.to_string()).unwrap_or_default(),
                    item.runtime_minutes.map(|v| v.to_string()).unwrap_or_default()
                ));
            }
        }
        "game" | "games" => {
            csv.push_str("id,title,developer,status,hours_played,completion_percentage,rating\n");
            let items = games::list_games(conn, GameFilter::default())?;
            for item in items {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    escape_csv_field(&item.id),
                    escape_csv_field(&item.title),
                    escape_csv_field(item.developer.as_deref().unwrap_or("")),
                    escape_csv_field(&item.status),
                    item.hours_played,
                    item.completion_percentage,
                    item.rating.map(|v| v.to_string()).unwrap_or_default()
                ));
            }
        }
        "idea" | "ideas" => {
            csv.push_str("id,title,raw_input,summary,status,created_at\n");
            let items = ideas::list_ideas(conn)?;
            for item in items {
                csv.push_str(&format!(
                    "{},{},{},{},{},{}\n",
                    escape_csv_field(&item.id),
                    escape_csv_field(&item.title),
                    escape_csv_field(&item.raw_input),
                    escape_csv_field(item.summary.as_deref().unwrap_or("")),
                    escape_csv_field(&item.status),
                    escape_csv_field(&item.created_at)
                ));
            }
        }
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported entity type for CSV export: '{}'",
                entity_type
            )));
        }
    }

    Ok(csv)
}

/// RFC 4180 CSV parser that handles quoted fields containing commas, escaped quotes, and embedded newlines.
fn parse_csv_records(content: &str) -> Vec<Vec<String>> {
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = content.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if !(row.len() == 1 && row[0].trim().is_empty()) {
                        records.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if !(row.len() == 1 && row[0].trim().is_empty()) {
                        records.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(c),
            }
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if !(row.len() == 1 && row[0].trim().is_empty()) {
            records.push(row);
        }
    }

    records
}

/// Imports entities from a CSV string transactionally.
pub fn import_library_csv(
    conn: &mut Connection,
    entity_type: &str,
    csv_content: &str,
) -> Result<usize, AppError> {
    let records = parse_csv_records(csv_content);
    if records.len() <= 1 {
        return Ok(0); // empty or header only
    }

    let tx = conn
        .transaction()
        .map_err(|e| AppError::System(format!("Failed to begin CSV import transaction: {}", e)))?;
    let mut imported = 0;

    match entity_type {
        "website" | "websites" => {
            for cols in &records[1..] {
                if cols.len() >= 3 {
                    let id = if !cols[0].is_empty() {
                        cols[0].clone()
                    } else {
                        uuid::Uuid::new_v4().to_string()
                    };
                    let title = &cols[1];
                    let raw_url = &cols[2];
                    let (clean_raw_url, normalized_url) =
                        websites::validate_and_normalize_url(raw_url)?;
                    let payload = serde_json::json!({
                        "id": id,
                        "title": title,
                        "raw_url": clean_raw_url,
                        "normalized_url": normalized_url,
                    });
                    apply_domain_create_or_update(&tx, "website", &id, &payload)?;
                    imported += 1;
                }
            }
        }
        "book" | "books" => {
            for cols in &records[1..] {
                if cols.len() >= 3 {
                    let id = if !cols[0].is_empty() {
                        cols[0].clone()
                    } else {
                        uuid::Uuid::new_v4().to_string()
                    };
                    let title = &cols[1];
                    let authors = &cols[2];
                    let raw_status = cols.get(7).map(|s| s.trim()).unwrap_or("");
                    let status = if books::VALID_BOOK_STATUSES.contains(&raw_status) {
                        raw_status
                    } else {
                        "Want to Read"
                    };
                    let payload = serde_json::json!({
                        "id": id,
                        "title": title,
                        "authors": authors,
                        "status": status,
                    });
                    apply_domain_create_or_update(&tx, "book", &id, &payload)?;
                    imported += 1;
                }
            }
        }
        "movie" | "movies" => {
            for cols in &records[1..] {
                if cols.len() >= 2 {
                    let id = if !cols[0].is_empty() {
                        cols[0].clone()
                    } else {
                        uuid::Uuid::new_v4().to_string()
                    };
                    let title = &cols[1];
                    let raw_status = cols.get(4).map(|s| s.trim()).unwrap_or("");
                    let status = if movies::VALID_MOVIE_STATUSES.contains(&raw_status) {
                        raw_status
                    } else {
                        "Watchlist"
                    };
                    let payload = serde_json::json!({
                        "id": id,
                        "title": title,
                        "status": status,
                    });
                    apply_domain_create_or_update(&tx, "movie", &id, &payload)?;
                    imported += 1;
                }
            }
        }
        "game" | "games" => {
            for cols in &records[1..] {
                if cols.len() >= 2 {
                    let id = if !cols[0].is_empty() {
                        cols[0].clone()
                    } else {
                        uuid::Uuid::new_v4().to_string()
                    };
                    let title = &cols[1];
                    let raw_status = cols.get(3).map(|s| s.trim()).unwrap_or("");
                    let status = if games::VALID_GAME_STATUSES.contains(&raw_status) {
                        raw_status
                    } else {
                        "Backlog"
                    };
                    let payload = serde_json::json!({
                        "id": id,
                        "title": title,
                        "status": status,
                    });
                    apply_domain_create_or_update(&tx, "game", &id, &payload)?;
                    imported += 1;
                }
            }
        }
        "idea" | "ideas" => {
            for cols in &records[1..] {
                if cols.len() >= 2 {
                    let id = if !cols[0].is_empty() {
                        cols[0].clone()
                    } else {
                        uuid::Uuid::new_v4().to_string()
                    };
                    let title = &cols[1];
                    let raw = if cols.len() > 2 { &cols[2] } else { title };
                    let raw_status = cols.get(4).map(|s| s.trim()).unwrap_or("");
                    let status = if ideas::VALID_IDEA_STATUSES.contains(&raw_status) {
                        raw_status
                    } else {
                        "captured"
                    };
                    let payload = serde_json::json!({
                        "id": id,
                        "title": title,
                        "raw_input": raw,
                        "status": status,
                    });
                    apply_domain_create_or_update(&tx, "idea", &id, &payload)?;
                    imported += 1;
                }
            }
        }
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported entity type for CSV import: '{}'",
                entity_type
            )));
        }
    }

    tx.commit()
        .map_err(|e| AppError::System(format!("Failed to commit CSV import transaction: {}", e)))?;
    Ok(imported)
}
