import { useState, useEffect, useCallback } from "react";
import { HashRouter, Routes, Route, Navigate } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { AppShell } from "./components/layout/AppShell";
import { Dashboard } from "./pages/Dashboard";
import { ModuleShell } from "./pages/ModuleShell";
import { SettingsPage } from "./pages/SettingsPage";
import {
  Gamepad2,
  Film,
  Tv,
  Sparkles,
  BookOpen,
  Globe,
  FolderGit2,
  Bot,
  Inbox,
} from "lucide-react";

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
            element={
              <ModuleShell
                title="Games Catalog & Tracking"
                description="Manage personal game library, play status, ratings, custom notes, Steam achievements and trophies."
                phaseScheduled="Scheduled for Phase 4"
                icon={Gamepad2}
                features={[
                  "Library cataloguing, play status (Backlog, Playing, Completed, Abandoned)",
                  "Custom tags, collections, personal rating (1-10) and notes",
                  "Steam achievements tracking via Steam Web API",
                  "PlayStation trophy overview where accessible without scraping",
                ]}
              />
            }
          />
          <Route
            path="/movies"
            element={
              <ModuleShell
                title="Movies & Film Watchlists"
                description="Track movies, watchlist status, ratings, director/cast details, and local artwork caching."
                phaseScheduled="Scheduled for Phase 4"
                icon={Film}
                features={[
                  "Watch status tracking (Want to Watch, Watched, Dropped)",
                  "Metadata enrichment via TMDB with offline artwork cache",
                  "Personal ratings, review notes, and custom collections",
                  "Fast client-side full-text search across titles and tags",
                ]}
              />
            }
          />
          <Route
            path="/series"
            element={
              <ModuleShell
                title="TV Series & Episode Progress"
                description="Track television series, season progress, air dates, and next-episode indicators."
                phaseScheduled="Scheduled for Phase 4"
                icon={Tv}
                features={[
                  "Episode-level progress tracking and season completion status",
                  "Air date schedules and upcoming episode alerts",
                  "TMDB metadata integration with manual correction fallback",
                  "Tombstone-safe deletion sync with cloud",
                ]}
              />
            }
          />
          <Route
            path="/anime"
            element={
              <ModuleShell
                title="Anime Catalog & Seasons"
                description="Catalog Japanese animation, seasonal releases, episode progress, and AniList integration."
                phaseScheduled="Scheduled for Phase 4"
                icon={Sparkles}
                features={[
                  "Episode and season watch progress with rewatch counters",
                  "AniList GraphQL metadata adapter with rate-limit handling",
                  "Alternative titles support (Romaji, English, Native)",
                  "Offline artwork caching and manual metadata override",
                ]}
              />
            }
          />
          <Route
            path="/books"
            element={
              <ModuleShell
                title="Books & Reading Lists"
                description="Manage reading lists, current page progress, book formats, highlights, and ratings."
                phaseScheduled="Scheduled for Phase 4"
                icon={BookOpen}
                features={[
                  "Reading status (To Read, Currently Reading, Finished, DNF)",
                  "Page number / percentage progress tracking",
                  "Open Library / Google Books metadata lookup",
                  "Personal notes, quotations, and collection organization",
                ]}
              />
            }
          />
          <Route
            path="/websites"
            element={
              <ModuleShell
                title="Websites & Bookmarks"
                description="Save URLs, article metadata, categories, tags, and open links in the system default browser."
                phaseScheduled="Target: Phase 3 Vertical Slice"
                icon={Globe}
                features={[
                  "First complete vertical slice: CRUD, SQLite tables, and unit tests",
                  "Safe system browser launch via narrow Tauri command",
                  "URL metadata extraction with manual fallback",
                  "Categorization, tags, and quick search",
                ]}
              />
            }
          />
          <Route
            path="/projects"
            element={
              <ModuleShell
                title="Projects & Ideas Intelligence"
                description="Track active and future projects, milestones, tasks, and conversational idea refinement."
                phaseScheduled="Scheduled for Phase 5"
                icon={FolderGit2}
                features={[
                  "Current, completed, and future projects with milestones and tasks",
                  "Quick idea intake and structured conversational refinement",
                  "Read-only repository scanning for local and GitHub projects",
                  "AI overlap analysis: reuse, extend, merge, or standalone recommendations",
                ]}
              />
            }
          />
          <Route
            path="/ai"
            element={
              <ModuleShell
                title="AI Assistant Workspace"
                description="Hybrid assistant utilizing local Ollama and zero-cost cloud LLMs with strict privacy gates."
                phaseScheduled="Scheduled for Phase 8"
                icon={Bot}
                features={[
                  "Intelligent routing between local Ollama and approved free cloud models",
                  "Strict ₹0/month budget enforcement with queue-on-quota behaviour",
                  "Privacy gate: explicit interactive consent required for private data",
                  "Human-in-the-loop: AI produces structured proposals requiring confirmation",
                ]}
              />
            }
          />
          <Route
            path="/inbox"
            element={
              <ModuleShell
                title="Inbox & Remote Capture Review"
                description="Review and approve captures arriving from the durable Telegram webhook while offline."
                phaseScheduled="Scheduled for Phase 7"
                icon={Inbox}
                features={[
                  "Durable cloud inbox surviving desktop shutdown periods",
                  "Strict numeric Telegram user ID allowlist verification",
                  "Review before library insertion: approve, edit, or reject",
                  "Two-way synchronization with conflict preservation",
                ]}
              />
            }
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
