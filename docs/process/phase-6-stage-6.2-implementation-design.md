# Stage 6.2 Implementation Design: Simplified Durable-Watermark Architecture
**Personal Desktop Hub — SDLC Phase 6: Cloud Feasibility Proof & Durable Telegram Ingress**

- **Date of Technical Revision:** 2026-11-18
- **Architectural Paradigm:** Simplified Durable-Watermark Bridge (Owner-Approved Revision)
- **Status:** ADR 007 CONFIRMED
  - **Stage A (Local Cloud Ingress & D1 Package):** COMPLETED & VERIFIED (2026-11-18)
  - **Stage B (Desktop Sync Adapter & Durability):** **OWNER ACCEPTED** (2026-11-18)
  - **Stage C (Desktop Capture Review UI & Conversion):** **OWNER ACCEPTED** (2026-11-18)
  - **Stage D (Remote Infrastructure & Webhook):** PLANNED FINAL (No Remote Operations Authorized)
- **Cloud Provider:** Cloudflare Workers (V8 Serverless Edge) + Cloudflare D1 (Distributed SQLite)
- **Target Resources:**
  - Worker: `personal-hub-api` (`https://personal-hub-api.dineshdibbada7.workers.dev`)
  - D1 Database: `personal-hub-db` (Binding: `DB`)
  - Webhook Ingress Route: `POST https://personal-hub-api.dineshdibbada7.workers.dev/webhooks/telegram`
  - Generic Capture Ingress Route: `POST https://personal-hub-api.dineshdibbada7.workers.dev/api/v1/captures`
  - Sync Pull Route: `GET https://personal-hub-api.dineshdibbada7.workers.dev/api/v1/sync/pull`
  - Sync Confirmation Route: `POST https://personal-hub-api.dineshdibbada7.workers.dev/api/v1/sync/confirm`

---

## 1. Executive Summary & Core Architectural Direction

### 1.1 The Core Invariant: Cloud is a Bridge, Laptop is Permanent Truth
The previous Stage 6.2 draft evolved into an overcomplicated consensus-style protocol featuring server-side leases, epoch fencing tokens, two-phase commits with complex rollbacks, session tombstones, four-tier evidence models, and recovery envelopes. This complexity arose from treating the cloud and desktop as peer distributed databases negotiating distributed transaction locks.

Following explicit owner architectural guidance, the architecture is radically simplified around a foundational invariant:

> **The cloud is a temporary, transient capture bridge. The laptop's local SQLite database is the permanent source of truth and library storage.**

The cloud database exists solely to hold captures durably while the laptop is offline, deliver them reliably to the laptop when online, and discard them safely after confirmed local durability. The cloud never acts as a permanent library, does not track permanent user notes, and does not perform distributed consensus.

### 1.2 Core Architectural Highlights
1. **Generic Capture Schema:** Replaces Telegram-specific tables with a generic capture model (`seq`, `source`, `external_id`, `payload`, `received_at`, `confirmed_at`). Telegram is merely the first ingress adapter; future mobile or CLI capture sources utilize the identical ingestion model.
2. **Monotonic Sequence Pagination:** Captures are ordered by an autoincrementing integer `seq`. Pull operations simply request captures `WHERE seq > :after ORDER BY seq ASC LIMIT :limit`.
3. **Single Consumer Watermark:** The cloud tracks a single record for the desktop (`consumer_id`, `durable_upto`, `confirmed_at`). Multi-device consensus is explicitly excluded.
4. **Local Commit Precedes Confirmation:** The laptop commits a pulled page into local SQLite with full transaction durability before advancing its local watermark and sending confirmation. If confirmation or network fails, the laptop simply retries from its local committed sequence.
5. **Durable Sequence High-Water Mark & Pruning Resilience:** The cloud maintains a durable sequence high-water mark (`bridge_metadata.last_issued_seq`) that advances atomically with capture insertion and is **never deleted by capture or deduplication cleanup**. Confirmation validates `confirmed_seq <= last_issued_seq`, guaranteeing that repeated confirmations are never rejected even after all historical capture rows have been pruned.
6. **Monotonic Cloud Confirmation & Clean 7-Day Retention:** Cloud confirmation uses `MAX(durable_upto, :confirmed_seq)` to eliminate race conditions. Confirmed captures are retained for a 7-day safety window before automated pruning. Pending captures are **never** pruned due to age.
7. **Bounded Deduplication Log:** An auxiliary `source_dedup_log` table with a 30-day TTL guarantees that late duplicate webhook retries are rejected even after the original capture has been pruned from the primary table.
8. **OS-Level Cross-Process Synchronization:** Synchronization on the desktop is guarded by an OS-level file lock (`flock`), providing genuine cross-process serialization across all entry points with zero server-side lease overhead.

---

## 2. Architecture Simplification & Component Retirement Review

In accordance with the simplification directive, every mechanism from the previous design was audited to determine whether it can be safely removed or must be retained.

### 2.1 Retired Components & Justification

