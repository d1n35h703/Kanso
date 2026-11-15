# Phase 5 — Stage 5.2 Completion Report: Safe Repository Scanner & Parser Service

**SDLC | Phase 5 | Progress: 40% | Task: Stage 5.2 Safe Repository Scanner & Parser Service**

## 1. Objective and Architecture Boundaries

Stage 5.2 delivers a secure, strictly read-only repository intelligence scanner and parser service capable of analyzing local Git repositories selected by the user and explicitly connected GitHub repositories without modifying code or executing commands.

### Architecture and Security Boundaries:
- **Strict Read-Only Local Scanning:** Uses vetted Rust bindings (`git2`) for local Git repository inspection. Executes **zero** shell commands, build scripts, package managers, or file modification operations.
- **Root Canonicalization and Symlink Escape Protection:** Every repository root is canonicalized via `std::fs::canonicalize`. During file and directory traversal, any symlink is resolved; if the target falls outside the canonical root (`!target.starts_with(&canonical_root)`), it is skipped and rejected immediately.
- **Resource and Traversal Limits:**
  - Maximum directory traversal depth: **6**
  - Maximum individual file size: **512 KB** (`MAX_FILE_SIZE = 512 * 1024`)
  - Maximum scanned files per repository: **10,000**
- **Sensitive File Exclusion:** Automatically excludes `.env*`, `id_rsa*`, `id_ecdsa*`, `id_ed25519*`, `*.key`, `*.pem`, `*.p12`, `*.pfx`, `*.pkcs12`, `*.kdbx`, `credentials.json`, `auth.json`, `.netrc`, `secrets.yaml/json/toml`, and dependency directories (`node_modules`, `target`, `vendor`, `.venv`, `dist`, `build`, etc.). Excluded files are never sent to AI providers or logged.
- **Untrusted Input Invariant:** Repository files, commit messages, README text, and manifest metadata are treated as untrusted input. They are never executed, evaluated as shell scripts, or interpreted as instructions to the AI assistant.
- **GitHub Read-Only REST Inspection:** Uses `reqwest` with a 10-second timeout. Supports public repositories unauthenticated and private repositories via a Personal Access Token (PAT) stored exclusively in the OS Keyring (KWallet / Secret Service). Tokens are never logged, returned over IPC, or stored in SQLite. All requests monitor `x-ratelimit-remaining` and fail safely with typed errors when rate limits are exhausted.
- **Preview-First Intelligence Invariant:** Scanner findings generate `profile_update_proposals` in `pending` status. Changes are never automatically applied to project profiles; user review and explicit approval via `review_profile_proposal_cmd` is required.

---

## 2. Files Created and Modified

### Created:
- `src-tauri/src/services/mod.rs` (Exported scanner and GitHub services)
- `src-tauri/src/services/repo_scanner.rs` (Local Git scanner, symlink protection, depth/size limiters, 8 manifest parsers, language aggregator)
- `src-tauri/src/services/github.rs` (Read-only GitHub REST API client, rate limit handler, commit/README extractor)
- `src-tauri/src/db/repositories.rs` (Repository CRUD, junction mapping, scan history, findings, proposals, due scan queries)
- `src-tauri/src/commands/repositories.rs` (17 typed Tauri IPC commands for registration, scanning, proposal reviews, PAT storage)
- `src-tauri/tests/scanner_test.rs` (12 comprehensive automated integration tests)
- `docs/process/phase-reports/phase-5-stage-5.2-report.md` (Stage 5.2 completion report)

### Modified:
- `src-tauri/Cargo.toml` (Added `git2`, `toml`, and `tauri-plugin-dialog`)
- `src-tauri/Cargo.lock` (Locked dependency tree)
- `src-tauri/src/lib.rs` (Registered `services`, `tauri_plugin_dialog`, and 17 repository IPC commands)
- `src-tauri/src/db/mod.rs` (Exported `pub mod repositories;`)
- `src-tauri/src/commands/mod.rs` (Exported `pub mod repositories;`)
- `src-tauri/src/credentials/mod.rs` (Added `KEY_GITHUB_PAT` and `has_github_pat` status check)
- `architecture/security.md` (Documented scanner read-only security boundaries and symlink protections)
- `architecture/decisions.md` (Recorded Decision 006: Safe Read-Only Repository Intelligence Scanner)
- `docs/backend/api-contracts.md` / `backend/api-contracts.md` (Documented new repository and scanning IPC commands)

---

## 3. Supported Manifest Formats

The parser service supports 8 package manifest formats across major language ecosystems:

