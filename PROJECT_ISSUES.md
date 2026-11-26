# Personal Desktop Hub — Project Issues & Deferred Technical Debt Register

**Classification:** Comprehensive Issue & Risk Register  
**Ordering:** Strictly ordered by severity (**High → Moderate → Low**)  
**Last Updated:** 2026-11-26  
**Reference Document:** `docs/project-follow-ups.md`

---

## Executive Summary

This register consolidates all known open, deferred, and mitigated technical debt items, operational caveats, and verification boundaries across SDLC Phases 0–11 and end-to-end automated testing. 

In accordance with repository invariants:
1. Low- and moderate-risk items are non-blocking for unrelated local desktop development.
2. The cloud budget remains strictly **₹0/month** with zero paid fallback.
3. No remote production D1 cleanups, Worker deployments, or database migrations are performed without explicit owner authorization.
4. Playwright automated end-to-end verification of the Vite renderer with mocked Tauri IPC confirmed **no defects found in the tested scenarios** under headless Chromium.
5. Firsthand native desktop smoke testing (R2) of the release Tauri binary (`personal-desktop-hub`) inside a network namespace with a disposable profile verified native WebKitGTK window launch, sidebar navigation, SQLite WAL migrations, and backend startup session persistence across restarts with **zero defects observed in the specifically exercised flows**. User-facing interactive form persistence, user-facing GUI backup/restore, and live OS Keyring retrieval were not safely exercised and remain explicitly recorded as **unverified in the native desktop app**. Historical Rust integration and frontend test results remain labeled as agent-reported.

---

## 1. High Severity Items

### Item 7.1: Live-Test Accidental Production Mutation Hazard
- **Phase / Module:** Phase 7 (Stage 7.5 Two-Way Sync Verification)
- **Status:** **RESOLVED for Ordinary Test Runs** (Operational caveat remains for explicitly enabled runs)
- **Severity:** **High** (Production data mutation during developer testing)
- **Evidence / Source:** Task 8237 forensic audit; Task 8482 verification run; `src-tauri/Cargo.toml`; `src-tauri/tests/stage_7_5_live_e2e_verification_test.rs`.
- **Historical Incident:**
  During initial Stage 7.5 test authoring, the live test binary was marked `#[tokio::test]` without an `#[ignore]` attribute and contained disk fallbacks to read credentials from `cloud/.dev.vars`. An ordinary `cargo test` invocation unintentionally executed the live test against production Cloudflare D1, committing 19 live mutations (sequences 113–131).
- **Mitigation & Safety Perimeter:**
  1. **Manifest Feature Gate:** `src-tauri/Cargo.toml` gates the binary behind `required-features = ["live-d1-tests"]` (non-default feature).
  2. **Test Isolation Attribute:** Decorated with `#[ignore = "Live D1 test requiring remote environment and explicit authorization"]`.
  3. **Runtime Fail-Closed Guard:** Requires `ENABLE_LIVE_D1_TESTS=1` in environment as the first instruction; exits immediately before initiating any network client or reading endpoints.
  4. **Credential Isolation:** Stripped all fallback reads of disk `.dev.vars` or `.env` files; requires explicit `SYNC_BRIDGE_URL` and `SYNC_BEARER_TOKEN` in the environment.
  5. **Endpoint Validation:** Strictly validates HTTPS scheme and exact production Worker hostname (`personal-hub-api.dineshdibbada7.workers.dev`).
- **Verification Result (Agent-Reported):**
  Ordinary `cargo test --locked --manifest-path src-tauri/Cargo.toml` executes all other test binaries (154 passed, 0 failed, 0 ignored), completely excluding the live D1 test binary.
- **Operational Caveat:**
  An explicitly authorized live test run remains possible if an operator specifies `--features live-d1-tests -- --ignored` and provides the three mandatory environment variables.
- **Blocks Unrelated Work:** **No**.

---

## 2. Moderate Severity Items