| Component from Previous Design | Retirement Verdict | Technical Justification & How the Failure Mode is Covered |
|---|---|---|
| **Server-Side Commit Log (`client_sync_commit_log`)** | **REMOVED** | *Purpose in old design:* Proved that an ACK had previously succeeded after page tables were pruned, supporting a complex 4-tier `410 Gone` protocol.<br>*New design coverage:* With monotonic `seq` watermarks, the laptop only requests `WHERE seq > :last_local_durable_seq`. An already-saved sequence is never requested again, and confirmation is an idempotent `MAX()` update. No commit proof table is required. |
| **Delivery-History Tables (`client_sync_deliveries`, `client_sync_pages`)** | **REMOVED** | *Purpose in old design:* Tracked ephemeral server-side pages, delivery timestamps, and page digests across crashes.<br>*New design coverage:* The cloud does not need to remember what page was previously generated. A pull is a stateless, pure read query. Local deduplication on `(source, external_id)` guarantees duplicate deliveries are harmless. |
| **Pruning Watermark (`max_pruned_commit_cursor`)** | **REMOVED** | *Purpose in old design:* Distinguished between uncommitted pages and committed-then-pruned pages in Tier 3/4 recovery.<br>*New design coverage:* Pending captures are never pruned. Confirmed captures are kept for 7 days post-confirmation. The client watermark advances monotonically. There is no ambiguous "committed or not" state. |
| **Recovery Authorization Envelope (`recovery_authorization_envelope`)** | **REMOVED** | *Purpose in old design:* Authorized a special local recovery mode when a replayed ACK was rejected with `409 stale_session_epoch`.<br>*New design coverage:* The server never issues `409` because there are no sessions or epochs. If the laptop crashes after committing locally but before confirming to the cloud, on restart it simply sends `confirm(last_local_durable_seq)`. No recovery mode or envelope is needed. |
| **Recovery Transactions (`local_commit_phase1_recovery`)** | **REMOVED** | *Purpose in old design:* Bypassed normal contiguous cursor checks on redelivered pages.<br>*New design coverage:* Local commit uses standard `ON CONFLICT(source, external_id) DO NOTHING` and updates `last_local_durable_seq = MAX(last_local_durable_seq, page_max_seq)`. A single standard transaction handles initial pulls and redeliveries identically. |
| **Server-Side Leases (`lease_owner_id`, `lease_token`, `lease_expires_at`, `423 Locked`)** | **REMOVED** | *Purpose in old design:* Serialized concurrent pull operations across processes and isolates.<br>*New design coverage:* For a single-user desktop, pull is a side-effect-free read. Multiple reads do not mutate state. Simultaneous local sync operations are prevented at the desktop via an OS-level file lock (`flock`). Confirmation uses monotonic `MAX()`, making interleaved or repeated confirmations completely safe. |
| **Epoch Fencing (`session_epoch`, `current_epoch`, `409 stale_session_epoch`)** | **REMOVED** | *Purpose in old design:* Prevented delayed ACK requests from modifying cursors.<br>*New design coverage:* In the simplified design, confirmation only moves the watermark forward via `durable_upto = MAX(durable_upto, :confirmed_seq)`. An old confirmation arriving late is a harmless no-op. Epoch tracking is entirely redundant. |
| **Session Identifiers & Tombstones (`client_sync_sessions`, UUIDv7 keys, tombstones)** | **REMOVED** | *Purpose in old design:* Tracked session lifecycle and prevented zombie session resurrection.<br>*New design coverage:* Replaced by a single clean consumer record (`consumer_id`, `durable_upto`, `confirmed_at`). Stateless requests eliminate session tracking entirely. |

### 2.2 Retained Core Components & Invariants

The following security, durability, and data integrity mechanisms **must remain strictly enforced**:

1. **Edge Webhook Secret Validation:** `X-Telegram-Bot-Api-Secret-Token` must match `env.TELEGRAM_WEBHOOK_SECRET` at the edge before parsing or DB access (`401 Unauthorized`).
2. **Numeric Owner ID Allowlist:** Inbound updates must match numeric `env.TELEGRAM_OWNER_ID` (`403 Forbidden`).
3. **Consumer Bearer Authentication:** Desktop pull and confirmation endpoints require valid Bearer token matching `env.SYNC_BEARER_TOKEN` (`401 Unauthorized`).
4. **Stable Generic Capture Identity:** Monotonically increasing `seq` coupled with immutable `(source, external_id)` uniqueness.
5. **Durable Cloud High-Water Mark:** A non-prunable metadata record (`bridge_metadata.last_issued_seq`) advancing atomically with capture ingestion.
6. **Local Idempotency & Triage Preservation:** Local SQLite `sync_inbox` enforces `PRIMARY KEY(source, external_id)` and executes inserts via `ON CONFLICT(source, external_id) DO NOTHING`, ensuring user-assigned review status (`pending_review`, `approved`, `rejected`), tags, and notes are never overwritten.
7. **Strict Local Transaction Durability:** Local commits use SQLite WAL mode with `PRAGMA synchronous = FULL` (or `NORMAL`). The local watermark advances **only** upon successful local transaction `COMMIT`.
8. **OS-Level Desktop Cross-Process Sync Lock:** An OS-level advisory file lock (`flock` on `$APP_DATA/sync.lock`) prevents separate desktop application processes or concurrent background tasks from synchronizing simultaneously.
9. **Late-Duplicate Ingress Deduplication:** An explicit `source_dedup_log` table preserves deduplication memory for 30 days, solving the issue of duplicate webhooks arriving after capture cleanup.

---

## 3. Cloud D1 Database Architecture

The Cloudflare D1 database schema is structured into **4 lean, purpose-specific tables**:

```
Cloudflare D1: personal-hub-db
├── captures            (Generic capture storage & sequence generator)
├── consumer_watermarks (Single-laptop durable progress tracker)
├── source_dedup_log    (30-day deduplication memory for late duplicate protection)
└── bridge_metadata     (Durable sequence high-water mark; survives capture pruning)
```

### 3.1 D1 Migration: `0001_simplified_watermark_schema.sql`

```sql
-- Cloudflare D1 Migration: 0001_simplified_watermark_schema.sql
-- Enables strict SQLite behavior
PRAGMA foreign_keys = ON;

-- Table 1: Generic Capture Buffer
-- The temporary bridge holding unconfirmed and recently-confirmed captures.
CREATE TABLE IF NOT EXISTS captures (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL CHECK(source IN ('telegram', 'mobile', 'web', 'cli')),
    external_id TEXT NOT NULL,
    payload TEXT NOT NULL,                     -- JSON payload containing capture content and metadata
    received_at INTEGER NOT NULL,              -- Unix timestamp (seconds) of cloud ingestion
    confirmed_at INTEGER                       -- Unix timestamp (seconds) when consumer confirmed durability; NULL if pending
);

-- Deduplication index during active retention
CREATE UNIQUE INDEX IF NOT EXISTS idx_captures_source_external
ON captures(source, external_id);

-- Sequence scan index for pull operations
CREATE INDEX IF NOT EXISTS idx_captures_seq
ON captures(seq);

-- Retention cleanup index
CREATE INDEX IF NOT EXISTS idx_captures_confirmed_cleanup
ON captures(confirmed_at)
WHERE confirmed_at IS NOT NULL;


-- Table 2: Consumer State (Single Laptop)
-- Records the highest sequence durably persisted by the consumer.
CREATE TABLE IF NOT EXISTS consumer_watermarks (
    consumer_id TEXT PRIMARY KEY NOT NULL,     -- Default: 'laptop-main'
    durable_upto INTEGER NOT NULL DEFAULT 0,   -- Highest seq confirmed durable by consumer
    confirmed_at INTEGER NOT NULL DEFAULT 0    -- Unix timestamp of last confirmation
);


-- Table 3: Late Duplicate Deduplication Log
-- Retains source event IDs for 30 days to catch late webhook retries after captures are pruned.
CREATE TABLE IF NOT EXISTS source_dedup_log (
    source TEXT NOT NULL,
    external_id TEXT NOT NULL,
    first_seen_at INTEGER NOT NULL,            -- Unix timestamp of first ingestion
    expires_at INTEGER NOT NULL,               -- first_seen_at + 30 days (2,592,000 s)
    PRIMARY KEY (source, external_id)
);

-- Index for pruning expired deduplication entries
CREATE INDEX IF NOT EXISTS idx_source_dedup_expires
ON source_dedup_log(expires_at);


-- Table 4: Durable Bridge Metadata & Sequence High-Water Mark
-- Survives capture pruning; tracks the highest seq ever assigned to any capture.
CREATE TABLE IF NOT EXISTS bridge_metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0
);

-- Seed initial sequence high-water mark
INSERT INTO bridge_metadata (key, value, updated_at)
VALUES ('last_issued_seq', 0, 0)
ON CONFLICT(key) DO NOTHING;

-- Trigger: Atomically advance last_issued_seq whenever a new capture is inserted
CREATE TRIGGER IF NOT EXISTS trg_captures_advance_head_seq
AFTER INSERT ON captures
FOR EACH ROW
BEGIN
    INSERT INTO bridge_metadata (key, value, updated_at)
    VALUES ('last_issued_seq', NEW.seq, CAST(strftime('%s','now') AS INTEGER))
    ON CONFLICT(key) DO UPDATE SET
        value = MAX(bridge_metadata.value, NEW.seq),
        updated_at = excluded.updated_at;
END;
```