| Manifest | Ecosystem | Extracted Metadata | Frameworks Detected |
| :--- | :--- | :--- | :--- |
| `package.json` | JavaScript / TypeScript / Node | `name`, `version`, `description`, `dependencies`, `devDependencies` | React, Tauri, Vue, Svelte, Next.js, Express, Fastify, Tailwind CSS, Vite, Vitest, Jest |
| `Cargo.toml` | Rust | `name`, `version`, `description`, `dependencies`, `dev-dependencies` | Tauri, Axum, Actix Web, Rocket, Tokio, SQLite / rusqlite, Diesel, SQLx, Serde |
| `pyproject.toml` | Python (PEP 621 / Poetry) | `name`, `description`, `dependencies` | FastAPI, Django, Flask, SQLAlchemy, Pydantic, PyTorch, TensorFlow, Pandas |
| `requirements.txt` | Python (pip) | Package dependencies | Django, FastAPI, Flask, PyTorch, Pydantic, etc. |
| `go.mod` | Go | Module name, `require` dependencies | Gin, Echo, Fiber, GORM |
| `pom.xml` | Java (Maven) | `<artifactId>`, `<groupId>`, `<version>`, dependencies | Spring Boot, Hibernate, JUnit, Quarkus |
| `Gemfile` | Ruby (Bundler) | `gem` dependencies | Ruby on Rails, Sinatra, Sidekiq |
| `composer.json` | PHP (Composer) | `name`, `description`, `require`, `require-dev` | Laravel, Symfony |

*Design:* Parsers are modular helper functions in `repo_scanner.rs`, allowing new formats to be added cleanly without changing traversal logic.

---

## 4. Local Scanner & GitHub Integration Behavior

### Local Scanner:
1. Validates directory existence and canonicalizes path.
2. Opens repository via `git2::Repository::open`. Verifies Git database integrity, current branch, commit SHA, and default branch.
3. Traverses files up to depth 6, ignoring excluded directories (`.git`, `node_modules`, `target`, `vendor`, `.venv`).
4. Rejects symlinks pointing outside the repository root.
5. Ignores files $> 512$ KB and sensitive files (`.env*`, private keys, credential stores).
6. Computes language distribution across 20+ file extensions.
7. Parses all encountered manifests, extracts README excerpts, and aggregates frameworks.
8. Automatically creates structured findings and pending proposals for linked projects.

### GitHub Integration:
1. Connects to `https://api.github.com/repos/{owner}/{repo}` with 10s timeout and descriptive User-Agent.
2. Injects `Authorization: Bearer <token>` if a GitHub PAT is configured in OS Keyring.
3. Checks `x-ratelimit-remaining`; returns descriptive error with UTC reset timestamp if limit reached.
4. Extracts repository metadata, primary language, topics/frameworks, star count, and commit details on the default branch.
5. Decodes and summarizes `README.md` (up to 512 KB).
6. Creates structured scan records, findings, and pending proposals matching local scan formats.

### Scheduling Implementation:
- Query `list_due_repositories` checks for repositories where `last_scanned_at IS NULL` or `datetime(last_scanned_at, '+1 day') <= datetime('now', 'utc')`.
- Command `check_and_run_due_scans_cmd` executes scans for all due repositories upon desktop launch or user trigger.
- Zero background systemd daemons or independent background processes; runs purely within the desktop application lifecycle.

---

## 5. Verification Commands and Results

| Gate / Command | Details | Result |
| :--- | :--- | :--- |
| **Cargo Test Suite** | `cargo test --manifest-path src-tauri/Cargo.toml` | **36 tests passed, 0 failed** across 7 test suites: <br>• `scanner_test.rs`: 12 passed<br>• `projects_test.rs`: 6 passed<br>• `media_test.rs`: 7 passed<br>• `phase4_acceptance_audit.rs`: 4 passed<br>• `website_test.rs`: 3 passed<br>• `database_test.rs`: 3 passed<br>• `phase3_e2e_verification.rs`: 1 passed |
| **Frontend Typecheck** | `pnpm run typecheck` | `tsc --noEmit` passed with 0 errors |
| **Frontend Vitest Suite** | `pnpm run test` | **16 tests passed** across 3 suites |
| **Vite Production Build** | `pnpm run build` | Built in 2.47s |
| **Rust Binary Build** | `cargo build --manifest-path src-tauri/Cargo.toml` | Built in 26.93s |
| **Wayland Runtime Check** | `timeout 4s ./src-tauri/target/debug/personal-desktop-hub` | Launched and ran cleanly on Wayland until timed out |
| **Working Tree Inspection** | Verified via test `test_read_only_invariant_no_modifications` | File inventory and modification times identical before and after scanning |

---

## 6. Known Limitations and Scope Exclusions

- **Scope Exclusions Respected:**
  - Zero AI semantic analysis, idea refinement, or LLM calls.
  - Zero frontend UI components for scanner (belong to later UI stage).
  - Zero repository writes or code modifications.
  - No background systemd service.
- **Known Limitations:**
  - GitHub unauthenticated rate limit is 60 requests/hour per IP (documented and handled gracefully via rate-limit inspection). Private repositories require owner to provide PAT via settings.

---

## 7. SDLC Progress and Suggested Next Task

- **Stage Progress:** Stage 5.2: **100% complete**.
- **Phase 5 Progress:** **40% complete** (Stages 5.1 and 5.2 complete).
- **Suggested Next Task:** **Stage 5.3 — Idea Incubator & Conversational Refinement Engine**.
- **Gate:** Stage 5.2 is complete and committed to Git. Awaiting owner review before beginning Stage 5.3.
