import React from "react";
import { Search, Star, Plus, FolderPlus, X } from "lucide-react";
import { Button } from "../ui/Button";

interface MediaToolbarProps {
  searchQuery: string;
  onSearchChange: (query: string) => void;
  statusList: string[];
  selectedStatus: string;
  onStatusChange: (status: string) => void;
  favoritesOnly: boolean;
  onToggleFavorites: () => void;
  onAddNew: () => void;
  onOpenCollections?: () => void;
  addNewLabel: string;
  children?: React.ReactNode;
}

export const MediaToolbar: React.FC<MediaToolbarProps> = ({
  searchQuery,
  onSearchChange,
  statusList,
  selectedStatus,
  onStatusChange,
  favoritesOnly,
  onToggleFavorites,
  onAddNew,
  onOpenCollections,
  addNewLabel,
  children,
}) => {
  return (
    <div className="rounded-2xl spatial-card p-3.5 space-y-3">
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3">
        {/* Recessed Spatial Search Well */}
        <div className="flex items-center gap-2.5 flex-1 max-w-md bg-[var(--color-paper-2)]/80 border border-[var(--color-rule-subtle)] focus-within:border-[var(--color-accent)] focus-within:bg-[var(--color-surface-solid)] rounded-xl px-3.5 py-2 transition-all">
          <Search className="w-3.5 h-3.5 text-[var(--color-muted)] shrink-0" />
          <input
            type="text"
            placeholder="Search titles, creators, tags, notes..."
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            className="w-full bg-transparent outline-none text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)]"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => onSearchChange("")}
              className="text-[var(--color-muted)] hover:text-[var(--color-ink)] cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        {/* Action Controls */}
        <div className="flex flex-wrap items-center gap-2">
          {children}

          <button
            type="button"
            onClick={onToggleFavorites}
            className={`flex items-center gap-1.5 px-3.5 h-8 rounded-xl border text-xs font-medium transition-all cursor-pointer ${
              favoritesOnly
                ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)]/35 text-[var(--color-accent)]"
                : "bg-[var(--color-surface-elevated)] border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:border-[var(--color-rule)] hover:text-[var(--color-ink)]"
            }`}
          >
            <Star
              className={`w-3.5 h-3.5 ${
                favoritesOnly ? "fill-[var(--color-accent)] text-[var(--color-accent)]" : "text-[var(--color-muted)]"
              }`}
            />
            <span>Favorites</span>
          </button>

          {onOpenCollections && (
            <Button
              variant="outline"
              size="sm"
              onClick={onOpenCollections}
              className="gap-1.5"
            >
              <FolderPlus className="w-3.5 h-3.5 text-[var(--color-accent)]" />
              <span>Collections</span>
            </Button>
          )}

          <Button
            variant="accent"
            size="sm"
            onClick={onAddNew}
            className="gap-1.5"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>{addNewLabel}</span>
          </Button>
        </div>
      </div>

      {/* Spatial Pill Segmented Status Rail */}
      <div className="flex items-center gap-1.5 max-w-full overflow-x-auto pb-0.5">
        <button
          type="button"
          onClick={() => onStatusChange("all")}
          className={`px-3.5 py-1.5 rounded-full text-xs font-medium transition-all shrink-0 cursor-pointer ${
            selectedStatus === "all"
              ? "bg-[var(--color-accent)] text-[var(--color-accent-ink)] shadow-[var(--shadow-spatial-accent)]"
              : "bg-[var(--color-paper-2)]/70 text-[var(--color-ink-2)] hover:bg-[var(--color-paper-2)] hover:text-[var(--color-ink)]"
          }`}
        >
          All
        </button>
        {statusList.map((status) => (
          <button
            type="button"
            key={status}
            onClick={() => onStatusChange(status)}
            className={`px-3.5 py-1.5 rounded-full text-xs font-medium transition-all shrink-0 cursor-pointer ${
              selectedStatus === status
                ? "bg-[var(--color-accent)] text-[var(--color-accent-ink)] shadow-[var(--shadow-spatial-accent)]"
                : "bg-[var(--color-paper-2)]/70 text-[var(--color-ink-2)] hover:bg-[var(--color-paper-2)] hover:text-[var(--color-ink)]"
            }`}
          >
            {status}
          </button>
        ))}
      </div>
    </div>
  );
};
