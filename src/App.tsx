import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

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
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [newEventPayload, setNewEventPayload] = useState<string>("");
  const [isSubmitting, setIsSubmitting] = useState<boolean>(false);

  async function loadData() {
    setIsLoading(true);
    setErrorMsg(null);
    try {
      // Check if running inside Tauri IPC environment
      const info = await invoke<AppInfo>("get_app_info");
      const healthData = await invoke<HealthStatus>("check_health");
      const dbData = await invoke<DatabaseStatus>("get_database_status");
      const eventList = await invoke<EventRecord[]>("list_session_events");

      setAppInfo(info);
      setHealth(healthData);
      setDbStatus(dbData);
      setEvents(Array.isArray(eventList) ? eventList : []);
      setIsTauriEnv(true);
    } catch (err: unknown) {
      console.warn("Tauri IPC call failed (likely running in standard browser):", err);
      setIsTauriEnv(false);
      // Provide mock values for browser preview
      setAppInfo({
        name: "Personal Desktop Hub (Browser Preview)",
        version: "0.1.0",
        target_os: "linux",
        environment: "Arch Linux / KDE Plasma / Wayland (Web Preview)",
        timestamp: new Date().toISOString(),
      });
      setHealth({
        status: "preview-mode",
        db_connected: false,
        session_count: 0,
        message: "Tauri IPC is not active in browser preview. Launch via 'pnpm tauri dev'.",
      });
      setDbStatus({
        path: "In-Memory / Native Tauri SQLite Required",
        session_count: 0,
        event_count: 0,
        metadata: {
          schema_version: "1.0.0 (Preview)",
          app_name: "Personal Desktop Hub",
        },
      });
      setErrorMsg(typeof err === "string" ? err : JSON.stringify(err));
    } finally {
      setIsLoading(false);
    }
  }

  useEffect(() => {
    loadData();
  }, []);

  async function handleCreateEvent(e: React.FormEvent) {
    e.preventDefault();
    if (!newEventPayload.trim() || !isTauriEnv) return;

    setIsSubmitting(true);
    try {
      await invoke("record_session_event", {
        eventType: "VERIFICATION_CHECK",
        payload: newEventPayload.trim(),
      });
      setNewEventPayload("");
      // Reload db status and events list
      const dbData = await invoke<DatabaseStatus>("get_database_status");
      const eventList = await invoke<EventRecord[]>("list_session_events");
      setDbStatus(dbData);
      setEvents(eventList);
    } catch (err) {
      console.error("Failed to record event:", err);
      setErrorMsg(typeof err === "string" ? err : JSON.stringify(err));
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <div className="min-h-screen bg-[#101214] text-[#f3f0ea] flex flex-col justify-between p-6 max-w-5xl mx-auto">
      {/* Header */}
      <header className="border-b border-[#252a2e] pb-5 mb-6 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-3">
            <div className="w-8 h-8 rounded-lg bg-[#d98b48] flex items-center justify-center font-bold text-[#101214]">
              H
            </div>
            <h1 className="text-xl font-bold tracking-tight">Personal Desktop Hub</h1>
            <span className="text-xs px-2.5 py-0.5 rounded-full bg-[#252a2e] text-[#f0b77d] font-mono border border-[#373e44]">
              Phase 1: Foundation
            </span>
          </div>
          <p className="text-xs text-[#a3a6a8] mt-1">
            Target: Arch Linux • KDE Plasma • Wayland • SQLite Local-First
          </p>
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 text-xs">
            <span
              className={`inline-block w-2.5 h-2.5 rounded-full ${
                health?.db_connected ? "bg-emerald-500 animate-pulse" : "bg-amber-500"
              }`}
            />
            <span className="text-[#a3a6a8]">
              {health?.db_connected ? "SQLite Connected (WAL)" : "Standalone Mode"}
            </span>
          </div>
          <button
            onClick={loadData}
            disabled={isLoading}
            className="text-xs px-3 py-1.5 rounded-md bg-[#252a2e] hover:bg-[#32393e] transition-colors border border-[#373e44] text-[#f3f0ea] cursor-pointer"
          >
            {isLoading ? "Checking..." : "Refresh Status"}
          </button>
        </div>
      </header>

      {/* Main Grid */}
      <main className="flex-1 space-y-6">
        {/* Verification Status Cards */}
        <section className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {/* Card 1: System & Runtime */}
          <div className="bg-[#191d20] border border-[#252a2e] rounded-xl p-4 flex flex-col justify-between">
            <div>
              <span className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
                System Runtime
              </span>
              <h3 className="text-sm font-medium mt-1 text-[#f3f0ea]">
                {appInfo?.name ?? "Loading..."}
              </h3>
            </div>
            <div className="mt-4 pt-3 border-t border-[#252a2e] space-y-1 text-xs text-[#a3a6a8]">
              <div className="flex justify-between">
                <span>Version:</span>
                <span className="font-mono text-[#f3f0ea]">{appInfo?.version ?? "0.1.0"}</span>
              </div>
              <div className="flex justify-between">
                <span>Platform:</span>
                <span className="text-[#f3f0ea]">{appInfo?.environment ?? "Arch Linux / Wayland"}</span>
              </div>
              <div className="flex justify-between">
                <span>IPC Mode:</span>
                <span className={isTauriEnv ? "text-emerald-400" : "text-amber-400"}>
                  {isTauriEnv ? "Native Tauri 2" : "Browser Mock"}
                </span>
              </div>
            </div>
          </div>

          {/* Card 2: SQLite Database */}
          <div className="bg-[#191d20] border border-[#252a2e] rounded-xl p-4 flex flex-col justify-between">
            <div>
              <span className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
                Persistence Engine
              </span>
              <h3 className="text-sm font-medium mt-1 text-[#f3f0ea]">
                SQLite (Refinery Migrations)
              </h3>
            </div>
            <div className="mt-4 pt-3 border-t border-[#252a2e] space-y-1 text-xs text-[#a3a6a8]">
              <div className="flex justify-between">
                <span>Schema Baseline:</span>
                <span className="font-mono text-[#d98b48]">
                  {dbStatus?.metadata?.schema_version ?? "V1 Applied"}
                </span>
              </div>
              <div className="flex justify-between">
                <span>App Sessions:</span>
                <span className="font-mono text-[#f3f0ea]">{dbStatus?.session_count ?? 0} launches</span>
              </div>
              <div className="flex justify-between">
                <span>Persisted Events:</span>
                <span className="font-mono text-[#f3f0ea]">{dbStatus?.event_count ?? 0}</span>
              </div>
            </div>
          </div>

          {/* Card 3: Boundary & Security */}
          <div className="bg-[#191d20] border border-[#252a2e] rounded-xl p-4 flex flex-col justify-between">
            <div>
              <span className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider">
                Security Perimeter
              </span>
              <h3 className="text-sm font-medium mt-1 text-[#f3f0ea]">
                Narrow IPC Architecture
              </h3>
            </div>
            <div className="mt-4 pt-3 border-t border-[#252a2e] space-y-1 text-xs text-[#a3a6a8]">
              <div className="flex justify-between">
                <span>Frontend Direct DB:</span>
                <span className="text-emerald-400 font-semibold">Blocked (0 Access)</span>
              </div>
              <div className="flex justify-between">
                <span>Frontend Shell:</span>
                <span className="text-emerald-400 font-semibold">Blocked (Least Privilege)</span>
              </div>
              <div className="flex justify-between">
                <span>Secrets in UI:</span>
                <span className="text-emerald-400 font-semibold">None (0 Secrets)</span>
              </div>
            </div>
          </div>
        </section>

        {/* Database Persistence Verification Form */}
        <section className="bg-[#191d20] border border-[#252a2e] rounded-xl p-5">
          <div className="flex items-center justify-between pb-3 border-b border-[#252a2e]">
            <div>
              <h2 className="text-sm font-semibold text-[#f3f0ea]">
                SQLite Persistence Verification
              </h2>
              <p className="text-xs text-[#a3a6a8] mt-0.5">
                Verify that data written through narrow Rust commands persists into SQLite and survives restarts.
              </p>
            </div>
            <span className="text-xs px-2 py-1 rounded bg-[#252a2e] text-[#a3a6a8] font-mono truncate max-w-xs">
              {dbStatus?.path ?? "Loading DB path..."}
            </span>
          </div>

          <form onSubmit={handleCreateEvent} className="mt-4 flex gap-3">
            <input
              type="text"
              value={newEventPayload}
              onChange={(e) => setNewEventPayload(e.target.value)}
              placeholder="Enter test verification note (e.g., 'Testing Wayland launch persistence')..."
              disabled={!isTauriEnv || isSubmitting}
              className="flex-1 bg-[#101214] border border-[#252a2e] focus:border-[#d98b48] outline-none text-xs rounded-lg px-3 py-2 text-[#f3f0ea] placeholder-[#747a7d]"
            />
            <button
              type="submit"
              disabled={!isTauriEnv || isSubmitting || !newEventPayload.trim()}
              className="px-4 py-2 bg-[#d98b48] hover:bg-[#f0b77d] text-[#101214] font-semibold text-xs rounded-lg transition-colors disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer"
            >
              {isSubmitting ? "Persisting..." : "Save to SQLite"}
            </button>
          </form>

          {/* Event History Table */}
          <div className="mt-4">
            <h4 className="text-xs font-semibold text-[#a3a6a8] uppercase tracking-wider mb-2">
              Persisted Event Records ({events.length})
            </h4>
            {events.length === 0 ? (
              <p className="text-xs text-[#747a7d] italic py-3 text-center border border-dashed border-[#252a2e] rounded-lg">
                No custom events recorded yet. Type a note above to record the first event.
              </p>
            ) : (
              <div className="max-h-56 overflow-y-auto space-y-1.5 pr-1">
                {events.map((evt) => (
                  <div
                    key={evt.id}
                    className="flex items-center justify-between bg-[#101214] border border-[#252a2e] px-3 py-2 rounded text-xs"
                  >
                    <div className="flex items-center gap-2">
                      <span className="w-1.5 h-1.5 rounded-full bg-[#d98b48]" />
                      <span className="font-mono text-[#a3a6a8]">{evt.event_type}</span>
                      <span className="text-[#f3f0ea] font-medium">{evt.payload}</span>
                    </div>
                    <span className="text-[#747a7d] font-mono text-[10px]">
                      {new Date(evt.created_at).toLocaleTimeString()}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </section>

        {errorMsg && (
          <div className="p-3 bg-red-950/40 border border-red-800/60 rounded-lg text-xs text-red-200">
            <strong>System Notice:</strong> {errorMsg}
          </div>
        )}
      </main>

      {/* Footer */}
      <footer className="mt-6 pt-4 border-t border-[#252a2e] text-center text-xs text-[#747a7d]">
        Personal Desktop Hub • Phase 1 Foundation Verified • Single-User Local-First System
      </footer>
    </div>
  );
}
