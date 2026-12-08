import { test, expect } from "@playwright/test";

// Mock Tauri IPC responses with safe, synthetic in-memory fixtures
const mockIpcHandler = `
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      // console.log("[Mock IPC]", cmd, args);
      switch (cmd) {
        case "get_app_info":
          return {
            name: "personal-desktop-hub",
            version: "0.1.0",
            target_os: "linux",
            environment: "Arch Linux / KDE Plasma / Wayland (Playwright E2E)",
            timestamp: new Date().toISOString()
          };
        case "check_health":
          return {
            status: "healthy",
            db_connected: true,
            session_count: 42,
            message: "SQLite connection pool active in WAL mode"
          };
        case "get_database_status":
          return {
            path: "/tmp/mock_e2e_hub.db",
            session_count: 42,
            event_count: 128,
            metadata: {
              schema_version: "7",
              journal_mode: "wal",
              app_name: "personal-desktop-hub"
            }
          };
        case "list_session_events":
          return [
            { id: "ev_1", event_type: "startup", payload: "App initial load", created_at: new Date().toISOString() },
            { id: "ev_2", event_type: "navigation", payload: "Navigated to Dashboard", created_at: new Date().toISOString() }
          ];
        case "list_websites":
          return [
            {
              id: "ws_1",
              raw_url: "https://archlinux.org",
              normalized_url: "https://archlinux.org",
              title: "Arch Linux Home",
              description: "A lightweight and flexible Linux distribution",
              category_id: null,
              category_name: "Tech",
              is_favorite: true,
              is_archived: false,
              notes: "Main OS",
              tags: ["linux", "arch"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_website_categories":
          return [{ id: "cat_1", name: "Tech", created_at: new Date().toISOString() }];
        case "list_website_tags":
          return [{ id: "t_1", name: "linux", created_at: new Date().toISOString() }];
        case "list_games_cmd":
          return [
            {
              id: "g_1",
              title: "Portal 2",
              platforms: [],
              developer: "Valve",
              publisher: "Valve",
              release_year: 2011,
              remote_artwork_url: null,
              local_artwork_path: null,
              artwork_provider: "steam",
              status: "Completed",
              hours_played: 24.5,
              completion_percentage: 100,
              rating: 10,
              is_favorite: true,
              notes: "Classic puzzle shooter",
              tags: ["puzzle", "co-op"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_movies_cmd":
          return [
            {
              id: "m_1",
              title: "Inception",
              director: "Christopher Nolan",
              release_year: 2010,
              runtime_minutes: 148,
              genres: "Sci-Fi, Action",
              cast_summary: "Leonardo DiCaprio",
              status: "Watched",
              watched_date: "2024-01-01",
              rating: 9,
              is_favorite: true,
              is_top_ten: true,
              top_ten_category: "global",
              top_ten_rank: 1,
              notes: "Masterpiece",
              tags: ["sci-fi"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_series_cmd":
          return [
            {
              id: "s_1",
              title: "Severance",
              network: "Apple TV+",
              start_year: 2022,
              end_year: null,
              genres: "Sci-Fi, Thriller",
              status: "Watching",
              rating: 9,
              is_favorite: true,
              total_seasons: 1,
              total_episodes: 9,
              watched_episodes: 9,
              notes: "Brilliant",
              seasons: [],
              tags: ["mystery"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_anime_cmd":
          return [
            {
              id: "a_1",
              title: "Steins;Gate",
              romaji_title: "Steins;Gate",
              studio: "White Fox",
              format: "TV",
              season: "Spring",
              release_year: 2011,
              episodes_total: 24,
              episodes_watched: 24,
              status: "Completed",
              rating: 10,
              is_favorite: true,
              genres: "Sci-Fi, Thriller",
              notes: "El Psy Kongroo",
              tags: ["time-travel"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_books_cmd":
          return [
            {
              id: "b_1",
              title: "Dune",
              authors: "Frank Herbert",
              publisher: "Chilton Books",
              publication_year: 1965,
              isbn10: null,
              isbn13: null,
              remote_artwork_url: null,
              local_artwork_path: null,
              artwork_provider: "openlibrary",
              page_count: 412,
              current_page: 250,
              status: "Reading",
              rating: 9,
              is_favorite: true,
              started_at: "2024-01-01",
              finished_at: null,
              notes: "Epic",
              tags: ["sci-fi"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_projects_cmd":
          return [
            {
              id: "p_1",
              title: "Personal Desktop Hub",
              slug: "personal-desktop-hub",
              description: "Arch Linux desktop control center",
              category: "Desktop App",
              status: "active",
              priority: "high",
              progress_percentage: 95.0,
              tech_stack: "Rust, React, Tauri 2, SQLite",
              tags: ["rust", "tauri"],
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_ideas_cmd":
          return [
            {
              id: "id_1",
              title: "Automated dotfile backup widget",
              raw_input: "Widget to periodically snapshot ~/.config to local archive",
              summary: "Dotfile backup utility",
              status: "refined",
              is_favorite: false,
              created_at: new Date().toISOString(),
              updated_at: new Date().toISOString()
            }
          ];
        case "list_sync_inbox":
          return [
            {
              id: "inbox_1",
              source: "telegram",
              external_id: "tg_msg_99",
              payload: {
                raw_text: "Hacker News: https://news.ycombinator.com",
                detected_url: "https://news.ycombinator.com",
                command: "/website",
                telegram_message_id: 99
              },
              review_status: "pending_review",
              user_notes: "Read later",
              user_tags: "news",
              converted_entity_type: null,
              converted_entity_id: null,
              seq: 1,
              created_at: new Date().toISOString()
            }
          ];
        case "list_sync_conflicts":
          return [];
        case "get_sync_status":
          return {
            last_local_durable_seq: 142,
            last_cloud_confirmed_seq: 142,
            is_locked: false,
            pending_review_count: 1,
            total_inbox_count: 1
          };
        case "sync_now":
          return {
            status: "up_to_date",
            pulled_count: 0,
            inserted_count: 0,
            duplicates_count: 0,
            previous_watermark: 142,
            new_watermark: 142,
            pages_processed: 1,
            error_message: null
          };
        case "get_ai_platform_status_cmd":
          return {
            ollama_available: true,
            ollama_model: "qwen3.5:0.8b",
            ollama_memory_mb: 8192,
            ollama_memory_sufficient: true,
            cloud_provider_name: "Google Gemini (Free Tier)",
            cloud_quota_today: 15,
            cloud_quota_limit: 1500,
            cloud_quota_remaining: 1485,
            cloud_cost_inr: 0.0,
            providers: [
              { provider_name: "Local Ollama", available: true, is_local: true, detail: "qwen3.5:0.8b active" },
              { provider_name: "Cloud Gemini", available: true, is_local: false, detail: "Zero-cost simulation mode" }
            ]
          };
        case "get_credential_status":
          return {
            has_tmdb: false,
            has_steam: false,
            has_igdb: false,
            has_openrouter_api_key: false
          };
        case "get_openrouter_config_cmd":
          return {
            has_api_key: false,
            model: "openrouter/free",
            auto_sort_on_sync: true
          };
        case "list_collections_cmd":
          return [];
        case "list_repositories_cmd":
          return [];
        case "list_game_platforms_cmd":
          return [];
        default:
          return null;
      }
    }
  };
`;

