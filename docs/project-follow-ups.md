# Project-Wide Follow-Ups and Deferred Issues Log

**File:** `docs/project-follow-ups.md`  
**Initial Baseline Date:** 2026-11-26  
**Document Classification:** Project-wide tracking log for deferred technical debt, operational caveats, and non-blocking follow-up items across all SDLC phases.

---

## 1. Owner Workflow & Progression Rule

> ### Owner Progression Rule (SDLC Invariant)
> Passing all required, safely scoped verification tests authorizes the owner to accept the current phase/stage and advance to the next planned phase.  
> 
> Unresolved, low- and moderate-risk technical items, operational caveats, and non-blocking cleanups remain tracked in this log as `OPEN — DEFERRED` items to be revisited during dedicated polish, hardening, or end-of-project release review.  
> 
> **Safety Boundary:** This progression rule **does NOT authorize** unreviewed remote mutations, production database row cleanups, edge worker deployments, database schema migrations, or any paid service activations. All work must strictly uphold the ₹0/month cloud budget and local-first offline invariants.

---

## 2. Tracking Item Legend & Standard Fields

- **Phase / Stage:** Applicable SDLC phase or stage.
- **Identifier & Title:** Unique reference descriptor.
- **Status:**
  - `OPEN — DEFERRED`: Known issue or debt item, deferred for future scheduled revisitation.
  - `RESOLVED`: Previously identified issue where verified mitigation has been integrated.
  - `NOT AUDITED`: Planned future phase not yet reached by active SDLC execution.
- **Severity:** `Low`, `Moderate`, `High`, or `Critical`.
- **Evidence / Source:** Document or task log establishing the finding.
- **Blocks Unrelated Work:** `No` (default for low/moderate risk) or `Yes` (with specific blocked operations named).
- **Target Revisitation:** When the item should be scheduled for review or resolution.

---

## 3. Phase-by-Phase Follow-Up Inventory

### Phase 0: Discovery & Architecture Baseline
*Sources: `README.md`, `AGENTS.md`, `architecture/architecture.md`, `architecture/decisions.md` (ADRs 001–006).*

- **Status:** **RESOLVED**
- **Follow-ups:** Baseline constraints established (Arch Linux + KDE Plasma + Wayland, single-user desktop, Tauri 2 + React + Rust + SQLite, ₹0/month budget, zero paid fallback, reject Oracle Cloud). All initial baseline architectural decisions approved. No open blocking issues.

---

### Phase 1: Repository Bootstrap, Tauri Shell, SQLite & Toolchain
*Sources: `docs/process/phase-reports/phase-1-report.md`, `src-tauri/migrations/V1__initial_schema.sql`.*

