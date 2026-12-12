use crate::db::DbManager;
use crate::error::AppError;
use crate::services::ai::openrouter::OpenRouterClient;
use crate::services::sync::{SyncEngine, SyncInboxItem};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Mutex;

pub const AUTO_SAVE_CONFIDENCE_THRESHOLD: f64 = 0.85;

const AUTO_SAVABLE_TYPES: &[&str] = &[
    "movie", "book", "series", "anime", "game", "website", "idea",
];

const ALL_KNOWN_TYPES: &[&str] = &[
    "movie", "book", "series", "anime", "game", "website", "idea", "project", "unknown",
];

const CLASSIFICATION_SYSTEM_PROMPT: &str = r#"You are a fast, accurate personal library classifier.
The user sends short messages from Telegram (usually a title of a movie, book, TV series, anime, video game, website, or quick idea).

Classify the message into ONE primary entity_type from:
- "movie" (feature films, documentaries)
- "book" (novels, non-fiction books, manga volumes if explicitly book)
- "series" (TV shows, web series, K-dramas, mini-series)
- "anime" (Japanese animation series or anime films)
- "game" (video games)
- "website" (URLs or specific web tools/sites)
- "idea" (personal notes, thoughts, to-dos, concepts)
- "project" (software/coding/engineering projects the user wants to build)
- "unknown" (cannot tell)

Respond with ONLY a single JSON object (no markdown, no extra text):
{
  "entity_type": "movie",
  "title": "Clean Title",
  "creator": "Director or Author or Studio or null",
  "year": 2010,
  "confidence": 0.95,
  "reason": "Short 1-sentence explanation",
  "alternatives": []
}