### Item 7.3: Live Cloud Anti-Resurrection Stale-Update Rejection Unverified
- **Phase / Module:** Phase 7 (Stage 7.5 Sync Engine)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Moderate** (Edge verification gap)
- **Evidence / Source:** `src-tauri/tests/stage_7_5_live_e2e_verification_test.rs`, lines 636–672.
- **Description:**
  Step 7 of the live verification harness verified deletion propagation and local `deletion_tombstones` insertion on peer desktop clients, but did not issue an HTTP push with a stale `base_version` against an already tombstoned entity to verify live HTTP 409 Conflict rejection by the production Cloudflare Worker edge API.
- **Local Coverage:**
  Anti-resurrection rejection and tombstone retention are fully verified locally against `wiremock` mock servers and offline unit tests in `entity_sync_engine_integration_test.rs`.
- **Blocks Unrelated Work:** **No**.
- **Target Revisitation:** During future multi-device live cloud staging passes.

---

### Item 7.4: Missing Acknowledged-Mutation Pruning in Cloud Worker
- **Phase / Module:** Phase 7 (Edge Architecture)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Moderate** (Long-term cloud storage growth)
- **Evidence / Source:** `cloud/src/sync/entities.ts`, `cloud/src/sync/confirm.ts`, ADR 008 Section 6.
- **Description:**
  The Cloudflare Worker edge implementation contains zero `DELETE FROM entity_mutations` statements. The mutation history table grows monotonically with each push operation.
- **Architectural Requirement (ADR 008):**
  To prevent resurrection of deleted entities from long-offline devices, `entity_states` tombstone records (`is_deleted = 1`) must remain indefinitely. However, acknowledged mutation records in `entity_mutations` should be pruned up to $\min(\text{device\_cursors.last\_acked\_mutation\_seq})$ after a safety grace period to remain well within Cloudflare D1's 500 MB free tier storage limit.
- **Blocks Unrelated Work:** **No**. Single-device and desktop operations are unaffected.
- **Target Revisitation:** Prior to multi-device production rollout or Release 1.0 compaction pass.

---

## 3. Low Severity Items

### Item 7.2: 31 Active Synthetic Entities Remaining in Cloud D1
- **Phase / Module:** Phase 7 (Stage 7.5 Remote State)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Low** (Data hygiene and inspection clarity)
- **Evidence / Source:** Read-only D1 metadata query (`SELECT entity_id, entity_type, current_version, is_deleted FROM entity_states WHERE is_deleted = 0;`), Step 8307 / 8384.
- **Description:**
  During initial live integration test runs (Runs 5–8 / task-8080 through task-8122), tests panicked prior to reaching Step 8 deletion teardown. As a result, 31 synthetic entities remain in `entity_states` with `is_deleted = 0`.
- **Constraint:**
  Zero cleanup is authorized at this time; remote rows remain preserved for owner audit. Does not affect desktop domain modules or local search.
- **Blocks Unrelated Work:** **No**.
- **Target Revisitation:** Prior to multi-device production rollout or during a dedicated cloud database hygiene pass.

---

### Item 7.5: Campaign-Only Cloud D1 Usage Deltas Unavailable
- **Phase / Module:** Phase 7 (Stage 7.5 Metrics)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Low** (Informational baseline limitation)
- **Evidence / Source:** Steps 7941, 7945, 7998, 8268 in `transcript_full.jsonl`.
- **Description:**
  Because no `wrangler d1 info` measurement was captured between applying additive migration `0002_two_way_sync_mutations.sql` and launching test Run 1, the isolated storage delta for live test executions cannot be mathematically separated from the one-time SQLite B-tree page allocations of the 3 new tables and 6 indexes (+204.4 kB aggregate delta).
- **Blocks Unrelated Work:** **No**.
- **Target Revisitation:** Informational only.

---

### Item 7.6: Mutation Inventory Table Discrepancy
- **Phase / Module:** Phase 7 (Stage 7.5 Audit Reconciliation)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Low** (Evidence reconciliation)
- **Evidence / Source:** Step 8394 query log artifact (`.system_generated/steps/8394/output.txt`) versus conversational report rendering in previous assistant turn.
- **Description:**
  In a previous assistant turn's displayed markdown inventory, certain UUID strings appeared repeated across different sequence rows. Programmatic evaluation of the raw step 8394 output artifact confirmed 131 distinct rows with 0 duplicate `mutation_id`s. This is confirmed as a markdown rendering/transcription anomaly in assistant output, not a database defect.
