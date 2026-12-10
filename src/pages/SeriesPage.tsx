import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { useEscapeKey } from "../hooks/useEscapeKey";
import { useInboxSyncRefresh } from "../hooks/useInboxSyncRefresh";
import { Tv2, Plus, Star, Edit3, Trash2, Layers, ChevronDown, ChevronRight, CheckSquare, Square } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { ProgressBar } from "../components/media/ProgressBar";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";
import { ConfirmDeleteModal } from "../components/ui/ConfirmDeleteModal";

export interface SeriesEpisode {
  id: string;
  series_id: string;
  season_id: string;
  episode_number: number;
  title: string | null;
  air_date: string | null;
  is_watched: boolean;
  watched_at: string | null;
}

export interface SeriesSeason {
  id: string;
  series_id: string;
  season_number: number;
  title: string | null;
  episode_count: number;
  episodes: SeriesEpisode[];
}

export interface Series {
  id: string;
  title: string;
  remote_artwork_url: string | null;
  local_artwork_path: string | null;
  remote_backdrop_url: string | null;
  local_backdrop_path: string | null;
  artwork_provider: string;
  network: string | null;
  start_year: number | null;
  end_year: number | null;
  genres: string | null;
  status: string;
  rating: number | null;
  is_favorite: boolean;
  total_seasons: number;
  total_episodes: number;
  watched_episodes: number;
  notes: string | null;
  seasons: SeriesSeason[];
  tags: string[];
  created_at: string;
  updated_at: string;
}

export const SERIES_STATUSES = ["Plan to Watch", "Watching", "Completed", "Dropped", "On Hold"];

