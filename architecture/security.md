# Security Architecture

## Assets

Personal library, projects, notes, source code, Telegram token, cloud
keys, GitHub authorization, local DB, backups and sync credentials.

## Threats and controls

-   Unauthorized Telegram user: strict numeric ID allowlist, validate
    every update before data access.
-   Token/key leakage: secrets server-side or OS secure storage; never
    frontend bundle, source control or logs.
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