---

## 4. Ingestion Pipeline & Source-Specific Deduplication Guarantees

### 4.1 Ingress Architecture
The ingestion layer translates incoming external events into generic capture entities and commits them idempotently to D1.

```
[Telegram Webhook] ──> [Worker Edge Auth] ──> [Payload Normalizer] ──> [D1 Batch Insert]
                                                                        ├── source_dedup_log
                                                                        └── captures
                                                                             │ (AFTER INSERT Trigger)
                                                                             ▼
                                                                        bridge_metadata (last_issued_seq)
```

### 4.2 Ingestion Atomicity & High-Water Mark Consistency
1. **Header Secret & Owner Validation:**
   - Worker checks `X-Telegram-Bot-Api-Secret-Token === env.TELEGRAM_WEBHOOK_SECRET` (`401 Unauthorized` on mismatch).
   - Validates `String(from.id) === env.TELEGRAM_OWNER_ID` (`403 Forbidden` on mismatch).
2. **Payload Normalization:**
   - Extracts external ID: `external_id = String(update.update_id)`.
   - Normalizes text, command, URLs, and metadata into JSON `payload`.
3. **Idempotent Ingestion Batch:**
   The Worker executes an atomic check-and-insert in D1:
   ```typescript
   // Step A: Check if already seen in source_dedup_log (covers both active and pruned captures)
   const existing = await env.DB.prepare(
     "SELECT 1 FROM source_dedup_log WHERE source = 'telegram' AND external_id = ?"
   ).bind(externalId).first();

   if (existing) {
     return new Response(JSON.stringify({ status: "already_received", external_id: externalId }), {
       status: 200,
       headers: { "Content-Type": "application/json" }
     });
   }

   const now = Math.floor(Date.now() / 1000);
   const expiresAt = now + (30 * 86400); // 30-day TTL

   // Step B: Atomically record deduplication entry and capture row
   await env.DB.batch([
     env.DB.prepare(
       "INSERT INTO source_dedup_log (source, external_id, first_seen_at, expires_at) VALUES ('telegram', ?, ?, ?)"
     ).bind(externalId, now, expiresAt),
     env.DB.prepare(
       "INSERT INTO captures (source, external_id, payload, received_at) VALUES ('telegram', ?, ?, ?)"
     ).bind(externalId, JSON.stringify(payload), now)
   ]);

   return new Response(JSON.stringify({ status: "captured", external_id: externalId }), {
     status: 200,
     headers: { "Content-Type": "application/json" }
   });
   ```
4. **Atomicity and High-Water Consistency:**
   - When the `INSERT INTO captures` executes, SQLite generates `NEW.seq` (`AUTOINCREMENT`).
   - Trigger `trg_captures_advance_head_seq` fires **inside the exact same SQLite transaction**, updating `bridge_metadata.last_issued_seq = MAX(value, NEW.seq)`.
   - If the batch or insertion fails or rolls back, the high-water update rolls back identically.
   - Concurrent ingest requests serialize on D1 writes: each row receives a distinct sequence, and `bridge_metadata.last_issued_seq` advances monotonically.
   - **Retention Immunity:** Cleanup queries prune `captures` and `source_dedup_log`, but **never touch `bridge_metadata`**. The high-water mark survives indefinite capture deletions.
5. **Durable Persistence Guarantee:**
   The Worker returns `200 OK` to Telegram **only after** `env.DB.batch` resolves successfully. If D1 throws or returns an error, the Worker returns `503 Service Unavailable`, prompting Telegram to retry delivery.

### 4.3 Source-Specific Deduplication Guarantees & Lifecycle

The architecture explicitly differentiates between **finite cloud bridge deduplication** and **permanent local desktop deduplication**:

#### 1. Why 30 Days Is Sufficient for Telegram's Retry Behavior
- Telegram's official Bot API server architecture enforces an absolute **24-hour update retention ceiling**. If an update cannot be delivered via webhook within 24 hours, Telegram drops it permanently from bot delivery queues.
- In practice, Telegram retries webhook deliveries with exponential backoff across a finite attempt budget that exhausts within hours.
- A **30-day TTL** in `source_dedup_log` exceeds Telegram's 24-hour retention ceiling by **30x** (providing a 29-day safety buffer). Any conceivable automated webhook retry or replayed update will hit `source_dedup_log` and be rejected idempotently.

#### 2. Future Mobile Application Retry Policy
- A future mobile capture client operates as an offline-first client. Captures created on mobile are assigned a client-generated UUIDv4 as `external_id` and saved in a local SQLite outbox.
- When network connectivity is present, the mobile client uploads pending captures via `POST /api/v1/captures` with bounded exponential backoff (e.g. retrying for up to 72 hours with randomized jitter).
- If the mobile device remains offline for longer (e.g. 14 days), pending captures remain safely stored in the mobile local outbox. When reconnected, the mobile client pushes the capture.
- The 30-day TTL in `source_dedup_log` on the cloud bridge fully covers mobile retry envelopes.