export const SeriesPage: React.FC<{ isTauriEnv?: boolean }> = () => {
  const [seriesList, setSeriesList] = useState<Series[]>([]);
  const [selectedStatus, setSelectedStatus] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [isLoading, setIsLoading] = useState(true);
  const [, startTransition] = useTransition();

  // Modals
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [editSeries, setEditSeries] = useState<Series | null>(null);
  const [detailSeries, setDetailSeries] = useState<Series | null>(null);
  const [deleteCandidate, setDeleteCandidate] = useState<Series | null>(null);
  const [collectionCandidate, setCollectionCandidate] = useState<Series | null>(null);
  const [addSeasonOpen, setAddSeasonOpen] = useState(false);

  useEscapeKey(addSeasonOpen || addModalOpen || !!detailSeries, () => {
    if (addSeasonOpen) {
      setAddSeasonOpen(false);
    } else if (addModalOpen) {
      setAddModalOpen(false);
      setEditSeries(null);
    } else if (detailSeries) {
      setDetailSeries(null);
    }
  });

  // Form State
  const [formTitle, setFormTitle] = useState("");
  const [formArtwork, setFormArtwork] = useState("");
  const [formBackdrop, setFormBackdrop] = useState("");
  const [formNetwork, setFormNetwork] = useState("");
  const [formStartYear, setFormStartYear] = useState<number | "">("");
  const [formEndYear, setFormEndYear] = useState<number | "">("");
  const [formGenres, setFormGenres] = useState("");
  const [formStatus, setFormStatus] = useState("Plan to Watch");
  const [formRating, setFormRating] = useState<number | null>(null);
  const [formFavorite, setFormFavorite] = useState(false);
  const [formTotalSeasons, setFormTotalSeasons] = useState<number | "">("");
  const [formTags, setFormTags] = useState("");
  const [formNotes, setFormNotes] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  // Add Season Form State
  const [seasonNumber, setSeasonNumber] = useState<number>(1);
  const [seasonTitle, setSeasonTitle] = useState("");
  const [seasonEpisodesCount, setSeasonEpisodesCount] = useState<number>(10);
  const [expandedSeasons, setExpandedSeasons] = useState<Record<string, boolean>>({});

  const debouncedSearch = useDebouncedValue(searchQuery, 150);

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    invoke<Series[]>("list_series_cmd", {
      filter: {
        query: debouncedSearch.trim() || null,
        status: selectedStatus === "all" ? null : selectedStatus,
        is_favorite: favoritesOnly ? true : null,
      },
    })
      .then((res) => {
        if (!active) return;
        startTransition(() => {
          setSeriesList(res);
          setDetailSeries((prev) => {
            if (!prev) return null;
            return res.find((s) => s.id === prev.id) ?? prev;
          });
        });
      })
      .catch((err) => console.error("Failed to load series:", err))
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [selectedStatus, favoritesOnly, debouncedSearch]);

  useInboxSyncRefresh(() => {
    void loadData();
  });

  const loadData = async () => {
    try {
      setIsLoading(true);
      const res = await invoke<Series[]>("list_series_cmd", {
        filter: {
          query: debouncedSearch.trim() || null,
          status: selectedStatus === "all" ? null : selectedStatus,
          is_favorite: favoritesOnly ? true : null,
        },
      });
      startTransition(() => {
        setSeriesList(res);
        // Refresh detail view if open using functional updater to avoid stale closure
        setDetailSeries((prev) => {
          if (!prev) return null;
          return res.find((s) => s.id === prev.id) ?? prev;
        });
      });
    } catch (err) {
      console.error("Failed to load series:", err);
    } finally {
      setIsLoading(false);
    }
  };

  const openAddModal = () => {
    setEditSeries(null);
    setFormTitle("");
    setFormArtwork("");
    setFormBackdrop("");
    setFormNetwork("");
    setFormStartYear("");
    setFormEndYear("");
    setFormGenres("");
    setFormStatus("Plan to Watch");
    setFormRating(null);
    setFormFavorite(false);
    setFormTotalSeasons("");
    setFormTags("");
    setFormNotes("");
    setFormError(null);
    setAddModalOpen(true);
  };

  const openEditModal = (series: Series) => {
    setEditSeries(series);
    setFormTitle(series.title);
    setFormArtwork(series.remote_artwork_url || "");
    setFormBackdrop(series.remote_backdrop_url || "");
    setFormNetwork(series.network || "");
    setFormStartYear(series.start_year || "");
    setFormEndYear(series.end_year || "");
    setFormGenres(series.genres || "");
    setFormStatus(series.status);
    setFormRating(series.rating);
    setFormFavorite(series.is_favorite);
    setFormTotalSeasons(series.total_seasons || "");
    setFormTags(series.tags.join(", "));
    setFormNotes(series.notes || "");
    setFormError(null);
    setAddModalOpen(true);
  };

  const handleSaveSeries = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!formTitle.trim()) {
      setFormError("Title is required");
      return;
    }

    try {
      setIsSubmitting(true);
      setFormError(null);

      const parsedTags = formTags
        .split(",")
        .map((t) => t.trim())
        .filter((t) => t.length > 0);

      if (editSeries) {
        await invoke("update_series_cmd", {
          input: {
            id: editSeries.id,
            title: formTitle.trim(),
            remote_artwork_url: formArtwork.trim() || null,
            remote_backdrop_url: formBackdrop.trim() || null,
            network: formNetwork.trim() || null,
            start_year: formStartYear === "" ? null : Number(formStartYear),
            end_year: formEndYear === "" ? null : Number(formEndYear),
            genres: formGenres.trim() || null,
            status: formStatus,
            rating: formRating,
            is_favorite: formFavorite,
            total_seasons: formTotalSeasons === "" ? null : Number(formTotalSeasons),
            notes: formNotes.trim() || null,
            tags: parsedTags,
          },
        });
      } else {
        await invoke("create_series_cmd", {
          input: {
            title: formTitle.trim(),
            remote_artwork_url: formArtwork.trim() || null,
            remote_backdrop_url: formBackdrop.trim() || null,
            network: formNetwork.trim() || null,
            start_year: formStartYear === "" ? null : Number(formStartYear),
            end_year: formEndYear === "" ? null : Number(formEndYear),
            genres: formGenres.trim() || null,
            status: formStatus,
            rating: formRating,
            is_favorite: formFavorite,
            total_seasons: formTotalSeasons === "" ? null : Number(formTotalSeasons),
            notes: formNotes.trim() || null,
            tags: parsedTags,
          },
        });
      }

      setAddModalOpen(false);
      await loadData();
    } catch (err: any) {
      setFormError(err.toString());
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleToggleFavorite = async (series: Series, e?: React.MouseEvent) => {
    e?.stopPropagation();
    try {
      await invoke("update_series_cmd", {
        input: {
          id: series.id,
          is_favorite: !series.is_favorite,
        },
      });
      await loadData();
    } catch (err) {
      console.error("Failed to toggle favorite:", err);
    }
  };

  const handleDelete = async () => {
    if (!deleteCandidate) return;
    try {
      await invoke("delete_series_cmd", { id: deleteCandidate.id });
      setDeleteCandidate(null);
      if (detailSeries?.id === deleteCandidate.id) {
        setDetailSeries(null);
      }
      await loadData();
    } catch (err) {
      console.error("Failed to delete series:", err);
    }
  };

  const handleToggleEpisode = async (episode: SeriesEpisode, e?: React.MouseEvent) => {
    e?.stopPropagation();
    try {
      await invoke("toggle_episode_watched_cmd", {
        episodeId: episode.id,
        isWatched: !episode.is_watched,
      });
      await loadData();
    } catch (err) {
      console.error("Failed to toggle episode:", err);
    }
  };

  const handleAddSeason = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!detailSeries) return;
    try {
      setIsSubmitting(true);
      await invoke("add_series_season_cmd", {
        seriesId: detailSeries.id,
        seasonNumber: Number(seasonNumber),
        title: seasonTitle.trim() || null,
        episodeCount: Number(seasonEpisodesCount),
      });
      setAddSeasonOpen(false);
      await loadData();
    } catch (err: any) {
      alert(`Failed to add season: ${err}`);
    } finally {
      setIsSubmitting(false);
    }
  };

  const toggleSeasonAccordion = (seasonId: string) => {
    setExpandedSeasons((prev) => ({
      ...prev,
      [seasonId]: !prev[seasonId],
    }));
  };

  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      {/* Page Title & Stats */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-3 border-b border-[var(--color-rule-subtle)]">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-[var(--color-accent-soft)] flex items-center justify-center text-[var(--color-accent)] shrink-0">
            <Tv2 className="w-4 h-4" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-[var(--color-ink)] tracking-tight">Series</h1>
            <p className="text-xs text-[var(--color-ink-2)]">
              Track TV shows, seasons, and watched episodes.
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Badge variant="outline" className="text-xs bg-[var(--color-surface)] px-2.5 py-1 font-mono tabular-nums">
            {seriesList.length} Series
          </Badge>
          <Badge variant="accent" className="text-xs px-2.5 py-1 font-mono tabular-nums">
            {seriesList.reduce((acc, s) => acc + s.watched_episodes, 0)} Episodes Watched
          </Badge>
        </div>
      </div>

      {/* Toolbar */}
      <MediaToolbar
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        statusList={SERIES_STATUSES}
        selectedStatus={selectedStatus}
        onStatusChange={setSelectedStatus}
        favoritesOnly={favoritesOnly}
        onToggleFavorites={() => setFavoritesOnly(!favoritesOnly)}
        onAddNew={openAddModal}
        addNewLabel="Add Series"
      />

      {/* Series Grid */}
      {isLoading ? (
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {[1, 2, 3, 4, 5].map((n) => (
            <Card key={n} className="animate-pulse h-72 bg-[var(--color-surface)]" />
          ))}
        </div>
      ) : seriesList.length === 0 ? (
        <div className="py-16 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-2xl bg-[var(--color-surface)] space-y-3">
          <Tv2 className="w-10 h-10 text-[var(--color-muted)] mx-auto stroke-1" />
          <h3 className="text-sm font-semibold text-[var(--color-ink)]">No series found</h3>
          <p className="text-xs text-[var(--color-ink-2)] max-w-md mx-auto">
            {searchQuery || selectedStatus !== "all" || favoritesOnly
              ? "Try adjusting your search filters or status selection."
              : "Get started by adding your favorite television shows and seasons."}
          </p>
          {searchQuery || selectedStatus !== "all" || favoritesOnly ? (
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setSearchQuery("");
                setSelectedStatus("all");
                setFavoritesOnly(false);
              }}
            >
              Clear Filters
            </Button>
          ) : (
            <Button variant="accent" onClick={openAddModal} className="gap-1.5" size="sm">
              <Plus className="w-4 h-4" /> Add Series
            </Button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4">
          {seriesList.map((series) => (
            <Card
              key={series.id}
              className="group overflow-hidden bg-[var(--color-surface)] border-[var(--color-rule-subtle)] hover:border-[var(--color-ink)] transition-colors flex flex-col justify-between cursor-pointer"
              onClick={() => setDetailSeries(series)}
            >
              <div>
                {/* Poster Artwork Header */}
                <div className="aspect-[16/9] sm:aspect-[2/3] w-full relative bg-[var(--color-paper-2)] overflow-hidden border-b border-[var(--color-rule-subtle)]">
                  {series.remote_artwork_url ? (
                    <img
                      src={series.remote_artwork_url}
                      alt={series.title}
                      className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    />
                  ) : (
                    <div className="w-full h-full flex flex-col items-center justify-center text-[var(--color-muted)] bg-[var(--color-paper)]">
                      <Tv2 className="w-10 h-10 mb-1 stroke-1" />
                      <span className="text-[11px] text-[var(--color-muted)]">No Artwork</span>
                    </div>
                  )}

                  {/* Status Overlay Badge */}
                  <div className="absolute top-2 left-2 flex flex-col gap-1">
                    <Badge
                      variant="outline"
                      className={`text-[11px] px-2 py-0.5 ${
                        series.status === "Completed"
                          ? "bg-[var(--color-ok-soft)] text-[var(--color-ok)] border-[var(--color-ok)]/40"
                          : series.status === "Watching"
                          ? "bg-[var(--color-info-soft)] text-[var(--color-info)] border-[var(--color-info)]/40"
                          : series.status === "On Hold"
                          ? "bg-[var(--color-warn-soft)] text-[var(--color-warn)] border-[var(--color-warn)]/40"
                          : series.status === "Dropped"
                          ? "bg-[var(--color-danger-soft)] text-[var(--color-danger)] border-[var(--color-danger)]/40"
                          : "bg-[var(--color-surface)]/95 text-[var(--color-ink)] border-[var(--color-rule-subtle)]"
                      }`}
                    >
                      {series.status}
                    </Badge>
                  </div>

                  {/* Favorite Overlay */}
                  <button
                    type="button"
                    onClick={(e) => handleToggleFavorite(series, e)}
                    className={`absolute top-2 right-2 p-1.5 rounded-xl border transition-colors cursor-pointer ${
                      series.is_favorite
                        ? "bg-[var(--color-accent-soft)] text-[var(--color-accent)] border-[var(--color-accent)]/40"
                        : "bg-[var(--color-surface)]/90 text-[var(--color-muted)] border-[var(--color-rule-subtle)] hover:text-[var(--color-ink)]"
                    }`}
                    title={series.is_favorite ? "Favorited" : "Favorite"}
                  >
                    <Star className={`w-3.5 h-3.5 ${series.is_favorite ? "fill-[var(--color-accent)] text-[var(--color-accent)]" : ""}`} />
                  </button>

                  {/* Rating Stars Overlay at Bottom */}
                  {series.rating && (
                    <div className="absolute bottom-2 left-2 bg-[var(--color-surface)]/95 border border-[var(--color-rule-subtle)] px-2 py-0.5 rounded-xl flex items-center gap-1 text-xs text-[var(--color-ink)] font-mono tabular-nums">
                      <Star className="w-3 h-3 fill-[var(--color-accent)] text-[var(--color-accent)]" />
                      <span className="font-semibold">{series.rating}</span>
                      <span className="text-[10px] text-[var(--color-muted)]">/10</span>
                    </div>
                  )}
                </div>

                {/* Content */}
                <div className="p-3.5 space-y-2.5">
                  <div>
                    <h3 className="font-semibold text-[var(--color-ink)] text-sm leading-snug line-clamp-1 group-hover:text-[var(--color-accent)] transition-colors">
                      {series.title}
                    </h3>
                    <div className="flex items-center gap-2 text-xs text-[var(--color-muted)] mt-0.5">
                      {series.network && <span>{series.network}</span>}
                      {series.start_year && (
                        <span>
                          • {series.start_year}
                          {series.end_year ? `–${series.end_year}` : "–present"}
                        </span>
                      )}
                    </div>
                  </div>

                  {/* Episode Progress Bar */}
                  <div className="space-y-1">
                    <ProgressBar
                      current={series.watched_episodes}
                      total={series.total_episodes || undefined}
                      unit="eps"
                    />
                    <div className="flex justify-between items-center text-[11px] text-[var(--color-muted)] font-mono tabular-nums">
                      <span>{series.total_seasons || series.seasons.length} Seasons</span>
                      <span>
                        {series.watched_episodes}/{series.total_episodes} watched
                      </span>
                    </div>
                  </div>

                  {/* Genres / Tags */}
                  {series.genres && (
                    <p className="text-[11px] text-[var(--color-muted)] line-clamp-1">
                      {series.genres}
                    </p>
                  )}
                </div>
              </div>

              {/* Card Footer Actions */}
              <div className="px-3 py-2 border-t border-[var(--color-rule-subtle)] flex items-center justify-between text-xs text-[var(--color-muted)]">
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      setCollectionCandidate(series);
                    }}
                    className="p-1 hover:text-[var(--color-accent)] hover:bg-[var(--color-paper-2)] rounded-xl cursor-pointer"
                    title="Add to Collection"
                  >
                    <Layers className="w-3.5 h-3.5" />
                  </button>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      openEditModal(series);
                    }}
                    className="p-1 hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] rounded-xl cursor-pointer"
                    title="Edit Series"
                  >
                    <Edit3 className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      setDeleteCandidate(series);
                    }}
                    className="p-1 hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] rounded-xl cursor-pointer"
                    title="Delete Series"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </Card>
          ))}
        </div>
      )}

      {/* Series Detail & Seasons Modal */}
      {detailSeries && (
        <div
          role="dialog"
          aria-modal="true"
          onClick={() => setDetailSeries(null)}
          className="fixed inset-0 z-50 bg-slate-950/45 backdrop-blur-md flex items-center justify-center p-4 overflow-y-auto"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="bg-[var(--color-paper)] border border-[var(--color-rule)] rounded-2xl w-full max-w-3xl overflow-hidden spatial-modal my-8"
          >
            <div className="relative h-44 bg-[var(--color-paper-2)] overflow-hidden border-b border-[var(--color-rule-subtle)]">
              {detailSeries.remote_backdrop_url || detailSeries.remote_artwork_url ? (
                <img
                  src={detailSeries.remote_backdrop_url || detailSeries.remote_artwork_url!}
                  alt={detailSeries.title}
                  className="w-full h-full object-cover opacity-35 blur-xs"
                />
              ) : (
                <div className="w-full h-full bg-[var(--color-paper-2)]" />
              )}
              <div className="absolute inset-0 bg-gradient-to-t from-[var(--color-paper)] via-[var(--color-paper)]/70 to-transparent" />
              <div className="absolute bottom-4 left-6 right-6 flex items-end justify-between gap-4">
                <div className="min-w-0">
                  <h2 className="text-2xl font-bold text-[var(--color-ink)] truncate">{detailSeries.title}</h2>
                  <p className="text-xs text-[var(--color-ink-2)] mt-0.5 truncate">
                    {detailSeries.network} • {detailSeries.start_year}
                    {detailSeries.end_year ? `–${detailSeries.end_year}` : "–Present"}
                    {detailSeries.genres ? ` • ${detailSeries.genres}` : ""}
                  </p>
                </div>
                <Button
                  size="sm"
                  variant="accent"
                  onClick={() => {
                    setSeasonNumber(detailSeries.seasons.length + 1);
                    setSeasonTitle(`Season ${detailSeries.seasons.length + 1}`);
                    setSeasonEpisodesCount(10);
                    setAddSeasonOpen(true);
                  }}
                  className="gap-1.5 shrink-0"
                >
                  <Plus className="w-3.5 h-3.5" /> Add Season
                </Button>
              </div>
            </div>

            <div className="p-6 space-y-6 max-h-[70vh] overflow-y-auto">
              {/* Overview & Stats */}
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-4 bg-[var(--color-surface)] p-4 rounded-xl border border-[var(--color-rule-subtle)]">
                <div>
                  <span className="text-xs text-[var(--color-muted)] block">Status</span>
                  <Badge variant="outline" className="mt-1">
                    {detailSeries.status}
                  </Badge>
                </div>
                <div>
                  <span className="text-xs text-[var(--color-muted)] block">Rating</span>
                  <div className="mt-1">
                    <RatingStars value={detailSeries.rating} readOnly size="sm" />
                  </div>
                </div>
                <div>
                  <span className="text-xs text-[var(--color-muted)] block">Progress</span>
                  <div className="mt-1 font-semibold font-mono tabular-nums text-sm text-[var(--color-accent)]">
                    {detailSeries.watched_episodes} / {detailSeries.total_episodes} Episodes
                  </div>
                </div>
              </div>

              {detailSeries.notes && (
                <div className="bg-[var(--color-surface)] p-3 rounded border border-[var(--color-rule-subtle)]">
                  <h4 className="text-xs font-semibold text-[var(--color-muted)]  mb-1">Personal Notes</h4>
                  <p className="text-sm text-[var(--color-ink-2)] whitespace-pre-wrap">{detailSeries.notes}</p>
                </div>
              )}

              {/* Seasons and Episodes Accordion */}
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <h3 className="text-lg font-semibold text-[var(--color-ink)]">
                    Seasons ({detailSeries.seasons.length})
                  </h3>
                </div>

                {detailSeries.seasons.length === 0 ? (
                  <div className="p-6 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-xl text-[var(--color-muted)]">
                    No seasons recorded yet. Click "Add Season" above to generate episodes.
                  </div>
                ) : (
                  detailSeries.seasons.map((season) => {
                    const isExpanded = expandedSeasons[season.id] ?? true;
                    const watchedCount = season.episodes.filter((ep) => ep.is_watched).length;

                    return (
                      <div
                        key={season.id}
                        className="border border-[var(--color-rule-subtle)] rounded-xl overflow-hidden bg-[var(--color-surface)]"
                      >
                        <button
                          onClick={() => toggleSeasonAccordion(season.id)}
                          className="w-full px-4 py-3 bg-[var(--color-surface)] hover:bg-[var(--color-surface)] flex items-center justify-between text-left transition-colors"
                        >
                          <div className="flex items-center gap-2">
                            {isExpanded ? (
                              <ChevronDown className="w-4 h-4 text-[var(--color-muted)]" />
                            ) : (
                              <ChevronRight className="w-4 h-4 text-[var(--color-muted)]" />
                            )}
                            <span className="font-semibold text-sm text-[var(--color-ink)]">
                              Season {season.season_number}
                              {season.title && ` — ${season.title}`}
                            </span>
                          </div>
                          <div className="flex items-center gap-3">
                            <span className="text-xs text-[var(--color-muted)]">
                              {watchedCount} / {season.episodes.length} watched
                            </span>
                            <Badge
                              variant="outline"
                              className={`text-[10px] ${
                                watchedCount === season.episodes.length && season.episodes.length > 0
                                  ? "bg-[var(--color-ok-soft)] text-[var(--color-ok)] border-emerald-700/50"
                                  : "bg-[var(--color-paper)] text-[var(--color-muted)]"
                              }`}
                            >
                              {watchedCount === season.episodes.length && season.episodes.length > 0
                                ? "Completed"
                                : `${Math.round((watchedCount / (season.episodes.length || 1)) * 100)}%`}
                            </Badge>
                          </div>
                        </button>

                        {isExpanded && (
                          <div className="p-3 divide-y divide-slate-800/50">
                            {season.episodes.length === 0 ? (
                              <p className="text-xs text-[var(--color-muted)] py-2 text-center">No episodes found.</p>
                            ) : (
                              season.episodes.map((ep) => (
                                <div
                                  key={ep.id}
                                  onClick={(e) => handleToggleEpisode(ep, e)}
                                  className="flex items-center justify-between py-2 px-2 hover:bg-[var(--color-surface)] rounded cursor-pointer transition-colors"
                                >
                                  <div className="flex items-center gap-3">
                                    <button
                                      type="button"
                                      className="text-[var(--color-muted)] hover:text-indigo-400"
                                    >
                                      {ep.is_watched ? (
                                        <CheckSquare className="w-4 h-4 text-indigo-400 fill-indigo-950" />
                                      ) : (
                                        <Square className="w-4 h-4 text-[var(--color-muted)]" />
                                      )}
                                    </button>
                                    <span
                                      className={`text-sm ${
                                        ep.is_watched
                                          ? "text-[var(--color-muted)] line-through"
                                          : "text-[var(--color-ink)] font-medium"
                                      }`}
                                    >
                                      Episode {ep.episode_number}
                                      {ep.title && ` - ${ep.title}`}
                                    </span>
                                  </div>
                                  <div className="text-xs text-[var(--color-muted)] flex items-center gap-2">
                                    {ep.watched_at && (
                                      <span className="text-[11px] text-[var(--color-muted)]">
                                        Watched {new Date(ep.watched_at).toLocaleDateString()}
                                      </span>
                                    )}
                                  </div>
                                </div>
                              ))
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })
                )}
              </div>
            </div>

            <div className="p-4 bg-[var(--color-paper-2)] border-t border-[var(--color-rule-subtle)] flex justify-end gap-2">
              <Button variant="outline" onClick={() => setDetailSeries(null)}>
                Close
              </Button>
            </div>
          </div>
        </div>
      )}

      {/* Add Season Modal */}
      {addSeasonOpen && detailSeries && (
        <div className="fixed inset-0 z-50 bg-slate-950/45 backdrop-blur-md flex items-center justify-center p-4">
          <form
            onSubmit={handleAddSeason}
            className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-2xl w-full max-w-md p-6 space-y-4 spatial-modal"
          >
            <h3 className="text-lg font-bold text-[var(--color-ink)]">
              Add Season to {detailSeries.title}
            </h3>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Season Number *</label>
              <input
                type="number"
                min={1}
                required
                value={seasonNumber}
                onChange={(e) => setSeasonNumber(Number(e.target.value))}
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Season Title (Optional)</label>
              <input
                type="text"
                placeholder="e.g. Season 1 / Book 1"
                value={seasonTitle}
                onChange={(e) => setSeasonTitle(e.target.value)}
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Number of Episodes *</label>
              <input
                type="number"
                min={1}
                max={500}
                required
                value={seasonEpisodesCount}
                onChange={(e) => setSeasonEpisodesCount(Number(e.target.value))}
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
              <p className="text-[11px] text-[var(--color-muted)] mt-1">
                This will automatically generate the episode checklist records.
              </p>
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <Button
                type="button"
                variant="outline"
                onClick={() => setAddSeasonOpen(false)}
                disabled={isSubmitting}
              >
                Cancel
              </Button>
              <Button type="submit" disabled={isSubmitting}>
                {isSubmitting ? "Adding..." : "Add Season"}
              </Button>
            </div>
          </form>
        </div>
      )}

      {/* Add / Edit Series Modal */}
      {addModalOpen && (
        <div className="fixed inset-0 z-50 bg-slate-950/45 backdrop-blur-md flex items-center justify-center p-4 overflow-y-auto">
          <form
            onSubmit={handleSaveSeries}
            className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-2xl w-full max-w-lg p-6 space-y-4 spatial-modal my-8"
          >
            <h3 className="text-lg font-bold text-[var(--color-ink)]">
              {editSeries ? "Edit Series" : "Add New Series"}
            </h3>

            {formError && (
              <div className="bg-[var(--color-danger-soft)] border border-rose-700/60 text-[var(--color-danger)] text-xs p-3 rounded">
                {formError}
              </div>
            )}

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Title *</label>
              <input
                type="text"
                required
                value={formTitle}
                onChange={(e) => setFormTitle(e.target.value)}
                placeholder="e.g. Breaking Bad"
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Network / Platform</label>
                <input
                  type="text"
                  value={formNetwork}
                  onChange={(e) => setFormNetwork(e.target.value)}
                  placeholder="e.g. HBO, AMC, Netflix"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Total Seasons</label>
                <input
                  type="number"
                  min={1}
                  value={formTotalSeasons}
                  onChange={(e) => setFormTotalSeasons(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 5"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Start Year</label>
                <input
                  type="number"
                  value={formStartYear}
                  onChange={(e) => setFormStartYear(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 2008"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">End Year (Leave empty if ongoing)</label>
                <input
                  type="number"
                  value={formEndYear}
                  onChange={(e) => setFormEndYear(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 2013"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Status</label>
                <select
                  value={formStatus}
                  onChange={(e) => setFormStatus(e.target.value)}
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                >
                  {SERIES_STATUSES.map((st) => (
                    <option key={st} value={st}>
                      {st}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Rating (1-10)</label>
                <div className="mt-2">
                  <RatingStars value={formRating} onChange={setFormRating} />
                </div>
              </div>
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Poster Artwork URL</label>
              <input
                type="url"
                value={formArtwork}
                onChange={(e) => setFormArtwork(e.target.value)}
                placeholder="https://..."
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Genres (Comma separated)</label>
              <input
                type="text"
                value={formGenres}
                onChange={(e) => setFormGenres(e.target.value)}
                placeholder="Crime, Drama, Thriller"
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Tags (Comma separated)</label>
              <input
                type="text"
                value={formTags}
                onChange={(e) => setFormTags(e.target.value)}
                placeholder="masterpiece, rewatch"
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Personal Notes</label>
              <textarea
                rows={2}
                value={formNotes}
                onChange={(e) => setFormNotes(e.target.value)}
                placeholder="Thoughts, thoughts on seasons, etc."
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div className="flex items-center gap-2 pt-1">
              <input
                type="checkbox"
                id="series-fav"
                checked={formFavorite}
                onChange={(e) => setFormFavorite(e.target.checked)}
                className="rounded border-[var(--color-rule-subtle)] text-indigo-500 focus:ring-0"
              />
              <label htmlFor="series-fav" className="text-sm text-[var(--color-ink-2)]">
                Mark as Favorite
              </label>
            </div>

            <div className="flex justify-end gap-2 pt-3 border-t border-[var(--color-rule-subtle)]">
              <Button
                type="button"
                variant="outline"
                onClick={() => setAddModalOpen(false)}
                disabled={isSubmitting}
              >
                Cancel
              </Button>
              <Button type="submit" disabled={isSubmitting}>
                {isSubmitting ? "Saving..." : editSeries ? "Update Series" : "Create Series"}
              </Button>
            </div>
          </form>
        </div>
      )}

      {/* Delete Confirmation Modal */}
      <ConfirmDeleteModal
        open={deleteCandidate !== null}
        title="Delete Series?"
        confirmLabel="Delete"
        description={
          <>
            Are you sure you want to delete{" "}
            <span className="font-semibold text-[var(--color-ink)]">{deleteCandidate?.title}</span>?
            All recorded seasons, episodes, and collection references will also be removed.
          </>
        }
        onCancel={() => setDeleteCandidate(null)}
        onConfirm={handleDelete}
      />

      {/* Cross-Media Collection Modal */}
      {collectionCandidate && (
        <CollectionModal
          isOpen={true}
          onClose={() => setCollectionCandidate(null)}
          entityType="series"
          entityId={collectionCandidate.id}
          entityTitle={collectionCandidate.title}
        />
      )}
    </div>
  );
};
