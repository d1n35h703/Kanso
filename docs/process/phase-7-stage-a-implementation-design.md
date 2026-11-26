# Stage 7.1 & Stage A Implementation Design: Two-Way Synchronization & Conflict Resolution Engine
**Personal Desktop Hub — SDLC Phase 7: Bi-Directional Synchronization & Conflict Resolution**

- **Date:** 2026-11-24
- **Phase:** SDLC Phase 7 — Stage A (Discovery, Architecture & Implementation Design)
- **Status:** APPROVED IN PRINCIPLE BY OWNER — FINALIZED ARCHITECTURAL SPECIFICATION
- **Approved Design Choices:**
  - **Conflict Review Surface:** Option A (Embedded Conflicts Tab inside existing Inbox)
  - **Local Sync Metadata:** Option A (Auxiliary `entity_sync_state` table)
  - **Mutation Payload Format:** Option A (Full canonical JSON snapshots with SHA-256 content hashing)
- **Previous Milestone:** Phase 6 (Durable Telegram Capture Bridge & Desktop Inbox) — **COMPLETE, OWNER ACCEPTED & FROZEN**
- **Target OS:** Arch Linux (x86_64) + KDE Plasma + Wayland
- **Core Technology Stack:** Tauri 2 (Rust) + React 18 / TypeScript / Vite + Local SQLite (WAL) + Cloudflare Workers (Edge V8) + Cloudflare D1 (Distributed SQLite)
- **Cloud Budget:** Strictly ₹0/month (Cloudflare Free Tier only; zero trial-credit dependency, zero paid overage, zero paid fallbacks)

---

## 1. Executive Summary & ADR 007 Compatibility

### 1.1 Architectural Baseline & Invariants
Phase 6 established a durable, unidirectional capture ingress bridge from Telegram through Cloudflare Workers and D1 into the local desktop `sync_inbox`, culminating in a human-in-the-loop triage workflow that atomically converts approved captures into one of eight permanent desktop library entity types (`websites`, `projects`, `ideas`, `games`, `movies`, `series`, `anime`, `books`).

Phase 7 introduces **true bi-directional synchronization** and a **conflict resolution engine** across multiple desktop or client installations, while strictly preserving the repository invariants defined in `AGENTS.md` and `architecture/sync-architecture.md`:
1. **Local SQLite is the Permanent, Authoritative Source of Truth:** The desktop application remains 100% offline-first. Domain entities, historical edits, review states, tags, and local tombstones are stored durably in local SQLite (`personal-desktop-hub.db`) under WAL mode with `PRAGMA synchronous = FULL`.
2. **Cloud Bridge is Reversible and Replaceable:** Cloudflare Workers and D1 provide an ephemeral, zero-cost replication relay. If the cloud database is destroyed or reset, the desktop can fully reconstitute the cloud state from its authoritative local database without data loss.
3. **Capture Ingress Invariant (Review-First):** Incoming raw captures from external sources (Telegram, web extensions, mobile shortcuts) **never bypass human review**. They always land in `sync_inbox` in `pending_review` status and must be approved before conversion into library entities. Phase 7 two-way sync replicates *already-created library entities and their subsequent mutations*, never unreviewed captures.
4. **No Silent Last-Write-Wins (LWW):** In accordance with confirmed policy in `architecture/sync-architecture.md`, concurrent modifications across devices are never resolved by timestamp comparison alone. Conflicting mutations preserve both local and remote states, precompute field-level differences, and require explicit user resolution. Full snapshots are never treated as blind overwrites.
5. **Durable Local Outbox:** Every local mutation (create, update, delete) to a replicated domain entity is written atomically in the same SQLite transaction as the domain write. Offline edits queue durably on disk and survive process restarts or power failure.
6. **Zero Cloud Cost (₹0/Month Budget):** All cloud replication mechanisms operate within Cloudflare's Free Tier quotas (100,000 requests/day, 5,000,000 rows read/day, 100,000 rows written/day, 5 GB D1 storage).
7. **Infrastructure Boundary:** All replication routes reside exclusively on the dedicated `personal-hub-api` Worker and `personal-hub-db` D1 database. The owner's separate portfolio Worker `dineshdibbada` is strictly out of scope and will never be touched.

### 1.2 Relationship to ADR 007 (Amending and Extending ADR 007)
Phase 7 **amends and extends** ADR 007 rather than superseding or replacing it. The architectural relationship is formally captured in **ADR 008**:

```
+---------------------------------------------------------------------------------------------------+
|                                CLOUDFLARE WORKER & D1 INFRASTRUCTURE                              |
|                                                                                                   |
|  [CHANNEL 1: INGRESS CAPTURE BUFFER]                 [CHANNEL 2: REPLICATED LIBRARY ENTITIES]     |
|  (ADR 007 - Phase 6 Frozen & Intact)                 (ADR 008 - Phase 7 Two-Way Replication)     |
|                                                                                                   |
|  * Telegram Webhook & Generic Captures               * POST /api/v1/sync/push                     |
|  * captures table (seq autoincrement)                * entity_states table (latest snapshot cache)|
|  * bridge_metadata.last_issued_seq                   * entity_mutations table (mutation_seq log)  |
|  * consumer_watermarks table                         * device_cursors table                       |
|  * source_dedup_log (30-day TTL)                     * Optimistic base_version concurrency guard  |
|                                                                                                   |
|                        \                                 /                                        |
|                         \                               /                                         |
|                          v                             v                                          |
|                          GET /api/v1/sync/pull (Dual Channel Response)                            |
|                          POST /api/v1/sync/confirm (Dual Channel Watermarks)                      |
+---------------------------------------------------------------------------------------------------+
                                            |
                                            v
+---------------------------------------------------------------------------------------------------+
|                                     LOCAL DESKTOP (SQLITE)                                        |
|                                                                                                   |
|  [INGRESS CAPTURE SUBSYSTEM]                         [TWO-WAY REPLICATION SUBSYSTEM]              |
|  * sync_inbox (pending_review, approved, rejected)   * sync_outbox (pending, in_flight, applied)  |
|  * sync_state.last_local_durable_seq                 * entity_sync_state (version, device, hash)  |
|  * Human Triage UI -> Atomic Entity Conversion       * sync_conflicts (local & remote snapshots)  |
|                                                      * Conflicts Tab in Inbox UI                  |
+---------------------------------------------------------------------------------------------------+
```

#### What Phase 6 Responsibilities Remain Unchanged:
- The external ingress endpoint `POST /webhooks/telegram` with webhook secret header verification and numeric owner ID allowlist checking.
- The generic ingress endpoint `POST /api/v1/captures`.
- The durable capture buffer `captures` in D1 with monotonic sequence generator `last_issued_seq`.
- The 7-day retention of confirmed captures and 30-day late duplicate deduplication in `source_dedup_log`.
- The desktop `sync_inbox` triage workflow (`pending_review`, `approved`, `rejected`), notes/tags editing, and atomic conversion into all 8 domain entity types.
- The desktop OS-level cross-process synchronization lock (`flock` on `$APP_DATA/sync.lock`).

#### What Responsibilities Cloudflare D1 Gains in Phase 7:
- **Append-Only Mutation Log (`entity_mutations`):** Tracks versioned mutations with server-assigned monotonic `mutation_seq`.
- **Authoritative Entity State Cache (`entity_states`):** Stores current entity version, content hash, active state, and deletion tombstones for optimistic concurrency validation.
- **Per-Device Replication Watermarks (`device_cursors`):** Tracks the highest `mutation_seq` consumed by each distinct device.
- **Concurrency Guarding:** The `POST /api/v1/sync/push` endpoint validates incoming `base_version` against `entity_states.current_version`. It rejects concurrent conflicting modifications with `409 Conflict`, guaranteeing that the cloud never permits silent Last-Write-Wins overwrites.

#### Strict Channel Separation:
- **Raw Captures vs Library Entities:** Telegram and generic mobile captures are untrusted inputs. They **never** touch `entity_states` or `entity_mutations`. They land strictly in `captures` $\to$ `sync_inbox` for human review.
- Only *after* the owner approves and converts a capture into a library entity does the desktop's domain service commit the entity to SQLite and atomically enqueue a `create` mutation into `sync_outbox`. That mutation is then replicated to peer devices via Channel 2.

#### Backward Compatibility:
- If `GET /api/v1/sync/pull` is invoked without `mutations_after`, it returns only captures, preserving 100% compatibility with Phase 6 clients.
- If `POST /api/v1/sync/confirm` is called without `confirmed_mutation_seq`, it confirms only capture watermarks.

---

## 2. Replication Protocol Specification