#### 3. Behavior When an Event Is Resubmitted After Deduplication Log Expiry (>30 Days)
- Because `source_dedup_log` has a finite 30-day TTL, the cloud bridge **does not claim indefinite cloud-side deduplication**. If an external event is resubmitted after 30 days (e.g. manual curl replay or external system replay after original row and dedup row are pruned):
  1. The cloud bridge will not recognize the `external_id` and will insert it into `captures`, generating a new `seq`.
  2. The desktop client downloads the capture on its next pull.
  3. **End-to-end deduplication is permanently guaranteed on the laptop:** The local SQLite `sync_inbox` table permanently enforces `PRIMARY KEY (source, external_id)` and executes:
     ```sql
     INSERT INTO sync_inbox (source, external_id, payload, review_status, seq, created_at)
     VALUES (?, ?, ?, 'pending_review', ?, datetime('now'))
     ON CONFLICT(source, external_id) DO NOTHING;
     ```
  4. The laptop silently ignores the duplicate payload, preserves existing owner review decisions, tags, and notes without mutation, advances `last_local_durable_seq` past the redundant sequence, and confirms it to the cloud.
- **Architectural Conclusion:** The cloud's finite 30-day deduplication prevents redundant cloud sequences and unnecessary bandwidth during active retries, while the laptop guarantees permanent, indefinite deduplication. Cloud capture history is never made permanent.

#### 4. Unified Source Deduplication Retention
- Rather than maintaining fragmented per-source retention policies, a **unified 30-day TTL** across all sources (`telegram`, `mobile`, `web`, `cli`) is adopted.
- At typical personal capture rates (<100 captures/day), 30 days of deduplication records consumes less than 150 KB of D1 storage, well within the ₹0/month 500 MB quota.

---

## 5. Synchronization Protocol: Pull & Confirmation

The interaction between the desktop client and cloud bridge consists of two simple, decoupled operations: **Pull** and **Confirm**.

```
Laptop Desktop Client                                Cloud Bridge (Worker + D1)
        │                                                         │
        │ 1. GET /api/v1/sync/pull?after=100&limit=50             │
        ├────────────────────────────────────────────────────────>│
        │                                                         │ Query captures (seq > 100)
        │ 2. Return captures [seq 101..150], server_head_seq=150  │ Read bridge_metadata.last_issued_seq
        │<────────────────────────────────────────────────────────┤
        │                                                         │
┌───────┴────────────────────────┐                                │
│ Local SQLite Transaction       │                                │
│ - Insert captures (ON CONFLICT)│                                │
│ - Advance last_local_durable   │                                │
│ - COMMIT;                      │                                │
└───────┬────────────────────────┘                                │
        │                                                         │
        │ 3. POST /api/v1/sync/confirm { consumer_id, seq: 150 }  │
        ├────────────────────────────────────────────────────────>│
        │                                                         │ D1 Batch:
        │                                                         │ - Validate seq <= last_issued_seq
        │                                                         │ - UPDATE consumer_watermarks
        │ 4. 200 OK { durable_upto: 150 }                         │ - UPDATE captures (confirmed_at)
        │<────────────────────────────────────────────────────────┤ - Prune confirmed > 7 days
```

### 5.1 Pull Operation (`GET /api/v1/sync/pull`)

- **Route:** `GET /api/v1/sync/pull`
- **Authentication:** `Authorization: Bearer <env.SYNC_BEARER_TOKEN>`, `X-Consumer-Id: laptop-main`
- **Query Parameters:**
  - `after`: Integer sequence watermark. Returns captures with `seq > after`. Defaults to `0`.
  - `limit`: Integer page size. Clamped between `1` and `100`. Defaults to `50`.
- **Server-Side Execution (Stateless Read):**
  ```typescript
  const after = Math.max(0, parseInt(url.searchParams.get("after") || "0", 10));
  const limit = Math.min(100, Math.max(1, parseInt(url.searchParams.get("limit") || "50", 10)));

  const { results: captures } = await env.DB.prepare(
    "SELECT seq, source, external_id, payload, received_at FROM captures WHERE seq > ? ORDER BY seq ASC LIMIT ?"
  ).bind(after, limit).all();

  // Read durable high-water mark from bridge_metadata (O(1) PK lookup, survives capture pruning)
  const headRow = await env.DB.prepare(
    "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq'"
  ).first();

  const headSeq = headRow ? (headRow.head_seq as number) : 0;
  const hasMore = captures.length === limit && captures[captures.length - 1].seq < headSeq;

  return new Response(JSON.stringify({
    captures,
    after,
    limit,
    server_head_seq: headSeq,
    has_more: hasMore
  }), {
    status: 200,
    headers: { "Content-Type": "application/json" }
  });
  ```
- **Invariants:**
  - Pull is a pure, side-effect-free read.
  - Pull **never** modifies `consumer_watermarks` or marks captures confirmed.
  - Repeated pulls with the same `after` parameter return identical records.

### 5.2 Desktop Local Transaction & Durability Architecture

The desktop application runs on Arch Linux + KDE Plasma. Local database operations occur in `src-tauri` using Rust and SQLite.

#### 5.2.1 OS-Level Cross-Process Synchronization Protection (`flock`)
The current repository codebase (`src-tauri/Cargo.toml`) does not incorporate a single-instance plugin. Therefore, an in-process mutex (`tokio::sync::Mutex`) alone is insufficient to prevent concurrent synchronization if the binary is invoked from multiple desktop windows, CLI tools, or external scripts.

To guarantee genuine cross-process serialization across all sync entry points without server-side leases:
- **Lock Target:** A dedicated OS lock file at `$APP_DATA_DIR/sync.lock` (e.g. `~/.local/share/com.personaldesktophub.app/sync.lock`).
- **Mechanism:** Advisory OS file locking via `flock(fd, LOCK_EX | LOCK_NB)` (implemented via the `fs4` or `fd_lock` crate).
- **Lock Acquisition:**
  ```rust
  // In src-tauri/src/sync/lock.rs
  use std::fs::{File, OpenOptions};
  use fs4::FileExt;

  pub struct ProcessSyncLock {
      _file: File,
  }

  impl ProcessSyncLock {
      pub fn try_acquire(lock_path: &std::path::Path) -> Result<Option<Self>, std::io::Error> {
          let file = OpenOptions::new()
              .read(true)
              .write(true)
              .create(true)
              .open(lock_path)?;

          match file.try_lock_exclusive() {
              Ok(()) => Ok(Some(Self { _file: file })),
              Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                  // Another OS process holds the lock; safely yield
                  Ok(None)
              }
              Err(err) => Err(err),
          }
      }
  }
  ```
- **Lock Release:** The lock is dropped when `ProcessSyncLock` falls out of scope upon sync completion, closing the file descriptor and releasing the lock via the kernel (`flock(fd, LOCK_UN)`).
- **Process Crash Behavior:**
  - OS-level file locks (`flock`) are bound to the file table entry in the Linux kernel.
  - If a desktop process segfaults, receives `SIGKILL`, or experiences sudden power loss, the Linux kernel **automatically closes all open file descriptors and releases the lock immediately**.
  - No stale lockfile state, orphaned PID files, or deadlocks can occur on restart.
  - No server-side lease coordination is required.

