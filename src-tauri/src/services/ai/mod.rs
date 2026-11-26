pub mod assistant;
pub mod heuristics;
pub mod ollama;
pub mod overlap_engine;
pub mod privacy;
pub mod proposals;
pub mod provider;
pub mod quota;
pub mod router;
pub mod types;

pub use assistant::{AiProposalAction, AssistantEngine, ConfirmedActionResult};
pub use heuristics::HeuristicEngine;
pub use ollama::{
    OllamaService, DEFAULT_MIN_MEMORY_MB, DEFAULT_OLLAMA_ENDPOINT, DEFAULT_OLLAMA_MODEL,
};
pub use overlap_engine::OverlapEngine;
pub use privacy::{PrivacyAnalysis, PrivacyGate, SensitivityLevel};
pub use proposals::ProposalEngine;
pub use provider::{AiProvider, CloudFreeProvider, DeterministicFallbackProvider, ProviderHealth};
pub use quota::{QuotaStatus, ZeroCostQuotaManager};
pub use router::{AiRouter, PlatformAiStatus, RoutedInferenceResult};
pub use types::*;