### 2.1 Stable Device Identity & Registration
1. **Device ID:** Every desktop client generates a permanent UUID v4 upon initial launch, stored in `sync_state` under `client_device_id` (fallback to hostname-seeded string e.g. `laptop-main`).
2. **Registration:** No separate registration handshake is required. Device registration occurs implicitly on the first authenticated push or pull: D1 inserts or updates `device_cursors (device_id, last_acked_mutation_seq, updated_at)`.
3. **Multi-Device Isolation:** Pull queries supply `device_id` so the cloud excludes the calling device's own mutations from the replication feed:
   `WHERE mutation_seq > :mutations_after AND device_id != :device_id`.

### 2.2 Globally Unique Mutation IDs & Idempotency
1. **Mutation ID:** Every outbox record is assigned a UUID v4 `mutation_id` at the instant of creation in SQLite.
2. **Push Idempotency:** When `POST /api/v1/sync/push` receives a batch, D1 checks `entity_mutations.mutation_id`. If a mutation has already been recorded (e.g. from an earlier push attempt that dropped connection before ACK), D1 treats the row as already applied and returns success without re-executing or advancing versions.

### 2.3 Per-Entity Monotonic Versions & Optimistic Concurrency Checks
1. **Monotonic Version Counter:**
   - Every replicated entity starts at `version = 1` on creation.
   - Each successive update or deletion increments `version` by exactly `1`.
2. **Base-Version Check on Push:**
   - A client pushing an update or deletion sends `base_version` (the version the edit was applied to) and the new `version` (`base_version + 1`).
   - D1 evaluates the mutation inside a transaction:
     ```sql
     SELECT current_version, sync_hash, is_deleted FROM entity_states WHERE entity_type = ? AND entity_id = ?;
     ```
     - **Case 1 (Sequential Apply):** If `server.current_version == client.base_version` and `is_deleted == 0`: The mutation is accepted, `entity_states` is updated with `current_version = client.version`, and the mutation is appended to `entity_mutations`.
     - **Case 2 (Identical Parallel Edit):** If `server.current_version > client.base_version` but `server.sync_hash == client.sync_hash`: The contents are identical; the server accepts the mutation idempotently as a fast-forward without error.
     - **Case 3 (Concurrency Conflict):** If `server.current_version != client.base_version` and hashes differ: The server **rejects** the mutation, leaves `entity_states` unchanged, and returns `409 Conflict` containing the server's current snapshot.
     - **Case 4 (Target Deleted):** If `server.is_deleted == 1`: The server rejects the mutation with `409 Conflict (entity_deleted)` to prevent zombie resurrection.

### 2.4 Server-Assigned Ordering & Reliable Cursor Strategy
1. **Server Sequence Number:** D1 assigns an autoincrementing 64-bit integer `mutation_seq` to each row in `entity_mutations`. This guarantees a total linear ordering of accepted mutations across all devices.
2. **Cursor Advancement:**
   - The desktop maintains `last_remote_mutation_seq` in `sync_state`.
   - On pull, the desktop requests mutations `WHERE mutation_seq > last_remote_mutation_seq`.
   - Only after all pulled mutations are durably committed into local SQLite does `SyncEngine` advance `last_remote_mutation_seq` and send confirmation to the cloud.

### 2.5 Full Snapshot Validation & Canonical Serialization
1. **Canonical JSON Serialization:** To ensure deterministic hashing across different platforms, entity payloads are serialized canonically:
   - Object keys sorted lexicographically in ascending order.
   - UTF-8 encoding with no extraneous whitespace.
   - Null values preserved explicitly or stripped consistently.
   - Timestamps formatted in ISO 8601 UTC (`YYYY-MM-DDTHH:MM:SSZ`).
2. **Content Hash (`sync_hash`):** Computed as `SHA-256(canonical_json)`.
3. **No Unconditional Last-Write-Wins:** Full snapshots provide complete entity context, but a full snapshot is **never applied blindly** based on timestamps. It is applied locally only if the local version matches the base version or following explicit user confirmation in the Conflict UI.

### 2.6 Conflict Detection Engine (Push-Time vs Pull-Time)
Conflicts are detected at two distinct boundaries:
- **Push-Time Detection (Server $\to$ Client):**
  The cloud returns a `409 Conflict` response when `base_version` mismatches. The local `SyncEngine` catches the 409, marks the corresponding `sync_outbox` item as `status = 'conflict'`, extracts the server's snapshot from the response, and writes a new row to `sync_conflicts`.
