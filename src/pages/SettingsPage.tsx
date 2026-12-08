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
  }, []);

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
    <div className="space-y-6 max-w-5xl mx-auto">
      <div>
        <h1 className="text-xl font-bold text-[var(--color-ink)]">Settings</h1>
        <p className="text-xs text-[var(--color-ink-2)] mt-1">
          Manage AI auto-sort, backups, and app info.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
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
                <input
                  type="password"
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  placeholder={orConfig.has_api_key ? "Key saved — paste a new key to replace" : "sk-or-v1-..."}
                  className="flex-1 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-[2px] px-3 py-1.5 text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
                />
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
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-[2px] px-2.5 py-1.5 text-xs text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)]"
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
                      className="flex-1 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-[2px] px-2.5 py-1 text-xs text-[var(--color-ink)]"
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

              <div className="flex items-center justify-between p-3 rounded-[2px] bg-[var(--color-paper)] border border-[var(--color-rule-subtle)]">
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
                    ? "bg-[var(--color-ok-soft)] border-emerald-500/30 text-[var(--color-ok)]"
                    : "bg-[var(--color-danger-soft)] border-red-500/30 text-[var(--color-danger)]"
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
                    ? "bg-[var(--color-ok-soft)] border-emerald-500/30 text-[var(--color-ok)]"
                    : "bg-[var(--color-danger-soft)] border-red-500/30 text-[var(--color-danger)]"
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
