# Phase 5 Stage 5.4 — Project Intelligence & Idea Overlap Analysis Report

**SDLC | Phase 5 | Stage 5.4 Complete | Progress: 67% (Stages 5.1, 5.2, 5.3 & 5.4 Complete) | Overall Project Progress: 72%**  
**Date:** 2026-11-15  
**Target Platform:** Arch Linux + KDE Plasma + Wayland  
**Hardware Profile:** 16 GB DDR5 RAM, Intel Core Ultra Series 2  
**Local AI Runtime:** Ollama (`qwen3.5:0.8b`, ID: `de63045f2975`, size: 1.3 GB)  
**Baseline Git Commit:** `a886346`  

---

## 1. Implementation Summary

Stage 5.4 implements **Project Intelligence & Idea Overlap Analysis** for the Personal Desktop Hub. It introduces a hybrid, local-first intelligence pipeline that evaluates captured ideas against existing projects to detect duplication, prevent fragmentation, recommend consolidation, and enable cross-project comparison.

Key deliverables completed:

1. **Idea & Idea Analysis Persistence (`src-tauri/src/db/ideas.rs`):**
   - Implemented full CRUD for `ideas` (`create_idea`, `get_idea`, `list_ideas`, `update_idea`, `delete_idea`).
   - Supports auto-derived titles when user input omits an explicit title.
   - Enforces lifecycle status progression (`captured` -> `refining` -> `analyzed` -> `converted` -> `archived` / `discarded`).
   - Implemented persistence for `idea_analyses` (`save_idea_analysis`, `get_latest_idea_analysis`, `list_idea_analyses`, `review_idea_analysis`).
   - Enforces preview-first approval workflows: analyses are recorded with `status = 'pending'` and transition to `accepted`, `overridden`, or `dismissed` upon explicit owner action.
   - Automatically transitions parent idea status from `captured`/`refining` to `analyzed` upon recording an overlap analysis.

2. **Deterministic & Semantic Overlap Detection Engine (`src-tauri/src/services/ai/overlap_engine.rs`):**
   - **Fast Deterministic Scorer (<25ms):** English stop-word filtering, text tokenization, and set-based Jaccard similarity scoring.
   - **Technology & Framework Extraction:** Automatically detects 25+ technologies, languages, and frameworks (e.g. `Rust`, `Tauri`, `React`, `SQLite`, `FastAPI`, `Docker`, `PostgreSQL`, `Vue`, `Next.js`).
   - **Hybrid Weighting:** Balanced scoring (50% text semantic similarity + 50% technology overlap) with bounding [0.0, 1.0].
   - **7 Actionable Recommendations:** Classifies overlap into `standalone`, `feature`, `extend`, `merge`, `reuse`, `save_for_later`, and `need_info` based on score thresholds and project lifecycle status (`current` vs `future`).
   - **Local AI Semantic Refinement:** Integrates directly with Ollama `qwen3.5:0.8b` using strict JSON schema output parsing to extract matched features and nuanced architectural rationale.
   - **Instant Heuristic Fallback:** When Ollama is offline, uninstalled, or RAM is constrained, the engine falls back seamlessly to deterministic scoring with `provider_used = 'deterministic'`.

3. **Project-to-Project Comparison Engine:**
   - Evaluates similarity between existing projects (`compare_projects` and `compare_project_against_all`).
   - Identifies shared technologies, overlapping functional keywords, and consolidation recommendations (`merge`, `modularize`, `shared_library`, `independent`).

4. **Typed Tauri IPC Commands (`src-tauri/src/commands/ideas.rs`):**
   - `create_idea_cmd`, `get_idea_cmd`, `list_ideas_cmd`, `update_idea_cmd`, `delete_idea_cmd`.
   - `analyze_idea_overlap_cmd`, `get_latest_idea_analysis_cmd`, `list_idea_analyses_cmd`, `review_idea_analysis_cmd`.
   - `compare_projects_cmd`, `compare_project_against_all_cmd`.
   - Registered all commands safely with input validation in `src-tauri/src/lib.rs`.

---

## 2. Architecture & Data Flow

```mermaid
flowchart TD
    Idea[Captured Idea / Raw Input] --> EdgeCheck{Length < 12 chars?}
    EdgeCheck -->|Yes| NeedInfo[Recommendation: 'need_info'<br>Confidence: 0.95]
    EdgeCheck -->|No| DetScan[Deterministic Tokenizer & Jaccard Engine<br>Duration: < 5ms]
    
    DetScan --> TechExtract[Extract Technologies & Frameworks]
    TechExtract --> ScoreCalc[Combined Score: 50% Text + 50% Tech]
    
    ScoreCalc --> AICheck{Allow AI & Ollama Ready & RAM >= 1GB?}
    AICheck -->|No / Offline| DetRules[Deterministic Decision Rules]
    AICheck -->|Yes| LocalOllama[qwen3.5:0.8b Local Inference<br>Strict JSON Schema]
    
    LocalOllama -->|Parse OK| SemOutput[Semantic Recommendation & Rationale]
    LocalOllama -->|Fail / Timeout| DetRules
    
    DetRules --> RecRouter{Score & Project Status}
    RecRouter -->|Score >= 50% & Active| RecFeature['feature'<br>Merge into active project]
    RecRouter -->|Score >= 50% & Future| RecMerge['merge'<br>Merge roadmap initiatives]
    RecRouter -->|Score >= 30%| RecExtend['extend'<br>Expand architectural scope]
    RecRouter -->|Score >= 15% & Tech Match| RecReuse['reuse'<br>Standalone with shared components]
    RecRouter -->|< 15% Overlap| RecStandalone['standalone'<br>Distinct new project]
    
    SemOutput --> StoreAnalysis[Persist in idea_analyses<br>Status: 'pending']
    DetRules --> StoreAnalysis
    NeedInfo --> StoreAnalysis
    
    StoreAnalysis --> UpdateStatus[Auto-transition Idea to 'analyzed']
    StoreAnalysis --> ReviewModal{Owner Review Modal}
    ReviewModal -->|Accept| StatusAccepted[Status: 'accepted']
    ReviewModal -->|Override| StatusOverridden[Status: 'overridden']
    ReviewModal -->|Dismiss| StatusDismissed[Status: 'dismissed']
```