- **Pull-Time Detection (Client-Side Outbox Collision):**
  When the desktop pulls remote mutations:
  - If a pulled mutation targets an entity that has an un-pushed mutation in `sync_outbox` with `status IN ('pending', 'in_flight')`:
    - The remote mutation is NOT applied to the domain table.
    - The conflicting state is inserted into `sync_conflicts` with precalculated field differences.
    - The local outbox item is transitioned to `status = 'conflict'`.

### 2.7 Conflict Resolution State Machine & Version Advancement

```
                          +------------------------+
                          |   Conflict Detected    |
                          |  (Push 409 or Pull)    |
                          +------------------------+
                                      |
                                      v
                          +------------------------+
                          |  Row in sync_conflicts |
                          |  status: 'pending'     |
                          |  outbox: 'conflict'    |
                          +------------------------+
                                      |
                    +-----------------+-----------------+
                    |                                   |
                    v                                   v
          [Keep Local Version]                [Accept Remote Version]
                    |                                   |
                    | (Advance base_version             | (Apply remote snapshot to domain,
                    |  = remote_version,                |  update entity_sync_state to
                    |  queue outbox update)             |  remote_version, cancel outbox)
                    |                                   |
                    +-----------------+-----------------+
                                      |
                                      v
                        [Manual Field-by-Field Merge]
                                      |
                                      | (Apply user-merged fields to domain,
                                      |  base_version = remote_version,
                                      |  version = remote_version + 1,
                                      |  queue outbox update)
                                      |
                                      v
                          +------------------------+
                          |  Resolution Committed  |
                          |  in SQLite Transaction |
                          |  status: 'resolved_*'  |
                          +------------------------+
```

When resolved:
- **Keep Local:** `base_version` is updated to `remote_version`, new `version = remote_version + 1`, a new outbox mutation is queued, and `sync_conflicts.resolution_status = 'resolved_local'`.
- **Accept Remote:** The remote payload replaces the local domain row, `entity_sync_state.version` is updated to `remote_version`, the pending outbox mutation is removed or marked `applied`, and `sync_conflicts.resolution_status = 'resolved_remote'`.
- **Manual Merge:** The synthesized payload is written to the domain table, a new mutation with `version = remote_version + 1` is enqueued, and `sync_conflicts.resolution_status = 'resolved_merged'`.

### 2.8 Tombstones & Anti-Resurrection Protection
1. **Local Deletion:** Deleting an entity deletes the domain row, inserts into `deletion_tombstones (entity_id, entity_type, deleted_at)`, marks `entity_sync_state (is_deleted = 1, version = version + 1)`, and queues a `delete` mutation in `sync_outbox`.
2. **Cloud Deletion:** Cloud sets `entity_states.is_deleted = 1` and logs the delete mutation.
3. **Retention Policy:**
   - `deletion_tombstones` on the desktop are retained permanently.
   - `entity_states` in D1 retains tombstone rows indefinitely (or minimum 90 days). Because a tombstone consumes <150 bytes, 10,000 tombstones occupy only ~1.5 MB (<0.03% of D1 storage).
4. **Anti-Resurrection Rule:** If a device offline for 6 months attempts to push an update for a deleted entity, D1 checks `entity_states.is_deleted == 1` and returns `409 Conflict (entity_deleted)`. The desktop UI presents a Deletion Conflict dialog offering to confirm the deletion or re-create the item under a new UUID v4.

### 2.9 Recovery After Interrupted Operations
- **Interrupted Push:** Mutations remain in `sync_outbox` with `status = 'in_flight'`. If interrupted, they revert to `pending` on the next sync cycle. Because mutations carry stable `mutation_id`s, retrying a push that already reached D1 is completely idempotent.
- **Interrupted Pull:** Remote mutations are pulled into memory and committed to SQLite inside a single `BEGIN IMMEDIATE` transaction. If the app crashes during commit, SQLite rolls back to the prior state. `SyncEngine` re-pulls from the un-advanced local watermark upon restart.
- **Interrupted Confirmation:** The local commit is already durable. Watermark confirmation retry runs at the start of the next sync cycle before pulling new changes.

