# External Provider Strategy

## Principles

Provider adapters isolate vendor APIs. Prefer official/documented APIs.
Manual entry fallback always exists. Cache metadata/artwork, store
external IDs and retrieval timestamps, handle rate limits/schema
changes/outages, and never make app unusable when provider fails.

## Candidates to evaluate

-   Movies/series: TMDB.
-   Anime: AniList.
-   Books: Google Books, Open Library.
-   Games: IGDB, Steam.
-   Steam achievements: Steam Web API.
-   PlayStation trophies: restricted/unofficial access risk; optional
    and fragile.
-   GitHub: GitHub API/App with minimum read-only scopes.

Candidates are not finalized. Research current API access, terms, keys,
quotas, attribution and policy before implementation.

## Pipeline

Input → provider search → candidate list → user preview/select/correct →
normalized metadata + external ID + provenance → local artwork cache.

## Fallback

Cached metadata and manual entry remain available. Indicate cache age
where relevant. Artwork uses managed local storage, MIME/size
validation, placeholders and manual correction.
