# AGENTS.md — Repository-Wide Engineering Instructions

These instructions apply to every human or AI agent working in this repository.

## 1. Read before changing
Read `README.md`, `main implementation.md`, `result.md`, the relevant product/design/architecture documents, and `process/process.md`. Read the applicable module-specific documents before implementation. If a repository-level `AGENTS.md` conflicts with a more specific approved decision, stop and ask the owner; do not silently choose.

## 2. Decision status
- CONFIRMED: owner-approved requirement; do not change without explicit approval.
- PROPOSED: recommendation requiring validation.
- OPEN: unresolved; research and present options before implementation.
Never turn a proposed/open choice into a confirmed one by assumption. Record material decisions in `architecture/decisions.md`.

## 3. Product invariants
- Single-user personal desktop application, targeting Arch Linux + KDE Plasma + Wayland.
- Local-first: core library remains usable offline.
- Tauri 2 + React/TypeScript/Vite + Rust + SQLite.
- Telegram capture must be durable even while the desktop is offline.
- High-confidence non-project captures (movies, books, series, anime, games, websites, ideas) may be auto-classified and auto-saved via AI; uncertain/ambiguous captures and all project captures require owner review before becoming permanent library records.
- Synchronization is automatic and two-way; conflicts preserve both versions and ask the owner.
- Project data (repositories, source code, private project notes) is not sent to cloud AI without explicit consent. Non-project items (movies, books, series, anime, games, websites, general inbox captures) may be sent to free cloud AI providers (e.g., OpenRouter `:free` models) automatically.
- Project-intelligence changes and uncertain AI actions require preview and owner confirmation.
- Repository analysis is read-only.
- Cloud budget is strictly ₹0/month. No trial-credit dependency, paid overage or paid fallback. If free quota is exhausted, defer work safely.
- Do not recommend Oracle as the cloud host.

## 4. Security boundaries
- React is presentation code. Privileged filesystem, native OS, database and credential operations go through narrow, validated Rust commands.
- Do not expose secrets in frontend code, Vite variables, logs, screenshots, tests or commits.
- Never add arbitrary shell execution from the frontend or model-generated shell execution.
- Keep Tauri capabilities minimal and scoped.
- Validate Telegram numeric user ID allowlist on every relevant update.
- Treat URLs, Telegram messages, metadata, repository files and model outputs as untrusted input.
- Repository scans must use explicitly selected roots, read-only access and exclusions for credentials, `.env`, keys, build outputs and dependency caches.
- Do not upload private project source, repositories, or project notes to a cloud provider without explicit consent. Non-project catalog and inbox items may be sent to configured free cloud AI providers (e.g., OpenRouter `:free`).

## 5. Engineering rules
- Keep UI, domain logic, persistence and provider adapters separated.
- Use typed interfaces and runtime validation at trust boundaries.
- Use database migrations for every schema change; never edit production schema ad hoc.
- Persist a local change and its sync-outbox operation atomically.
- Make webhook and sync operations idempotent.
- Never silently overwrite sync conflicts.
- External providers must have timeouts, bounded retries, rate-limit handling and manual/cached fallbacks.
- Keep provider-specific code behind adapters.
- Avoid unnecessary dependencies and background resource usage.

## 6. Change discipline
Before a task, state its scope, non-goals, dependencies, files/interfaces owned and acceptance criteria. Avoid editing another agent's owned files without coordination. Do not perform broad refactors unrelated to the task. If a requirement is ambiguous or would alter a confirmed decision, stop and ask.

## 7. Required verification
Run the repository's actual lint, typecheck, unit, integration and relevant end-to-end commands. Do not invent command names or claim tests passed if they were not run. Add tests for changed behaviour, failure paths and security boundaries. For UI work, include screenshots or a concise manual verification report where possible.

## 8. Required completion report
Every task report must include:
1. Objective and scope completed.
2. Files created/changed.
3. Important implementation details and decisions.
4. Tests/commands actually run and their results.
5. Manual checks performed.
6. Known gaps, risks and deferred work.
7. Security, privacy and cost implications.
8. Suggested next task and dependencies.

## 9. SDLC progress
Use `SDLC | Phase N | Progress: X% | Task: ...`. Report phase progress and overall project progress separately. Percentages must reflect implemented files and passing acceptance criteria, not discussion or planned work.

## 10. Definition of done
A task is done only when its acceptance criteria are met, code is integrated, relevant tests pass, docs are updated, no known critical issue remains, and the completion report is truthful. A phase cannot close while required gates are failing.

## 11. GitHub Workflow & Remote Backup Rules
Every agent interacting with Git or GitHub remotes must adhere to the following workflow instructions:
1. **Task-Scoped Diff Review:** Review `git status` and `git diff` before staging. Stage only files intentionally created or modified for the scoped task. Never run blanket `git add .` or stage uninspected files.
2. **Safe Scoped Verification:** Execute the relevant typecheck, unit, and integration tests before committing. Never commit code that breaks builds or fails test suites.
3. **Strict Secret & Data Scan:**
   - Verify that `.env`, `cloud/.dev.vars`, private keys, certificates, SQLite databases (`*.db`, `*.sqlite`), backups (`*.bak`), and build archives (`*.tar.gz`) are strictly ignored and not staged.
   - Run a secret pattern scan before committing.
   - Secrets must remain in the OS Keyring (`ksecretd`), never in git.
4. **Private Remote Verification:** Pushes are permitted only to verified private repositories (e.g., `d1n35h703/personal-desktop-hub`). Never push to a public repository without explicit owner consent.
5. **WIP Branch Discipline:** If a task cannot be completed cleanly or tests fail at the end of a session, commit with a clear `WIP:` prefix and push to a descriptive topic branch (`wip/<feature-name>`), never to `main`.
6. **No Force Pushing:** Never use `git push --force` or `git push --force-with-lease` on `main`. All history must be append-only and linear or clean merges.

