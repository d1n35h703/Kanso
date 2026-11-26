# Phase 6 — Stage C Audit & Implementation Report: Desktop Capture Review & Approval UI
**Personal Desktop Hub — SDLC Phase 6: Cloud Feasibility Proof & Durable Telegram Ingress**

- **Milestone:** Phase 6 — Stage C (Desktop Capture Review, Approval UI & 8-Entity Conversion Engine)
- **Status:** **OWNER ACCEPTED** (2026-11-18)
- **Architectural Baseline:** ADR 007: Simplified Durable-Watermark Synchronization Architecture (CONFIRMED)
- **Remote Operations:** Strictly ZERO (No remote D1 migrations, no remote Worker deployments, no live Telegram webhook registrations)

---

## 1. Audit Corrections & Corrected State-Transition Model

The targeted audit identified a state conflict where conversion previously expected `pending_review` and set `approved`, making an Approve → Convert journey contradictory. This has been resolved across Rust domain logic, database operations, and React UI.

### 1.1 Formal State-Transition Model
1. **Initial Ingress:** All synchronized captures from the bridge land in `sync_inbox` with:
   - `review_status = 'pending_review'`
   - `converted_entity_id = NULL`
   - `converted_entity_type = NULL`
2. **Approve Action:**
   - Transitions an eligible pending capture from `pending_review` → `approved`.
   - Records any owner review notes and tags in SQLite.
   - Preserves `converted_entity_id = NULL`.
3. **Reject Action:**
   - Transitions an eligible pending capture from `pending_review` → `rejected`.
   - Rejected captures **cannot be converted**.
4. **Convert Action:**
   - Requires an `approved`, not-yet-converted capture (`review_status == 'approved'` AND `converted_entity_id IS NULL`).
   - If conversion is attempted on `pending_review`: rejected by Rust with `"Capture must be approved before conversion"`.
   - If conversion is attempted on `rejected`: rejected by Rust with `"Rejected capture cannot be converted"`.
   - If conversion is attempted on already-converted item: rejected by Rust with duplicate prevention error.
5. **Successful Conversion:**
   - Records `converted_entity_type` (e.g., `'website'`, `'project'`) and `converted_entity_id` (the generated UUID) in `sync_inbox`.
   - `review_status` remains strictly `'approved'` without regression.
6. **Failed Conversion Recovery:**
   - If validation fails (e.g. empty title, invalid URL protocol, negative hours, rating > 10) or database error occurs, the transaction rolls back cleanly.
   - `sync_inbox` retains its `'approved'` state.
   - `converted_entity_id` remains `NULL`.
   - Zero untracked or orphaned records are left in domain tables.
7. **Post-Conversion Invariants:**
   - Already-converted captures cannot be converted again.
   - Already-converted captures cannot have their review status demoted away from `'approved'`.
   - Notes and tags can still be edited and survive subsequent duplicate sync pulls (`commit_page_atomic` `ON CONFLICT DO NOTHING`).

---

## 2. Transaction Architecture & Atomic Rollback Evidence

### 2.1 Single SQLite Transaction Architecture
To guarantee atomic entity creation and conversion tracking without inventing parallel database abstractions:
- Each domain module (`websites.rs`, `projects.rs`, `games.rs`, `movies.rs`, `series.rs`, `anime.rs`, `books.rs`) provides `create_*_in_tx(conn: &Connection, input: ...)` accepting an active transaction reference.
- Standard `create_*(conn: &mut Connection, ...)` entry points simply wrap `create_*_in_tx` in `conn.transaction()?` preserving 100% backward compatibility for all existing tests and commands.
- `convert_capture` begins a single `let tx = conn.transaction()?;`. Inside this atomic unit:
  1. Guard checks capture status (`review_status == 'approved'` and `converted_entity_id IS NULL`).
  2. Dispatches to `create_*_in_tx(&tx, input)` to insert the domain record and relational tags.
  3. Updates `sync_inbox` with `converted_entity_type` and `converted_entity_id`.
  4. Commits `tx.commit()?`.
- If an error occurs during entity creation, tag insertion, or inbox tracking, or if the process drops before commit, SQLite rolls back the entire transaction.

### 2.2 Rollback Verification
Verified by integration test `test_19_atomic_conversion_rollback_on_simulated_failure`:
- An entity was inserted within an active transaction.
- A failure was simulated before commit, dropping the transaction.
- Querying the domain table verified 0 rows persisted (`SELECT COUNT(*) FROM websites WHERE title = ...` returned 0).
- Querying `sync_inbox` verified the capture retained `review_status = 'approved'` and `converted_entity_id = NULL`.

---

## 3. Support & Verification Matrix Across All Eight Entity Types

All 8 canonical library entities supported by the application were verified for valid conversion and required-field validation in `test_18_all_eight_entity_types_conversion_and_validation`:

| Entity Type | Creation Service (`_in_tx`) | Validated Fields Tested | Failure Path Tested | Test Status |
|---|---|---|---|---|
| **Websites** | `create_website_in_tx` | URL scheme/host, title, tags, categories | Empty title rejected | VERIFIED |
| **Projects** | `create_project_in_tx` | Title, category, status, priority, slug generation | Invalid category rejected | VERIFIED |
| **Ideas** | `create_idea` | Title fallback, raw_input persistence | Empty `raw_input` rejected | VERIFIED |
| **Games** | `create_game_in_tx` | Title, status, completion %, hours, rating 1-10 | Rating out of bounds (99) rejected | VERIFIED |
| **Movies** | `create_movie_in_tx` | Title, status, release year, rating 1-10, top 10 rank | Invalid movie status rejected | VERIFIED |
| **Series** | `create_series_in_tx` | Title, status, total seasons, season 1 auto-seed | Total seasons < 1 rejected | VERIFIED |
| **Anime** | `create_anime_in_tx` | Title, format, status, episodes total/watched | Watched > total rejected | VERIFIED |
| **Books** | `create_book_in_tx` | Title, authors, status, page count, current page | Empty authors rejected | VERIFIED |

---

## 4. Review-State Integrity & Verification

Verified via `test_20_review_status_lifecycle_and_invariants`:
1. `pending_review` capture cannot be converted (`Capture must be approved before conversion`).
2. Invalid review status strings (e.g. `"invalid_status"`) rejected by Rust validation.
3. `pending_review` → `rejected` transition successful with user notes.
4. `rejected` capture cannot be converted (`Rejected capture cannot be converted`).
5. `rejected` → `approved` transition successful (owner reconsideration).
6. `approved` → conversion succeeds.
7. Already-converted capture cannot be converted again (duplicate conversion prevented).
8. Already-converted capture cannot be demoted to `rejected` or `pending_review`.
9. Notes and tags survive subsequent duplicate synchronization pulls.

---

## 5. Frontend Workflow Verification

The UI workflow was verified in `src/__tests__/Inbox.test.tsx` (10 scenarios) using the Vitest jsdom browser environment:
1. **Header & Watermark Metrics:** Displays sequence watermark (`Seq #3`) and pending count (`1`).
2. **Filters & Search:** Verifies status tabs (`All`, `Pending Review`, `Approved`, `Rejected`), source selector, and live substring query.
3. **Complete User Journey:**
   - Selects pending capture.
   - Edits notes & tags, saves via "Save Notes & Tags".
   - Clicks "Approve Capture"; status in modal transitions to `approved`.
   - Clicks "Convert to Library Entity"; pre-filled form opens.
   - Submits form; converted badge appears on list card.
   - Re-opening details shows "Already Converted" button disabled.
4. **Quick Card Actions:** Instant Approve and Reject buttons on cards.
5. **Rejection Handling:** Rejection disables conversion.
6. **Frontend Validation:** Catches missing website URLs, book authors, and project titles before Tauri IPC dispatch.
7. **Failed Conversion Recovery:** Displays conversion error banner in modal while preserving approved status in state.
8. **Empty & Error States:** Verified graceful fallbacks when inbox is empty or IPC errors occur.
9. **On-Demand Sync Trigger:** "Sync Now" button invokes sync command and renders result summary banner.

> [!NOTE]
> **Testing Environment Distinction:** All frontend UI tests were executed in Vitest using jsdom (`@testing-library/react`). No native WebKit/Tauri WebView runtime tests were executed, as native WebView testing requires GUI display infrastructure and packaged desktop binaries.

---

## 6. Comprehensive Verification Command Results

All test suites executed locally and passed with zero failures:

| Suite | Scope | Result | Execution Time |
|---|---|---|---|
| **Rust Desktop Tests** | `cargo test --manifest-path src-tauri/Cargo.toml` | **74 / 74 passed** | 13.8s |
| **Rust Sync Integration** | `cargo test --test sync_integration_test` (Tests 1–21) | **21 / 21 passed** | 0.37s |
| **Frontend UI Suite** | `pnpm test` (5 test suites) | **40 / 40 passed** | 1.71s |
| **Desktop TypeScript** | `pnpm typecheck` (`tsc --noEmit`) | **0 errors** | 1.4s |
| **Cloudflare D1 Test Suite** | `npm test` in `cloud/` (`@cloudflare/vitest-pool-workers`) | **12 / 12 passed** | 1.14s |
| **Cloudflare TypeScript** | `npm run typecheck` in `cloud/` | **0 errors** | 1.0s |

---

## 7. Status & Boundaries

- **Stage C Status:** **OWNER ACCEPTED** (2026-11-18).
- **Stage A & Stage B Status:** **OWNER ACCEPTED** (unchanged).
- **Stage D Status:** **NOT AUTHORIZED — PLANNED FINAL**. Zero remote Cloudflare Worker deployments, D1 remote migrations, or Telegram webhook registrations occurred.
