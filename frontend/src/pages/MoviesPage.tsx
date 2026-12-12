import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { useEscapeKey } from "../hooks/useEscapeKey";
import { useInboxSyncRefresh } from "../hooks/useInboxSyncRefresh";
import { Film, Star, Clock, Trophy, Edit3, Trash2, Layers, Search } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card, CardHeader, CardTitle, CardContent } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";
import { ConfirmDeleteModal } from "../components/ui/ConfirmDeleteModal";
import { parseCommaTags } from "../lib/utils";

export interface Movie {
  id: string;
  title: string;
  remote_artwork_url: string | null;
  local_artwork_path: string | null;
  remote_backdrop_url: string | null;
  local_backdrop_path: string | null;
  artwork_provider: string;
  director: string | null;
  release_year: number | null;
  runtime_minutes: number | null;
  genres: string | null;
  cast_summary: string | null;
  status: string;
  watched_date: string | null;
  rating: number | null;
  is_favorite: boolean;
  is_top_ten: boolean;
  top_ten_category: string;
  top_ten_rank: number | null;
  notes: string | null;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface MovieMetadataItem {
  tmdb_id: number;
  title: string;
  original_title: string | null;
  release_year: number | null;
  overview: string | null;
  remote_artwork_url: string | null;
  remote_backdrop_url: string | null;
  rating: number | null;
  provider: string;
}

export interface MovieDetailsItem extends MovieMetadataItem {
  runtime_minutes: number | null;
  director: string | null;
  genres: string | null;
  cast_summary: string | null;
}

export const MOVIE_STATUSES = ["Plan to Watch", "Watching", "Watched"];
export const TOP_TEN_CATEGORIES = ["global", "action", "scifi", "drama", "horror", "animation"];

export const MoviesPage: React.FC<{ isTauriEnv?: boolean }> = () => {
  const [movies, setMovies] = useState<Movie[]>([]);
  const [selectedStatus, setSelectedStatus] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [topTenOnly, setTopTenOnly] = useState(false);
  const [topTenCategory, setTopTenCategory] = useState("global");
  const [isLoading, setIsLoading] = useState(true);
  const [, startTransition] = useTransition();

  // Modals
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [editMovie, setEditMovie] = useState<Movie | null>(null);
  const [detailMovie, setDetailMovie] = useState<Movie | null>(null);
  const [deleteCandidate, setDeleteCandidate] = useState<Movie | null>(null);
  const [collectionCandidate, setCollectionCandidate] = useState<Movie | null>(null);

  useEscapeKey(addModalOpen || !!detailMovie, () => {
    if (addModalOpen) {
      setAddModalOpen(false);
      setEditMovie(null);
    } else if (detailMovie) {
      setDetailMovie(null);
      setDetailEnrichMsg(null);
    }
  });

  // Form State
  const [formTitle, setFormTitle] = useState("");
  const [formPoster, setFormPoster] = useState("");
  const [formBackdrop, setFormBackdrop] = useState("");
  const [formDirector, setFormDirector] = useState("");
  const [formYear, setFormYear] = useState<number | "">("");
  const [formRuntime, setFormRuntime] = useState<number | "">("");
  const [formGenres, setFormGenres] = useState("");
  const [formCast, setFormCast] = useState("");
  const [formStatus, setFormStatus] = useState("Plan to Watch");
  const [formWatchedDate, setFormWatchedDate] = useState("");
  const [formRating, setFormRating] = useState<number | null>(null);
  const [formFavorite, setFormFavorite] = useState(false);
  const [formIsTopTen, setFormIsTopTen] = useState(false);
  const [formTopTenCategory, setFormTopTenCategory] = useState("global");
  const [formTopTenRank, setFormTopTenRank] = useState<number | "">("");
  const [formTags, setFormTags] = useState("");
  const [formNotes, setFormNotes] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  // TMDB Metadata Search State
  const [tmdbResults, setTmdbResults] = useState<MovieMetadataItem[]>([]);
  const [isSearchingTmdb, setIsSearchingTmdb] = useState(false);
  const [tmdbSearchError, setTmdbSearchError] = useState<string | null>(null);
  const [isEnrichingDetail, setIsEnrichingDetail] = useState(false);
  const [detailEnrichMsg, setDetailEnrichMsg] = useState<string | null>(null);

  const debouncedSearch = useDebouncedValue(searchQuery, 150);

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    invoke<Movie[]>("list_movies_cmd", {
      filter: {
        status: selectedStatus === "all" ? null : selectedStatus,
        is_favorite: favoritesOnly ? true : null,
        is_top_ten: topTenOnly ? true : null,
        top_ten_category: topTenOnly ? topTenCategory : null,
        query: debouncedSearch.trim() || null,
      },
    })
      .then((list) => {
        if (!active) return;
        startTransition(() => {
          setMovies(Array.isArray(list) ? list : []);
        });
      })
      .catch((err) => console.error("Failed to load movies:", err))
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [selectedStatus, favoritesOnly, topTenOnly, topTenCategory, debouncedSearch]);