#### Item 1.1: Wayland System Integration Notice (`appmenu-gtk-module`)
- **Phase/Stage:** Phase 1
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Low`
- **Evidence / Source:** `docs/process/phase-reports/phase-1-report.md`, Section 5.
- **Description:** On application launch from certain Linux desktop environments, GTK outputs a console diagnostic: `Failed to load module "appmenu-gtk-module"`. This occurs when the global menu proxy module is not installed on Arch Linux. Window rendering, IPC, and event loops function normally.
- **Blocks Unrelated Work:** `No`. Unrelated feature and sync development is completely unaffected.
- **Target Revisitation:** Phase 11 (Packaging, system integration, and release readiness).

---

### Phase 2: Design System, App Shell, Layout & Navigation
*Sources: `docs/process/phase-reports/phase-2-report.md`.*

- **Status:** **RESOLVED**
- **Follow-ups:** Design system tokens, collapsible sidebar, top bar, React Router navigation, command palette, and settings shell delivered and verified. Domain logic for media modules and cloud services deferred to later phases as planned by design. No open follow-up defects.

---

### Phase 3: Local Data Vertical Slice (Websites & Bookmarks)
*Sources: `docs/process/phase-reports/phase-3-report.md`, `src-tauri/migrations/V2__websites_and_bookmarks.sql`.*

- **Status:** **RESOLVED**
- **Follow-ups:** Websites CRUD, tag/category management, XDG browser launching, and local persistence delivered. Outbox hooks and tombstone timestamps were deferred to Phase 7 and have been integrated into V7 schema.

---

### Phase 4: Personal Media Libraries (Games, Movies, Series, Anime, Books)
*Sources: `docs/process/phase-reports/phase-4-report.md`, `src-tauri/migrations/V3__media_libraries.sql`.*

- **Status:** **RESOLVED**
- **Follow-ups:** Relational schemas for all 5 media entertainment libraries, polymorphic collections, status tracking, FreeDesktop OS Secret Service Keyring integration (`ksecretd`), and zero-cost metadata provider adapters (AniList, Open Library) delivered with zero plaintext secrets. No open follow-up defects.

---

### Phase 5: Projects, Tasks, Milestones & Idea Intelligence Engine
*Sources: `docs/process/phase-reports/phase-5-stage-5.1-report.md` through `phase-5-stage-5.6-final-integration-delivery.md`, `src-tauri/migrations/V4__projects_and_ideas.sql`.*

#### Item 5.1: Native Folder Picker Dialog for UI Repository Scanning
- **Phase/Stage:** Phase 5 (Stage 5.5 / 5.6)
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Low`
- **Evidence / Source:** `docs/process/phase-reports/phase-5-stage-5.5-projects-workspace-ui.md`, Section 11.
- **Description:** Scanning a local repository from the frontend UI currently relies on existing scanned repository records or typing a path. The backend command `scan_local_repository_cmd` is wired, but native GUI folder-picker modal invocation (`tauri-plugin-dialog`) was deferred to avoid modal conflicts during workspace intake testing.
- **Blocks Unrelated Work:** `No`. Unrelated sync and cloud development is unaffected.
- **Target Revisitation:** Phase 9 (Advanced project intelligence) or Phase 11 (UI polish).

---

### Phase 6: Cloud Feasibility, Secure Telegram Webhook & Durable Inbox
*Sources: `docs/process/phase-6-cloud-provider-assessment.md`, `docs/process/phase-6-stage-6.2-implementation-design.md`, `docs/process/phase-reports/phase-6-stage-b-acceptance-report.md`, `phase-6-stage-c-acceptance-report.md`, `phase-6-stage-d-predeployment-audit.md`, `cloud/migrations/0001_simplified_watermark_schema.sql`.*

- **Status:** **RESOLVED**
- **Follow-ups:** Cloudflare Workers + D1 ingress bridge (`personal-hub-api`) deployed to `https://personal-hub-api.dineshdibbada7.workers.dev`. Numeric Telegram user ID allowlist, atomic batch staging, 7-day automated pruning for confirmed captures and deduplication logs, and durable desktop pull-and-confirm synchronization delivered. No open blocking issues.

---

### Phase 7: Two-Way Synchronization, Review UI & Conflict Handling
*Sources: `docs/architecture/decisions.md` (ADR 008), `docs/process/phase-7-stage-a-implementation-design.md`, V7 migration, Cloud migration `0002_two_way_sync_mutations.sql`, Stage 7.1–7.5 forensic audit logs.*

#### Item 7.1: Live-Test Accidental Production Mutation Hazard
- **Phase/Stage:** Phase 7 (Stage 7.5)
- **Status:** **RESOLVED for ordinary test runs**
- **Severity:** Previously `High` (Production mutation hazard during test runs)
- **Evidence / Source:** Task 8237 audit, Task 8482 safe verification run (`src-tauri/Cargo.toml`, `src-tauri/tests/stage_7_5_live_e2e_verification_test.rs`).
- **Historical Incident:** In initial Stage 7.5 test development, `stage_7_5_live_e2e_verification_test.rs` was marked `#[tokio::test]` without `#[ignore]` and fell back to reading credentials from `cloud/.dev.vars` on disk. Running general workspace `cargo test` unintentionally invoked the live test, committing 19 mutations (sequences 113–131) against production D1.
- **Resolution Implemented:**
  1. Manifest Gate: `src-tauri/Cargo.toml` specifies `[[test]] name = "stage_7_5_live_e2e_verification_test" required-features = ["live-d1-tests"]` (non-default Cargo feature).
  2. Test Attribute: Marked `#[ignore = "Live D1 test requiring remote environment and explicit authorization"]`.
  3. Runtime Assertions: Requires explicit `ENABLE_LIVE_D1_TESTS=1` as the first statement; fails closed before loading any URL or client.
  4. Credential & Endpoint Isolation: Removed all fallback reads of `cloud/.dev.vars` and `.env`; requires explicit `SYNC_BRIDGE_URL` and `SYNC_BEARER_TOKEN` in the environment.
  5. URL Guard: Validates HTTPS scheme and exact host `personal-hub-api.dineshdibbada7.workers.dev`.
