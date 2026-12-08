use crate::db::ideas::{IdeaRecord, ProjectComparisonResult, SaveIdeaAnalysisInput};
use crate::db::projects::ProjectRecord;
use crate::error::AppError;
use crate::services::ai::ollama::OllamaService;
use crate::services::ai::types::InferenceRequest;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::OnceLock;

pub struct OverlapEngine;

fn stop_words_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| STOP_WORDS.iter().copied().collect())
}

fn known_techs_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| KNOWN_TECHS.iter().copied().collect())
}

const STOP_WORDS: &[&str] = &[
    "a",
    "about",
    "above",
    "after",
    "again",
    "all",
    "am",
    "an",
    "and",
    "any",
    "are",
    "as",
    "at",
    "be",
    "because",
    "been",
    "before",
    "being",
    "below",
    "between",
    "both",
    "but",
    "by",
    "could",
    "did",
    "do",
    "does",
    "doing",
    "down",
    "during",
    "each",
    "few",
    "for",
    "from",
    "further",
    "had",
    "has",
    "have",
    "having",
    "he",
    "her",
    "here",
    "hers",
    "herself",
    "him",
    "himself",
    "his",
    "how",
    "i",
    "if",
    "in",
    "into",
    "is",
    "it",
    "its",
    "itself",
    "just",
    "me",
    "more",
    "most",
    "my",
    "myself",
    "no",
    "nor",
    "not",
    "of",
    "off",
    "on",
    "once",
    "only",
    "or",
    "other",
    "our",
    "ours",
    "ourselves",
    "out",
    "over",
    "own",
    "same",
    "she",
    "should",
    "so",
    "some",
    "such",
    "than",
    "that",
    "the",
    "their",
    "theirs",
    "them",
    "themselves",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "through",
    "to",
    "too",
    "under",
    "until",
    "up",
    "very",
    "was",
    "we",
    "were",
    "what",
    "when",
    "where",
    "which",
    "while",
    "who",
    "whom",
    "why",
    "with",
    "would",
    "you",
    "your",
    "yours",
    "yourself",
    "yourselves",
    "app",
    "application",
    "project",
    "build",
    "create",
    "tool",
    "system",
    "want",
    "like",
    "need",
];

const KNOWN_TECHS: &[&str] = &[
    "rust",
    "tauri",
    "react",
    "sqlite",
    "python",
    "fastapi",
    "typescript",
    "javascript",
    "go",
    "gin",
    "docker",
    "vue",
    "postgres",
    "postgresql",
    "axum",
    "actix",
    "tokio",
    "tailwind",
    "css",
    "html",
    "next",
    "vite",
    "nodejs",
    "node",
    "redis",
    "mongodb",
];

#[derive(Debug, Deserialize)]
struct SemanticModelAnalysisOutput {
    recommendation: String,
    confidence: f64,
    reasoning: String,
    matched_features: Vec<String>,
}

