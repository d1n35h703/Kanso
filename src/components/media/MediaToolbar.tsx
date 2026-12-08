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
    <div className="space-y-3">
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] p-2.5 rounded-none">
        {/* Search */}
        <div className="flex items-center gap-2 flex-1 max-w-md bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus-within:border-[var(--color-ink)] rounded-[2px] px-3 py-1.5">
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
            onClick={onToggleFavorites}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-[2px] border text-xs font-medium transition-colors cursor-pointer ${
              favoritesOnly
                ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)] text-[var(--color-ink)]"
                : "bg-[var(--color-surface)] border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:border-[var(--color-ink)] hover:text-[var(--color-ink)]"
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
            <Plus className="w-4 h-4 mr-0.5" />
            <span>{addNewLabel}</span>
          </Button>
        </div>
      </div>

      {/* Recessed Modular Segmented Control (Uiverse hardware rail) */}
      <div className="inline-flex items-center gap-0.5 p-0.5 bg-[var(--color-paper-2)] border border-[var(--color-rule-subtle)] rounded-[2px] max-w-full overflow-x-auto scrollbar-none">
        <button
          onClick={() => onStatusChange("all")}
          className={`px-3 py-1 rounded-[1px] text-xs font-medium transition-colors shrink-0 cursor-pointer border ${
            selectedStatus === "all"
              ? "bg-[var(--color-surface)] text-[var(--color-ink)] font-semibold border-[var(--color-ink)] shadow-[1px_1px_0_var(--color-ink)]"
              : "border-transparent text-[var(--color-muted)] hover:text-[var(--color-ink)]"
          }`}
        >
          All
        </button>
        {statusList.map((status) => (
          <button
            key={status}
            onClick={() => onStatusChange(status)}
            className={`px-3 py-1 rounded-[1px] text-xs font-medium transition-colors shrink-0 cursor-pointer border ${
              selectedStatus === status
                ? "bg-[var(--color-surface)] text-[var(--color-ink)] font-semibold border-[var(--color-ink)] shadow-[1px_1px_0_var(--color-ink)]"
                : "border-transparent text-[var(--color-muted)] hover:text-[var(--color-ink)]"
            }`}
          >
            {status}
          </button>
        ))}
      </div>
    </div>
  );
};
