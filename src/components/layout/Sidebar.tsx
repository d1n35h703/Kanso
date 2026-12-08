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
  code: string;
  name: string;
  to: string;
  icon: React.ComponentType<{ className?: string }>;
}

const navItems: NavItem[] = [
  { code: "01", name: "Dashboard", to: "/", icon: LayoutDashboard },
  { code: "02", name: "Games", to: "/games", icon: Gamepad2 },
  { code: "03", name: "Movies", to: "/movies", icon: Film },
  { code: "04", name: "Series", to: "/series", icon: Tv },
  { code: "05", name: "Anime", to: "/anime", icon: Sparkles },
  { code: "06", name: "Books", to: "/books", icon: BookOpen },
  { code: "07", name: "Websites", to: "/websites", icon: Globe },
  { code: "08", name: "Projects", to: "/projects", icon: FolderGit2 },
  { code: "09", name: "AI Assistant", to: "/ai", icon: Bot },
  { code: "10", name: "Inbox", to: "/inbox", icon: Inbox },
];

export function Sidebar() {
  const sidebarCollapsed = useUiStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);

  return (
    <aside
      className={cn(
        "h-screen sticky top-0 flex flex-col justify-between border-r border-[var(--color-rule-subtle)] bg-[var(--color-surface)] z-30 select-none shrink-0",
        sidebarCollapsed ? "w-16" : "w-56",
      )}
    >
      {/* Brand Header */}
      <div>
        <div className="h-14 flex items-center justify-between px-3.5 border-b border-[var(--color-rule-subtle)]">
          <div className="flex items-center gap-2.5 overflow-hidden">
            <div className="w-7 h-7 rounded-[2px] bg-[var(--color-accent)] border-[1.5px] border-[var(--color-rule)] shadow-[2px_2px_0_var(--color-shadow)] flex items-center justify-center font-bold text-[var(--color-accent-ink)] shrink-0 text-xs">
              H
            </div>
            {!sidebarCollapsed && (
              <div className="flex flex-col truncate">
                <span className="text-xs font-semibold text-[var(--color-ink)] tracking-tight truncate">
                  Personal Hub
                </span>
                <span className="text-[10px] text-[var(--color-muted)] font-mono">v0.1.0</span>
              </div>
            )}
          </div>
          <button
            onClick={toggleSidebar}
            title={sidebarCollapsed ? "Expand Sidebar (Ctrl+B)" : "Collapse Sidebar (Ctrl+B)"}
            className="p-1.5 rounded-[2px] text-[var(--color-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper)] transition-colors cursor-pointer"
          >
            {sidebarCollapsed ? (
              <PanelLeft className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        {/* Strict Modular Index Navigation */}
        <nav className="p-2 space-y-0.5">
          {navItems.map((item) => {
            const Icon = item.icon;
            return (
              <NavLink
                key={item.to}
                to={item.to}
                title={sidebarCollapsed ? item.name : undefined}
                className={({ isActive }) =>
                  cn(
                    "flex items-center gap-2.5 px-2.5 py-2 rounded-[2px] text-xs border transition-colors group",
                    isActive
                      ? "bg-[var(--color-paper)] text-[var(--color-ink)] font-semibold border-[var(--color-rule)] shadow-[2px_2px_0_var(--color-shadow)]"
                      : "border-transparent text-[var(--color-ink-2)] font-medium hover:text-[var(--color-ink)] hover:bg-[var(--color-paper)]",
                    sidebarCollapsed && "justify-center px-0",
                  )
                }
              >
                {({ isActive }) => (
                  <>
                    <Icon
                      className={cn(
                        "w-3.5 h-3.5 shrink-0",
                        isActive ? "text-[var(--color-accent)]" : "text-[var(--color-muted)] group-hover:text-[var(--color-ink)]",
                      )}
                    />
                    {!sidebarCollapsed && (
                      <>
                        <span className="truncate flex-1">{item.name}</span>
                        <span
                          aria-hidden="true"
                          className={cn(
                            "font-mono text-[10px] tabular-nums",
                            isActive ? "text-[var(--color-accent)] font-semibold" : "text-[var(--color-muted)]/70",
                          )}
                        >
                          {item.code}
                        </span>
                      </>
                    )}
                  </>
                )}
              </NavLink>
            );
          })}
        </nav>
      </div>

      {/* Footer Settings */}
      <div className="p-2 border-t border-[var(--color-rule-subtle)]">
        <NavLink
          to="/settings"
          title={sidebarCollapsed ? "Settings" : undefined}
          className={({ isActive }) =>
            cn(
              "flex items-center gap-2.5 px-2.5 py-2 rounded-[2px] text-xs border transition-colors",
              isActive
                ? "bg-[var(--color-paper)] text-[var(--color-ink)] font-semibold border-[var(--color-ink)] shadow-[2px_2px_0_var(--color-ink)]"
                : "border-transparent text-[var(--color-ink-2)] font-medium hover:text-[var(--color-ink)] hover:bg-[var(--color-paper)]",
              sidebarCollapsed && "justify-center px-0",
            )
          }
        >
          {({ isActive }) => (
            <>
              <Settings
                className={cn(
                  "w-3.5 h-3.5 shrink-0",
                  isActive ? "text-[var(--color-accent)]" : "text-[var(--color-muted)]",
                )}
              />
              {!sidebarCollapsed && (
                <>
                  <span className="flex-1">Settings</span>
                  <span
                    aria-hidden="true"
                    className={cn(
                      "font-mono text-[10px] tabular-nums",
                      isActive ? "text-[var(--color-accent)] font-semibold" : "text-[var(--color-muted)]/70",
                    )}
                  >
                    00
                  </span>
                </>
              )}
            </>
          )}
        </NavLink>
      </div>
    </aside>
  );
}
