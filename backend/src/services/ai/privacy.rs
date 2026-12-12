use crate::error::AppError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SensitivityLevel {
    Public = 0,
    Private = 1,
    Secret = 2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyAnalysis {
    pub level: SensitivityLevel,
    pub reasons: Vec<String>,
    pub cloud_eligible_with_consent: bool,
    pub cloud_eligible_without_consent: bool,
}

static SECRET_PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            Regex::new(r"(?i)\b(?:sk-[a-zA-Z0-9_\-]{16,}|ghp_[a-zA-Z0-9]{20,}|glpat-[a-zA-Z0-9_\-]{20,}|github_pat_[a-zA-Z0-9_\-]{20,})\b")
                .unwrap(),
            "Detected API credential or personal access token (e.g. OpenAI, GitHub, GitLab)",
        ),
        (
            Regex::new(r"-----BEGIN (?:[A-Z0-9\s]+ )?PRIVATE KEY-----").unwrap(),
            "Detected cryptographic private key header",
        ),
        (
            Regex::new(r"(?i)\bBearer\s+[a-zA-Z0-9_\-\.]{24,}\b").unwrap(),
            "Detected Bearer authentication token",
        ),
        (
            Regex::new(r#"(?i)\b(?:password|passwd|api_key|secret_key|client_secret|auth_token)\s*[:=]\s*["']?[^ \n\r"']{6,}"#)
                .unwrap(),
            "Detected potential plaintext password or secret key assignment",
        ),
        (
            Regex::new(r"\bAIza[0-9A-Za-z\-_]{35}\b").unwrap(),
            "Detected Google/Gemini API key",
        ),
        (
            Regex::new(r"\b\d{8,10}:[A-Za-z0-9_-]{35}\b").unwrap(),
            "Detected Telegram bot token",
        ),
        (
            Regex::new(r"\bAKIA[0-9A-Z]{16}\b").unwrap(),
            "Detected AWS access key ID",
        ),
        (
            Regex::new(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b")
                .unwrap(),
            "Detected JSON Web Token (JWT)",
        ),
        (
            Regex::new(r"://[^\s:/@]+:[^\s/@]+@").unwrap(),
            "Detected URI with embedded credentials",
        ),
    ]
});

static PRIVATE_PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            Regex::new(r"(?:/home/|/root/|/etc/|/var/|[a-zA-Z]:\\(?:Users|Program Files))[\w\.\-/]+")
                .unwrap(),
            "Detected local filesystem path",
        ),
        (
            Regex::new(r"\b(?:fn\s+\w+|pub\s+fn\s+\w+|def\s+\w+|function\s+\w+|import\s+[\w\s\{\}]+\s+from|use\s+crate::|use\s+std::)\b")
                .unwrap(),
            "Detected source code syntax or function declaration",
        ),
        (
            Regex::new(r"\b[\w\-_]+\.(?:rs|ts|tsx|jsx?|py|go|cpp|c|h|sql|env)\b").unwrap(),
            "Detected source code or project file reference",
        ),
        (
            Regex::new(r"(?i)(?:#private|\[private\]|\[confidential\]|\bpersonal note\b|\bprivate project\b)")
                .unwrap(),
            "Detected private content tag or annotation",
        ),
    ]
});

pub struct PrivacyGate;

impl PrivacyGate {
    /// Analyzes the sensitivity of input text against repository privacy boundaries.
    pub fn analyze(text: &str) -> PrivacyAnalysis {
        let mut reasons = Vec::new();
        let mut level = SensitivityLevel::Public;

        // 1. Check for absolute secrets/credentials (highest priority, never leaves machine)
        for (re, reason) in SECRET_PATTERNS.iter() {
            if re.is_match(text) {
                level = SensitivityLevel::Secret;
                reasons.push(reason.to_string());
            }
        }

        // 2. If not a secret, check for private data (code, local paths, private tags)
        if level != SensitivityLevel::Secret {
            for (re, reason) in PRIVATE_PATTERNS.iter() {
                if re.is_match(text) {
                    level = SensitivityLevel::Private;
                    reasons.push(reason.to_string());
                }
            }
        }

        let cloud_eligible_with_consent = level != SensitivityLevel::Secret;
        let cloud_eligible_without_consent = level == SensitivityLevel::Public;

        PrivacyAnalysis {
            level,
            reasons,
            cloud_eligible_with_consent,
            cloud_eligible_without_consent,
        }
    }

    /// Evaluates whether a prompt is permitted to be dispatched to a cloud AI provider.
    pub fn enforce_cloud_policy(
        text: &str,
        user_consent: bool,
    ) -> Result<PrivacyAnalysis, AppError> {
        let analysis = Self::analyze(text);

        match analysis.level {
            SensitivityLevel::Secret => Err(AppError::Validation(format!(
                "Transmission rejected by Privacy Gate: prompt contains sensitive secrets or credentials ({}). These must never leave the local machine.",
                analysis.reasons.join(", ")
            ))),
            SensitivityLevel::Private if !user_consent => Err(AppError::Validation(format!(
                "Transmission deferred by Privacy Gate: prompt contains private project data or source code ({}), but explicit cloud consent was not granted. Please route to local Ollama or grant explicit consent.",
                analysis.reasons.join(", ")
            ))),
            _ => Ok(analysis),
        }
    }
}
