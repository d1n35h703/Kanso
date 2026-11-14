# Deployment and Operations

## Desktop

Package Tauri for Linux. Document Arch dependencies, installation,
desktop entry, icon, upgrade and rollback. Verify WebKitGTK/system
requirements.

### Arch Linux Host Prerequisites & Commands (CONFIRMED)
- **Runtime Dependencies:** `webkit2gtk-4.1`, `gtk3`, `glibc`.
- **Build Toolchains:** `rust` / `cargo` (1.99+), `nodejs` (26+), `pnpm` (12+), `gcc`, `pkg-config`.
- **Development Workflow:**
  - `pnpm install` — installs frontend dependencies and generates pinned lockfile.
  - `pnpm run typecheck` — TypeScript strict type checking.
  - `pnpm run test` — Vitest unit and component test suite.
  - `cargo test --manifest-path src-tauri/Cargo.toml` — Rust backend and SQLite migration integration test suite.
  - `pnpm tauri dev` — Launches application in development mode with hot-reload.
  - `pnpm tauri build` — Produces release binary and Linux packages.

## Cloud provider selection --- OPEN

Compare permanent free quota, India card/billing requirements, storage
persistence/expiry, sleep behaviour, execution time, memory/CPU,
background queue support, backups/export, region, secrets, privacy terms
and overage behaviour.

Do not recommend Oracle. Do not rely on trial credits or paid fallback.
Strict ₹0/month is a hard constraint.

## Cost controls

Use only approved free resources; disable paid upgrades/overage where
possible; monitor usage; understand alerts do not necessarily prevent
charges. Pause/queue if quota is exhausted or cost safety is uncertain.

## Configuration

Separate dev/test/prod. Validate required variables. Never commit
secrets. Telegram and cloud AI keys remain server-side.

## Observability

Webhook ingestion, queue depth/age, failed jobs, provider quota, sync
errors, last successful sync and DB health. Sanitize logs.

## Release

Version/changelog, migration plan, backup before upgrade, smoke test,
recovery plan, Telegram webhook and sync health check.
