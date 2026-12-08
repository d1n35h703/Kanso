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
    <div className="flex h-screen w-full bg-[var(--color-paper)] text-[var(--color-ink)] overflow-hidden">
      {/* Collapsible Left Navigation */}
      <Sidebar />

      {/* Main Content Area */}
      <div className="flex-1 flex flex-col h-screen overflow-hidden min-w-0">
        {/* Sticky Top Context Navigation */}
        <TopBar
          dbConnected={dbConnected}
          sessionCount={sessionCount}
          onRefresh={onRefresh}
        />

        {/* Scrollable Viewport */}
        <main className="flex-1 overflow-y-auto p-6 lg:p-8 space-y-6">
          {children}
        </main>
      </div>

      {/* Global Command Palette (Ctrl+K) */}
      <CommandPalette />
    </div>
  );
}
