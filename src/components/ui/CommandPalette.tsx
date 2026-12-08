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
  const { commandPaletteOpen, setCommandPaletteOpen, toggleSidebar, sidebarCollapsed } = useUiStore();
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
      className="fixed inset-0 z-50 flex items-start justify-center pt-24 px-4 bg-black/60 backdrop-blur-sm animate-in fade-in duration-150"
    >
      <div
        className="w-full max-w-xl bg-[#191d20] border border-[#2d3338] rounded-xl shadow-2xl overflow-hidden text-[#f3f0ea]"
        onClick={(e) => e.stopPropagation()}
      >
        <Command label="Global Command Palette">
          <div className="flex items-center px-3.5 border-b border-[#202428] bg-[#101214]/80">
            <Search className="w-4 h-4 text-[#747a7d] mr-2.5 shrink-0" />
            <Command.Input
              autoFocus
              placeholder="Type a command, module name, or search action..."
              className="w-full h-12 bg-transparent outline-none text-xs text-[#f3f0ea] placeholder-[#747a7d]"
            />
            <kbd className="text-[10px] bg-[#252a2e] text-[#a3a6a8] px-1.5 py-0.5 rounded border border-[#2d3338] font-mono">
              ESC
            </kbd>
          </div>

          <Command.List className="max-h-72 overflow-y-auto p-2 text-xs">
            <Command.Empty className="py-6 text-center text-xs text-[#747a7d]">
              No matching modules or actions found.
            </Command.Empty>

            <Command.Group heading="Navigation" className="text-[10px] text-[#747a7d] font-semibold px-2 py-1.5 uppercase tracking-wider">
              <Command.Item
                onSelect={() => runCommand(() => navigate("/"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <LayoutDashboard className="w-4 h-4 text-[#d98b48]" />
                <span>Dashboard</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/games"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Gamepad2 className="w-4 h-4 text-[#d98b48]" />
                <span>Games Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/movies"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Film className="w-4 h-4 text-[#d98b48]" />
                <span>Movies Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/series"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Tv className="w-4 h-4 text-[#d98b48]" />
                <span>Series Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/anime"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Sparkles className="w-4 h-4 text-[#d98b48]" />
                <span>Anime Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/books"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <BookOpen className="w-4 h-4 text-[#d98b48]" />
                <span>Books Library</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/websites"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Globe className="w-4 h-4 text-[#d98b48]" />
                <span>Websites & Links</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/projects"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <FolderGit2 className="w-4 h-4 text-[#d98b48]" />
                <span>Projects & Ideas</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/ai"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Bot className="w-4 h-4 text-[#d98b48]" />
                <span>AI Assistant Workspace</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/inbox"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Inbox className="w-4 h-4 text-[#d98b48]" />
                <span>Inbox & Capture Review</span>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => navigate("/settings"))}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <Settings className="w-4 h-4 text-[#d98b48]" />
                <span>Settings & Preferences</span>
              </Command.Item>
            </Command.Group>

            <Command.Group heading="Quick Actions" className="text-[10px] text-[#747a7d] font-semibold px-2 py-1.5 uppercase tracking-wider mt-1">
              <Command.Item
                onSelect={() => runCommand(toggleSidebar)}
                className="flex items-center justify-between px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <div className="flex items-center gap-2.5">
                  {sidebarCollapsed ? <PanelLeft className="w-4 h-4 text-[#a3a6a8]" /> : <PanelLeftClose className="w-4 h-4 text-[#a3a6a8]" />}
                  <span>{sidebarCollapsed ? "Expand Sidebar" : "Collapse Sidebar"}</span>
                </div>
                <kbd className="text-[10px] font-mono text-[#747a7d]">Ctrl+B</kbd>
              </Command.Item>

              <Command.Item
                onSelect={() => runCommand(() => window.location.reload())}
                className="flex items-center gap-2.5 px-3 py-2 rounded-lg cursor-pointer text-[#f3f0ea] hover:bg-[#252a2e] aria-selected:bg-[#252a2e] aria-selected:text-[#f0b77d]"
              >
                <RefreshCw className="w-4 h-4 text-[#a3a6a8]" />
                <span>Reload Window</span>
              </Command.Item>
            </Command.Group>
          </Command.List>

          <div className="px-3.5 py-2 border-t border-[#202428] bg-[#101214] flex items-center justify-between text-[11px] text-[#747a7d]">
            <span>Navigation: <kbd className="font-mono text-[#a3a6a8]">↑</kbd> <kbd className="font-mono text-[#a3a6a8]">↓</kbd> to select</span>
            <span>Confirm: <kbd className="font-mono text-[#a3a6a8]">Enter</kbd></span>
          </div>
        </Command>
      </div>
    </div>
  );
}
