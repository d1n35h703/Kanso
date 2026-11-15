pub mod heuristics;
pub mod ollama;
pub mod proposals;
pub mod types;

pub use heuristics::HeuristicEngine;
pub use ollama::{DEFAULT_MIN_MEMORY_MB, DEFAULT_OLLAMA_ENDPOINT, DEFAULT_OLLAMA_MODEL, OllamaService};
pub use proposals::ProposalEngine;
pub use types::*;
