import { useEffect } from "react";
import { Command } from "cmdk";
import { useNavigate } from "react-router-dom";
import { useUiStore } from "../../store/uiStore";
import {
  LayoutDashboard,
  Gamepad2,
  Film,
  Tv,
  Sparkles,
  BookOpen,
  Globe,
  FolderGit2,
  Bot,
  Inbox,
  Settings,
  PanelLeftClose,
  PanelLeft,
  RefreshCw,
  Search,
} from "lucide-react";

export function CommandPalette() {
  const commandPaletteOpen = useUiStore((s) => s.commandPaletteOpen);
  const setCommandPaletteOpen = useUiStore((s) => s.setCommandPaletteOpen);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const sidebarCollapsed = useUiStore((s) => s.sidebarCollapsed);
  const navigate = useNavigate();

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandPaletteOpen(!commandPaletteOpen);
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        const target = e.target as HTMLElement | null;
        const isEditable =
          target &&
          (target.tagName === "INPUT" ||
            target.tagName === "TEXTAREA" ||
            target.isContentEditable);
        if (!isEditable) {
          e.preventDefault();
          toggleSidebar();
        }
      }
      if (e.key === "Escape" && commandPaletteOpen) {
        setCommandPaletteOpen(false);
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [commandPaletteOpen, setCommandPaletteOpen, toggleSidebar]);

  if (!commandPaletteOpen) return null;

  function runCommand(action: () => void) {
    action();
    setCommandPaletteOpen(false);
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      onClick={() => setCommandPaletteOpen(false)}
      className="fixed inset-0 z-50 flex items-start justify-center pt-24 px-4 bg-[var(--color-ink)]/45"
    >
      <div
        className="w-full max-w-xl bg-[var(--color-surface)] border-2 border-[var(--color-rule)] rounded-none shadow-[6px_6px_0_var(--color-ink)] overflow-hidden text-[var(--color-ink)]"
        onClick={(e) => e.stopPropagation()}
      >
        <Command label="Global Command Palette">
          <div className="flex items-center px-3.5 border-b-2 border-[var(--color-rule)] bg-[var(--color-paper-2)]">
            <Search className="w-4 h-4 text-[var(--color-ink)] mr-2.5 shrink-0" />
            <Command.Input
              autoFocus
              placeholder="Type a command, module name, or search action..."
              className="w-full h-12 bg-transparent outline-none text-xs font-medium text-[var(--color-ink)] placeholder-[var(--color-muted)]"
            />
            <kbd className="text-[10px] bg-[var(--color-surface)] text-[var(--color-ink)] px-1.5 py-0.5 rounded-[2px] border border-[var(--color-rule)] font-mono font-semibold">
              ESC
            </kbd>
          </div>

          <Command.List className="max-h-72 overflow-y-auto p-2 text-xs">
            <Command.Empty className="py-6 text-center text-xs text-[var(--color-muted)]">
              No matching modules or actions found.
            </Command.Empty>

            <Command.Group heading="Navigation" className="text-[11px] text-[var(--color-muted)] font-semibold px-2 py-1.5">
              <Command.Item
                onSelect={() => runCommand(() => navigate("/"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <LayoutDashboard className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Dashboard</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/games"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Gamepad2 className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Games Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/movies"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Film className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Movies Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/series"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Tv className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Series Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/anime"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Sparkles className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Anime Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/books"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <BookOpen className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Books Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/websites"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Globe className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Websites & Links</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/projects"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <FolderGit2 className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Projects & Ideas</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/ai"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Bot className="w-4 h-4 text-[var(--color-accent)]" />
                <span>AI Assistant Workspace</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/inbox"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Inbox className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Inbox & Capture Review</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/settings"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <Settings className="w-4 h-4 text-[var(--color-accent)]" />
                <span>Settings & Preferences</span>
              </Command.Item>
            </Command.Group>

            <Command.Group heading="Quick Actions" className="text-[10px] text-[var(--color-muted)] font-semibold px-2 py-1.5  mt-1">
              <Command.Item
                onSelect={() => runCommand(toggleSidebar)}
                className="flex items-center justify-between px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <div className="flex items-center gap-2.5">
                  {sidebarCollapsed ? <PanelLeft className="w-4 h-4 text-[var(--color-ink-2)]" /> : <PanelLeftClose className="w-4 h-4 text-[var(--color-ink-2)]" />}
                  <span>{sidebarCollapsed ? "Expand Sidebar" : "Collapse Sidebar"}</span>
                </div>
                <kbd className="text-[10px] font-mono text-[var(--color-muted)]">Ctrl+B</kbd>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => window.location.reload())}
                className="flex items-center gap-2.5 px-3 py-2 rounded-[2px] cursor-pointer text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] aria-selected:bg-[var(--color-ink)] aria-selected:text-[var(--color-surface)]"
              >
                <RefreshCw className="w-4 h-4 text-[var(--color-ink-2)]" />
                <span>Reload Window</span>
              </Command.Item>
            </Command.Group>
          </Command.List>

          <div className="px-3.5 py-2 border-t border-[var(--color-rule)] bg-[var(--color-paper)] flex items-center justify-between text-[11px] text-[var(--color-muted)]">
            <span>Navigation: <kbd className="font-mono text-[var(--color-ink-2)]">↑</kbd> <kbd className="font-mono text-[var(--color-ink-2)]">↓</kbd> to select</span>
            <span>Confirm: <kbd className="font-mono text-[var(--color-ink-2)]">Enter</kbd></span>
          </div>
        </Command>
      </div>
    </div>
  );
}
