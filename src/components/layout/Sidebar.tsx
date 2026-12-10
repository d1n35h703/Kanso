import { NavLink } from "react-router-dom";
import { useUiStore } from "../../store/uiStore";
import { cn } from "../../lib/utils";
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
} from "lucide-react";

interface NavItem {
  name: string;
  to: string;
  icon: React.ComponentType<{ className?: string }>;
}

interface NavGroup {
  label?: string;
  items: NavItem[];
}

const navGroups: NavGroup[] = [
  {
    items: [{ name: "Dashboard", to: "/", icon: LayoutDashboard }],
  },
  {
    label: "Media & Bookmarks",
    items: [
      { name: "Games", to: "/games", icon: Gamepad2 },
      { name: "Movies", to: "/movies", icon: Film },
      { name: "Series", to: "/series", icon: Tv },
      { name: "Anime", to: "/anime", icon: Sparkles },
      { name: "Books", to: "/books", icon: BookOpen },
      { name: "Websites", to: "/websites", icon: Globe },
    ],
  },
  {
    label: "Workspace",
    items: [
      { name: "Projects", to: "/projects", icon: FolderGit2 },
      { name: "AI Assistant", to: "/ai", icon: Bot },
      { name: "Inbox", to: "/inbox", icon: Inbox },
    ],
  },
];

export function Sidebar() {
  const sidebarCollapsed = useUiStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);

  return (
    <aside
      className={cn(
        "h-full flex flex-col justify-between rounded-2xl spatial-glass z-30 select-none shrink-0 transition-[width] duration-200 overflow-hidden",
        sidebarCollapsed ? "w-[68px]" : "w-60",
      )}
    >
      {/* Brand Header */}
      <div className="flex flex-col min-h-0 overflow-hidden flex-1">
        <div className="h-16 flex items-center justify-between px-3.5 shrink-0">
          <div className="flex items-center gap-2.5 overflow-hidden">
            <div
              aria-label="Kanso emblem"
              className="w-8 h-8 rounded-xl bg-[var(--color-accent)] shadow-[var(--shadow-spatial-accent)] flex items-center justify-center font-semibold text-[var(--color-accent-ink)] shrink-0 text-sm"
            >
              K
            </div>
            {!sidebarCollapsed && (
              <div className="flex flex-col truncate">
                <span className="text-sm font-bold text-[var(--color-ink)] tracking-tight truncate leading-tight">
                  Kanso
                </span>
                <span className="text-[11px] text-[var(--color-muted)] truncate">
                  Personal Hub
                </span>
              </div>
            )}
          </div>
          <button
            type="button"
            onClick={toggleSidebar}
            title={sidebarCollapsed ? "Expand Sidebar (Ctrl+B)" : "Collapse Sidebar (Ctrl+B)"}
            aria-label={sidebarCollapsed ? "Expand Sidebar" : "Collapse Sidebar"}
            className="p-1.5 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/70 transition-colors cursor-pointer"
          >
            {sidebarCollapsed ? (
              <PanelLeft className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        {/* Grouped Spatial Navigation */}
        <nav aria-label="Primary Navigation" className="px-2.5 pb-3 space-y-4 overflow-y-auto flex-1">
          {navGroups.map((group, gIdx) => (
            <div key={group.label ?? gIdx} className="space-y-1">
              {group.label && !sidebarCollapsed && (
                <div className="px-3 pt-1 pb-0.5 text-[11px] font-medium text-[var(--color-muted)]">
                  {group.label}
                </div>
              )}
              {group.label && sidebarCollapsed && (
                <div className="mx-2 my-2 border-t border-[var(--color-rule-subtle)]" />
              )}
              {group.items.map((item) => {
                const Icon = item.icon;
                return (
                  <NavLink
                    key={item.to}
                    to={item.to}
                    end={item.to === "/"}
                    title={sidebarCollapsed ? item.name : undefined}
                    className={({ isActive }) =>
                      cn(
                        "flex items-center gap-2.5 px-3 py-2 rounded-xl text-[13px] transition-all duration-150 group",
                        isActive
                          ? "bg-[var(--color-accent-soft)] text-[var(--color-accent)] font-semibold shadow-[inset_0_1px_0_rgba(255,255,255,0.45)]"
                          : "text-[var(--color-ink-2)] font-medium hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/65",
                        sidebarCollapsed && "justify-center px-0",
                      )
                    }
                  >
                    {({ isActive }) => (
                      <>
                        <Icon
                          className={cn(
                            "w-4 h-4 shrink-0 transition-colors",
                            isActive
                              ? "text-[var(--color-accent)]"
                              : "text-[var(--color-muted)] group-hover:text-[var(--color-ink)]",
                          )}
                        />
                        {!sidebarCollapsed && <span className="truncate flex-1">{item.name}</span>}
                      </>
                    )}
                  </NavLink>
                );
              })}
            </div>
          ))}
        </nav>
      </div>

      {/* Footer Settings */}
      <div className="p-2.5 border-t border-[var(--color-rule-subtle)] shrink-0">
        <NavLink
          to="/settings"
          title={sidebarCollapsed ? "Settings" : undefined}
          className={({ isActive }) =>
            cn(
              "flex items-center gap-2.5 px-3 py-2 rounded-xl text-[13px] transition-all duration-150",
              isActive
                ? "bg-[var(--color-accent-soft)] text-[var(--color-accent)] font-semibold"
                : "text-[var(--color-ink-2)] font-medium hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/65",
              sidebarCollapsed && "justify-center px-0",
            )
          }
        >
          {({ isActive }) => (
            <>
              <Settings
                className={cn(
                  "w-4 h-4 shrink-0",
                  isActive ? "text-[var(--color-accent)]" : "text-[var(--color-muted)]",
                )}
              />
              {!sidebarCollapsed && <span className="flex-1 truncate">Settings</span>}
            </>
          )}
        </NavLink>
      </div>
    </aside>
  );
}