- **Blocks Unrelated Work:** **No**.
- **Target Revisitation:** Audit reconciliation complete; recorded for traceability.

---

### Item 8.1: Cloud Provider Keyring Storage & Network Isolation Mode
- **Phase / Module:** Phase 8 (AI Platform)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Low** (Security & configuration polish)
- **Evidence / Source:** `src-tauri/src/services/ai/provider.rs`, `architecture/ai-architecture.md`.
- **Description:**
  `CloudFreeProvider` currently defaults to offline simulation/mock mode (`mock_mode = true`, `api_key = None`). In accordance with ADR 004, when live zero-cost Google Gemini API keys are configured by the user, they must be stored in the OS Keyring (`ksecretd`), never written to disk or frontend state. Zero external network calls are made during test execution.
- **Blocks Unrelated Work:** **No**. Local Ollama and offline heuristic engines operate fully independently.
- **Target Revisitation:** Release configuration pass.

---

### Item 5.1: Native Folder Picker Dialog for UI Repository Scanning
- **Phase / Module:** Phase 5 (Repository Scanner UI)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Low** (UI convenience)
- **Evidence / Source:** `docs/process/phase-reports/phase-5-stage-5.5-projects-workspace-ui.md`, Section 11.
- **Description:**
  Scanning a local repository from the frontend UI currently relies on existing scanned repository records or typing an absolute path. The backend command `scan_local_repository_cmd` is fully wired, but native GUI folder-picker modal invocation (`tauri-plugin-dialog`) was deferred to avoid modal conflicts during workspace intake testing.
- **Blocks Unrelated Work:** **No**.
- **Target Revisitation:** Next desktop UI convenience pass.

---

### Item 1.1: Wayland System Integration Notice (`appmenu-gtk-module`)
- **Phase / Module:** Phase 1 (Desktop Shell Integration)
- **Status:** `OPEN — DEFERRED`
- **Severity:** **Low** (Cosmetic console diagnostic)
- **Evidence / Source:** `docs/process/phase-reports/phase-1-report.md`, Section 5.
- **Description:**
  On application launch from certain Linux desktop environments, GTK outputs a console diagnostic: `Failed to load module "appmenu-gtk-module"`. This occurs when the optional global menu proxy module is not installed on Arch Linux. Window rendering, IPC, and event loops function normally.
- **Blocks Unrelated Work:** **No**.
- **Target Revisitation:** Non-blocking; documented in Arch packaging notes.

---

## 4. Playwright End-to-End Application Verification Summary

**Harness:** Playwright (`@playwright/test` v1.57.0), Chromium headless  
**Target:** Local Vite preview server (`http://127.0.0.1:4173`), local mocked Tauri IPC, zero external network routing  
**Scope & Boundary:** Covered exclusively the Vite renderer with synthetic mocked Tauri IPC in Chromium headless—not the native Tauri/WebKitGTK application, real SQLite, or live cloud integrations. Rust unit and integration tests alone do not prove native desktop integration works.  
**Execution Date:** 2026-11-26  
**Result:** **7 passed, 0 failed (3.8s execution time)**  
**Defects in Tested Scenarios:** **None**

