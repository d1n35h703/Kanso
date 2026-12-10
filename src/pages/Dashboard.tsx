import React, { useState, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { Card } from "../components/ui/Card";
import { Button } from "../components/ui/Button";
import {
  Gamepad2,
  Film,
  BookOpen,
  Globe,
  RefreshCw,
  SlidersHorizontal,
  Eye,
  EyeOff,
  ArrowUp,
  ArrowDown,
  ArrowRight,
  FolderGit2,
  Lightbulb,
  Database,
  ShieldCheck,
  Monitor,
  CloudCheck,
  Search,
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
  const navigate = useNavigate();
  const [testNote, setTestNote] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [showConfigModal, setShowConfigModal] = useState(false);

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
    <div className="space-y-7 max-w-7xl mx-auto">
      {/* Spatial Header Row */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 pt-1">
        <div>
          <h1 className="text-2xl font-bold text-[var(--color-ink)] tracking-tight">Dashboard</h1>
          <p className="text-xs text-[var(--color-ink-2)] mt-1">
            Your local-first library, active projects, and quick capture workspace.
          </p>
        </div>
        <div className="flex items-center gap-2.5">
          <Button
            variant="outline"
            size="sm"
            onClick={() => setShowConfigModal(!showConfigModal)}
          >
            <SlidersHorizontal className="w-3.5 h-3.5" />
            Customize
          </Button>
          <Button variant="outline" size="sm" onClick={onRefresh}>
            <RefreshCw className="w-3.5 h-3.5" />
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
            <Search className="w-3.5 h-3.5" />
            Quick Search
          </Button>
        </div>
      </div>

      {/* Widget Customization Panel */}
      {showConfigModal && (
        <Card className="p-5 space-y-4 border-[var(--color-accent)]/35">
          <div className="flex items-center justify-between pb-3 border-b border-[var(--color-rule-subtle)]">
            <div className="flex items-center gap-2">
              <SlidersHorizontal className="w-4 h-4 text-[var(--color-accent)]" />
              <h2 className="text-xs font-semibold text-[var(--color-ink)]">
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
          <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-3">
            {widgets.map((w, idx) => (
              <div
                key={w.id}
                className="flex items-center justify-between p-3 bg-[var(--color-paper-2)]/70 border border-[var(--color-rule-subtle)] rounded-xl text-xs"
              >
                <div className="flex items-center gap-2 truncate">
                  <span className="font-mono text-[10px] text-[var(--color-muted)]">{idx + 1}.</span>
                  <span className="text-[var(--color-ink)] font-medium truncate">{w.title}</span>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => moveWidget(idx, "up")}
                    disabled={idx === 0}
                    className="p-1 rounded-lg text-[var(--color-ink-2)] hover:text-[var(--color-ink)] disabled:opacity-30 cursor-pointer"
                    title="Move Up"
                  >
                    <ArrowUp className="w-3 h-3" />
                  </button>
                  <button
                    type="button"
                    onClick={() => moveWidget(idx, "down")}
                    disabled={idx === widgets.length - 1}
                    className="p-1 rounded-lg text-[var(--color-ink-2)] hover:text-[var(--color-ink)] disabled:opacity-30 cursor-pointer"
                    title="Move Down"
                  >
                    <ArrowDown className="w-3 h-3" />
                  </button>
                  <button
                    type="button"
                    onClick={() => toggleWidgetVisibility(w.id)}
                    className="p-1 rounded-lg text-[var(--color-ink-2)] hover:text-[var(--color-ink)] cursor-pointer"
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

      {/* Dynamic Configurable Spatial Widgets */}
      <div className="space-y-7">
        {widgets.map((widget) => {
          if (!widget.visible) return null;

          switch (widget.id) {
            case "system_metrics":
              return (
                <div
                  key={widget.id}
                  className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4"
                >
                  <Card className="p-4 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <span className="text-xs font-medium text-[var(--color-muted)] block">Storage</span>
                      <div className="text-base font-semibold font-mono tabular-nums text-[var(--color-ink)] mt-0.5 truncate">
                        {dbStatus ? `${dbStatus.session_count} Sessions` : "Connecting..."}
                      </div>
                      <p className="text-[11px] text-[var(--color-muted)] mt-0.5 truncate">
                        Saved locally on device
                      </p>
                    </div>
                    <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] text-[var(--color-accent)] flex items-center justify-center shrink-0">
                      <Database className="w-4 h-4" />
                    </div>
                  </Card>

                  <Card className="p-4 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <span className="text-xs font-medium text-[var(--color-muted)] block">Privacy</span>
                      <div className="text-base font-semibold text-[var(--color-ink)] mt-0.5 truncate">
                        Local First
                      </div>
                      <p className="text-[11px] text-[var(--color-muted)] mt-0.5 truncate">
                        Keys in OS keyring
                      </p>
                    </div>
                    <div className="w-9 h-9 rounded-xl bg-[var(--color-ok-soft)] text-[var(--color-ok)] flex items-center justify-center shrink-0">
                      <ShieldCheck className="w-4 h-4" />
                    </div>
                  </Card>

                  <Card className="p-4 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <span className="text-xs font-medium text-[var(--color-muted)] block">System</span>
                      <div className="text-base font-semibold text-[var(--color-ink)] mt-0.5 truncate">
                        Arch Linux
                      </div>
                      <p className="text-[11px] text-[var(--color-muted)] mt-0.5 truncate">
                        {appInfo?.environment ?? "KDE Plasma"}
                      </p>
                    </div>
                    <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] text-[var(--color-accent)] flex items-center justify-center shrink-0">
                      <Monitor className="w-4 h-4" />
                    </div>
                  </Card>

                  <Card className="p-4 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <span className="text-xs font-medium text-[var(--color-muted)] block">Sync</span>
                      <div className="text-base font-semibold text-[var(--color-ok)] mt-0.5 truncate">
                        Ready
                      </div>
                      <p className="text-[11px] text-[var(--color-muted)] mt-0.5 truncate">
                        Telegram & cloud bridge
                      </p>
                    </div>
                    <div className="w-9 h-9 rounded-xl bg-[var(--color-ok-soft)] text-[var(--color-ok)] flex items-center justify-center shrink-0">
                      <CloudCheck className="w-4 h-4" />
                    </div>
                  </Card>
                </div>
              );

            case "continue_tracking":
              return (
                <div key={widget.id} className="space-y-3">
                  <h3 className="text-sm font-semibold text-[var(--color-ink)] tracking-tight">
                    Continue
                  </h3>
                  <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
                    {[
                      {
                        to: "/movies",
                        title: "Movies & Series",
                        status: "Watching",
                        icon: Film,
                        tone: "bg-[var(--color-accent-soft)] text-[var(--color-accent)]",
                      },
                      {
                        to: "/books",
                        title: "Books",
                        status: "Reading",
                        icon: BookOpen,
                        tone: "bg-[var(--color-info-soft)] text-[var(--color-info)]",
                      },
                      {
                        to: "/games",
                        title: "Games",
                        status: "Playing",
                        icon: Gamepad2,
                        tone: "bg-[var(--color-warn-soft)] text-[var(--color-warn)]",
                      },
                    ].map((item) => {
                      const Icon = item.icon;
                      return (
                        <button
                          key={item.to}
                          type="button"
                          onClick={() => navigate(item.to)}
                          className="group text-left p-4 rounded-2xl spatial-card hover:-translate-y-0.5 flex items-center justify-between gap-3 cursor-pointer"
                        >
                          <div className="flex items-center gap-3.5 min-w-0">
                            <div className={`w-10 h-10 rounded-xl flex items-center justify-center shrink-0 ${item.tone}`}>
                              <Icon className="w-4 h-4" />
                            </div>
                            <div className="min-w-0">
                              <div className="text-sm font-semibold text-[var(--color-ink)] truncate">
                                {item.title}
                              </div>
                              <div className="text-xs text-[var(--color-muted)] truncate mt-0.5">
                                {item.status}
                              </div>
                            </div>
                          </div>
                          <ArrowRight className="w-4 h-4 text-[var(--color-muted)] group-hover:text-[var(--color-accent)] group-hover:translate-x-0.5 transition-all shrink-0" />
                        </button>
                      );
                    })}
                  </div>
                </div>
              );

            case "library_shelves":
              return (
                <div key={widget.id} className="space-y-3">
                  <h3 className="text-sm font-semibold text-[var(--color-ink)] tracking-tight">
                    Your Library
                  </h3>

                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                    {[
                      {
                        to: "/games",
                        title: "Games",
                        desc: "Backlog, active playthroughs, hours played, and ratings.",
                        icon: Gamepad2,
                      },
                      {
                        to: "/movies",
                        title: "Movies & Series",
                        desc: "Watchlist, seasons, episode progress, and Top 10 lists.",
                        icon: Film,
                      },
                      {
                        to: "/books",
                        title: "Books",
                        desc: "Reading list, page progress, highlights, and notes.",
                        icon: BookOpen,
                      },
                      {
                        to: "/websites",
                        title: "Websites",
                        desc: "Curated bookmarks, categories, tools, and references.",
                        icon: Globe,
                      },
                    ].map((shelf) => {
                      const Icon = shelf.icon;
                      return (
                        <button
                          key={shelf.to}
                          type="button"
                          onClick={() => navigate(shelf.to)}
                          className="group text-left p-5 rounded-2xl spatial-card hover:-translate-y-0.5 space-y-3.5 cursor-pointer flex flex-col justify-between"
                        >
                          <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] text-[var(--color-accent)] flex items-center justify-center">
                            <Icon className="w-4 h-4" />
                          </div>
                          <div className="space-y-1.5">
                            <div className="text-sm font-semibold text-[var(--color-ink)] group-hover:text-[var(--color-accent)] transition-colors">
                              {shelf.title}
                            </div>
                            <p className="text-xs text-[var(--color-ink-2)] leading-relaxed">
                              {shelf.desc}
                            </p>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>
              );

            case "event_journal":
              return (
                <div key={widget.id} className="grid grid-cols-1 lg:grid-cols-3 gap-5">
                  <div className="lg:col-span-2 space-y-3">
                    <h3 className="text-sm font-semibold text-[var(--color-ink)] tracking-tight">
                      Workspace
                    </h3>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      <Card
                        role="button"
                        tabIndex={0}
                        onClick={() => navigate("/projects")}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            navigate("/projects");
                          }
                        }}
                        className="group p-5 hover:-translate-y-0.5 cursor-pointer flex flex-col justify-between min-h-[210px]"
                      >
                        <div className="space-y-3.5">
                          <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] text-[var(--color-accent)] flex items-center justify-center">
                            <FolderGit2 className="w-4 h-4" />
                          </div>
                          <div>
                            <h4 className="text-sm font-semibold text-[var(--color-ink)]">Projects</h4>
                            <p className="text-xs text-[var(--color-ink-2)] mt-1 leading-relaxed">
                              Local repositories, architecture specs, tasks, and tech stacks.
                            </p>
                          </div>
                        </div>
                        <span className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--color-accent)] pt-4">
                          Open Projects
                          <ArrowRight className="w-3.5 h-3.5 group-hover:translate-x-0.5 transition-transform" />
                        </span>
                      </Card>

                      <Card
                        role="button"
                        tabIndex={0}
                        onClick={() => navigate("/projects")}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            navigate("/projects");
                          }
                        }}
                        className="group p-5 hover:-translate-y-0.5 cursor-pointer flex flex-col justify-between min-h-[210px]"
                      >
                        <div className="space-y-3.5">
                          <div className="w-9 h-9 rounded-xl bg-[var(--color-warn-soft)] text-[var(--color-warn)] flex items-center justify-center">
                            <Lightbulb className="w-4 h-4" />
                          </div>
                          <div>
                            <h4 className="text-sm font-semibold text-[var(--color-ink)]">Ideas</h4>
                            <p className="text-xs text-[var(--color-ink-2)] mt-1 leading-relaxed">
                              Capture new concepts and compare overlap against existing projects.
                            </p>
                          </div>
                        </div>
                        <span className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--color-accent)] pt-4">
                          Explore Ideas
                          <ArrowRight className="w-3.5 h-3.5 group-hover:translate-x-0.5 transition-transform" />
                        </span>
                      </Card>
                    </div>
                  </div>

                  {/* Right Col: Quick Notes */}
                  <div className="space-y-3">
                    <h3 className="text-sm font-semibold text-[var(--color-ink)] tracking-tight">
                      Quick Notes
                    </h3>

                    <Card className="p-5 space-y-4">
                      <form onSubmit={handleAddEvent} className="space-y-3">
                        <textarea
                          rows={2}
                          value={testNote}
                          onChange={(e) => setTestNote(e.target.value)}
                          placeholder="Capture a quick thought..."
                          disabled={!isTauriEnv || isSubmitting}
                          className="w-full resize-none bg-[var(--color-paper-2)]/75 border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] focus:bg-[var(--color-surface-solid)] outline-none text-xs rounded-xl px-3.5 py-2.5 text-[var(--color-ink)] placeholder-[var(--color-muted)] transition-all"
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

                      <div className="pt-3 border-t border-[var(--color-rule-subtle)]">
                        <span className="text-[11px] font-medium text-[var(--color-muted)] block mb-2.5">
                          Recent Notes ({events.length})
                        </span>
                        <div className="space-y-2 max-h-44 overflow-y-auto pr-1">
                          {events.length === 0 ? (
                            <p className="text-xs text-[var(--color-muted)] py-2">No notes yet.</p>
                          ) : (
                            events.slice(0, 5).map((evt) => (
                              <div
                                key={evt.id}
                                className="bg-[var(--color-paper-2)]/70 border border-[var(--color-rule-subtle)] p-3 rounded-xl text-xs flex items-start justify-between gap-2"
                              >
                                <span className="text-[var(--color-ink)] leading-snug">{evt.payload}</span>
                                <span className="font-mono text-[10px] text-[var(--color-muted)] shrink-0 tabular-nums">
                                  {new Date(evt.created_at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
                                </span>
                              </div>
                            ))
                          )}
                        </div>
                      </div>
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
