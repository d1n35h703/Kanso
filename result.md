# Expected Result and Acceptance Criteria

## Product outcome

A polished single-user desktop app on Arch Linux/KDE/Wayland that
manages personal libraries and projects, captures remotely through
Telegram, synchronizes safely and provides an approval-gated hybrid AI
assistant.

## Release 0.1 --- Desktop foundation

-   Tauri app launches reliably on target Linux environment.
-   Sidebar, top bar, routing, global search/command palette and
    dashboard.
-   Configurable dashboard widgets.
-   SQLite persistence and migrations.
-   Create/view/edit/delete games, movies, series, anime, books and
    websites.
-   Status, rating, tags, collections, notes and progress persist across
    restart.
-   Settings, accessible controls and loading/empty/error states.

## Release 0.2 --- Projects

-   Current/completed/future projects, tasks, milestones, notes and
    links.
-   Quick idea capture and conversational refinement.
-   Local folder and GitHub read-only repository connections.
-   Daily scan findings and profile updates require review.
-   Similarity recommendations do not apply changes automatically.

## Release 0.3 --- Telegram and sync

-   Only allowlisted Telegram numeric user ID can use bot.
-   Commands and automatic URL detection.
-   Every update persisted before processing.
-   Capture survives desktop-offline periods and worker outages.
-   Review/approval available in Telegram and desktop.
-   Two-way sync, offline outbox, conflict preservation and deletion
    propagation.
-   Cloud data retained until explicit deletion.

## Release 0.4 --- Hybrid AI

-   Ollama health/model discovery.
-   Multiple cloud provider adapters and intelligent routing.
-   No paid fallback; queue on quota exhaustion.
-   Explicit consent for private data sent to cloud.
-   AI proposals require confirmation.
-   Provider and task status visible.

## Release 1.0 --- Hardened product

-   Backup/restore and export tested.
-   Upgrade/migration path tested.
-   Linux packaging and desktop integration verified.
-   Security, accessibility and performance reviewed.
-   Critical flows covered by automated and manual tests.

## Global acceptance

No data loss; no surprise charges; no unapproved library insertion; no
unconfirmed AI mutation; no private cloud transfer without consent; no
repository writes during analysis; no silent conflict overwrite; useful
offline operation; graceful external-provider failure.

Evidence per milestone: changed files, tests actually run,
screenshots/recordings for UI, migration/API notes, known risks and
manual verification checklist.