- **Verification Evidence (Agent-Reported):** Ordinary `cargo test --locked --manifest-path src-tauri/Cargo.toml` in a clean environment executed 17 test binaries with **134 passed, 0 failed, 0 ignored**; the live test binary was completely excluded.
- **Operational Caveat:** An explicitly enabled live test run remains possible when an operator provides `--features live-d1-tests`, `-- --ignored`, and all three required environment variables.

#### Item 7.2: 31 Active Synthetic Entities Remaining in Cloud D1
- **Phase/Stage:** Phase 7 (Stage 7.5)
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Low` (Data hygiene and inspection clarity)
- **Evidence / Source:** Read-only D1 metadata query (`SELECT entity_id, entity_type, current_version, is_deleted FROM entity_states WHERE is_deleted = 0;`), Step 8307 / 8384.
- **Description:** During initial live integration test runs (Runs 5–8 / task-8080 through task-8122), tests panicked prior to reaching Step 8 deletion teardown. As a result, 31 synthetic entities remain in `entity_states` with `is_deleted = 0`.
- **Blocks Unrelated Work:** `No`. Unrelated desktop domain modules, search, and local persistence are unaffected. Specifically affects clean inspection of remote D1 entity counts.
- **Constraint:** Zero cleanup is authorized at this time; remote rows remain preserved for owner audit.
- **Target Revisitation:** Prior to multi-device production rollout or during a dedicated cloud database hygiene pass.

#### Item 7.3: Live Cloud Anti-Resurrection Stale-Update Rejection Unverified
- **Phase/Stage:** Phase 7 (Stage 7.5)
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Moderate` (Edge verification gap)
- **Evidence / Source:** `src-tauri/tests/stage_7_5_live_e2e_verification_test.rs`, lines 636–672.
- **Description:** Step 7 of the live verification harness verified deletion propagation and local `deletion_tombstones` insertion on peer desktop clients, but never issued an HTTP push with a stale `base_version` against a tombstoned entity to verify live HTTP 409 Conflict rejection by the Cloudflare Worker edge API.
- **Blocks Unrelated Work:** `No`. Verified locally against `wiremock` mock servers; does not block desktop domain or UI work.
- **Target Revisitation:** During the next authorized live cloud verification or staging pass.

#### Item 7.4: Missing Acknowledged-Mutation Pruning in Cloud Worker
- **Phase/Stage:** Phase 7 (Stage 7.5 / Architecture)
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Moderate` (Long-term cloud storage growth)
- **Evidence / Source:** `cloud/src/sync/entities.ts`, `cloud/src/sync/confirm.ts`, ADR 008 Section 6.
- **Description:** The Cloudflare Worker implementation contains zero `DELETE FROM entity_mutations` statements. The table grows monotonically with each push.
- **Invariant Requirement:** Under ADR 008 Section 6, `entity_states` tombstones (`is_deleted = 1`) must remain indefinitely to prevent resurrection of deleted entities from long-offline devices. Future compaction must prune only `entity_mutations` up to $\min(\text{device\_cursors.last\_acked\_mutation\_seq})$ after a safety grace period, while retaining all tombstone rows in `entity_states`.
- **Blocks Unrelated Work:** `No`. Does not block desktop application development or single-device operation. Affects long-term cloud database storage under high sync volume against the 500 MB D1 free tier limit.
- **Target Revisitation:** Architectural refinement pass before final Release 1 packaging.

#### Item 7.5: Campaign-Only Cloud D1 Usage Deltas Unavailable
- **Phase/Stage:** Phase 7 (Stage 7.5)
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Low` (Informational / audit baseline limitation)
- **Evidence / Source:** Steps 7941, 7945, 7998, 8268 in `transcript_full.jsonl`.
- **Description:** Because no `wrangler d1 info` measurement was captured between applying additive migration `0002_two_way_sync_mutations.sql` and launching test Run 1, the isolated storage delta for live test executions cannot be mathematically separated from the one-time SQLite B-tree page allocations of the 3 new tables and 6 indexes. Only aggregate pre-migration to post-campaign deltas (+204.4 kB, +3 tables) are established.
- **Blocks Unrelated Work:** `No`.
- **Target Revisitation:** Review at end-of-project documentation audit.