STRICT CONFIDENCE RULES:
1. If the title is clearly one primary medium (e.g. "Inception" -> movie, "Atomic Habits" -> book, "Hollow Knight" -> game, "Breaking Bad" -> series, "Steins;Gate" -> anime), set confidence between 0.90 and 0.99.
2. If the title is famously BOTH a book and a movie/series/anime (e.g. "Dune", "Harry Potter", "The Martian", "The Witcher", "Death Note" if ambiguous) and the user did not specify which medium, set confidence <= 0.65 and include the competing types in "alternatives" (e.g. ["book", "movie"]).
3. If the message is vague, too short to identify, or could be multiple unrelated things, set confidence <= 0.55.
4. Never fabricate URLs. Keep "reason" under 120 characters."#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InboxClassification {
    pub entity_type: String,
    pub title: String,
    pub creator: Option<String>,
    pub year: Option<i32>,
    pub confidence: f64,
    pub reason: String,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoSortItemOutcome {
    pub source: String,
    pub external_id: String,
    pub action: String, // "auto_saved" | "needs_review" | "skipped" | "error"
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub title: Option<String>,
    pub confidence: f64,
    pub reason: String,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoSortSummary {
    pub processed_count: usize,
    pub auto_saved_count: usize,
    pub needs_review_count: usize,
    pub skipped_count: usize,
    pub used_openrouter: bool,
    pub openrouter_error: Option<String>,
    pub items: Vec<AutoSortItemOutcome>,
}

#[derive(Debug, Deserialize)]
struct RawModelClassification {
    entity_type: Option<String>,
    title: Option<String>,
    creator: Option<String>,
    year: Option<i32>,
    confidence: Option<f64>,
    reason: Option<String>,
    #[serde(default)]
    alternatives: Vec<String>,
}

pub struct InboxClassifier;

impl InboxClassifier {
    /// Detects if a capture is project/code-related and must NEVER be sent to cloud AI.
    pub fn is_project_capture(raw_text: &str, command: Option<&str>) -> bool {
        if let Some(cmd) = command {
            if cmd.trim().eq_ignore_ascii_case("/project") {
                return true;
            }
        }
        let lower = raw_text.to_lowercase();
        let project_markers = [
            "/home/",
            "~/projects",
            "git clone",
            "github.com/",
            ".env",
            "api_key",
            "secret_key",
            "cargo.toml",
            "package.json",
            "src-tauri",
            "my project:",
            "project idea:",
            "repo:",
        ];
        project_markers.iter().any(|m| lower.contains(m))
    }

    /// Step 1: Fast, deterministic local classification (zero network, zero cost).
    /// Returns `Some(classification)` when local rules can decide immediately or must block cloud egress.
    pub fn classify_local_rules(item: &SyncInboxItem) -> Option<InboxClassification> {
        let raw_text = item
            .payload
            .get("raw_text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        let command = item
            .payload
            .get("command")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_lowercase());
        let detected_url = item
            .payload
            .get("detected_url")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"));

        if raw_text.is_empty() && detected_url.is_none() {
            return Some(InboxClassification {
                entity_type: "unknown".to_string(),
                title: "Empty message".to_string(),
                creator: None,
                year: None,
                confidence: 0.0,
                reason: "Message has no text or link.".to_string(),
                alternatives: vec![],
                provider: "rule".to_string(),
            });
        }

        // Privacy boundary: project captures NEVER leave the machine and always require owner review.
        if Self::is_project_capture(raw_text, command.as_deref()) {
            let clean = strip_slash_command(raw_text);
            return Some(InboxClassification {
                entity_type: "project".to_string(),
                title: truncate_title(&clean, 80),
                creator: None,
                year: None,
                confidence: 0.50,
                reason: "Project items stay local and require your confirmation.".to_string(),
                alternatives: vec!["idea".to_string()],
                provider: "rule".to_string(),
            });
        }

        // Explicit slash commands for non-project types
        if let Some(ref cmd) = command {
            let mapped = match cmd.as_str() {
                "/movie" => Some("movie"),
                "/book" => Some("book"),
                "/series" => Some("series"),
                "/anime" => Some("anime"),
                "/game" => Some("game"),
                "/website" | "/web" | "/link" | "/url" => Some("website"),
                "/idea" => Some("idea"),
                _ => None,
            };
            if let Some(entity_type) = mapped {
                let clean = strip_slash_command(raw_text);
                // Website still needs a valid URL (or bare domain like example.com) to auto-save cleanly
                let first_tok = clean.split_whitespace().next().unwrap_or("");
                let looks_like_domain = first_tok.contains('.') && !first_tok.starts_with('/') && first_tok.len() >= 4;
                if entity_type == "website" && detected_url.is_none() && !clean.starts_with("http") && !looks_like_domain
                {
                    return Some(InboxClassification {
                        entity_type: "website".to_string(),
                        title: truncate_title(&clean, 80),
                        creator: None,
                        year: None,
                        confidence: 0.60,
                        reason: "Marked as website, but no valid URL was detected.".to_string(),
                        alternatives: vec![],
                        provider: "rule".to_string(),
                    });
                }
                return Some(InboxClassification {
                    entity_type: entity_type.to_string(),
                    title: truncate_title(&clean, 80),
                    creator: None,
                    year: None,
                    confidence: 0.98,
                    reason: format!("Matched explicit {} command.", cmd),
                    alternatives: vec![],
                    provider: "rule".to_string(),
                });
            }
        }

        // Explicit HTTP(S) URL detected -> Website
        if let Some(url) = detected_url {
            let title_candidate = raw_text
                .replace(url, "")
                .trim()
                .trim_matches(|c: char| c == '-' || c == ':' || c == '|')
                .trim()
                .to_string();
            let title = if title_candidate.is_empty() {
                url::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(|h| h.to_string()))
                    .unwrap_or_else(|| "Saved Website".to_string())
            } else {
                truncate_title(&title_candidate, 80)
            };
            return Some(InboxClassification {
                entity_type: "website".to_string(),
                title,
                creator: None,
                year: None,
                confidence: 0.95,
                reason: "Detected web link.".to_string(),
                alternatives: vec![],
                provider: "rule".to_string(),
            });
        }

        // Otherwise, let OpenRouter classify plain text (movies, books, games, etc.)
        None
    }

    /// Parses and validates untrusted JSON returned by OpenRouter.
    pub fn parse_model_classification(
        raw_json: &str,
        fallback_text: &str,
    ) -> Result<InboxClassification, AppError> {
        let parsed: RawModelClassification = serde_json::from_str(raw_json).map_err(|e| {
            AppError::Validation(format!("Model returned invalid JSON: {}", e))
        })?;

        let entity_type = parsed
            .entity_type
            .unwrap_or_else(|| "unknown".to_string())
            .trim()
            .to_lowercase();
        let entity_type = if ALL_KNOWN_TYPES.contains(&entity_type.as_str()) {
            entity_type
        } else {
            "unknown".to_string()
        };

        let title = parsed
            .title
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| truncate_title(fallback_text, 80));

        let creator = parsed
            .creator
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("null") && !c.eq_ignore_ascii_case("unknown"));

        let year = parsed.year.filter(|y| (1800..=2100).contains(y));

        let mut confidence = parsed.confidence.unwrap_or(0.0).clamp(0.0, 1.0);
        // Never allow project or unknown to cross auto-save threshold
        if entity_type == "project" || entity_type == "unknown" {
            confidence = confidence.min(0.60);
        }

        let mut alternatives: Vec<String> = parsed
            .alternatives
            .into_iter()
            .map(|a| a.trim().to_lowercase())
            .filter(|a| AUTO_SAVABLE_TYPES.contains(&a.as_str()) && a != &entity_type)
            .collect();
        alternatives.sort();
        alternatives.dedup();

        let reason = parsed
            .reason
            .map(|r| truncate_title(r.trim(), 160))
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| "Classified by AI.".to_string());

        Ok(InboxClassification {
            entity_type,
            title: truncate_title(&title, 100),
            creator,
            year,
            confidence,
            reason,
            alternatives,
            provider: "openrouter".to_string(),
        })
    }

    /// Builds domain entity payload JSON compatible with `SyncEngine::convert_capture`.
    pub fn build_entity_data(
        classification: &InboxClassification,
        raw_text: &str,
        detected_url: Option<&str>,
    ) -> serde_json::Value {
        match classification.entity_type.as_str() {
            "movie" => json!({
                "title": classification.title,
                "director": classification.creator,
                "release_year": classification.year,
                "status": "Plan to Watch",
                "notes": format!("Auto-saved from Inbox: {}", raw_text),
            }),
            "book" => json!({
                "title": classification.title,
                "authors": classification.creator.clone().unwrap_or_else(|| "Unknown".to_string()),
                "publication_year": classification.year,
                "status": "Want to Read",
                "notes": format!("Auto-saved from Inbox: {}", raw_text),
            }),
            "series" => json!({
                "title": classification.title,
                "network": classification.creator,
                "start_year": classification.year,
                "status": "Plan to Watch",
                "notes": format!("Auto-saved from Inbox: {}", raw_text),
            }),
            "anime" => json!({
                "title": classification.title,
                "studio": classification.creator,
                "format": "TV",
                "release_year": classification.year,
                "status": "Plan to Watch",
                "notes": format!("Auto-saved from Inbox: {}", raw_text),
            }),
            "game" => json!({
                "title": classification.title,
                "developer": classification.creator,
                "release_year": classification.year,
                "status": "Backlog",
                "notes": format!("Auto-saved from Inbox: {}", raw_text),
            }),
            "website" => {
                let url = detected_url
                    .map(|u| u.to_string())
                    .unwrap_or_else(|| {
                        let clean = strip_slash_command(raw_text);
                        if let Some(tok) = clean
                            .split_whitespace()
                            .find(|tok| tok.starts_with("http://") || tok.starts_with("https://"))
                        {
                            tok.to_string()
                        } else if let Some(tok) = clean
                            .split_whitespace()
                            .find(|tok| tok.contains('.') && !tok.starts_with('/') && tok.len() >= 4)
                        {
                            format!("https://{}", tok)
                        } else {
                            String::new()
                        }
                    });
                json!({
                    "url": url,
                    "title": classification.title,
                    "description": raw_text,
                    "notes": "Auto-saved from Inbox",
                    "tags": [],
                })
            }
            "idea" => json!({
                "title": classification.title,
                "raw_input": raw_text,
                "summary": classification.reason,
            }),
            _ => json!({
                "title": classification.title,
                "raw_input": raw_text,
            }),
        }
    }

    /// Saves `ai_suggestion` onto `sync_inbox.payload` so unsure items display AI guesses in the UI.
    fn persist_ai_suggestion(
        conn: &Connection,
        source: &str,
        external_id: &str,
        classification: &InboxClassification,
    ) -> Result<(), AppError> {
        let existing: Option<String> = conn
            .query_row(
                "SELECT payload FROM sync_inbox WHERE source = ?1 AND external_id = ?2",
                params![source, external_id],
                |row| row.get(0),
            )
            .ok();

        let mut payload_val = existing
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_else(|| json!({}));

        if let Some(obj) = payload_val.as_object_mut() {
            obj.insert(
                "ai_suggestion".to_string(),
                serde_json::to_value(classification).unwrap_or(json!(null)),
            );
        }

        let updated_json = serde_json::to_string(&payload_val)
            .map_err(|e| AppError::System(format!("Failed to serialize payload: {}", e)))?;

        conn.execute(
            "UPDATE sync_inbox SET payload = ?1 WHERE source = ?2 AND external_id = ?3",
            params![updated_json, source, external_id],
        )?;
        Ok(())
    }

    /// Classifies all waiting (`pending_review`) inbox items.
    /// High-confidence non-project items are auto-approved and saved to the library (moved to History).
    /// Unsure/ambiguous or project items stay in Inbox with `ai_suggestion` attached.
    pub async fn auto_sort_pending(
        db_mutex: &Mutex<DbManager>,
        openrouter: Option<&OpenRouterClient>,
    ) -> Result<AutoSortSummary, AppError> {
        // 1. Snapshot pending items without holding the DB mutex across network calls
        let pending_items = {
            let guard = db_mutex.lock().map_err(|_| AppError::LockPoisoned)?;
            SyncEngine::list_inbox(guard.connection(), Some("pending_review"), 50)
                .map_err(AppError::Database)?
        };

        let mut summary = AutoSortSummary {
            processed_count: 0,
            auto_saved_count: 0,
            needs_review_count: 0,
            skipped_count: 0,
            used_openrouter: false,
            openrouter_error: None,
            items: Vec::new(),
        };

        let mut rate_limited = false;

        for item in pending_items {
            if item.converted_entity_id.is_some() {
                summary.skipped_count += 1;
                continue;
            }
            summary.processed_count += 1;

            let raw_text = item
                .payload
                .get("raw_text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let detected_url = item
                .payload
                .get("detected_url")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"));

            // Step 1: Local rules & project privacy gate
            let classification = if let Some(local_cls) = Self::classify_local_rules(&item) {
                local_cls
            } else if let (Some(client), false) = (openrouter, rate_limited) {
                summary.used_openrouter = true;
                let user_prompt = format!("Classify this inbox message:\n\"{}\"", raw_text);
                match client
                    .chat_json(CLASSIFICATION_SYSTEM_PROMPT, &user_prompt)
                    .await
                {
                    Ok(json_str) => match Self::parse_model_classification(&json_str, &raw_text) {
                        Ok(cls) => cls,
                        Err(e) => InboxClassification {
                            entity_type: "unknown".to_string(),
                            title: truncate_title(&raw_text, 80),
                            creator: None,
                            year: None,
                            confidence: 0.0,
                            reason: format!("AI reply could not be parsed ({})", e),
                            alternatives: vec![],
                            provider: "openrouter".to_string(),
                        },
                    },
                    Err(e) => {
                        let msg = e.to_string();
                        if msg.contains("rate limit") || msg.contains("401/403") {
                            rate_limited = true;
                            summary.openrouter_error = Some(msg.clone());
                        } else if summary.openrouter_error.is_none() {
                            summary.openrouter_error = Some(msg.clone());
                        }
                        InboxClassification {
                            entity_type: "unknown".to_string(),
                            title: truncate_title(&raw_text, 80),
                            creator: None,
                            year: None,
                            confidence: 0.0,
                            reason: "AI unavailable right now — left in Inbox for your review."
                                .to_string(),
                            alternatives: vec![],
                            provider: "heuristic".to_string(),
                        }
                    }
                }
            } else {
                InboxClassification {
                    entity_type: "unknown".to_string(),
                    title: truncate_title(&raw_text, 80),
                    creator: None,
                    year: None,
                    confidence: 0.0,
                    reason: if openrouter.is_none() {
                        "Connect a free OpenRouter key in Settings to auto-sort plain text."
                            .to_string()
                    } else {
                        "Rate limit reached — left in Inbox for your review.".to_string()
                    },
                    alternatives: vec![],
                    provider: "heuristic".to_string(),
                }
            };

            let can_auto_save = classification.confidence >= AUTO_SAVE_CONFIDENCE_THRESHOLD
                && AUTO_SAVABLE_TYPES.contains(&classification.entity_type.as_str())
                && (classification.entity_type != "website"
                    || detected_url.is_some()
                    || raw_text.contains("http://")
                    || raw_text.contains("https://"));

            if can_auto_save {
                let batch_titles = if classification.provider == "rule" {
                    extract_batch_media_titles(&classification.entity_type, &raw_text)
                } else {
                    None
                };

                if let Some(titles) = batch_titles {
                    let mut enriched_batch: Vec<(String, serde_json::Value)> =
                        Vec::with_capacity(titles.len());
                    for title in titles {
                        let mut sub_cls = classification.clone();
                        sub_cls.title = title.clone();
                        sub_cls.creator = None;
                        sub_cls.year = None;
                        let item_raw = format!("/{} {}", classification.entity_type, title);
                        let mut entity_data =
                            Self::build_entity_data(&sub_cls, &item_raw, detected_url.as_deref());
                        if classification.entity_type == "movie"
                            || classification.entity_type == "series"
                        {
                            crate::metadata::wait_for_rate_limit("tmdb").await;
                        }
                        crate::metadata::enrich_entity_data(
                            &classification.entity_type,
                            &mut entity_data,
                            openrouter,
                        )
                        .await;
                        enriched_batch.push((title, entity_data));
                    }

                    let total_in_batch = enriched_batch.len();
                    let first_title = enriched_batch[0].0.clone();
                    let auto_note = format!(
                        "Auto-saved batch ({} {} items): {}",
                        total_in_batch, classification.entity_type, classification.reason
                    );

                    let batch_res: Result<(String, usize), AppError> = {
                        let mut guard = db_mutex.lock().map_err(|_| AppError::LockPoisoned)?;
                        let mut iter = enriched_batch.into_iter();
                        let (_, first_data) = iter.next().unwrap();

                        SyncEngine::update_inbox_review(
                            guard.connection(),
                            &item.source,
                            &item.external_id,
                            "approved",
                            Some(&auto_note),
                            item.user_tags.as_deref(),
                        )?;

                        let first_conv = SyncEngine::convert_capture(
                            guard.connection_mut(),
                            &item.source,
                            &item.external_id,
                            &classification.entity_type,
                            first_data,
                            Some(&auto_note),
                            item.user_tags.as_deref(),
                        )?;

                        let mut saved_count = 1usize;
                        for (_, data) in iter {
                            if create_extra_media_entity(
                                guard.connection_mut(),
                                &classification.entity_type,
                                data,
                            )
                            .is_ok()
                            {
                                saved_count += 1;
                            }
                        }

                        Ok((first_conv.entity_id, saved_count))
                    };

                    match batch_res {
                        Ok((first_entity_id, saved_count)) => {
                            summary.auto_saved_count += saved_count;
                            summary.items.push(AutoSortItemOutcome {
                                source: item.source,
                                external_id: item.external_id,
                                action: "auto_saved".to_string(),
                                entity_type: Some(classification.entity_type),
                                entity_id: Some(first_entity_id),
                                title: Some(if saved_count > 1 {
                                    format!("{} (+{} more)", first_title, saved_count - 1)
                                } else {
                                    first_title
                                }),
                                confidence: classification.confidence,
                                reason: format!("Saved {} items from batch command.", saved_count),
                                alternatives: classification.alternatives,
                                provider: classification.provider,
                            });
                        }
                        Err(e) => {
                            if let Ok(guard) = db_mutex.lock() {
                                let _ = SyncEngine::update_inbox_review(
                                    guard.connection(),
                                    &item.source,
                                    &item.external_id,
                                    "pending_review",
                                    item.user_notes.as_deref(),
                                    item.user_tags.as_deref(),
                                );
                                let _ = Self::persist_ai_suggestion(
                                    guard.connection(),
                                    &item.source,
                                    &item.external_id,
                                    &classification,
                                );
                            }
                            summary.needs_review_count += 1;
                            summary.items.push(AutoSortItemOutcome {
                                source: item.source,
                                external_id: item.external_id,
                                action: "needs_review".to_string(),
                                entity_type: Some(classification.entity_type),
                                entity_id: None,
                                title: Some(classification.title),
                                confidence: classification.confidence,
                                reason: format!("Could not auto-save batch ({})", e),
                                alternatives: classification.alternatives,
                                provider: classification.provider,
                            });
                        }
                    }
                    continue;
                }

                let mut entity_data =
                    Self::build_entity_data(&classification, &raw_text, detected_url.as_deref());
                crate::metadata::enrich_entity_data(
                    &classification.entity_type,
                    &mut entity_data,
                    openrouter,
                )
                .await;
                let auto_note = format!(
                    "Auto-saved ({}, {}%): {}",
                    classification.entity_type,
                    (classification.confidence * 100.0).round() as i32,
                    classification.reason
                );

                let convert_res = {
                    let mut guard = db_mutex.lock().map_err(|_| AppError::LockPoisoned)?;
                    // Approve first, then convert atomically
                    let approve_res = SyncEngine::update_inbox_review(
                        guard.connection(),
                        &item.source,
                        &item.external_id,
                        "approved",
                        Some(&auto_note),
                        item.user_tags.as_deref(),
                    );
                    match approve_res {
                        Ok(_) => SyncEngine::convert_capture(
                            guard.connection_mut(),
                            &item.source,
                            &item.external_id,
                            &classification.entity_type,
                            entity_data,
                            Some(&auto_note),
                            item.user_tags.as_deref(),
                        ),
                        Err(e) => Err(e),
                    }
                };

                match convert_res {
                    Ok(conv) => {
                        summary.auto_saved_count += 1;
                        summary.items.push(AutoSortItemOutcome {
                            source: item.source,
                            external_id: item.external_id,
                            action: "auto_saved".to_string(),
                            entity_type: Some(conv.entity_type),
                            entity_id: Some(conv.entity_id),
                            title: Some(classification.title),
                            confidence: classification.confidence,
                            reason: classification.reason,
                            alternatives: classification.alternatives,
                            provider: classification.provider,
                        });
                    }
                    Err(e) => {
                        // Revert back to pending_review if conversion failed so the user can review it
                        if let Ok(guard) = db_mutex.lock() {
                            let _ = SyncEngine::update_inbox_review(
                                guard.connection(),
                                &item.source,
                                &item.external_id,
                                "pending_review",
                                item.user_notes.as_deref(),
                                item.user_tags.as_deref(),
                            );
                            let _ = Self::persist_ai_suggestion(
                                guard.connection(),
                                &item.source,
                                &item.external_id,
                                &classification,
                            );
                        }
                        summary.needs_review_count += 1;
                        summary.items.push(AutoSortItemOutcome {
                            source: item.source,
                            external_id: item.external_id,
                            action: "needs_review".to_string(),
                            entity_type: Some(classification.entity_type),
                            entity_id: None,
                            title: Some(classification.title),
                            confidence: classification.confidence,
                            reason: format!("Could not auto-save ({})", e),
                            alternatives: classification.alternatives,
                            provider: classification.provider,
                        });
                    }
                }
            } else {
                // Keep in Inbox and attach AI suggestion for one-click user confirmation
                if let Ok(guard) = db_mutex.lock() {
                    let _ = Self::persist_ai_suggestion(
                        guard.connection(),
                        &item.source,
                        &item.external_id,
                        &classification,
                    );
                }
                summary.needs_review_count += 1;
                summary.items.push(AutoSortItemOutcome {
                    source: item.source,
                    external_id: item.external_id,
                    action: "needs_review".to_string(),
                    entity_type: if classification.entity_type == "unknown" {
                        None
                    } else {
                        Some(classification.entity_type)
                    },
                    entity_id: None,
                    title: Some(classification.title),
                    confidence: classification.confidence,
                    reason: classification.reason,
                    alternatives: classification.alternatives,
                    provider: classification.provider,
                });
            }
        }

        Ok(summary)
    }
}

