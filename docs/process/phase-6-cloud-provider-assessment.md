# Cloud Provider & Database Feasibility Evaluation (Final Technical Revision)
**Personal Desktop Hub — SDLC Phase 6, Stage 6.1 Assessment**

- **Date of Original Evaluation:** 2026-11-16
- **Date of Final Revision:** 2026-11-16
- **Status:** Complete Assessment & Decision Preparation (Assessment Only — No Production Code Changes)
- **Target Platform:** Arch Linux + KDE Plasma + Wayland (Desktop) & Serverless Edge Ingress (Telegram Webhook)
- **Target Deliverable:** `docs/process/phase-6-cloud-provider-assessment.md`

---

## 1. Executive Summary

SDLC Stage 6.1 evaluates the architectural, operational, and cost feasibility of candidate cloud infrastructure providers to host the remote capture ingress for Personal Desktop Hub.

The primary mission is to establish a secure, phone-first capture bridge that continuously receives incoming Telegram webhook updates while the desktop workstation is offline, persists raw updates durably, validates sender authority via a numeric user ID allowlist, and exposes capture records to the future Phase 7 two-way synchronization engine.

### Key Assessment Findings (Qualified)
1. **Zero-Cost Constraint Compliance:** Under documented provider pricing policies as of November 2026, a strict ₹0/month cloud infrastructure budget is **technically feasible** without relying on trial credits. The project maintains an absolute invariant: no paid fallback, no automatic tier upgrades, no opt-in paid overages, and immediate work deferral if free allowances are exhausted.
2. **Preferred Candidate:** **Cloudflare Workers + Cloudflare D1** is identified as the preferred candidate architecture, subject to owner review and Stage 6.2 validation. It collocates V8 serverless edge compute with a managed SQLite database, avoids multi-vendor network hops, and operates without an active credit card requirement under documented free-tier terms.
3. **SQLite Dialect Alignment (Qualified Subset):** Cloudflare D1 provides a functional subset of SQLite rather than 100% runtime parity. Specific limitations—including a single-writer concurrency model, client-side batch transaction semantics (`db.batch()`), strict foreign key enforcement without global toggle, JavaScript 53-bit integer limits, and export re-import restrictions on virtual tables—require explicit schema testing before deployment.
4. **Disqualified Candidates:**
   - **Supabase (PostgreSQL):** Disqualified due to its **mandatory 7-day inactivity project pause** policy on the free tier, which breaks always-on capture availability if the user is inactive.
   - **Turso (libSQL):** Disqualified as a primary candidate because it lacks a native compute runtime for webhooks, necessitating a multi-vendor topology with external compute.
   - **Deno Deploy:** Excluded due to platform winding down / consolidation.
   - **Oracle Cloud:** Strictly disqualified by project invariant.

---

## 2. Mandatory Initial Repository Inspection & Architecture Baseline

### 2.1 Documentation Inspected
In accordance with Stage 6.1 requirements, the following repository documents were inspected:
- `AGENTS.md` (Repository-wide instructions and invariants)
- `README.md` (System summary)
- `main implementation.md` (High-level architecture)
- `product/vision.md` & `product/requirements.md` (Vision, user personas, functional requirements)
- `architecture/architecture.md` (System components)
- `architecture/decisions.md` (Confirmed ADRs 001–006, proposed decisions, and open research)
- `architecture/sync-architecture.md` (Outbox/inbox, cursor versioning, conflict policy)
- `architecture/security.md` (Threat models, OS Secret Service integration, repository scanning rules)
- `integrations/telegram.md` (Bot integration, capture commands, immediate persistence rules)
- `backend/api-contracts.md` (Proposed REST routes for webhooks, captures, and sync)
- `backend/database.md` (Local schema patterns, proposed cloud tables)
- `process/process.md` & `operations/deployment.md` (Operational guardrails and cost controls)
- `manifest.json` (Documentation manifest)

### 2.2 Classification of Architectural Decisions
| Category | Identified Decisions & Invariants |
|---|---|
| **CONFIRMED** | • Single-user personal desktop system targeting Arch Linux + KDE Plasma + Wayland.<br>• Desktop stack: Tauri 2 + React 19 + TypeScript + Rust + SQLite (WAL mode).<br>• Cloud budget: Strictly ₹0/month. No trial-credit dependency, paid overage, or paid fallback.<br>• Exclusion: Never recommend or use Oracle Cloud.<br>• Security: Strict Telegram numeric user ID allowlist; webhook authentication; secrets in OS Keyring or server-side environment variables; 0 frontend shell execution.<br>• Capture Invariant: Immediate durable persistence of raw Telegram updates before acknowledging webhook success (`200 OK`).<br>• Sync Invariant: Conflict resolution preserves both versions (no silent last-write-wins). Replicated records retain tombstones. |
| **PROPOSED** | • Operation outbox/inbox sync pattern with client cursor and remote transaction log.<br>• Cloud database table layout: `capture_submissions`, `capture_extractions`, `approvals`, `sync_outbox`, `sync_cursor`.<br>• REST endpoints for desktop sync: `POST /webhooks/telegram`, `GET /api/v1/captures`, `POST /api/v1/sync/push`, `GET /api/v1/sync/pull`. |
| **OPEN** | • Cloud host/region selection (addressed by this evaluation).<br>• Exact cloud SQLite schema definitions for captures and sync cursors (to be specified in Stage 6.2).<br>• Webhook secret rotation and auth token lifecycle between desktop sync client and Cloudflare Worker.<br>• Backup frequency, destination, offsite retention, and restoration testing schedule. |

