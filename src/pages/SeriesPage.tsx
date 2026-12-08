import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Tv2, Plus, Star, Edit3, Trash2, Layers, ChevronDown, ChevronRight, CheckSquare, Square } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { ProgressBar } from "../components/media/ProgressBar";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";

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

  useEffect(() => {
    loadData();
  }, [selectedStatus, favoritesOnly, searchQuery]);

  const loadData = async () => {
    try {
      setIsLoading(true);
      const res = await invoke<Series[]>("list_series_cmd", {
        filter: {
          query: searchQuery.trim() || null,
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
    <div className="flex flex-col h-full overflow-y-auto bg-slate-900 text-slate-100 p-6 space-y-6">
      {/* Page Title & Stats */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-slate-800">
        <div>
          <h1 className="text-2xl font-bold flex items-center gap-2">
            <Tv2 className="w-7 h-7 text-indigo-400" />
            Series Library
          </h1>
          <p className="text-sm text-slate-400 mt-1">
            Track TV series, seasons, and individual watched episodes.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Badge variant="outline" className="text-xs bg-slate-800/80 px-3 py-1">
            {seriesList.length} Series
          </Badge>
          <Badge variant="outline" className="text-xs bg-indigo-950/40 text-indigo-300 border-indigo-700/50 px-3 py-1">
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
        <div className="flex items-center justify-center py-20 text-slate-500">
          Loading series...
        </div>
      ) : seriesList.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-20 border border-dashed border-slate-800 rounded-xl bg-slate-900/40 text-center p-6">
          <Tv2 className="w-12 h-12 text-slate-600 mb-3" />
          <h3 className="text-lg font-medium text-slate-300">No series found</h3>
          <p className="text-sm text-slate-500 max-w-sm mt-1">
            {searchQuery || selectedStatus !== "all" || favoritesOnly
              ? "Try adjusting your search filters or status selection."
              : "Get started by adding your favorite television shows and seasons."}
          </p>
          <Button onClick={openAddModal} className="mt-4 gap-1.5" size="sm">
            <Plus className="w-4 h-4" /> Add Series
          </Button>
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-5">
          {seriesList.map((series) => (
            <Card
              key={series.id}
              className="group overflow-hidden bg-slate-800/70 border-slate-700/60 hover:border-indigo-500/50 transition-all flex flex-col justify-between cursor-pointer"
              onClick={() => setDetailSeries(series)}
            >
              <div>
                {/* Poster Artwork Header */}
                <div className="aspect-[16/9] sm:aspect-[2/3] w-full relative bg-slate-950 overflow-hidden">
                  {series.remote_artwork_url ? (
                    <img
                      src={series.remote_artwork_url}
                      alt={series.title}
                      className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    />
                  ) : (
                    <div className="w-full h-full flex flex-col items-center justify-center text-slate-700 bg-slate-900/90">
                      <Tv2 className="w-12 h-12 mb-1" />
                      <span className="text-xs text-slate-500">No Artwork</span>
                    </div>
                  )}

                  {/* Status Overlay Badge */}
                  <div className="absolute top-2 left-2 flex flex-col gap-1">
                    <Badge
                      variant="outline"
                      className={`text-xs px-2 py-0.5 backdrop-blur-md shadow-md ${
                        series.status === "Completed"
                          ? "bg-emerald-950/80 text-emerald-300 border-emerald-600/60"
                          : series.status === "Watching"
                          ? "bg-sky-950/80 text-sky-300 border-sky-600/60"
                          : series.status === "On Hold"
                          ? "bg-amber-950/80 text-amber-300 border-amber-600/60"
                          : series.status === "Dropped"
                          ? "bg-rose-950/80 text-rose-300 border-rose-600/60"
                          : "bg-slate-900/80 text-slate-300 border-slate-700/60"
                      }`}
                    >
                      {series.status}
                    </Badge>
                  </div>

                  {/* Favorite Heart Overlay */}
                  <button
                    onClick={(e) => handleToggleFavorite(series, e)}
                    className={`absolute top-2 right-2 p-1.5 rounded-full backdrop-blur-md transition-colors ${
                      series.is_favorite
                        ? "bg-rose-950/80 text-rose-400 hover:bg-rose-900"
                        : "bg-slate-900/60 text-slate-400 hover:text-white hover:bg-slate-800"
                    }`}
                    title={series.is_favorite ? "Favorited" : "Favorite"}
                  >
                    <Star className={`w-4 h-4 ${series.is_favorite ? "fill-rose-400 text-rose-400" : ""}`} />
                  </button>

                  {/* Rating Stars Overlay at Bottom */}
                  {series.rating && (
                    <div className="absolute bottom-2 left-2 bg-slate-950/80 px-2 py-0.5 rounded backdrop-blur-md flex items-center gap-1 text-xs text-amber-400">
                      <Star className="w-3.5 h-3.5 fill-amber-400 text-amber-400" />
                      <span className="font-semibold">{series.rating}</span>
                      <span className="text-[10px] text-slate-400">/10</span>
                    </div>
                  )}
                </div>

                {/* Content */}
                <div className="p-4 space-y-3">
                  <div>
                    <h3 className="font-semibold text-slate-100 text-base leading-snug line-clamp-1 group-hover:text-indigo-300 transition-colors">
                      {series.title}
                    </h3>
                    <div className="flex items-center gap-2 text-xs text-slate-400 mt-1">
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
                    <div className="flex justify-between items-center text-[11px] text-slate-400">
                      <span>{series.total_seasons || series.seasons.length} Seasons</span>
                      <span>
                        {series.watched_episodes}/{series.total_episodes} watched
                      </span>
                    </div>
                  </div>

                  {/* Genres / Tags */}
                  {series.genres && (
                    <p className="text-xs text-slate-400 line-clamp-1">
                      {series.genres}
                    </p>
                  )}
                </div>
              </div>

              {/* Card Footer Actions */}
              <div className="p-3 pt-0 border-t border-slate-800/80 flex items-center justify-between text-xs text-slate-400 mt-2">
                <div className="flex items-center gap-1">
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      setCollectionCandidate(series);
                    }}
                    className="p-1 hover:text-indigo-300 hover:bg-slate-700/60 rounded"
                    title="Add to Collection"
                  >
                    <Layers className="w-4 h-4" />
                  </button>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      openEditModal(series);
                    }}
                    className="p-1 hover:text-slate-200 hover:bg-slate-700/60 rounded"
                    title="Edit Series"
                  >
                    <Edit3 className="w-4 h-4" />
                  </button>
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      setDeleteCandidate(series);
                    }}
                    className="p-1 hover:text-rose-400 hover:bg-slate-700/60 rounded"
                    title="Delete Series"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>
            </Card>
          ))}
        </div>
      )}

      {/* Series Detail & Seasons Modal */}
      {detailSeries && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4 overflow-y-auto">
          <div className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-3xl overflow-hidden shadow-2xl my-8">
            <div className="relative h-44 bg-slate-950 overflow-hidden">
              {detailSeries.remote_backdrop_url || detailSeries.remote_artwork_url ? (
                <img
                  src={detailSeries.remote_backdrop_url || detailSeries.remote_artwork_url!}
                  alt={detailSeries.title}
                  className="w-full h-full object-cover opacity-40 blur-xs"
                />
              ) : (
                <div className="w-full h-full bg-slate-900" />
              )}
              <div className="absolute inset-0 bg-gradient-to-t from-slate-900 via-slate-900/60 to-transparent" />
              <div className="absolute bottom-4 left-6 right-6 flex items-end justify-between">
                <div>
                  <h2 className="text-2xl font-bold text-white">{detailSeries.title}</h2>
                  <p className="text-sm text-slate-300">
                    {detailSeries.network} • {detailSeries.start_year}
                    {detailSeries.end_year ? `–${detailSeries.end_year}` : "–Present"} • {detailSeries.genres}
                  </p>
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    setSeasonNumber(detailSeries.seasons.length + 1);
                    setSeasonTitle(`Season ${detailSeries.seasons.length + 1}`);
                    setSeasonEpisodesCount(10);
                    setAddSeasonOpen(true);
                  }}
                  className="gap-1.5"
                >
                  <Plus className="w-4 h-4" /> Add Season
                </Button>
              </div>
            </div>

            <div className="p-6 space-y-6 max-h-[70vh] overflow-y-auto">
              {/* Overview & Stats */}
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-4 bg-slate-800/40 p-4 rounded-lg border border-slate-800">
                <div>
                  <span className="text-xs text-slate-400 block">Status</span>
                  <Badge variant="outline" className="mt-1">
                    {detailSeries.status}
                  </Badge>
                </div>
                <div>
                  <span className="text-xs text-slate-400 block">Rating</span>
                  <div className="mt-1">
                    <RatingStars value={detailSeries.rating} readOnly size="sm" />
                  </div>
                </div>
                <div>
                  <span className="text-xs text-slate-400 block">Progress</span>
                  <div className="mt-1 font-semibold text-sm text-indigo-300">
                    {detailSeries.watched_episodes} / {detailSeries.total_episodes} Episodes
                  </div>
                </div>
              </div>

              {detailSeries.notes && (
                <div className="bg-slate-800/30 p-3 rounded border border-slate-800/60">
                  <h4 className="text-xs font-semibold text-slate-400 uppercase tracking-wider mb-1">Personal Notes</h4>
                  <p className="text-sm text-slate-300 whitespace-pre-wrap">{detailSeries.notes}</p>
                </div>
              )}

              {/* Seasons and Episodes Accordion */}
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <h3 className="text-lg font-semibold text-slate-200">
                    Seasons ({detailSeries.seasons.length})
                  </h3>
                </div>

                {detailSeries.seasons.length === 0 ? (
                  <div className="p-6 text-center border border-dashed border-slate-800 rounded-lg text-slate-500">
                    No seasons recorded yet. Click "Add Season" above to generate episodes.
                  </div>
                ) : (
                  detailSeries.seasons.map((season) => {
                    const isExpanded = expandedSeasons[season.id] ?? true;
                    const watchedCount = season.episodes.filter((ep) => ep.is_watched).length;

                    return (
                      <div
                        key={season.id}
                        className="border border-slate-800 rounded-lg overflow-hidden bg-slate-800/30"
                      >
                        <button
                          onClick={() => toggleSeasonAccordion(season.id)}
                          className="w-full px-4 py-3 bg-slate-800/60 hover:bg-slate-800 flex items-center justify-between text-left transition-colors"
                        >
                          <div className="flex items-center gap-2">
                            {isExpanded ? (
                              <ChevronDown className="w-4 h-4 text-slate-400" />
                            ) : (
                              <ChevronRight className="w-4 h-4 text-slate-400" />
                            )}
                            <span className="font-semibold text-sm text-slate-200">
                              Season {season.season_number}
                              {season.title && ` — ${season.title}`}
                            </span>
                          </div>
                          <div className="flex items-center gap-3">
                            <span className="text-xs text-slate-400">
                              {watchedCount} / {season.episodes.length} watched
                            </span>
                            <Badge
                              variant="outline"
                              className={`text-[10px] ${
                                watchedCount === season.episodes.length && season.episodes.length > 0
                                  ? "bg-emerald-950/60 text-emerald-300 border-emerald-700/50"
                                  : "bg-slate-900 text-slate-400"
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
                              <p className="text-xs text-slate-500 py-2 text-center">No episodes found.</p>
                            ) : (
                              season.episodes.map((ep) => (
                                <div
                                  key={ep.id}
                                  onClick={(e) => handleToggleEpisode(ep, e)}
                                  className="flex items-center justify-between py-2 px-2 hover:bg-slate-800/50 rounded cursor-pointer transition-colors"
                                >
                                  <div className="flex items-center gap-3">
                                    <button
                                      type="button"
                                      className="text-slate-400 hover:text-indigo-400"
                                    >
                                      {ep.is_watched ? (
                                        <CheckSquare className="w-4 h-4 text-indigo-400 fill-indigo-950" />
                                      ) : (
                                        <Square className="w-4 h-4 text-slate-500" />
                                      )}
                                    </button>
                                    <span
                                      className={`text-sm ${
                                        ep.is_watched
                                          ? "text-slate-400 line-through"
                                          : "text-slate-200 font-medium"
                                      }`}
                                    >
                                      Episode {ep.episode_number}
                                      {ep.title && ` - ${ep.title}`}
                                    </span>
                                  </div>
                                  <div className="text-xs text-slate-500 flex items-center gap-2">
                                    {ep.watched_at && (
                                      <span className="text-[11px] text-slate-500">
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

            <div className="p-4 bg-slate-950 border-t border-slate-800 flex justify-end gap-2">
              <Button variant="outline" onClick={() => setDetailSeries(null)}>
                Close
              </Button>
            </div>
          </div>
        </div>
      )}

      {/* Add Season Modal */}
      {addSeasonOpen && detailSeries && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <form
            onSubmit={handleAddSeason}
            className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-md p-6 space-y-4 shadow-2xl"
          >
            <h3 className="text-lg font-bold text-slate-100">
              Add Season to {detailSeries.title}
            </h3>

            <div>
              <label className="text-xs font-semibold text-slate-400">Season Number *</label>
              <input
                type="number"
                min={1}
                required
                value={seasonNumber}
                onChange={(e) => setSeasonNumber(Number(e.target.value))}
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Season Title (Optional)</label>
              <input
                type="text"
                placeholder="e.g. Season 1 / Book 1"
                value={seasonTitle}
                onChange={(e) => setSeasonTitle(e.target.value)}
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Number of Episodes *</label>
              <input
                type="number"
                min={1}
                max={500}
                required
                value={seasonEpisodesCount}
                onChange={(e) => setSeasonEpisodesCount(Number(e.target.value))}
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
              <p className="text-[11px] text-slate-500 mt-1">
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
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4 overflow-y-auto">
          <form
            onSubmit={handleSaveSeries}
            className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-lg p-6 space-y-4 shadow-2xl my-8"
          >
            <h3 className="text-lg font-bold text-slate-100">
              {editSeries ? "Edit Series" : "Add New Series"}
            </h3>

            {formError && (
              <div className="bg-rose-950/60 border border-rose-700/60 text-rose-300 text-xs p-3 rounded">
                {formError}
              </div>
            )}

            <div>
              <label className="text-xs font-semibold text-slate-400">Title *</label>
              <input
                type="text"
                required
                value={formTitle}
                onChange={(e) => setFormTitle(e.target.value)}
                placeholder="e.g. Breaking Bad"
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Network / Platform</label>
                <input
                  type="text"
                  value={formNetwork}
                  onChange={(e) => setFormNetwork(e.target.value)}
                  placeholder="e.g. HBO, AMC, Netflix"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">Total Seasons</label>
                <input
                  type="number"
                  min={1}
                  value={formTotalSeasons}
                  onChange={(e) => setFormTotalSeasons(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 5"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Start Year</label>
                <input
                  type="number"
                  value={formStartYear}
                  onChange={(e) => setFormStartYear(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 2008"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">End Year (Leave empty if ongoing)</label>
                <input
                  type="number"
                  value={formEndYear}
                  onChange={(e) => setFormEndYear(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 2013"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Status</label>
                <select
                  value={formStatus}
                  onChange={(e) => setFormStatus(e.target.value)}
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                >
                  {SERIES_STATUSES.map((st) => (
                    <option key={st} value={st}>
                      {st}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">Rating (1-10)</label>
                <div className="mt-2">
                  <RatingStars value={formRating} onChange={setFormRating} />
                </div>
              </div>
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Poster Artwork URL</label>
              <input
                type="url"
                value={formArtwork}
                onChange={(e) => setFormArtwork(e.target.value)}
                placeholder="https://..."
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Genres (Comma separated)</label>
              <input
                type="text"
                value={formGenres}
                onChange={(e) => setFormGenres(e.target.value)}
                placeholder="Crime, Drama, Thriller"
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Tags (Comma separated)</label>
              <input
                type="text"
                value={formTags}
                onChange={(e) => setFormTags(e.target.value)}
                placeholder="masterpiece, rewatch"
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Personal Notes</label>
              <textarea
                rows={2}
                value={formNotes}
                onChange={(e) => setFormNotes(e.target.value)}
                placeholder="Thoughts, thoughts on seasons, etc."
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div className="flex items-center gap-2 pt-1">
              <input
                type="checkbox"
                id="series-fav"
                checked={formFavorite}
                onChange={(e) => setFormFavorite(e.target.checked)}
                className="rounded border-slate-700 text-indigo-500 focus:ring-0"
              />
              <label htmlFor="series-fav" className="text-sm text-slate-300">
                Mark as Favorite
              </label>
            </div>

            <div className="flex justify-end gap-2 pt-3 border-t border-slate-800">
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
      {deleteCandidate && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-md p-6 space-y-4 shadow-2xl">
            <h3 className="text-lg font-bold text-slate-100">Delete Series?</h3>
            <p className="text-sm text-slate-400">
              Are you sure you want to delete{" "}
              <span className="font-semibold text-slate-200">{deleteCandidate.title}</span>?
              All recorded seasons, episodes, and collection references will also be removed.
            </p>
            <div className="flex justify-end gap-2 pt-2">
              <Button variant="outline" onClick={() => setDeleteCandidate(null)}>
                Cancel
              </Button>
              <Button variant="destructive" onClick={handleDelete}>
                Delete
              </Button>
            </div>
          </div>
        </div>
      )}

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
