use personal_desktop_hub_lib::metadata::artwork::{ArtworkDownloader, ImageFormat};
use personal_desktop_hub_lib::metadata::steam::SteamService;
use personal_desktop_hub_lib::metadata::tmdb::TmdbService;
use personal_desktop_hub_lib::metadata::{search_anilist_with_url, search_openlibrary_with_url};
use std::fs;
use std::time::Duration;
use tempfile::TempDir;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_phase10_tmdb_movies_and_series_adapter_with_caching() {
    let mock_server = MockServer::start().await;
    let base_url = mock_server.uri();

    // 1. Mock Movie Search
    Mock::given(method("GET"))
        .and(path("/3/search/movie"))
        .and(query_param("query", "Inception"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "results": [
                {
                    "id": 27205,
                    "title": "Inception",
                    "original_title": "Inception",
                    "release_date": "2010-07-15",
                    "overview": "Cobb steals information from targets within their subconscious.",
                    "poster_path": "/ljsZTbVsrQSqZgWeep2B1QiDKuh.jpg",
                    "vote_average": 8.4
                }
            ]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let movies = TmdbService::search_movies_with_options(&base_url, "mock_tmdb_key", "Inception")
        .await
        .expect("TMDB movie search should succeed");

    assert_eq!(movies.len(), 1);
    assert_eq!(movies[0].title, "Inception");
    assert_eq!(movies[0].release_year, Some(2010));
    assert_eq!(movies[0].tmdb_id, 27205);
    assert_eq!(
        movies[0].remote_artwork_url.as_deref(),
        Some("https://image.tmdb.org/t/p/w500/ljsZTbVsrQSqZgWeep2B1QiDKuh.jpg")
    );

    // Verify cache: second query should hit cache with no network call
    let cached_movies =
        TmdbService::search_movies_with_options(&base_url, "mock_tmdb_key", "Inception")
            .await
            .expect("Cached movie search should succeed");
    assert_eq!(cached_movies.len(), 1);
    assert_eq!(cached_movies[0].title, "Inception");

    // 2. Mock Series Search (wait 300ms to clear TMDB 250ms client-side rate limit guard)
    tokio::time::sleep(Duration::from_millis(300)).await;

    Mock::given(method("GET"))
        .and(path("/3/search/tv"))
        .and(query_param("query", "Severance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "results": [
                {
                    "id": 93405,
                    "name": "Severance",
                    "original_name": "Severance",
                    "first_air_date": "2022-02-18",
                    "overview": "Mark leads a team of office workers whose memories have been surgically divided.",
                    "poster_path": "/jtlCkwvvy9r5g6sZlV5a6D0N8.jpg",
                    "vote_average": 8.5
                }
            ]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let series = TmdbService::search_series_with_options(&base_url, "mock_tmdb_key", "Severance")
        .await
        .expect("TMDB series search should succeed");

    assert_eq!(series.len(), 1);
    assert_eq!(series[0].title, "Severance");
    assert_eq!(series[0].first_air_year, Some(2022));
    assert_eq!(series[0].tmdb_id, 93405);

    // 3. Mock Rate Limit Handling (HTTP 429) (wait 300ms to clear local guard so wiremock receives request)
    tokio::time::sleep(Duration::from_millis(300)).await;

    Mock::given(method("GET"))
        .and(path("/3/search/movie"))
        .and(query_param("query", "ThrottledQuery"))
        .respond_with(ResponseTemplate::new(429))
        .mount(&mock_server)
        .await;

    let throttled_res =
        TmdbService::search_movies_with_options(&base_url, "mock_tmdb_key", "ThrottledQuery").await;
    assert!(throttled_res.is_err());
    assert!(throttled_res
        .err()
        .unwrap()
        .to_string()
        .contains("rate limit"));
}

#[tokio::test]
async fn test_phase10_steam_store_adapter_with_caching() {
    let mock_server = MockServer::start().await;
    let base_url = mock_server.uri();

    Mock::given(method("GET"))
        .and(path("/api/storesearch/"))
        .and(query_param("term", "Portal 2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "total": 1,
            "items": [
                {
                    "id": 620,
                    "name": "Portal 2",
                    "tiny_image": "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/620/capsule_sm_120.jpg"
                }
            ]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let games = SteamService::search_games_with_options(&base_url, "Portal 2")
        .await
        .expect("Steam game search should succeed");

    assert_eq!(games.len(), 1);
    assert_eq!(games[0].title, "Portal 2");
    assert_eq!(games[0].steam_appid, 620);
    assert_eq!(
        games[0].remote_artwork_url.as_deref(),
        Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/620/header.jpg")
    );

    // Verify cache hit
    let cached_games = SteamService::search_games_with_options(&base_url, "Portal 2")
        .await
        .expect("Cached Steam search should succeed");
    assert_eq!(cached_games.len(), 1);
}

#[tokio::test]
async fn test_phase10_anilist_graphql_adapter_with_caching() {
    let mock_server = MockServer::start().await;
    let endpoint = format!("{}/graphql", mock_server.uri());

    Mock::given(method("POST"))
        .and(path("/graphql"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": {
                "Page": {
                    "media": [
                        {
                            "title": {
                                "romaji": "Steins;Gate",
                                "english": "Steins;Gate",
                                "native": "STEINS;GATE"
                            },
                            "coverImage": {
                                "large": "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx9253-7pdcVzQSkpKq.png"
                            },
                            "format": "TV",
                            "season": "SPRING",
                            "seasonYear": 2011,
                            "episodes": 24,
                            "genres": ["Drama", "Sci-Fi", "Thriller"],
                            "studios": {
                                "nodes": [{ "name": "White Fox" }]
                            },
                            "description": "The self-proclaimed mad scientist Rintarou Okabe accidentally invents a time machine."
                        }
                    ]
                }
            }
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let anime = search_anilist_with_url(&endpoint, "Steins;Gate")
        .await
        .expect("AniList search should succeed");

    assert_eq!(anime.len(), 1);
    assert_eq!(anime[0].title, "Steins;Gate");
    assert_eq!(anime[0].release_year, Some(2011));
    assert_eq!(anime[0].studio.as_deref(), Some("White Fox"));
    assert_eq!(anime[0].episodes_total, Some(24));

    // Verify cache hit
    let cached_anime = search_anilist_with_url(&endpoint, "Steins;Gate")
        .await
        .expect("Cached AniList search should succeed");
    assert_eq!(cached_anime.len(), 1);
}

#[tokio::test]
async fn test_phase10_openlibrary_search_adapter_with_caching() {
    let mock_server = MockServer::start().await;
    let base_url = mock_server.uri();

    Mock::given(method("GET"))
        .and(path("/search.json"))
        .and(query_param("q", "Dune"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "docs": [
                {
                    "title": "Dune",
                    "subtitle": "Chronicles of Dune",
                    "author_name": ["Frank Herbert"],
                    "publisher": ["Chilton Books"],
                    "first_publish_year": 1965,
                    "number_of_pages_median": 412,
                    "isbn": ["0441172717", "9780441172719"],
                    "cover_i": 8234567
                }
            ]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let books = search_openlibrary_with_url(&base_url, "Dune")
        .await
        .expect("Open Library search should succeed");

    assert_eq!(books.len(), 1);
    assert_eq!(books[0].title, "Dune");
    assert_eq!(books[0].authors, "Frank Herbert");
    assert_eq!(books[0].publication_year, Some(1965));
    assert_eq!(books[0].isbn10.as_deref(), Some("0441172717"));
    assert_eq!(
        books[0].remote_artwork_url.as_deref(),
        Some("https://covers.openlibrary.org/b/id/8234567-L.jpg")
    );

    // Verify cache hit
    let cached_books = search_openlibrary_with_url(&base_url, "Dune")
        .await
        .expect("Cached Open Library search should succeed");
    assert_eq!(cached_books.len(), 1);
}

#[tokio::test]
async fn test_phase10_artwork_downloader_security_validation_and_caching() {
    let temp_dir = TempDir::new().unwrap();
    let cache_dir = temp_dir.path().join("artwork");

    // 1. Security check: Insecure HTTP protocol rejected
    let insecure_res = ArtworkDownloader::validate_url("http://image.tmdb.org/pic.jpg", false);
    assert!(insecure_res.is_err());
    assert!(insecure_res.err().unwrap().to_string().contains("HTTPS"));

    // 2. Security check: Non-allowlisted host rejected
    let untrusted_res = ArtworkDownloader::validate_url("https://malicious-cdn.org/pic.jpg", false);
    assert!(untrusted_res.is_err());
    assert!(untrusted_res
        .err()
        .unwrap()
        .to_string()
        .contains("approved provider CDN allowlist"));

    // 3. Security check: Magic Byte Verification rejects fake/malicious images
    let fake_html_payload = b"<!DOCTYPE html><html><body><h1>Fake Image</h1></body></html>";
    let fake_check = ArtworkDownloader::detect_format_from_bytes(fake_html_payload);
    assert!(fake_check.is_err());
    assert!(fake_check
        .err()
        .unwrap()
        .to_string()
        .contains("magic bytes"));

    // 4. Magic bytes verification for genuine image formats
    let valid_jpeg = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01,
    ];
    assert_eq!(
        ArtworkDownloader::detect_format_from_bytes(valid_jpeg).unwrap(),
        ImageFormat::Jpeg
    );

    let valid_png = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D,
    ];
    assert_eq!(
        ArtworkDownloader::detect_format_from_bytes(valid_png).unwrap(),
        ImageFormat::Png
    );

    let valid_webp = b"RIFF\x14\x00\x00\x00WEBPVP8 \x08\x00\x00\x00";
    assert_eq!(
        ArtworkDownloader::detect_format_from_bytes(valid_webp).unwrap(),
        ImageFormat::Webp
    );

    // 5. End-to-end download, validation, and content-addressed disk caching (Wiremock Mocked)
    let mock_server = MockServer::start().await;
    let image_bytes = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52,
    ];

    Mock::given(method("GET"))
        .and(path("/artwork/test-cover.png"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_bytes(image_bytes)
                .insert_header("content-type", "image/png"),
        )
        .expect(1)
        .mount(&mock_server)
        .await;

    let target_url = format!("{}/artwork/test-cover.png", mock_server.uri());

    let (rel_path, abs_path) = ArtworkDownloader::download_and_cache(&target_url, &cache_dir, true)
        .await
        .expect("Artwork download and cache should succeed");

    assert!(rel_path.starts_with("artwork/"));
    assert!(rel_path.ends_with(".png"));
    assert!(abs_path.exists());
    let saved_bytes = fs::read(&abs_path).unwrap();
    assert_eq!(saved_bytes.len(), 16);

    // 6. Idempotency test: second call for already-cached artwork reuses file
    let (rel_path_2, abs_path_2) =
        ArtworkDownloader::download_and_cache(&target_url, &cache_dir, true)
            .await
            .expect("Idempotent cached artwork should succeed");
    assert_eq!(rel_path, rel_path_2);
    assert_eq!(abs_path, abs_path_2);
}