### 2.10 Behavior During Extended Offline Periods
If a desktop remains disconnected for days or months:
- Local domain operations continue without limitation or degradation.
- All creations, updates, and deletes accumulate in `sync_outbox`.
- Upon reconnecting:
  1. The desktop pushes its outbox batch. Non-conflicting mutations apply sequentially.
  2. Any mutations targeting entities edited by other devices during the offline period receive `409 Conflict`.
  3. The desktop pulls all remote mutations since its last cursor.
  4. All detected conflicts are saved into `sync_conflicts` and badged in the Inbox UI for owner triage.
  5. Zero data is lost or silently overwritten.

---

## 3. Data Models & Schema Evolution

### 3.1 Local Desktop Schema Changes (`src-tauri/migrations/V7__sync_outbox_and_conflicts.sql`)

```sql
-- Migration V7: Bi-directional Synchronization Outbox, Metadata, and Conflict Storage

-- 1. Entity Synchronization State (Auxiliary metadata table; leaves domain tables unaltered)
CREATE TABLE IF NOT EXISTS entity_sync_state (
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    updated_by_device TEXT NOT NULL,
    sync_hash TEXT NOT NULL,
    last_synced_at TEXT,
    is_deleted INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_entity_sync_state_lookup
ON entity_sync_state(entity_type, entity_id);

-- 2. Local Mutation Outbox (Durable transactional queue of outbound changes)
CREATE TABLE IF NOT EXISTS sync_outbox (
    id TEXT PRIMARY KEY NOT NULL,
    mutation_id TEXT NOT NULL UNIQUE,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('create', 'update', 'delete')),
    base_version INTEGER NOT NULL DEFAULT 0,
    payload TEXT NOT NULL, -- Full canonical JSON snapshot of entity
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'in_flight', 'applied', 'conflict', 'failed')),
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_attempt_at TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'utc'))
);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_pending
ON sync_outbox(status, created_at ASC);

-- 3. Conflict Records (Preserves diverging local and remote versions)
CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    base_version INTEGER NOT NULL,
    local_version INTEGER NOT NULL,
    remote_version INTEGER NOT NULL,
    local_payload TEXT NOT NULL,   -- Complete JSON snapshot of local entity
    remote_payload TEXT NOT NULL,  -- Complete JSON snapshot of incoming remote entity
    field_diff TEXT NOT NULL,      -- JSON dictionary: { field_name: { local: val, remote: val } }
    remote_device_id TEXT NOT NULL,
    remote_timestamp INTEGER NOT NULL,
    resolution_status TEXT NOT NULL DEFAULT 'pending' CHECK(resolution_status IN ('pending', 'resolved_local', 'resolved_remote', 'resolved_merged')),
    resolved_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now', 'utc')),
    CONSTRAINT uq_active_conflict UNIQUE (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_sync_conflicts_status
ON sync_conflicts(resolution_status);

-- 4. Initialise device ID and mutation cursor in sync_state
INSERT INTO sync_state (key, value, updated_at)
VALUES ('client_device_id', 'laptop-main', datetime('now', 'utc'))
ON CONFLICT(key) DO NOTHING;

INSERT INTO sync_state (key, value, updated_at)
VALUES ('last_remote_mutation_seq', '0', datetime('now', 'utc'))
ON CONFLICT(key) DO NOTHING;
```

### 3.2 Cloudflare D1 Schema Evolution (`cloud/migrations/0002_two_way_sync_mutations.sql`)

