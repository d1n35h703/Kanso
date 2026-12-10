import { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  SyncInboxItem,
  SyncStateInfo,
  SyncSummary,
  EntityType,
  ConvertCaptureResult,
  ActiveConflictRecord,
  ConflictResolutionStrategy,
  ConflictResolutionResult,
  ResolveConflictInput,
  AutoSortSummary,
  OpenRouterConfig,
  AiInboxSuggestion,
} from "../types/inbox";
import { Button } from "../components/ui/Button";
import { ConflictsList } from "../components/inbox/ConflictsList";
import { ConflictReviewModal } from "../components/inbox/ConflictReviewModal";
import { InboxItemCard } from "../components/inbox/InboxItemCard";
import { CaptureReviewModal } from "../components/inbox/CaptureReviewModal";
import { buildDefaultEntityData } from "../lib/inboxConversion";
import { useUiStore } from "../store/uiStore";
import {
  Inbox,
  RefreshCw,
  Search,
  CheckCircle2,
  ArrowLeftRight,
  Sparkles,
  AlertCircle,
  History,
  Trash2,
} from "lucide-react";

interface InboxPageProps {
  isTauriEnv?: boolean;
}

export function InboxPage({ isTauriEnv = true }: InboxPageProps) {
  const [items, setItems] = useState<SyncInboxItem[]>([]);
  const [statusInfo, setStatusInfo] = useState<SyncStateInfo | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isSyncing, setIsSyncing] = useState<boolean>(false);
  const [isAutoSorting, setIsAutoSorting] = useState<boolean>(false);
  const [isActionPending, setIsActionPending] = useState<boolean>(false);
  const autoSyncEnabled = useUiStore((s) => s.autoSyncEnabled);
  const isAutoSyncing = useUiStore((s) => s.isAutoSyncing);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [successMessage, setSuccessMessage] = useState<string | null>(null);

  const [activeTab, setActiveTab] = useState<"captures" | "conflicts">("captures");
  const [conflicts, setConflicts] = useState<ActiveConflictRecord[]>([]);
  const [selectedConflict, setSelectedConflict] = useState<ActiveConflictRecord | null>(null);
  const [isResolvingConflict, setIsResolvingConflict] = useState<boolean>(false);

  const [viewMode, setViewMode] = useState<"inbox" | "history">("inbox");
  const [historyFilter, setHistoryFilter] = useState<"all" | "unsaved" | "approved" | "rejected">("all");
  const [confirmClearHistory, setConfirmClearHistory] = useState<boolean>(false);
  const [isClearingHistory, setIsClearingHistory] = useState<boolean>(false);

  const [sourceFilter, setSourceFilter] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");

  const [reviewModalState, setReviewModalState] = useState<{
    item: SyncInboxItem;
    initialConverting: boolean;
  } | null>(null);

  const loadInboxData = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);
    try {
      const requestedStatus =
        viewMode === "inbox"
          ? "pending_review"
          : historyFilter === "unsaved"
          ? "approved"
          : historyFilter === "all"
          ? null
          : historyFilter;

      const [inboxItems, info, conflictList] = await Promise.all([
        invoke<SyncInboxItem[]>("list_sync_inbox", {
          reviewStatus: requestedStatus,
          limit: 100,
        }),
        invoke<SyncStateInfo>("get_sync_status"),
        invoke<ActiveConflictRecord[]>("list_sync_conflicts").catch(() => []),
      ]);

      setItems(Array.isArray(inboxItems) ? inboxItems : []);
      setStatusInfo(info);
      setConflicts(Array.isArray(conflictList) ? conflictList : []);
    } catch (err) {
      if (isTauriEnv) {
        setErrorMessage(`Could not load inbox: ${String(err)}`);
        setItems([]);
        setConflicts([]);
        return;
      }
      console.warn("Preview environment detected: loading mock captures");
      setItems([
        {
          source: "telegram",
          external_id: "preview_101",
          payload: {
            raw_text: "Check out https://archlinux.org for lightweight OS setup",
            detected_url: "https://archlinux.org",
            command: "/website",
            telegram_message_id: 101,
            telegram_date: Math.floor(Date.now() / 1000) - 3600,
          },
          review_status: "pending_review",
          user_notes: null,
          user_tags: null,
          converted_entity_type: null,
          converted_entity_id: null,
          seq: 1,
          created_at: new Date(Date.now() - 3600000).toISOString(),
        },
        {
          source: "telegram",
          external_id: "preview_102",
          payload: {
            raw_text: "/idea Build an autonomous background agent synchronization daemon in Rust",
            command: "/idea",
            telegram_message_id: 102,
            telegram_date: Math.floor(Date.now() / 1000) - 7200,
          },
          review_status: "approved",
          user_notes: "Approved by owner during testing",
          user_tags: "rust,sync,agent",
          converted_entity_type: "idea",
          converted_entity_id: "idea-preview-123",
          seq: 2,
          created_at: new Date(Date.now() - 7200000).toISOString(),
        },
      ]);
      setStatusInfo({
        last_local_durable_seq: 2,
        last_cloud_confirmed_seq: 2,
        is_locked: false,
        pending_review_count: 1,
        total_inbox_count: 2,
      });
      setConflicts([]);
    } finally {
      setIsLoading(false);
    }
  }, [viewMode, historyFilter, isTauriEnv]);

  useEffect(() => {
    loadInboxData();
  }, [loadInboxData]);

  useEffect(() => {
    const handleAutoSynced = (evt: Event) => {
      const detail = (evt as CustomEvent<{
        insertedCount?: number;
        autoSavedCount?: number;
        needsReviewCount?: number;
      }>).detail;
      if (detail?.insertedCount && detail.insertedCount > 0) {
        if (detail.autoSavedCount && detail.autoSavedCount > 0) {
          setSuccessMessage(
            `Auto-synced ${detail.insertedCount} new message${detail.insertedCount === 1 ? "" : "s"} — AI auto-saved ${detail.autoSavedCount}.`
          );
        } else {
          setSuccessMessage(
            `Auto-synced ${detail.insertedCount} new message${detail.insertedCount === 1 ? "" : "s"}.`
          );
        }
      }
      loadInboxData();
    };

    window.addEventListener("hub:inbox-synced", handleAutoSynced);
    return () => window.removeEventListener("hub:inbox-synced", handleAutoSynced);
  }, [loadInboxData]);

  const handleResolveConflict = async (strategy: ConflictResolutionStrategy) => {
    if (!selectedConflict) return;
    setIsResolvingConflict(true);
    setErrorMessage(null);
    try {
      const input: ResolveConflictInput = {
        conflict_id: selectedConflict.id,
        expected_local_version: selectedConflict.local_version,
        expected_remote_version: selectedConflict.remote_version,
        strategy,
      };

      const result = await invoke<ConflictResolutionResult>("resolve_sync_conflict", { input });
      if (result.resolution_status === "resolved_remote") {
        setSuccessMessage(
          `Conflict for ${result.entity_type} resolved successfully (${result.resolution_status}). Local record updated to remote version ${result.resolved_version}.`
        );
      } else {
        setSuccessMessage(
          `Conflict for ${result.entity_type} resolved successfully (${result.resolution_status}). Outbox mutation queued at version ${result.resolved_version}.`
        );
      }
      setSelectedConflict(null);
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Failed to resolve conflict: ${String(err)}`);
      try {
        const freshConflicts = await invoke<ActiveConflictRecord[]>("list_sync_conflicts");
        setConflicts(Array.isArray(freshConflicts) ? freshConflicts : []);
      } catch {
        // ignore background refresh error
      }
    } finally {
      setIsResolvingConflict(false);
    }
  };

  const handleSyncNow = async () => {
    setIsSyncing(true);
    setErrorMessage(null);
    setSuccessMessage(null);
    try {
      const summary = await invoke<SyncSummary>("sync_now");
      if (summary.status === "success") {
        if (summary.inserted_count > 0) {
          const orConfig = await invoke<OpenRouterConfig>("get_openrouter_config_cmd").catch(
            () => null
          );
          if (orConfig && orConfig.has_api_key && orConfig.auto_sort_on_sync) {
            try {
              const sort = await invoke<AutoSortSummary>("auto_sort_inbox");
              if (sort.openrouter_error) {
                setErrorMessage(sort.openrouter_error);
              }
              setSuccessMessage(
                `Synced ${summary.inserted_count} new message${summary.inserted_count === 1 ? "" : "s"} — AI auto-saved ${sort.auto_saved_count}, ${sort.needs_review_count} need${sort.needs_review_count === 1 ? "s" : ""} your review.`
              );
            } catch {
              setSuccessMessage(
                `Synced ${summary.inserted_count} new message${summary.inserted_count === 1 ? "" : "s"}.`
              );
            }
          } else {
            setSuccessMessage(
              `Synced ${summary.inserted_count} new message${summary.inserted_count === 1 ? "" : "s"}.`
            );
          }
        } else {
          setSuccessMessage("Already up to date.");
        }
      } else if (summary.status === "up_to_date") {
        setSuccessMessage("Already up to date.");
      } else if (summary.status === "skipped_locked") {
        setErrorMessage("Sync is already running. Please wait a moment.");
      } else if (summary.status === "partial_success") {
        setSuccessMessage("Saved new messages locally. Will finish syncing next time.");
      } else {
        setErrorMessage(`Sync failed: ${summary.error_message || "Unknown error"}`);
      }
      await loadInboxData();
    } catch (err) {
      const msg =
        err && typeof err === "object" && "message" in err && typeof (err as { message?: unknown }).message === "string"
          ? (err as { message: string }).message
          : String(err);
      setErrorMessage(`Could not sync: ${msg}`);
    } finally {
      setIsSyncing(false);
    }
  };

  const handleAutoSort = async () => {
    setIsAutoSorting(true);
    setErrorMessage(null);
    setSuccessMessage(null);
    try {
      const sort = await invoke<AutoSortSummary>("auto_sort_inbox");
      if (sort.openrouter_error) {
        setErrorMessage(sort.openrouter_error);
      }
      if (sort.processed_count === 0) {
        setSuccessMessage("No waiting messages to sort.");
      } else if (sort.auto_saved_count > 0 && sort.needs_review_count > 0) {
        setSuccessMessage(
          `AI auto-saved ${sort.auto_saved_count} message${sort.auto_saved_count === 1 ? "" : "s"}. ${sort.needs_review_count} need${sort.needs_review_count === 1 ? "s" : ""} your review.`
        );
      } else if (sort.auto_saved_count > 0) {
        setSuccessMessage(
          `AI auto-saved all ${sort.auto_saved_count} message${sort.auto_saved_count === 1 ? "" : "s"} to your library!`
        );
      } else {
        setSuccessMessage(
          `AI checked ${sort.needs_review_count} message${sort.needs_review_count === 1 ? "" : "s"} — unsure, so they're waiting for your review.`
        );
      }
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Auto-sort failed: ${String(err)}`);
    } finally {
      setIsAutoSorting(false);
    }
  };

  const handleQuickDecision = async (item: SyncInboxItem, status: "approved" | "rejected") => {
    setIsActionPending(true);
    setErrorMessage(null);
    try {
      await invoke("update_sync_inbox_item", {
        source: item.source,
        externalId: item.external_id,
        reviewStatus: status,
        userNotes: item.user_notes,
        userTags: item.user_tags,
      });
      setSuccessMessage(
        status === "approved"
          ? "Message accepted and moved to History."
          : "Message rejected and moved to History."
      );
      await loadInboxData();
    } catch (err) {
      setErrorMessage(
        `Could not ${status === "approved" ? "accept" : "reject"} message: ${String(err)}`
      );
    } finally {
      setIsActionPending(false);
    }
  };

  const handleQuickSaveSuggestion = async (
    item: SyncInboxItem,
    entityType: EntityType,
    suggestion: AiInboxSuggestion
  ) => {
    setIsActionPending(true);
    setErrorMessage(null);
    setSuccessMessage(null);
    try {
      const rawText = String(item.payload?.raw_text || "").trim();
      const detectedUrl =
        typeof item.payload?.detected_url === "string" ? item.payload.detected_url : undefined;
      const entityData = buildDefaultEntityData(entityType, rawText, detectedUrl, suggestion);
      const title = String(entityData.title || rawText.slice(0, 80) || "Untitled");

      await invoke("update_sync_inbox_item", {
        source: item.source,
        externalId: item.external_id,
        reviewStatus: "approved",
        userNotes: item.user_notes,
        userTags: item.user_tags,
      });

      const res = await invoke<ConvertCaptureResult>("convert_capture_to_entity", {
        source: item.source,
        externalId: item.external_id,
        entityType,
        entityData,
        userNotes: item.user_notes,
        userTags: item.user_tags,
      });

      setSuccessMessage(`Saved "${title}" to ${res.entity_type}s.`);
      window.dispatchEvent(new CustomEvent("hub:library-updated"));
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Could not save: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  const handleQuickSaveToCategory = async (item: SyncInboxItem, entityType: EntityType) => {
    const rawText = String(item.payload?.raw_text || "").trim();
    const detectedUrl =
      typeof item.payload?.detected_url === "string" ? item.payload.detected_url : undefined;
    const suggestion =
      item.payload?.ai_suggestion ? (item.payload.ai_suggestion as AiInboxSuggestion) : undefined;
    const entityData = buildDefaultEntityData(entityType, rawText, detectedUrl, suggestion);

    // If user chose Website but no URL/domain was detected, open the review modal so they can paste the URL
    if (entityType === "website" && !entityData.url) {
      setReviewModalState({ item, initialConverting: true });
      return;
    }

    setIsActionPending(true);
    setErrorMessage(null);
    setSuccessMessage(null);
    try {
      const title = String(entityData.title || rawText.slice(0, 80) || "Untitled");

      if (item.review_status !== "approved") {
        await invoke("update_sync_inbox_item", {
          source: item.source,
          externalId: item.external_id,
          reviewStatus: "approved",
          userNotes: item.user_notes,
          userTags: item.user_tags,
        });
      }

      const res = await invoke<ConvertCaptureResult>("convert_capture_to_entity", {
        source: item.source,
        externalId: item.external_id,
        entityType,
        entityData,
        userNotes: item.user_notes,
        userTags: item.user_tags,
      });

      setSuccessMessage(`Saved "${title}" to ${res.entity_type}s.`);
      window.dispatchEvent(new CustomEvent("hub:library-updated"));
      await loadInboxData();
    } catch (err) {
      const msg =
        err && typeof err === "object" && "message" in err && typeof (err as { message?: unknown }).message === "string"
          ? (err as { message: string }).message
          : String(err);
      setErrorMessage(`Could not save: ${msg}`);
    } finally {
      setIsActionPending(false);
    }
  };

  const handleClearHistory = async () => {
    setIsClearingHistory(true);
    setErrorMessage(null);
    setSuccessMessage(null);
    try {
      const removed = await invoke<number>("clear_inbox_history");
      setConfirmClearHistory(false);
      setSuccessMessage(
        removed > 0
          ? `Cleared ${removed} item${removed === 1 ? "" : "s"} from history.`
          : "History is already empty."
      );
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Could not clear history: ${String(err)}`);
    } finally {
      setIsClearingHistory(false);
    }
  };

  const historyCount = Math.max(
    0,
    (statusInfo?.total_inbox_count ?? 0) - (statusInfo?.pending_review_count ?? 0)
  );

  const filteredItems = useMemo(() => {
    return items.filter((item) => {
      if (viewMode === "inbox") {
        if (item.review_status !== "pending_review") return false;
      } else {
        if (item.review_status === "pending_review") return false;
        if (historyFilter === "unsaved") {
          if (item.review_status !== "approved" || item.converted_entity_id) return false;
        } else if (historyFilter !== "all" && item.review_status !== historyFilter) {
          return false;
        }
      }
      if (sourceFilter !== "all" && item.source !== sourceFilter) return false;
      if (searchQuery.trim()) {
        const query = searchQuery.toLowerCase();
        const text = String(item.payload?.raw_text || "").toLowerCase();
        const url = String(item.payload?.detected_url || "").toLowerCase();
        const notes = (item.user_notes || "").toLowerCase();
        const tags = (item.user_tags || "").toLowerCase();
        const extId = item.external_id.toLowerCase();
        return (
          text.includes(query) ||
          url.includes(query) ||
          notes.includes(query) ||
          tags.includes(query) ||
          extId.includes(query)
        );
      }
      return true;
    });
  }, [items, viewMode, historyFilter, sourceFilter, searchQuery]);

  return (
    <div className="space-y-6 max-w-7xl mx-auto px-4 sm:px-6 py-6 text-[var(--color-ink)]">
      {/* Top Header & Metrics Bar */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 border-b border-[var(--color-rule-subtle)] pb-5">
        <div>
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-2xl bg-[var(--color-accent-soft)] border border-[var(--color-accent)] flex items-center justify-center text-[var(--color-accent)]">
              {viewMode === "history" ? (
                <History className="w-5 h-5" />
              ) : (
                <Inbox className="w-5 h-5" />
              )}
            </div>
            <div>
              <h1 className="text-xl font-bold tracking-tight text-[var(--color-ink)]">
                {viewMode === "history" ? "Inbox History" : "Inbox"}
              </h1>
              <p className="text-xs text-[var(--color-ink-2)]">
                {viewMode === "history"
                  ? "Messages you accepted or rejected. Saved library items are never deleted when you clear history."
                  : "Messages from Telegram. Accept or reject them to keep your inbox clean."}
              </p>
            </div>
          </div>
        </div>

        {/* Status, History Toggle & Sync Action */}
        <div className="flex items-center gap-2.5 flex-wrap">
          <div className="flex items-center gap-2 px-3 py-1.5 rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-xs">
            <span className="text-[var(--color-ink-2)]">Waiting:</span>
            <span
              className={`font-mono font-bold ${
                (statusInfo?.pending_review_count ?? 0) > 0
                  ? "text-[var(--color-accent)]"
                  : "text-[var(--color-ok)]"
              }`}
            >
              {statusInfo?.pending_review_count ?? 0}
            </span>
          </div>

          <Button
            variant="outline"
            onClick={() => {
              setActiveTab("captures");
              setConfirmClearHistory(false);
              setViewMode((prev) => (prev === "inbox" ? "history" : "inbox"));
            }}
            aria-pressed={viewMode === "history"}
            className={`flex items-center gap-2 text-xs font-medium ${
              viewMode === "history"
                ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)] text-[var(--color-accent)] hover:bg-[var(--color-accent-soft)]"
                : "border-[var(--color-rule-subtle)] text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]"
            }`}
          >
            <History className="w-3.5 h-3.5" />
            <span>History</span>
            {historyCount > 0 && (
              <span className="px-1.5 py-0.5 rounded-xl text-[10px] bg-[var(--color-ink)] text-[var(--color-surface)] font-mono font-bold">
                {historyCount}
              </span>
            )}
          </Button>

          <Button
            variant="outline"
            onClick={handleAutoSort}
            disabled={isAutoSorting || isSyncing || (statusInfo?.pending_review_count ?? 0) === 0}
            className="flex items-center gap-2 text-xs border-[var(--color-rule-subtle)] text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] disabled:opacity-40"
          >
            <Sparkles
              className={`w-3.5 h-3.5 text-[var(--color-accent)] ${
                isAutoSorting ? "animate-pulse" : ""
              }`}
            />
            {isAutoSorting ? "Sorting..." : "Auto-Sort"}
          </Button>

          <Button
            variant="accent"
            onClick={handleSyncNow}
            disabled={isSyncing || isAutoSyncing || isAutoSorting}
            title={
              autoSyncEnabled
                ? "Auto-Sync is active (every 30s). Click to sync right now."
                : "Auto-Sync is paused in Settings. Click to sync now."
            }
            className="flex items-center gap-2 text-xs font-semibold"
          >
            {isSyncing || isAutoSyncing ? (
              <RefreshCw className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <span
                aria-hidden="true"
                className={`w-2 h-2 rounded-full ${
                  autoSyncEnabled
                    ? "bg-[var(--color-accent-ink)]"
                    : "bg-[var(--color-accent-ink)]/40"
                }`}
              />
            )}
            {isSyncing || isAutoSyncing ? "Syncing..." : autoSyncEnabled ? "Auto-Sync" : "Sync"}
          </Button>
        </div>
      </div>

      {/* Feedback Alerts */}
      {successMessage && (
        <div className="p-3.5 rounded-xl bg-[var(--color-ok-soft)] border border-[var(--color-ok)] text-[var(--color-ok)] text-xs flex items-center justify-between">
          <div className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 shrink-0 text-[var(--color-ok)]" />
            <span>{successMessage}</span>
          </div>
          <button
            onClick={() => setSuccessMessage(null)}
            className="text-[var(--color-ok)] hover:text-[var(--color-ok)]"
          >
            ✕
          </button>
        </div>
      )}

      {errorMessage && (
        <div className="p-3.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)] text-[var(--color-danger)] text-xs flex items-center justify-between">
          <div className="flex items-center gap-2">
            <AlertCircle className="w-4 h-4 shrink-0 text-[var(--color-danger)]" />
            <span>{errorMessage}</span>
          </div>
          <button
            onClick={() => setErrorMessage(null)}
            className="text-[var(--color-danger)] hover:text-[var(--color-danger)]"
          >
            ✕
          </button>
        </div>
      )}

      {/* Primary Inbox Tabs (Messages vs Sync Conflicts) */}
      <div
        className="flex items-center gap-2 border-b border-[var(--color-rule-subtle)] pb-0"
        role="tablist"
        aria-label="Inbox Views"
      >
        <button
          role="tab"
          aria-selected={activeTab === "captures" && viewMode === "inbox"}
          onClick={() => {
            setActiveTab("captures");
            setViewMode("inbox");
            setConfirmClearHistory(false);
          }}
          className={`flex items-center gap-2 px-4 py-2.5 text-xs font-semibold rounded-t-lg transition-colors border-b-2 -mb-[1px] ${
            activeTab === "captures" && viewMode === "inbox"
              ? "border-[var(--color-accent)] text-[var(--color-accent)] bg-[var(--color-accent-soft)]"
              : "border-transparent text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]"
          }`}
        >
          <Inbox className="w-4 h-4" />
          <span>Messages</span>
          {(statusInfo?.pending_review_count ?? 0) > 0 && (
            <span className="px-1.5 py-0.5 rounded-full text-[10px] bg-[var(--color-accent-soft)] text-[var(--color-accent)] font-bold">
              {statusInfo?.pending_review_count}
            </span>
          )}
        </button>

        <button
          role="tab"
          aria-selected={activeTab === "conflicts"}
          onClick={() => {
            setActiveTab("conflicts");
            setConfirmClearHistory(false);
          }}
          className={`flex items-center gap-2 px-4 py-2.5 text-xs font-semibold rounded-t-lg transition-colors border-b-2 -mb-[1px] ${
            activeTab === "conflicts"
              ? "border-[var(--color-accent)] text-[var(--color-accent)] bg-[var(--color-accent-soft)]"
              : "border-transparent text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]"
          }`}
        >
          <ArrowLeftRight className="w-4 h-4" />
          <span>Sync Conflicts</span>
          {conflicts.length > 0 && (
            <span className="px-1.5 py-0.5 rounded-full text-[10px] bg-rose-500/20 text-[var(--color-danger)] font-bold">
              {conflicts.length}
            </span>
          )}
        </button>
      </div>

      {activeTab === "conflicts" ? (
        <ConflictsList
          conflicts={conflicts}
          isLoading={isLoading}
          onRefresh={loadInboxData}
          onSelectConflict={(c) => setSelectedConflict(c)}
        />
      ) : (
        <>
          <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 bg-[var(--color-surface)] p-3 rounded-2xl border border-[var(--color-rule-subtle)]">
            {viewMode === "history" ? (
              <div className="inline-flex items-center gap-0.5 p-0.5 bg-[var(--color-paper-2)] border border-[var(--color-rule-subtle)] rounded-xl overflow-x-auto">
                {(
                  [
                    { id: "all", label: "All History" },
                    { id: "unsaved", label: "Unsaved" },
                    { id: "approved", label: "Accepted" },
                    { id: "rejected", label: "Rejected" },
                  ] as const
                ).map((tab) => (
                  <button
                    key={tab.id}
                    onClick={() => setHistoryFilter(tab.id)}
                    className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors shrink-0 border cursor-pointer ${
                      historyFilter === tab.id
                        ? "bg-[var(--color-surface)] text-[var(--color-ink)] font-semibold border-[var(--color-ink)] shadow-[var(--shadow-spatial-card)]"
                        : "border-transparent text-[var(--color-muted)] hover:text-[var(--color-ink)]"
                    }`}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>
            ) : (
              <div className="flex items-center gap-2 text-xs text-[var(--color-ink-2)] px-1">
                <span className="font-medium text-[var(--color-ink)]">New Messages</span>
                <span>({filteredItems.length})</span>
              </div>
            )}

            <div className="flex items-center gap-2 flex-wrap">
              <div className="relative flex-1 md:w-64">
                <Search className="w-3.5 h-3.5 absolute left-3 top-2.5 text-[var(--color-ink-2)]" />
                <input
                  type="text"
                  placeholder="Search messages, notes, links..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl pl-8 pr-3 py-1.5 text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <select
                value={sourceFilter}
                onChange={(e) => setSourceFilter(e.target.value)}
                className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink-2)] focus:outline-none focus:border-[var(--color-accent)]"
              >
                <option value="all">All Sources</option>
                <option value="telegram">Telegram</option>
                <option value="mobile">Mobile</option>
                <option value="web">Web</option>
                <option value="cli">CLI</option>
              </select>

              {viewMode === "history" && (
                <Button
                  variant="outline"
                  onClick={() => setConfirmClearHistory(true)}
                  disabled={isClearingHistory || (historyCount === 0 && filteredItems.length === 0)}
                  className="text-xs text-[var(--color-danger)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] border-[var(--color-danger)] disabled:opacity-40"
                >
                  <Trash2 className="w-3.5 h-3.5 mr-1.5" />
                  Clear All
                </Button>
              )}
            </div>
          </div>

          {viewMode === "history" && confirmClearHistory && (
            <div
              role="alertdialog"
              aria-label="Confirm clear history"
              className="p-3.5 rounded-2xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)] flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
            >
              <div className="flex items-center gap-2 text-[var(--color-danger)]">
                <AlertCircle className="w-4 h-4 shrink-0 text-[var(--color-danger)]" />
                <span>
                  Clear all history? Items already saved to your library won&apos;t be deleted.
                </span>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <Button
                  variant="outline"
                  onClick={() => setConfirmClearHistory(false)}
                  disabled={isClearingHistory}
                  className="text-xs border-[var(--color-rule-subtle)] text-[var(--color-ink-2)]"
                >
                  Cancel
                </Button>
                <Button
                  variant="default"
                  onClick={handleClearHistory}
                  disabled={isClearingHistory}
                  className="text-xs bg-rose-600 hover:bg-rose-500 text-white font-semibold"
                >
                  {isClearingHistory ? "Clearing..." : "Yes, Clear All"}
                </Button>
              </div>
            </div>
          )}

          {isLoading ? (
            <div className="py-20 flex flex-col items-center justify-center gap-3 text-[var(--color-ink-2)]">
              <RefreshCw className="w-6 h-6 animate-spin text-[var(--color-accent)]" />
              <p className="text-xs">Loading messages...</p>
            </div>
          ) : filteredItems.length === 0 ? (
            <div className="py-16 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-2xl bg-[var(--color-paper-2)] flex flex-col items-center justify-center">
              <div className="w-12 h-12 rounded-full bg-[var(--color-paper-2)] flex items-center justify-center text-[var(--color-muted)] mb-3">
                {viewMode === "history" ? (
                  <History className="w-6 h-6" />
                ) : (
                  <Inbox className="w-6 h-6" />
                )}
              </div>
              <h3 className="text-sm font-semibold text-[var(--color-ink)]">
                {searchQuery
                  ? "No matching messages"
                  : viewMode === "history"
                  ? "No history yet"
                  : "All caught up!"}
              </h3>
              <p className="text-xs text-[var(--color-ink-2)] max-w-sm mt-1 mb-4">
                {searchQuery
                  ? "Try a different search or filter."
                  : viewMode === "history"
                  ? "Messages you accept or reject will show up here."
                  : "No new messages waiting. Send something on Telegram — Auto-Sync checks automatically."}
              </p>
              {viewMode === "inbox" && (
                <Button
                  variant="outline"
                  onClick={handleSyncNow}
                  className="text-xs border-[var(--color-rule-subtle)] text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]"
                >
                  <RefreshCw className="w-3.5 h-3.5 mr-2" />
                  Check for Messages
                </Button>
              )}
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-3.5">
              {filteredItems.map((item) => (
                <InboxItemCard
                  key={`${item.source}_${item.external_id}`}
                  item={item}
                  isActionPending={isActionPending}
                  onQuickDecision={handleQuickDecision}
                  onQuickSaveSuggestion={handleQuickSaveSuggestion}
                  onQuickSaveToCategory={handleQuickSaveToCategory}
                  onOpenConvertDirect={(it) =>
                    setReviewModalState({ item: it, initialConverting: true })
                  }
                  onOpenReview={(it) =>
                    setReviewModalState({ item: it, initialConverting: false })
                  }
                  onError={setErrorMessage}
                />
              ))}
            </div>
          )}
        </>
      )}

      {reviewModalState && (
        <CaptureReviewModal
          item={reviewModalState.item}
          initialConverting={reviewModalState.initialConverting}
          onClose={() => setReviewModalState(null)}
          onUpdated={async (updated, msg) => {
            setSuccessMessage(msg);
            setReviewModalState((prev) => (prev ? { ...prev, item: updated } : null));
            await loadInboxData();
          }}
          onConverted={async (msg) => {
            setSuccessMessage(msg);
            setReviewModalState(null);
            await loadInboxData();
          }}
          onError={setErrorMessage}
        />
      )}

      {selectedConflict && (
        <ConflictReviewModal
          conflict={selectedConflict}
          isOpen={selectedConflict !== null}
          onClose={() => setSelectedConflict(null)}
          onResolve={handleResolveConflict}
          isResolving={isResolvingConflict}
        />
      )}
    </div>
  );
}
