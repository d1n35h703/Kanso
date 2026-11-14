# Synchronization Architecture

## Pattern

Use operation outbox/inbox. Desktop saves a domain change and outbox
operation in one SQLite transaction. Sync worker uploads idempotently,
receives acknowledgements/remote cursor, applies remote changes
transactionally and advances cursor only after successful apply. Cloud
persists Telegram updates and approval/edit operations before
processing.

## Versioning

Each replicated record has stable ID, version/concurrency token, updated
timestamp, origin device and tombstone state. Do not use timestamps
alone for conflict resolution.

## Conflict policy --- CONFIRMED

Preserve both versions, show field-level differences, let owner choose
local/cloud or combine manually, record resolution. No silent
last-write-wins. Initial implementation should surface conflicts even
for non-overlapping edits until safe merge semantics are agreed.

## Retry

Retry transient failures with exponential backoff and jitter. Permanent
validation failures require user action. Quota exhaustion defers, not
discards.

## Delete

Use tombstones until replicas acknowledge or safe retention policy is
defined. Confirm destructive deletion.

## UX

Show online/offline, last successful sync, pending count, active sync,
failed items and conflicts. Allow manual retry. Automatic sync at
startup, periodically and after important changes.

## Open

Device identity, auth refresh, batch limits, cursor retention, exact
interval, conflict UI and server schema.
