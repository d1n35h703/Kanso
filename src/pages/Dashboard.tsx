import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card, CardHeader, CardTitle, CardDescription, CardContent } from "../components/ui/Card";
import { Button } from "../components/ui/Button";
import { Badge } from "../components/ui/Badge";
import {
  Gamepad2,
  Film,
  BookOpen,
  Globe,
  Plus,
  RefreshCw,
  Database,
  ShieldCheck,
  Cpu,
  Inbox,
} from "lucide-react";

interface DashboardProps {
  appInfo: {
    name: string;
    version: string;
    environment: string;
    timestamp: string;
  } | null;
  dbStatus: {
    path: string;
    session_count: number;
    event_count: number;
    metadata: Record<string, string>;
  } | null;
  events: Array<{
    id: string;
    event_type: string;
    payload: string | null;
    created_at: string;
  }>;
  onRefresh: () => void;
  isTauriEnv: boolean;
}

export function Dashboard({ appInfo, dbStatus, events, onRefresh, isTauriEnv }: DashboardProps) {
  const [testNote, setTestNote] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);

  async function handleAddEvent(e: React.FormEvent) {
    e.preventDefault();
    if (!testNote.trim() || !isTauriEnv) return;

    setIsSubmitting(true);
    try {
      await invoke("record_session_event", {
        eventType: "DASHBOARD_NOTE",
        payload: testNote.trim(),
      });
      setTestNote("");
      onRefresh();
    } catch (err) {
      console.error("Failed to add event:", err);
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      {/* Top Banner / Welcome */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 bg-gradient-to-r from-[#191d20] to-[#14171a] border border-[#202428] rounded-2xl p-6 shadow-sm">
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-xl font-bold text-[#f3f0ea] tracking-tight">Personal Command Center</h1>
            <Badge variant="accent">Phase 2: App Shell</Badge>
          </div>
          <p className="text-xs text-[#a3a6a8] mt-1.5 max-w-2xl leading-relaxed">
            Single-user local command center unified with offline SQLite persistence, narrow Rust IPC boundaries,
            and dark cinematic design on {appInfo?.environment ?? "Arch Linux Wayland"}.
          </p>
        </div>
        <div className="flex items-center gap-3">
          <Button variant="outline" size="sm" onClick={onRefresh}>
            <RefreshCw className="w-3.5 h-3.5 mr-1" />
            Refresh
          </Button>
          <Button variant="accent" size="sm" onClick={() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true }))}>
            <Plus className="w-3.5 h-3.5 mr-1" />
            Quick Command (Ctrl+K)
          </Button>
        </div>
      </div>

      {/* Metrics & System Health Grid */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        {/* Metric 1: SQLite Persistence */}
        <Card className="hover:border-[#2d3338] transition-colors">
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-xs font-medium text-[#a3a6a8]">Persistence Engine</CardTitle>
            <Database className="w-4 h-4 text-[#d98b48]" />
          </CardHeader>
          <CardContent>
            <div className="text-xl font-bold font-mono text-[#f3f0ea]">
              {dbStatus ? `${dbStatus.session_count} Launches` : "Connecting..."}
            </div>
            <p className="text-[11px] text-[#747a7d] mt-1 truncate">
              Schema {dbStatus?.metadata.schema_version ?? "V1.0"} • WAL Active
            </p>
          </CardContent>
        </Card>

        {/* Metric 2: Security Boundary */}
        <Card className="hover:border-[#2d3338] transition-colors">
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-xs font-medium text-[#a3a6a8]">Security Perimeter</CardTitle>
            <ShieldCheck className="w-4 h-4 text-emerald-400" />
          </CardHeader>
          <CardContent>
            <div className="text-xl font-bold text-emerald-400">Restricted IPC</div>
            <p className="text-[11px] text-[#747a7d] mt-1">Zero arbitrary shell • 0 secrets</p>
          </CardContent>
        </Card>

        {/* Metric 3: Target Platform */}
        <Card className="hover:border-[#2d3338] transition-colors">
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-xs font-medium text-[#a3a6a8]">Target Environment</CardTitle>
            <Cpu className="w-4 h-4 text-[#d98b48]" />
          </CardHeader>
          <CardContent>
            <div className="text-xl font-bold text-[#f3f0ea]">KDE Wayland</div>
            <p className="text-[11px] text-[#747a7d] mt-1">Arch Linux x86_64</p>
          </CardContent>
        </Card>

        {/* Metric 4: Ingestion & Sync */}
        <Card className="hover:border-[#2d3338] transition-colors">
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-xs font-medium text-[#a3a6a8]">Durable Sync Queue</CardTitle>
            <Inbox className="w-4 h-4 text-[#a3a6a8]" />
          </CardHeader>
          <CardContent>
            <div className="text-xl font-bold text-[#f3f0ea]">Local Standalone</div>
            <p className="text-[11px] text-[#747a7d] mt-1">Sync outbox ready for Phase 6</p>
          </CardContent>
        </Card>
      </div>

      {/* Main 2-Column Split: Library Modules Overview & Live Event Stream */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Left 2 Cols: Media Library Quick Shelves */}
        <div className="lg:col-span-2 space-y-4">
          <h3 className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
            Personal Library Shelves
          </h3>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <Card className="bg-[#191d20]/90">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <div className="flex items-center gap-2">
                  <Gamepad2 className="w-4 h-4 text-[#d98b48]" />
                  <CardTitle>Games Library</CardTitle>
                </div>
                <Badge variant="subtle">Catalog</Badge>
              </CardHeader>
              <CardContent>
                <CardDescription>
                  Tracking status, Steam achievements, ratings, custom notes, and play sessions.
                </CardDescription>
                <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                  <span>Status: Ready for Phase 4</span>
                  <span className="font-mono text-[#d98b48]">0 items</span>
                </div>
              </CardContent>
            </Card>

            <Card className="bg-[#191d20]/90">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <div className="flex items-center gap-2">
                  <Film className="w-4 h-4 text-[#d98b48]" />
                  <CardTitle>Movies & Series</CardTitle>
                </div>
                <Badge variant="subtle">Watchlist</Badge>
              </CardHeader>
              <CardContent>
                <CardDescription>
                  Season and episode tracking, TMDB metadata lookup with offline cache.
                </CardDescription>
                <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                  <span>Status: Ready for Phase 4</span>
                  <span className="font-mono text-[#d98b48]">0 items</span>
                </div>
              </CardContent>
            </Card>

            <Card className="bg-[#191d20]/90">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <div className="flex items-center gap-2">
                  <BookOpen className="w-4 h-4 text-[#d98b48]" />
                  <CardTitle>Books & Reading</CardTitle>
                </div>
                <Badge variant="subtle">Reading</Badge>
              </CardHeader>
              <CardContent>
                <CardDescription>
                  Page progress tracking, Open Library metadata, highlights, and collections.
                </CardDescription>
                <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                  <span>Status: Ready for Phase 4</span>
                  <span className="font-mono text-[#d98b48]">0 items</span>
                </div>
              </CardContent>
            </Card>

            <Card className="bg-[#191d20]/90">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <div className="flex items-center gap-2">
                  <Globe className="w-4 h-4 text-[#d98b48]" />
                  <CardTitle>Websites & Links</CardTitle>
                </div>
                <Badge variant="subtle">Vertical Slice</Badge>
              </CardHeader>
              <CardContent>
                <CardDescription>
                  Saved bookmarks, system default browser launcher, URL metadata extraction.
                </CardDescription>
                <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                  <span className="text-[#f0b77d] font-medium">Target: Phase 3 Slice</span>
                  <span className="font-mono text-[#d98b48]">0 items</span>
                </div>
              </CardContent>
            </Card>
          </div>
        </div>

        {/* Right Col: Live SQLite Audit & Quick Note Creator */}
        <div className="space-y-4">
          <h3 className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
            SQLite Event Journal
          </h3>

          <Card className="bg-[#191d20]">
            <CardHeader className="pb-3">
              <CardTitle className="text-xs">Live Database Write</CardTitle>
              <CardDescription>
                Direct verification that React triggers typed Rust commands that write to SQLite.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form onSubmit={handleAddEvent} className="space-y-2.5">
                <input
                  type="text"
                  value={testNote}
                  onChange={(e) => setTestNote(e.target.value)}
                  placeholder="Record note in SQLite..."
                  disabled={!isTauriEnv || isSubmitting}
                  className="w-full bg-[#101214] border border-[#2d3338] focus:border-[#d98b48] outline-none text-xs rounded-lg px-3 py-2 text-[#f3f0ea] placeholder-[#747a7d]"
                />
                <Button
                  type="submit"
                  size="sm"
                  variant="accent"
                  className="w-full"
                  disabled={!isTauriEnv || isSubmitting || !testNote.trim()}
                >
                  {isSubmitting ? "Persisting..." : "Save Event to Database"}
                </Button>
              </form>

              <div className="mt-4 pt-4 border-t border-[#202428]">
                <span className="text-[10px] font-semibold text-[#747a7d] uppercase tracking-wider block mb-2">
                  Recent Persisted Events ({events.length})
                </span>
                <div className="space-y-2 max-h-48 overflow-y-auto pr-1">
                  {events.length === 0 ? (
                    <p className="text-[11px] text-[#747a7d] italic py-2">No custom events yet.</p>
                  ) : (
                    events.slice(0, 5).map((evt) => (
                      <div
                        key={evt.id}
                        className="bg-[#101214] border border-[#202428] p-2.5 rounded-lg text-xs flex flex-col gap-1"
                      >
                        <div className="flex items-center justify-between text-[10px] text-[#747a7d]">
                          <span className="font-mono text-[#d98b48]">{evt.event_type}</span>
                          <span className="font-mono">
                            {new Date(evt.created_at).toLocaleTimeString()}
                          </span>
                        </div>
                        <span className="text-[#f3f0ea] text-[11px]">{evt.payload}</span>
                      </div>
                    ))
                  )}
                </div>
              </div>
            </CardContent>
          </Card>
        </div>
      </div>
    </div>
  );
}
