# Telegram Bot Integration

## Purpose and security

Phone-first remote capture while desktop is off. Only configured numeric
Telegram user ID is authorized; reject all others before exposing data.
Bot token is cloud-side secret. Treat all input as untrusted.

## Commands

`/movie`, `/series`, `/anime`, `/book`, `/game`, `/web`, `/project`,
`/idea`, `/inbox`, `/projects`, `/stats`, `/help`, `/undo`.

## Capture

Support command + URL and automatic URL detection. Persist raw update
and submission before extraction/AI. Use update ID/idempotency to avoid
duplicates. `/web` handles general articles/sites and Instagram reel
links.

## Approval

Preview detected type, title, artwork if available, source URL,
extracted fields, uncertain/missing fields and approve/edit/reject/retry
actions. Review available in Telegram and desktop.

## Extraction

Prefer official APIs and permitted public metadata. Do not bypass access
controls or rely on unofficial scraping. Preserve URL if
Instagram/source is inaccessible; ask for forwarded media, caption or
transcript. Never fabricate metadata.

## Reliability

Handle webhook retries, duplicate updates, API errors, attachment limits
and message formatting. Telegram update retention is limited, so backend
persistence must be immediate. Desktop approval/edit status syncs back
to Telegram and vice versa.