#### Item 7.6: Mutation Inventory Table Discrepancy (Chat Display vs Step Output Artifact)
- **Phase/Stage:** Phase 7 (Stage 7.5)
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Low` (Evidence reconciliation & audit consistency)
- **Evidence / Source:** Step 8394 query log artifact (`.system_generated/steps/8394/output.txt`) versus conversational report rendering in previous assistant turn.
- **Description:** In the previous assistant report's displayed markdown inventory, certain UUID strings (e.g., `7e782977...`, `00b46eb3...`, `c4c328cb...`) appeared repeated across different sequence rows (e.g. at seq 77 and seq 113). However, programmatic evaluation of the underlying step 8394 output artifact shows 131 distinct rows with 0 duplicate `mutation_id`s (row 77 is `c4d657ba...`, row 113 is `0820f18d...`). This appears to be a transcription/rendering artifact during report formatting. In adherence to read-only constraints, no fresh remote D1 queries were performed.
- **Status Resolution:** Marked as an unresolved evidence-reconciliation item; does not affect application code or database integrity.
- **Blocks Unrelated Work:** `No`.
- **Target Revisitation:** Next authorized cloud database inspection or end-of-project audit.

---

### Phase 8: Ollama / Cloud AI Adapters, Privacy Gate & Assistant
*Sources: `architecture/ai-architecture.md`, `docs/process/implementation-readiness.md` (Phase 8 criteria), `docs/process/phase-reports/phase-8-stage-8.1-report.md`.*

- **Phase Status:** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule.
  - *Progression Basis:* Passing all required, safely scoped verification tests authorizes phase acceptance for progression.
  - *Verification Note:* Accepted based on agent-reported passing test suite results (138 Rust tests across 17 binaries with 11 dedicated AI integration tests passing; 53 Vitest frontend tests passing; clean typechecks and build). These results are agent-reported and not independently verified in this turn. Ordinary tests remain safely isolated from live remote D1 mutation.
  - *Mock Isolation Boundary:* `CloudFreeProvider` is operating in mock-only simulation mode (`mock_mode = true`, `api_key = None`). No live cloud requests are made, and no claim of verified live cloud inference is made. Cloud calls remain strictly uninvoked.
  - *Deliverables Verified in Phase 8:*
    1. Local Ollama integration (`OllamaService`, `OllamaProvider`) with health checks, model discovery (`qwen3.5:0.8b`), and hardware RAM sufficiency validation (`/proc/meminfo`).
    2. Strict ₹0 Zero-Cost Quota Manager (`ZeroCostQuotaManager`) enforcing 15 RPM, 1,500 daily requests, backoff tracking, and zero paid fallbacks.
    3. Three-tier Privacy Classification Gate (`PrivacyGate`, `SensitivityLevel`) fail-closed against secrets and consent-gated for private project content.
    4. Human-in-the-Loop Proposal Engine (`AssistantEngine`) and interactive UI (`AiPage.tsx`) enforcing the immutable rule that AI never directly mutates SQLite without explicit preview and owner confirmation.

#### Item 8.1: Cloud Provider Keyring Storage & Network Isolation Mode
- **Phase/Stage:** Phase 8
- **Status:** `OPEN — DEFERRED`
- **Severity:** `Low` (Security & configuration polish)
- **Evidence / Source:** `src-tauri/src/services/ai/provider.rs`, `architecture/ai-architecture.md`.
- **Description:** `CloudFreeProvider` currently defaults to offline simulation/mock mode (`mock_mode = true`, `api_key = None`). In accordance with ADR 004, when live zero-cost Google Gemini API keys are configured by the user, they must be stored in the OS Keyring (`ksecretd`), never written to disk or frontend state. Zero external network calls are made during test execution.
- **Blocks Unrelated Work:** `No`. Local Ollama and deterministic offline engines operate fully independently.
- **Target Revisitation:** Phase 11 (Security hardening and credentials review).

#### Item 8.2: Scope Clarification: Proposed "Stage 8.2" Not in Approved Roadmap
- **Phase/Stage:** Phase 8
- **Status:** **RESOLVED (Omitted as unapproved scope)**
- **Severity:** `Low` (Roadmap alignment)
- **Evidence / Source:** Static audit of `process/process.md`, `architecture/ai-architecture.md`, `docs/process/implementation-readiness.md`.
- **Description:** An agent suggested a hypothetical "Stage 8.2: Streaming Inference & Context-Aware Assistant Memory". Formal roadmap audit confirmed that no "Stage 8.2" exists in the approved project documents. In adherence to owner instructions, Phase 8 was accepted on its 4 defined criteria without inventing scope.

---

### Phase 9: Project Intelligence & Repository Analysis
*Sources: `architecture/decisions.md` (ADR 006), `docs/process/implementation-readiness.md` (Phase 9 criteria), `src-tauri/tests/phase9_project_intelligence_test.rs`.*

- **Phase Status:** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule.
  - *Progression Basis:* Passing all required, safely scoped verification tests authorizes acceptance for progression.
  - *Verification Note:* Verified with 143 passed tests across 18 binaries (including 5 dedicated Phase 9 tests in `phase9_project_intelligence_test.rs`, 15 in `scanner_test.rs`, and 5 in `overlap_engine_test.rs`). All GitHub API operations run against local `wiremock` mock servers; zero external network requests made; zero local repository data transmitted to remote servers.
  - *Deliverables Verified in Phase 9:*
    1. Read-only local folder scanner implemented in Rust (`LocalRepoScanner`) with canonical root sandboxing, traversal depth/file size bounds, symlink escape rejection, and sensitive file/directory exclusion list.
    2. GitHub read-only repository integration (`GitHubService`) with minimal scopes, mockable base URL, rate-limit backoff header detection (`x-ratelimit-remaining`), error handling, and zero transmission of local files.
    3. Project profile generator (`ProposalEngine`, `HeuristicEngine`) extracting tech stack, architecture capabilities, description, and feature milestones from scan evidence with preview-first proposal review.
    4. Idea similarity comparison engine (`OverlapEngine`) providing 7 actionable recommendations (`feature`, `merge`, `extend`, `reuse`, `standalone`, `save_for_later`, `need_info`) with cited evidence and project-to-project comparison.

---

### Phase 10: Metadata Providers, Artwork & Dashboard Polish
*Sources: `docs/process/implementation-readiness.md` (Phase 10 criteria), `src-tauri/tests/phase10_metadata_and_polish_test.rs`, `src/pages/Dashboard.tsx`.*

- **Phase Status:** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule.
  - *Progression Basis:* Passing all required, safely scoped verification tests authorizes acceptance for progression.
  - *Verification Note:* Verified with 148 passed tests across 19 binaries (including 5 dedicated Phase 10 tests in `phase10_metadata_and_polish_test.rs`), 53 Vitest frontend tests across 7 test files, and 0 TypeScript compilation errors. All provider API queries run against local `wiremock` mock servers; zero external live network calls made during tests or development. Note: Earlier verification results are agent-reported, not independently verified.
  - *Zero-Cost Terms & Official Public Documentation Audit (Access Date: 2026-11-26):*
    1. **TMDB (The Movie Database):** Free API access for non-commercial personal applications. Rate limit: ~40 requests per 10 seconds. Keys managed securely via OS Keyring (`ksecretd`), never hardcoded or logged. Enforced via 250ms client-side limiter and in-memory TTL caching.
    2. **AniList:** Free public GraphQL endpoint (`https://graphql.anilist.co`). Rate limit: 30–90 requests per minute with IP burst protection. No API key required. Enforced via 500ms client-side limiter and TTL caching.
    3. **Open Library (Internet Archive):** Free public API (`https://openlibrary.org/search.json`). Fair-use rate limit: 1–3 requests per second with custom user agent. No API key required. Enforced via 350ms client-side limiter and TTL caching.
    4. **Steam Web & Store API (Valve):** Free public Store API (`/api/storesearch/`) with optional Web API Key (`ksecretd`). Fair-use IP rate limit (~1 req/s). Enforced via 350ms client-side limiter and TTL caching.
  - *Deliverables Verified in Phase 10:*
    1. Zero-cost rate-limited metadata adapters for TMDB, AniList, Open Library, and Steam with TTL caching.
    2. Secure, content-addressed artwork downloader (`ArtworkDownloader`) with HTTPS CDN domain allowlist validation, magic-byte format validation (JPEG, PNG, WEBP, GIF), directory traversal prevention, 10MB payload limit, and local disk cache.
    3. Dashboard configurable widgets in React (`Dashboard.tsx`) with user-driven widget reordering, visibility toggling (Show/Hide), persistent `localStorage` layout state, active media "Continue Watching/Reading" carousel, and system diagnostics.
    4. CSS motion-reduction rules adhering to `prefers-reduced-motion` (`motion-reduce:transition-none motion-reduce:animate-none`).