fn strip_slash_command(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(rest) = trimmed.strip_prefix('/') {
        if let Some(idx) = rest.find(char::is_whitespace) {
            return rest[idx..].trim().to_string();
        }
    }
    trimmed.to_string()
}

fn truncate_title(text: &str, max_chars: usize) -> String {
    let first_line = text.lines().next().unwrap_or(text).trim();
    if first_line.chars().count() <= max_chars {
        first_line.to_string()
    } else {
        first_line.chars().take(max_chars).collect()
    }
}

const BATCH_MEDIA_TYPES: &[&str] = &["movie", "series", "book", "anime", "game"];
const MAX_BATCH_ITEMS_PER_MESSAGE: usize = 25;

fn clean_list_entry(raw: &str) -> String {
    let mut s = raw.trim();
    // Strip leading bullets like "-", "*", "•"
    while let Some(rest) = s
        .strip_prefix('-')
        .or_else(|| s.strip_prefix('*'))
        .or_else(|| s.strip_prefix('•'))
    {
        s = rest.trim_start();
    }
    // Strip leading numbering like "1. ", "10) ", "2 - "
    let bytes = s.as_bytes();
    let mut digits = 0;
    while digits < bytes.len() && bytes[digits].is_ascii_digit() {
        digits += 1;
    }
    if digits > 0 && digits < bytes.len() {
        let after = &s[digits..];
        if let Some(rest) = after
            .strip_prefix('.')
            .or_else(|| after.strip_prefix(')'))
            .or_else(|| after.strip_prefix(':'))
        {
            s = rest.trim_start();
        }
    }
    s.trim().trim_matches('"').trim().to_string()
}

