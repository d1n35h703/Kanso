# Security Architecture

## Assets

Personal library, projects, notes, source code, Telegram token, cloud
keys, GitHub authorization, local DB, backups and sync credentials.

## Threats and controls

-   Unauthorized Telegram user: strict numeric ID allowlist, validate
    every update before data access.
-   Token/key leakage: secrets server-side or OS secure storage; never
    frontend bundle, source control or logs.

### OS-Backed Credential Store (Phase 4 CONFIRMED)
- **Mechanism:** Linux FreeDesktop Secret Service API (`org.freedesktop.secrets`) via the Rust `keyring` crate. On Arch Linux + KDE Plasma Wayland, this interfaces directly with **KWallet** (or GNOME Keyring fallback).
- **Service Namespace:** `com.personaldesktophub.app`
- **Protected Secrets:** TMDB API Key, Twitch/IGDB Client ID, Twitch Client Secret, Telegram Bot Token, GitHub Personal Access Token (PAT).
- **Frontend Boundary:** Secrets are **never** returned over Tauri IPC to React. The frontend only receives masked state indicators (`has_tmdb_key: bool`, `has_igdb_credentials: bool`, `has_github_pat: bool`).
- **Database Boundary:** Secrets are strictly forbidden from ordinary SQLite tables, plaintext configuration files, logs, diagnostic exports, and crash reports.
- **Headless / Fallback Behavior:** If no Secret Service daemon is available (e.g. CI environments), the backend requires explicit environment variables (`PDH_KEYRING_MOCK=1`) for integration tests, failing safely rather than falling back to unencrypted storage.

### Safe Repository Scanner & Parser Controls (Phase 5 Stage 5.2 CONFIRMED)
- **Strict Read-Only Guarantee:** The scanner uses `git2` and read-only file APIs. It executes 0 shell commands, 0 build scripts, and 0 package managers. No working tree or git config modifications are ever made.
- **Symlink Escape Rejection:** All paths are canonicalized against the approved repository root. Any symlinks resolving outside the root boundary (`!canonical_target.starts_with(&canonical_root)`) are rejected and skipped.
- **Traversal & Resource Limits:** Traversal is bounded to a maximum directory depth of 6, maximum individual file size of 512 KB, and maximum 10,000 files per scan.
- **Sensitive File Exclusion Allowlist:** Automatically excludes `.env*`, `id_rsa*`, `id_ed25519*`, `*.key`, `*.pem`, `*.p12`, `*.pfx`, `credentials.json`, `auth.json`, `.netrc`, `secrets.yaml/json/toml`, and dependency directories (`node_modules`, `target`, `vendor`, `.venv`).
- **Untrusted Input Invariant:** All repository content, README text, commit messages, and manifest files are treated as untrusted data. They are never interpreted as instructions to the AI assistant.
- **GitHub Read-Only API Integration:** GitHub integration uses unauthenticated public REST calls or a read-only PAT from OS Keyring. Tokens are never logged or exposed to the frontend. All requests are rate-limit aware.
-   Excessive Tauri privilege: minimal capabilities, typed Rust
    commands, narrow filesystem scopes, no arbitrary frontend shell.
-   Prompt injection: imported content is untrusted; allowlisted tools;
    schema validation; explicit confirmation.
-   Repository exposure: explicit folder allowlist, read-only, exclude
    secrets/.env/keys/build/cache; no cloud upload without consent.
-   Sync replay/impersonation: authenticated API, idempotency, versions
    and revocable tokens.
-   Surprise cost: no paid fallback; queue when free quota exhausted.

## AI boundaries

Private data blocked from cloud absent explicit consent. AI proposals
cannot mutate before confirmation. No model-generated shell commands. No
autonomous repository writes.

## Security tests

Non-allowlisted bot user cannot read/write; duplicate webhook is
idempotent; secrets absent from build/logs; prompt injection cannot
expand tools; AI cannot mutate without approval; scanner cannot write;
frontend cannot invoke arbitrary shell; private data blocked absent
consent; paid fallback impossible.