  useInboxSyncRefresh(() => {
    void loadData();
  });

  async function loadData() {
    setIsLoading(true);
    try {
      const list = await invoke<Movie[]>("list_movies_cmd", {
        filter: {
          status: selectedStatus === "all" ? null : selectedStatus,
          is_favorite: favoritesOnly ? true : null,
          is_top_ten: topTenOnly ? true : null,
          top_ten_category: topTenOnly ? topTenCategory : null,
          query: debouncedSearch.trim() || null,
        },
      });

      startTransition(() => {
        setMovies(Array.isArray(list) ? list : []);
      });
    } catch (err) {
      console.error("Failed to load movies:", err);
    } finally {
      setIsLoading(false);
    }
  }

  function resetForm() {
    setFormTitle("");
    setFormPoster("");
    setFormBackdrop("");
    setFormDirector("");
    setFormYear("");
    setFormRuntime("");
    setFormGenres("");
    setFormCast("");
    setFormStatus("Plan to Watch");
    setFormWatchedDate("");
    setFormRating(null);
    setFormFavorite(false);
    setFormIsTopTen(false);
    setFormTopTenCategory("global");
    setFormTopTenRank("");
    setFormTags("");
    setFormNotes("");
    setFormError(null);
    setTmdbResults([]);
    setTmdbSearchError(null);
  }

  async function handleSearchTmdb() {
    const q = formTitle.trim();
    if (!q) {
      setTmdbSearchError("Enter a movie title first.");
      return;
    }
    setIsSearchingTmdb(true);
    setTmdbSearchError(null);
    try {
      const results = await invoke<MovieMetadataItem[]>("search_movie_metadata_cmd", { query: q });
      setTmdbResults(Array.isArray(results) ? results : []);
      if (!results || results.length === 0) {
        setTmdbSearchError("No matching movies found on TMDB.");
      }
    } catch (err: unknown) {
      setTmdbSearchError(String(err));
      setTmdbResults([]);
    } finally {
      setIsSearchingTmdb(false);
    }
  }

  async function applyTmdbResult(item: MovieMetadataItem) {
    setFormTitle(item.title);
    if (item.remote_artwork_url) setFormPoster(item.remote_artwork_url);
    if (item.remote_backdrop_url) setFormBackdrop(item.remote_backdrop_url);
    if (item.release_year) setFormYear(item.release_year);
    if (item.overview && !formNotes.trim()) setFormNotes(item.overview);
    setTmdbResults([]);
    setTmdbSearchError(null);

    // Fetch full TMDB details (director, runtime, genres, cast) + OpenRouter gap-fill
    setIsSearchingTmdb(true);
    try {
      const details = await invoke<MovieDetailsItem>("get_movie_details_cmd", {
        tmdbId: item.tmdb_id,
      });
      if (details.remote_artwork_url) setFormPoster(details.remote_artwork_url);
      if (details.remote_backdrop_url) setFormBackdrop(details.remote_backdrop_url);
      if (details.release_year) setFormYear(details.release_year);
      if (details.director) setFormDirector(details.director);
      if (details.runtime_minutes) setFormRuntime(details.runtime_minutes);
      if (details.genres) setFormGenres(details.genres);
      if (details.cast_summary) setFormCast(details.cast_summary);
      if (details.overview && !formNotes.trim()) setFormNotes(details.overview);
    } catch {
      // Basic search fields are already populated; silently keep them on details error
    } finally {
      setIsSearchingTmdb(false);
    }
  }

