# Deployment and Operations

## Desktop

Package Tauri for Linux. Document Arch dependencies, installation,
desktop entry, icon, upgrade and rollback. Verify WebKitGTK/system
requirements.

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