---

### Phase 11: Security Hardening, Backup/Recovery & Release Readiness
*Sources: `docs/process/implementation-readiness.md` (Phase 11 criteria), `src-tauri/src/db/backup.rs`, `src-tauri/src/db/export_import.rs`, `scripts/package-arch.sh`, `src-tauri/tests/phase11_security_backup_and_release_test.rs`.*

- **Phase Status:** **ACCEPTED (PROJECT COMPLETE)** under Owner Standing Rule.
  - *Progression Basis:* Passing all required, safely scoped verification tests authorizes phase acceptance and completion under the owner's standing rule.
  - *Verification Note:* Verified with 154 passed Rust tests across 20 test binaries (including 6 dedicated Phase 11 tests in `phase11_security_backup_and_release_test.rs`), 53 Vitest frontend tests across 7 test files, and clean TypeScript compilation (`tsc --noEmit`, 0 errors). Ordinary test runs remain safely isolated from live remote D1 mutation. Note: Earlier verification results are agent-reported, not independently verified.
  - *Official Documentation & Standards Sources (Access Date: 2026-11-26):*
    1. **SQLite `VACUUM INTO`:** `https://www.sqlite.org/lang_vacuum.html` — Non-destructive, online transaction-safe snapshot backup into a fresh target file while leaving active database untouched.
    2. **SQLite Online Backup API (`rusqlite::backup::Backup`):** `https://docs.rs/rusqlite/latest/rusqlite/backup/` — Transactionally streams b-tree pages directly between open database handles, used for atomic restore operations.
    3. **Tauri v2 Linux Packaging:** `https://v2.tauri.app/distribution/linux/` — Linux bundling standards, AppImage, Debian packages, and XDG desktop integration.
    4. **RFC 4180 Common Format and MIME Type for CSV:** `https://www.ietf.org/rfc/rfc4180.txt` — Standard comma-separated values escaping and quote doubling specification.
  - *Deliverables Verified in Phase 11:*
    1. **Consistent SQLite Backup & Safe Restore (`create_backup`, `restore_from_backup`, `run_integrity_check`):**
       - Online, defragmented backup via `VACUUM INTO` with post-backup `PRAGMA integrity_check;` validation and table count verification.
       - Accidental overwrite protection: fails closed unless `confirm_overwrite = true`.
       - Safe database restore: verifies backup file integrity before applying, checks for `refinery_schema_history` table compatibility, requires `confirm_overwrite_active_db = true`, creates an automatic pre-restore safety snapshot (`.bak`) before touching active state, streams pages via `rusqlite::backup::Backup`, and verifies post-restore integrity (with automatic rollback from safety snapshot on failure).
       - Corrupted backup rejection: malformed or alien database files are rejected with validation errors, leaving active data completely unharmed.
    2. **Structured JSON & CSV Export / Import (`FullLibraryExport`, `ImportSummary`):**
       - Full library JSON export across all 8 entity libraries (`websites`, `games`, `movies`, `series`, `anime`, `books`, `projects`, `ideas`). Completely excludes credentials and sensitive system paths.
       - Atomic transactional JSON import with format validation and outbox mutation synchronization.
       - RFC 4180 compliant CSV export and import for individual libraries with quote escaping and field parsing.
    3. **Comprehensive Security Audit & Prompt Injection Defense:**
       - All privileged operations strictly encapsulated behind typed Rust/Tauri IPC commands (`commands::backup`); React presentation layer has zero direct shell or filesystem access.
       - OS Keyring (`ksecretd`) credential isolation: zero secrets in SQLite, logs, exports, or frontend state.
       - Security path gate: `validate_safe_storage_path` rejects backups or file operations targeting sensitive system directories (`/etc`, `/usr`, `/boot`, `/sys`, `/proc`, `/root`, `~/.ssh`, `~/.gnupg`).
       - Prompt injection defense: `HeuristicEngine::validate_proposal` validates and rejects malicious input patterns (script injection, `rm -rf`, `curl | sh`, `DROP TABLE`, `ignore previous instructions`, `system prompt:`, `jailbreak`, `eval(`).
    4. **Arch Linux Native Packaging (`scripts/package-arch.sh`, `tauri.conf.json`):**
       - Standalone distribution archive generator (`scripts/package-arch.sh`) producing `personal-desktop-hub-0.1.0-x86_64.tar.gz` with XDG `.desktop` entry, 128x128 application icon, and executable permissions.
       - Arch Linux `PKGBUILD` template for pacman/AUR package distribution with system dependencies (`webkit2gtk-4.1`, `gtk3`, `sqlite`, `openssl`).
       - `tauri.conf.json` updated with bundle metadata, category (`Utility`), and Linux runtime dependencies.