```sql
-- D1 Migration 0002: Bi-Directional Replication Store & Mutation Log
PRAGMA foreign_keys = ON;

-- 1. Replicated Entity Current State (Bridge cache of active entities and tombstones)
CREATE TABLE IF NOT EXISTS entity_states (
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    current_version INTEGER NOT NULL,
    last_mutation_seq INTEGER NOT NULL,
    last_device_id TEXT NOT NULL,
    sync_hash TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0,
    payload TEXT NOT NULL, -- Canonical JSON snapshot
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_entity_states_lookup
ON entity_states(entity_type, entity_id);

-- 2. Append-Only Mutation Log (Drives delta pulls for peer devices)
CREATE TABLE IF NOT EXISTS entity_mutations (
    mutation_seq INTEGER PRIMARY KEY AUTOINCREMENT,
    mutation_id TEXT NOT NULL UNIQUE,
    device_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('create', 'update', 'delete')),
    base_version INTEGER NOT NULL,
    version INTEGER NOT NULL,
    sync_hash TEXT NOT NULL,
    payload TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_entity_mutations_seq
ON entity_mutations(mutation_seq);

CREATE INDEX IF NOT EXISTS idx_entity_mutations_entity
ON entity_mutations(entity_type, entity_id);

-- 3. Device Mutation Watermarks (Tracks consumption per device)
CREATE TABLE IF NOT EXISTS device_cursors (
    device_id TEXT PRIMARY KEY NOT NULL,
    last_acked_mutation_seq INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0
);

-- 4. Mutation High-Water Mark Metadata
INSERT INTO bridge_metadata (key, value, updated_at)
VALUES ('last_entity_mutation_seq', 0, 0)
ON CONFLICT(key) DO NOTHING;

-- Trigger: Advance last_entity_mutation_seq atomically on insert
CREATE TRIGGER IF NOT EXISTS trg_entity_mutations_advance_seq
AFTER INSERT ON entity_mutations
FOR EACH ROW
BEGIN
    INSERT INTO bridge_metadata (key, value, updated_at)
    VALUES ('last_entity_mutation_seq', NEW.mutation_seq, CAST(strftime('%s','now') AS INTEGER))
    ON CONFLICT(key) DO UPDATE SET
        value = MAX(bridge_metadata.value, NEW.mutation_seq),
        updated_at = excluded.updated_at;
END;
```

---

## 4. API Contracts & Network Protocols

All endpoints require: `Authorization: Bearer <SYNC_BEARER_TOKEN>`.

### 4.1 Outbound Push: `POST /api/v1/sync/push`
Transmits queued local mutations from `sync_outbox` to the cloud bridge.

**Request Payload:**
```json
{
  "device_id": "laptop-main",
  "client_timestamp": 1732470000,
  "mutations": [
    {
      "mutation_id": "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
      "entity_type": "website",
      "entity_id": "890e006f-bea4-48da-bc2b-254038b28c08",
      "operation": "update",
      "base_version": 2,
      "version": 3,
      "sync_hash": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "payload": {
        "title": "Example Domain Updated",
        "description": "Updated personal reference description",
        "is_favorite": 1
      }
    }
  ]
}
```

**Success Response (`200 OK`):**
```json
{
  "status": "success",
  "applied_mutation_ids": [
    "6ba7b810-9dad-11d1-80b4-00c04fd430c8"
  ],
  "server_head_mutation_seq": 42
}
```

**Conflict Response (`409 Conflict`):**
```json
{
  "status": "conflict_detected",
  "applied_mutation_ids": [],
  "conflicts": [
    {
      "mutation_id": "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
      "entity_type": "website",
      "entity_id": "890e006f-bea4-48da-bc2b-254038b28c08",
      "client_base_version": 2,
      "server_current_version": 3,
      "server_last_device_id": "phone-mobile",
      "server_payload": {
        "title": "Example Domain Mobile Edit",
        "description": "Original description",
        "is_favorite": 0
      }
    }
  ],
  "server_head_mutation_seq": 42
}
```

### 4.2 Bi-Directional Pull: `GET /api/v1/sync/pull`
Supports pulling both Phase 6 captures and Phase 7 peer mutations.

**Parameters:**
- `after`: Integer (Capture watermark, default 0).
- `limit`: Integer (Max captures, default 50).
- `mutations_after`: Integer (Mutation sequence watermark, default 0).
- `mutations_limit`: Integer (Max mutations, default 50).
- `device_id`: String (Calling device ID; filters out self-pushed mutations).

**Response (`200 OK`):**
```json
{
  "captures": [ /* Phase 6 capture objects */ ],
  "after": 5,
  "server_head_seq": 5,
  "has_more": false,
  "mutations": [
    {
      "mutation_seq": 14,
      "mutation_id": "a1b2c3d4-e5f6-7a8b-9c0d-1e2f3a4b5c6d",
      "device_id": "laptop-secondary",
      "entity_type": "project",
      "entity_id": "3c5a8b72-0000-4000-8000-000000000001",
      "operation": "update",
      "base_version": 1,
      "version": 2,
      "sync_hash": "b2c3d4e5...",
      "payload": {
        "name": "Personal Desktop Hub Secondary Work",
        "status": "in_progress"
      },
      "created_at": 1732470050
    }
  ],
  "mutations_after": 14,
  "server_head_mutation_seq": 42,
  "has_more_mutations": false
}
```

