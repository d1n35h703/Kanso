import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card, CardHeader, CardTitle, CardDescription, CardContent } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { Button } from "../components/ui/Button";
import { HardwareSwitch } from "../components/ui/HardwareSwitch";
import { useUiStore } from "../store/uiStore";
import { OpenRouterConfig } from "../types/inbox";
import {
  Database,
  ShieldCheck,
  Keyboard,
  Cpu,
  HardDriveDownload,
  CheckCircle2,
  AlertCircle,
  Sparkles,
  KeyRound,
  Trash2,
  Film,
  Eye,
  EyeOff,
  Cloud,
  RefreshCw,
  Settings as SettingsIcon,
} from "lucide-react";

const FREE_OPENROUTER_MODELS = [
  { id: "openrouter/free", label: "Auto Free Router (Recommended)" },
  { id: "meta-llama/llama-3.3-70b-instruct:free", label: "Llama 3.3 70B Instruct (:free)" },
  { id: "google/gemma-3-27b-it:free", label: "Gemma 3 27B (:free)" },
  { id: "mistralai/mistral-small-3.1-24b-instruct:free", label: "Mistral Small 3.1 24B (:free)" },
  { id: "qwen/qwen3-next-80b-a3b-instruct:free", label: "Qwen 3 Next 80B (:free)" },
];

interface BackupInfo {
  backup_path: string;
  byte_size: number;
  created_at: string;
  integrity_status: string;
  tables_count: number;
}

interface SettingsPageProps {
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
}

