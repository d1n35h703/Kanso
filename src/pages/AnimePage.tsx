import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { useEscapeKey } from "../hooks/useEscapeKey";
import { useInboxSyncRefresh } from "../hooks/useInboxSyncRefresh";
import { Tv, Plus, Star, Sparkles, Edit3, Trash2, Layers } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card, CardHeader, CardTitle, CardContent } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { ProgressBar } from "../components/media/ProgressBar";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";
import { ConfirmDeleteModal } from "../components/ui/ConfirmDeleteModal";
import { parseCommaTags } from "../lib/utils";

export interface Anime {
  id: string;
  title: string;
  romaji_title: string | null;
  english_title: string | null;
  native_title: string | null;
  remote_artwork_url: string | null;
  local_artwork_path: string | null;
  artwork_provider: string;
  studio: string | null;
  format: string;
  season: string | null;
  release_year: number | null;
  episodes_total: number | null;
  episodes_watched: number;
  status: string;
  rating: number | null;
  is_favorite: boolean;
  genres: string | null;
  notes: string | null;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface AnimeMetadataItem {
  title: string;
  romaji_title: string | null;
  english_title: string | null;
  native_title: string | null;
  remote_artwork_url: string | null;
  studio: string | null;
  format: string;
  season: string | null;
  release_year: number | null;
  episodes_total: number | null;
  genres: string | null;
  description: string | null;
}

export const ANIME_STATUSES = ["Plan to Watch", "Watching", "Completed", "Dropped", "On Hold"];
export const ANIME_FORMATS = ["all", "TV", "Movie", "OVA", "ONA", "Special"];

export const AnimePage: React.FC<{ isTauriEnv?: boolean }> = () => {
  const [animeList, setAnimeList] = useState<Anime[]>([]);
  const [selectedStatus, setSelectedStatus] = useState<string>("all");
  const [selectedFormat, setSelectedFormat] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [isLoading, setIsLoading] = useState(true);
  const [, startTransition] = useTransition();

  // Modals
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [editAnime, setEditAnime] = useState<Anime | null>(null);
  const [detailAnime, setDetailAnime] = useState<Anime | null>(null);
  const [deleteCandidate, setDeleteCandidate] = useState<Anime | null>(null);
  const [collectionCandidate, setCollectionCandidate] = useState<Anime | null>(null);

  // Metadata Search Modal
  const [metaSearchOpen, setMetaSearchOpen] = useState(false);
  const [metaSearchQuery, setMetaSearchQuery] = useState("");
  const [metaResults, setMetaResults] = useState<AnimeMetadataItem[]>([]);
  const [isSearchingMeta, setIsSearchingMeta] = useState(false);

  useEscapeKey(addModalOpen || !!detailAnime || metaSearchOpen, () => {
    if (metaSearchOpen) {
      setMetaSearchOpen(false);
    } else if (addModalOpen) {
      setAddModalOpen(false);
      setEditAnime(null);
    } else if (detailAnime) {
      setDetailAnime(null);
    }
  });

  // Form State
  const [formTitle, setFormTitle] = useState("");
  const [formRomaji, setFormRomaji] = useState("");
  const [formEnglish, setFormEnglish] = useState("");
  const [formArtwork, setFormArtwork] = useState("");
  const [formStudio, setFormStudio] = useState("");
  const [formFormat, setFormFormat] = useState("TV");
  const [formSeason, setFormSeason] = useState("Fall");
  const [formYear, setFormYear] = useState<number | "">("");
  const [formTotal, setFormTotal] = useState<number | "">("");
  const [formWatched, setFormWatched] = useState<number>(0);
  const [formStatus, setFormStatus] = useState("Plan to Watch");
  const [formRating, setFormRating] = useState<number | null>(null);
  const [formFavorite, setFormFavorite] = useState(false);
  const [formGenres, setFormGenres] = useState("");
  const [formTags, setFormTags] = useState("");
  const [formNotes, setFormNotes] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const debouncedSearch = useDebouncedValue(searchQuery, 150);

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    invoke<Anime[]>("list_anime_cmd", {
      filter: {
        status: selectedStatus === "all" ? null : selectedStatus,
        format: selectedFormat === "all" ? null : selectedFormat,
        is_favorite: favoritesOnly ? true : null,
        query: debouncedSearch.trim() || null,
      },
    })
      .then((list) => {
        if (!active) return;
        startTransition(() => {
          setAnimeList(Array.isArray(list) ? list : []);
        });
      })
      .catch((err) => console.error("Failed to load anime:", err))
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [selectedStatus, selectedFormat, favoritesOnly, debouncedSearch]);