/// Extracts multiple titles from a single slash-command media message such as:
/// `/movie Inception, Interstellar, Tenet` or `/movie\n1. Inception\n2. Interstellar`.
/// Returns `Some(titles)` only when 2 or more distinct titles are detected.
pub fn extract_batch_media_titles(entity_type: &str, raw_text: &str) -> Option<Vec<String>> {
    if !BATCH_MEDIA_TYPES.contains(&entity_type) {
        return None;
    }
    let body = strip_slash_command(raw_text);
    if body.is_empty() {
        return None;
    }

    let raw_parts: Vec<&str> = if body.contains('\n') {
        body.lines().collect()
    } else if body.contains(',') || body.contains(';') {
        body.split(|c| c == ',' || c == ';').collect()
    } else {
        return None;
    };

    let mut titles: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for part in raw_parts {
        let cleaned = clean_list_entry(part);
        let truncated = truncate_title(&cleaned, 100);
        if truncated.is_empty() {
            continue;
        }
        let lower = truncated.to_lowercase();
        if seen.contains(&lower) {
            continue;
        }
        seen.push(lower);
        titles.push(truncated);
        if titles.len() >= MAX_BATCH_ITEMS_PER_MESSAGE {
            break;
        }
    }

    if titles.len() >= 2 {
        Some(titles)
    } else {
        None
    }
}

