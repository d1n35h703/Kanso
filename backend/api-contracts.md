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

### Projects & Ideas Intelligence Engine Commands (Phase 5 CONFIRMED - Stage 5.1)

#### Projects
- `list_projects_cmd(filter?: Option<ProjectFilter>) -> Result<Vec<ProjectRecord>, String>`: Lists projects filtered by status, category, priority, favorite flag, search query, or tag.
- `get_project_cmd(id: String) -> Result<Option<ProjectDetailRecord>, String>`: Returns full composite detail record including project metadata, milestones, tasks, notes, links, and tags.
- `create_project_cmd(input: CreateProjectInput) -> Result<ProjectRecord, String>`: Validates title, category, priority, status, auto-generates non-colliding slug, and links tags transactionally.
- `update_project_cmd(input: UpdateProjectInput) -> Result<ProjectRecord, String>`: Updates project fields, maintains unique slug, and synchronizes tags.
- `delete_project_cmd(id: String) -> Result<bool, String>`: Cascades deletion to child milestones, tasks, notes, links, tags, cleans up collections, and writes tombstone.

#### Milestones
- `list_project_milestones_cmd(project_id: String) -> Result<Vec<ProjectMilestoneRecord>, String>`: Lists milestones with isolated progress percentage calculated from milestone-specific tasks.
- `create_project_milestone_cmd(input: CreateMilestoneInput) -> Result<ProjectMilestoneRecord, String>`: Creates a milestone linked to a project.
- `update_project_milestone_cmd(input: UpdateMilestoneInput) -> Result<ProjectMilestoneRecord, String>`: Updates milestone title, target date, sort order, and status.
- `delete_project_milestone_cmd(milestone_id: String) -> Result<bool, String>`: Removes milestone and cleanly disassociates child tasks (`milestone_id SET NULL`).

#### Tasks
- `list_project_tasks_cmd(project_id: String) -> Result<Vec<ProjectTaskRecord>, String>`: Lists all project tasks.
- `create_project_task_cmd(input: CreateTaskInput) -> Result<ProjectTaskRecord, String>`: Inserts a task and triggers database-level project progress recalculation.
- `update_project_task_cmd(input: UpdateTaskInput) -> Result<ProjectTaskRecord, String>`: Updates task fields; status changes trigger project progress recalculation.
- `toggle_project_task_cmd(task_id: String, is_done: bool) -> Result<ProjectTaskRecord, String>`: Quick toggle helper between `done` and `todo`/`in_progress`.
- `delete_project_task_cmd(task_id: String) -> Result<bool, String>`: Removes task, records task tombstone, and triggers project progress recalculation.

#### Notes & Links
- `list_project_notes_cmd(project_id: String) -> Result<Vec<ProjectNoteRecord>, String>`: Lists documentation notes for a project.
- `create_project_note_cmd(input: CreateNoteInput) -> Result<ProjectNoteRecord, String>`: Inserts note with validated `note_type`.
- `update_project_note_cmd(input: UpdateNoteInput) -> Result<ProjectNoteRecord, String>`: Updates note content.
- `delete_project_note_cmd(note_id: String) -> Result<bool, String>`: Deletes note record.
- `list_project_links_cmd(project_id: String) -> Result<Vec<ProjectLinkRecord>, String>`: Lists resource links for a project.
- `create_project_link_cmd(input: CreateLinkInput) -> Result<ProjectLinkRecord, String>`: Inserts resource link with validated `link_type`.
- `delete_project_link_cmd(link_id: String) -> Result<bool, String>`: Deletes resource link.

### Repository Intelligence & Scanning Commands (Phase 5 CONFIRMED - Stage 5.2)

#### Repositories
- `register_repository_cmd(input: RegisterRepositoryInput) -> Result<RepositoryRecord, String>`: Registers a local repository (validating Git existence and canonicalizing path) or a GitHub repository (`owner/repo`), optionally linking it to a project.
- `get_repository_cmd(id: String) -> Result<Option<RepositoryRecord>, String>`: Retrieves repository details by ID.
- `list_repositories_cmd() -> Result<Vec<RepositoryRecord>, String>`: Lists all registered repositories.
- `delete_repository_cmd(id: String) -> Result<bool, String>`: Deletes repository and cascades deletion of scan history, findings, and proposals.
- `link_project_repository_cmd(project_id: String, repository_id: String, relationship_type?: Option<String>) -> Result<bool, String>`: Links a repository to a project.
- `unlink_project_repository_cmd(project_id: String, repository_id: String) -> Result<bool, String>`: Unlinks a repository from a project.
- `list_project_repositories_cmd(project_id: String) -> Result<Vec<RepositoryRecord>, String>`: Lists all repositories associated with a project.

#### Scanning & Intelligence Execution
- `scan_local_repository_cmd(repository_id: String) -> Result<RepositoryScanRecord, String>`: Executes safe, read-only inspection of a registered local Git repository. Discovers languages, frameworks, 8 manifest formats (`package.json`, `Cargo.toml`, `pyproject.toml`, `requirements.txt`, `go.mod`, `pom.xml`, `Gemfile`, `composer.json`), README excerpt, and recent commits. Generates findings and pending project profile proposals.
- `scan_github_repository_cmd(repository_id: String) -> Result<RepositoryScanRecord, String>`: Executes rate-limit-aware read-only REST inspection of a connected GitHub repository using optional OS Keyring PAT.
- `check_and_run_due_scans_cmd() -> Result<usize, String>`: Scans repositories whose last scan was > 24 hours ago or never scanned. Returns the count of processed scans.
- `list_repository_scans_cmd(repository_id: String) -> Result<Vec<RepositoryScanRecord>, String>`: Returns historical scan records for a repository.
- `list_repository_findings_cmd(repository_id: String) -> Result<Vec<RepositoryFindingRecord>, String>`: Returns granular findings (tech stack, documentation, architecture) for a repository.
- `list_profile_proposals_cmd(project_id?: Option<String>, repository_id?: Option<String>) -> Result<Vec<ProfileProposalRecord>, String>`: Returns profile update proposals in pending, approved, or rejected states.
- `review_profile_proposal_cmd(proposal_id: String, approved: bool) -> Result<ProfileProposalRecord, String>`: Approves or rejects a proposal (preview-first intelligence pattern).

#### GitHub OS Keyring PAT Commands
- `set_github_pat_cmd(token: String) -> Result<(), String>`: Stores GitHub Personal Access Token in the OS Keyring.
- `get_github_pat_status_cmd() -> Result<bool, String>`: Returns whether a GitHub PAT is configured without leaking the secret.
- `delete_github_pat_cmd() -> Result<(), String>`: Deletes the GitHub PAT from the OS Keyring.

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
