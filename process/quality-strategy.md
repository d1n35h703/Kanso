# Quality and Verification Strategy

## Test layers

Rust unit tests; React component tests (Vitest/Testing Library);
API/provider contract tests; SQLite migration and sync integration
tests; Playwright end-to-end; manual Linux/Tauri/Wayland verification.

## Critical scenarios

-   Local item persists after restart/offline.
-   Telegram capture while desktop off becomes durable.
-   Duplicate webhook is idempotent.
-   Unauthorized Telegram account rejected.
-   Approval in Telegram syncs to desktop and vice versa.
-   Offline edits sync after reconnect.
-   Concurrent edits preserve both versions and require resolution.
-   Quota exhausted leaves job queued; no paid provider invoked.
-   Private data blocked from cloud absent consent.
-   AI proposal cannot mutate before confirmation.
-   Repository scanner cannot write.
-   Daily scan proposes changes but does not apply.
-   Tombstone deletion propagates.
-   Backup restores database.

## Linux checks

Arch/KDE/Wayland and XWayland where feasible: launch/close, resize,
HiDPI, focus/shortcuts, native dialogs, default browser, notifications,
desktop entry/icon, WebKitGTK, offline startup and recovery.

## Security

Authorization, secret scanning, Tauri capability review, prompt
injection, path traversal, provider privacy and cost-safety tests.

## Severity

Critical: data loss, unauthorized access, secret leak, unexpected paid
use or unapproved destructive mutation. High: core flow broken, sync
corruption or common crash. Critical/high block release.
