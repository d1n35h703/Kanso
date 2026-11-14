# API Contracts --- Initial Proposal

This is an initial contract outline, not final OpenAPI.

## Conventions

HTTPS; `/api/v1`; JSON; stable IDs; UTC ISO timestamps; schema versions;
idempotency keys for mutations; cursor pagination; authenticated owner
endpoints; structured errors with code/message/retryable/correlation_id.
Never expose bot token/provider keys.

## Proposed routes

-   `POST /webhooks/telegram` --- validate allowlist and persist update
    idempotently before acknowledging.
-   `GET /api/v1/captures?status=&cursor=`
-   `GET /api/v1/captures/{id}`
-   `PATCH /api/v1/captures/{id}`
-   `POST /api/v1/captures/{id}/approve`
-   `POST /api/v1/captures/{id}/reject`
-   `POST /api/v1/captures/{id}/retry`
-   `POST /api/v1/sync/push`
-   `GET /api/v1/sync/pull?cursor=`
-   `POST /api/v1/sync/ack`
-   `POST /api/v1/sync/conflicts/{id}/resolve`
-   Project CRUD and scan routes under `/api/v1/projects`.
-   AI jobs under `/api/v1/ai/jobs`.

Exact schemas, authentication, rate limits, payload limits and webhook
verification must be finalized before implementation. Quota exhaustion
returns deferred/queued state. Do not acknowledge webhook success if
durable persistence failed.
