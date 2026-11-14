# Data Architecture

## Data classes

Library entities; projects/tasks/milestones/ideas; raw
captures/extractions/approvals; AI conversations/jobs/proposals; sync
operations/conflicts/tombstones; provider identities/cache; repository
scans/findings; audit events.

## Identity and provenance

Use stable UUID/ULID-style IDs, not title or URL as primary key. Store
external provider IDs separately. Preserve exact original URL and
normalized URL separately. Imported records preserve source, capture
time, raw text where appropriate, extraction version, confidence/missing
fields and approval history.

## Lifecycle

Capture → durable inbox → extraction pending/partial/complete → review
proposal → approved/rejected/archived → synced library record. Failures
remain visible and retryable.

## Suggested entities

library_item, media_detail, website, collection, tag, project,
project_task, project_milestone, project_note, project_link, idea,
capture_submission, capture_attachment, approval, ai_conversation,
ai_message, ai_task, ai_proposal, repository_connection,
repository_scan, repository_finding, sync_outbox, sync_cursor,
sync_conflict, deletion_tombstone, audit_event.

## Retention

Cloud retention until explicit owner deletion. Deletion propagates
through tombstones. Whether minimal security audit metadata survives
content deletion is OPEN.

## Data minimization

Do not store secrets or unnecessary personal data. Do not log full
private notes or source code. Keep raw capture separate from normalized
approved record.
