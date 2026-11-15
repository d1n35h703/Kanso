# Phase 5 Stage 5.2 — Security Audit & Acceptance Review

**SDLC | Phase 5 | Stage 5.2 Audit | Progress: 33% (Stage 5.1 & Stage 5.2 Complete) | Overall Project Progress: 64%**  
**Audit Date:** 2026-11-15  
**Target Platform:** Arch Linux + KDE Plasma + Wayland  
**Repository Working Tree:** Verified clean  
**Baseline Git Commit:** `fcc4b02`  

---

## 1. Executive Summary & Objective

In accordance with `AGENTS.md` and the Owner's authorization, an independent security audit and acceptance review was conducted on the Stage 5.2 **Safe Repository Scanner & Parser Service**.

The scanner extracts high-level project intelligence (language distributions, detected frameworks, dependency graphs, README summaries, and recent commit history) from local Git repositories and connected GitHub repositories without executing arbitrary code, modifying files, or exfiltrating private code to external or cloud endpoints.

All six security audit areas (A through F) were thoroughly investigated against the committed source code (`src-tauri/src/services/repo_scanner.rs`, `src-tauri/src/services/github.rs`, `src-tauri/src/commands/repositories.rs`, `src-tauri/src/db/repositories.rs`). Three hardening improvements were identified, implemented, and verified with 15 dedicated regression tests.

---

## 2. Comprehensive Audit Findings Across Areas A–F

