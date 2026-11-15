import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import { GamesPage } from "../pages/GamesPage";
import { MoviesPage } from "../pages/MoviesPage";
import { SeriesPage } from "../pages/SeriesPage";
import { AnimePage } from "../pages/AnimePage";
import { BooksPage } from "../pages/BooksPage";
import { CollectionModal } from "../components/media/CollectionModal";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

const mockPlatforms = [
  { id: "steam", name: "Steam", slug: "steam", icon: "steam" },
  { id: "pc", name: "PC", slug: "pc", icon: "monitor" },
];

const mockGames = [
  {
    id: "game-1",
    title: "Elden Ring",
    remote_artwork_url: null,
    local_artwork_path: null,
    artwork_provider: "manual",
    developer: "FromSoftware",
    publisher: "Bandai Namco",
    release_year: 2022,
    status: "Playing",
    completion_percentage: 65,
    hours_played: 120.5,
    rating: 10,
    is_favorite: true,
    notes: "FromSoftware masterpiece",
    platforms: mockPlatforms,
    tags: ["goty", "souls"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockMovies = [
  {
    id: "movie-1",
    title: "Interstellar",
    remote_artwork_url: null,
    local_artwork_path: null,
    remote_backdrop_url: null,
    local_backdrop_path: null,
    artwork_provider: "manual",
    director: "Christopher Nolan",
    release_year: 2014,
    runtime_minutes: 169,
    genres: "Sci-Fi, Adventure",
    cast_summary: "Matthew McConaughey, Anne Hathaway",
    status: "Watched",
    watched_date: "2026-11-15",
    rating: 10,
    is_favorite: true,
    is_top_ten: true,
    top_ten_category: "global",
    top_ten_rank: 1,
    notes: "Outstanding soundtrack and visuals",
    tags: ["sci-fi", "nolan"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockSeries = [
  {
    id: "series-1",
    title: "Breaking Bad",
    remote_artwork_url: null,
    local_artwork_path: null,
    remote_backdrop_url: null,
    local_backdrop_path: null,
    artwork_provider: "manual",
    network: "AMC",
    start_year: 2008,
    end_year: 2013,
    genres: "Crime, Drama",
    status: "Completed",
    rating: 10,
    is_favorite: true,
    total_seasons: 1,
    total_episodes: 2,
    watched_episodes: 1,
    notes: "Classic television",
    seasons: [
      {
        id: "season-1",
        series_id: "series-1",
        season_number: 1,
        title: "Season 1",
        episode_count: 2,
        episodes: [
          {
            id: "ep-1",
            series_id: "series-1",
            season_id: "season-1",
            episode_number: 1,
            title: "Pilot",
            air_date: "2008-01-20",
            is_watched: true,
            watched_at: "2026-11-15T00:00:00Z",
          },
          {
            id: "ep-2",
            series_id: "series-1",
            season_id: "season-1",
            episode_number: 2,
            title: "Cat's in the Bag...",
            air_date: "2008-01-27",
            is_watched: false,
            watched_at: null,
          },
        ],
      },
    ],
    tags: ["drama"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockAnime = [
  {
    id: "anime-1",
    title: "Steins;Gate",
    romaji_title: "Steins;Gate",
    english_title: "Steins;Gate",
    native_title: "シュタインズ・ゲート",
    remote_artwork_url: null,
    local_artwork_path: null,
    artwork_provider: "manual",
    studio: "White Fox",
    format: "TV",
    season: "Spring",
    release_year: 2011,
    episodes_total: 24,
    episodes_watched: 12,
    status: "Watching",
    rating: 10,
    is_favorite: true,
    genres: "Sci-Fi, Thriller",
    notes: "El Psy Kongroo",
    tags: ["time-travel", "masterpiece"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockBooks = [
  {
    id: "book-1",
    title: "Clean Code",
    subtitle: "A Handbook of Agile Software Craftsmanship",
    authors: "Robert C. Martin",
    publisher: "Prentice Hall",
    publication_year: 2008,
    isbn10: "0132350882",
    isbn13: "9780132350884",
    remote_artwork_url: null,
    local_artwork_path: null,
    artwork_provider: "manual",
    page_count: 464,
    current_page: 232,
    status: "Reading",
    rating: 9,
    is_favorite: true,
    started_at: "2026-11-01",
    finished_at: null,
    notes: "Meaningful names and functions chapters",
    tags: ["software", "clean-code"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockCollections = [
  {
    id: "col-1",
    name: "All-Time Favorites",
    description: "Curated list across all media",
    color: "#d98b48",
    icon: "star",
    item_count: 5,
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

describe("Personal Desktop Hub - Phase 4 Media Libraries", () => {
  beforeEach(() => {
    vi.clearAllMocks();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      // Games
      if (cmd === "list_games_cmd") return Promise.resolve(mockGames);
      if (cmd === "list_game_platforms_cmd") return Promise.resolve(mockPlatforms);
      if (cmd === "create_game_cmd") return Promise.resolve(mockGames[0]);
      if (cmd === "update_game_cmd") return Promise.resolve(mockGames[0]);
      if (cmd === "delete_game_cmd") return Promise.resolve(true);

      // Movies
      if (cmd === "list_movies_cmd") return Promise.resolve(mockMovies);
      if (cmd === "create_movie_cmd") return Promise.resolve(mockMovies[0]);
      if (cmd === "update_movie_cmd") return Promise.resolve(mockMovies[0]);
      if (cmd === "delete_movie_cmd") return Promise.resolve(true);

      // Series
      if (cmd === "list_series_cmd") return Promise.resolve(mockSeries);
      if (cmd === "create_series_cmd") return Promise.resolve(mockSeries[0]);
      if (cmd === "update_series_cmd") return Promise.resolve(mockSeries[0]);
      if (cmd === "delete_series_cmd") return Promise.resolve(true);
      if (cmd === "toggle_episode_watched_cmd") return Promise.resolve(mockSeries[0].seasons[0].episodes[0]);

      // Anime
      if (cmd === "list_anime_cmd") return Promise.resolve(mockAnime);
      if (cmd === "create_anime_cmd") return Promise.resolve(mockAnime[0]);
      if (cmd === "update_anime_cmd") return Promise.resolve(mockAnime[0]);
      if (cmd === "delete_anime_cmd") return Promise.resolve(true);
      if (cmd === "increment_anime_episode_cmd") return Promise.resolve({ ...mockAnime[0], episodes_watched: 13 });

      // Books
      if (cmd === "list_books_cmd") return Promise.resolve(mockBooks);
      if (cmd === "create_book_cmd") return Promise.resolve(mockBooks[0]);
      if (cmd === "update_book_cmd") return Promise.resolve(mockBooks[0]);
      if (cmd === "delete_book_cmd") return Promise.resolve(true);

      // Collections
      if (cmd === "list_collections_cmd") return Promise.resolve(mockCollections);
      if (cmd === "list_collections_for_item_cmd") return Promise.resolve([]);
      if (cmd === "add_item_to_collection_cmd") return Promise.resolve(true);
      if (cmd === "remove_item_from_collection_cmd") return Promise.resolve(true);

      return Promise.resolve(null);
    });
  });

  // 1. Games Module Tests
  it("renders GamesPage with catalog data and platform badges", async () => {
    render(<GamesPage />);

    await waitFor(() => {
      expect(screen.getAllByText("Elden Ring")[0]).toBeInTheDocument();
      expect(screen.getAllByText("Playing").length).toBeGreaterThan(0);
      expect(screen.getByText("FromSoftware")).toBeInTheDocument();
      expect(screen.getByText(/120.5h/i)).toBeInTheDocument();
      expect(screen.getAllByText("Steam").length).toBeGreaterThan(0);
    });
  });

  // 2. Movies Module Tests
  it("renders MoviesPage with Top 10 rank indicator and director info", async () => {
    render(<MoviesPage />);

    await waitFor(() => {
      expect(screen.getAllByText("Interstellar")[0]).toBeInTheDocument();
      expect(screen.getByText("Christopher Nolan")).toBeInTheDocument();
      expect(screen.getByText("#1")).toBeInTheDocument();
    });
  });

  // 3. Series Module Tests
  it("renders SeriesPage with episodes progress and allows viewing season details", async () => {
    render(<SeriesPage />);

    await waitFor(() => {
      expect(screen.getAllByText("Breaking Bad")[0]).toBeInTheDocument();
      expect(screen.getByText(/1\/2 watched/i)).toBeInTheDocument();
    });

    // Click card to open season details
    fireEvent.click(screen.getAllByText("Breaking Bad")[0]);

    await waitFor(() => {
      expect(screen.getByText(/Season 1 — Season 1/i)).toBeInTheDocument();
      expect(screen.getByText(/Episode 1 - Pilot/i)).toBeInTheDocument();
      expect(screen.getByText(/Episode 2 - Cat's in the Bag/i)).toBeInTheDocument();
    });
  });

  // 4. Anime Module Tests
  it("renders AnimePage with studio, format, and quick increment button", async () => {
    render(<AnimePage />);

    await waitFor(() => {
      expect(screen.getAllByText("Steins;Gate")[0]).toBeInTheDocument();
      expect(screen.getByText("White Fox")).toBeInTheDocument();
      expect(screen.getAllByText("Watching").length).toBeGreaterThan(0);
    });

    // Quick +1 Ep button
    const plusOneBtn = screen.getByText("+1 Ep");
    expect(plusOneBtn).toBeInTheDocument();
    fireEvent.click(plusOneBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("increment_anime_episode_cmd", { id: "anime-1" });
    });
  });

  // 5. Books Module Tests
  it("renders BooksPage with reading progress and authors", async () => {
    render(<BooksPage />);

    await waitFor(() => {
      expect(screen.getAllByText("Clean Code")[0]).toBeInTheDocument();
      expect(screen.getByText(/by Robert C. Martin/i)).toBeInTheDocument();
      expect(screen.getAllByText("Reading").length).toBeGreaterThan(0);
      expect(screen.getByText(/Page 232 \/ 464/i)).toBeInTheDocument();
    });
  });

  // 6. Cross-Media Collections Modal Tests
  it("renders CollectionModal and lists collections for media items", async () => {
    render(
      <CollectionModal
        isOpen={true}
        onClose={vi.fn()}
        entityType="game"
        entityId="game-1"
        entityTitle="Elden Ring"
      />
    );

    await waitFor(() => {
      expect(screen.getByText(/Add "Elden Ring" to Collection/i)).toBeInTheDocument();
      expect(screen.getByText("All-Time Favorites")).toBeInTheDocument();
    });
  });
});
