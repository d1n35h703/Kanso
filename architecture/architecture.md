# System Architecture

## Components

1.  Tauri desktop client: React UI and Rust native/domain services.
2.  Local SQLite database and managed cache/files.
3.  Local Ollama runtime.
4.  Cloud API: Telegram webhook, durable inbox, processing jobs and
    sync.
5.  Telegram Bot API.
6.  Optional metadata providers and GitHub API.
7.  Configured cloud AI providers.

## Flow

Telegram → webhook → allowlist → durable submission → extraction/AI
queue → review preview → approved record → sync API → local SQLite.

Desktop UI → typed Tauri command → Rust service →
SQLite/filesystem/native APIs. React must not perform privileged
operations directly.

AI task → sensitivity/policy gate → local or cloud router → schema
validation → proposal → owner confirmation → domain write service.

## Boundaries

React handles presentation and transient state. TanStack Query handles
query lifecycle; Zustand handles transient UI state. Rust owns
privileged operations, DB writes, filesystem/native APIs and validated
domain commands. SQLite is complete local working store. Tauri
capabilities are least privilege.

### Phase 1 Implemented Desktop Boundary (CONFIRMED)
- **Frontend Core:** React 19 + TypeScript 5.7 + Vite 6 + Tailwind CSS v4.
- **Tauri IPC:** Restricted command handlers registered via `tauri::generate_handler!`. Arbitrary shell commands are disabled in window capabilities.
- **Data Persistence:** Dedicated `DbManager` encapsulating `rusqlite::Connection` in `std::sync::Mutex` inside managed `AppState`. Embedded `refinery` migrations execute during application startup before window display.
- **Permissions:** Scoped capability configuration under `src-tauri/capabilities/default.json` (`core:default`, `opener:default`). Zero secrets in frontend environment.

Cloud handles webhook durability, allowlist, queue/retry, permitted
extraction, AI orchestration, approvals and sync. Exact cloud
runtime/database/queue remain OPEN pending free-tier research.

## Reliability

Persist before processing; idempotency for webhook/sync; bounded
exponential retry with jitter; classify
retryable/permanent/consent-required errors; never discard
quota-deferred jobs; expose queue age and last sync.

## Quality attributes

Privacy, durability, offline availability, low resource use,
testability, modularity, cost safety and recovery. If zero-cost cloud
cannot provide durable storage/queue, document the trade-off rather than
claiming free hosting is guaranteed.