---

## 3. The 7 Actionable Overlap Recommendations

| Recommendation | Trigger Criteria & Thresholds | Architectural Action |
|---|---|---|
| **`feature`** | Score $\ge 0.50$ against an active (`current` / `maintenance`) project | Incorporate as a feature or submodule in the existing project instead of maintaining a separate repository. |
| **`merge`** | Score $\ge 0.50$ against an unstarted/future (`future` / `backlog`) project | Consolidate the two concepts into a single unified roadmap initiative before beginning development. |
| **`extend`** | Score $\ge 0.30$ against an existing project | Extend the architectural boundary or add an optional module to the existing project. |
| **`reuse`** | Score $\ge 0.15$ with $\ge 2$ matching technologies | Build as a standalone project, but import and reuse core utilities, services, or models from the matched project. |
| **`standalone`** | Score $< 0.15$ with disjoint domain/technologies | Implement as an independent, standalone project without risk of functional duplication. |
| **`save_for_later`** | Evaluated by semantic model as valid but non-urgent | Park in the Idea Incubator backlog without active resource allocation. |
| **`need_info`** | Input length $< 12$ characters or lacking technical context | Prompt owner to supply problem statement, tech preferences, or scope before analysis. |

---

## 4. Test Verification & Quality Gates

All required verification suites were executed directly on the host:

| Verification Gate | Command | Result |
|---|---|---|
| **Overlap Engine Integration Tests** | `cargo test --test overlap_engine_test` | **5/5 passed** (0.09s) |
| **Complete Rust Test Suite** | `cargo test` | **48/48 passed** across 9 test suites |
| **Frontend TypeScript Typecheck** | `pnpm run typecheck` | **0 errors, 0 warnings** |
| **Frontend Vitest Unit Suite** | `pnpm run test` | **16/16 passed** across 3 test suites |
| **Frontend Production Build** | `pnpm run build` | **Build completed in 2.15s** |
| **Rust Binary Production Compilation** | `cargo build` | **Compiles cleanly with 0 errors/warnings** |
| **Native Wayland Execution Check** | `timeout 4s ./personal-desktop-hub` | **Starts cleanly under Wayland, XDG data dir resolved** |

### Test Breakdown in `tests/overlap_engine_test.rs`:
1. `test_deterministic_tokenization_and_jaccard_similarity`: Verifies stop-word removal, keyword tokenization, and strict Jaccard mathematical properties ($0.0 \le s \le 1.0$).
2. `test_ideas_crud_lifecycle_and_status`: Verifies complete idea CRUD, auto-derived titles, and field validation.
3. `test_overlap_engine_deterministic_recommendations`: Verifies `need_info`, `feature`, `merge`, and `standalone` classification paths without AI dependencies.
4. `test_analysis_persistence_and_review_workflow`: Verifies persistence of analysis results, auto-transition of idea status to `analyzed`, and owner review updates (`accepted`).
5. `test_project_to_project_comparison`: Verifies pairwise project comparison, shared technology detection, and similarity calculations.

---

## 5. Security, Privacy & Budget Invariants

1. **Zero Cloud AI Dependency & Strict ₹0/month Cost:**
   - Overlap analysis and semantic reasoning run strictly on the local Ollama instance (`qwen3.5:0.8b`).
   - Zero external API keys or cloud tokens required.
   - Deterministic engine guarantees full intelligence capability even when offline or with zero models downloaded.

2. **Preview-First Invariant:**
   - Overlap analysis results never directly modify or mutate projects, tasks, or repositories.
   - All analyses are inserted into `idea_analyses` with `status = 'pending'`.
   - Applying recommendations requires explicit user review (`accepted`, `overridden`, `dismissed`).

3. **Memory Safeguards:**
   - Serialized inference using an async mutex to prevent OOM.
   - Dynamically checks available RAM before calling Ollama ($\ge 1024$ MB safety buffer).
   - Models are unloaded after 5 minutes of inactivity.

---

## 6. Next Steps (Stage 5.5)

With Stage 5.4 verified and complete, the project is ready for **Stage 5.5 — Projects Workspace UI & Components**:
- Build `ProjectsPage.tsx` with dedicated tabs: Projects, Tasks, Ideas, and Repositories.
- Implement Idea quick-capture dialog and conversational refinement drawer.
- Implement Overlap Intelligence drawer displaying similarity scores, shared technologies, and review action buttons.
- Implement interactive project-to-project comparison matrix.
