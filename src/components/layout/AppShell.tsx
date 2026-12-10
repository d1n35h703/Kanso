import React from "react";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import { CommandPalette } from "../ui/CommandPalette";

interface AppShellProps {
  children: React.ReactNode;
  dbConnected: boolean;
  sessionCount: number;
  onRefresh?: () => void;
}

export function AppShell({ children, dbConnected, sessionCount, onRefresh }: AppShellProps) {
  return (
    <div className="flex h-dvh w-full text-[var(--color-ink)] overflow-hidden p-3 gap-3 bg-transparent">
      {/* Detached Floating Glass Sidebar Rail */}
      <Sidebar />

      {/* Main Spatial Workspace Column */}
      <div className="flex-1 flex flex-col h-full overflow-hidden min-w-0 gap-3">
        {/* Detached Floating Glass Top Command Bar */}
        <TopBar
          dbConnected={dbConnected}
          sessionCount={sessionCount}
          onRefresh={onRefresh}
        />

        {/* Scrollable Spatial Viewport */}
        <main className="flex-1 overflow-y-auto px-2 sm:px-4 pb-6 pt-1 space-y-6">
          {children}
        </main>
      </div>

      {/* Global Command Palette (Ctrl+K) */}
      <CommandPalette />
    </div>
  );
}
