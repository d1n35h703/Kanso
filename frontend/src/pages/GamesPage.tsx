import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { useEscapeKey } from "../hooks/useEscapeKey";
import { useInboxSyncRefresh } from "../hooks/useInboxSyncRefresh";
import {
  Gamepad2,
  Star,
  Clock,
  Edit3,
  Trash2,
  Layers,
} from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card, CardHeader, CardTitle, CardContent } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { ProgressBar } from "../components/media/ProgressBar";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";
import { ConfirmDeleteModal } from "../components/ui/ConfirmDeleteModal";
import { parseCommaTags } from "../lib/utils";

export interface Platform {
  id: string;
  name: string;
  slug: string;
  icon: string | null;
}

export interface Game {
  id: string;
  title: string;
  remote_artwork_url: string | null;
  local_artwork_path: string | null;
  artwork_provider: string;
  developer: string | null;
  publisher: string | null;
  release_year: number | null;
  status: string;
  completion_percentage: number;
  hours_played: number;
  rating: number | null;
  is_favorite: boolean;
  notes: string | null;
  platforms: Platform[];
  tags: string[];
  created_at: string;
  updated_at: string;
}

export const GAME_STATUSES = ["Backlog", "Playing", "Completed", "Dropped", "On Hold"];

export const GamesPage: React.FC<{ isTauriEnv?: boolean }> = () => {
  const [games, setGames] = useState<Game[]>([]);
  const [platforms, setPlatforms] = useState<Platform[]>([]);
  const [selectedStatus, setSelectedStatus] = useState<string>("all");
  const [selectedPlatform, setSelectedPlatform] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [isLoading, setIsLoading] = useState(true);
  const [, startTransition] = useTransition();

  // Modals
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [editGame, setEditGame] = useState<Game | null>(null);
  const [detailGame, setDetailGame] = useState<Game | null>(null);
  const [deleteCandidate, setDeleteCandidate] = useState<Game | null>(null);
  const [collectionCandidate, setCollectionCandidate] = useState<Game | null>(null);

  useEscapeKey(addModalOpen || !!detailGame, () => {
    if (addModalOpen) {
      setAddModalOpen(false);
      setEditGame(null);
    } else if (detailGame) {
      setDetailGame(null);
    }
  });

  // Form State
  const [formTitle, setFormTitle] = useState("");
  const [formArtwork, setFormArtwork] = useState("");
  const [formDeveloper, setFormDeveloper] = useState("");
  const [formPublisher, setFormPublisher] = useState("");
  const [formYear, setFormYear] = useState<number | "">("");
  const [formStatus, setFormStatus] = useState("Backlog");
  const [formCompletion, setFormCompletion] = useState<number>(0);
  const [formHours, setFormHours] = useState<number>(0);
  const [formRating, setFormRating] = useState<number | null>(null);
  const [formFavorite, setFormFavorite] = useState(false);
  const [formPlatforms, setFormPlatforms] = useState<string[]>([]);
  const [formTags, setFormTags] = useState("");
  const [formNotes, setFormNotes] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const debouncedSearch = useDebouncedValue(searchQuery, 150);

  // Load static game platforms once on mount
  useEffect(() => {
    let active = true;
    invoke<Platform[]>("list_game_platforms_cmd")
      .then((platList) => {
        if (active) setPlatforms(Array.isArray(platList) ? platList : []);
      })
      .catch((err) => console.error("Failed to load game platforms:", err));
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    invoke<Game[]>("list_games_cmd", {
      filter: {
        status: selectedStatus === "all" ? null : selectedStatus,
        platform_id: selectedPlatform === "all" ? null : selectedPlatform,
        is_favorite: favoritesOnly ? true : null,
        query: debouncedSearch.trim() || null,
      },
    })
      .then((gameList) => {
        if (!active) return;
        startTransition(() => {
          setGames(Array.isArray(gameList) ? gameList : []);
        });
      })
      .catch((err) => console.error("Failed to load games data:", err))
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [selectedStatus, selectedPlatform, favoritesOnly, debouncedSearch]);

  useInboxSyncRefresh(() => {
    void loadData();
  });

  async function loadData() {
    setIsLoading(true);
    try {
      const gameList = await invoke<Game[]>("list_games_cmd", {
        filter: {
          status: selectedStatus === "all" ? null : selectedStatus,
          platform_id: selectedPlatform === "all" ? null : selectedPlatform,
          is_favorite: favoritesOnly ? true : null,
          query: debouncedSearch.trim() || null,
        },
      });

      startTransition(() => {
        setGames(Array.isArray(gameList) ? gameList : []);
      });
    } catch (err) {
      console.error("Failed to load games data:", err);
    } finally {
      setIsLoading(false);
    }
  }

  function resetForm() {
    setFormTitle("");
    setFormArtwork("");
    setFormDeveloper("");
    setFormPublisher("");
    setFormYear("");
    setFormStatus("Backlog");
    setFormCompletion(0);
    setFormHours(0);
    setFormRating(null);
    setFormFavorite(false);
    setFormPlatforms([]);
    setFormTags("");
    setFormNotes("");
    setFormError(null);
  }

  function startEdit(game: Game, e?: React.MouseEvent) {
    if (e) e.stopPropagation();
    setEditGame(game);
    setFormTitle(game.title);
    setFormArtwork(game.remote_artwork_url ?? "");
    setFormDeveloper(game.developer ?? "");
    setFormPublisher(game.publisher ?? "");
    setFormYear(game.release_year ?? "");
    setFormStatus(game.status);
    setFormCompletion(game.completion_percentage);
    setFormHours(game.hours_played);
    setFormRating(game.rating);
    setFormFavorite(game.is_favorite);
    setFormPlatforms(game.platforms.map((p) => p.id));
    setFormTags(game.tags.join(", "));
    setFormNotes(game.notes ?? "");
    setFormError(null);
  }

  async function handleCreateGame(e: React.FormEvent) {
    e.preventDefault();
    if (!formTitle.trim()) {
      setFormError("Title is required");
      return;
    }

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);
      await invoke("create_game_cmd", {
        input: {
          title: formTitle.trim(),
          remote_artwork_url: formArtwork.trim() || null,
          developer: formDeveloper.trim() || null,
          publisher: formPublisher.trim() || null,
          release_year: formYear !== "" ? Number(formYear) : null,
          status: formStatus,
          completion_percentage: formCompletion,
          hours_played: formHours,
          rating: formRating,
          is_favorite: formFavorite,
          notes: formNotes.trim() || null,
          platform_ids: formPlatforms,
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

  async function handleUpdateGame(e: React.FormEvent) {
    e.preventDefault();
    if (!editGame) return;

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);
      await invoke("update_game_cmd", {
        input: {
          id: editGame.id,
          title: formTitle.trim() || null,
          remote_artwork_url: formArtwork.trim() || null,
          developer: formDeveloper.trim() || null,
          publisher: formPublisher.trim() || null,
          release_year: formYear !== "" ? Number(formYear) : null,
          status: formStatus,
          completion_percentage: formCompletion,
          hours_played: formHours,
          rating: formRating,
          is_favorite: formFavorite,
          notes: formNotes.trim() || null,
          platform_ids: formPlatforms,
          tags: tagsArray,
        },
      });

      setEditGame(null);
      resetForm();
      loadData();
    } catch (err: unknown) {
      setFormError(String(err));
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleDeleteGame() {
    if (!deleteCandidate) return;
    try {
      await invoke("delete_game_cmd", { id: deleteCandidate.id });
      setDeleteCandidate(null);
      if (detailGame?.id === deleteCandidate.id) {
        setDetailGame(null);
      }
      loadData();
    } catch (err) {
      alert(`Delete failed: ${err}`);
    }
  }

  async function handleToggleFavorite(game: Game, e: React.MouseEvent) {
    e.stopPropagation();
    try {
      await invoke("update_game_cmd", {
        input: {
          id: game.id,
          is_favorite: !game.is_favorite,
        },
      });
      loadData();
    } catch (err) {
      console.error("Favorite toggle failed:", err);
    }
  }

  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-5 border-b border-[var(--color-rule-subtle)]">
        <div className="flex items-center gap-3">
          <div className="w-9 h-9 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] flex items-center justify-center text-[var(--color-accent)]">
            <Gamepad2 className="w-5 h-5" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-[var(--color-ink)]">Games</h1>
            <p className="text-xs text-[var(--color-ink-2)] mt-0.5">
              Track games you play, want to play, or finished.
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {/* Platform selector */}
          <select
            value={selectedPlatform}
            onChange={(e) => setSelectedPlatform(e.target.value)}
            className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink)] px-3 py-1.5 rounded-xl outline-none focus:border-[var(--color-accent)]"
          >
            <option value="all">All Platforms</option>
            {platforms.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Toolbar */}
      <MediaToolbar
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        statusList={GAME_STATUSES}
        selectedStatus={selectedStatus}
        onStatusChange={setSelectedStatus}
        favoritesOnly={favoritesOnly}
        onToggleFavorites={() => setFavoritesOnly(!favoritesOnly)}
        onAddNew={() => {
          resetForm();
          setAddModalOpen(true);
        }}
        addNewLabel="Add Game"
      />

      {/* Games Catalog Grid */}
      {isLoading ? (
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
          {[1, 2, 3, 4].map((n) => (
            <Card key={n} className="animate-pulse h-64 bg-[var(--color-surface)]" />
          ))}
        </div>
      ) : games.length === 0 ? (
        <div className="py-16 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-2xl bg-[var(--color-surface)] space-y-3">
          <Gamepad2 className="w-10 h-10 text-[var(--color-muted)] mx-auto stroke-1" />
          <h3 className="text-sm font-semibold text-[var(--color-ink)]">No games found</h3>
          <p className="text-xs text-[var(--color-ink-2)] max-w-md mx-auto">
            {searchQuery || selectedStatus !== "all" || favoritesOnly || selectedPlatform !== "all"
              ? "No games match your current filter criteria."
              : "Start by adding your first game to track backlog, play hours, and completion."}
          </p>
          {searchQuery || selectedStatus !== "all" || favoritesOnly || selectedPlatform !== "all" ? (
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setSearchQuery("");
                setSelectedStatus("all");
                setSelectedPlatform("all");
                setFavoritesOnly(false);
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
              Add Game
            </Button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
          {games.map((game) => (
            <Card
              key={game.id}
              onClick={() => setDetailGame(game)}
              className="group hover:border-[var(--color-ink)] transition-colors cursor-pointer flex flex-col justify-between overflow-hidden"
            >
              {/* Cover / Poster */}
              <div className="relative aspect-[3/4] w-full bg-[var(--color-paper)] overflow-hidden border-b border-[var(--color-rule-subtle)]">
                {game.remote_artwork_url ? (
                  <img
                    src={game.remote_artwork_url}
                    alt={game.title}
                    className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    onError={(e) => {
                      (e.target as HTMLElement).style.display = "none";
                    }}
                  />
                ) : (
                  <div className="w-full h-full flex flex-col items-center justify-center p-4 text-center">
                    <Gamepad2 className="w-10 h-10 text-[var(--color-muted)] mb-2" />
                    <span className="text-xs font-semibold text-[var(--color-muted)] line-clamp-2">
                      {game.title}
                    </span>
                  </div>
                )}

                {/* Status Pill Badge */}
                <div className="absolute top-2 left-2">
                  <Badge variant={game.status === "Completed" ? "success" : "subtle"}>
                    {game.status}
                  </Badge>
                </div>

                {/* Favorite Star */}
                <button
                  onClick={(e) => handleToggleFavorite(game, e)}
                  title={game.is_favorite ? "Unstar" : "Star"}
                  className="absolute top-2 right-2 p-1.5 rounded-xl bg-[var(--color-paper)] backdrop-blur-md border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-accent)] transition-colors"
                >
                  <Star
                    className={`w-3.5 h-3.5 ${
                      game.is_favorite ? "fill-[var(--color-accent)] text-[var(--color-accent)]" : ""
                    }`}
                  />
                </button>
              </div>

              {/* Card Body */}
              <CardHeader className="p-3 pb-1">
                <CardTitle className="text-sm truncate group-hover:text-[var(--color-accent)] transition-colors">
                  {game.title}
                </CardTitle>
                <div className="flex items-center gap-1.5 text-[11px] text-[var(--color-muted)]">
                  {game.developer && <span>{game.developer}</span>}
                  {game.release_year && <span>• {game.release_year}</span>}
                </div>
              </CardHeader>

              <CardContent className="p-3 pt-1 space-y-2.5">
                {/* Platform Badges */}
                <div className="flex flex-wrap gap-1">
                  {game.platforms.map((p) => (
                    <span
                      key={p.id}
                      className="text-[10px] bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] px-1.5 py-0.5 rounded"
                    >
                      {p.name}
                    </span>
                  ))}
                </div>

                {/* Completion Progress */}
                <ProgressBar
                  current={game.completion_percentage}
                  total={100}
                  unit="%"
                  showText={false}
                />
                <div className="flex items-center justify-between text-[11px] font-mono text-[var(--color-ink-2)]">
                  <span>{game.completion_percentage}% done</span>
                  <span className="flex items-center gap-1">
                    <Clock className="w-3 h-3 text-[var(--color-muted)]" />
                    {game.hours_played}h
                  </span>
                </div>

                {/* Rating & Actions Footer */}
                <div className="flex items-center justify-between pt-1 border-t border-[var(--color-rule-subtle)]">
                  <RatingStars value={game.rating} readOnly size="sm" />
                  <div className="flex items-center gap-1">
                    <button
                      onClick={(e) => startEdit(game, e)}
                      title="Edit game"
                      className="p-1 rounded hover:bg-[var(--color-paper-2)] text-[var(--color-muted)] hover:text-[var(--color-ink)]"
                    >
                      <Edit3 className="w-3.5 h-3.5" />
                    </button>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        setDeleteCandidate(game);
                      }}
                      title="Delete game"
                      className="p-1 rounded-xl hover:bg-[var(--color-danger-soft)] text-[var(--color-muted)] hover:text-[var(--color-danger)]"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}

      {/* Add / Edit Game Modal */}
      {(addModalOpen || editGame) && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => {
            setAddModalOpen(false);
            setEditGame(null);
          }}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4 max-h-[90vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <h2 className="text-base font-bold text-[var(--color-ink)]">
                {editGame ? "Edit Game Record" : "Add Game to Library"}
              </h2>
            </div>

            {formError && (
              <div className="p-2.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 text-[var(--color-danger)] text-xs">
                {formError}
              </div>
            )}

            <form
              onSubmit={editGame ? handleUpdateGame : handleCreateGame}
              className="space-y-3.5 text-xs"
            >
              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Title *
                </label>
                <input
                  type="text"
                  value={formTitle}
                  onChange={(e) => setFormTitle(e.target.value)}
                  placeholder="e.g. Elden Ring"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  required
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Cover Artwork URL
                </label>
                <input
                  type="url"
                  value={formArtwork}
                  onChange={(e) => setFormArtwork(e.target.value)}
                  placeholder="https://example.com/cover.jpg"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Developer
                  </label>
                  <input
                    type="text"
                    value={formDeveloper}
                    onChange={(e) => setFormDeveloper(e.target.value)}
                    placeholder="e.g. FromSoftware"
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
                    placeholder="e.g. 2022"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Backlog Status
                  </label>
                  <select
                    value={formStatus}
                    onChange={(e) => setFormStatus(e.target.value)}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  >
                    {GAME_STATUSES.map((st) => (
                      <option key={st} value={st}>
                        {st}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Hours Played
                  </label>
                  <input
                    type="number"
                    min="0"
                    step="0.5"
                    value={formHours}
                    onChange={(e) => setFormHours(Math.max(0, Number(e.target.value)))}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Completion Percentage: {formCompletion}%
                </label>
                <input
                  type="range"
                  min="0"
                  max="100"
                  step="1"
                  value={formCompletion}
                  onChange={(e) => setFormCompletion(Number(e.target.value))}
                  className="w-full accent-[var(--color-accent)]"
                />
              </div>

              {/* Platforms Multi-select */}
              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Platforms
                </label>
                <div className="flex flex-wrap gap-1.5">
                  {platforms.map((p) => {
                    const selected = formPlatforms.includes(p.id);
                    return (
                      <button
                        type="button"
                        key={p.id}
                        onClick={() => {
                          setFormPlatforms(
                            selected
                              ? formPlatforms.filter((id) => id !== p.id)
                              : [...formPlatforms, p.id]
                          );
                        }}
                        className={`px-2.5 py-1 rounded text-xs transition-colors cursor-pointer border ${
                          selected
                            ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)] text-[var(--color-accent)]"
                            : "bg-[var(--color-paper)] border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-ink)]"
                        }`}
                      >
                        {p.name}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Personal Rating (1-10)
                </label>
                <RatingStars value={formRating} onChange={setFormRating} max={10} />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Tags (comma separated)
                </label>
                <input
                  type="text"
                  value={formTags}
                  onChange={(e) => setFormTags(e.target.value)}
                  placeholder="rpg, open-world, souls"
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
                  placeholder="Build notes, bosses, or backlog reminders..."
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
                    setEditGame(null);
                  }}
                >
                  Cancel
                </Button>
                <Button variant="accent" size="sm" type="submit" disabled={isSubmitting}>
                  {isSubmitting ? "Saving..." : editGame ? "Update Game" : "Save Game"}
                </Button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Detail Modal */}
      {detailGame && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => setDetailGame(null)}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <div>
                <h2 className="text-base font-bold text-[var(--color-ink)]">{detailGame.title}</h2>
                <p className="text-xs text-[var(--color-ink-2)]">
                  {detailGame.developer} {detailGame.release_year ? `(${detailGame.release_year})` : ""}
                </p>
              </div>
              <Badge variant={detailGame.status === "Completed" ? "success" : "subtle"}>
                {detailGame.status}
              </Badge>
            </div>

            <div className="space-y-3">
              <div>
                <span className="text-[11px] text-[var(--color-muted)] block mb-1">Completion Progress</span>
                <ProgressBar
                  current={detailGame.completion_percentage}
                  total={100}
                  unit="%"
                />
              </div>

              <div className="flex items-center justify-between text-xs py-1 border-b border-[var(--color-rule-subtle)]">
                <span className="text-[var(--color-ink-2)]">Hours Played</span>
                <span className="font-mono text-[var(--color-ink)]">{detailGame.hours_played} hours</span>
              </div>

              <div className="flex items-center justify-between text-xs py-1 border-b border-[var(--color-rule-subtle)]">
                <span className="text-[var(--color-ink-2)]">Rating</span>
                <RatingStars value={detailGame.rating} readOnly size="sm" />
              </div>

              {detailGame.platforms.length > 0 && (
                <div className="py-1">
                  <span className="text-[11px] text-[var(--color-muted)] block mb-1">Platforms</span>
                  <div className="flex flex-wrap gap-1">
                    {detailGame.platforms.map((p) => (
                      <Badge key={p.id} variant="outline">
                        {p.name}
                      </Badge>
                    ))}
                  </div>
                </div>
              )}

              {detailGame.notes && (
                <div className="p-3 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink-2)]">
                  <span className="text-[10px] uppercase font-semibold text-[var(--color-muted)] block mb-1">
                    Personal Notes
                  </span>
                  <p className="whitespace-pre-wrap">{detailGame.notes}</p>
                </div>
              )}
            </div>

            <div className="pt-3 border-t border-[var(--color-rule-subtle)] flex items-center justify-between">
              <Button
                variant="outline"
                size="sm"
                onClick={() => setCollectionCandidate(detailGame)}
                className="gap-1.5"
              >
                <Layers className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                <span>Add to Collection</span>
              </Button>
              <div className="flex gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    const g = detailGame;
                    setDetailGame(null);
                    startEdit(g);
                  }}
                >
                  Edit
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setDetailGame(null)}>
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
            deletion tombstone will be created for synchronization.
          </>
        }
        onCancel={() => setDeleteCandidate(null)}
        onConfirm={handleDeleteGame}
      />

      {/* Collection Modal */}
      {collectionCandidate && (
        <CollectionModal
          isOpen={true}
          onClose={() => setCollectionCandidate(null)}
          entityType="game"
          entityId={collectionCandidate.id}
          entityTitle={collectionCandidate.title}
        />
      )}
    </div>
  );
};