### 2.3 Working-Tree & Implementation Discrepancies
- **Pre-existing Working Tree Changes:**
  - `package.json` and `pnpm-lock.yaml` contain changes from installing `playwright` for the Phase 5 Stage 5.6 Visual QA audit.
  - Untracked directories: `artifacts/qa/` (evidence screenshots), `docs/process/qa/` (audit report), `scripts/` (automation test scripts).
  - No untracked production application changes exist.
- **Documentation Alignment:** The existing `integrations/telegram.md` and `backend/api-contracts.md` accurately reflect the requirements for webhook idempotency and pre-acknowledgement persistence.

---

## 3. Provider Research & Comparative Analysis

The evaluation investigated three primary candidates and reviewed emerging alternatives:
- **Candidate A:** Cloudflare Workers + D1
- **Candidate B:** Turso (libSQL)
- **Candidate C:** Supabase (PostgreSQL + Edge Functions)
- **Candidate D:** Neon (Serverless Postgres) & Deno Deploy

### 3.1 Candidate A: Cloudflare Workers + D1 (Preferred Candidate)
* **Architecture:** V8 isolate serverless compute running across Cloudflare’s global edge network (300+ PoPs, including Mumbai, Delhi, Bangalore, Chennai, Hyderabad, and Kolkata), paired with **Cloudflare D1** (serverless distributed SQLite database).
* **Workers Free Plan Allowances (Documented November 2026):**
  - Invocations: **100,000 requests / day** (resets 00:00 UTC across all account workers).
  - CPU Execution Time: 10ms CPU time per invocation (network I/O wait is excluded from CPU time).
  - Memory: 128 MB RAM per invocation.
  - Startup Latency: Sub-millisecond (0ms cold starts via V8 isolates).
  - Cron Triggers: 5 scheduled triggers per account.
* **D1 Free Plan Allowances (Documented November 2026):**
  - Storage Cap: **500 MB per database** (with a cumulative account limit of **5 GB total storage** across up to 10 databases).
  - Row Reads: **5,000,000 rows / day**.
  - Row Writes: **100,000 rows / day**.
  - Transactions: Atomic batch execution via the client API `db.batch([stmt1, stmt2, ...])`.
* **D1 SQLite Compatibility Subset & Documented Limitations:**
  D1 is backed by SQLite, but it does **not** provide 100% identical runtime behavior to a local embedded SQLite instance:
  1. *No Interactive SQL Transactions:* Executing `BEGIN TRANSACTION`, `COMMIT`, or `ROLLBACK` directly returns `SQLITE_ERROR`. Atomic transactions must be submitted as a batch array using `db.batch()`.
  2. *Restricted PRAGMAs:* Low-level engine pragmas (`PRAGMA journal_mode`, `PRAGMA synchronous`, `PRAGMA cache_size`) are prohibited and throw `SQLITE_AUTH`.
  3. *Foreign Key Enforcement:* Foreign keys are enforced by default (`PRAGMA foreign_keys = ON`). They cannot be disabled globally; only transaction-scoped deferral (`PRAGMA defer_foreign_keys = on`) is permitted for table-rebuild migrations.
  4. *JavaScript 53-Bit Integer Ceiling:* Numeric values passing between SQLite and the V8 runtime are subject to `Number.MAX_SAFE_INTEGER` ($2^{53} - 1$). Telegram 64-bit integer identifiers (`update_id`, user IDs) and millisecond timestamps must be stored as `TEXT` or explicitly validated against 53-bit boundaries.
  5. *Virtual Tables & Export Re-Import Restriction:* D1 supports exporting virtual tables (such as Full-Text Search `FTS5`) via the `--compatibility=sqlite3_cli_only` option. However, **dumps generated with `sqlite3_cli_only` cannot be re-imported back into D1**; they are intended exclusively for standard SQLite CLI inspection and external local consumers.
  6. *Single-Writer Concurrency Ceiling:* D1 uses a single-writer replication model. High concurrency write bursts can queue or timeout if not bounded.
* **SQL Features Requiring Compatibility Testing in Stage 6.2:**
  - Partial unique indexes (`CREATE UNIQUE INDEX ... WHERE ...`).
  - Generated columns (`STORED` and `VIRTUAL`).
  - Table triggers (`CREATE TRIGGER ... AFTER INSERT`).
  - Strict typing mode (`CREATE TABLE ... STRICT`).
  - SQLite built-in date/time functions (`strftime`, `unixepoch`).
* **Billing & Credit Card Policy:**
  - *Official Policy:* Cloudflare documentation states that signing up for a Free plan and deploying Workers and D1 does not require billing information.
  - *Qualification:* Unverified until actual account creation; regional fraud-detection or automated risk-scoring may occasionally prompt for verification.
* **Overage Behavior, Fail-Closed Routing & Cloudflare Error 1027:**
  - Hard quota caps are enforced on the Free plan. When the 100,000 requests/day limit is reached, Cloudflare edge servers intercept requests before Worker invocation and return **HTTP 530** with response body containing **Cloudflare Error 1027 (`Worker Error: Exceeded daily request limit`)**.
  - *Route-Level Fail-Closed Reconciliation:* Cloudflare offers route-level `Fail open` vs `Fail closed` settings **only on Zone Routes** (custom domains proxied through a Cloudflare Zone where an external origin server exists behind Cloudflare). For standalone `workers.dev` endpoints (`<worker>.<subdomain>.workers.dev`), **there is no origin server behind the Worker**. Consequently, `workers.dev` endpoints are **inherently and natively fail-closed**: they cannot fail open because there is no origin server to bypass to. When Error 1027 or a runtime fault occurs, the edge rejects the request with HTTP 530.
  - *Security Implication of Edge Rejection:* When Cloudflare edge blocks a request due to Error 1027, **Worker application code does not run**. Secret token validation and user allowlisting do not execute because the Worker runtime is never spawned. Security is preserved because the edge outright rejects the request before it can reach any database or service. Telegram observes HTTP 530 (non-2xx) and retries delivery with exponential backoff.