---

## 4. Current Phase Acceptance State & Project Milestone

- **Phase 0–6:** **ACCEPTED** (Discovery, Shell, Design System, Websites, Media, Projects, Telegram Ingress).
- **Phase 7 (Two-Way Synchronization & Conflict Handling):** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule. (Items 7.2–7.6 tracked as open non-blocking follow-ups).
- **Phase 8 (Hybrid AI Platform & Privacy Gate):** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule. (`CloudFreeProvider` mock-only; Item 8.1 open & non-blocking).
- **Phase 9 (Project Intelligence & Repository Analysis):** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule. (Deliverables 9.1–9.4 verified; local and read-only invariants upheld).
- **Phase 10 (Metadata Providers, Artwork & Dashboard Polish):** **ACCEPTED FOR PROGRESSION** under Owner Standing Rule. (Deliverables 10.1–10.4 verified; zero live network calls; zero budget impact).
- **Phase 11 (Security Hardening, Backup/Recovery & Release):** **ACCEPTED (PROJECT COMPLETE)** under Owner Standing Rule. (Deliverables 11.1–11.4 verified; 154 Rust tests, 53 Vitest tests, 0 typecheck errors).
- **Project Milestone:** **ALL ROADMAP PHASES (0–11) SUCCESSFULLY IMPLEMENTED & ACCEPTED FOR PROGRESSION**.
- **Operational Invariant:** Project completion does NOT authorize live production D1 mutations, synthetic row cleanup, Worker deployments, or paid service activations. All open operational items remain documented and deferred for explicit owner action.
