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
    <header className="h-14 border-b border-[var(--color-rule-subtle)] bg-[var(--color-surface)] sticky top-0 z-20 flex items-center justify-between px-6 select-none">
      {/* Route Title */}
      <div className="flex items-center gap-3 min-w-0">
        <h2 className="text-sm font-semibold text-[var(--color-ink)] tracking-tight truncate">{title}</h2>
      </div>

      {/* Global Search / Command Palette Trigger */}
      <div className="flex items-center gap-2.5">
        <button
          onClick={() => setCommandPaletteOpen(true)}
          className="flex items-center gap-2.5 px-3 py-1.5 rounded-[2px] bg-[var(--color-paper)] hover:bg-[var(--color-paper-2)] border border-[var(--color-rule-subtle)] hover:border-[var(--color-ink)] text-xs text-[var(--color-muted)] hover:text-[var(--color-ink)] transition-colors cursor-pointer group w-48 sm:w-64"
        >
          <Search className="w-3.5 h-3.5 text-[var(--color-muted)] group-hover:text-[var(--color-ink)] shrink-0" />
          <span className="truncate text-[11px] font-medium">Search...</span>
          <kbd className="ml-auto hidden sm:inline-block text-[10px] bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] px-1.5 py-0.5 rounded-[2px] text-[var(--color-ink-2)] font-mono">
            Ctrl+K
          </kbd>
        </button>

        {/* Status Pill */}
        <div className="hidden md:flex items-center gap-1.5">
          <StatusPill
            status={dbConnected ? "connected" : "offline"}
            label={dbConnected ? "Local Ready" : "Offline"}
          />
          {onRefresh && (
            <button
              onClick={onRefresh}
              title={`Refresh (Session #${sessionCount})`}
              className="p-1.5 rounded-[2px] border border-[var(--color-rule-subtle)] bg-[var(--color-surface)] hover:border-[var(--color-ink)] hover:bg-[var(--color-paper)] text-[var(--color-ink-2)] hover:text-[var(--color-ink)] transition-colors cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        {/* Light / Dark Mode Toggle */}
        <button
          onClick={toggleTheme}
          aria-label={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
          title={theme === "dark" ? "Switch to Light Mode" : "Switch to Dark Mode"}
          className="p-1.5 rounded-[2px] border border-[var(--color-rule-subtle)] bg-[var(--color-surface)] hover:border-[var(--color-ink)] hover:bg-[var(--color-paper)] text-[var(--color-ink-2)] hover:text-[var(--color-ink)] transition-colors cursor-pointer"
        >
          {theme === "dark" ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
        </button>

        {/* Tactile Signal-Orange AI Keycap */}
        <button
          onClick={() => navigate("/ai")}
          title="Open AI Assistant"
          className="p-1.5 rounded-[2px] bg-[var(--color-accent)] hover:bg-[var(--color-accent-hover)] border-[1.5px] border-[var(--color-rule)] text-[var(--color-accent-ink)] shadow-[2px_2px_0_var(--color-shadow)] active:translate-x-[1.5px] active:translate-y-[1.5px] active:shadow-none transition-transform duration-75 cursor-pointer"
        >
          <Sparkles className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
