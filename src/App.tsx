import { useState, useEffect, useCallback } from "react";
import { HashRouter, Routes, Route, Navigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { AppShell } from "./components/layout/AppShell";
import { Dashboard } from "./pages/Dashboard";
import { WebsitesPage } from "./pages/WebsitesPage";
import { SettingsPage } from "./pages/SettingsPage";
import { GamesPage } from "./pages/GamesPage";
import { MoviesPage } from "./pages/MoviesPage";
import { SeriesPage } from "./pages/SeriesPage";
import { AnimePage } from "./pages/AnimePage";
import { BooksPage } from "./pages/BooksPage";
import { ProjectsPage } from "./pages/ProjectsPage";
import { InboxPage } from "./pages/InboxPage";
import { AiPage } from "./pages/AiPage";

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
        version: "0.1.0",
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

  return (
    <HashRouter>
      <AppShell
        dbConnected={health?.db_connected ?? false}
        sessionCount={dbStatus?.session_count ?? 0}
        onRefresh={loadBackendData}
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
      </AppShell>
    </HashRouter>
  );
}
