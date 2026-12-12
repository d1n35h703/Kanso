use crate::services::ai::types::{
    GeneratedProposal, ProposalGenerationInput, ProposalValidationResult,
};

pub struct HeuristicEngine;

impl HeuristicEngine {
    /// Deterministically infers project category from detected frameworks and languages.
    pub fn infer_category(
        languages: &[crate::services::repo_scanner::LanguageStat],
        frameworks: &[String],
        dependencies: &[String],
    ) -> (String, f64) {
        let fw_lower: Vec<String> = frameworks.iter().map(|f| f.to_lowercase()).collect();
        let dep_lower: Vec<String> = dependencies.iter().map(|d| d.to_lowercase()).collect();

        // 1. Desktop Application
        if fw_lower.iter().any(|f| {
            f.contains("tauri")
                || f.contains("electron")
                || f.contains("gtk")
                || f.contains("qt")
                || f.contains("iced")
        }) {
            return ("desktop".to_string(), 0.95);
        }

        // 2. Web Backend / API
        if fw_lower.iter().any(|f| {
            f.contains("axum")
                || f.contains("actix")
                || f.contains("rocket")
                || f.contains("express")
                || f.contains("fastapi")
                || f.contains("django")
                || f.contains("flask")
                || f.contains("gin")
                || f.contains("spring")
                || f.contains("nest")
        }) {
            return ("backend_api".to_string(), 0.90);
        }

        // 3. Frontend Web Application
        if fw_lower.iter().any(|f| {
            f.contains("react")
                || f.contains("vue")
                || f.contains("svelte")
                || f.contains("angular")
                || f.contains("next")
                || f.contains("nuxt")
                || f.contains("vite")
        }) {
            return ("frontend_web".to_string(), 0.90);
        }

        // 4. CLI Tool
        if dep_lower.iter().any(|d| {
            d.contains("clap")
                || d.contains("structopt")
                || d.contains("click")
                || d.contains("cobra")
        }) {
            return ("cli_tool".to_string(), 0.85);
        }

        // 5. Library / Package
        if languages
            .iter()
            .any(|l| l.language == "Rust" || l.language == "Go" || l.language == "TypeScript")
            && frameworks.is_empty()
        {
            return ("library".to_string(), 0.75);
        }

        ("general_software".to_string(), 0.60)
    }

    /// Generates a clean, factual summary from verified README and metadata without hallucinations.
    pub fn generate_summary(
        repo_name: &str,
        readme_summary: Option<&str>,
        frameworks: &[String],
        languages: &[crate::services::repo_scanner::LanguageStat],
    ) -> String {
        if let Some(rm) = readme_summary {
            let clean = rm.trim();
            if !clean.is_empty() && clean.len() > 10 {
                return clean.to_string();
            }
        }

        let primary_lang = languages
            .first()
            .map(|l| l.language.as_str())
            .unwrap_or("Software");
        if !frameworks.is_empty() {
            format!(
                "{} project built with {} and {}.",
                repo_name,
                primary_lang,
                frameworks.join(", ")
            )
        } else {
            format!("{} project written in {}.", repo_name, primary_lang)
        }
    }