  async function handleEnrichExistingMovie(movie: Movie) {
    setIsEnrichingDetail(true);
    setDetailEnrichMsg(null);
    try {
      const updated = await invoke<Movie>("enrich_existing_movie_cmd", { id: movie.id });
      setDetailMovie(updated);
      loadData();
      if (updated.remote_artwork_url || updated.director || updated.genres) {
        setDetailEnrichMsg("Updated from TMDB + AI.");
      } else {
        setDetailEnrichMsg("No additional metadata found on TMDB.");
      }
    } catch (err) {
      setDetailEnrichMsg(`Fetch failed: ${String(err)}`);
    } finally {
      setIsEnrichingDetail(false);
    }
  }

  function startEdit(movie: Movie, e?: React.MouseEvent) {
    if (e) e.stopPropagation();
    setEditMovie(movie);
    setFormTitle(movie.title);
    setFormPoster(movie.remote_artwork_url ?? "");
    setFormBackdrop(movie.remote_backdrop_url ?? "");
    setFormDirector(movie.director ?? "");
    setFormYear(movie.release_year ?? "");
    setFormRuntime(movie.runtime_minutes ?? "");
    setFormGenres(movie.genres ?? "");
    setFormCast(movie.cast_summary ?? "");
    setFormStatus(movie.status);
    setFormWatchedDate(movie.watched_date ?? "");
    setFormRating(movie.rating);
    setFormFavorite(movie.is_favorite);
    setFormIsTopTen(movie.is_top_ten);
    setFormTopTenCategory(movie.top_ten_category || "global");
    setFormTopTenRank(movie.top_ten_rank ?? "");
    setFormTags(movie.tags.join(", "));
    setFormNotes(movie.notes ?? "");
    setFormError(null);
    setTmdbResults([]);
    setTmdbSearchError(null);
  }

  async function handleCreateMovie(e: React.FormEvent) {
    e.preventDefault();
    if (!formTitle.trim()) {
      setFormError("Title is required");
      return;
    }

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);
      await invoke("create_movie_cmd", {
        input: {
          title: formTitle.trim(),
          remote_artwork_url: formPoster.trim() || null,
          remote_backdrop_url: formBackdrop.trim() || null,
          director: formDirector.trim() || null,
          release_year: formYear !== "" ? Number(formYear) : null,
          runtime_minutes: formRuntime !== "" ? Number(formRuntime) : null,
          genres: formGenres.trim() || null,
          cast_summary: formCast.trim() || null,
          status: formStatus,
          watched_date: formWatchedDate.trim() || null,
          rating: formRating,
          is_favorite: formFavorite,
          is_top_ten: formIsTopTen,
          top_ten_category: formIsTopTen ? formTopTenCategory : null,
          top_ten_rank: formIsTopTen && formTopTenRank !== "" ? Number(formTopTenRank) : null,
          notes: formNotes.trim() || null,
          tags: tagsArray,
        },
      });

