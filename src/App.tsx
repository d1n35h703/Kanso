import { useState, useEffect, useCallback, useRef, lazy, Suspense } from "react";
import { HashRouter, Routes, Route, Navigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { useUiStore } from "./store/uiStore";
import type { AutoSortSummary, OpenRouterConfig, SyncSummary } from "./types/inbox";
import { AppShell } from "./components/layout/AppShell";
import { Dashboard } from "./pages/Dashboard";

// Lazy-load non-default routes to split the initial JS bundle
const WebsitesPage = lazy(() => import("./pages/WebsitesPage").then((m) => ({ default: m.WebsitesPage })));
const SettingsPage = lazy(() => import("./pages/SettingsPage").then((m) => ({ default: m.SettingsPage })));
const GamesPage = lazy(() => import("./pages/GamesPage").then((m) => ({ default: m.GamesPage })));
const MoviesPage = lazy(() => import("./pages/MoviesPage").then((m) => ({ default: m.MoviesPage })));
const SeriesPage = lazy(() => import("./pages/SeriesPage").then((m) => ({ default: m.SeriesPage })));
const AnimePage = lazy(() => import("./pages/AnimePage").then((m) => ({ default: m.AnimePage })));
const BooksPage = lazy(() => import("./pages/BooksPage").then((m) => ({ default: m.BooksPage })));
const ProjectsPage = lazy(() => import("./pages/ProjectsPage").then((m) => ({ default: m.ProjectsPage })));
const InboxPage = lazy(() => import("./pages/InboxPage").then((m) => ({ default: m.InboxPage })));
const AiPage = lazy(() => import("./pages/AiPage").then((m) => ({ default: m.AiPage })));

interface AppInfo {
  name: string;
  version: string;
  target_os: string;
  environment: string;
  timestamp: string;
}

interface HealthStatus {
  status: string;
  db_connected: boolean;
  session_count: number;
  message: string;
}

interface DatabaseStatus {
  path: string;
  session_count: number;
  event_count: number;
  metadata: Record<string, string>;
}

interface EventRecord {
  id: string;
  event_type: string;
  payload: string | null;
  created_at: string;
}

export default function App() {
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [health, setHealth] = useState<HealthStatus | null>(null);
  const [dbStatus, setDbStatus] = useState<DatabaseStatus | null>(null);
  const [events, setEvents] = useState<EventRecord[]>([]);
  const [isTauriEnv, setIsTauriEnv] = useState<boolean>(true);
  const autoSyncEnabled = useUiStore((s) => s.autoSyncEnabled);
  const setSyncState = useUiStore((s) => s.setSyncState);
  const syncInFlightRef = useRef<boolean>(false);
  const lastSyncMsRef = useRef<number>(0);

  const loadBackendData = useCallback(async () => {
    try {
      const [info, healthData, dbData, eventList] = await Promise.all([
        invoke<AppInfo>("get_app_info"),
        invoke<HealthStatus>("check_health"),
        invoke<DatabaseStatus>("get_database_status"),
        invoke<EventRecord[]>("list_session_events"),
      ]);

      setAppInfo(info);
      setHealth(healthData);
      setDbStatus(dbData);
      setEvents(Array.isArray(eventList) ? eventList : []);
      setIsTauriEnv(true);
    } catch (err) {
      console.warn("Tauri IPC call failed (running in browser preview):", err);
      setIsTauriEnv(false);
      setAppInfo({
        name: "Personal Desktop Hub",
        version: "0.2.0",
        target_os: "linux",
        environment: "Arch Linux / KDE Plasma / Wayland (Preview)",
        timestamp: new Date().toISOString(),
      });
      setHealth({
        status: "preview",
        db_connected: false,
        session_count: 0,
        message: "Browser preview active. Full IPC active in Tauri dev.",
      });
      setDbStatus({
        path: "~/.local/data/com.personaldesktophub.app/personal-desktop-hub.db",
        session_count: 0,
        event_count: 0,
        metadata: {
          schema_version: "1.0.0",
          app_name: "Personal Desktop Hub",
        },
      });
    }
  }, []);

  useEffect(() => {
    loadBackendData();
  }, [loadBackendData]);

  // Background Auto-Sync: runs on startup, every 30s while visible, and on window focus
  useEffect(() => {
    if (!isTauriEnv || !autoSyncEnabled) return;

    const runAutoSync = async (minIntervalMs = 0) => {
      if (syncInFlightRef.current) return;
      if (typeof document !== "undefined" && document.visibilityState === "hidden") return;
      const now = Date.now();
      if (minIntervalMs > 0 && now - lastSyncMsRef.current < minIntervalMs) return;

      syncInFlightRef.current = true;
      setSyncState(true);
      try {
        const summary = await invoke<SyncSummary>("sync_now");
        lastSyncMsRef.current = Date.now();
        if (!summary || typeof summary !== "object") return;

        let sortSummary: AutoSortSummary | null = null;
        if (summary.status === "success" && summary.inserted_count > 0) {
          const orConfig = await invoke<OpenRouterConfig>("get_openrouter_config_cmd").catch(() => null);
          if (orConfig && orConfig.has_api_key && orConfig.auto_sort_on_sync) {
            sortSummary = await invoke<AutoSortSummary>("auto_sort_inbox").catch(() => null);
          }
        }

        const syncedAt = new Date().toISOString();
        void syncedAt;
        setSyncState(false);

        if (summary.status === "success" && summary.inserted_count > 0) {
          window.dispatchEvent(
            new CustomEvent("hub:inbox-synced", {
              detail: {
                insertedCount: summary.inserted_count,
                autoSavedCount: sortSummary?.auto_saved_count ?? 0,
                needsReviewCount: sortSummary?.needs_review_count ?? summary.inserted_count,
              },
            })
          );
        }
      } catch {
        // Offline or unconfigured bridge: fail silently in background
      } finally {
        syncInFlightRef.current = false;
        setSyncState(false);
      }
    };

    const startupTimer = window.setTimeout(() => {
      runAutoSync(0);
    }, 1500);

    const intervalId = window.setInterval(() => {
      runAutoSync(25_000);
    }, 30_000);

    const handleFocus = () => {
      runAutoSync(10_000);
    };

    window.addEventListener("focus", handleFocus);
    return () => {
      window.clearTimeout(startupTimer);
      window.clearInterval(intervalId);
      window.removeEventListener("focus", handleFocus);
    };
  }, [isTauriEnv, autoSyncEnabled, setSyncState]);

  return (
    <HashRouter>
      <AppShell
        dbConnected={health?.db_connected ?? false}
        sessionCount={dbStatus?.session_count ?? 0}
        onRefresh={loadBackendData}
      >
        <Suspense
          fallback={
            <div className="py-16 flex items-center justify-center text-xs text-[var(--color-muted)] font-mono">
              Loading...
            </div>
          }
        >
        <Routes>
          <Route
            path="/"
            element={
              <Dashboard
                appInfo={appInfo}
                dbStatus={dbStatus}
                events={events}
                onRefresh={loadBackendData}
                isTauriEnv={isTauriEnv}
              />
            }
          />
          <Route
            path="/games"
            element={<GamesPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/movies"
            element={<MoviesPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/series"
            element={<SeriesPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/anime"
            element={<AnimePage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/books"
            element={<BooksPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/websites"
            element={<WebsitesPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/projects"
            element={<ProjectsPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/ai"
            element={<AiPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/inbox"
            element={<InboxPage isTauriEnv={isTauriEnv} />}
          />
          <Route
            path="/settings"
            element={<SettingsPage appInfo={appInfo} dbStatus={dbStatus} />}
          />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
        </Suspense>
      </AppShell>
    </HashRouter>
  );
}