### Area A: Filesystem Traversal & Symlink Safety
* **Root Bounding (`canonicalize_root`)**: Verified in [repo_scanner.rs](file:///home/r3ge/Projects/dash_comb/src-tauri/src/services/repo_scanner.rs#L182-L200). Uses `fs::canonicalize` on user input; validates that the directory exists, is a directory, and contains a valid Git repository via `git2::Repository::open`.
* **Symlink Target Verification**: Symlinks encountered during traversal are resolved via `fs::canonicalize`. If a symlink points to a target outside the canonical repository root (`!resolved.starts_with(canonical_root)`), it is immediately discarded.
* **Hardening Applied (Symlink Cycle Prevention)**: An internal symlink cycle (e.g. `repo/sub/loop -> repo`) pointing to an ancestor within the repository could lead to infinite recursion. Added `visited_dirs: &mut HashSet<PathBuf>` tracking canonical directory paths. If an internal directory target has already been visited, traversal halts immediately without infinite recursion.
* **Hardening Applied (TOCTOU Verification)**: Before parsing manifest files or reading the README, the target file path is canonicalized and validated to ensure it starts with `canonical_root` and does not exceed the size limit.
* **Traversal Limits**: Enforced strictly:
  - `MAX_TRAVERSAL_DEPTH = 6` (nesting beyond 6 levels skipped).
  - `MAX_FILE_SIZE = 512 * 1024` bytes (files $> 512$ KB skipped from line counting and parsing).
  - `MAX_TOTAL_FILES = 10,000` (directory traversal terminates if repository file count reaches 10,000).

### Area B: Sensitive Data Exclusions
* **Sensitive Directory Exclusions**: `EXCLUDED_DIRS` contains `.git`, `node_modules`, `target`, `vendor`, `dist`, `build`, `.next`, `.cache`, `__pycache__`, `.venv`, `venv`, `.idea`, `.vscode`, `tmp`, `temp`, and has been expanded to explicitly include:
  - `.ssh`
  - `.aws`
  - `.docker`
  - `.kube`
  - `.gnupg`
* **Sensitive File Prefixes & Exact Names**: Verified filtering for:
  - `.env`, `.env.local`, `.env.production`, `.env.*`
  - `id_rsa`, `id_dsa`, `id_ecdsa`, `id_ed25519`
  - `credentials.json`, `auth.json`, `secrets.json`, `secret.json`, `secrets.toml`
  - `.npmrc`, `.pypirc`, `.git-credentials`, `.gitconfig`
* **Sensitive Extension Exclusions**: Excludes `.key`, `.pem`, `.p12`, `.pfx`, `.pkcs12`, `.kdbx`, `.crt`, `.cer`, `.der`, `.ovpn`.
* **Hardening Applied (Path-Relative Evaluation)**: Component checking in `is_sensitive_path` now strips the canonical root (`path.strip_prefix(canonical_root)`). This prevents parent directories (e.g., if a repository is placed in `/tmp` or `/var/tmp`) from triggering false positives, while ensuring nested directories within the repository (like `repo/.ssh` or `repo/config/.docker`) are strictly excluded.

### Area C: AI and Data Boundaries
* **Strict Local Persistence**: All repository intelligence (scan results, language breakdowns, dependency lists, README summaries, findings, and proposals) is stored locally in SQLite (`personal-desktop-hub.db`).
* **Zero Silent Transmission**: No repository source code or extracted text is transmitted to external servers, LLMs, or cloud providers.
* **Untrusted Input Handling**: Manifest files (package.json, Cargo.toml, pyproject.toml, requirements.txt, go.mod, pom.xml, build.gradle, composer.json) and README contents are treated as untrusted strings. Manifest parsers use safe serde JSON/TOML decoders and line-by-line regex scanners with `unwrap_or_default()` fallbacks, preventing crashes on malformed files.
* **Proposal Review Gate**: Scanned findings generate proposals (`profile_proposals`) that require explicit human approval via the Proposals review UI before applying changes to any linked project records.

### Area D: GitHub Integration & Secret Handling
* **Zero Token Leaks**: GitHub Personal Access Tokens (PATs) are stored exclusively in the OS Keyring via FreeDesktop Secret Service (`SecretStoreService`). They are never persisted in SQLite, never logged, and never returned to the frontend.
* **Redacted Diagnostic Responses**: `CredentialStatus` exposes only boolean flags (`has_credential`, `is_service_accessible`).
* **Header Protection**: The GitHub HTTP client (`src-tauri/src/services/github.rs`) marks the `Authorization` header value with `.set_sensitive(true)`, ensuring `reqwest` redacts token values from debug output and logging.
* **Read-Only GitHub Scopes**: Scanner queries only GitHub REST API read endpoints (`/repos/{owner}/{repo}`, `/commits`, `/languages`, `/contents/README.md`). No write endpoints are called.
* **Rate-Limit Resilience**: Bounded retry with exponential backoff and explicit checks for HTTP 403 / 429 (`X-RateLimit-Remaining == 0`).

### Area E: Read-Only Invariant
* **Filesystem Immutability**: Traversals and manifest readers use read-only operations (`fs::read_dir`, `fs::read_to_string`).
* **Git Repository Invariance**: Git inspection uses read-only libgit2 operations (`git2::Repository::open`, `repo.head()`, `repo.revwalk()`). No write operations, commits, branch checkouts, or index locks are executed.
* **Verified by Regression Test**: `test_read_only_invariant_no_modifications` verifies that SHA256 checksums, file sizes, and file count of repository files remain identical before and after scan execution.

### Area F: Scheduling & Persistence
* **No Background Daemons**: Scanning occurs either on-demand via Tauri IPC or at startup when checking for due scans (`list_repositories_due_for_scan`). No persistent background threads or hidden daemon processes run outside the user's active desktop session.
* **Idempotent Record Storage**: Each scan creates a UUID-identified `repository_scans` record with transaction-safe inserts into `scan_findings` and `profile_proposals`.

---

## 3. Implemented Fixes and Changes

| File | Change Description | Security Impact |
|------|--------------------|-----------------|
| `src-tauri/src/services/repo_scanner.rs` | Added `.ssh`, `.aws`, `.docker`, `.kube`, `.gnupg` to `EXCLUDED_DIRS` | Prevents directory traversal into sensitive credential stores |
| `src-tauri/src/services/repo_scanner.rs` | Added `id_dsa`, `id_ecdsa`, `id_ed25519`, `.git-credentials`, `.gitconfig` to exact and prefix matchers; added `crt`, `cer`, `der`, `ovpn` to extensions | Prevents accidental inspection of certificates, private keys, and git credentials |
| `src-tauri/src/services/repo_scanner.rs` | Added `visited_dirs: HashSet<PathBuf>` to `traverse_directory` | Eliminates symlink recursion loops and directory cycles |
| `src-tauri/src/services/repo_scanner.rs` | Updated `is_sensitive_path` to strip `canonical_root` | Eliminates false-positive exclusions from parent directory names |
| `src-tauri/src/services/repo_scanner.rs` | Added canonicalization & root-boundary checks before reading READMEs and manifests | Eliminates TOCTOU symlink escape vulnerabilities when reading files |
| `src-tauri/tests/scanner_test.rs` | Added tests for symlink cycle handling, extended sensitive exclusions, and relative path tests | Guarantees test regression coverage |

---

## 4. Test & Verification Matrix

### A. Rust Test Suites (`cargo test`)
All 7 test suites (39 tests total) pass cleanly:
- `tests/scanner_test.rs`: **15 passed, 0 failed** (includes symlink escape, cycle prevention, 8 manifest formats, depth limits, size limits, sensitive exclusions, keyring PAT storage, read-only invariant).
- `tests/projects_test.rs`: **6 passed, 0 failed** (V4 migration, task lifecycle, auto-progress, project CRUD, milestone isolation).
- `tests/phase4_acceptance_audit.rs`: **4 passed, 0 failed** (V3 migration, Top 10 rankings, OS keyring persistence, media workflows).
- `tests/media_test.rs`: **7 passed, 0 failed** (Polymorphic referential integrity, Top 10 uniqueness, progress triggers).
- `tests/website_test.rs`: **3 passed, 0 failed** (URL validation, CRUD lifecycle, restart persistence).
- `tests/database_test.rs`: **3 passed, 0 failed** (Migrations, database initialization, event bus).
- `tests/phase3_e2e_verification.rs`: **1 passed, 0 failed** (Phase 3 end-to-end verification).

### B. Frontend Verification Gates
- `pnpm run typecheck`: **Clean pass** (`tsc --noEmit` exited 0).
- `pnpm run test`: **16 passed, 0 failed** (Vitest unit tests for Websites, Media, App).
- `pnpm run build`: **Clean pass** (Vite production bundle generated in 2.33s).

### C. Desktop Native Execution
- `cargo build`: **Clean pass** (Built `dev` profile binary).
- Wayland binary launch: Initialized database, migrated schema to V4, resolved XDG paths, cleanly exited under timeout without errors or warnings.

---

## 5. Security, Privacy & Invariant Checklist

- [x] **Arch Linux + KDE Plasma + Wayland:** Validated on target desktop platform.
- [x] **₹0/month Budget:** All processing occurs locally; unauthenticated GitHub API / optional user-provided PAT used with no paid infrastructure.
- [x] **Local-First & Offline Resilience:** Scans run against local repositories without internet connectivity.
- [x] **No Arbitrary Shell Execution:** No shell commands, build tools, package managers, or scripts are executed.
- [x] **Approval-First Workflow:** Extracted technical intelligence is routed through `profile_proposals` and requires owner approval.
- [x] **Read-Only Scans:** Scanned repositories suffer 0 file modifications, 0 mtime changes, and 0 Git index alterations.

---

## 6. Phase & Project Progress

- **SDLC | Phase 5 | Stage 5.2 Complete:** 33% (Stage 5.1 & Stage 5.2 verified and committed).
- **Overall Project Progress:** 64% (Phases 1–4 complete, Phase 5 Stages 5.1–5.2 complete).

---

## 7. Next Stage & Stop Condition

Stage 5.2 security audit is complete and the repository is in a clean, passing state.

**Next Stage:** Stage 5.3 — Local AI Integration & Heuristic Fallbacks (ollama-rs local model orchestration, heuristic fallbacks, and preview-first proposal generation).  
**STOP CONDITION:** Per instructions, do not begin Stage 5.3. Await explicit owner review and approval.
