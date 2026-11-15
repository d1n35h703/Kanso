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
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 bg-[#191d20] border border-[#202428] p-3 rounded-xl">
        {/* Search */}
        <div className="flex items-center gap-2 flex-1 max-w-md bg-[#101214] border border-[#2d3338] rounded-lg px-3 py-1.5 focus-within:border-[#d98b48]">
          <Search className="w-3.5 h-3.5 text-[#747a7d]" />
          <input
            type="text"
            placeholder="Search titles, creators, tags, notes..."
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            className="w-full bg-transparent outline-none text-xs text-[#f3f0ea] placeholder-[#747a7d]"
          />
          {searchQuery && (
            <button
              onClick={() => onSearchChange("")}
              className="text-[#747a7d] hover:text-[#f3f0ea]"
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
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg border text-xs transition-colors cursor-pointer ${
              favoritesOnly
                ? "bg-[#d98b48]/15 border-[#d98b48]/50 text-[#f0b77d]"
                : "bg-[#101214] border-[#2d3338] text-[#a3a6a8] hover:text-[#f3f0ea]"
            }`}
          >
            <Star
              className={`w-3.5 h-3.5 ${
                favoritesOnly ? "fill-[#d98b48] text-[#d98b48]" : "text-[#747a7d]"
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
              <FolderPlus className="w-3.5 h-3.5 text-[#d98b48]" />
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

      {/* Status Segmented Tabs */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1 scrollbar-none">
        <button
          onClick={() => onStatusChange("all")}
          className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors shrink-0 cursor-pointer ${
            selectedStatus === "all"
              ? "bg-[#252a2e] text-[#f3f0ea] border border-[#373e44]"
              : "text-[#747a7d] hover:text-[#a3a6a8] hover:bg-[#191d20]"
          }`}
        >
          All
        </button>
        {statusList.map((status) => (
          <button
            key={status}
            onClick={() => onStatusChange(status)}
            className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors shrink-0 cursor-pointer ${
              selectedStatus === status
                ? "bg-[#252a2e] text-[#f0b77d] border border-[#d98b48]/40"
                : "text-[#747a7d] hover:text-[#a3a6a8] hover:bg-[#191d20]"
            }`}
          >
            {status}
          </button>
        ))}
      </div>
    </div>
  );
};