export function SettingsPage({ appInfo, dbStatus }: SettingsPageProps) {
  const theme = useUiStore((s) => s.theme);
  const setTheme = useUiStore((s) => s.setTheme);
  const autoSyncEnabled = useUiStore((s) => s.autoSyncEnabled);
  const setAutoSyncEnabled = useUiStore((s) => s.setAutoSyncEnabled);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [actionMessage, setActionMessage] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  // OpenRouter Free AI Settings
  const [orConfig, setOrConfig] = useState<OpenRouterConfig>({
    has_api_key: false,
    model: "openrouter/free",
    auto_sort_on_sync: true,
  });
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [customModel, setCustomModel] = useState("");
  const [orMessage, setOrMessage] = useState<{ type: "ok" | "err"; text: string } | null>(null);
  const [savingOr, setSavingOr] = useState(false);

  // TMDB API Key Settings (Movies & Series covers)
  const [hasTmdbKey, setHasTmdbKey] = useState(false);
  const [tmdbKeyInput, setTmdbKeyInput] = useState("");
  const [showOrKey, setShowOrKey] = useState(false);
  const [showTmdbKey, setShowTmdbKey] = useState(false);
  const [tmdbMessage, setTmdbMessage] = useState<{ type: "ok" | "err"; text: string } | null>(null);
  const [savingTmdb, setSavingTmdb] = useState(false);

  // Telegram & Cloud Sync Bridge Settings
  const [syncBridgeConfigured, setSyncBridgeConfigured] = useState(false);
  const [syncBridgeHasToken, setSyncBridgeHasToken] = useState(false);
  const [syncBridgeUrlInput, setSyncBridgeUrlInput] = useState("");
  const [syncBearerInput, setSyncBearerInput] = useState("");
  const [showSyncBearer, setShowSyncBearer] = useState(false);
  const [savingSyncBridge, setSavingSyncBridge] = useState(false);
  const [syncBridgeMessage, setSyncBridgeMessage] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  useEffect(() => {
    invoke<OpenRouterConfig>("get_openrouter_config_cmd")
      .then((cfg) => {
        if (cfg && typeof cfg === "object") {
          const model = typeof cfg.model === "string" && cfg.model.trim() ? cfg.model : "openrouter/free";
          setOrConfig({
            has_api_key: Boolean(cfg.has_api_key),
            model,
            auto_sort_on_sync: typeof cfg.auto_sort_on_sync === "boolean" ? cfg.auto_sort_on_sync : true,
          });
          if (!FREE_OPENROUTER_MODELS.some((m) => m.id === model)) {
            setCustomModel(model);
          }
        }
      })
      .catch(() => {
        // Ignore in browser preview mode
      });

    invoke<{ has_tmdb: boolean }>("get_credential_status")
      .then((status) => {
        if (status && typeof status === "object") {
          setHasTmdbKey(Boolean(status.has_tmdb));
        }
      })
      .catch(() => {
        // Ignore in browser preview mode
      });

    invoke<{ bridge_url: string | null; has_bearer_token: boolean; is_configured: boolean }>(
      "get_sync_bridge_config_cmd"
    )
      .then((cfg) => {
        if (cfg && typeof cfg === "object") {
          setSyncBridgeUrlInput(cfg.bridge_url ?? "");
          setSyncBridgeHasToken(Boolean(cfg.has_bearer_token));
          setSyncBridgeConfigured(Boolean(cfg.is_configured));
        }
      })
      .catch(() => {
        // Ignore in browser preview mode
      });
  }, []);

  async function handleSaveSyncBridge() {
    setSavingSyncBridge(true);
    setSyncBridgeMessage(null);
    try {
      const cfg = await invoke<{ bridge_url: string | null; has_bearer_token: boolean; is_configured: boolean }>(
        "save_sync_bridge_config_cmd",
        {
          bridgeUrl: syncBridgeUrlInput.trim() || null,
          bearerToken: syncBearerInput.trim() || null,
        }
      );
      setSyncBridgeUrlInput(cfg.bridge_url ?? "");
      setSyncBridgeHasToken(Boolean(cfg.has_bearer_token));
      setSyncBridgeConfigured(Boolean(cfg.is_configured));
      setSyncBearerInput("");
      setSyncBridgeMessage({
        type: "ok",
        text: cfg.is_configured
          ? "Sync bridge credentials saved to OS Keyring. Click Sync Now to pull pending Telegram captures."
          : "Saved. Provide both Bridge URL and Bearer Token to enable cloud sync.",
      });
    } catch (err) {
      const msg =
        err && typeof err === "object" && "message" in err && typeof (err as { message?: unknown }).message === "string"
          ? (err as { message: string }).message
          : String(err);
      setSyncBridgeMessage({ type: "err", text: `Failed to save sync bridge config: ${msg}` });
    } finally {
      setSavingSyncBridge(false);
    }
  }

  async function handleSyncBridgeNow() {
    setSavingSyncBridge(true);
    setSyncBridgeMessage(null);
    try {
      const summary = await invoke<{ status: string; inserted_count: number; fetched_count: number }>("sync_now");
      let detailMsg = `Synced ${summary.inserted_count} new capture${summary.inserted_count === 1 ? "" : "s"}.`;
      if (summary.status === "success" && summary.inserted_count > 0 && orConfig.has_api_key && orConfig.auto_sort_on_sync) {
        const sort = await invoke<{ auto_saved_count: number; needs_review_count: number }>("auto_sort_inbox").catch(() => null);
        if (sort) {
          detailMsg = `Synced ${summary.inserted_count} captures — auto-saved ${sort.auto_saved_count}, ${sort.needs_review_count} waiting in Inbox.`;
        }
      }
      window.dispatchEvent(new CustomEvent("hub:inbox-synced", { detail: { insertedCount: summary.inserted_count } }));
      setSyncBridgeMessage({ type: "ok", text: detailMsg });
    } catch (err) {
      const msg =
        err && typeof err === "object" && "message" in err && typeof (err as { message?: unknown }).message === "string"
          ? (err as { message: string }).message
          : String(err);
      setSyncBridgeMessage({ type: "err", text: `Sync failed: ${msg}` });
    } finally {
      setSavingSyncBridge(false);
    }
  }

  async function handleDeleteSyncBridge() {
    setSavingSyncBridge(true);
    setSyncBridgeMessage(null);
    try {
      await invoke("delete_sync_bridge_config_cmd");
      setSyncBridgeUrlInput("");
      setSyncBearerInput("");
      setSyncBridgeHasToken(false);
      setSyncBridgeConfigured(false);
      setSyncBridgeMessage({ type: "ok", text: "Sync bridge credentials removed from OS Keyring." });
    } catch (err) {
      setSyncBridgeMessage({ type: "err", text: `Failed to remove credentials: ${String(err)}` });
    } finally {
      setSavingSyncBridge(false);
    }
  }

  async function handleSaveTmdbKey() {
    const trimmed = tmdbKeyInput.trim();
    if (!trimmed) {
      setTmdbMessage({ type: "err", text: "Please paste your TMDB API key or Read Access Token first." });
      return;
    }
    setSavingTmdb(true);
    setTmdbMessage(null);
    try {
      await invoke("set_provider_credential", {
        key: "tmdb_api_key",
        secret: trimmed,
      });
      setTmdbKeyInput("");
      setHasTmdbKey(true);
      setTmdbMessage({ type: "ok", text: "TMDB API key saved safely in OS Keyring." });
    } catch (err: unknown) {
      setTmdbMessage({ type: "err", text: `Could not save TMDB key: ${String(err)}` });
    } finally {
      setSavingTmdb(false);
    }
  }

  async function handleTestTmdbKey() {
    setSavingTmdb(true);
    setTmdbMessage(null);
    try {
      const results = await invoke<Array<{ title: string; remote_artwork_url: string | null }>>(
        "search_movie_metadata_cmd",
        { query: "Inception" }
      );
      if (results.length > 0) {
        setTmdbMessage({
          type: "ok",
          text: `TMDB connected! Found "${results[0].title}"${results[0].remote_artwork_url ? " with poster art." : "."}`,
        });
      } else {
        setTmdbMessage({ type: "err", text: "TMDB responded, but returned no results." });
      }
    } catch (err: unknown) {
      setTmdbMessage({ type: "err", text: `TMDB test failed: ${String(err)}` });
    } finally {
      setSavingTmdb(false);
    }
  }

  async function handleDeleteTmdbKey() {
    setSavingTmdb(true);
    setTmdbMessage(null);
    try {
      await invoke("delete_provider_credential", { key: "tmdb_api_key" });
      setHasTmdbKey(false);
      setTmdbMessage({ type: "ok", text: "TMDB API key removed from OS Keyring." });
    } catch (err: unknown) {
      setTmdbMessage({ type: "err", text: `Could not remove TMDB key: ${String(err)}` });
    } finally {
      setSavingTmdb(false);
    }
  }

  async function handleSaveOpenRouterKey() {
    const trimmed = apiKeyInput.trim();
    if (!trimmed) {
      setOrMessage({ type: "err", text: "Please paste your OpenRouter API key first." });
      return;
    }
    setSavingOr(true);
    setOrMessage(null);
    try {
      await invoke("set_provider_credential", {
        key: "openrouter_api_key",
        secret: trimmed,
      });
      setApiKeyInput("");
      const updated = await invoke<OpenRouterConfig>("get_openrouter_config_cmd").catch(() => ({
        ...orConfig,
        has_api_key: true,
      }));
      setOrConfig(updated);
      setOrMessage({ type: "ok", text: "OpenRouter API key saved safely in OS Keyring." });
    } catch (err: unknown) {
      setOrMessage({ type: "err", text: `Could not save key: ${String(err)}` });
    } finally {
      setSavingOr(false);
    }
  }

  async function handleDeleteOpenRouterKey() {
    setSavingOr(true);
    setOrMessage(null);
    try {
      await invoke("delete_provider_credential", { key: "openrouter_api_key" });
      setOrConfig((prev) => ({ ...prev, has_api_key: false }));
      setOrMessage({ type: "ok", text: "OpenRouter API key removed from OS Keyring." });
    } catch (err: unknown) {
      setOrMessage({ type: "err", text: `Could not remove key: ${String(err)}` });
    } finally {
      setSavingOr(false);
    }
  }

  async function handleUpdateOpenRouterModel(nextModel: string) {
    setSavingOr(true);
    setOrMessage(null);
    try {
      const updated = await invoke<OpenRouterConfig>("set_openrouter_config_cmd", {
        model: nextModel,
        autoSortOnSync: null,
      });
      setOrConfig(updated);
      setOrMessage({ type: "ok", text: `Model set to ${updated.model} (₹0/month).` });
    } catch (err: unknown) {
      setOrMessage({ type: "err", text: String(err) });
    } finally {
      setSavingOr(false);
    }
  }

  async function handleToggleAutoSort(enabled: boolean) {
    setSavingOr(true);
    setOrMessage(null);
    try {
      const updated = await invoke<OpenRouterConfig>("set_openrouter_config_cmd", {
        model: null,
        autoSortOnSync: enabled,
      });
      setOrConfig(updated);
      setOrMessage({
        type: "ok",
        text: enabled
          ? "Auto-sort will run automatically after Sync."
          : "Auto-sort after Sync turned off (you can still click Auto-Sort manually).",
      });
    } catch (err: unknown) {
      setOrMessage({ type: "err", text: String(err) });
    } finally {
      setSavingOr(false);
    }
  }

  async function handleCreateBackup() {
    setBusyAction("backup");
    setActionMessage(null);
    try {
      const info = await invoke<BackupInfo>("create_database_backup_cmd", {
        destinationPath: null,
        confirmOverwrite: false,
      });
      setActionMessage({
        type: "ok",
        text: `Backup saved (${(info.byte_size / 1024).toFixed(1)} KB, integrity: ${info.integrity_status}) at ${info.backup_path}`,
      });
    } catch (err: unknown) {
      setActionMessage({ type: "err", text: `Backup failed: ${String(err)}` });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleIntegrityCheck() {
    setBusyAction("integrity");
    setActionMessage(null);
    try {
      const status = await invoke<string>("run_database_integrity_check_cmd");
      setActionMessage({
        type: status === "ok" ? "ok" : "err",
        text: `SQLite PRAGMA integrity_check: ${status}`,
      });
    } catch (err: unknown) {
      setActionMessage({ type: "err", text: `Integrity check failed: ${String(err)}` });
    } finally {
      setBusyAction(null);
    }
  }

  async function handleExportJson() {
    setBusyAction("export");
    setActionMessage(null);
    try {
      const data = await invoke<unknown>("export_full_library_json_cmd");
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `personal-desktop-hub-export-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
      setActionMessage({ type: "ok", text: "Full library JSON export generated successfully." });
    } catch (err: unknown) {
      setActionMessage({ type: "err", text: `Export failed: ${String(err)}` });
    } finally {
      setBusyAction(null);
    }
  }

  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      <div className="flex items-center gap-3 pb-3 border-b border-[var(--color-rule-subtle)]">
        <div className="w-10 h-10 rounded-xl bg-[var(--color-accent-soft)] flex items-center justify-center text-[var(--color-accent)] shrink-0">
          <SettingsIcon className="w-4 h-4" />
        </div>
        <div>
          <h1 className="text-xl font-bold text-[var(--color-ink)] tracking-tight">Settings</h1>
          <p className="text-xs text-[var(--color-ink-2)]">
            Manage AI auto-sort, media metadata, backups, and app preferences.
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        {/* Card -1: Telegram & Cloud Sync Bridge */}
        <Card className="md:col-span-2">
          <CardHeader>
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <div className="flex items-center gap-2">
                <Cloud className="w-4 h-4 text-[var(--color-accent)]" />
                <CardTitle>Telegram & Cloud Sync Bridge</CardTitle>
              </div>
              <Badge variant={syncBridgeConfigured ? "success" : "subtle"}>
                {syncBridgeConfigured ? "Connected (Keyring)" : "Not Configured"}
              </Badge>
            </div>
            <CardDescription>
              Connect your Cloudflare Worker bridge URL and Bearer Token (stored securely in your OS Keyring)
              so Kanso pulls Telegram captures automatically.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <label className="text-[var(--color-ink-2)] font-medium block">
                  Cloudflare Worker Bridge URL
                </label>
                <input
                  type="url"
                  value={syncBridgeUrlInput}
                  onChange={(e) => setSyncBridgeUrlInput(e.target.value)}
                  placeholder="https://personal-hub-api.<subdomain>.workers.dev"
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-2 text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)] font-mono"
                />
              </div>

              <div className="space-y-1.5">
                <label className="text-[var(--color-ink-2)] font-medium block">
                  Sync Bearer Token
                </label>
                <div className="relative">
                  <input
                    type={showSyncBearer ? "text" : "password"}
                    value={syncBearerInput}
                    onChange={(e) => setSyncBearerInput(e.target.value)}
                    placeholder={syncBridgeHasToken ? "Token saved — paste new token to replace" : "Paste SYNC_BEARER_TOKEN"}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl pl-3 pr-8 py-2 text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)] font-mono"
                  />
                  <button
                    type="button"
                    onClick={() => setShowSyncBearer((v) => !v)}
                    aria-label={showSyncBearer ? "Hide sync bearer token" : "Show sync bearer token"}
                    className="absolute right-2.5 top-1/2 -translate-y-1/2 text-[var(--color-muted)] hover:text-[var(--color-ink)] cursor-pointer"
                  >
                    {showSyncBearer ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                  </button>
                </div>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-1">
              <Button
                type="button"
                size="sm"
                variant="accent"
                disabled={savingSyncBridge || (!syncBridgeUrlInput.trim() && !syncBearerInput.trim())}
                onClick={handleSaveSyncBridge}
              >
                Save Bridge Config
              </Button>
              {syncBridgeConfigured && (
                <>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={savingSyncBridge}
                    onClick={handleSyncBridgeNow}
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${savingSyncBridge ? "animate-spin" : ""}`} />
                    Sync Now
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={savingSyncBridge}
                    onClick={handleDeleteSyncBridge}
                    className="text-[var(--color-danger)] border-[var(--color-danger)]/40 hover:bg-[var(--color-danger-soft)]"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                    Remove
                  </Button>
                </>
              )}
            </div>

            {syncBridgeMessage && (
              <div
                className={`p-2.5 rounded-xl border text-[11px] flex items-start gap-2 ${
                  syncBridgeMessage.type === "ok"
                    ? "bg-[var(--color-ok-soft)] border-[var(--color-ok)]/40 text-[var(--color-ok)]"
                    : "bg-[var(--color-danger-soft)] border-[var(--color-danger)]/40 text-[var(--color-danger)]"
                }`}
              >
                {syncBridgeMessage.type === "ok" ? (
                  <CheckCircle2 className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                ) : (
                  <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                )}
                <span>{syncBridgeMessage.text}</span>
              </div>
            )}
          </CardContent>
        </Card>

        {/* Card 0: OpenRouter Free AI Auto-Sort */}
        <Card className="md:col-span-2">
          <CardHeader>
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <div className="flex items-center gap-2">
                <Sparkles className="w-4 h-4 text-[var(--color-accent)]" />
                <CardTitle>AI Auto-Sort (OpenRouter Free)</CardTitle>
              </div>
              <Badge variant={orConfig.has_api_key ? "accent" : "subtle"}>
                {orConfig.has_api_key ? "Connected (Keyring)" : "Not Connected"}
              </Badge>
            </div>
            <CardDescription>
              Automatically recognizes movies, books, series, anime, games, and links in your Inbox using
              free OpenRouter models (₹0/month). Projects always stay local.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4 text-xs">
            {/* API Key Input */}
            <div className="space-y-1.5">
              <label className="text-[var(--color-ink-2)] font-medium flex items-center gap-1.5">
                <KeyRound className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                OpenRouter API Key (saved in KDE Wallet / OS Keyring)
              </label>
              <div className="flex flex-col sm:flex-row gap-2">
                <div className="relative flex-1">
                  <input
                    type={showOrKey ? "text" : "password"}
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={orConfig.has_api_key ? "Key saved — paste a new key to replace" : "sk-or-v1-..."}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl pl-3 pr-8 py-1.5 text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
                  />
                  <button
                    type="button"
                    onClick={() => setShowOrKey((v) => !v)}
                    aria-label={showOrKey ? "Hide OpenRouter key" : "Show OpenRouter key"}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-[var(--color-muted)] hover:text-[var(--color-ink)] cursor-pointer"
                  >
                    {showOrKey ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                  </button>
                </div>
                <Button
                  type="button"
                  size="sm"
                  variant="accent"
                  disabled={savingOr || !apiKeyInput.trim()}
                  onClick={handleSaveOpenRouterKey}
                >
                  Save Key
                </Button>
                {orConfig.has_api_key && (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={savingOr}
                    onClick={handleDeleteOpenRouterKey}
                    className="text-[var(--color-danger)] border-[var(--color-danger)] hover:bg-[var(--color-danger-soft)]"
                  >
                    <Trash2 className="w-3.5 h-3.5 mr-1" />
                    Remove
                  </Button>
                )}
              </div>
            </div>

            {/* Free Model Picker & Auto-sort toggle */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-1">
              <div className="space-y-1.5">
                <label className="text-[var(--color-ink-2)] font-medium block">Free Model (only :free allowed)</label>
                <select
                  value={
                    FREE_OPENROUTER_MODELS.some((m) => m.id === orConfig.model)
                      ? orConfig.model
                      : "__custom__"
                  }
                  onChange={(e) => {
                    if (e.target.value !== "__custom__") {
                      setCustomModel("");
                      handleUpdateOpenRouterModel(e.target.value);
                    }
                  }}
                  disabled={savingOr}
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)]"
                >
                  {FREE_OPENROUTER_MODELS.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                  <option value="__custom__">Custom :free model...</option>
                </select>

                {(customModel || !FREE_OPENROUTER_MODELS.some((m) => m.id === orConfig.model)) && (
                  <div className="flex gap-2 pt-1">
                    <input
                      type="text"
                      value={customModel}
                      onChange={(e) => setCustomModel(e.target.value)}
                      placeholder="provider/model-name:free"
                      className="flex-1 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1 text-xs text-[var(--color-ink)]"
                    />
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={savingOr || !customModel.trim()}
                      onClick={() => handleUpdateOpenRouterModel(customModel)}
                    >
                      Apply
                    </Button>
                  </div>
                )}
              </div>

              <div className="flex items-center justify-between p-3 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)]">
                <div className="pr-3">
                  <div className="font-medium text-[var(--color-ink)]">Auto-sort after Sync</div>
                  <p className="text-[11px] text-[var(--color-muted)] mt-0.5">
                    Confident items save automatically; unsure items stay in Inbox and ask you.
                  </p>
                </div>
                <HardwareSwitch
                  ariaLabel="Auto-sort after Sync"
                  checked={orConfig.auto_sort_on_sync}
                  disabled={savingOr}
                  onChange={handleToggleAutoSort}
                />
              </div>
            </div>

            {orMessage && (
              <div
                className={`p-2.5 rounded border text-[11px] flex items-start gap-2 ${
                  orMessage.type === "ok"
                    ? "bg-[var(--color-ok-soft)] border-[var(--color-ok)]/40 text-[var(--color-ok)]"
                    : "bg-[var(--color-danger-soft)] border-[var(--color-danger)]/40 text-[var(--color-danger)]"
                }`}
              >
                {orMessage.type === "ok" ? (
                  <CheckCircle2 className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                ) : (
                  <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                )}
                <span>{orMessage.text}</span>
              </div>
            )}
          </CardContent>
        </Card>

        {/* Card 0.5: TMDB Metadata & Covers */}
        <Card className="md:col-span-2">
          <CardHeader>
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <div className="flex items-center gap-2">
                <Film className="w-4 h-4 text-[var(--color-accent)]" />
                <CardTitle>Media Covers & Metadata (TMDB)</CardTitle>
              </div>
              <Badge variant={hasTmdbKey ? "accent" : "subtle"}>
                {hasTmdbKey ? "Connected (Keyring)" : "Not Connected"}
              </Badge>
            </div>
            <CardDescription>
              Fetches posters, backdrops, and release years for Movies and Series automatically from TMDB
              (free account). Books (Open Library), Anime (AniList), and Games (Steam) work without a key.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="space-y-1.5">
              <label className="text-[var(--color-ink-2)] font-medium flex items-center gap-1.5">
                <KeyRound className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                TMDB API Key (v3) or Read Access Token (v4)
              </label>
              <div className="flex flex-col sm:flex-row gap-2">
                <div className="relative flex-1">
                  <input
                    type={showTmdbKey ? "text" : "password"}
                    value={tmdbKeyInput}
                    onChange={(e) => setTmdbKeyInput(e.target.value)}
                    placeholder={
                      hasTmdbKey
                        ? "Key saved — paste a new key to replace"
                        : "Paste TMDB v3 API key or v4 Read Access Token"
                    }
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl pl-3 pr-8 py-1.5 text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
                  />
                  <button
                    type="button"
                    onClick={() => setShowTmdbKey((v) => !v)}
                    aria-label={showTmdbKey ? "Hide TMDB key" : "Show TMDB key"}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-[var(--color-muted)] hover:text-[var(--color-ink)] cursor-pointer"
                  >
                    {showTmdbKey ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                  </button>
                </div>
                <Button
                  type="button"
                  size="sm"
                  variant="accent"
                  disabled={savingTmdb || !tmdbKeyInput.trim()}
                  onClick={handleSaveTmdbKey}
                >
                  {hasTmdbKey ? "Update Key" : "Save Key"}
                </Button>
                {hasTmdbKey && (
                  <>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={savingTmdb}
                      onClick={handleTestTmdbKey}
                    >
                      Test Key
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={savingTmdb}
                      onClick={handleDeleteTmdbKey}
                      className="text-[var(--color-danger)] border-[var(--color-danger)] hover:bg-[var(--color-danger-soft)]"
                    >
                      <Trash2 className="w-3.5 h-3.5 mr-1" />
                      Remove
                    </Button>
                  </>
                )}
              </div>
            </div>

            {tmdbMessage && (
              <div
                className={`p-2.5 rounded border text-[11px] flex items-start gap-2 ${
                  tmdbMessage.type === "ok"
                    ? "bg-[var(--color-ok-soft)] border-[var(--color-ok)]/40 text-[var(--color-ok)]"
                    : "bg-[var(--color-danger-soft)] border-[var(--color-danger)]/40 text-[var(--color-danger)]"
                }`}
              >
                {tmdbMessage.type === "ok" ? (
                  <CheckCircle2 className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                ) : (
                  <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                )}
                <span>{tmdbMessage.text}</span>
              </div>
            )}
          </CardContent>
        </Card>

        {/* Card 1: Storage & Backup */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <Database className="w-4 h-4 text-[var(--color-accent)]" />
              <CardTitle>Storage & Backup</CardTitle>
            </div>
            <CardDescription>
              All your data is saved locally on this computer.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 font-mono text-xs">
            <div className="p-2.5 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] break-all">
              <span className="text-[var(--color-muted)] block text-[10px]  mb-1">
                Database File
              </span>
              <span className="text-[var(--color-accent)]">{dbStatus?.path ?? "Loading..."}</span>
            </div>

            <div className="flex justify-between py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">Version:</span>
              <span className="text-[var(--color-ink)]">{dbStatus?.metadata.schema_version ?? "1.0.0"}</span>
            </div>

            <div className="flex justify-between py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">Sessions:</span>
              <span className="text-[var(--color-ink)]">{dbStatus?.session_count ?? 0}</span>
            </div>

            <div className="pt-2 flex flex-wrap gap-2">
              <Button
                type="button"
                size="sm"
                variant="accent"
                disabled={busyAction !== null}
                onClick={handleCreateBackup}
              >
                <HardDriveDownload className="w-3.5 h-3.5 mr-1.5" />
                {busyAction === "backup" ? "Backing up..." : "Backup Data"}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={busyAction !== null}
                onClick={handleIntegrityCheck}
              >
                {busyAction === "integrity" ? "Checking..." : "Check Database"}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={busyAction !== null}
                onClick={handleExportJson}
              >
                {busyAction === "export" ? "Exporting..." : "Export JSON"}
              </Button>
            </div>

            {actionMessage && (
              <div
                className={`p-2.5 rounded border text-[11px] flex items-start gap-2 ${
                  actionMessage.type === "ok"
                    ? "bg-[var(--color-ok-soft)] border-[var(--color-ok)]/40 text-[var(--color-ok)]"
                    : "bg-[var(--color-danger-soft)] border-[var(--color-danger)]/40 text-[var(--color-danger)]"
                }`}
              >
                {actionMessage.type === "ok" ? (
                  <CheckCircle2 className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                ) : (
                  <AlertCircle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                )}
                <span className="break-all">{actionMessage.text}</span>
              </div>
            )}
          </CardContent>
        </Card>

        {/* Card 2: App Info */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <Cpu className="w-4 h-4 text-[var(--color-accent)]" />
              <CardTitle>App Info</CardTitle>
            </div>
            <CardDescription>Basic details about this app.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex justify-between py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">App:</span>
              <span className="text-[var(--color-ink)]">{appInfo?.name ?? "Personal Hub"}</span>
            </div>
            <div className="flex justify-between py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">Version:</span>
              <span className="font-mono text-[var(--color-accent)]">{appInfo?.version ?? "0.1.0"}</span>
            </div>
            <div className="flex justify-between py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">System:</span>
              <span className="text-[var(--color-ink)]">{appInfo?.environment ?? "Arch Linux"}</span>
            </div>
            <div className="flex items-center justify-between pt-2 border-b border-[var(--color-rule-subtle)] pb-2.5">
              <div>
                <div className="font-medium text-[var(--color-ink)]">Dark Mode</div>
                <p className="text-[11px] text-[var(--color-muted)]">Matte anodized black theme</p>
              </div>
              <HardwareSwitch
                ariaLabel="Dark Mode"
                checked={theme === "dark"}
                onChange={(checked) => setTheme(checked ? "dark" : "light")}
              />
            </div>
            <div className="flex items-center justify-between pt-1">
              <div>
                <div className="font-medium text-[var(--color-ink)]">Auto-Sync</div>
                <p className="text-[11px] text-[var(--color-muted)]">Sync Telegram messages automatically every 30s</p>
              </div>
              <HardwareSwitch
                ariaLabel="Auto-Sync"
                checked={autoSyncEnabled}
                onChange={setAutoSyncEnabled}
              />
            </div>
          </CardContent>
        </Card>

        {/* Card 3: Privacy & Limits */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-[var(--color-ok)]" />
              <CardTitle>Privacy & Limits</CardTitle>
            </div>
            <CardDescription>Built-in safety and zero-cost defaults.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2.5 text-xs">
            <div className="flex items-center justify-between p-2 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">Cloud Budget</span>
              <Badge variant="accent">₹0 / month</Badge>
            </div>
            <div className="flex items-center justify-between p-2 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">API Keys</span>
              <Badge variant="subtle">OS Keyring</Badge>
            </div>
            <div className="flex items-center justify-between p-2 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)]">Local Repo Access</span>
              <Badge variant="subtle">Read-Only</Badge>
            </div>
          </CardContent>
        </Card>

        {/* Card 4: Shortcuts */}
        <Card>
          <CardHeader>
            <div className="flex items-center gap-2">
              <Keyboard className="w-4 h-4 text-[var(--color-accent)]" />
              <CardTitle>Shortcuts</CardTitle>
            </div>
            <CardDescription>Quick keyboard shortcuts.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2.5 text-xs font-mono">
            <div className="flex justify-between items-center py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)] font-sans">Open Command Palette:</span>
              <kbd className="px-2 py-0.5 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-accent)] text-[11px]">
                Ctrl + K
              </kbd>
            </div>
            <div className="flex justify-between items-center py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)] font-sans">Toggle Sidebar:</span>
              <kbd className="px-2 py-0.5 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-accent)] text-[11px]">
                Ctrl + B
              </kbd>
            </div>
            <div className="flex justify-between items-center py-1 border-b border-[var(--color-rule-subtle)]">
              <span className="text-[var(--color-ink-2)] font-sans">Close Modals / Overlays:</span>
              <kbd className="px-2 py-0.5 rounded bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-accent)] text-[11px]">
                Escape
              </kbd>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
