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

### Media Libraries & Credential Commands (Phase 4 CONFIRMED)

#### Keyring & Credential Security
- `get_credential_status() -> Result<CredentialStatus, String>`: Reports boolean configuration flags (`has_tmdb`, `has_igdb`) by querying the OS Keyring without returning the raw secrets.
- `set_provider_credential(key: String, secret: String) -> Result<(), String>`: Submits a sensitive API token across the validated IPC boundary to be stored directly in the OS Keyring (KDE Wallet / FreeDesktop Secret Service under service `com.personaldesktophub.app`).
- `delete_provider_credential(key: String) -> Result<(), String>`: Removes a credential from the OS Keyring.
*Security Policy:* Raw secrets are strictly write-only from the frontend perspective. They are never returned across IPC, stored in browser state, logged, or saved to SQLite.

#### Cross-Media Collections
- `list_collections_cmd() -> Result<Vec<CollectionRecord>, String>`: Lists all collections with dynamic item count.
- `create_collection_cmd(name: String, description?: Option<String>, icon?: Option<String>, color?: Option<String>) -> Result<CollectionRecord, String>`
- `update_collection_cmd(id: String, name?: Option<String>, description?: Option<String>, icon?: Option<String>, color?: Option<String>) -> Result<CollectionRecord, String>`
- `delete_collection_cmd(id: String) -> Result<bool, String>`
- `add_item_to_collection_cmd(collection_id: String, entity_type: String, entity_id: String, sort_order?: Option<i64>) -> Result<bool, String>`: Strict validation of `entity_type` allowlist and target item existence.
- `remove_item_from_collection_cmd(collection_id: String, entity_type: String, entity_id: String) -> Result<bool, String>`
- `list_collections_for_item_cmd(entity_type: String, entity_id: String) -> Result<Vec<String>, String>`

#### Games
- `list_games_cmd(filter?: Option<GameFilter>) -> Result<Vec<GameRecord>, String>`
- `get_game_cmd(id: String) -> Result<Option<GameRecord>, String>`
- `create_game_cmd(input: CreateGameInput) -> Result<GameRecord, String>`
- `update_game_cmd(input: UpdateGameInput) -> Result<GameRecord, String>`
- `delete_game_cmd(id: String) -> Result<bool, String>`
- `list_game_platforms_cmd() -> Result<Vec<PlatformRecord>, String>`

#### Movies
- `list_movies_cmd(filter?: Option<MovieFilter>) -> Result<Vec<MovieRecord>, String>`
- `get_movie_cmd(id: String) -> Result<Option<MovieRecord>, String>`
- `create_movie_cmd(input: CreateMovieInput) -> Result<MovieRecord, String>`
- `update_movie_cmd(input: UpdateMovieInput) -> Result<MovieRecord, String>`
- `delete_movie_cmd(id: String) -> Result<bool, String>`

#### Series
- `list_series_cmd(filter?: Option<SeriesFilter>) -> Result<Vec<SeriesRecord>, String>`
- `get_series_cmd(id: String) -> Result<Option<SeriesRecord>, String>`
- `create_series_cmd(input: CreateSeriesInput) -> Result<SeriesRecord, String>`
- `update_series_cmd(input: UpdateSeriesInput) -> Result<SeriesRecord, String>`
- `delete_series_cmd(id: String) -> Result<bool, String>`
- `add_series_season_cmd(series_id: String, season_number: i64, title?: Option<String>, episode_count: i64) -> Result<SeriesSeasonRecord, String>`: Automatically generates episode checklist items.
- `toggle_episode_watched_cmd(episode_id: String, is_watched: bool) -> Result<SeriesEpisodeRecord, String>`: Triggers SQLite counter recalculation.

#### Anime
- `list_anime_cmd(filter?: Option<AnimeFilter>) -> Result<Vec<AnimeRecord>, String>`
- `get_anime_cmd(id: String) -> Result<Option<AnimeRecord>, String>`
- `create_anime_cmd(input: CreateAnimeInput) -> Result<AnimeRecord, String>`
- `update_anime_cmd(input: UpdateAnimeInput) -> Result<AnimeRecord, String>`
- `delete_anime_cmd(id: String) -> Result<bool, String>`
- `increment_anime_episode_cmd(id: String) -> Result<AnimeRecord, String>`
- `search_anime_metadata_cmd(query: String) -> Result<Vec<AnimeMetadataItem>, String>`: AniList GraphQL zero-cost search.

#### Books
- `list_books_cmd(filter?: Option<BookFilter>) -> Result<Vec<BookRecord>, String>`
- `get_book_cmd(id: String) -> Result<Option<BookRecord>, String>`
- `create_book_cmd(input: CreateBookInput) -> Result<BookRecord, String>`
- `update_book_cmd(input: UpdateBookInput) -> Result<BookRecord, String>`
- `delete_book_cmd(id: String) -> Result<bool, String>`
- `search_book_metadata_cmd(query: String) -> Result<Vec<BookMetadataItem>, String>`: Open Library REST zero-cost search.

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
