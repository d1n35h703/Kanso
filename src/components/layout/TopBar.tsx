import { useLocation, useNavigate } from "react-router-dom";
import { useUiStore } from "../../store/uiStore";
import { Search, Sparkles, RefreshCw } from "lucide-react";
import { StatusPill } from "../ui/StatusPill";

interface TopBarProps {
  dbConnected: boolean;
  sessionCount: number;
  onRefresh?: () => void;
}

export function TopBar({ dbConnected, sessionCount, onRefresh }: TopBarProps) {
  const location = useLocation();
  const navigate = useNavigate();
  const setCommandPaletteOpen = useUiStore((s) => s.setCommandPaletteOpen);

  const routeTitles: Record<string, string> = {
    "/": "Dashboard Overview",
    "/games": "Games Catalog & Progress",
    "/movies": "Movies & Watchlist",
    "/series": "Series & Episode Tracker",
    "/anime": "Anime & Season Progress",
    "/books": "Books & Reading Lists",
    "/websites": "Websites & Bookmarks",
    "/projects": "Projects & Ideas Intelligence",
    "/ai": "AI Assistant Workspace",
    "/inbox": "Inbox & Capture Review",
    "/settings": "System Settings & Storage",
  };

  const title = routeTitles[location.pathname] ?? "Command Center";

  return (
    <header className="h-14 border-b border-[#202428] bg-[#101214]/80 backdrop-blur-md sticky top-0 z-20 flex items-center justify-between px-6 select-none">
      {/* Route Title */}
      <div className="flex items-center gap-3">
        <h2 className="text-sm font-semibold text-[#f3f0ea] tracking-tight">{title}</h2>
        <span className="hidden sm:inline-block w-1 h-1 rounded-full bg-[#373e44]" />
        <span className="hidden sm:inline-block text-[11px] text-[#747a7d] font-mono">
          Arch Linux • Wayland
        </span>
      </div>

      {/* Global Search / Command Palette Trigger */}
      <div className="flex items-center gap-3">
        <button
          onClick={() => setCommandPaletteOpen(true)}
          className="flex items-center gap-2.5 px-3 py-1.5 rounded-lg bg-[#191d20] hover:bg-[#252a2e] border border-[#2d3338] text-xs text-[#a3a6a8] hover:text-[#f3f0ea] transition-all cursor-pointer shadow-sm group w-48 sm:w-64"
        >
          <Search className="w-3.5 h-3.5 text-[#747a7d] group-hover:text-[#f0b77d] transition-colors" />
          <span className="truncate text-[11px]">Search or type Ctrl+K...</span>
          <kbd className="ml-auto hidden sm:inline-block text-[10px] bg-[#101214] border border-[#2d3338] px-1.5 py-0.5 rounded text-[#747a7d] font-mono">
            Ctrl+K
          </kbd>
        </button>

        {/* Database WAL Status Pill */}
        <div className="hidden md:flex items-center gap-2">
          <StatusPill
            status={dbConnected ? "connected" : "offline"}
            label={dbConnected ? `SQLite WAL (#${sessionCount})` : "Disconnected"}
          />
          {onRefresh && (
            <button
              onClick={onRefresh}
              title="Refresh SQLite Status"
              className="p-1.5 rounded-md hover:bg-[#191d20] text-[#747a7d] hover:text-[#f3f0ea] transition-colors cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        {/* AI Shortcut Button */}
        <button
          onClick={() => navigate("/ai")}
          title="Open AI Assistant Workspace"
          className="p-2 rounded-lg bg-[#191d20] hover:bg-[#252a2e] border border-[#2d3338] text-[#d98b48] hover:text-[#f0b77d] transition-colors cursor-pointer"
        >
          <Sparkles className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
}
