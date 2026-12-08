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
  { id: "system_metrics", title: "Status", visible: true },
  { id: "continue_tracking", title: "Continue", visible: true },
  { id: "library_shelves", title: "Your Library", visible: true },
  { id: "event_journal", title: "Projects & Quick Notes", visible: true },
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
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-none p-5">
        <div>
          <h1 className="text-xl font-bold text-[var(--color-ink)] tracking-tight">Dashboard</h1>
          <p className="text-xs text-[var(--color-ink-2)] mt-1">
            Quick overview of your library, projects, and recent notes.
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
            Customize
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
            Quick Search
          </Button>
        </div>
      </div>

      {/* Widget Customization Drawer / Panel */}
      {showConfigModal && (
        <Card className="border-[var(--color-accent)] bg-[var(--color-surface)] p-4 transition-colors duration-200 motion-reduce:transition-none">
          <div className="flex items-center justify-between pb-3 border-b border-[var(--color-rule-subtle)]">
            <div className="flex items-center gap-2">
              <SlidersHorizontal className="w-4 h-4 text-[var(--color-accent)]" />
              <h2 className="text-xs font-semibold text-[var(--color-ink)] ">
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
                className="flex items-center justify-between p-2.5 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-[2px] text-xs"
              >
                <div className="flex items-center gap-2 truncate">
                  <span className="font-mono text-[10px] text-[var(--color-muted)]">{idx + 1}.</span>
                  <span className="text-[var(--color-ink)] truncate">{w.title}</span>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => moveWidget(idx, "up")}
                    disabled={idx === 0}
                    className="p-1 text-[var(--color-ink-2)] hover:text-[var(--color-ink)] disabled:opacity-30"
                    title="Move Up"
                  >
                    <ArrowUp className="w-3 h-3" />
                  </button>
                  <button
                    onClick={() => moveWidget(idx, "down")}
                    disabled={idx === widgets.length - 1}
                    className="p-1 text-[var(--color-ink-2)] hover:text-[var(--color-ink)] disabled:opacity-30"
                    title="Move Down"
                  >
                    <ArrowDown className="w-3 h-3" />
                  </button>
                  <button
                    onClick={() => toggleWidgetVisibility(w.id)}
                    className="p-1 text-[var(--color-ink-2)] hover:text-[var(--color-ink)]"
                    title={w.visible ? "Hide Widget" : "Show Widget"}
                  >
                    {w.visible ? (
                      <Eye className="w-3.5 h-3.5 text-[var(--color-ok)]" />
                    ) : (
                      <EyeOff className="w-3.5 h-3.5 text-[var(--color-danger)]" />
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
                <div
                  key={widget.id}
                  className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] divide-y sm:divide-y-0 sm:divide-x divide-[var(--color-rule-subtle)]"
                >
                  <div className="p-4 hover:bg-[var(--color-paper)] transition-colors">
                    <div className="flex items-center justify-between mb-2">
                      <span className="text-xs font-medium text-[var(--color-muted)]">Storage</span>
                      <span className="font-mono text-[10px] text-[var(--color-muted)]">01</span>
                    </div>
                    <div className="text-lg font-semibold font-mono tabular-nums text-[var(--color-ink)]">
                      {dbStatus ? `${dbStatus.session_count} Sessions` : "Connecting..."}
                    </div>
                    <p className="text-[11px] text-[var(--color-muted)] mt-1 truncate">
                      Saved locally on this device
                    </p>
                  </div>

                  <div className="p-4 hover:bg-[var(--color-paper)] transition-colors">
                    <div className="flex items-center justify-between mb-2">
                      <span className="text-xs font-medium text-[var(--color-muted)]">Privacy</span>
                      <span className="font-mono text-[10px] text-[var(--color-muted)]">02</span>
                    </div>
                    <div className="text-lg font-semibold text-[var(--color-ok)]">Local First</div>
                    <p className="text-[11px] text-[var(--color-muted)] mt-1">Keys stored in OS keyring</p>
                  </div>

                  <div className="p-4 hover:bg-[var(--color-paper)] transition-colors">
                    <div className="flex items-center justify-between mb-2">
                      <span className="text-xs font-medium text-[var(--color-muted)]">System</span>
                      <span className="font-mono text-[10px] text-[var(--color-muted)]">03</span>
                    </div>
                    <div className="text-lg font-semibold text-[var(--color-ink)]">Arch Linux</div>
                    <p className="text-[11px] text-[var(--color-muted)] mt-1">{appInfo?.environment ?? "KDE Plasma"}</p>
                  </div>

                  <div className="p-4 hover:bg-[var(--color-paper)] transition-colors">
                    <div className="flex items-center justify-between mb-2">
                      <span className="text-xs font-medium text-[var(--color-muted)]">Sync</span>
                      <span className="font-mono text-[10px] text-[var(--color-muted)]">04</span>
                    </div>
                    <div className="text-lg font-semibold text-[var(--color-ink)]">Ready</div>
                    <p className="text-[11px] text-[var(--color-muted)] mt-1">Telegram & cloud sync</p>
                  </div>
                </div>
              );

            case "continue_tracking":
              return (
                <Card key={widget.id} className="bg-[var(--color-surface)] border border-[var(--color-rule-subtle)]">
                  <CardHeader className="flex flex-row items-center justify-between pb-3">
                    <div className="flex items-center gap-2">
                      <PlayCircle className="w-4 h-4 text-[var(--color-accent)]" />
                      <CardTitle className="text-sm">Continue</CardTitle>
                    </div>
                  </CardHeader>
                  <CardContent>
                    <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                      <div className="p-3 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-none flex items-center justify-between">
                        <div className="flex items-center gap-2.5">
                          <Film className="w-4 h-4 text-[var(--color-accent)]" />
                          <div>
                            <div className="text-xs font-medium text-[var(--color-ink)]">Movies & Series</div>
                            <div className="text-[10px] text-[var(--color-muted)]">Watchlist & shows</div>
                          </div>
                        </div>
                        <Badge variant="accent">Watching</Badge>
                      </div>

                      <div className="p-3 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-none flex items-center justify-between">
                        <div className="flex items-center gap-2.5">
                          <BookOpen className="w-4 h-4 text-[var(--color-accent)]" />
                          <div>
                            <div className="text-xs font-medium text-[var(--color-ink)]">Books</div>
                            <div className="text-[10px] text-[var(--color-muted)]">Reading list</div>
                          </div>
                        </div>
                        <Badge variant="accent">Reading</Badge>
                      </div>

                      <div className="p-3 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-none flex items-center justify-between">
                        <div className="flex items-center gap-2.5">
                          <Gamepad2 className="w-4 h-4 text-[var(--color-accent)]" />
                          <div>
                            <div className="text-xs font-medium text-[var(--color-ink)]">Games</div>
                            <div className="text-[10px] text-[var(--color-muted)]">Backlog & active</div>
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
                <div key={widget.id} className="space-y-2.5">
                  <div className="flex items-center justify-between">
                    <h3 className="text-xs font-semibold text-[var(--color-ink-2)]">
                      Your Library
                    </h3>
                    <span className="font-mono text-[10px] text-[var(--color-muted)]">01—04</span>
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] divide-y sm:divide-y-0 sm:divide-x divide-[var(--color-rule-subtle)]">
                    <div className="p-5 hover:bg-[var(--color-paper)] transition-colors space-y-2">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <Gamepad2 className="w-4 h-4 text-[var(--color-accent)]" />
                          <span className="text-sm font-semibold text-[var(--color-ink)]">Games</span>
                        </div>
                        <span className="font-mono text-[10px] text-[var(--color-muted)]">01</span>
                      </div>
                      <p className="text-xs text-[var(--color-muted)] leading-relaxed">
                        Track games, hours played, ratings, and notes.
                      </p>
                    </div>

                    <div className="p-5 hover:bg-[var(--color-paper)] transition-colors space-y-2">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <Film className="w-4 h-4 text-[var(--color-accent)]" />
                          <span className="text-sm font-semibold text-[var(--color-ink)]">Movies & Series</span>
                        </div>
                        <span className="font-mono text-[10px] text-[var(--color-muted)]">02</span>
                      </div>
                      <p className="text-xs text-[var(--color-muted)] leading-relaxed">
                        Track movies, seasons, episodes, and Top 10 lists.
                      </p>
                    </div>

                    <div className="p-5 hover:bg-[var(--color-paper)] transition-colors space-y-2">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <BookOpen className="w-4 h-4 text-[var(--color-accent)]" />
                          <span className="text-sm font-semibold text-[var(--color-ink)]">Books</span>
                        </div>
                        <span className="font-mono text-[10px] text-[var(--color-muted)]">03</span>
                      </div>
                      <p className="text-xs text-[var(--color-muted)] leading-relaxed">
                        Track pages read, authors, ratings, and notes.
                      </p>
                    </div>

                    <div className="p-5 hover:bg-[var(--color-paper)] transition-colors space-y-2">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <Globe className="w-4 h-4 text-[var(--color-accent)]" />
                          <span className="text-sm font-semibold text-[var(--color-ink)]">Websites</span>
                        </div>
                        <span className="font-mono text-[10px] text-[var(--color-muted)]">04</span>
                      </div>
                      <p className="text-xs text-[var(--color-muted)] leading-relaxed">
                        Your saved bookmarks, categories, and links.
                      </p>
                    </div>
                  </div>
                </div>
              );

            case "event_journal":
              return (
                <div key={widget.id} className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                  <div className="lg:col-span-2 space-y-4">
                    <h3 className="text-xs font-semibold text-[var(--color-ink-2)] ">
                      Projects & Ideas
                    </h3>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      <Card className="bg-[var(--color-surface)]">
                        <CardHeader className="flex flex-row items-center justify-between pb-2">
                          <div className="flex items-center gap-2">
                            <FolderGit2 className="w-4 h-4 text-[var(--color-accent)]" />
                            <CardTitle>Projects</CardTitle>
                          </div>
                        </CardHeader>
                        <CardContent>
                          <CardDescription>
                            Track your coding projects, tasks, and local folders.
                          </CardDescription>
                        </CardContent>
                      </Card>

                      <Card className="bg-[var(--color-surface)]">
                        <CardHeader className="flex flex-row items-center justify-between pb-2">
                          <div className="flex items-center gap-2">
                            <Sparkles className="w-4 h-4 text-[var(--color-accent)]" />
                            <CardTitle>Ideas</CardTitle>
                          </div>
                        </CardHeader>
                        <CardContent>
                          <CardDescription>
                            Write down new ideas and compare them with existing projects.
                          </CardDescription>
                        </CardContent>
                      </Card>
                    </div>
                  </div>

                  {/* Right Col: Quick Notes */}
                  <div className="space-y-4">
                    <h3 className="text-xs font-semibold text-[var(--color-ink-2)] ">
                      Quick Notes
                    </h3>

                    <Card className="bg-[var(--color-surface)]">
                      <CardHeader className="pb-3">
                        <CardTitle className="text-xs">Add a Quick Note</CardTitle>
                        <CardDescription>
                          Saved directly to your local database.
                        </CardDescription>
                      </CardHeader>
                      <CardContent>
                        <form onSubmit={handleAddEvent} className="space-y-2.5">
                          <input
                            type="text"
                            value={testNote}
                            onChange={(e) => setTestNote(e.target.value)}
                            placeholder="Write a quick note..."
                            disabled={!isTauriEnv || isSubmitting}
                            className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none text-xs rounded-[2px] px-3 py-2 text-[var(--color-ink)] placeholder-[var(--color-muted)]"
                          />
                          <Button
                            type="submit"
                            size="sm"
                            variant="accent"
                            className="w-full"
                            disabled={!isTauriEnv || isSubmitting || !testNote.trim()}
                          >
                            {isSubmitting ? "Saving..." : "Save Note"}
                          </Button>
                        </form>

                        <div className="mt-4 pt-4 border-t border-[var(--color-rule-subtle)]">
                          <span className="text-[10px] font-semibold text-[var(--color-muted)]  block mb-2">
                            Recent Notes ({events.length})
                          </span>
                          <div className="space-y-2 max-h-48 overflow-y-auto pr-1">
                            {events.length === 0 ? (
                              <p className="text-[11px] text-[var(--color-muted)] italic py-2">No notes yet.</p>
                            ) : (
                              events.slice(0, 5).map((evt) => (
                                <div
                                  key={evt.id}
                                  className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] p-2.5 rounded-[2px] text-xs flex flex-col gap-1"
                                >
                                  <div className="flex items-center justify-between text-[10px] text-[var(--color-muted)]">
                                    <span className="font-mono text-[var(--color-accent)]">{evt.event_type}</span>
                                    <span className="font-mono">
                                      {new Date(evt.created_at).toLocaleTimeString()}
                                    </span>
                                  </div>
                                  <span className="text-[var(--color-ink)] text-[11px]">{evt.payload}</span>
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
