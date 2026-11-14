# Product Requirements

Priority: P0 foundation, P1 core, P2 later. Status labels are in README.

## Shell/dashboard

-   FR-001 P0: Native Tauri shell, collapsible sidebar and module
    navigation.
-   FR-002 P1: Global search and Ctrl+K command palette.
-   FR-003 P1: Dashboard widgets are show/hide/reorder configurable.
-   FR-004 P1: Dashboard includes activity, stats, quick actions and
    recent items.

## Libraries

-   FR-010 P0: CRUD for games, movies, series, anime, books and
    websites.
-   FR-011 P0: SQLite persistence.
-   FR-012 P1: Status, rating, favorite, tags, collections, notes and
    progress where relevant.
-   FR-013 P1: Metadata/artwork lookup with manual fallback.
-   FR-014 P1: Website URL metadata, category, tags, notes and
    default-browser launch.

## Projects

-   FR-020 P1: Current/completed/future projects, tasks, milestones,
    notes and links.
-   FR-021 P1: Quick capture and conversational idea refinement.
-   FR-022 P1: Compare new ideas with existing projects and recommend
    reuse/extension/merge/standalone/defer.
-   FR-023 P1: Local folder and authorized GitHub analysis, read-only.
-   FR-024 P1: Daily scans; findings/profile changes require owner
    review.
-   FR-025 P1: Preview and final confirmation before project
    modifications.

## Telegram

-   FR-030 P1: Numeric Telegram user ID allowlist.
-   FR-031 P1: Command-based capture and automatic URL detection.
-   FR-032 P1: Persist raw update before extraction/AI.
-   FR-033 P1: Review preview; approve/edit/reject in Telegram and
    desktop.
-   FR-034 P1: Preserve URL, source, raw submission and timestamps.
-   FR-035 P1: Keep inaccessible-source submissions reviewable.

## Sync/data

-   FR-040 P1: Cloud durable inbox and approved records; full local
    SQLite library.
-   FR-041 P1: Automatic two-way sync on startup, periodically and after
    important changes.
-   FR-042 P1: Offline outbox and idempotent operations.
-   FR-043 P1: Stable IDs, versions, cursors and deletion tombstones.
-   FR-044 P1: Conflicts preserve both versions and ask owner.
-   FR-045 P1: Cloud retains data until explicit deletion.

## AI

-   FR-050 P1: Global/contextual assistant.
-   FR-051 P1: Intelligent routing between Ollama and multiple cloud
    providers.
-   FR-052 P1: Free-quota-aware routing; never paid fallback.
-   FR-053 P1: Queue when provider unavailable/quota exhausted.
-   FR-054 P1: Private data requires explicit cloud consent.
-   FR-055 P1: AI modifications require preview and confirmation.
-   FR-056 P1: Display provider/mode and processing status.

## Non-functional

Offline usability; no silent data loss; least-privilege Tauri; no
arbitrary shell from frontend; no frontend secrets; tested migrations;
external API timeouts/retries; zero-cost cloud requirement; sanitized
logs.