  useInboxSyncRefresh(() => {
    void loadData();
  });

  async function loadData() {
    setIsLoading(true);
    try {
      const list = await invoke<Anime[]>("list_anime_cmd", {
        filter: {
          status: selectedStatus === "all" ? null : selectedStatus,
          format: selectedFormat === "all" ? null : selectedFormat,
          is_favorite: favoritesOnly ? true : null,
          query: debouncedSearch.trim() || null,
        },
      });

      startTransition(() => {
        setAnimeList(Array.isArray(list) ? list : []);
      });
    } catch (err) {
      console.error("Failed to load anime:", err);
    } finally {
      setIsLoading(false);
    }
  }

  function resetForm() {
    setFormTitle("");
    setFormRomaji("");
    setFormEnglish("");
    setFormArtwork("");
    setFormStudio("");
    setFormFormat("TV");
    setFormSeason("");
    setFormYear("");
    setFormTotal("");
    setFormWatched(0);
    setFormStatus("Plan to Watch");
    setFormRating(null);
    setFormFavorite(false);
    setFormGenres("");
    setFormTags("");
    setFormNotes("");
    setFormError(null);
  }

  function startEdit(item: Anime, e?: React.MouseEvent) {
    if (e) e.stopPropagation();
    setEditAnime(item);
    setFormTitle(item.title);
    setFormRomaji(item.romaji_title ?? "");
    setFormEnglish(item.english_title ?? "");
    setFormArtwork(item.remote_artwork_url ?? "");
    setFormStudio(item.studio ?? "");
    setFormFormat(item.format);
    setFormSeason(item.season ?? "");
    setFormYear(item.release_year ?? "");
    setFormTotal(item.episodes_total ?? "");
    setFormWatched(item.episodes_watched);
    setFormStatus(item.status);
    setFormRating(item.rating);
    setFormFavorite(item.is_favorite);
    setFormGenres(item.genres ?? "");
    setFormTags(item.tags.join(", "));
    setFormNotes(item.notes ?? "");
    setFormError(null);
  }

  function fillFromMetadata(meta: AnimeMetadataItem) {
    setFormTitle(meta.title);
    setFormRomaji(meta.romaji_title ?? "");
    setFormEnglish(meta.english_title ?? "");
    setFormArtwork(meta.remote_artwork_url ?? "");
    setFormStudio(meta.studio ?? "");
    setFormFormat(meta.format);
    setFormSeason(meta.season ?? "Fall");
    setFormYear(meta.release_year ?? "");
    setFormTotal(meta.episodes_total ?? "");
    setFormGenres(meta.genres ?? "");
    if (meta.description) {
      setFormNotes(meta.description.slice(0, 300));
    }
    setMetaSearchOpen(false);
  }

  async function handleSearchMetadata(e: React.FormEvent) {
    e.preventDefault();
    if (!metaSearchQuery.trim()) return;

    setIsSearchingMeta(true);
    try {
      const res = await invoke<AnimeMetadataItem[]>("search_anime_metadata_cmd", {
        query: metaSearchQuery.trim(),
      });
      setMetaResults(Array.isArray(res) ? res : []);
    } catch (err) {
      console.error("AniList search failed:", err);
      alert(`AniList search failed: ${err}`);
    } finally {
      setIsSearchingMeta(false);
    }
  }