#### 5.2.2 Local SQLite Database Configuration
The local database (`personal-desktop-hub.db`) is configured for maximum data safety:
```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = FULL;
PRAGMA foreign_keys = ON;
```

#### 5.2.3 Local Schema Definition
```sql
-- Local Desktop Ingress Inbox (Raw Staged Captures)
CREATE TABLE IF NOT EXISTS sync_inbox (
    source TEXT NOT NULL,
    external_id TEXT NOT NULL,
    payload TEXT NOT NULL,
    review_status TEXT NOT NULL DEFAULT 'pending_review' CHECK(review_status IN ('pending_review', 'approved', 'rejected')),
    user_notes TEXT,
    user_tags TEXT,
    seq INTEGER,                               -- Captured sequence from cloud bridge
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (source, external_id)
);

-- Local Engine State
CREATE TABLE IF NOT EXISTS sync_state (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

#### 5.2.4 Atomic Local Commit Transaction
When the desktop receives a page of captures `[c_1, ..., c_n]` from the pull endpoint:
```rust
// Inside src-tauri/src/sync/pull.rs
let Some(_lock) = ProcessSyncLock::try_acquire(&lock_path)? else {
    log::info!("Sync already running in another process; skipping cycle.");
    return Ok(());
};

let mut tx = db.begin_immediate().await?;

let mut page_max_seq = last_local_durable_seq;

for capture in &page.captures {
    // 1. Insert capture idempotently, preserving existing human review & notes
    sqlx::query!(
        r#"
        INSERT INTO sync_inbox (source, external_id, payload, review_status, seq, created_at)
        VALUES (?, ?, ?, 'pending_review', ?, datetime('now'))
        ON CONFLICT(source, external_id) DO NOTHING;
        "#,
        capture.source,
        capture.external_id,
        capture.payload,
        capture.seq
    )
    .execute(&mut *tx)
    .await?;

    if capture.seq > page_max_seq {
        page_max_seq = capture.seq;
    }
}

// 2. Advance local durable watermark ONLY after all page rows are inserted
sqlx::query!(
    r#"
    INSERT INTO sync_state (key, value, updated_at)
    VALUES ('last_local_durable_seq', CAST(? AS TEXT), datetime('now'))
    ON CONFLICT(key) DO UPDATE SET
        value = CAST(MAX(CAST(sync_state.value AS INTEGER), CAST(excluded.value AS INTEGER)) AS TEXT),
        updated_at = excluded.updated_at;
    "#,
    page_max_seq
)
    .execute(&mut *tx)
    .await?;

// 3. Commit local transaction durably
tx.commit().await?;

