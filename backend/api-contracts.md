## Desktop Tauri IPC Commands (Phase 3 CONFIRMED)

The frontend communicates with Rust exclusively via typed Tauri IPC commands. Arbitrary shell execution and raw SQL are forbidden.

### Websites & Catalog Commands
- `list_websites(filter?: WebsiteFilterInput) -> Result<Vec<WebsiteRecord>, String>`
  - Filters by `category_id`, `is_favorite`, `search_query` (case-insensitive substring match against title, description, notes, and tags).
- `get_website(id: String) -> Result<Option<WebsiteRecord>, String>`
- `create_website(input: CreateWebsiteInput) -> Result<WebsiteRecord, String>`
  - Performs syntactic URL validation, URL normalization, duplicate URL check, tags auto-resolution, and atomic DB insertion.
- `update_website(id: String, input: UpdateWebsiteInput) -> Result<WebsiteRecord, String>`
- `delete_website(id: String) -> Result<bool, String>`
  - Atomically removes website record, associated tag joins, and persists a `deletion_tombstones` entry.
- `list_website_categories() -> Result<Vec<WebsiteCategoryRecord>, String>`
- `create_website_category(name: String, icon?: Option<String>) -> Result<WebsiteCategoryRecord, String>`
- `list_website_tags() -> Result<Vec<TagRecord>, String>`
- `open_website_url(url: String) -> Result<bool, String>`
  - Validates scheme is strictly `http` or `https` via `url::Url` parse before delegating to `tauri-plugin-opener`. Blocks `file://`, `javascript:`, or shell injection.
- `extract_website_preview(url: String) -> Result<WebsitePreviewOutput, String>`
  - Invokes `WebsiteMetadataProvider` trait (defaulting to offline `HeuristicMetadataProvider`) to provide instant title/favicon hints without external scraper dependencies.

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