impl OverlapEngine {
    /// Tokenizes input string into a set of lowercased alphanumeric keywords, excluding stop words.
    pub fn tokenize(text: &str) -> HashSet<String> {
        let stop_words = stop_words_set();
        let known_techs = known_techs_set();
        text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| {
                (s.len() >= 3 || known_techs.contains(s.as_str()))
                    && !stop_words.contains(s.as_str())
            })
            .collect()
    }

    /// Computes Jaccard similarity coefficient between two sets of tokens (0.0 to 1.0).
    pub fn jaccard_similarity(set_a: &HashSet<String>, set_b: &HashSet<String>) -> f64 {
        if set_a.is_empty() && set_b.is_empty() {
            return 0.0;
        }
        let intersection = set_a.intersection(set_b).count();
        let union = set_a.union(set_b).count();
        if union == 0 {
            0.0
        } else {
            intersection as f64 / union as f64
        }
    }

    /// Extracts recognizable technologies from a pre-tokenized set (avoids re-tokenizing).
    fn extract_technologies_from_tokens(tokens: &HashSet<String>) -> HashSet<String> {
        let known_techs = known_techs_set();
        tokens
            .iter()
            .filter(|t| known_techs.contains(t.as_str()))
            .cloned()
            .collect()
    }

    /// Extracts recognizable technologies from a text corpus.
    pub fn extract_technologies(text: &str) -> HashSet<String> {
        let tokens = Self::tokenize(text);
        Self::extract_technologies_from_tokens(&tokens)
    }

    fn build_idea_tokens(idea: &IdeaRecord) -> (HashSet<String>, HashSet<String>) {
        let idea_text = format!(
            "{} {} {} {}",
            idea.title,
            idea.raw_input,
            idea.problem_statement.as_deref().unwrap_or_default(),
            idea.summary.as_deref().unwrap_or_default()
        );
        let tokens = Self::tokenize(&idea_text);
        let techs = Self::extract_technologies_from_tokens(&tokens);
        (tokens, techs)
    }

    fn score_project_against_idea_tokens(
        idea_tokens: &HashSet<String>,
        idea_techs: &HashSet<String>,
        project: &ProjectRecord,
    ) -> (f64, Vec<String>) {
        let project_text = format!(
            "{} {} {} {} {}",
            project.title,
            project.description.as_deref().unwrap_or_default(),
            project.problem_statement.as_deref().unwrap_or_default(),
            project.goals.as_deref().unwrap_or_default(),
            project.tech_stack.as_deref().unwrap_or_default()
        );

        let project_tokens = Self::tokenize(&project_text);
        let text_similarity = Self::jaccard_similarity(idea_tokens, &project_tokens);

        let project_techs = Self::extract_technologies_from_tokens(&project_tokens);
        let tech_similarity = Self::jaccard_similarity(idea_techs, &project_techs);

        let shared_keywords: Vec<String> = idea_tokens
            .intersection(&project_tokens)
            .cloned()
            .take(10)
            .collect();

        // Weighted score: 50% text similarity + 50% tech overlap
        let combined_score = if idea_techs.is_empty() || project_techs.is_empty() {
            text_similarity
        } else {
            (text_similarity * 0.5) + (tech_similarity * 0.5)
        };

        (combined_score, shared_keywords)
    }

    /// Performs fast (<25ms) deterministic overlap scoring between an Idea and an existing Project.
    pub fn calculate_deterministic_overlap(
        idea: &IdeaRecord,
        project: &ProjectRecord,
    ) -> (f64, Vec<String>) {
        let (idea_tokens, idea_techs) = Self::build_idea_tokens(idea);
        Self::score_project_against_idea_tokens(&idea_tokens, &idea_techs, project)
    }

    /// Analyzes an Idea against all active/future projects using deterministic matching
    /// with local Ollama (`qwen3.5:0.8b`) semantic refinement when available.
    pub async fn analyze_idea_overlap(
        ollama: &OllamaService,
        idea: &IdeaRecord,
        projects: &[ProjectRecord],
        allow_ai: bool,
    ) -> Result<SaveIdeaAnalysisInput, AppError> {
        // 1. Edge case: Extremely short/empty input
        if idea.raw_input.trim().len() < 12 {
            return Ok(SaveIdeaAnalysisInput {
                idea_id: idea.id.clone(),
                recommendation: "need_info".to_string(),
                primary_matched_project_id: None,
                confidence: 0.95,
                reasoning: "The captured idea input is too brief to evaluate architectural overlap. Provide more context regarding problem and scope.".to_string(),
                matched_features: Some("[]".to_string()),
                deterministic_score: 0.0,
                semantic_score: None,
                provider_used: "deterministic".to_string(),
            });
        }

        // 2. Deterministic scoring across all existing projects (tokenize idea ONCE outside the loop)
        let (idea_tokens, idea_techs) = Self::build_idea_tokens(idea);
        let mut scored_projects: Vec<(&ProjectRecord, f64, Vec<String>)> = projects
            .iter()
            .map(|p| {
                let (score, shared) =
                    Self::score_project_against_idea_tokens(&idea_tokens, &idea_techs, p);
                (p, score, shared)
            })
            .collect();

        // Sort by score descending
        scored_projects.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let best_match = scored_projects.first();
        let (top_project, top_score, top_shared) = match best_match {
            Some((p, s, shared)) => (Some(*p), *s, shared.clone()),
            None => (None, 0.0, Vec::new()),
        };

        // 3. Try Semantic Local AI Analysis if allowed and Ollama is available
        if allow_ai {
            let status = ollama.check_status().await;
            if status.available && status.model_installed && status.memory_sufficient {
                if let Ok(semantic_res) =
                    Self::run_semantic_analysis(ollama, idea, &scored_projects).await
                {
                    return Ok(semantic_res);
                }
            }
        }

        // 4. Deterministic Recommendation Logic
        let (recommendation, reasoning, confidence) = if top_score >= 0.50 {
            let p = top_project.unwrap();
            if p.status == "future" {
                (
                    "merge",
                    format!(
                        "Strong overlap ({:.1}%) with unstarted project '{}'. Recommend merging into a single unified roadmap initiative.",
                        top_score * 100.0,
                        p.title
                    ),
                    0.85,
                )
            } else {
                (
                    "feature",
                    format!(
                        "High functional synergy ({:.1}%) with active project '{}'. Recommend incorporating this capability as a feature rather than maintaining a separate project.",
                        top_score * 100.0,
                        p.title
                    ),
                    0.80,
                )
            }
        } else if top_score >= 0.30 {
            let p = top_project.unwrap();
            (
                "extend",
                format!(
                    "Moderate overlap ({:.1}%) with '{}'. Shares foundational concepts or technologies ({}). Consider extending the project's architectural boundary.",
                    top_score * 100.0,
                    p.title,
                    top_shared.join(", ")
                ),
                0.75,
            )
        } else if top_score >= 0.15 && top_shared.len() >= 2 {
            let p = top_project.unwrap();
            (
                "reuse",
                format!(
                    "Found reusable technological components in '{}' ({}). You can build standalone while reusing components or modules.",
                    p.title,
                    top_shared.join(", ")
                ),
                0.70,
            )
        } else {
            (
                "standalone",
                "Low overlap with all existing projects. The idea addresses a distinct domain and requires independent implementation.".to_string(),
                0.80,
            )
        };

        let matched_features_json =
            serde_json::to_string(&top_shared).unwrap_or_else(|_| "[]".to_string());
        let primary_matched_project_id = if recommendation != "standalone"
            && recommendation != "need_info"
            && recommendation != "save_for_later"
        {
            top_project.map(|p| p.id.clone())
        } else {
            None
        };

        Ok(SaveIdeaAnalysisInput {
            idea_id: idea.id.clone(),
            recommendation: recommendation.to_string(),
            primary_matched_project_id,
            confidence,
            reasoning,
            matched_features: Some(matched_features_json),
            deterministic_score: top_score,
            semantic_score: None,
            provider_used: "deterministic".to_string(),
        })
    }

    /// Invokes local Ollama `qwen3.5:0.8b` with structured output schema for nuanced semantic analysis.
    async fn run_semantic_analysis(
        ollama: &OllamaService,
        idea: &IdeaRecord,
        candidates: &[(&ProjectRecord, f64, Vec<String>)],
    ) -> Result<SaveIdeaAnalysisInput, AppError> {
        let top_candidates: Vec<String> = candidates
            .iter()
            .take(3)
            .map(|(p, score, _)| {
                format!(
                    "- ID: {}\n  Title: {}\n  Status: {}\n  Category: {}\n  Tech: {}\n  Description: {}\n  Deterministic Match: {:.1}%",
                    p.id,
                    p.title,
                    p.status,
                    p.category,
                    p.tech_stack.as_deref().unwrap_or("None"),
                    p.description.as_deref().unwrap_or("None"),
                    score * 100.0
                )
            })
            .collect();

        let prompt = format!(
            r#"Captured Idea:
Title: {}
Raw Input: {}
Summary: {}
Problem Statement: {}

Existing Projects in Hub:
{}

Task: Analyze the idea against existing projects.
Recommend ONE of the following 7 actions:
- "standalone": Distinct domain, audience, or tech.
- "feature": Naturally belongs as a feature in an active project.
- "extend": Extends the architectural scope of an existing project.
- "merge": Similar goals with a future/unbuilt project; merge them.
- "reuse": Build standalone but reuse existing code/services from another project.
- "save_for_later": Valid concept but low priority right now.
- "need_info": Idea lacks enough technical detail to evaluate.

Output strict JSON in this exact structure:
{{
  "recommendation": "standalone|feature|extend|merge|reuse|save_for_later|need_info",
  "confidence": 0.85,
  "reasoning": "Clear explanation citing specific shared features or distinct requirements",
  "matched_features": ["feature1", "feature2"]
}}"#,
            idea.title,
            idea.raw_input,
            idea.summary.as_deref().unwrap_or("None"),
            idea.problem_statement.as_deref().unwrap_or("None"),
            if top_candidates.is_empty() {
                "No existing projects found.".to_string()
            } else {
                top_candidates.join("\n\n")
            }
        );

        let system_prompt = "You are an expert technical architect and project intelligence engine in a local personal desktop hub. Analyze the user's idea against existing projects and recommend one of the 7 exact actions: standalone, feature, extend, merge, reuse, save_for_later, need_info. Output strictly valid JSON matching the schema.";

        let req = InferenceRequest {
            system_prompt: Some(system_prompt.to_string()),
            prompt,
            temperature: Some(0.1),
            max_tokens: Some(512),
            json_format: true,
        };

        let infer_res = ollama.generate(req).await?;

        let parsed: SemanticModelAnalysisOutput = serde_json::from_str(&infer_res.response)
            .map_err(|e| AppError::Validation(format!("Invalid semantic JSON response: {}", e)))?;

        let valid_rec = match parsed.recommendation.to_lowercase().as_str() {
            "standalone" => "standalone",
            "feature" => "feature",
            "extend" => "extend",
            "merge" => "merge",
            "reuse" => "reuse",
            "save_for_later" => "save_for_later",
            "need_info" => "need_info",
            _ => "standalone",
        };

        let primary_id = if valid_rec != "standalone"
            && valid_rec != "need_info"
            && valid_rec != "save_for_later"
        {
            candidates.first().map(|(p, _, _)| p.id.clone())
        } else {
            None
        };

        let det_score = candidates.first().map(|(_, s, _)| *s).unwrap_or(0.0);
        let matched_json =
            serde_json::to_string(&parsed.matched_features).unwrap_or_else(|_| "[]".to_string());

        Ok(SaveIdeaAnalysisInput {
            idea_id: idea.id.clone(),
            recommendation: valid_rec.to_string(),
            primary_matched_project_id: primary_id,
            confidence: parsed.confidence.clamp(0.1, 1.0),
            reasoning: parsed.reasoning,
            matched_features: Some(matched_json),
            deterministic_score: det_score,
            semantic_score: Some(parsed.confidence),
            provider_used: format!("ollama ({})", ollama.model()),
        })
    }

    /// Compares two existing projects to evaluate similarity, shared tech, and potential overlap.
    pub fn compare_projects(
        project_a: &ProjectRecord,
        project_b: &ProjectRecord,
    ) -> ProjectComparisonResult {
        let text_a = format!(
            "{} {} {} {}",
            project_a.title,
            project_a.description.as_deref().unwrap_or_default(),
            project_a.problem_statement.as_deref().unwrap_or_default(),
            project_a.goals.as_deref().unwrap_or_default()
        );

        let text_b = format!(
            "{} {} {} {}",
            project_b.title,
            project_b.description.as_deref().unwrap_or_default(),
            project_b.problem_statement.as_deref().unwrap_or_default(),
            project_b.goals.as_deref().unwrap_or_default()
        );

        let tokens_a = Self::tokenize(&text_a);
        let tokens_b = Self::tokenize(&text_b);
        let text_sim = Self::jaccard_similarity(&tokens_a, &tokens_b);

        let tech_a = Self::extract_technologies(&format!(
            "{} {}",
            text_a,
            project_a.tech_stack.as_deref().unwrap_or_default()
        ));
        let tech_b = Self::extract_technologies(&format!(
            "{} {}",
            text_b,
            project_b.tech_stack.as_deref().unwrap_or_default()
        ));
        let tech_sim = Self::jaccard_similarity(&tech_a, &tech_b);

        let shared_technologies: Vec<String> = tech_a.intersection(&tech_b).cloned().collect();
        let overlapping_keywords: Vec<String> =
            tokens_a.intersection(&tokens_b).cloned().take(10).collect();

        let mut shared_capabilities = Vec::new();
        if tech_a.contains("tauri") && tech_b.contains("tauri") {
            shared_capabilities.push("Desktop Native IPC Bridge".to_string());
        }
        if tech_a.contains("sqlite") && tech_b.contains("sqlite") {
            shared_capabilities.push("Relational Embedded Database".to_string());
        }
        if tech_a.contains("react") && tech_b.contains("react") {
            shared_capabilities.push("Component UI System".to_string());
        }

        let similarity_score = if tech_a.is_empty() || tech_b.is_empty() {
            text_sim
        } else {
            (text_sim * 0.5) + (tech_sim * 0.5)
        };

        let (recommendation, reasoning) = if similarity_score >= 0.65 {
            (
                "merge_or_consolidate".to_string(),
                format!(
                    "Projects share a high degree of architectural and functional similarity ({:.1}%). Consider merging into a unified initiative or mono-repo workspace.",
                    similarity_score * 100.0
                ),
            )
        } else if similarity_score >= 0.35 {
            (
                "shared_infrastructure".to_string(),
                format!(
                    "Projects operate in different areas but share core technology foundations ({}) with {:.1}% similarity. Opportunities exist for shared internal packages or services.",
                    shared_technologies.join(", "),
                    similarity_score * 100.0
                ),
            )
        } else {
            (
                "independent".to_string(),
                format!(
                    "Projects are architecturally and functionally distinct ({:.1}% similarity). They should remain independent projects.",
                    similarity_score * 100.0
                ),
            )
        };

        ProjectComparisonResult {
            project_a_id: project_a.id.clone(),
            project_a_title: project_a.title.clone(),
            project_b_id: project_b.id.clone(),
            project_b_title: project_b.title.clone(),
            similarity_score,
            shared_technologies,
            shared_capabilities,
            overlapping_keywords,
            recommendation,
            reasoning,
        }
    }
}
