# SDLC and Development Process

## Phases

0.  Discovery/architecture baseline.
1.  Repository bootstrap, Tauri shell, Rust/React toolchain, SQLite and
    migrations.
2.  Design system and app shell: tokens, sidebar, top bar, routing,
    command palette, settings.
3.  Local data vertical slice: CRUD, persistence, search, restart and
    tests.
4.  Remaining personal libraries and websites.
5.  Projects, tasks, milestones and ideas.
6.  Cloud feasibility proof, secure Telegram webhook and durable inbox.
7.  Approval in both interfaces and two-way sync/conflict handling.
8.  Ollama/cloud adapters, privacy gate, routing and assistant.
9.  Project intelligence and repository scanning.
10. Metadata providers, achievements and advanced features.
11. Security, backups, performance, accessibility, packaging and
    release.

## Gates

A phase completes only when acceptance criteria pass;
lint/typecheck/unit and relevant integration/e2e tests pass;
security/privacy review is complete for sensitive areas; docs updated;
no critical defect remains; evidence supplied.

## Progress banner

`SDLC | Phase N | Progress: X% | Task: <deliverable>`. Report phase and
overall progress separately. Base percentage on physical implementation
and passing criteria, not conversation progress.

## Verification

Run repository-defined lint, typecheck and unit tests, then integration,
then e2e. Follow `AGENTS.md` once established; never invent script
names.

## Change control

Log scope, architecture, cost, privacy, schedule and test impact.
Confirmed decisions need owner approval to change. Research OPEN items
and record evidence.

## Current Roadmap & Phase Status

| Phase | Description | Status | Gate & Progression Notes |
|:---:|---|:---:|---|
| **0** | Discovery & Architecture Baseline | **ACCEPTED** | Baseline architecture, ADRs 001–006 confirmed. |
| **1** | Toolchain Bootstrap, Tauri Shell & SQLite | **ACCEPTED** | SQLite WAL, embedded migrations, shell verified. |
| **2** | Design System & App Shell | **ACCEPTED** | Tokens, sidebar, command palette, settings verified. |
| **3** | Local Data Vertical Slice (Websites) | **ACCEPTED** | CRUD, search, bookmarks, restart persistence verified. |
| **4** | Personal Libraries (Games, Media, Books) | **ACCEPTED** | Media schemas, status tracking, OS Keyring verified. |
| **5** | Projects, Tasks, Milestones & Ideas | **ACCEPTED** | Workspace UI, AST parser, overlap detection verified. |
| **6** | Telegram Webhook & Ingress Durability | **ACCEPTED** | Cloudflare Workers + D1 bridge, 7-day retention verified. |
| **7** | Two-Way Sync, Approval & Conflict Handling | **ACCEPTED FOR PROGRESSION** | Stages 7.1–7.4 accepted. **Stage 7.5 accepted for progression under Owner Standing Rule** (passing required safely scoped tests authorizes progression). Non-blocking follow-ups remain open in `docs/project-follow-ups.md`. |
| **8** | Ollama/Cloud AI Adapters & Assistant | **ACCEPTED FOR PROGRESSION** | Accepted under Owner Standing Rule based on agent-reported test results (138 Rust tests, 53 Vitest tests). Unapproved "Stage 8.2" omitted. Cloud adapter operates in mock-only isolation mode with zero live cloud requests. |
| **9** | Advanced Project Intelligence | **ACCEPTED FOR PROGRESSION** | Accepted under Owner Standing Rule (143 Rust tests across 18 binaries, 53 Vitest tests). Verified local read-only scanner, wiremock-mocked GitHub integration, profile proposal generation, and idea overlap intelligence with cited evidence. |
| **10** | Metadata Providers, Artwork & Dashboard Polish | **ACCEPTED FOR PROGRESSION** | Accepted under Owner Standing Rule (148 Rust tests across 19 binaries, 53 Vitest tests, 0 typecheck errors). Rate-limited zero-cost adapters (TMDB, AniList, Open Library, Steam), content-addressed HTTPS artwork caching with magic-byte validation, and configurable dashboard widgets verified. |
| **11** | Security, Packaging & Release Readiness | **ACCEPTED (PROJECT COMPLETE)** | Accepted under Owner Standing Rule (154 Rust tests across 20 binaries, 53 Vitest tests, 0 typecheck errors). Consistent SQLite backup/restore with online VACUUM INTO, pre-restore safety snapshots, JSON/CSV export/import, prompt injection resilience, and Arch Linux standalone tar.gz/PKGBUILD packaging verified. All roadmap phases complete; non-blocking operational follow-ups preserved in `docs/project-follow-ups.md`. |