  async function handleCreateAnime(e: React.FormEvent) {
    e.preventDefault();
    if (!formTitle.trim()) {
      setFormError("Title is required");
      return;
    }

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);
      await invoke("create_anime_cmd", {
        input: {
          title: formTitle.trim(),
          romaji_title: formRomaji.trim() || null,
          english_title: formEnglish.trim() || null,
          remote_artwork_url: formArtwork.trim() || null,
          studio: formStudio.trim() || null,
          format: formFormat,
          season: formSeason || null,
          release_year: formYear !== "" ? Number(formYear) : null,
          episodes_total: formTotal !== "" ? Number(formTotal) : null,
          episodes_watched: formWatched,
          status: formStatus,
          rating: formRating,
          is_favorite: formFavorite,
          genres: formGenres.trim() || null,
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

  async function handleUpdateAnime(e: React.FormEvent) {
    e.preventDefault();
    if (!editAnime) return;

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);
      await invoke("update_anime_cmd", {
        input: {
          id: editAnime.id,
          title: formTitle.trim() || null,
          romaji_title: formRomaji.trim() || null,
          english_title: formEnglish.trim() || null,
          remote_artwork_url: formArtwork.trim() || null,
          studio: formStudio.trim() || null,
          format: formFormat,
          season: formSeason || null,
          release_year: formYear !== "" ? Number(formYear) : null,
          episodes_total: formTotal !== "" ? Number(formTotal) : null,
          episodes_watched: formWatched,
          status: formStatus,
          rating: formRating,
          is_favorite: formFavorite,
          genres: formGenres.trim() || null,
          notes: formNotes.trim() || null,
          tags: tagsArray,
        },
      });

      setEditAnime(null);
      resetForm();
      loadData();
    } catch (err: unknown) {
      setFormError(String(err));
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleQuickIncrement(item: Anime, e: React.MouseEvent) {
    e.stopPropagation();
    try {
      await invoke("increment_anime_episode_cmd", { id: item.id });
      loadData();
    } catch (err) {
      console.error("Increment failed:", err);
    }
  }

  async function handleDeleteAnime() {
    if (!deleteCandidate) return;
    try {
      await invoke("delete_anime_cmd", { id: deleteCandidate.id });
      setDeleteCandidate(null);
      if (detailAnime?.id === deleteCandidate.id) {
        setDetailAnime(null);
      }
      loadData();
    } catch (err) {
      alert(`Delete failed: ${err}`);
    }
  }

  async function handleToggleFavorite(item: Anime, e: React.MouseEvent) {
    e.stopPropagation();
    try {
      await invoke("update_anime_cmd", {
        input: {
          id: item.id,
          is_favorite: !item.is_favorite,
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
            <Tv className="w-5 h-5" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-[var(--color-ink)]">Anime</h1>
            <p className="text-xs text-[var(--color-ink-2)] mt-0.5">
              Track anime shows, episodes, and ratings.
            </p>
          </div>
        </div>

        {/* Format Selector */}
        <select
          value={selectedFormat}
          onChange={(e) => setSelectedFormat(e.target.value)}
          className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink)] px-3 py-1.5 rounded-xl outline-none focus:border-[var(--color-accent)]"
        >
          {ANIME_FORMATS.map((fmt) => (
            <option key={fmt} value={fmt}>
              {fmt === "all" ? "All Formats" : fmt}
            </option>
          ))}
        </select>
      </div>

      {/* Toolbar */}
      <MediaToolbar
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        statusList={ANIME_STATUSES}
        selectedStatus={selectedStatus}
        onStatusChange={setSelectedStatus}
        favoritesOnly={favoritesOnly}
        onToggleFavorites={() => setFavoritesOnly(!favoritesOnly)}
        onAddNew={() => {
          resetForm();
          setAddModalOpen(true);
        }}
        addNewLabel="Add Anime"
      />

      {/* Anime Grid */}
      {isLoading ? (
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {[1, 2, 3, 4, 5].map((n) => (
            <Card key={n} className="animate-pulse h-72 bg-[var(--color-surface)]" />
          ))}
        </div>
      ) : animeList.length === 0 ? (
        <div className="py-16 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-2xl bg-[var(--color-surface)] space-y-3">
          <Tv className="w-10 h-10 text-[var(--color-muted)] mx-auto stroke-1" />
          <h3 className="text-sm font-semibold text-[var(--color-ink)]">No anime found</h3>
          <p className="text-xs text-[var(--color-ink-2)] max-w-md mx-auto">
            {searchQuery || selectedStatus !== "all" || favoritesOnly || selectedFormat !== "all"
              ? "No titles match your filter criteria."
              : "Start by logging a series you're watching or plan to experience."}
          </p>
          {searchQuery || selectedStatus !== "all" || favoritesOnly || selectedFormat !== "all" ? (
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setSearchQuery("");
                setSelectedStatus("all");
                setSelectedFormat("all");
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
              Add Anime
            </Button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {animeList.map((item) => (
            <Card
              key={item.id}
              onClick={() => setDetailAnime(item)}
              className="group hover:border-[var(--color-ink)] transition-colors cursor-pointer flex flex-col justify-between overflow-hidden"
            >
              {/* Poster Art */}
              <div className="relative aspect-[2/3] w-full bg-[var(--color-paper)] overflow-hidden border-b border-[var(--color-rule-subtle)]">
                {item.remote_artwork_url ? (
                  <img
                    src={item.remote_artwork_url}
                    alt={item.title}
                    className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    onError={(e) => {
                      (e.target as HTMLElement).style.display = "none";
                    }}
                  />
                ) : (
                  <div className="w-full h-full flex flex-col items-center justify-center p-3 text-center">
                    <Tv className="w-8 h-8 text-[var(--color-muted)] mb-2" />
                    <span className="text-xs font-semibold text-[var(--color-muted)] line-clamp-2">
                      {item.title}
                    </span>
                  </div>
                )}

                {/* Format Badge */}
                <div className="absolute top-2 left-2">
                  <Badge variant={item.status === "Completed" ? "success" : "subtle"}>
                    {item.format}
                  </Badge>
                </div>

                {/* Favorite Star */}
                <button
                  onClick={(e) => handleToggleFavorite(item, e)}
                  title={item.is_favorite ? "Unstar" : "Star"}
                  className="absolute top-2 right-2 p-1.5 rounded-xl bg-[var(--color-paper)] backdrop-blur-md border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-accent)] transition-colors"
                >
                  <Star
                    className={`w-3.5 h-3.5 ${
                      item.is_favorite ? "fill-[var(--color-accent)] text-[var(--color-accent)]" : ""
                    }`}
                  />
                </button>
              </div>

              {/* Card Body */}
              <CardHeader className="p-3 pb-1">
                <CardTitle className="text-xs truncate group-hover:text-[var(--color-accent)] transition-colors">
                  {item.title}
                </CardTitle>
                <div className="text-[11px] text-[var(--color-muted)] truncate">
                  {item.romaji_title && item.romaji_title !== item.title ? item.romaji_title : item.studio || "Unknown Studio"}
                </div>
              </CardHeader>

              <CardContent className="p-3 pt-1 space-y-2">
                {/* Progress bar */}
                <ProgressBar
                  current={item.episodes_watched}
                  total={item.episodes_total}
                  unit="ep"
                  showText={false}
                />

                <div className="flex items-center justify-between text-[11px] font-mono text-[var(--color-ink-2)]">
                  <span>
                    Ep {item.episodes_watched}
                    {item.episodes_total ? ` / ${item.episodes_total}` : " (Ongoing)"}
                  </span>
                  <RatingStars value={item.rating} readOnly size="sm" />
                </div>

                {/* Quick +1 Episode increment button */}
                <div className="flex items-center justify-between pt-1 border-t border-[var(--color-rule-subtle)]">
                  <button
                    onClick={(e) => handleQuickIncrement(item, e)}
                    disabled={item.episodes_total ? item.episodes_watched >= item.episodes_total : false}
                    className="flex items-center gap-1 text-[11px] font-semibold text-[var(--color-accent)] hover:text-[var(--color-accent)] bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] hover:border-[var(--color-accent)] px-2 py-0.5 rounded-xl transition-colors cursor-pointer disabled:opacity-50"
                  >
                    <Plus className="w-3 h-3" />
                    <span>+1 Ep</span>
                  </button>

                  <div className="flex items-center gap-1">
                    <button
                      onClick={(e) => startEdit(item, e)}
                      title="Edit anime"
                      className="p-1 rounded hover:bg-[var(--color-paper-2)] text-[var(--color-muted)] hover:text-[var(--color-ink)]"
                    >
                      <Edit3 className="w-3 h-3" />
                    </button>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        setDeleteCandidate(item);
                      }}
                      title="Delete anime"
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

      {/* Add / Edit Anime Modal */}
      {(addModalOpen || editAnime) && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => {
            setAddModalOpen(false);
            setEditAnime(null);
          }}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4 max-h-[90vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <h2 className="text-base font-bold text-[var(--color-ink)]">
                {editAnime ? "Edit Anime Record" : "Add Anime to Library"}
              </h2>
              {!editAnime && (
                <Button
                  variant="outline"
                  size="sm"
                  type="button"
                  onClick={() => {
                    setMetaSearchQuery(formTitle);
                    setMetaSearchOpen(true);
                  }}
                  className="gap-1.5 text-xs text-[var(--color-accent)]"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  <span>Search AniList</span>
                </Button>
              )}
            </div>

            {formError && (
              <div className="p-2.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 text-[var(--color-danger)] text-xs">
                {formError}
              </div>
            )}

            <form
              onSubmit={editAnime ? handleUpdateAnime : handleCreateAnime}
              className="space-y-3.5 text-xs"
            >
              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Primary Title *
                </label>
                <input
                  type="text"
                  value={formTitle}
                  onChange={(e) => setFormTitle(e.target.value)}
                  placeholder="e.g. Frieren: Beyond Journey's End"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  required
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Romaji Title
                  </label>
                  <input
                    type="text"
                    value={formRomaji}
                    onChange={(e) => setFormRomaji(e.target.value)}
                    placeholder="Sousou no Frieren"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    English Title
                  </label>
                  <input
                    type="text"
                    value={formEnglish}
                    onChange={(e) => setFormEnglish(e.target.value)}
                    placeholder="Frieren: Beyond Journey's End"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Poster Artwork URL
                </label>
                <input
                  type="url"
                  value={formArtwork}
                  onChange={(e) => setFormArtwork(e.target.value)}
                  placeholder="https://example.com/poster.jpg"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Studio
                  </label>
                  <input
                    type="text"
                    value={formStudio}
                    onChange={(e) => setFormStudio(e.target.value)}
                    placeholder="Madhouse"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Format
                  </label>
                  <select
                    value={formFormat}
                    onChange={(e) => setFormFormat(e.target.value)}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  >
                    <option value="TV">TV</option>
                    <option value="Movie">Movie</option>
                    <option value="OVA">OVA</option>
                    <option value="ONA">ONA</option>
                    <option value="Special">Special</option>
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Release Year
                  </label>
                  <input
                    type="number"
                    value={formYear}
                    onChange={(e) => setFormYear(e.target.value === "" ? "" : Number(e.target.value))}
                    placeholder="2023"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
              </div>

              <div className="grid grid-cols-3 gap-3">
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Status
                  </label>
                  <select
                    value={formStatus}
                    onChange={(e) => setFormStatus(e.target.value)}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  >
                    {ANIME_STATUSES.map((st) => (
                      <option key={st} value={st}>
                        {st}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Watched Eps
                  </label>
                  <input
                    type="number"
                    min="0"
                    value={formWatched}
                    onChange={(e) => setFormWatched(Math.max(0, Number(e.target.value)))}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Total Eps (blank = ongoing)
                  </label>
                  <input
                    type="number"
                    min="1"
                    value={formTotal}
                    onChange={(e) => setFormTotal(e.target.value === "" ? "" : Number(e.target.value))}
                    placeholder="Ongoing"
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                  />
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
                  Genres (comma separated)
                </label>
                <input
                  type="text"
                  value={formGenres}
                  onChange={(e) => setFormGenres(e.target.value)}
                  placeholder="Fantasy, Adventure, Drama"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                  Notes
                </label>
                <textarea
                  value={formNotes}
                  onChange={(e) => setFormNotes(e.target.value)}
                  rows={2}
                  placeholder="Arc thoughts, favorites, character notes..."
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
                    setEditAnime(null);
                  }}
                >
                  Cancel
                </Button>
                <Button variant="accent" size="sm" type="submit" disabled={isSubmitting}>
                  {isSubmitting ? "Saving..." : editAnime ? "Update Anime" : "Save Anime"}
                </Button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* AniList Metadata Search Modal */}
      {metaSearchOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => setMetaSearchOpen(false)}
        >
          <div
            className="w-full max-w-xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4 max-h-[85vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <div className="flex items-center gap-2">
                <Sparkles className="w-4 h-4 text-[var(--color-accent)]" />
                <h3 className="text-sm font-bold text-[var(--color-ink)]">Search AniList (Zero Cost)</h3>
              </div>
            </div>

            <form onSubmit={handleSearchMetadata} className="flex gap-2">
              <input
                type="text"
                placeholder="Search anime title on AniList..."
                value={metaSearchQuery}
                onChange={(e) => setMetaSearchQuery(e.target.value)}
                className="flex-1 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
                autoFocus
              />
              <Button variant="accent" size="sm" type="submit" disabled={isSearchingMeta}>
                {isSearchingMeta ? "Searching..." : "Search"}
              </Button>
            </form>

            <div className="space-y-2">
              {metaResults.map((item, idx) => (
                <div
                  key={idx}
                  onClick={() => fillFromMetadata(item)}
                  className="flex items-center justify-between p-3 rounded-2xl border border-[var(--color-rule-subtle)] bg-[var(--color-paper)] hover:border-[var(--color-accent)] hover:bg-[var(--color-paper-2)] transition-colors cursor-pointer gap-3"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    {item.remote_artwork_url && (
                      <img
                        src={item.remote_artwork_url}
                        alt=""
                        className="w-10 h-14 object-cover rounded shrink-0 bg-[var(--color-surface)]"
                      />
                    )}
                    <div className="min-w-0">
                      <div className="text-xs font-bold text-[var(--color-ink)] truncate">
                        {item.title}
                      </div>
                      <div className="text-[11px] text-[var(--color-muted)] truncate">
                        {item.romaji_title && item.romaji_title !== item.title ? `${item.romaji_title} • ` : ""}
                        {item.format} • {item.episodes_total ? `${item.episodes_total} eps` : "Ongoing"}
                      </div>
                      {item.studio && (
                        <div className="text-[10px] text-[var(--color-accent)] truncate">{item.studio}</div>
                      )}
                    </div>
                  </div>
                  <Button variant="outline" size="sm" type="button" className="shrink-0 text-xs">
                    Select
                  </Button>
                </div>
              ))}
            </div>

            <div className="flex justify-end pt-2 border-t border-[var(--color-rule-subtle)]">
              <Button variant="ghost" size="sm" onClick={() => setMetaSearchOpen(false)}>
                Cancel
              </Button>
            </div>
          </div>
        </div>
      )}

      {/* Detail View Modal */}
      {detailAnime && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => setDetailAnime(null)}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <div>
                <h2 className="text-base font-bold text-[var(--color-ink)]">{detailAnime.title}</h2>
                {detailAnime.romaji_title && (
                  <p className="text-xs font-mono text-[var(--color-accent)]">{detailAnime.romaji_title}</p>
                )}
                <p className="text-xs text-[var(--color-ink-2)] mt-0.5">
                  {detailAnime.studio || "Unknown Studio"} • {detailAnime.format} • {detailAnime.season || ""} {detailAnime.release_year || ""}
                </p>
              </div>
              <Badge variant={detailAnime.status === "Completed" ? "success" : "subtle"}>
                {detailAnime.status}
              </Badge>
            </div>

            <div className="space-y-3">
              <div>
                <span className="text-[11px] text-[var(--color-muted)] block mb-1">Episode Progress</span>
                <ProgressBar
                  current={detailAnime.episodes_watched}
                  total={detailAnime.episodes_total}
                  unit="ep"
                />
              </div>

              <div className="flex items-center justify-between text-xs py-1 border-b border-[var(--color-rule-subtle)]">
                <span className="text-[var(--color-ink-2)]">Rating</span>
                <RatingStars value={detailAnime.rating} readOnly size="sm" />
              </div>

              {detailAnime.genres && (
                <div className="text-xs">
                  <span className="text-[var(--color-muted)] block text-[10px] mb-1">Genres</span>
                  <div className="flex flex-wrap gap-1">
                    {detailAnime.genres.split(",").map((g) => (
                      <Badge key={g.trim()} variant="outline">
                        {g.trim()}
                      </Badge>
                    ))}
                  </div>
                </div>
              )}

              {detailAnime.notes && (
                <div className="p-3 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-ink-2)]">
                  <span className="text-[10px] uppercase font-semibold text-[var(--color-muted)] block mb-1">
                    Notes & Impressions
                  </span>
                  <p className="whitespace-pre-wrap">{detailAnime.notes}</p>
                </div>
              )}
            </div>

            <div className="pt-3 border-t border-[var(--color-rule-subtle)] flex items-center justify-between">
              <Button
                variant="outline"
                size="sm"
                onClick={() => setCollectionCandidate(detailAnime)}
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
                    const a = detailAnime;
                    setDetailAnime(null);
                    startEdit(a);
                  }}
                >
                  Edit
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setDetailAnime(null)}>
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
        onConfirm={handleDeleteAnime}
      />

      {/* Collection Modal */}
      {collectionCandidate && (
        <CollectionModal
          isOpen={true}
          onClose={() => setCollectionCandidate(null)}
          entityType="anime"
          entityId={collectionCandidate.id}
          entityTitle={collectionCandidate.title}
        />
      )}
    </div>
  );
};
