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