| Test Scenario | Status | Confirmed Defects in Tested Scenarios |
|---|---|---|
| **1. App Startup** (Shell, TopBar, SQLite WAL (#42), Dashboard widgets) | **PASSED** | None |
| **2. Complete Navigation** (Traverse all 10 domain routes via sidebar) | **PASSED** | None |
| **3. Command Palette** (Trigger Ctrl+K search dialog, verify, dismiss via Escape) | **PASSED** | None |
| **4. Capture Inbox** (Ingress cards, interactive tab switch to Entity Conflicts) | **PASSED** | None |
| **5. AI Assistant Workspace** (Model cards, local Ollama, Free Tier ₹0 quota) | **PASSED** | None |
| **6. Network Isolation** (Strict interceptor: verify zero external network calls) | **PASSED** | None (0 external calls) |
| **7. Console Reliability** (Verify zero fatal JavaScript console errors) | **PASSED** | None (0 fatal errors) |

**Conclusion:** No defects found in the tested scenarios during automated Playwright verification. No entries required in `PLAYWRIGHT_BREAKS.md`. This confirms expected renderer behavior across the tested flows under mocked IPC, but is not a claim of zero application-wide defects. Native desktop integration and live external integrations were not covered by this harness.

---

## 5. Native Desktop App Smoke Test Summary (R2)

**Binary Build:** `src-tauri/target/release/personal-desktop-hub` (Tauri 2 release binary compiled with embedded assets via `pnpm tauri build --no-bundle`)  
**Target Environment:** Arch Linux (x86_64) on KDE Plasma 6 (Wayland / Xwayland)  
**Containment & Profile Isolation:**
- Network: Per-process network namespace (`unshare -r -n bash -c "ip link set lo up && ..."`) enforcing loopback-only communication. Zero external WAN/LAN packets permitted.
- Storage: Fresh disposable profile root at `/tmp/disposable_hub_smoke_profile` with redirected `HOME`, `XDG_DATA_HOME`, and `XDG_CONFIG_HOME`.
- Real Database Invariant: Real SQLite profile at `/home/r3ge/.local/data/com.personaldesktophub.app/personal-desktop-hub.db` (684,032 bytes, Modify: `2026-11-24 17:23:03.852289495 +0530`) was verified completely untouched before and after test execution.

**Execution Date:** 2026-11-26  
**Result:** **Verified Clean Launch, Route Navigation & Backend Session Persistence; User-Facing UI Save & GUI Backup Flows Unverified**  
**Defects in Specifically Exercised Flows:** **None Observed** (Zero claim of application-wide defect absence)

| Native Verification Scenario | Scope | Result | Status |
|---|---|---|:---:|
| **1. Native Launch & WebKitGTK Rendering** | Desktop window initialization (1200x800) with dark cinematic theme and embedded assets | Screen capture & OCR verified TopBar, Sidebar, Dashboard Header, and status metrics rendered offline | **PASS** |
| **2. Database Migrations & Initialization** | Disposable SQLite database creation at `/tmp/disposable_hub_smoke_profile/...` | All 7 embedded refinery migrations applied cleanly; WAL journal active | **PASS** |
| **3. Native Sidebar Route Navigation** | Sidebar click dispatch to navigate from Dashboard (`/`) to AI Assistant (`/ai`) | Screen capture & OCR confirmed instant navigation to AI Assistant Workspace UI | **PASS** |
| **4. Backend Lifecycle Session Persistence** | Application process launch, `SIGTERM` shutdown, and restart against disposable profile | Verified startup session records in `app_sessions` persisted across restarts and counter incremented (10 sessions recorded) | **PASS** |
| **5. User-Facing UI Data Entry & Local Save** | Interactive form submission (e.g. Live Database Write note form, entity creation modals) via WebKitGTK | Background synthetic input injection via `xdotool` was constrained by KDE Plasma Wayland focus-stealing prevention. Flow was not safely exercised. | **UNVERIFIED (Not Exercised)** |
| **6. SQLite Engine Backup & Restore** | Direct engine-level `VACUUM INTO` backup to `disposable_backup.db` and restore into `restored.db` | `PRAGMA integrity_check;` returned `ok` on both files; exact table schema and record count parity (10 sessions) | **PASS** |
| **7. User-Facing GUI Backup & Restore** | Frontend GUI backup/restore triggers invoking Tauri IPC commands (`create_database_backup_cmd`, etc.) | Frontend GUI triggers were not interactively exercised in the native desktop window. | **UNVERIFIED (Not Exercised)** |
| **8. Background Input Injection Boundary** | Synthetic keyboard typing via `xdotool` from background subshell | Focus held by foreground window due to KWin Wayland focus policy. Verified as an expected automation/environment constraint under Wayland security rules, not an application defect. | **PASS (Environment Caveat)** |

**Conclusion & Boundary:** Native Tauri 2 and WebKitGTK runtime operation is verified on Arch Linux and KDE Plasma strictly for window initialization, embedded asset presentation, sidebar route navigation, schema migrations, and backend lifecycle session logging. Zero defects were observed in those specifically exercised flows. However, interactive user-facing UI data mutations and GUI-driven backup/restore workflows were not safely exercised and remain explicitly recorded as unverified. This verification does not constitute a claim of zero application-wide defects.
