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
  badge?: string;
}

const navItems: NavItem[] = [
  { name: "Dashboard", to: "/", icon: LayoutDashboard },
  { name: "Games", to: "/games", icon: Gamepad2 },
  { name: "Movies", to: "/movies", icon: Film },
  { name: "Series", to: "/series", icon: Tv },
  { name: "Anime", to: "/anime", icon: Sparkles },
  { name: "Books", to: "/books", icon: BookOpen },
  { name: "Websites", to: "/websites", icon: Globe },
  { name: "Projects", to: "/projects", icon: FolderGit2 },
  { name: "AI Assistant", to: "/ai", icon: Bot },
  { name: "Inbox", to: "/inbox", icon: Inbox, badge: "New" },
];

export function Sidebar() {
  const sidebarCollapsed = useUiStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);

  return (
    <aside
      className={cn(
        "h-screen sticky top-0 flex flex-col justify-between border-r border-[#202428] bg-[#101214] transition-all duration-200 z-30 select-none shrink-0",
        sidebarCollapsed ? "w-16" : "w-60",
      )}
    >
      {/* Brand Header */}
      <div>
        <div className="h-14 flex items-center justify-between px-3.5 border-b border-[#202428]">
          <div className="flex items-center gap-2.5 overflow-hidden">
            <div className="w-8 h-8 rounded-lg bg-[#d98b48] flex items-center justify-center font-bold text-[#101214] shrink-0 text-sm shadow-[0_0_12px_rgba(217,139,72,0.25)]">
              H
            </div>
            {!sidebarCollapsed && (
              <div className="flex flex-col truncate">
                <span className="text-xs font-bold text-[#f3f0ea] tracking-tight truncate">
                  Personal Hub
                </span>
                <span className="text-[10px] text-[#747a7d] font-mono">v0.1.0 • Desktop</span>
              </div>
            )}
          </div>
          <button
            onClick={toggleSidebar}
            title={sidebarCollapsed ? "Expand Sidebar (Ctrl+B)" : "Collapse Sidebar (Ctrl+B)"}
            className="p-1 rounded-md text-[#747a7d] hover:text-[#f3f0ea] hover:bg-[#191d20] transition-colors cursor-pointer"
          >
            {sidebarCollapsed ? (
              <PanelLeft className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        {/* Navigation Modules */}
        <nav className="p-2 space-y-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            return (
              <NavLink
                key={item.to}
                to={item.to}
                title={sidebarCollapsed ? item.name : undefined}
                className={({ isActive }) =>
                  cn(
                    "flex items-center gap-3 px-3 py-2 rounded-lg text-xs font-medium transition-all group relative",
                    isActive
                      ? "bg-[#191d20] text-[#f0b77d] border-l-2 border-[#d98b48] shadow-sm font-semibold"
                      : "text-[#a3a6a8] hover:text-[#f3f0ea] hover:bg-[#191d20]/50",
                    sidebarCollapsed && "justify-center px-0",
                  )
                }
              >
                <Icon className="w-4 h-4 shrink-0 transition-transform group-hover:scale-105" />
                {!sidebarCollapsed && <span className="truncate">{item.name}</span>}
                {!sidebarCollapsed && item.badge && (
                  <span className="ml-auto text-[9px] px-1.5 py-0.2 rounded-full bg-[#d98b48]/20 text-[#f0b77d] border border-[#d98b48]/30 font-mono">
                    {item.badge}
                  </span>
                )}
              </NavLink>
            );
          })}
        </nav>
      </div>

      {/* Footer Settings & System */}
      <div className="p-2 border-t border-[#202428] space-y-1">
        <NavLink
          to="/settings"
          title={sidebarCollapsed ? "Settings" : undefined}
          className={({ isActive }) =>
            cn(
              "flex items-center gap-3 px-3 py-2 rounded-lg text-xs font-medium transition-colors",
              isActive
                ? "bg-[#191d20] text-[#f0b77d] border-l-2 border-[#d98b48]"
                : "text-[#a3a6a8] hover:text-[#f3f0ea] hover:bg-[#191d20]/50",
              sidebarCollapsed && "justify-center px-0",
            )
          }
        >
          <Settings className="w-4 h-4 shrink-0" />
          {!sidebarCollapsed && <span>Settings</span>}
        </NavLink>
      </div>
    </aside>
  );
}
