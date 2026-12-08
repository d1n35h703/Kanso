import React, { useState, useEffect } from "react";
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
  SlidersHorizontal,
  Eye,
  EyeOff,
  ArrowUp,
  ArrowDown,
  PlayCircle,
  FolderGit2,
  Sparkles,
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

export type WidgetId =
  | "system_metrics"
  | "library_shelves"
  | "continue_tracking"
  | "event_journal";

interface WidgetConfig {
  id: WidgetId;
  title: string;
  visible: boolean;
}

const DEFAULT_WIDGETS: WidgetConfig[] = [
  { id: "system_metrics", title: "System Health & Persistence", visible: true },
  { id: "continue_tracking", title: "Continue Watching & Reading", visible: true },
  { id: "library_shelves", title: "Personal Library Shelves", visible: true },
  { id: "event_journal", title: "SQLite Event Journal", visible: true },
];

export function Dashboard({ appInfo, dbStatus, events, onRefresh, isTauriEnv }: DashboardProps) {
  const [testNote, setTestNote] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [showConfigModal, setShowConfigModal] = useState(false);

  // Widget Layout state persisted in localStorage (validated against schema)
  const [widgets, setWidgets] = useState<WidgetConfig[]>(() => {
    try {
      const saved = localStorage.getItem("dashboard_widget_layout_v1");
      if (saved) {
        const parsed = JSON.parse(saved);
        if (Array.isArray(parsed)) {
          const validIds = new Set<WidgetId>(DEFAULT_WIDGETS.map((w) => w.id));
          const validItems = parsed.filter(
            (w): w is WidgetConfig =>
              typeof w === "object" &&
              w !== null &&
              validIds.has(w.id) &&
              typeof w.title === "string" &&
              typeof w.visible === "boolean"
          );
          if (validItems.length > 0) {
            const seen = new Set(validItems.map((w) => w.id));
            const missing = DEFAULT_WIDGETS.filter((w) => !seen.has(w.id));
            return [...validItems, ...missing];
          }
        }
      }
    } catch {
      // Fallback to default
    }
    return DEFAULT_WIDGETS;
  });

  useEffect(() => {
    try {
      localStorage.setItem("dashboard_widget_layout_v1", JSON.stringify(widgets));
    } catch {
      // Ignore storage errors
    }
  }, [widgets]);

  function toggleWidgetVisibility(id: WidgetId) {
    setWidgets((prev) =>
      prev.map((w) => (w.id === id ? { ...w, visible: !w.visible } : w))
    );
  }

  function moveWidget(index: number, direction: "up" | "down") {
    setWidgets((prev) => {
      const newIdx = direction === "up" ? index - 1 : index + 1;
      if (newIdx < 0 || newIdx >= prev.length) return prev;
      const copy = [...prev];
      const temp = copy[index];
      copy[index] = copy[newIdx];
      copy[newIdx] = temp;
      return copy;
    });
  }

  function resetWidgetLayout() {
    setWidgets(DEFAULT_WIDGETS);
  }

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
    <div className="space-y-6 max-w-7xl mx-auto motion-reduce:transition-none">
      {/* Top Banner / Welcome */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 bg-gradient-to-r from-[#191d20] to-[#14171a] border border-[#202428] rounded-2xl p-6 shadow-sm">
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-xl font-bold text-[#f3f0ea] tracking-tight">Personal Command Center</h1>
            <Badge variant="accent">Phase 10: Metadata & Polish</Badge>
          </div>
          <p className="text-xs text-[#a3a6a8] mt-1.5 max-w-2xl leading-relaxed">
            Single-user local command center unified with offline SQLite persistence, narrow Rust IPC boundaries,
            zero-cost metadata adapters (TMDB, AniList, Open Library, Steam), and dark cinematic design on{" "}
            {appInfo?.environment ?? "Arch Linux Wayland"}.
          </p>
        </div>
        <div className="flex items-center gap-3">
          <Button
            variant="outline"
            size="sm"
            onClick={() => setShowConfigModal(!showConfigModal)}
            className="text-xs"
          >
            <SlidersHorizontal className="w-3.5 h-3.5 mr-1" />
            Customize Widgets
          </Button>
          <Button variant="outline" size="sm" onClick={onRefresh}>
            <RefreshCw className="w-3.5 h-3.5 mr-1" />
            Refresh
          </Button>
          <Button
            variant="accent"
            size="sm"
            onClick={() =>
              window.dispatchEvent(
                new KeyboardEvent("keydown", { key: "k", ctrlKey: true })
              )
            }
          >
            <Plus className="w-3.5 h-3.5 mr-1" />
            Quick Command (Ctrl+K)
          </Button>
        </div>
      </div>

      {/* Widget Customization Drawer / Panel */}
      {showConfigModal && (
        <Card className="border-[#d98b48]/30 bg-[#14171a] p-4 transition-all duration-200 motion-reduce:transition-none">
          <div className="flex items-center justify-between pb-3 border-b border-[#202428]">
            <div className="flex items-center gap-2">
              <SlidersHorizontal className="w-4 h-4 text-[#d98b48]" />
              <h2 className="text-xs font-semibold text-[#f3f0ea] uppercase tracking-wider">
                Configure Dashboard Widgets
              </h2>
            </div>
            <div className="flex gap-2">
              <Button variant="ghost" size="sm" onClick={resetWidgetLayout} className="text-[11px] h-7">
                Reset Order
              </Button>
              <Button
                variant="outline"
                size="sm"
                onClick={() => setShowConfigModal(false)}
                className="text-[11px] h-7"
              >
                Close
              </Button>
            </div>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-3 mt-3">
            {widgets.map((w, idx) => (
              <div
                key={w.id}
                className="flex items-center justify-between p-2.5 bg-[#191d20] border border-[#2d3338] rounded-lg text-xs"
              >
                <div className="flex items-center gap-2 truncate">
                  <span className="font-mono text-[10px] text-[#747a7d]">{idx + 1}.</span>
                  <span className="text-[#f3f0ea] truncate">{w.title}</span>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => moveWidget(idx, "up")}
                    disabled={idx === 0}
                    className="p-1 text-[#a3a6a8] hover:text-[#f3f0ea] disabled:opacity-30"
                    title="Move Up"
                  >
                    <ArrowUp className="w-3 h-3" />
                  </button>
                  <button
                    onClick={() => moveWidget(idx, "down")}
                    disabled={idx === widgets.length - 1}
                    className="p-1 text-[#a3a6a8] hover:text-[#f3f0ea] disabled:opacity-30"
                    title="Move Down"
                  >
                    <ArrowDown className="w-3 h-3" />
                  </button>
                  <button
                    onClick={() => toggleWidgetVisibility(w.id)}
                    className="p-1 text-[#a3a6a8] hover:text-[#f3f0ea]"
                    title={w.visible ? "Hide Widget" : "Show Widget"}
                  >
                    {w.visible ? (
                      <Eye className="w-3.5 h-3.5 text-emerald-400" />
                    ) : (
                      <EyeOff className="w-3.5 h-3.5 text-rose-400" />
                    )}
                  </button>
                </div>
              </div>
            ))}
          </div>
        </Card>
      )}

      {/* Render Dynamic Configurable Widgets */}
      <div className="space-y-6">
        {widgets.map((widget) => {
          if (!widget.visible) return null;

          switch (widget.id) {
            case "system_metrics":
              return (
                <div key={widget.id} className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                  {/* Metric 1: SQLite Persistence */}
                  <Card className="hover:border-[#2d3338] transition-colors motion-reduce:transition-none">
                    <CardHeader className="flex flex-row items-center justify-between pb-2">
                      <CardTitle className="text-xs font-medium text-[#a3a6a8]">Persistence Engine</CardTitle>
                      <Database className="w-4 h-4 text-[#d98b48]" />
                    </CardHeader>
                    <CardContent>
                      <div className="text-xl font-bold font-mono text-[#f3f0ea]">
                        {dbStatus ? `${dbStatus.session_count} Launches` : "Connecting..."}
                      </div>
                      <p className="text-[11px] text-[#747a7d] mt-1 truncate">
                        Schema {dbStatus?.metadata.schema_version ?? "V7"} • WAL Active
                      </p>
                    </CardContent>
                  </Card>

                  {/* Metric 2: Security Boundary */}
                  <Card className="hover:border-[#2d3338] transition-colors motion-reduce:transition-none">
                    <CardHeader className="flex flex-row items-center justify-between pb-2">
                      <CardTitle className="text-xs font-medium text-[#a3a6a8]">Security Perimeter</CardTitle>
                      <ShieldCheck className="w-4 h-4 text-emerald-400" />
                    </CardHeader>
                    <CardContent>
                      <div className="text-xl font-bold text-emerald-400">Restricted IPC</div>
                      <p className="text-[11px] text-[#747a7d] mt-1">Zero arbitrary shell • OS Keyring</p>
                    </CardContent>
                  </Card>

                  {/* Metric 3: Target Platform */}
                  <Card className="hover:border-[#2d3338] transition-colors motion-reduce:transition-none">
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
                  <Card className="hover:border-[#2d3338] transition-colors motion-reduce:transition-none">
                    <CardHeader className="flex flex-row items-center justify-between pb-2">
                      <CardTitle className="text-xs font-medium text-[#a3a6a8]">Durable Sync Bridge</CardTitle>
                      <Inbox className="w-4 h-4 text-[#a3a6a8]" />
                    </CardHeader>
                    <CardContent>
                      <div className="text-xl font-bold text-[#f3f0ea]">Two-Way Sync</div>
                      <p className="text-[11px] text-[#747a7d] mt-1">Conflict triage & outbox ready</p>
                    </CardContent>
                  </Card>
                </div>
              );

            case "continue_tracking":
              return (
                <Card key={widget.id} className="bg-[#191d20]/90 border border-[#202428]">
                  <CardHeader className="flex flex-row items-center justify-between pb-3">
                    <div className="flex items-center gap-2">
                      <PlayCircle className="w-4 h-4 text-[#d98b48]" />
                      <CardTitle className="text-sm">Continue Watching, Reading & Playing</CardTitle>
                    </div>
                    <Badge variant="subtle">Active Media Shelf</Badge>
                  </CardHeader>
                  <CardContent>
                    <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                      <div className="p-3 bg-[#101214] border border-[#202428] rounded-xl flex items-center justify-between">
                        <div className="flex items-center gap-2.5">
                          <Film className="w-4 h-4 text-[#d98b48]" />
                          <div>
                            <div className="text-xs font-medium text-[#f3f0ea]">Movies & Series</div>
                            <div className="text-[10px] text-[#747a7d]">TMDB Metadata Enriched</div>
                          </div>
                        </div>
                        <Badge variant="accent">In Progress</Badge>
                      </div>

                      <div className="p-3 bg-[#101214] border border-[#202428] rounded-xl flex items-center justify-between">
                        <div className="flex items-center gap-2.5">
                          <BookOpen className="w-4 h-4 text-[#d98b48]" />
                          <div>
                            <div className="text-xs font-medium text-[#f3f0ea]">Books & Reading</div>
                            <div className="text-[10px] text-[#747a7d]">Open Library Enriched</div>
                          </div>
                        </div>
                        <Badge variant="accent">In Progress</Badge>
                      </div>

                      <div className="p-3 bg-[#101214] border border-[#202428] rounded-xl flex items-center justify-between">
                        <div className="flex items-center gap-2.5">
                          <Gamepad2 className="w-4 h-4 text-[#d98b48]" />
                          <div>
                            <div className="text-xs font-medium text-[#f3f0ea]">Games Library</div>
                            <div className="text-[10px] text-[#747a7d]">Steam Metadata Enriched</div>
                          </div>
                        </div>
                        <Badge variant="accent">Playing</Badge>
                      </div>
                    </div>
                  </CardContent>
                </Card>
              );

            case "library_shelves":
              return (
                <div key={widget.id} className="space-y-4">
                  <h3 className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
                    Personal Library Shelves
                  </h3>

                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                    <Card className="bg-[#191d20]/90">
                      <CardHeader className="flex flex-row items-center justify-between pb-2">
                        <div className="flex items-center gap-2">
                          <Gamepad2 className="w-4 h-4 text-[#d98b48]" />
                          <CardTitle>Games Library</CardTitle>
                        </div>
                        <Badge variant="subtle">Steam API</Badge>
                      </CardHeader>
                      <CardContent>
                        <CardDescription>
                          Tracking status, Steam metadata, ratings, custom notes, and play sessions.
                        </CardDescription>
                        <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                          <span>Status: Online Enriched</span>
                          <span className="font-mono text-[#d98b48]">Active</span>
                        </div>
                      </CardContent>
                    </Card>

                    <Card className="bg-[#191d20]/90">
                      <CardHeader className="flex flex-row items-center justify-between pb-2">
                        <div className="flex items-center gap-2">
                          <Film className="w-4 h-4 text-[#d98b48]" />
                          <CardTitle>Movies & Series</CardTitle>
                        </div>
                        <Badge variant="subtle">TMDB API</Badge>
                      </CardHeader>
                      <CardContent>
                        <CardDescription>
                          Season and episode tracking, TMDB metadata lookup with verified artwork cache.
                        </CardDescription>
                        <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                          <span>Status: Online Enriched</span>
                          <span className="font-mono text-[#d98b48]">Active</span>
                        </div>
                      </CardContent>
                    </Card>

                    <Card className="bg-[#191d20]/90">
                      <CardHeader className="flex flex-row items-center justify-between pb-2">
                        <div className="flex items-center gap-2">
                          <BookOpen className="w-4 h-4 text-[#d98b48]" />
                          <CardTitle>Books & Reading</CardTitle>
                        </div>
                        <Badge variant="subtle">Open Library</Badge>
                      </CardHeader>
                      <CardContent>
                        <CardDescription>
                          Page progress tracking, Open Library metadata, highlights, and collections.
                        </CardDescription>
                        <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                          <span>Status: Online Enriched</span>
                          <span className="font-mono text-[#d98b48]">Active</span>
                        </div>
                      </CardContent>
                    </Card>

                    <Card className="bg-[#191d20]/90">
                      <CardHeader className="flex flex-row items-center justify-between pb-2">
                        <div className="flex items-center gap-2">
                          <Globe className="w-4 h-4 text-[#d98b48]" />
                          <CardTitle>Websites & Links</CardTitle>
                        </div>
                        <Badge variant="subtle">Local Slice</Badge>
                      </CardHeader>
                      <CardContent>
                        <CardDescription>
                          Saved bookmarks, system default browser launcher, URL metadata extraction.
                        </CardDescription>
                        <div className="mt-4 pt-3 border-t border-[#202428] flex justify-between items-center text-[11px] text-[#747a7d]">
                          <span className="text-[#f0b77d] font-medium">Target: Phase 3 Slice</span>
                          <span className="font-mono text-[#d98b48]">Active</span>
                        </div>
                      </CardContent>
                    </Card>
                  </div>
                </div>
              );

            case "event_journal":
              return (
                <div key={widget.id} className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                  {/* Left 2 Cols: Project Intelligence & Quick Capture Summary */}
                  <div className="lg:col-span-2 space-y-4">
                    <h3 className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
                      Intelligence & Project Hub
                    </h3>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      <Card className="bg-[#191d20]/90">
                        <CardHeader className="flex flex-row items-center justify-between pb-2">
                          <div className="flex items-center gap-2">
                            <FolderGit2 className="w-4 h-4 text-[#d98b48]" />
                            <CardTitle>Project Roadmap</CardTitle>
                          </div>
                          <Badge variant="subtle">Phase 9</Badge>
                        </CardHeader>
                        <CardContent>
                          <CardDescription>
                            Technical repository scanning, dependency discovery, and profile proposals.
                          </CardDescription>
                        </CardContent>
                      </Card>

                      <Card className="bg-[#191d20]/90">
                        <CardHeader className="flex flex-row items-center justify-between pb-2">
                          <div className="flex items-center gap-2">
                            <Sparkles className="w-4 h-4 text-[#d98b48]" />
                            <CardTitle>Idea Incubator</CardTitle>
                          </div>
                          <Badge variant="subtle">AI Overlap</Badge>
                        </CardHeader>
                        <CardContent>
                          <CardDescription>
                            Low-friction quick intake and automated similarity comparison engine.
                          </CardDescription>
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
              );

            default:
              return null;
          }
        })}
      </div>
    </div>
  );
}