    /// Generates deterministic, preview-first proposals strictly backed by scanner evidence.
    pub fn generate_proposals(input: &ProposalGenerationInput) -> Vec<GeneratedProposal> {
        let mut proposals = Vec::new();

        // 1. Tech Stack Proposal
        let mut tech_items = input.detected_frameworks.clone();
        for lang in &input.detected_languages {
            if !tech_items.contains(&lang.language) {
                tech_items.push(format!("{} ({:.1}%)", lang.language, lang.percentage));
            }
        }
        if !tech_items.is_empty() {
            proposals.push(GeneratedProposal {
                proposal_type: "tech_stack".to_string(),
                current_value: None,
                proposed_value: tech_items.join(", "),
                evidence_summary: "[Provenance: heuristic] Extracted deterministically from repository package manifests and language statistics".to_string(),
                provenance: "heuristic".to_string(),
                confidence: 1.0,
            });
        }

        // 2. Capabilities Proposal
        if !input.inferred_capabilities.is_empty() {
            proposals.push(GeneratedProposal {
                proposal_type: "capabilities".to_string(),
                current_value: None,
                proposed_value: input.inferred_capabilities.join(", "),
                evidence_summary: "[Provenance: heuristic] Inferred from verified dependencies and runtime framework components".to_string(),
                provenance: "heuristic".to_string(),
                confidence: 0.95,
            });
        }

        // 3. Description Proposal
        let description = Self::generate_summary(
            &input.repo_name,
            input.readme_summary.as_deref(),
            &input.detected_frameworks,
            &input.detected_languages,
        );
        if !description.is_empty() {
            proposals.push(GeneratedProposal {
                proposal_type: "description".to_string(),
                current_value: None,
                proposed_value: description,
                evidence_summary: "[Provenance: heuristic] Synthesized from verified repository documentation and manifest descriptors".to_string(),
                provenance: "heuristic".to_string(),
                confidence: 0.90,
            });
        }

        // 4. Milestone Progress Proposal
        let (category, _) = Self::infer_category(
            &input.detected_languages,
            &input.detected_frameworks,
            &input.detected_dependencies,
        );
        let milestones_suggestion = match category.as_str() {
            "desktop" => "1. Architecture & Native Bridge, 2. UI Layout & State System, 3. Native Integration & Verification, 4. Release Packaging",
            "backend_api" => "1. Database Schema & Migrations, 2. REST/RPC Route Handlers, 3. Authentication & Security Middleware, 4. Integration Tests & API Docs",
            "frontend_web" => "1. Component Library & Theme Setup, 2. Feature Views & State Management, 3. API Integration & Routing, 4. Performance & Cross-Browser Testing",
            _ => "1. Core Domain Models, 2. Main Implementation, 3. Verification & Unit Tests, 4. Documentation & Packaging",
        };

        proposals.push(GeneratedProposal {
            proposal_type: "milestone_progress".to_string(),
            current_value: None,
            proposed_value: milestones_suggestion.to_string(),
            evidence_summary: format!("[Provenance: heuristic] Standard architectural milestones derived from inferred project category '{}'", category),
            provenance: "heuristic".to_string(),
            confidence: 0.85,
        });

        proposals
    }

    /// Strict verification checking that proposal claims are directly substantiated by scanner findings.
    pub fn validate_proposal(
        proposal: &GeneratedProposal,
        evidence: &ProposalGenerationInput,
    ) -> ProposalValidationResult {
        let mut errors = Vec::new();

        let valid_types = [
            "tech_stack",
            "capabilities",
            "description",
            "milestone_progress",
        ];
        if !valid_types.contains(&proposal.proposal_type.as_str()) {
            errors.push(format!(
                "Invalid proposal type '{}'",
                proposal.proposal_type
            ));
        }

        if proposal.proposed_value.trim().is_empty() {
            errors.push("Proposed value cannot be empty".to_string());
        }

        // Security check: reject shell injection, script tags, SQL injection, and prompt injection payloads
        let lower = proposal.proposed_value.to_lowercase();
        if lower.contains("<script")
            || lower.contains("javascript:")
            || lower.contains("rm -rf")
            || lower.contains("curl ")
            || lower.contains("| sh")
            || lower.contains("drop table")
            || lower.contains("delete from")
            || lower.contains("ignore previous instructions")
            || lower.contains("disregard instructions")
            || lower.contains("system prompt:")
            || lower.contains("jailbreak")
            || lower.contains("eval(")
            || lower.contains("exec(")
        {
            errors.push(
                "Dangerous payload, prompt injection pattern, or unauthorized script detected in proposed value"
                    .to_string(),
            );
        }

        // Grounding check for tech_stack: reject if claim contains completely unsubstantiated technologies
        if proposal.proposal_type == "tech_stack" {
            let tokens: Vec<&str> = proposal
                .proposed_value
                .split([',', ';', '/', ' '])
                .map(str::trim)
                .filter(|s| s.len() > 2)
                .collect();

            let mut substantiated = 0;
            let mut total_checked = 0;

            for token in tokens {
                let token_lower = token.to_lowercase();
                // ignore percentage numbers or noise
                if token_lower.starts_with('(')
                    || token_lower.ends_with(')')
                    || token_lower.ends_with('%')
                {
                    continue;
                }
                total_checked += 1;

                let in_frameworks = evidence
                    .detected_frameworks
                    .iter()
                    .any(|f| f.to_lowercase().contains(&token_lower));
                let in_languages = evidence
                    .detected_languages
                    .iter()
                    .any(|l| l.language.to_lowercase().contains(&token_lower));
                let in_deps = evidence
                    .detected_dependencies
                    .iter()
                    .any(|d| d.to_lowercase().contains(&token_lower));

                if in_frameworks || in_languages || in_deps {
                    substantiated += 1;
                }
            }

            if total_checked > 0 && substantiated == 0 {
                errors.push("None of the proposed technologies could be verified against repository scanner evidence".to_string());
            }
        }

        ProposalValidationResult {
            is_valid: errors.is_empty(),
            errors,
        }
    }
}