test.describe("Personal Desktop Hub — Playwright E2E UI & Navigation Verification", () => {
  let consoleErrors: string[] = [];
  let externalRequests: string[] = [];

  test.beforeEach(async ({ page, context }) => {
    consoleErrors = [];
    externalRequests = [];

    // Capture browser console errors
    page.on("console", (msg) => {
      if (msg.type() === "error") {
        consoleErrors.push(msg.text());
      }
    });

    // Enforce strict local-only network routing: block any external network request
    await context.route("**/*", (route) => {
      const url = new URL(route.request().url());
      if (url.protocol !== "http:" && url.protocol !== "https:") {
        route.continue();
        return;
      }
      if (url.hostname !== "127.0.0.1" && url.hostname !== "localhost") {
        externalRequests.push(route.request().url());
        route.abort("blockedbyclient");
      } else {
        route.continue();
      }
    });

    // Inject mock IPC before page scripts load
    await page.addInitScript(mockIpcHandler);
  });

  test("1. App Startup: Shell, TopBar and Dashboard rendering", async ({ page }) => {
    await page.goto("/");

    // Verify Title & Shell elements
    await expect(page).toHaveTitle(/Personal Desktop Hub/i);
    await expect(page.locator("header")).toBeVisible();
    await expect(page.locator("aside")).toBeVisible();

    // Verify TopBar metrics
    await expect(page.locator("text=Local Ready").first()).toBeVisible();

    // Verify Dashboard configurable widgets
    await expect(page.locator("text=Storage").first()).toBeVisible();
    await expect(page.locator("text=Privacy").first()).toBeVisible();
    await expect(page.locator("text=System").first()).toBeVisible();
    await expect(page.locator("text=Sync").first()).toBeVisible();
  });

  test("2. Complete Navigation: Traverse all 10 domain routes via sidebar", async ({ page }) => {
    await page.goto("/");

    const routesToTest = [
      { name: "Games", to: "/games", title: "Games" },
      { name: "Movies", to: "/movies", title: "Movies" },
      { name: "Series", to: "/series", title: "Series" },
      { name: "Anime", to: "/anime", title: "Anime" },
      { name: "Books", to: "/books", title: "Books" },
      { name: "Websites", to: "/websites", title: "Websites" },
      { name: "Projects", to: "/projects", title: "Projects" },
      { name: "AI Assistant", to: "/ai", title: "AI Assistant" },
      { name: "Inbox", to: "/inbox", title: "Inbox" },
      { name: "Settings", to: "/settings", title: "Settings" },
    ];

    for (const route of routesToTest) {
      const navItem = page.locator(`aside a[href="#${route.to}"]`);
      await expect(navItem).toBeVisible();
      await navItem.click();

      // Verify route changed in hash
      await expect(page).toHaveURL(new RegExp(`#${route.to}`));

      // Verify TopBar title updates to exact route heading
      await expect(page.locator("header h2")).toHaveText(route.title);
    }
  });

  test("3. Command Palette: Launch modal from search bar and dismiss", async ({ page }) => {
    await page.goto("/");

    // Click Search / Command Palette trigger button in TopBar
    const searchTrigger = page.locator('button:has-text("Search...")');
    await expect(searchTrigger).toBeVisible();
    await searchTrigger.click();

    // Verify cmdk command dialog appears
    const palette = page.locator('[cmdk-root], [role="dialog"], input[placeholder*="Type a command"]');
    await expect(palette.first()).toBeVisible();

    // Press Escape to dismiss
    await page.keyboard.press("Escape");
    await expect(palette.first()).not.toBeVisible();
  });

  test("4. Capture Inbox: Interactive tab switching (Messages vs Sync Conflicts)", async ({ page }) => {
    await page.goto("#/inbox");

    await expect(page.locator("header h2")).toHaveText("Inbox");
    await expect(page.locator("text=Waiting:")).toBeVisible();
    await expect(page.locator('button:has-text("History")')).toBeVisible();

    // Verify presence of Telegram message card
    await expect(page.locator("text=Hacker News").first()).toBeVisible();

    // Click Sync Conflicts tab
    const conflictsTab = page.locator('button:has-text("Sync Conflicts")');
    await expect(conflictsTab).toBeVisible();
    await conflictsTab.click();
    await expect(page.locator("text=Zero Active Conflicts")).toBeVisible();
  });

  test("5. AI Assistant Page: Renders status, model cards, and quota", async ({ page }) => {
    await page.goto("#/ai");

    await expect(page.locator("header h2")).toHaveText("AI Assistant");
    await expect(page.locator("text=qwen3.5:0.8b").first()).toBeVisible();
    await expect(page.locator("text=Local AI (Ollama)").first()).toBeVisible();
    await expect(page.locator("text=Free Cloud AI").first()).toBeVisible();
    await expect(page.locator("text=₹0 / Month").first()).toBeVisible();
  });

  test("6. External Network Isolation Verification", async ({ page }) => {
    await page.goto("/");
    await page.goto("#/websites");
    await page.goto("#/ai");
    await page.goto("#/inbox");

    // Strictly ensure zero external network calls occurred
    expect(externalRequests).toEqual([]);
  });

  test("7. Zero Fatal Console Errors Check", async ({ page }) => {
    await page.goto("/");
    await page.goto("#/settings");

    // Filter out expected React dev warnings or mock preview info
    const criticalErrors = consoleErrors.filter(
      (err) =>
        !err.includes("favicon") &&
        !err.includes("Download the React DevTools") &&
        !err.includes("Tauri IPC call failed (running in browser preview)")
    );

    expect(criticalErrors).toEqual([]);
  });
});
