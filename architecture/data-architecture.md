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

## Catalog Architecture Pattern (Phase 3 CONFIRMED)

Rather than forcing heterogeneous media into one bloated polymorphic table, the catalog pattern uses **Domain-Specific Entity Tables** with shared architectural conventions:
1. **Identity & Lifecycle:** Every entity uses a client-generated UUID v4 as its primary key (`id TEXT PRIMARY KEY`). Lifecycle timestamps are tracked in UTC ISO-8601 (`created_at`, `updated_at`).
2. **Category & Classification:** Domain-specific category tables (e.g. `website_categories`) allowing predefined system presets and user-created custom categories.
3. **Normalized Tagging:** Global `tags` dictionary with domain join tables (`website_tags`) ensuring tags are normalized, deduplicated, and efficiently indexed.
4. **Soft Deletions & Sync Tombstones:** Deletion creates a `deletion_tombstones` record capturing `entity_id`, `entity_type`, and `deleted_at`. Hard removal from domain tables is transactionally paired with the tombstone to support local-first synchronization and conflict resolution.
5. **URL Normalization & Deduplication:** URLs undergo syntactic validation and strict canonicalization (lowercase scheme/host, trailing slash stripping on root paths, query parameter preservation). Uniqueness constraints prevent accidental duplicate cataloging.
6. **Provider-Agnostic Enrichment:** Extensible metadata enrichment interface (`WebsiteMetadataProvider`) prioritizing offline/local heuristics with zero cloud cost and graceful manual fallback.
7. **Artwork Separation & Resilience (Phase 4 CONFIRMED):** All media schemas separate `remote_artwork_url` (CDN/provider source), `local_artwork_path` (cached relative path in `$XDG_DATA_HOME/com.personaldesktophub.app/artwork/`), and `artwork_provider` (`'manual'`, `'tmdb'`, `'anilist'`, etc.). Manual library management and display never fails when network or artwork is absent.
8. **Polymorphic Collection Integrity (Phase 4 CONFIRMED):** Cross-media collections (`collections`, `collection_items`) use a strict Rust validation boundary and defense-in-depth DB triggers to guarantee that `(entity_type, entity_id)` references valid, existing entities and automatically cascade on entity deletion.

## Retention

Cloud retention until explicit owner deletion. Deletion propagates
through tombstones. Whether minimal security audit metadata survives
content deletion is OPEN.

## Data minimization

Do not store secrets or unnecessary personal data. Do not log full
private notes or source code. Keep raw capture separate from normalized
approved record.