fn create_extra_media_entity(
    conn: &mut Connection,
    entity_type: &str,
    entity_data: serde_json::Value,
) -> Result<String, AppError> {
    match entity_type {
        "movie" => {
            let input: crate::db::movies::CreateMovieInput = serde_json::from_value(entity_data)
                .map_err(|e| AppError::Validation(format!("Invalid movie data: {}", e)))?;
            Ok(crate::db::movies::create_movie(conn, input)?.id)
        }
        "series" => {
            let input: crate::db::series::CreateSeriesInput = serde_json::from_value(entity_data)
                .map_err(|e| AppError::Validation(format!("Invalid series data: {}", e)))?;
            Ok(crate::db::series::create_series(conn, input)?.id)
        }
        "book" => {
            let input: crate::db::books::CreateBookInput = serde_json::from_value(entity_data)
                .map_err(|e| AppError::Validation(format!("Invalid book data: {}", e)))?;
            Ok(crate::db::books::create_book(conn, input)?.id)
        }
        "anime" => {
            let input: crate::db::anime::CreateAnimeInput = serde_json::from_value(entity_data)
                .map_err(|e| AppError::Validation(format!("Invalid anime data: {}", e)))?;
            Ok(crate::db::anime::create_anime(conn, input)?.id)
        }
        "game" => {
            let input: crate::db::games::CreateGameInput = serde_json::from_value(entity_data)
                .map_err(|e| AppError::Validation(format!("Invalid game data: {}", e)))?;
            Ok(crate::db::games::create_game(conn, input)?.id)
        }
        other => Err(AppError::Validation(format!(
            "Unsupported batch entity type: {}",
            other
        ))),
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;

    #[test]
    fn test_extract_batch_movies_multiline_numbered_and_bulleted() {
        let msg = "/movie\n1. Inception\n2. Interstellar\n- Tenet\n• Arrival\n3) Dune";
        let titles = extract_batch_media_titles("movie", msg).expect("should detect batch");
        assert_eq!(
            titles,
            vec!["Inception", "Interstellar", "Tenet", "Arrival", "Dune"]
        );
    }

    #[test]
    fn test_extract_batch_movies_comma_separated() {
        let msg = "/movie Inception, Interstellar, Arrival, Inception";
        let titles = extract_batch_media_titles("movie", msg).expect("should detect batch");
        assert_eq!(titles, vec!["Inception", "Interstellar", "Arrival"]);
    }

    #[test]
    fn test_single_movie_returns_none() {
        assert!(extract_batch_media_titles("movie", "/movie Sammathame").is_none());
        assert!(extract_batch_media_titles("idea", "/idea a, b, c").is_none());
    }
}
