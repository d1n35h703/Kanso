import { useLocation, useNavigate } from "react-router-dom";
import { useUiStore } from "../../store/uiStore";
import { Search, Sparkles, RefreshCw, Sun, Moon } from "lucide-react";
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
  const theme = useUiStore((s) => s.theme);
  const toggleTheme = useUiStore((s) => s.toggleTheme);

  const routeTitles: Record<string, string> = {
    "/": "Dashboard",
    "/games": "Games",
    "/movies": "Movies",
    "/series": "Series",
    "/anime": "Anime",
    "/books": "Books",
    "/websites": "Websites",
    "/projects": "Projects",
    "/ai": "AI Assistant",
    "/inbox": "Inbox",
    "/settings": "Settings",
  };

  const title = routeTitles[location.pathname] ?? "Personal Hub";

  return (
    <header className="h-14 rounded-2xl spatial-glass z-20 flex items-center justify-between gap-4 px-5 select-none shrink-0">
      {/* Left: Route Title */}
      <div className="flex items-center gap-2 min-w-0">
        <h2 className="text-sm font-semibold text-[var(--color-ink)] tracking-tight truncate">
          {title}
        </h2>
      </div>

      {/* Center: Pill Search / Command Palette Trigger */}
      <button
        type="button"
        onClick={() => setCommandPaletteOpen(true)}
        className="flex items-center gap-2.5 px-3.5 py-1.5 rounded-full bg-[var(--color-paper-2)]/75 hover:bg-[var(--color-paper-2)] border border-[var(--color-rule-subtle)] hover:border-[var(--color-rule)] text-xs text-[var(--color-muted)] hover:text-[var(--color-ink)] transition-all cursor-pointer group w-44 sm:w-72 md:w-80"
      >
        <Search className="w-3.5 h-3.5 text-[var(--color-muted)] group-hover:text-[var(--color-ink)] shrink-0" />
        <span className="truncate text-xs">Search...</span>
        <kbd className="ml-auto hidden sm:inline-block text-[10px] bg-[var(--color-surface-solid)] border border-[var(--color-rule-subtle)] px-2 py-0.5 rounded-full text-[var(--color-ink-2)] font-mono">
          Ctrl+K
        </kbd>
      </button>

      {/* Right: Status & Controls */}
      <div className="flex items-center gap-2 shrink-0">
        <div className="hidden md:flex items-center gap-1.5">
          <StatusPill
            status={dbConnected ? "connected" : "offline"}
            label={dbConnected ? "Local Ready" : "Offline"}
          />
          {onRefresh && (
            <button
              type="button"
              onClick={onRefresh}
              title={`Refresh (Session #${sessionCount})`}
              aria-label="Refresh"
              className="p-2 rounded-full hover:bg-[var(--color-paper-2)]/80 text-[var(--color-ink-2)] hover:text-[var(--color-ink)] transition-colors cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        {/* Light / Dark Mode Toggle */}
        <button
          type="button"
          onClick={toggleTheme}
          aria-label={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
          title={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
          className="p-2 rounded-full hover:bg-[var(--color-paper-2)]/80 text-[var(--color-ink-2)] hover:text-[var(--color-ink)] transition-colors cursor-pointer"
        >
          {theme === "dark" ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
        </button>

        {/* Compact Spatial AI Assistant Button */}
        <button
          type="button"
          onClick={() => navigate("/ai")}
          title="Open AI Assistant"
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[var(--color-accent)] hover:bg-[var(--color-accent-hover)] text-[var(--color-accent-ink)] text-xs font-medium shadow-[var(--shadow-spatial-accent)] active:scale-[0.98] transition-all cursor-pointer"
        >
          <Sparkles className="w-3.5 h-3.5" />
          <span className="hidden lg:inline">AI Assistant</span>
        </button>
      </div>
    </header>
  );
}