* **Official Documentation (Verified 2026-11-16):**
  - [Cloudflare Workers Pricing](https://developers.cloudflare.com/workers/platform/pricing/)
  - [Cloudflare D1 Pricing & Platform Limits](https://developers.cloudflare.com/d1/platform/pricing/)
  - [Cloudflare D1 Limitations](https://developers.cloudflare.com/d1/platform/limits/)
  - [Cloudflare D1 Client API & Batch](https://developers.cloudflare.com/d1/build-with-d1/d1-client-api/)
  - [Cloudflare D1 Export & sqlite3_cli_only Compatibility](https://developers.cloudflare.com/d1/build-with-d1/import-export-data/)
  - [Cloudflare Workers Routing](https://developers.cloudflare.com/workers/configuration/routing/)
  - [Cloudflare Routes Fail Closed](https://developers.cloudflare.com/workers/configuration/routing/routes/#fail-closed)
  - [Cloudflare Troubleshooting Error 530 & Error 1027](https://developers.cloudflare.com/support/troubleshooting/cloudflare-errors/troubleshooting-cloudflare-5xx-errors/#error-530)

### 3.2 Candidate B: Turso (libSQL)
* **Architecture:** Distributed database based on libSQL (open-source SQLite fork).
* **Free Plan Allowances:** Up to 100 databases, **5 GB total storage**, 500M row reads/month, 10M row writes/month.
* **Billing Policy:** No credit card required at signup. Hard stops by default unless overages are explicitly enabled via CLI (`turso plan overages enable`).
* **Major Architectural Limitation:** Turso provides **no compute runtime** for public webhooks. To receive Telegram webhooks, an external serverless compute platform (such as Cloudflare Workers or AWS Lambda) must be provisioned.
* **Drawback:** Introduces a multi-vendor topology requiring dual credentials, cross-network latency, and independent failure points.
* **Official Documentation (Verified 2026-11-16):**
  - [Turso Pricing](https://turso.tech/pricing)
  - [Turso Architecture & Concepts](https://docs.turso.tech/concepts)

### 3.3 Candidate C: Supabase (PostgreSQL + Edge Functions)
* **Architecture:** Hosted PostgreSQL database with PostgREST, Auth, and Supabase Edge Functions (Deno runtime).
* **Free Plan Allowances:** 2 active projects, 500 MB database storage, 500,000 Edge Function calls/month, 5 GB egress bandwidth.
* **Critical Disqualification Factor — The 7-Day Inactivity Pause:**
  - *Official Supabase Policy:* If a free-tier project receives no direct database queries for **7 consecutive days**, Supabase automatically pauses the project to reclaim compute resources.
  - When paused, all database connections fail. A project can only be resumed manually by logging into the Supabase web dashboard.
  - *Impact on Personal Desktop Hub:* If the user is on leave or captures no items for 7 days, subsequent Telegram captures fail with unrecoverable connection errors. This directly violates the requirement for durable, always-on capture.
* **Secondary Drawback:** Requires PostgreSQL, introducing schema and dialect divergence from the desktop SQLite engine.
* **Official Documentation (Verified 2026-11-16):**
  - [Supabase Pricing](https://supabase.com/pricing)
  - [Supabase Project Pausing Documentation](https://supabase.com/docs/guides/platform/pausing)

### 3.4 Candidate D: Other Alternatives
* **Neon (Serverless Postgres):** Provides 100 compute-hours/month and 1 GB storage with scale-to-zero compute after 5 minutes of idle time. Lacks native webhook compute, and cold starts (500ms–2s) introduce latency to webhook acknowledgement.
* **Deno Deploy:** Deno announced that its team is joining Cloudflare and Deno Deploy is winding down. Not viable for new infrastructure.
* **Oracle Cloud:** Hard disqualification per project invariant.

---

## 4. Evaluation Criteria Matrix

| Criterion | Evaluation Standard | Cloudflare Workers + D1 | Turso (libSQL) | Supabase (Postgres) |
|---|---|:---:|:---:|:---:|
| **Monthly Infrastructure Cost** | Must remain strictly ₹0 | **PASS** (Documented Free Tier) | **PASS** (Documented Free Tier) | **PASS** (Documented Free Tier) |
| **Credit Card Requirement** | None on signup or free tier | **PASS** (Policy: Email only; unverified until signup) | **PASS** (Email only) | **PASS** (Email only) |
| **Automatic Billing Risk** | Hard stops; no unexpected charges | **PASS** (Hard caps return HTTP 530 / Error 1027) | **PASS** (Overages disabled by default) | **PASS** (Free tier blocked on cap) |
| **Always-On Ingress Availability** | Survives weeks of desktop inactivity | **PASS** (Zero inactivity sleep/pause) | **PASS** (Always accessible) | **FAIL** (7-day inactivity pause) |
| **Unified Compute + DB** | Single provider for webhook + DB | **PASS** (Worker + D1 in single boundary) | **FAIL** (Requires external worker) | **PASS** (Edge Functions + DB) |
| **Durable Ingress Persistence** | Disk write committed before 200 OK | **PASS** (Atomic D1 write) | **PASS** (libSQL write) | **PASS** (Postgres WAL write) |
| **Daily Request Capacity** | Sufficient for captures & sync | **PASS** (100,000 / day) | **PASS** (Compute dependent) | **PASS** (~16,000 / day) |
| **Daily Write Capacity** | Sufficient for raw updates & indexes | **PASS** (100,000 rows written / day) | **PASS** (~330,000 / day) | **PASS** (Storage bound) |
| **SQLite Dialect Alignment** | Matches desktop SQLite engine | **PASS** (Supported SQLite subset; requires testing) | **PASS** (libSQL SQLite subset) | **FAIL** (PostgreSQL dialect) |
| **Batch / Transaction Semantics** | Atomic multi-statement execution | **PASS** (Client `db.batch()`) | **PASS** (Interactive txn) | **PASS** (Postgres txn) |
| **Cold-Start Performance** | Minimal webhook latency | **PASS** (<5ms V8 isolates) | **CONDITIONAL** (External HTTP hop) | **CONDITIONAL** (Cold boot) |
| **Indian Latency (PoPs)** | Low latency from Indian networks | **PASS** (10+ Indian edge PoPs) | **CONDITIONAL** (AWS Mumbai region) | **CONDITIONAL** (AWS Mumbai region) |
| **Phase 7 Sync Readiness** | REST/JSON sync cursor pull/push | **PASS** (Native Worker routes) | **CONDITIONAL** (Extra proxy needed) | **PASS** (PostgREST) |
| **Vendor Lock-in Risk** | Portability of schema & data | **LOW** (Standard SQL dump) | **LOW** (Standard SQL dump) | **MEDIUM** (Postgres export) |
| **Overall Classification** | Compliance verdict | **PASS (PREFERRED)** | **CONDITIONAL** | **FAIL** |

---

## 5. Workload, Capacity & Storage Analysis (Revised)

To establish whether Cloudflare's free tier accommodates daily operations, workload estimates were calculated across three scenarios.

### 5.1 Storage Architecture & Allocation Boundaries
A clear distinction exists between platform allowances, database caps, and retention:
- **500 MB Per-Database Cap:** D1 imposes a hard ceiling of 500 MB on any single database on the Free plan.
- **5 GB Account Storage Allowance:** Cloudflare allows up to 5 GB of total storage across up to 10 distinct D1 databases per account.
- **Staging Buffer Policy:** D1 functions as an **ephemeral capture and sync staging buffer**, not the permanent repository. Permanent long-term storage resides exclusively in the local desktop SQLite database.

### 5.2 Granular Per-Capture Resource Cost Model
A single captured Telegram message incurs multiple database operations and storage overheads:
1. `raw_telegram_updates`: 1 row insertion (~2.0 KB raw JSON payload + 0.3 KB metadata = **~2.3 KB**).
2. `capture_submissions`: 1 row insertion (~1.2 KB parsed text, extracted metadata, status flags = **~1.2 KB**).
3. Primary Key & Secondary Indexes: B-tree indexes on `(update_id)`, `(user_id)`, `(status)`, and `(created_at)` add **~1.5 KB** per captured item.
4. Status Updates & Sync Operations: Transitioning an item (`pending` $\to$ `synced`) generates an `UPDATE` statement and cursor write.
5. Retries: A transient webhook failure retried by Telegram re-reads the idempotency index (1 read) without duplicating writes.
*Total Estimated D1 Storage Footprint per Captured Item:* **~5.0 KB to 6.0 KB** (accounting for indexes and row padding).  
*Total Estimated Writes per Captured Item:* **3 row writes** (1 raw insert, 1 capture insert, 1 status transition).

### 5.3 Workload Scenarios

All figures below are engineering estimates based on stated assumptions, not vendor guarantees.

#### Scenario 1: Light Personal Usage (2–5 captures/day)
- **Telegram Webhook Volume:** 5 updates / day (150 / month).
- **D1 Row Writes:** 5 items × 3 writes + 10 sync state writes = **~25 writes / day** (0.025% of 100k daily write limit).
- **D1 Row Reads:** 144 sync polling reads (desktop active 12h, checking every 5m) + 5 idempotency checks = **~150 reads / day** (0.003% of 5M daily read limit).
- **Daily Storage Addition:** 5 items × 6 KB = **30 KB / day** (~0.9 MB / month).
- **90-Day Retention Cloud Footprint:** **~2.7 MB** (0.54% of the 500 MB database cap).
- **Worker Requests:** 5 webhooks + 144 sync calls = **149 requests / day** (0.15% of 100k daily request limit).

#### Scenario 2: Normal Daily Usage (15–25 captures/day)
- **Telegram Webhook Volume:** 25 updates / day (750 / month).
- **D1 Row Writes:** 25 items × 3 writes + 25 sync state writes = **~100 writes / day** (0.10% of 100k daily write limit).
- **D1 Row Reads:** 200 sync polling reads + 25 idempotency checks = **~225 reads / day** (0.0045% of 5M daily read limit).
- **Daily Storage Addition:** 25 items × 6 KB = **150 KB / day** (~4.5 MB / month).
- **90-Day Retention Cloud Footprint:** **~13.5 MB** (2.7% of the 500 MB database cap).
- **Worker Requests:** 25 webhooks + 200 sync calls = **225 requests / day** (0.22% of 100k daily request limit).

#### Scenario 3: High-Volume Capture Usage (100 captures/day)
- **Telegram Webhook Volume:** 100 updates / day (3,000 / month).
- **D1 Row Writes:** 100 items × 3 writes + 100 sync state writes = **~400 writes / day** (0.40% of 100k daily write limit).
- **D1 Row Reads:** 500 sync polling reads + 100 idempotency checks = **~600 reads / day** (0.012% of 5M daily read limit).
- **Daily Storage Addition:** 100 items × 6 KB = **600 KB / day** (~18 MB / month).
- **90-Day Retention Cloud Footprint:** **~54 MB** (10.8% of the 500 MB database cap).
- **Worker Requests:** 100 webhooks + 500 sync calls = **600 requests / day** (0.60% of 100k daily request limit).

### 5.4 Limiting Factor Analysis
Under all three evaluated workloads, the primary resource consumption bottleneck is **D1 Database Storage (500 MB cap)**, rather than daily compute or write allowances. At 100 captures/day without desktop synchronization, the 500 MB database cap would be reached after approximately **2.3 years** of continuous accumulation. With the documented retention and desktop sync purge policy, storage stabilizes at approximately **~54 MB**, maintaining an **8.9x safety margin** below the 500 MB ceiling.

---

## 6. Proposed Cloud Architecture & Request Lifecycle

```
                                TELEGRAM REMOTE INGRESS
                                
  ┌─────────────────┐             POST /webhooks/telegram
  │  Telegram User  │ ───────────────────────────────────────────┐
  │   (iOS/Android) │                                            │
  └─────────────────┘                                            │
                                                                 ▼
                                                  ┌──────────────────────────────┐
                                                  │      Cloudflare Worker       │
                                                  │    (V8 Edge Compute, PoP)    │
                                                  └──────────────┬───────────────┘
                                                                 │
                                          ┌──────────────────────┴──────────────────────┐
                                          │ 1. Validate Secret Token Header             │
                                          │ 2. Parse JSON & Extract User ID             │
                                          │ 3. Check Numeric Allowlist (e.g. 123456789) │
                                          └──────────────────────┬──────────────────────┘
                                                                 │
                                                    Authorized?  │
                                                   ┌─────────────┴─────────────┐
                                                No │                       Yes │
                                                   ▼                           ▼
                                      ┌──────────────────────┐   ┌──────────────────────────────┐
                                      │ Log 403 & Terminate  │   │  Check Idempotency (update_id)│
                                      │ (Zero Data Leaked)   │   └─────────────┬────────────────┘
                                      └──────────────────────┘                 │
                                                                               ▼
                                                                 ┌──────────────────────────────┐
                                                                 │  Begin D1 Batch Transaction  │
                                                                 │  1. Insert raw_updates       │
                                                                 │  2. Insert capture_records   │
                                                                 └─────────────┬────────────────┘
                                                                               │
                                                                D1 Confirmed?  │
                                                   ┌───────────────────────────┴────────────────┐
                                                No │                                        Yes │
                                                   ▼                                            ▼
                                      ┌──────────────────────┐                     ┌──────────────────────────────┐
                                      │ Return HTTP 500      │                     │ Return HTTP 200 OK           │
                                      │ (Telegram Retries)   │                     │ (Acknowledge Ingress)        │
                                      └──────────────────────┘                     └──────────────┬───────────────┘
                                                                                                  │
                                                                                                  │
                                             DESKTOP SYNC (PHASE 7)                               │
                                                                                                  │
  ┌──────────────────────────────────────────────┐                                                │
  │              Desktop Workstation             │        GET /api/v1/sync/pull?cursor=...        │
  │     (Arch Linux + Tauri 2 + Local SQLite)    │ ◄──────────────────────────────────────────────┘
  └──────────────────────────────────────────────┘
```

### 6.1 End-to-End Ingress Lifecycle
1. **Telegram Webhook Dispatch:** Telegram Bot API transmits an HTTP `POST` to `https://<hub-ingress>.workers.dev/webhooks/telegram`.
2. **Pre-Shared Secret Header Validation:**
   - The Worker validates the `X-Telegram-Bot-Api-Secret-Token` header against the secret stored in Cloudflare environment bindings (`TELEGRAM_WEBHOOK_SECRET`).
   - If missing or mismatched, the Worker terminates immediately with HTTP `401 Unauthorized`.
3. **Sender Numeric Allowlist Enforcement:**
   - The Worker extracts `message.from.id` (or `callback_query.from.id`).
   - The numeric identifier is verified against the owner's configured numeric Telegram ID (`ALLOWED_TELEGRAM_USER_ID`).
   - *Security Policy:* If unauthorized, the Worker returns HTTP `403 Forbidden` and terminates. (Note: Unauthorized messages returning 403 cause Telegram to abort delivery for that update without retry spam).
4. **Idempotency Gate:**
   - The Worker queries `raw_telegram_updates` for `telegram_update_id`.
   - If the update is already recorded, the Worker skips processing and returns HTTP `200 OK` immediately.
5. **Durable Persistence Before Acknowledgement (Mandatory Invariant):**
   - The Worker issues an atomic batch statement via `env.DB.batch([...])`:
     - Statement A: Insert into `raw_telegram_updates (update_id, raw_json, received_at)`.
     - Statement B: Insert into `capture_submissions (id, update_id, user_id, raw_text, status, created_at)`.
6. **Acknowledgement Response:**
   - **On D1 Batch Success:** HTTP `200 OK` is returned to Telegram.
   - **On D1 Batch Failure or Timeout:** HTTP `500 Internal Server Error` is returned. Telegram logs delivery failure and initiates retry backoff.
7. **Phase 7 Desktop Pull Interface:**
   - When online, the desktop Rust client polls `/api/v1/sync/pull?cursor=<last_id>` presenting a bearer token stored in Linux OS Keyring (`com.personaldesktophub.app`).
   - The desktop applies updates locally in a SQLite transaction and acknowledges receipt via `/api/v1/sync/ack`.

---

## 7. Telegram Delivery, Failure & Recovery Analysis

### 7.1 Verified Telegram Webhook Retry Behavior & Semantics
Per official Telegram Bot API documentation (`setWebhook`):
- Telegram requires an HTTP status code in the `2xx` range to consider an update delivered.
- If the webhook endpoint returns a non-2xx status (e.g. 500, 502, 503, 530) or times out, Telegram will **repeat the request with exponential backoff**.
- **The 24-Hour Retention Ceiling:** Undelivered updates are retained on Telegram servers for **at most 24 hours**. This 24-hour retention is a **hard maximum sliding window, not an indefinitely recoverable queue**.
- **Permanent Data Loss on Expiration:** Any updates that Telegram fails to deliver within this 24-hour window are discarded by Telegram's Bot API and **cannot be recovered through any Bot API method**.
- If webhook errors persist, Telegram may flag the webhook as failing and cease regular delivery until re-initialized.

### 7.2 Recovery Beyond the 24-Hour Horizon & Polling Reconciliation
If Cloudflare experiences an extended outage, updates still within Telegram's 24-hour retention window can be recovered via long-polling reconciliation.

#### 7.2.1 Telegram Confirmation Mechanism & Offset Progression
- **Critical Semantics:** In the Telegram Bot API, simply calling `getUpdates` or saving an update locally does **not** confirm receipt to Telegram.
- **Confirmation Mechanism:** Telegram confirms updates **exclusively through the `offset` parameter of a subsequent `getUpdates(offset = N)` call**. Telegram considers all updates with `update_id < N` acknowledged and purges them from its pending queue only upon receiving that subsequent call.
- **Local Persistence & Offset Progression Sequence:**
  1. The desktop client calls `getUpdates(offset = current_offset, limit = 100)`.
  2. For each update, the client opens a local SQLite transaction, inserts the record into `raw_telegram_updates` and `capture_submissions`, and commits the transaction to disk.
  3. **Strict Order Rule:** Only AFTER the local transaction is durably committed to disk does the client advance the in-memory offset to `next_offset = update.update_id + 1` and dispatch the subsequent `getUpdates(offset = next_offset)` call.
  4. **Never** advance the offset before the transaction commits.

#### 7.2.2 Process Crash Handling & Idempotency
- If the desktop client crashes or terminates after persisting an update to local SQLite but before issuing the subsequent `getUpdates` call, Telegram will re-deliver the exact same `update_id` on restart.
- **Handling Duplicate `update_id` Values:**
  - The local database schema enforces `PRIMARY KEY (update_id)` on `raw_telegram_updates`.
  - The persistence logic executes an idempotent upsert (`INSERT OR IGNORE INTO raw_telegram_updates ...`).
  - If the incoming `update_id` already exists locally, the client safely skips re-inserting, detects it as already persisted, advances the offset to `update_id + 1`, and issues `getUpdates` to acknowledge it to Telegram.
  - This guarantees exact-once state with at-least-once delivery semantics across polling, webhook ingress, and future Phase 7 two-way cloud sync (where sync records also deduplicate on `update_id`).

#### 7.2.3 Safe Polling Recovery & Webhook Transition
- **Mutual Exclusivity:** Per official Telegram documentation, `setWebhook` and `getUpdates` are mutually exclusive. Calling `getUpdates` while a webhook is configured returns `HTTP 409 Conflict`.
- **Safe Transition Sequence:**
  1. The desktop application calls Telegram API `deleteWebhook(drop_pending_updates: false)`. **The `drop_pending_updates` parameter must be explicitly set to `false` to ensure Telegram preserves buffered pending updates.**
  2. Drain pending updates using the loop defined in Section 7.2.1 until `getUpdates` returns an empty array.
  3. Halt the polling loop.
  4. Verify that all in-flight polled updates are fully committed to durable local storage and confirmed via the final offset call.
  5. Call `setWebhook(url = worker_url, secret_token = secret, drop_pending_updates = false)`.
  6. Setting `drop_pending_updates: false` ensures Telegram immediately switches to webhook dispatch without discarding any new updates that arrived while polling was being shut down.
- **Residual Risk:** Any updates sent more than 24 hours prior to polling and expired from Telegram's sliding 24-hour retention window are permanently unrecoverable from the Bot API. Polling can only drain what Telegram still holds.

### 7.3 Emergency Alerts Design (Best-Effort & Decoupled)
If the cloud database approaches capacity or detects critical anomalies, an emergency alert is triggered:
- **Best-Effort & Asynchronous:** Alert delivery is strictly decoupled from the critical database transaction. The alert call (`sendMessage`) occurs **after** the transaction commits or aborts; an alert failure cannot cause transaction rollback or block webhook processing.
- **Rate-Limited:** Alerts are rate-limited to a maximum of **once per 6 hours** (tracked via a timestamp in D1 metadata or KV).
- **Graceful Failure:** If Telegram's outgoing API is unreachable or the Worker outgoing request quota is exhausted, the alert attempt fails silently with an error log.
- **Core Invariant:** **Never rely on an alert being delivered as proof that data was preserved.**

### 7.4 Fail-Closed Architecture & Cloudflare Ingress Routing

#### 7.4.1 Reconciling `workers.dev` with Route-Level Fail-Closed
- Cloudflare's documented route-level `Fail open` vs `Fail closed` toggle (configured under *Websites > Zones > Workers Routes*) applies **exclusively to Zone Routes** (custom domains proxied through a Cloudflare Zone where an external origin server exists behind Cloudflare).
  - In a Zone Route, `Fail open` bypasses the Worker and passes traffic directly to the origin server.
  - In a Zone Route, `Fail closed` blocks the request at Cloudflare's edge and returns an error page.
- On standalone `workers.dev` subdomains (e.g. `<worker-name>.<account>.workers.dev`):
  - **There is no origin server behind `workers.dev`**. The Worker script itself acts as the origin.
  - Therefore, route-level `Fail open` does **not exist and is physically impossible** on `workers.dev`; there is no upstream origin to bypass to.
  - Consequently, `workers.dev` is **inherently and natively fail-closed**: if the Worker encounters an unhandled exception or if the account exhausts its daily request allowance (100,000 requests/day on the Free plan), Cloudflare's edge rejects the request directly with **HTTP 530** and **Cloudflare Error 1027 (`Worker Error: Exceeded daily request limit`)**.
- **Is a Proxied Custom Domain Required?**
  - **No.** A custom domain is **NOT required** for fail-closed protection. The default `workers.dev` endpoint inherently fails closed without an origin server.
  - Introducing a custom domain would require purchasing a domain or managing a zone, which could violate the strict ₹0/month budget invariant or add unnecessary complexity without owner approval.
  - Therefore, `workers.dev` is confirmed as the approved zero-cost, fail-closed ingress endpoint.
- **Stage 6.2 Deployment & Verification Procedure:**
  1. In `wrangler.toml`, configure `workers_dev = true` without defining zone routes.
  2. Deploy using `wrangler deploy`.
  3. Send an unauthenticated test POST to `https://<worker>.<account>.workers.dev/webhooks/telegram` without headers; verify it returns HTTP 401.
  4. Confirm via Cloudflare dashboard that the Worker has no assigned Zone Routes or external origin bindings, verifying it cannot route to an unauthenticated fallback.
  5. *Future Custom Domain Rule:* If a custom domain is ever approved by the owner in a future phase, the Zone Route configuration must be explicitly audited and set to `Fail closed` via API or dashboard.

#### 7.4.2 Fail-Closed Failure Matrix

| Failure Mode | Worker Status Code | Telegram Response Action | Data Loss Risk | Fail-Closed Security Guarantee |
|---|:---:|:---:|:---:|---|
| **Secret Token Mismatch** | `401 Unauthorized` | Telegram treats as failed; drops update after retry limit | None (Spoofed traffic) | **Fail-Closed:** Request rejected before reaching database. |
| **Unauthorized User ID** | `403 Forbidden` | Telegram terminates delivery for update | None (Unauthorized traffic) | **Fail-Closed:** No database query executed; no data stored or exposed. |
| **Malformed JSON Payload** | `400 Bad Request` | Telegram logs format error | None | **Fail-Closed:** Parse failure terminates before persistence. |
| **D1 Database Unavailable** | `500 Internal Error` | Telegram retries with exponential backoff | None (Within 24h window) | **Fail-Closed:** Acknowledgement withheld until write succeeds. |
| **Worker Execution Timeout** | `502 / 504 Gateway Error` | Telegram retries with exponential backoff | None (Within 24h window) | **Fail-Closed:** No partial commit possible without D1 completion. |
| **Cloudflare Error 1027 (Daily Request Limit Exceeded)** | `HTTP 530 / Error 1027` | Telegram retries with exponential backoff | Risk if quota depleted >24h | **Fail-Closed:** Cloudflare edge rejects request wholesale. (Note: Application-level auth does NOT run). |
| **Daily D1 Write Quota Reached** | `429 Too Many Requests` | Telegram retries with exponential backoff | Risk if quota depleted >24h | **Fail-Closed:** Rejection preserves ₹0/month budget; no auto-upgrade. |
| **Storage Cap Threshold Reached (450 MB)** | `500 Internal Error` | Telegram retries; best-effort alert sent | Risk if unaddressed >24h | **Fail-Closed:** Worker refuses new writes; existing data untouched. |
| **Network Drop During Write** | `Connection Reset` | Telegram retries with exponential backoff | None | Handled via atomic batch and idempotency check. |
| **Desktop Offline for 14 Days** | `200 OK` (Buffered in D1) | None (Delivery successful) | None | D1 holds unsynced captures until desktop connects. |

---

## 8. Retention, Backups & Disaster Recovery

### 8.1 Unambiguous Retention Policy
The cloud database is a **staging transit buffer**, not the permanent record store:
- **Synced Records:** Once the desktop workstation pulls a capture and issues a sync acknowledgement (`/api/v1/sync/ack`), the record status is set to `synced`. Synced records are automatically purged after **30 days** to conserve D1 storage.
- **Unsynced Records:** **Unsynchronized captures are NEVER silently deleted or purged, regardless of age.** They remain in D1 until explicitly pulled and acknowledged by the desktop client.
- **Storage Approaching Threshold (400 MB / 80% Capacity):** Worker logs a warning and transmits a best-effort, rate-limited alert to the owner.
- **Storage Reaching Threshold (450 MB / 90% Capacity):** Worker gracefully refuses new incoming captures by returning HTTP `500 Internal Server Error` to Telegram (keeping new updates in Telegram's 24-hour retry queue) and emits a best-effort rate-limited alert. **Existing unsynced captures are never purged.**
- **Storage Hard Cap (500 MB):** D1 write queries fail with a storage full error. Worker catches the error, aborts the transaction, and returns HTTP 500. Zero existing data is overwritten or deleted.

### 8.2 Backups, Disaster Recovery & Open Decisions
The application employs three distinct backup tiers:
1. **Authoritative Local Desktop Replica:**
   - The primary long-term backup is the local SQLite database on the desktop workstation (`~/.local/data/com.personaldesktophub.app/personal-desktop-hub.db`), populated via Phase 7 two-way synchronization.
2. **D1 Time Travel (Point-in-Time Recovery):**
   - Cloudflare D1 provides automated Time Travel point-in-time recovery.
   - *Limitation:* On the Free plan, Time Travel retention is strictly limited to **7 days** (compared to 30 days on paid tiers).
3. **Independent SQL Exports:**
   - Database schemas and records can be dumped using the Wrangler CLI:
     ```bash
     wrangler d1 export <db-name> --remote --output=./backup.sql
     ```
   - *Virtual Table Export:* If FTS5 virtual tables are used, the export must specify `--compatibility=sqlite3_cli_only`. **Such dumps cannot be imported back into D1**, but serve as complete offline backups readable by standard SQLite tools.
4. **Open Backup Decisions Requiring Owner Establishment:**
   - Exact offsite backup frequency (e.g. daily cron vs manual trigger).
   - Offsite backup storage destination (e.g. local encrypted tarball vs USB backup).
   - Backup retention schedule.
   - Scheduled restoration drill frequency to verify dump integrity.

---

## 9. Zero-Cost Compliance Assessment (Qualified)

The project's mandatory ₹0/month cloud infrastructure requirement was audited against Cloudflare's published terms:

1. **Credit Card Requirement:**
   - *Documented Term:* Cloudflare documentation states that an account may deploy Workers and D1 on the Free plan without providing a payment card.
   - *Qualification:* Unverified until actual registration. Regional fraud detection systems may prompt for identity verification.
2. **Automatic Paid Tier Upgrades:**
   - *Verified Fact:* Free plan accounts cannot be automatically upgraded to the Workers Paid tier ($5/month base) without explicit billing authorization.
3. **Paid Overages:**
   - *Verified Fact:* Free plan resource exhaustion results in **hard stops** (Cloudflare Error 1027, HTTP 429, or HTTP 5xx error responses). Cloudflare does not offer pay-as-you-go overages on the Free plan; overages require an active Paid subscription.
4. **Policy Revision Risk:**
   - Cloudflare retains the right to modify free tier limits or terms.
   - *Project Invariant:* If Cloudflare introduces mandatory payment requirements or alters free quotas in a way that breaks functionality, cloud ingress will be paused or migrated. **Under no circumstances will a paid tier be activated.**

---

## 10. Open Questions & Technical Risks (For Stage 6.2)

1. **D1 SQLite Subset Validation:**
   - Verify in a local mock environment whether D1 supports all specific constraints planned for `capture_submissions` (e.g. check constraints, partial indexes, and default timestamp functions).
2. **Secret Generation & Injection:**
   - Define a cryptographically secure random token generation procedure for `X-Telegram-Bot-Api-Secret-Token` and document its injection via `wrangler secret put`.
3. **Wrangler Project Setup:**
   - Prepare a minimal, isolated repository subdirectory (`cloud/`) containing `wrangler.toml`, TypeScript source code, and migration scripts, without polluting the core desktop Tauri repository.

---

## 11. Proposed Architecture Decision (Revised for Owner Review)

> **PROPOSED ARCHITECTURE DECISION — ADR 007 (REVISED)**
> 
> **Title:** Cloud Ingress Platform Selection: Cloudflare Workers + Cloudflare D1  
> **Status:** PROPOSED — Awaiting Owner Review  
> **Date:** 2026-11-16  
> 
> **Context:**  
> The Personal Desktop Hub requires an always-available cloud ingress for remote Telegram captures while the desktop workstation is offline. The solution must strictly adhere to the project's ₹0/month cloud budget, survive extended periods of desktop inactivity without sleeping or pausing, and integrate with the future Phase 7 two-way synchronization engine.
> 
> **Decision:**  
> 1. Adopt **Cloudflare Workers** as the preferred serverless edge compute runtime for the Telegram webhook, subject to owner approval.
> 2. Adopt **Cloudflare D1** as the preferred serverless edge SQLite database for durable capture staging and sync outbox storage.
> 3. Enforce the mandatory numeric Telegram user ID allowlist at the Worker edge prior to executing database queries.
> 4. Enforce immediate durable persistence of raw updates to D1 within an atomic client batch (`db.batch()`) before returning HTTP 200 OK to Telegram.
> 5. Reject Supabase due to its 7-day inactivity pause policy.
> 6. Deploy on `workers.dev`, which is natively fail-closed (returns HTTP 530 / Error 1027 on quota exhaustion without an origin server bypass), avoiding the cost or complexity of custom zones.
> 7. Bind only to the documented Free plan. If free quotas are exhausted or provider terms change, defer capture operations safely; never enable paid upgrades or paid fallbacks.
> 
> **Consequences & Acknowledged Risks:**  
> - D1 supports a subset of SQLite; explicit compatibility testing is required in Stage 6.2 for transaction batches, foreign keys, and 53-bit integer boundaries.
> - Undelivered Telegram updates older than 24 hours cannot be recovered via webhooks or polling due to Telegram's 24-hour delivery horizon.
> - D1 virtual table exports using `sqlite3_cli_only` cannot be re-imported into D1.
> - The no-credit-card requirement is based on documented Cloudflare policy and remains unverified until account registration.

---

## 12. Recommended Stage 6.2 Prerequisites

Before proceeding to Stage 6.2 implementation:
1. **Owner Review & Approval:** Review this revised Stage 6.1 assessment and approve proposed ADR 007.
2. **Prerequisites for Stage 6.2 (Execution only after authorization):**
   - Create a free Cloudflare account (confirming no-credit-card policy).
   - Install Cloudflare `wrangler` CLI locally.
   - Register the Telegram bot with `@BotFather` and obtain the bot token.
   - Confirm the owner's Telegram numeric user ID.
   - Draft and test the D1 database migration schema (`0001_telegram_ingress.sql`).