### 4.3 Bi-Directional Confirmation: `POST /api/v1/sync/confirm`
Acknowledges durability of captures and entity mutations up to given watermarks.

**Request Payload:**
```json
{
  "consumer_id": "laptop-main",
  "confirmed_seq": 5,
  "confirmed_mutation_seq": 14
}
```

---

## 5. Desktop User Experience & Conflict UI

As approved under **Option A**, the Conflict Review surface will be integrated into the existing **Inbox** page:
1. **Tabs in Inbox:**
   - Tab 1: **Captures (N)** — The existing Phase 6 capture review workflow (pending, approved, rejected, convert).
   - Tab 2: **Conflicts (M)** — Visible whenever active conflicts exist in `sync_conflicts` with `resolution_status = 'pending'`. The tab badge renders in amber (`warning`).
2. **Conflict Diff Card:**
   - Displays Entity Type (`Website`, `Project`, etc.), Title, Conflicting Device ID, and Timestamp.
   - Renders a clean side-by-side key-by-key diff table highlighting modified fields in yellow/blue.
   - Provides three resolution actions:
     - `Keep Local Version`: Preserves local state, queues incremented outbox mutation, marks conflict resolved.
     - `Accept Remote Version`: Applies remote payload to local domain table, updates version, marks conflict resolved.
     - `Reconcile / Custom Merge...`: Opens an interactive modal allowing per-field selection or inline editing.

---

## 6. Privacy, Cloud Retention & ₹0/Month Budget Guarantees

### 6.1 Data Governance & Privacy
- **What is Transmitted to D1:** Only sanitized library domain entities (URLs, titles, descriptions, categories, tags, personal notes) for approved entities, along with version metadata and UUIDs.
- **What is NEVER Transmitted:** Local file paths, repository source code, credentials, API keys, system logs, environment variables, or Telegram bot tokens.
- **Retention Policy on Cloud Bridge:**
  - `captures`: Pruned 7 days after confirmation (Phase 6 rule).
  - `entity_states`: Retains latest active snapshot or tombstone.
  - `entity_mutations`: Retained for a rolling 30-day window after all registered `device_cursors` have acknowledged them.
  - `deletion_tombstones`: Retained permanently in local SQLite, and retained for 90 days in D1.

### 6.2 Quota Exhaustion Handling
If Cloudflare D1 free daily write quotas are exhausted:
- The Worker returns `429 Too Many Requests` or `507 Insufficient Storage`.
- `SyncEngine` detects the status, sets local sync status to `DeferredQuotaExhausted`, and applies exponential backoff with jitter.
- **Zero Data Loss:** All pending local changes remain 100% durable in `sync_outbox`. The local desktop remains fully functional offline. Synchronization resumes automatically once Cloudflare's daily quota resets.

---

## 7. Stage 7.1 Acceptance Criteria (Implementation Gate)

Stage 7.1 will implement the foundational local SQLite outbox and metadata architecture:

1. **Migration V7 Execution:**
   - [ ] Successfully creates `entity_sync_state`, `sync_outbox`, and `sync_conflicts` tables with appropriate indexes and constraints.
   - [ ] Verifies clean migration application on fresh databases and existing V1–V6 upgraded databases.
2. **Rust Domain Outbox Transactional Enqueuing:**
   - [ ] Updates domain write services (`websites`, `projects`, `ideas`, `games`, `movies`, `series`, `anime`, `books`) to atomically increment `entity_sync_state.version`, compute `sync_hash`, and insert a `pending` mutation into `sync_outbox` inside `BEGIN IMMEDIATE` transactions.
   - [ ] Updates domain deletion services to mark `entity_sync_state.is_deleted = 1` and enqueue a `delete` mutation into `sync_outbox`.
3. **Canonical Serialization & Hash Verification:**
   - [ ] Rust unit tests verify deterministic JSON canonicalization and SHA-256 hash generation regardless of struct field order.
4. **Outbox Query & State Machine Tests:**
   - [ ] Unit tests for outbox state transitions (`pending` $\to$ `in_flight` $\to$ `applied` / `conflict` / `failed`).
   - [ ] Rust integration tests confirming that a simulated rollback in a domain service transaction cleanly rolls back the outbox row.
5. **Phase 6 Verification:**
   - [ ] All 74 existing desktop Rust tests and 40 frontend Vitest tests continue to pass with 0 regressions.