// At this point, local durability is guaranteed. Even a complete power outage or crash
// preserves the data and local watermark.
```

- **Transaction Failure Handling:** If a disk-full error (`SQLITE_FULL`), database lock error, or crash occurs at any point before `tx.commit()`, SQLite rolls back the entire transaction. `sync_inbox` receives 0 partial rows and `last_local_durable_seq` remains untouched.

### 5.3 Confirmation & Cleanup Operation (`POST /api/v1/sync/confirm`)

Once the local transaction has committed, the desktop issues a confirmation request.

- **Route:** `POST /api/v1/sync/confirm`
- **Authentication:** `Authorization: Bearer <env.SYNC_BEARER_TOKEN>`
- **Request Body:**
  ```json
  {
    "consumer_id": "laptop-main",
    "confirmed_seq": 150
  }
  ```

#### 5.3.1 Confirmation Validation Against Durable High-Water Mark & Trust Boundary
The confirmation endpoint validates input against the durable sequence high-water mark, guaranteeing that capture pruning never breaks confirmation retries:
1. **Desktop Sends Only Committed Watermark:** The desktop sends **strictly** its locally committed `last_local_durable_seq`.
2. **Rejection of Invalid Future Sequences via Durable High-Water Mark:**
   - Rather than inspecting the prunable `captures` table (where `MAX(seq)` drops or becomes 0 after 7-day retention cleanup), the cloud queries the non-prunable metadata table:
     ```sql
     SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq';
     ```
   - If `confirmed_seq > head_seq`: The Worker immediately returns `400 Bad Request` (`error: "future_sequence_rejected"`). The desktop cannot accidentally confirm a sequence that has never been issued.
   - If `confirmed_seq <= head_seq`: Validation succeeds, **even if all capture rows up to `confirmed_seq` have already been pruned from `captures`**.
3. **Monotonic Non-Regressing Watermark:**
   - The cloud executes `MAX(consumer_watermarks.durable_upto, excluded.durable_upto)`.
   - The cloud watermark can never move backwards, even if an old, delayed confirmation arrives out of order.
4. **Distinction from Cryptographic Proofs:**
   - The authenticated desktop (Bearer token) is a trusted personal component.
   - Confirmation validation protects against **accidental client bugs, network races, or clock skew**, rather than adversarial attacks by an untrusted consumer.
   - No server-side cryptographic receipts, commit logs, or HMAC challenge-response schemes are required.
5. **Server Execution (Atomic D1 Batch):**
   ```typescript
   const { consumer_id, confirmed_seq } = await request.json();

   if (!consumer_id || typeof confirmed_seq !== "number" || confirmed_seq < 0) {
     return new Response(JSON.stringify({ error: "invalid_confirm_payload" }), { status: 400 });
   }

   // 1. Guard against invalid future sequence using non-prunable high-water mark
   const headRow = await env.DB.prepare(
     "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq'"
   ).first();
   const headSeq = headRow ? (headRow.head_seq as number) : 0;

   if (confirmed_seq > headSeq) {
     return new Response(JSON.stringify({
       error: "future_sequence_rejected",
       message: `confirmed_seq ${confirmed_seq} exceeds durable sequence high-water mark ${headSeq}`
     }), { status: 400 });
   }

   const now = Math.floor(Date.now() / 1000);
   const sevenDaysAgo = now - (7 * 86400);

   // 2. Atomic confirmation and retention cleanup batch
   await env.DB.batch([
     // Advance consumer watermark monotonically
     env.DB.prepare(`
       INSERT INTO consumer_watermarks (consumer_id, durable_upto, confirmed_at)
       VALUES (?, ?, ?)
       ON CONFLICT(consumer_id) DO UPDATE SET
         durable_upto = MAX(consumer_watermarks.durable_upto, excluded.durable_upto),
         confirmed_at = excluded.confirmed_at
     `).bind(consumer_id, confirmed_seq, now),

     // Stamp confirmed_at on all captures up to confirmed_seq
     env.DB.prepare(`
       UPDATE captures
          SET confirmed_at = ?
        WHERE seq <= ? AND confirmed_at IS NULL
     `).bind(now, confirmed_seq),

     // Prune confirmed captures older than 7 days (does NOT touch bridge_metadata)
     env.DB.prepare(`
       DELETE FROM captures
        WHERE confirmed_at IS NOT NULL AND confirmed_at <= ?
     `).bind(sevenDaysAgo),

     // Prune expired deduplication log entries older than 30 days
     env.DB.prepare(`
       DELETE FROM source_dedup_log
        WHERE expires_at <= ?
     `).bind(now)
   ]);

   return new Response(JSON.stringify({
     consumer_id,
     confirmed_seq,
     confirmed_at: now,
     status: "confirmed"
   }), {
     status: 200,
     headers: { "Content-Type": "application/json" }
   });
   ```

#### 5.3.2 Decoupled Confirmation Failure Resilience
The laptop **never relies on the confirmation HTTP response as proof that local data was saved**.
- Local SQLite commit is the sole authoritative proof of persistence.
- If the confirmation request times out, drops connection, or returns `500`:
  1. The laptop ignores the network failure.
  2. The local database remains fully committed and operational.
  3. On the next scheduled sync interval (e.g. 15 minutes later) or next pull, the laptop transmits `confirm(confirmed_seq = last_local_durable_seq)`.
  4. The cloud's `MAX(durable_upto, excluded.durable_upto)` and the durable `bridge_metadata.last_issued_seq` ensure repeated confirmations are completely idempotent and never falsely rejected.

---

## 6. Retention Policy, Data Sovereignty & Local Backup Restoration

### 6.1 Retention Invariants
1. **Pending Captures Are Never Auto-Deleted:** Captures with `confirmed_at IS NULL` are **never deleted because of age**. If the laptop is turned off or offline for two weeks, all captures remain buffered safely in D1.
2. **7-Day Post-Confirmation Safety Window:** Successfully synced captures are retained for **exactly 7 days after confirmation**. During this 7-day window:
   - The captures remain available for audit or diagnostic inspection.
   - If a laptop restore from backup occurs within 7 days, captures can be re-queried if needed.
   - After 7 days, captures are automatically deleted from D1 during confirmation batches.
3. **Durable High-Water Mark Survival:** `bridge_metadata.last_issued_seq` is **never pruned** by retention cleanup queries, ensuring historical sequence validation remains accurate indefinitely.
4. **30-Day Ingress Deduplication Retention:** `source_dedup_log` preserves `(source, external_id)` records for **30 days**. This exceeds Telegram's 24-hour update delivery ceiling by 29 days, completely eliminating the possibility of late webhook duplicates creating ghost records.
5. **Laptop Permanent Sovereignty:** The laptop SQLite database is the permanent archive.
   - Captures staged in `sync_inbox` undergo review in the desktop UI.
   - Approved items become permanent library entries.
   - Markdown exports, attachments, and full-text search exist exclusively on the laptop.
   - The cloud database remains under 10 MB, well within the ₹0/month Cloudflare Free limit (500 MB).

### 6.2 Local Backup Restoration & Data Recovery Boundaries

The interaction between local database backups and cloud bridge retention is governed by strict boundaries:

#### 1. Scenario: Restoring an Older Local Database Backup
Consider the following concrete sequence:
1. Laptop synchronizes captures `seq = 1..150`.
2. Cloud confirms `durable_upto = 150`.
3. Confirmed captures `seq = 1..130` age past 7 days and are cleaned up from D1. Captures `131..150` remain in D1.
4. Laptop disk suffers hardware failure or database corruption.
5. User restores a local SQLite backup from 14 days ago where `last_local_durable_seq = 100`.

#### 2. System Behavior & Non-Recoverability of Pruned Bridge Data
- Upon startup, the restored desktop sync engine inspects its local watermark (`last_local_durable_seq = 100`).
- The desktop requests `GET /api/v1/sync/pull?after=100`.
- The cloud bridge queries `WHERE seq > 100`. Because captures `101..130` were confirmed and pruned after 7 days, the cloud returns captures currently remaining in the table (`seq = 131..150`).
- **Captures 101..130 cannot be recovered from the cloud.**

#### 3. Responsibility Demarcation & No Indefinite Cloud Retention
- **The cloud bridge is not a backup service.** It is an ephemeral 7-day ingress bridge.
- The cloud retention window **must not be extended indefinitely** to compensate for stale local backups, as that would convert the cloud into an unbounded personal data store, violating the ₹0/month budget, privacy invariants, and data-sovereignty principles.
- The sole responsibility for long-term data durability lies with the desktop application's local backup strategy.

#### 4. Recommended Local Backup Strategy & Restoration Warning
1. **Automated Local Backups:** The desktop application should provide automated, scheduled SQLite backup snapshots (`sqlite3_backup` API) to a local directory, external drive, or user-managed backup tool (e.g. Borg, Restic, or Git repository).
2. **Backup Freshness Detection & UI Warning:**
   - During database restoration, the desktop sync engine inspects the restored `sync_state.updated_at` timestamp.
   - If the restored backup is **older than 7 days**, the desktop displays an explicit owner notification:
     > **Warning: Restored Backup is Older than 7 Days**  
     > The restored database was last synced more than 7 days ago. Any captures confirmed and subsequently cleaned up from the temporary cloud bridge cannot be recovered from the cloud. The desktop sync engine will resume pulling captures currently available on the bridge.
   - The user acknowledges the warning before synchronization resumes.

---

## 7. Comprehensive Failure-Case Analysis

Every failure mode required by the architectural audit is analyzed below with its concrete recovery mechanism:

### 1. Laptop Offline for Several Days
- **Condition:** Desktop is powered off for 10 days. Webhooks continue arriving in Cloudflare D1.
- **System Behavior:**
  - Captures accumulate in D1 with `confirmed_at IS NULL`.
  - Retention cleanup queries (`WHERE confirmed_at IS NOT NULL AND confirmed_at <= ...`) completely ignore pending captures.
  - Zero captures are deleted or dropped.
- **Recovery:** When the laptop reconnects, it issues `GET /api/v1/sync/pull?after=N`. It receives captures across multiple pages (e.g., 50 at a time), commits them locally, and confirms up to the latest sequence.

### 2. Telegram Retries the Same Update
- **Condition:** Cloudflare D1 experiences transient latency; Telegram does not receive `200 OK` within 5 seconds and resends the webhook with the same `update_id`.
- **System Behavior:**
  - Case A (First request still in-flight or failed): Second request attempts batch insert. `UNIQUE(source, external_id)` in `captures` or `PRIMARY KEY` in `source_dedup_log` blocks duplicate creation.
  - Case B (First request succeeded): Second request checks `source_dedup_log`, finds `update_id`, and immediately returns `200 OK` with `{ status: "already_received" }`.
- **Result:** Exactly one capture record is created. Zero duplicates.

### 3. Laptop Downloads Page and Crashes Before SQLite Commit
- **Condition:** Laptop pulls captures 101..150. OS freezes or application crashes while executing `INSERT INTO sync_inbox`.
- **System Behavior:**
  - The SQLite transaction is rolled back by WAL recovery on next startup.
  - `last_local_durable_seq` in `sync_state` remains at 100.
  - Cloud watermark remains at 100 (confirmation was never sent).
- **Recovery:** Upon restart, the desktop sync engine pulls `GET /api/v1/sync/pull?after=100`. The server re-delivers captures 101..150. The laptop commits the entire page and advances its watermark.

### 4. Laptop Commits Locally But Crashes Before Cloud Confirmation
- **Condition:** Laptop commits captures 101..150 into local SQLite, updating `last_local_durable_seq = 150`. Application crashes before HTTP `POST /api/v1/sync/confirm` is sent.
- **System Behavior:**
  - Local database is fully durable (`last_local_durable_seq = 150`).
  - Cloud `consumer_watermarks.durable_upto` remains at 100. Captures 101..150 remain in D1.
- **Recovery:** On restart, the laptop sync loop executes:
  1. Compares `last_local_durable_seq` (150) with known cloud confirmation.
  2. Emits `POST /api/v1/sync/confirm { consumer_id: "laptop-main", confirmed_seq: 150 }`.
  3. Cloud advances watermark to 150. Sync resumes with zero data loss and zero re-insertion.

### 5. Cloud Confirmation Succeeds But HTTP Response Is Lost
- **Condition:** Cloud processes `POST /api/v1/sync/confirm`, sets `durable_upto = 150`, but the TCP connection drops before the HTTP 200 reaches the laptop.
- **System Behavior:**
  - The laptop marks the confirmation attempt as timed out.
  - Because local data was already committed in the preceding step, the laptop treats the timeout as a non-fatal network error.
- **Recovery:** On the next sync cycle, the laptop sends `confirm(150)`. The cloud inspects `bridge_metadata.last_issued_seq` ($\ge 150$), executes `MAX(150, 150) = 150`, and returns `200 OK`. Even if captures 1..150 were later pruned, `last_issued_seq` ensures the retry succeeds.

### 6. An Old Confirmation Arrives After a Newer Confirmation
- **Condition:** Due to asymmetric network routing or isolate delays, a delayed confirmation request with `confirmed_seq = 100` arrives *after* a confirmation with `confirmed_seq = 150` has already been processed.
- **System Behavior:**
  - The cloud executes:
    ```sql
    UPDATE consumer_watermarks
       SET durable_upto = MAX(consumer_watermarks.durable_upto, 100)
     WHERE consumer_id = 'laptop-main';
    ```
  - Since `durable_upto` is already 150, `MAX(150, 100)` evaluates to `150`.
- **Result:** Watermark does not regress. The stale confirmation is safely absorbed.

### 7. Concurrent Sync Processes Start on Desktop (Cross-Process Serialization)
- **Condition:** User launches a second desktop instance or runs a CLI sync command while a background sync loop is active.
- **System Behavior:**
  - Process A acquires exclusive OS file lock on `$APP_DATA/sync.lock` via `flock(fd, LOCK_EX | LOCK_NB)`.
  - Process B attempts acquisition of `$APP_DATA/sync.lock`. `flock` returns `EWOULDBLOCK` / `EAGAIN`.
  - Process B logs `Sync already running in another process; skipping cycle.` and terminates safely without touching SQLite or network.
- **Result:** Zero concurrent sync executions. OS kernel guarantees complete mutual exclusion across all processes.

### 8. Disk Becomes Full During Local Insertion
- **Condition:** Desktop disk runs out of space while inserting captures 101..150 into local SQLite.
- **System Behavior:**
  - SQLite returns `SQLITE_FULL`.
  - The Rust error handler aborts the transaction; `tx.commit()` is never reached.
  - SQLite WAL mechanism rolls back any partial inserts.
  - `last_local_durable_seq` remains at 100.
  - The desktop raises an alert in the UI ("Local disk full. Sync paused.").
  - Cloud watermark remains at 100; captures 101..150 remain safely buffered in D1.
- **Result:** Zero corrupted records, zero partial state, zero data loss.

### 9. Cloud Receives Unusually Late Duplicate Source Event After Cleanup (>30 Days)
- **Condition:** A Telegram update (`update_id = 99999`) was ingested, synced, confirmed, retained for 7 days, and deleted from `captures`. After 31 days, its entry in `source_dedup_log` expires and is cleaned up. An external source replays `update_id = 99999`.
- **System Behavior:**
  - The cloud bridge inserts the capture into `captures` with a new `seq`.
  - On the next pull, the laptop receives the capture.
  - Local SQLite executes:
    ```sql
    INSERT INTO sync_inbox (source, external_id, payload, review_status, seq, created_at)
    VALUES ('telegram', '99999', ..., 'pending_review', ?, datetime('now'))
    ON CONFLICT(source, external_id) DO NOTHING;
    ```
  - `ON CONFLICT` triggers. The local database ignores the insert, preserving existing owner review status, notes, and tags.
  - The laptop advances its local watermark past the redundant `seq` and confirms it.
- **Result:** End-to-end permanent deduplication guaranteed on the laptop. Zero data corruption.

### 10. Cloud Database Reaches Storage Limit
- **Condition:** Laptop remains offline for months, or high-volume spam attacks the bot, pushing D1 database towards the 500 MB account quota.
- **System Behavior:**
  - The Worker implements an ingress threshold check at 450 MB (or 100,000 pending captures).
  - When capacity threshold is exceeded, webhook returns `503 Service Unavailable`.
  - Telegram retries up to its standard retry limit while protecting database integrity.
  - Legitimate pending captures in D1 are never truncated or evicted.
- **Result:** Cloud budget remains ₹0/month. No paid overage can ever occur.

### 11. Local Backup Restoration (Restoring Older Backup After Cloud Cleanup)
- **Condition:** User restores a 14-day-old local backup after cloud captures older than 7 days have already been pruned.
- **System Behavior:**
  - Restored database has `last_local_durable_seq = 100`.
  - Desktop UI detects backup age > 7 days and displays an explicit data recovery warning.
  - Desktop pulls `after=100`. Cloud returns captures currently remaining on the bridge (`seq > 130`).
  - Pruned captures (`101..130`) are not recovered from the cloud.
- **Result:** Clear boundary enforcement: cloud bridge is a transient ingress buffer; permanent retention resides exclusively in desktop backups.

---

## 8. Cloudflare D1 Integration Test Plan (Executable Specification)

The following test suite specifies concrete integration tests to be executed against an actual Cloudflare D1 preview database (using `@cloudflare/vitest-pool-workers` in local Miniflare/workerd).

> [!IMPORTANT]
> **D1 Verification Rule:** In-memory SQLite simulations (`python3 sqlite3`) do not prove Cloudflare D1 distributed behavior, `env.DB.batch` atomicity, or Worker V8 isolate concurrency. The tests below are designed for direct execution via `@cloudflare/vitest-pool-workers`.

### 8.1 Test Matrix Specification

| Test ID | Test Scenario | Execution Stimulus | Expected Assertion & Invariant Verified |
|---|---|---|---|
| **D1-01** | **Batch Atomicity & Full Rollback** | Execute `env.DB.batch` where statement 1 inserts into `captures` and statement 2 deliberately violates a constraint (e.g. invalid foreign key or duplicate key). | Entire batch rolls back; statement 1 leaves 0 persisted rows in `captures`. |
| **D1-02** | **Duplicate Ingress Idempotency** | Ingest identical Telegram `update_id` twice in rapid succession. | First call returns `status: "captured"`; second call returns `status: "already_received"`. Total rows in `captures` equals 1. |
| **D1-03** | **Repeated Confirmation Idempotency** | Issue `POST /api/v1/sync/confirm` with `confirmed_seq = 50` three consecutive times. | All return `200 OK`. `consumer_watermarks.durable_upto` equals exactly 50. Zero duplicate updates or errors. |
| **D1-04** | **Stale Confirmation Non-Regression** | Confirm sequence 100. Subsequently issue confirmation with `confirmed_seq = 80`. | `consumer_watermarks.durable_upto` remains 100 (`MAX()` guard). Watermark never regresses. |
| **D1-05** | **Invalid Future Sequence Rejection** | Ingest 5 captures (`seq 1..5`, `last_issued_seq = 5`). Issue confirmation with `confirmed_seq = 999`. | Returns `400 Bad Request` with `error: "future_sequence_rejected"`. Watermark remains unchanged. |
| **D1-06** | **`AUTOINCREMENT` Monotonicity** | Ingest 5 captures (`seq 1..5`). Ingest a 6th that fails midway. Ingest a 7th. | 7th capture receives `seq >= 7`. Sequences advance monotonically without sequence reuse. |
| **D1-07** | **Concurrent Ingestion & Confirmation** | Execute 10 parallel webhook ingestion requests simultaneously with 2 confirmation requests. | All 10 webhooks persist cleanly. Confirmation updates watermark without deadlocks or unhandled `SQLITE_BUSY`. |
| **D1-08** | **7-Day Retention Pruning** | Insert capture with `confirmed_at = now - 8 days` and capture with `confirmed_at = now - 3 days`. Run confirmation batch. | 8-day capture is deleted. 3-day capture is preserved. |
| **D1-09** | **Pending Captures Preserved** | Insert capture with `confirmed_at = NULL` and `received_at = now - 30 days`. Run cleanup batch. | Unconfirmed capture is **strictly preserved**. Age never triggers eviction of unconfirmed data. |
| **D1-10** | **Late Duplicate Ingress After Cleanup** | Insert capture, confirm it, simulate pruning of `captures` row while retaining `source_dedup_log`. Send same `update_id`. | Ingress detects entry in `source_dedup_log`, returns `already_received`, and inserts 0 rows into `captures`. |
| **D1-11** | **Laptop Crash Recovery Simulation** | Simulate laptop pulling `seq 1..50`, committing locally, but crashing before confirmation. Next pull sends `after=50`. | Cloud returns captures with `seq > 50`. Zero duplicates re-delivered. |
| **D1-12** | **Post-Pruning Repeated Confirmation & Durable High-Water Mark Validation** | Ingest captures 1..150 (`last_issued_seq = 150`). Confirm sequence 150 (`durable_upto = 150`). Delete all capture rows 1..150. Retry confirmation for sequence 150. Attempt confirmation for sequence 151. | Confirmation for sequence 150 succeeds with `200 OK` and `durable_upto = 150` because validation uses `bridge_metadata.last_issued_seq` (150) rather than prunable `captures`. Confirmation for sequence 151 returns `400 Bad Request` (`future_sequence_rejected`). |

---

## 9. Security & Operational Boundaries

1. **Authentication at the Edge:**
   - Telegram Webhook: Checked against `TELEGRAM_WEBHOOK_SECRET` before any JSON parsing or DB query.
   - Sync API (`pull`, `confirm`): Protected via HTTP `Bearer` token matching `SYNC_BEARER_TOKEN`.
   - Numeric Owner Validation: Ingress strictly enforces `TELEGRAM_OWNER_ID`. Unauthorized messages receive `403` and are discarded immediately.
2. **Zero Plaintext Credentials in Frontend or Git:**
   - Desktop secrets (bot tokens, sync tokens) are stored exclusively in the Linux OS Keyring (`secret-service`).
   - Webhook secrets are configured via Cloudflare Worker Secrets (`wrangler secret put`).
3. **Network Isolation:**
   - The desktop initiates all connections outbound to Cloudflare via HTTPS/TLS 1.3.
   - Cloudflare never initiates inbound connections to the desktop (no open desktop ports).
4. **Cloud Cost Guardrails:**
   - All cloud operations are strictly bounded to Cloudflare's Free tier:
     - Worker requests: < 1,000 / day (limit: 100,000 / day).
     - D1 Reads: < 5,000 / day (limit: 5,000,000 / day).
     - D1 Writes: < 1,000 / day (limit: 100,000 / day).
     - D1 Storage: < 10 MB (limit: 500 MB).
   - Monthly Cloud Budget: **₹0/month strictly**.

---

## 10. Status, Scope Boundaries & Owner Decisions

- **ADR 007 Status:** `CONFIRMED — Approved by Owner on 2026-11-18`.
- **Implementation Status:** Stage A (local Worker/D1), Stage B (Desktop Sync Adapter), and Stage C (Desktop Capture Review UI & Conversion Workflow) are **OWNER ACCEPTED** (2026-11-18). Next step is Stage D (Remote Infrastructure & Webhook Deployment), awaiting explicit owner authorization.
- **Remaining Owner Decisions:** None on protocol mechanics. Remote operations (Stage D: remote Cloudflare D1 migrations, Worker deployment, Telegram webhook registration) remain strictly gated on explicit owner deployment authorization.