      setAddModalOpen(false);
      resetForm();
      loadData();
    } catch (err: unknown) {
      setFormError(String(err));
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleUpdateMovie(e: React.FormEvent) {
    e.preventDefault();
    if (!editMovie) return;

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);
      await invoke("update_movie_cmd", {
        input: {
          id: editMovie.id,
          title: formTitle.trim() || null,
          remote_artwork_url: formPoster.trim() || null,
          remote_backdrop_url: formBackdrop.trim() || null,
          director: formDirector.trim() || null,
          release_year: formYear !== "" ? Number(formYear) : null,
          runtime_minutes: formRuntime !== "" ? Number(formRuntime) : null,
          genres: formGenres.trim() || null,
          cast_summary: formCast.trim() || null,
          status: formStatus,
          watched_date: formWatchedDate.trim() || null,
          rating: formRating,
          is_favorite: formFavorite,
          is_top_ten: formIsTopTen,
          top_ten_category: formIsTopTen ? formTopTenCategory : null,
          top_ten_rank: formIsTopTen && formTopTenRank !== "" ? Number(formTopTenRank) : null,
          notes: formNotes.trim() || null,
          tags: tagsArray,
        },
      });

      setEditMovie(null);
      resetForm();
      loadData();
    } catch (err: unknown) {
      setFormError(String(err));
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleDeleteMovie() {
    if (!deleteCandidate) return;
    try {
      await invoke("delete_movie_cmd", { id: deleteCandidate.id });
      setDeleteCandidate(null);
      if (detailMovie?.id === deleteCandidate.id) {
        setDetailMovie(null);
      }
      loadData();
    } catch (err) {
      alert(`Delete failed: ${err}`);
    }
  }

  async function handleToggleFavorite(movie: Movie, e: React.MouseEvent) {
    e.stopPropagation();
    try {
      await invoke("update_movie_cmd", {
        input: {
          id: movie.id,
          is_favorite: !movie.is_favorite,
        },
      });
      loadData();
    } catch (err) {
      console.error("Favorite toggle failed:", err);
    }
  }

  function formatRuntime(minutes: number | null): string {
    if (!minutes || minutes <= 0) return "";
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    if (h === 0) return `${m}m`;
    return m > 0 ? `${h}h ${m}m` : `${h}h`;
  }

  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-5 border-b border-[var(--color-rule-subtle)]">
        <div className="flex items-center gap-3">
          <div className="w-9 h-9 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] flex items-center justify-center text-[var(--color-accent)]">
            <Film className="w-5 h-5" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-[var(--color-ink)]">Movies</h1>
            <p className="text-xs text-[var(--color-ink-2)] mt-0.5">
              Track movies you watched, want to watch, and your Top 10.
            </p>
          </div>
        </div>

        {/* Top 10 Filter Toggle */}
        <div className="flex items-center gap-2">
          <button
            onClick={() => setTopTenOnly(!topTenOnly)}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl border text-xs transition-colors cursor-pointer ${
              topTenOnly
                ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)] text-[var(--color-accent)]"
                : "bg-[var(--color-paper)] border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-ink)]"
            }`}
          >
            <Trophy className={`w-3.5 h-3.5 ${topTenOnly ? "text-[var(--color-accent)]" : "text-[var(--color-muted)]"}`} />
            <span>Top 10 Lists</span>
          </button>

          {topTenOnly && (
            <select
              value={topTenCategory}
              onChange={(e) => setTopTenCategory(e.target.value)}
              className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink)] px-2.5 py-1.5 rounded-xl outline-none focus:border-[var(--color-accent)]"
            >
              {TOP_TEN_CATEGORIES.map((cat) => (
                <option key={cat} value={cat}>
                  {cat.toUpperCase()}
                </option>
              ))}
            </select>
          )}
        </div>
      </div>

      {/* Toolbar */}
      <MediaToolbar
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        statusList={MOVIE_STATUSES}
        selectedStatus={selectedStatus}
        onStatusChange={setSelectedStatus}
        favoritesOnly={favoritesOnly}
        onToggleFavorites={() => setFavoritesOnly(!favoritesOnly)}
        onAddNew={() => {
          resetForm();
          setAddModalOpen(true);
        }}
        addNewLabel="Add Movie"
      />

      {/* Movies Grid */}
      {isLoading ? (
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {[1, 2, 3, 4, 5].map((n) => (
            <Card key={n} className="animate-pulse h-72 bg-[var(--color-surface)]" />
          ))}
        </div>
      ) : movies.length === 0 ? (
        <div className="py-16 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-2xl bg-[var(--color-surface)] space-y-3">
          <Film className="w-10 h-10 text-[var(--color-muted)] mx-auto stroke-1" />
          <h3 className="text-sm font-semibold text-[var(--color-ink)]">No movies found</h3>
          <p className="text-xs text-[var(--color-ink-2)] max-w-md mx-auto">
            {searchQuery || selectedStatus !== "all" || favoritesOnly || topTenOnly
              ? "No films match your search or filter criteria."
              : "Start by logging a movie you plan to watch or recently enjoyed."}
          </p>
          {searchQuery || selectedStatus !== "all" || favoritesOnly || topTenOnly ? (
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setSearchQuery("");
                setSelectedStatus("all");
                setFavoritesOnly(false);
                setTopTenOnly(false);
              }}
            >
              Clear Filters
            </Button>
          ) : (
            <Button
              variant="accent"
              size="sm"
              onClick={() => {
                resetForm();
                setAddModalOpen(true);
              }}
            >
              Add Movie
            </Button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {movies.map((movie) => (
            <Card
              key={movie.id}
              onClick={() => setDetailMovie(movie)}
              className="group hover:border-[var(--color-ink)] transition-colors cursor-pointer flex flex-col justify-between overflow-hidden"
            >
              {/* Cinema Poster (2:3 Aspect) */}
              <div className="relative aspect-[2/3] w-full bg-[var(--color-paper)] overflow-hidden border-b border-[var(--color-rule-subtle)]">
                {movie.remote_artwork_url ? (
                  <img
                    src={movie.remote_artwork_url}
                    alt={movie.title}
                    className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    onError={(e) => {
                      (e.target as HTMLElement).style.display = "none";
                    }}
                  />
                ) : (
                  <div className="w-full h-full flex flex-col items-center justify-center p-3 text-center">
                    <Film className="w-8 h-8 text-[var(--color-muted)] mb-2" />
                    <span className="text-xs font-semibold text-[var(--color-muted)] line-clamp-2">
                      {movie.title}
                    </span>
                  </div>
                )}

                {/* Top 10 Rank Badge */}
                {movie.is_top_ten && movie.top_ten_rank && (
                  <div className="absolute top-2 left-2 bg-[var(--color-accent)] text-[var(--color-accent-ink)] font-bold text-[11px] px-2 py-0.5 rounded shadow">
                    #{movie.top_ten_rank}
                  </div>
                )}

                {/* Status Pill */}
                <div className={`absolute ${movie.is_top_ten ? "top-8" : "top-2"} left-2`}>
                  <Badge variant={movie.status === "Watched" ? "success" : "subtle"}>
                    {movie.status}
                  </Badge>
                </div>

                {/* Favorite Star */}
                <button
                  onClick={(e) => handleToggleFavorite(movie, e)}
                  title={movie.is_favorite ? "Unstar" : "Star"}
                  className="absolute top-2 right-2 p-1.5 rounded-xl bg-[var(--color-paper)] backdrop-blur-md border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-accent)] transition-colors"
                >
                  <Star
                    className={`w-3.5 h-3.5 ${
                      movie.is_favorite ? "fill-[var(--color-accent)] text-[var(--color-accent)]" : ""
                    }`}
                  />
                </button>
              </div>

              {/* Card Body */}
              <CardHeader className="p-3 pb-1">
                <CardTitle className="text-xs truncate group-hover:text-[var(--color-accent)] transition-colors">
                  {movie.title}
                </CardTitle>
                <div className="flex items-center justify-between text-[11px] text-[var(--color-muted)]">
                  <span className="truncate">{movie.director ?? "Unknown Director"}</span>
                  {movie.release_year && <span>{movie.release_year}</span>}
                </div>
              </CardHeader>

              <CardContent className="p-3 pt-1 space-y-2">
                <div className="flex items-center justify-between text-[11px] text-[var(--color-ink-2)]">
                  {movie.runtime_minutes ? (
                    <span className="flex items-center gap-1">
                      <Clock className="w-3 h-3 text-[var(--color-muted)]" />
                      {formatRuntime(movie.runtime_minutes)}
                    </span>
                  ) : (
                    <span />
                  )}
                  <RatingStars value={movie.rating} readOnly size="sm" />
                </div>

                <div className="flex items-center justify-between pt-1 border-t border-[var(--color-rule-subtle)]">
                  <span className="text-[10px] text-[var(--color-muted)] truncate">
                    {movie.genres || "Uncategorized"}
                  </span>
                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      onClick={(e) => startEdit(movie, e)}
                      title="Edit movie"
                      className="p-1 rounded hover:bg-[var(--color-paper-2)] text-[var(--color-muted)] hover:text-[var(--color-ink)]"
                    >
                      <Edit3 className="w-3 h-3" />
                    </button>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        setDeleteCandidate(movie);
                      }}
                      title="Delete movie"
                      className="p-1 rounded-xl hover:bg-[var(--color-danger-soft)] text-[var(--color-muted)] hover:text-[var(--color-danger)]"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </div>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}

      {/* Add / Edit Movie Modal */}
      {(addModalOpen || editMovie) && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => {
            setAddModalOpen(false);
            setEditMovie(null);
          }}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4 max-h-[90vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <h2 className="text-base font-bold text-[var(--color-ink)]">
                {editMovie ? "Edit Movie Record" : "Add Movie to Library"}
              </h2>
            </div>

            {formError && (
              <div className="p-2.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 text-[var(--color-danger)] text-xs">
                {formError}
              </div>
            )}

            <form
              onSubmit={editMovie ? handleUpdateMovie : handleCreateMovie}
              className="space-y-3.5 text-xs"
            >
              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Movie Title *
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={formTitle}
                    onChange={(e) => setFormTitle(e.target.value)}
                    placeholder="e.g. Blade Runner 2049"
                    className="flex-1 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                    required
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={isSearchingTmdb || !formTitle.trim()}
                    onClick={handleSearchTmdb}
                  >
                    <Search className="w-3.5 h-3.5 mr-1" />
                    {isSearchingTmdb ? "Searching..." : "Fetch TMDB"}
                  </Button>
                </div>
                {tmdbSearchError && (
                  <p className="text-[11px] text-[var(--color-danger)] mt-1">{tmdbSearchError}</p>
                )}
                {tmdbResults.length > 0 && (
                  <div className="mt-2 border border-[var(--color-rule-subtle)] bg-[var(--color-paper)] divide-y divide-[var(--color-rule-subtle)] max-h-48 overflow-y-auto">
                    {tmdbResults.map((item) => (
                      <button
                        key={item.tmdb_id}
                        type="button"
                        onClick={() => applyTmdbResult(item)}
                        className="w-full flex items-center gap-2.5 p-2 text-left hover:bg-[var(--color-surface)] transition-colors cursor-pointer"
                      >
                        {item.remote_artwork_url ? (
                          <img
                            src={item.remote_artwork_url}
                            alt={item.title}
                            className="w-8 h-12 object-cover shrink-0 bg-[var(--color-surface)]"
                          />
                        ) : (
                          <div className="w-8 h-12 shrink-0 bg-[var(--color-surface)] flex items-center justify-center">
                            <Film className="w-3.5 h-3.5 text-[var(--color-muted)]" />
                          </div>
                        )}
                        <div className="min-w-0 flex-1">
                          <div className="text-xs font-medium text-[var(--color-ink)] truncate">
                            {item.title}
                          </div>
                          <div className="text-[10px] text-[var(--color-muted)]">
                            {item.release_year ?? "Unknown year"}
                            {item.rating ? ` • TMDB ${item.rating.toFixed(1)}` : ""}
                          </div>
                        </div>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Poster Image URL
                </label>
                <input
                  type="url"
                  value={formPoster}
                  onChange={(e) => setFormPoster(e.target.value)}
                  placeholder="https://example.com/poster.jpg"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Director
                  </label>
                  <input
                    type="text"
                    value={formDirector}
                    onChange={(e) => setFormDirector(e.target.value)}
                    placeholder="e.g. Denis Villeneuve"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Release Year
                  </label>
                  <input
                    type="number"
                    value={formYear}
                    onChange={(e) => setFormYear(e.target.value === "" ? "" : Number(e.target.value))}
                    placeholder="e.g. 2017"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Watch Status
                  </label>
                  <select
                    value={formStatus}
                    onChange={(e) => setFormStatus(e.target.value)}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  >
                    {MOVIE_STATUSES.map((st) => (
                      <option key={st} value={st}>
                        {st}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Runtime (minutes)
                  </label>
                  <input
                    type="number"
                    min="0"
                    value={formRuntime}
                    onChange={(e) => setFormRuntime(e.target.value === "" ? "" : Math.max(0, Number(e.target.value)))}
                    placeholder="e.g. 164"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
              </div>

              {/* Top 10 Settings */}
              <div className="p-3 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-2xl space-y-2.5">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Trophy className="w-4 h-4 text-[var(--color-accent)]" />
                    <span className="text-xs font-semibold text-[var(--color-ink)]">Top 10 Selection</span>
                  </div>
                  <label className="flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={formIsTopTen}
                      onChange={(e) => setFormIsTopTen(e.target.checked)}
                      className="accent-[var(--color-accent)]"
                    />
                    <span className="text-[11px] text-[var(--color-ink-2)]">Rank in Top 10</span>
                  </label>
                </div>

                {formIsTopTen && (
                  <div className="grid grid-cols-2 gap-3 pt-1">
                    <div>
                      <label className="block text-[10px] text-[var(--color-muted)] mb-1">Category</label>
                      <select
                        value={formTopTenCategory}
                        onChange={(e) => setFormTopTenCategory(e.target.value)}
                        className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1 text-xs text-[var(--color-ink)] outline-none"
                      >
                        {TOP_TEN_CATEGORIES.map((cat) => (
                          <option key={cat} value={cat}>
                            {cat.toUpperCase()}
                          </option>
                        ))}
                      </select>
                    </div>
                    <div>
                      <label className="block text-[10px] text-[var(--color-muted)] mb-1">Rank (1-10)</label>
                      <input
                        type="number"
                        min="1"
                        max="10"
                        value={formTopTenRank}
                        onChange={(e) => setFormTopTenRank(e.target.value === "" ? "" : Number(e.target.value))}
                        placeholder="1 - 10"
                        className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                        required={formIsTopTen}
                      />
                    </div>
                  </div>
                )}
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Personal Rating (1-10)
                </label>
                <RatingStars value={formRating} onChange={setFormRating} max={10} />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Genres (comma separated)
                </label>
                <input
                  type="text"
                  value={formGenres}
                  onChange={(e) => setFormGenres(e.target.value)}
                  placeholder="Sci-Fi, Cyberpunk, Drama"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Personal Notes
                </label>
                <textarea
                  value={formNotes}
                  onChange={(e) => setFormNotes(e.target.value)}
                  rows={2}
                  placeholder="Cinematography highlights, thoughts, or viewing notes..."
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl p-2 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div className="pt-3 border-t border-[var(--color-rule-subtle)] flex justify-end gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  type="button"
                  onClick={() => {
                    setAddModalOpen(false);
                    setEditMovie(null);
                  }}
                >
                  Cancel
                </Button>
                <Button variant="accent" size="sm" type="submit" disabled={isSubmitting}>
                  {isSubmitting ? "Saving..." : editMovie ? "Update Movie" : "Save Movie"}
                </Button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Detail View Modal */}
      {detailMovie && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => {
            setDetailMovie(null);
            setDetailEnrichMsg(null);
          }}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4 max-h-[90vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between gap-3 border-b border-[var(--color-rule-subtle)] pb-3">
              <div className="flex items-start gap-3 min-w-0">
                {detailMovie.remote_artwork_url && (
                  <img
                    src={detailMovie.remote_artwork_url}
                    alt={detailMovie.title}
                    className="w-12 h-18 object-cover shrink-0 border border-[var(--color-rule-subtle)] bg-[var(--color-paper)]"
                  />
                )}
                <div className="min-w-0">
                  <h2 className="text-base font-bold text-[var(--color-ink)]">{detailMovie.title}</h2>
                  <p className="text-xs text-[var(--color-ink-2)]">
                    Directed by {detailMovie.director || "Unknown"} {detailMovie.release_year ? `• ${detailMovie.release_year}` : ""}
                  </p>
                </div>
              </div>
              <Badge variant={detailMovie.status === "Watched" ? "success" : "subtle"}>
                {detailMovie.status}
              </Badge>
            </div>

            {detailEnrichMsg && (
              <div className="px-2.5 py-1.5 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[11px] text-[var(--color-ink-2)]">
                {detailEnrichMsg}
              </div>
            )}

            <div className="space-y-3">
              {detailMovie.is_top_ten && detailMovie.top_ten_rank && (
                <div className="flex items-center gap-2 p-2.5 rounded-2xl bg-[var(--color-accent-soft)] border border-[var(--color-accent)] text-xs text-[var(--color-accent)]">
                  <Trophy className="w-4 h-4 text-[var(--color-accent)]" />
                  <span>
                    Ranked <strong>#{detailMovie.top_ten_rank}</strong> in{" "}
                    <strong className="uppercase">{detailMovie.top_ten_category}</strong> Top 10
                  </span>
                </div>
              )}

              <div className="grid grid-cols-2 gap-2 text-xs py-1 border-b border-[var(--color-rule-subtle)]">
                <div>
                  <span className="text-[var(--color-muted)] block text-[10px]">Runtime</span>
                  <span className="text-[var(--color-ink)] font-mono">{formatRuntime(detailMovie.runtime_minutes) || "Unknown"}</span>
                </div>
                <div>
                  <span className="text-[var(--color-muted)] block text-[10px]">Rating</span>
                  <RatingStars value={detailMovie.rating} readOnly size="sm" />
                </div>
              </div>

              {detailMovie.genres && (
                <div className="text-xs">
                  <span className="text-[var(--color-muted)] block text-[10px] mb-1">Genres</span>
                  <div className="flex flex-wrap gap-1">
                    {detailMovie.genres.split(",").map((g) => (
                      <Badge key={g.trim()} variant="outline">
                        {g.trim()}
                      </Badge>
                    ))}
                  </div>
                </div>
              )}

              {detailMovie.cast_summary && (
                <div className="text-xs">
                  <span className="text-[var(--color-muted)] block text-[10px] mb-1">Cast</span>
                  <p className="text-[var(--color-ink-2)]">{detailMovie.cast_summary}</p>
                </div>
              )}

              {detailMovie.notes && (
                <div className="p-3 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink-2)]">
                  <span className="text-[10px] uppercase font-semibold text-[var(--color-muted)] block mb-1">
                    Personal Notes
                  </span>
                  <p className="whitespace-pre-wrap">{detailMovie.notes}</p>
                </div>
              )}
            </div>

            <div className="pt-3 border-t border-[var(--color-rule-subtle)] flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => setCollectionCandidate(detailMovie)}
                  className="gap-1.5"
                >
                  <Layers className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                  <span>Add to Collection</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={isEnrichingDetail}
                  onClick={() => handleEnrichExistingMovie(detailMovie)}
                  className="gap-1.5"
                >
                  <Search className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                  <span>{isEnrichingDetail ? "Fetching..." : "Fetch Info"}</span>
                </Button>
              </div>
              <div className="flex gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    const m = detailMovie;
                    setDetailMovie(null);
                    startEdit(m);
                  }}
                >
                  Edit
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setDetailMovie(null)}>
                  Close
                </Button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Delete Confirmation Modal */}
      <ConfirmDeleteModal
        open={deleteCandidate !== null}
        title="Confirm Deletion"
        confirmLabel="Delete Permanently"
        description={
          <>
            Are you sure you want to delete{" "}
            <strong className="text-[var(--color-ink)]">{deleteCandidate?.title}</strong>? A
            deletion tombstone will be recorded.
          </>
        }
        onCancel={() => setDeleteCandidate(null)}
        onConfirm={handleDeleteMovie}
      />

      {/* Collection Modal */}
      {collectionCandidate && (
        <CollectionModal
          isOpen={true}
          onClose={() => setCollectionCandidate(null)}
          entityType="movie"
          entityId={collectionCandidate.id}
          entityTitle={collectionCandidate.title}
        />
      )}
    </div>
  );
};
