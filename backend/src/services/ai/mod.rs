pub mod assistant;
pub mod heuristics;
pub mod inbox_classifier;
pub mod ollama;
pub mod openrouter;
pub mod overlap_engine;
pub mod privacy;
pub mod proposals;
pub mod provider;
pub mod quota;
pub mod router;
pub mod types;

pub use assistant::{AiProposalAction, AssistantEngine, ConfirmedActionResult};
pub use heuristics::HeuristicEngine;
pub use inbox_classifier::{
    AutoSortItemOutcome, AutoSortSummary, InboxClassification, InboxClassifier,
    AUTO_SAVE_CONFIDENCE_THRESHOLD,
};
pub use ollama::{
    OllamaService, DEFAULT_MIN_MEMORY_MB, DEFAULT_OLLAMA_ENDPOINT, DEFAULT_OLLAMA_MODEL,
};
pub use openrouter::{
    is_free_openrouter_model, OpenRouterClient, OpenRouterConfig, DEFAULT_OPENROUTER_MODEL,
    OPENROUTER_CHAT_URL,
};
pub use overlap_engine::OverlapEngine;
pub use privacy::{PrivacyAnalysis, PrivacyGate, SensitivityLevel};
pub use proposals::ProposalEngine;
pub use provider::{CloudFreeProvider, DeterministicFallbackProvider, ProviderHealth};
pub use quota::{QuotaStatus, ZeroCostQuotaManager};
pub use router::{AiRouter, PlatformAiStatus, RoutedInferenceResult};
pub use types::*;
