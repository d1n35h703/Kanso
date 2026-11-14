# Architecture Decision Register

## Confirmed by owner

-   Single-user personal system.
-   Arch Linux, KDE Plasma, Wayland target.
-   Tauri 2 + React/TypeScript/Vite + Rust; SQLite local database.
-   Hybrid storage: cloud inbox/approved records and complete local
    library.
-   Telegram commands plus automatic URL detection.
-   Review before capture enters permanent library; review in Telegram
    and desktop.
-   Automatic two-way sync.
-   Conflicts ask owner; preserve both versions.
-   Cloud retains submissions/approved records until explicit deletion.
-   Strict Telegram numeric user ID allowlist.
-   Cloud AI requires consent for private notes/projects/files.
-   Ollama + multiple cloud providers; intelligent routing.
-   Strict ₹0/month; no paid fallback; queue when unavailable; local
    Ollama can process later.
-   Local folders and GitHub; read-only by default; daily scans; profile
    updates require review.
-   AI recommends project reuse/extension/merge/standalone; owner
    decides.
-   Preview and final confirmation before project changes.
-   Built-in AI actions require confirmation.
-   Dark cinematic design, amber accents, selective glass, Geist
    typography.

## Proposed technical decisions

-   Rust owns privileged operations and durable local writes.
-   Versioned domain commands and repository/service layers.
-   Operation outbox/inbox sync with idempotency and tombstones.
-   Append-only audit events for approvals and AI actions.
-   Typed provider adapters.
-   Explicit folder allowlist for local repository scanning.
-   DB-backed durable job records if free cloud infrastructure permits.

## Open research

Cloud host/region; persistent DB and queue; auth/token lifecycle; sync
interval; Telegram setup; Ollama models/hardware fit; cloud AI
quota/privacy terms; metadata providers; GitHub auth scopes; backup
destination/encryption; exact schemas and audit retention.

Any change to confirmed choices requires owner approval. Research OPEN
items and record evidence, cost, limits and failure modes.
