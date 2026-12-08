import React, { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  SyncInboxItem,
  SyncStateInfo,
  SyncSummary,
  ReviewStatus,
  EntityType,
  ConvertCaptureResult,
  ActiveConflictRecord,
  ConflictResolutionStrategy,
  ConflictResolutionResult,
  ResolveConflictInput,
} from "../types/inbox";
import { Card } from "../components/ui/Card";
import { Button } from "../components/ui/Button";
import { ConflictsList } from "../components/inbox/ConflictsList";
import { ConflictReviewModal } from "../components/inbox/ConflictReviewModal";
import {
  Inbox,
  RefreshCw,
  Search,
  CheckCircle2,
  XCircle,
  Clock,
  ArrowRight,
  ArrowLeftRight,
  ExternalLink,
  Globe,
  FolderGit2,
  Lightbulb,
  Gamepad2,
  Film,
  Tv,
  Sparkles,
  BookOpen,
  Tag,
  AlertCircle,
  Check,
  Copy,
  History,
  Trash2,
} from "lucide-react";

interface InboxPageProps {
  isTauriEnv?: boolean;
}

const ENTITY_CONFIG: Record<
  EntityType,
  { label: string; icon: React.ComponentType<{ className?: string }>; description: string }
> = {
  website: { label: "Website", icon: Globe, description: "Add bookmark to Websites Catalog" },
  project: { label: "Project", icon: FolderGit2, description: "Create active or future Project" },
  idea: { label: "Idea", icon: Lightbulb, description: "Record raw Idea in Ideation workspace" },
  game: { label: "Game", icon: Gamepad2, description: "Track video game in Games library" },
  movie: { label: "Movie", icon: Film, description: "Add to Movies library or watchlist" },
  series: { label: "Series", icon: Tv, description: "Track TV / web series in Series library" },
  anime: { label: "Anime", icon: Sparkles, description: "Track anime in Anime catalog" },
  book: { label: "Book", icon: BookOpen, description: "Add reading item to Books library" },
};

export function InboxPage({ isTauriEnv = true }: InboxPageProps) {
  // State
  const [items, setItems] = useState<SyncInboxItem[]>([]);
  const [statusInfo, setStatusInfo] = useState<SyncStateInfo | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isSyncing, setIsSyncing] = useState<boolean>(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [successMessage, setSuccessMessage] = useState<string | null>(null);

  // Tabs
  const [activeTab, setActiveTab] = useState<"captures" | "conflicts">("captures");

  // Conflicts State
  const [conflicts, setConflicts] = useState<ActiveConflictRecord[]>([]);
  const [selectedConflict, setSelectedConflict] = useState<ActiveConflictRecord | null>(null);
  const [isResolvingConflict, setIsResolvingConflict] = useState<boolean>(false);

  // View Mode (Inbox shows only waiting messages; History holds accepted/rejected)
  const [viewMode, setViewMode] = useState<"inbox" | "history">("inbox");
  const [historyFilter, setHistoryFilter] = useState<"all" | "approved" | "rejected">("all");
  const [confirmClearHistory, setConfirmClearHistory] = useState<boolean>(false);
  const [isClearingHistory, setIsClearingHistory] = useState<boolean>(false);

  // Filters
  const [sourceFilter, setSourceFilter] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");

  // Review & Detail Modal
  const [reviewItem, setReviewItem] = useState<SyncInboxItem | null>(null);
  const [editingNotes, setEditingNotes] = useState<string>("");
  const [editingTags, setEditingTags] = useState<string>("");
  const [isActionPending, setIsActionPending] = useState<boolean>(false);

  // Conversion Modal
  const [isConverting, setIsConverting] = useState<boolean>(false);
  const [selectedEntityType, setSelectedEntityType] = useState<EntityType>("website");
  const [entityFormData, setEntityFormData] = useState<Record<string, any>>({});
  const [conversionError, setConversionError] = useState<string | null>(null);
  const [copiedText, setCopiedText] = useState<boolean>(false);

  // Load Inbox Data
  const loadInboxData = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);
    try {
      const requestedStatus =
        viewMode === "inbox"
          ? "pending_review"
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
      // Browser preview fallback data (only when running outside Tauri)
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

  // Conflict Resolution Handler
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

  useEffect(() => {
    loadInboxData();
  }, [loadInboxData]);

  // Sync Now Trigger
  const handleSyncNow = async () => {
    setIsSyncing(true);
    setErrorMessage(null);
    setSuccessMessage(null);
    try {
      const summary = await invoke<SyncSummary>("sync_now");
      if (summary.status === "success") {
        setSuccessMessage(
          summary.inserted_count > 0
            ? `Synced ${summary.inserted_count} new message${summary.inserted_count === 1 ? "" : "s"}.`
            : "Already up to date."
        );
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
      setErrorMessage(`Could not sync: ${String(err)}`);
    } finally {
      setIsSyncing(false);
    }
  };

  // Clear History (deletes accepted/rejected rows; keeps waiting messages & library items)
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

  // Open Review Detail
  const handleOpenReview = (item: SyncInboxItem) => {
    setReviewItem(item);
    setEditingNotes(item.user_notes || "");
    setEditingTags(item.user_tags || "");
    setIsConverting(false);
    setConversionError(null);

    const rawText = String(item.payload?.raw_text || "").trim();
    const command = String(item.payload?.command || "").toLowerCase();
    const detectedUrl = typeof item.payload?.detected_url === "string" ? item.payload.detected_url : undefined;

    let defaultType: EntityType = "idea";
    if (command === "/website" || detectedUrl) {
      defaultType = "website";
    } else if (command === "/project") {
      defaultType = "project";
    } else if (command === "/idea") {
      defaultType = "idea";
    } else if (command === "/game") {
      defaultType = "game";
    } else if (command === "/movie") {
      defaultType = "movie";
    } else if (command === "/series") {
      defaultType = "series";
    } else if (command === "/anime") {
      defaultType = "anime";
    } else if (command === "/book") {
      defaultType = "book";
    }

    setSelectedEntityType(defaultType);
    initEntityForm(defaultType, rawText, detectedUrl);
  };

  // Initialize Entity Form Fields
  const initEntityForm = (type: EntityType, rawText: string, detectedUrl?: string) => {
    const firstLine = rawText.split("\n")[0] || "";
    const cleanTitle = firstLine.replace(/^\/[a-zA-Z0-9_]+\s*/, "").slice(0, 80);

    switch (type) {
      case "website":
        setEntityFormData({
          url: detectedUrl || (rawText.startsWith("http") ? rawText.split(/\s+/)[0] : ""),
          title: cleanTitle || "New Website Bookmark",
          description: rawText.length > cleanTitle.length ? rawText : "",
          notes: "",
          tags: [],
        });
        break;
      case "project":
        setEntityFormData({
          title: cleanTitle || "New Project",
          slug: cleanTitle.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, ""),
          description: rawText,
          category: "software",
          status: "current",
          priority: "medium",
          tags: [],
        });
        break;
      case "idea":
        setEntityFormData({
          title: cleanTitle || "Captured Idea",
          raw_input: rawText,
          summary: "",
          problem_statement: "",
          target_audience: "",
        });
        break;
      case "game":
        setEntityFormData({
          title: cleanTitle || "New Game",
          developer: "",
          release_year: new Date().getFullYear(),
          status: "Backlog",
          notes: rawText,
        });
        break;
      case "movie":
        setEntityFormData({
          title: cleanTitle || "New Movie",
          director: "",
          release_year: new Date().getFullYear(),
          status: "Plan to Watch",
          notes: rawText,
        });
        break;
      case "series":
        setEntityFormData({
          title: cleanTitle || "New Series",
          network: "",
          status: "Plan to Watch",
          notes: rawText,
        });
        break;
      case "anime":
        setEntityFormData({
          title: cleanTitle || "New Anime",
          format: "TV",
          studio: "",
          status: "Plan to Watch",
          notes: rawText,
        });
        break;
      case "book":
        setEntityFormData({
          title: cleanTitle || "New Book",
          authors: "Unknown",
          status: "Want to Read",
          notes: rawText,
        });
        break;
    }
  };

  // Quick action from card list: Accept
  const handleQuickApprove = async (item: SyncInboxItem) => {
    setIsActionPending(true);
    setErrorMessage(null);
    try {
      await invoke("update_sync_inbox_item", {
        source: item.source,
        externalId: item.external_id,
        reviewStatus: "approved",
        userNotes: item.user_notes,
        userTags: item.user_tags,
      });
      setSuccessMessage("Message accepted and moved to History.");
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Could not accept message: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  // Quick action from card list: Reject
  const handleQuickReject = async (item: SyncInboxItem) => {
    setIsActionPending(true);
    setErrorMessage(null);
    try {
      await invoke("update_sync_inbox_item", {
        source: item.source,
        externalId: item.external_id,
        reviewStatus: "rejected",
        userNotes: item.user_notes,
        userTags: item.user_tags,
      });
      setSuccessMessage("Message rejected and moved to History.");
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Could not reject message: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  // Quick action from card list: Save to Library direct for accepted items
  const handleOpenConvertDirect = (item: SyncInboxItem) => {
    handleOpenReview(item);
    setIsConverting(true);
  };

  // Save notes and tags from detail modal
  const handleSaveNotesAndTags = async () => {
    if (!reviewItem) return;
    setIsActionPending(true);
    setErrorMessage(null);
    try {
      await invoke("update_sync_inbox_item", {
        source: reviewItem.source,
        externalId: reviewItem.external_id,
        reviewStatus: reviewItem.review_status,
        userNotes: editingNotes.trim(),
        userTags: editingTags.trim(),
      });
      setSuccessMessage("Notes saved.");
      setReviewItem((prev) =>
        prev
          ? {
              ...prev,
              user_notes: editingNotes.trim() || null,
              user_tags: editingTags.trim() || null,
            }
          : null
      );
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Could not save notes: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  // Handle Review Decision (Accept or Reject directly)
  const handleReviewDecision = async (status: ReviewStatus) => {
    if (!reviewItem) return;
    setIsActionPending(true);
    setErrorMessage(null);
    try {
      await invoke("update_sync_inbox_item", {
        source: reviewItem.source,
        externalId: reviewItem.external_id,
        reviewStatus: status,
        userNotes: editingNotes.trim(),
        userTags: editingTags.trim(),
      });

      setSuccessMessage(
        status === "approved"
          ? "Message accepted and moved to History."
          : "Message rejected and moved to History."
      );
      // Keep modal open with updated status so user can proceed directly to Save to Library if accepted
      setReviewItem((prev) =>
        prev
          ? {
              ...prev,
              review_status: status,
              user_notes: editingNotes.trim() || null,
              user_tags: editingTags.trim() || null,
            }
          : null
      );
      await loadInboxData();
    } catch (err) {
      setErrorMessage(`Could not update message: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  // Handle Conversion Submit
  const handleConvertSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!reviewItem) return;

    if (reviewItem.review_status !== "approved") {
      setConversionError(
        `Capture must be approved before conversion (current status: ${reviewItem.review_status}).`
      );
      return;
    }

    if (reviewItem.converted_entity_id) {
      setConversionError("This capture has already been converted (duplicate conversion prevented).");
      return;
    }

    setIsActionPending(true);
    setConversionError(null);

    // Front-end validation
    if (selectedEntityType === "website" && !entityFormData.url) {
      setConversionError("Website URL is required.");
      setIsActionPending(false);
      return;
    }
    if (selectedEntityType === "book" && !entityFormData.authors) {
      setConversionError("Book author is required.");
      setIsActionPending(false);
      return;
    }
    if (!entityFormData.title && selectedEntityType !== "idea") {
      setConversionError("Title is required.");
      setIsActionPending(false);
      return;
    }

    try {
      const res = await invoke<ConvertCaptureResult>("convert_capture_to_entity", {
        source: reviewItem.source,
        externalId: reviewItem.external_id,
        entityType: selectedEntityType,
        entityData: entityFormData,
        userNotes: editingNotes.trim() ? editingNotes.trim() : null,
        userTags: editingTags.trim() ? editingTags.trim() : null,
      });

      setSuccessMessage(`Saved to library (${res.entity_type}).`);
      setReviewItem(null);
      setIsConverting(false);
      await loadInboxData();
    } catch (err) {
      setConversionError(`Could not save: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  // Copy raw payload text
  const handleCopyText = (text: string) => {
    navigator.clipboard.writeText(text);
    setCopiedText(true);
    setTimeout(() => setCopiedText(false), 2000);
  };

  const historyCount = Math.max(
    0,
    (statusInfo?.total_inbox_count ?? 0) - (statusInfo?.pending_review_count ?? 0)
  );

  // Filtered Items
  const filteredItems = useMemo(() => {
    return items.filter((item) => {
      if (viewMode === "inbox") {
        if (item.review_status !== "pending_review") {
          return false;
        }
      } else {
        if (item.review_status === "pending_review") {
          return false;
        }
        if (historyFilter !== "all" && item.review_status !== historyFilter) {
          return false;
        }
      }
      if (sourceFilter !== "all" && item.source !== sourceFilter) {
        return false;
      }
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
    <div className="space-y-6 max-w-7xl mx-auto px-4 sm:px-6 py-6 text-[#f3f0ea]">
      {/* Top Header & Metrics Bar */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 border-b border-[#202428] pb-5">
        <div>
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-xl bg-[#d98b48]/10 border border-[#d98b48]/30 flex items-center justify-center text-[#d98b48]">
              {viewMode === "history" ? <History className="w-5 h-5" /> : <Inbox className="w-5 h-5" />}
            </div>
            <div>
              <h1 className="text-xl font-bold tracking-tight text-[#f3f0ea]">
                {viewMode === "history" ? "Inbox History" : "Inbox"}
              </h1>
              <p className="text-xs text-[#a0988c]">
                {viewMode === "history"
                  ? "Messages you accepted or rejected. Saved library items are never deleted when you clear history."
                  : "Messages from Telegram. Accept or reject them to keep your inbox clean."}
              </p>
            </div>
          </div>
        </div>

        {/* Status, History Toggle & Sync Action */}
        <div className="flex items-center gap-2.5 flex-wrap">
          <div className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-[#16191c] border border-[#202428] text-xs">
            <span className="text-[#a0988c]">Waiting:</span>
            <span
              className={`font-mono font-bold ${
                (statusInfo?.pending_review_count ?? 0) > 0 ? "text-[#d98b48]" : "text-emerald-400"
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
                ? "bg-[#d98b48]/15 border-[#d98b48] text-[#d98b48] hover:bg-[#d98b48]/25"
                : "border-[#30363d] text-[#f3f0ea] hover:bg-[#1a1e22]"
            }`}
          >
            <History className="w-3.5 h-3.5" />
            <span>History</span>
            {historyCount > 0 && (
              <span className="px-1.5 py-0.5 rounded-full text-[10px] bg-[#252a2f] text-[#f3f0ea] font-bold">
                {historyCount}
              </span>
            )}
          </Button>

          <Button
            variant="default"
            onClick={handleSyncNow}
            disabled={isSyncing}
            className="flex items-center gap-2 text-xs bg-[#d98b48] hover:bg-[#c47a38] text-[#101214] font-semibold"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${isSyncing ? "animate-spin" : ""}`} />
            {isSyncing ? "Syncing..." : "Sync"}
          </Button>
        </div>
      </div>

      {/* Feedback Alerts */}
      {successMessage && (
        <div className="p-3.5 rounded-lg bg-emerald-950/40 border border-emerald-800/60 text-emerald-300 text-xs flex items-center justify-between">
          <div className="flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400" />
            <span>{successMessage}</span>
          </div>
          <button
            onClick={() => setSuccessMessage(null)}
            className="text-emerald-400 hover:text-emerald-200"
          >
            ✕
          </button>
        </div>
      )}

      {errorMessage && (
        <div className="p-3.5 rounded-lg bg-rose-950/40 border border-rose-800/60 text-rose-300 text-xs flex items-center justify-between">
          <div className="flex items-center gap-2">
            <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
            <span>{errorMessage}</span>
          </div>
          <button
            onClick={() => setErrorMessage(null)}
            className="text-rose-400 hover:text-rose-200"
          >
            ✕
          </button>
        </div>
      )}

      {/* Primary Inbox Tabs (Messages vs Sync Conflicts) */}
      <div className="flex items-center gap-2 border-b border-[#202428] pb-0" role="tablist" aria-label="Inbox Views">
        <button
          role="tab"
          aria-selected={activeTab === "captures" && viewMode === "inbox"}
          onClick={() => {
            setActiveTab("captures");
            setViewMode("inbox");
            setConfirmClearHistory(false);
          }}
          className={`flex items-center gap-2 px-4 py-2.5 text-xs font-semibold rounded-t-lg transition-all border-b-2 -mb-[1px] ${
            activeTab === "captures" && viewMode === "inbox"
              ? "border-[#d98b48] text-[#d98b48] bg-[#d98b48]/10"
              : "border-transparent text-[#a0988c] hover:text-[#f3f0ea] hover:bg-[#16191c]"
          }`}
        >
          <Inbox className="w-4 h-4" />
          <span>Messages</span>
          {(statusInfo?.pending_review_count ?? 0) > 0 && (
            <span className="px-1.5 py-0.5 rounded-full text-[10px] bg-[#d98b48]/20 text-[#d98b48] font-bold">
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
          className={`flex items-center gap-2 px-4 py-2.5 text-xs font-semibold rounded-t-lg transition-all border-b-2 -mb-[1px] ${
            activeTab === "conflicts"
              ? "border-[#d98b48] text-[#d98b48] bg-[#d98b48]/10"
              : "border-transparent text-[#a0988c] hover:text-[#f3f0ea] hover:bg-[#16191c]"
          }`}
        >
          <ArrowLeftRight className="w-4 h-4" />
          <span>Sync Conflicts</span>
          {conflicts.length > 0 && (
            <span className="px-1.5 py-0.5 rounded-full text-[10px] bg-rose-500/20 text-rose-400 font-bold">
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
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 bg-[#16191c] p-3 rounded-xl border border-[#202428]">
        {/* Left side: History filter tabs OR Inbox label */}
        {viewMode === "history" ? (
          <div className="flex items-center gap-1.5 overflow-x-auto pb-1 md:pb-0">
            {(
              [
                { id: "all", label: "All History" },
                { id: "approved", label: "Accepted" },
                { id: "rejected", label: "Rejected" },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                onClick={() => setHistoryFilter(tab.id)}
                className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors shrink-0 ${
                  historyFilter === tab.id
                    ? "bg-[#252a2f] text-[#f3f0ea] border border-[#30363d]"
                    : "text-[#a0988c] hover:text-[#f3f0ea] hover:bg-[#1b1f23]"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        ) : (
          <div className="flex items-center gap-2 text-xs text-[#a0988c] px-1">
            <span className="font-medium text-[#f3f0ea]">New Messages</span>
            <span>({filteredItems.length})</span>
          </div>
        )}

        {/* Search, Source filter & Clear All (in History) */}
        <div className="flex items-center gap-2 flex-wrap">
          <div className="relative flex-1 md:w-64">
            <Search className="w-3.5 h-3.5 absolute left-3 top-2.5 text-[#a0988c]" />
            <input
              type="text"
              placeholder="Search messages, notes, links..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-full bg-[#101214] border border-[#252a2f] rounded-lg pl-8 pr-3 py-1.5 text-xs text-[#f3f0ea] placeholder-[#605a52] focus:outline-none focus:border-[#d98b48]"
            />
          </div>

          <select
            value={sourceFilter}
            onChange={(e) => setSourceFilter(e.target.value)}
            className="bg-[#101214] border border-[#252a2f] rounded-lg px-2.5 py-1.5 text-xs text-[#a0988c] focus:outline-none focus:border-[#d98b48]"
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
              className="text-xs text-rose-400 hover:text-rose-300 hover:bg-rose-950/40 border-rose-900/50 disabled:opacity-40"
            >
              <Trash2 className="w-3.5 h-3.5 mr-1.5" />
              Clear All
            </Button>
          )}
        </div>
      </div>

      {/* Inline Confirmation for Clear All History */}
      {viewMode === "history" && confirmClearHistory && (
        <div
          role="alertdialog"
          aria-label="Confirm clear history"
          className="p-3.5 rounded-xl bg-rose-950/30 border border-rose-800/60 flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
        >
          <div className="flex items-center gap-2 text-rose-200">
            <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
            <span>
              Clear all history? Items already saved to your library won&apos;t be deleted.
            </span>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <Button
              variant="outline"
              onClick={() => setConfirmClearHistory(false)}
              disabled={isClearingHistory}
              className="text-xs border-[#30363d] text-[#a0988c]"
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

      {/* Inbox Messages List */}
      {isLoading ? (
        <div className="py-20 flex flex-col items-center justify-center gap-3 text-[#a0988c]">
          <RefreshCw className="w-6 h-6 animate-spin text-[#d98b48]" />
          <p className="text-xs">Loading messages...</p>
        </div>
      ) : filteredItems.length === 0 ? (
        <div className="py-16 text-center border border-dashed border-[#202428] rounded-xl bg-[#121517]/50 flex flex-col items-center justify-center">
          <div className="w-12 h-12 rounded-full bg-[#1c2024] flex items-center justify-center text-[#605a52] mb-3">
            {viewMode === "history" ? <History className="w-6 h-6" /> : <Inbox className="w-6 h-6" />}
          </div>
          <h3 className="text-sm font-semibold text-[#f3f0ea]">
            {searchQuery
              ? "No matching messages"
              : viewMode === "history"
              ? "No history yet"
              : "All caught up!"}
          </h3>
          <p className="text-xs text-[#a0988c] max-w-sm mt-1 mb-4">
            {searchQuery
              ? "Try a different search or filter."
              : viewMode === "history"
              ? "Messages you accept or reject will show up here."
              : "No new messages waiting. Send something on Telegram and click Sync."}
          </p>
          {viewMode === "inbox" && (
            <Button
              variant="outline"
              onClick={handleSyncNow}
              className="text-xs border-[#30363d] text-[#f3f0ea] hover:bg-[#1a1e22]"
            >
              <RefreshCw className="w-3.5 h-3.5 mr-2" />
              Check for Messages
            </Button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3.5">
          {filteredItems.map((item) => {
            const rawText = String(item.payload?.raw_text || "");
            const detectedUrl = typeof item.payload?.detected_url === "string" ? item.payload.detected_url : undefined;
            const command = typeof item.payload?.command === "string" ? item.payload.command : undefined;

            return (
              <Card
                key={`${item.source}_${item.external_id}`}
                className="bg-[#16191c] border-[#252a2f] hover:border-[#353c43] transition-all"
              >
                <div className="p-4 flex flex-col md:flex-row md:items-center justify-between gap-4">
                  {/* Left Column: Content preview & metadata */}
                  <div className="space-y-2 flex-1 min-w-0">
                    {/* Header line: badges */}
                    <div className="flex items-center gap-2 flex-wrap text-xs">
                      <span className="px-2 py-0.5 rounded bg-[#202428] font-mono text-[11px] text-[#a0988c] uppercase font-semibold">
                        {item.source}
                      </span>
                      {item.seq != null && (
                        <span className="text-[#605a52] font-mono text-[11px]">#{item.seq}</span>
                      )}

                      {/* Status Badge */}
                      {item.review_status === "pending_review" && (
                        <span className="px-2 py-0.5 rounded bg-[#d98b48]/15 text-[#d98b48] border border-[#d98b48]/30 font-medium text-[11px]">
                          Waiting
                        </span>
                      )}
                      {item.review_status === "approved" && (
                        <span className="px-2 py-0.5 rounded bg-emerald-950/60 text-emerald-400 border border-emerald-800/40 font-medium text-[11px] flex items-center gap-1">
                          <Check className="w-3 h-3" /> Accepted
                        </span>
                      )}
                      {item.review_status === "rejected" && (
                        <span className="px-2 py-0.5 rounded bg-rose-950/60 text-rose-400 border border-rose-800/40 font-medium text-[11px] flex items-center gap-1">
                          <XCircle className="w-3 h-3" /> Rejected
                        </span>
                      )}

                      {/* Saved Tag */}
                      {item.converted_entity_type && (
                        <span className="px-2 py-0.5 rounded bg-blue-950/50 text-blue-400 border border-blue-800/40 text-[11px] font-medium flex items-center gap-1">
                          Saved as {item.converted_entity_type}
                        </span>
                      )}

                      {command && (
                        <span className="px-1.5 py-0.5 rounded bg-[#252b31] text-[#9098a0] font-mono text-[10px]">
                          {command}
                        </span>
                      )}

                      <span className="text-[#605a52] text-[11px] ml-auto flex items-center gap-1">
                        <Clock className="w-3 h-3" />
                        {new Date(item.created_at).toLocaleString()}
                      </span>
                    </div>

                    {/* Main Content text */}
                    <p className="text-xs text-[#f3f0ea] leading-relaxed line-clamp-3 font-mono bg-[#111315] p-2.5 rounded border border-[#1e2226]">
                      {rawText || "<empty payload text>"}
                    </p>

                    {/* Detected URL link if present — validated http(s) and opened via Rust IPC */}
                    {detectedUrl && /^https?:\/\//i.test(detectedUrl) && (
                      <div className="flex items-center gap-1.5 text-xs text-[#d98b48]">
                        <ExternalLink className="w-3.5 h-3.5 shrink-0" />
                        <button
                          type="button"
                          onClick={() => {
                            invoke("open_website_url", { url: detectedUrl }).catch((err) =>
                              setErrorMessage(`Could not open URL: ${String(err)}`)
                            );
                          }}
                          className="hover:underline truncate max-w-lg cursor-pointer bg-transparent border-0 p-0 text-left text-[#d98b48]"
                        >
                          {detectedUrl}
                        </button>
                      </div>
                    )}

                    {/* Notes & Tags summary */}
                    {(item.user_notes || item.user_tags) && (
                      <div className="flex items-center gap-3 pt-1 text-[11px] text-[#a0988c]">
                        {item.user_notes && (
                          <span className="truncate max-w-md">
                            <strong className="text-[#c0b8ac]">Note:</strong> {item.user_notes}
                          </span>
                        )}
                        {item.user_tags && (
                          <span className="flex items-center gap-1">
                            <Tag className="w-3 h-3 text-[#d98b48]" />
                            {item.user_tags}
                          </span>
                        )}
                      </div>
                    )}
                  </div>

                  {/* Right Column: Review & Save action buttons */}
                  <div className="flex items-center gap-2 shrink-0 md:self-center flex-wrap">
                    {item.review_status === "pending_review" && (
                      <>
                        <Button
                          variant="outline"
                          onClick={(e) => {
                            e.stopPropagation();
                            handleQuickApprove(item);
                          }}
                          disabled={isActionPending}
                          className="text-xs text-emerald-400 hover:text-emerald-300 hover:bg-emerald-950/40 border-emerald-900/50"
                        >
                          <Check className="w-3.5 h-3.5 mr-1" />
                          Accept
                        </Button>
                        <Button
                          variant="outline"
                          onClick={(e) => {
                            e.stopPropagation();
                            handleQuickReject(item);
                          }}
                          disabled={isActionPending}
                          className="text-xs text-rose-400 hover:text-rose-300 hover:bg-rose-950/40 border-rose-900/50"
                        >
                          <XCircle className="w-3.5 h-3.5 mr-1" />
                          Reject
                        </Button>
                      </>
                    )}
                    {item.review_status === "approved" && !item.converted_entity_id && (
                      <Button
                        variant="default"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleOpenConvertDirect(item);
                        }}
                        disabled={isActionPending}
                        className="text-xs bg-[#d98b48] hover:bg-[#c47a38] text-[#101214] font-semibold"
                      >
                        Save to Library
                        <ArrowRight className="w-3.5 h-3.5 ml-1" />
                      </Button>
                    )}
                    <Button
                      variant="default"
                      onClick={() => handleOpenReview(item)}
                      className="text-xs bg-[#24292e] hover:bg-[#30363d] text-[#f3f0ea] border border-[#353d45]"
                    >
                      Open
                      <ArrowRight className="w-3.5 h-3.5 ml-1.5" />
                    </Button>
                  </div>
                </div>
              </Card>
            );
          })}
        </div>
      )}
      </>
      )}

      {/* Review & Conversion Modal */}
      {reviewItem && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-[#16191c] border border-[#2b3137] rounded-xl max-w-2xl w-full max-h-[90vh] flex flex-col shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150">
            {/* Modal Header */}
            <div className="px-5 py-4 border-b border-[#252b31] flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Inbox className="w-4 h-4 text-[#d98b48]" />
                <h3 className="text-sm font-bold text-[#f3f0ea]">
                  {isConverting ? "Save to Library" : "Message Details"}
                </h3>
              </div>
              <button
                onClick={() => setReviewItem(null)}
                className="text-[#a0988c] hover:text-[#f3f0ea] text-sm p-1 rounded hover:bg-[#20252a]"
              >
                ✕
              </button>
            </div>

            {/* Modal Body */}
            <div className="p-5 overflow-y-auto space-y-4 flex-1 text-xs">
              {conversionError && (
                <div className="p-3 rounded bg-rose-950/60 border border-rose-800 text-rose-300">
                  {conversionError}
                </div>
              )}

              {/* Raw Payload Preview Box */}
              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-[#a0988c] text-[11px]">
                  <span>Message ({reviewItem.source})</span>
                  <button
                    onClick={() => handleCopyText(String(reviewItem.payload?.raw_text || ""))}
                    className="flex items-center gap-1 hover:text-[#f3f0ea]"
                  >
                    {copiedText ? <Check className="w-3 h-3 text-emerald-400" /> : <Copy className="w-3 h-3" />}
                    {copiedText ? "Copied" : "Copy"}
                  </button>
                </div>
                <div className="bg-[#101214] p-3 rounded-lg border border-[#202428] font-mono whitespace-pre-wrap max-h-40 overflow-y-auto text-[#e2ded6]">
                  {String(reviewItem.payload?.raw_text || "<empty message>")}
                </div>
              </div>

              {/* Metadata Fields */}
              <div className="grid grid-cols-2 gap-3 text-[11px] bg-[#121517] p-3 rounded border border-[#202428]">
                <div>
                  <span className="text-[#a0988c]">Received:</span>
                  <p className="font-semibold">{new Date(reviewItem.created_at).toLocaleString()}</p>
                </div>
                <div>
                  <span className="text-[#a0988c]">Status:</span>
                  <p className="font-semibold text-[#d98b48]">
                    {reviewItem.review_status === "pending_review"
                      ? "Waiting"
                      : reviewItem.review_status === "approved"
                      ? "Accepted"
                      : "Rejected"}
                  </p>
                </div>
                {reviewItem.payload?.detected_url && (
                  <div className="col-span-2 truncate">
                    <span className="text-[#a0988c]">Link:</span>
                    <p className="text-[#d98b48] truncate">{String(reviewItem.payload.detected_url)}</p>
                  </div>
                )}
                {reviewItem.converted_entity_id && (
                  <div className="col-span-2">
                    <span className="text-[#a0988c]">Saved in Library:</span>
                    <p className="text-blue-400 font-mono font-medium">
                      {String(reviewItem.converted_entity_type)}
                    </p>
                  </div>
                )}
              </div>

              {/* Edit Notes & Tags */}
              <div className="space-y-3">
                <div>
                  <label className="block text-[#a0988c] text-[11px] mb-1 font-medium">
                    Notes
                  </label>
                  <textarea
                    rows={2}
                    value={editingNotes}
                    onChange={(e) => setEditingNotes(e.target.value)}
                    placeholder="Add a note about this message..."
                    className="w-full bg-[#101214] border border-[#252b31] rounded-lg p-2 text-xs text-[#f3f0ea] focus:border-[#d98b48] focus:outline-none"
                  />
                </div>

                <div>
                  <label className="block text-[#a0988c] text-[11px] mb-1 font-medium">
                    Tags (comma-separated)
                  </label>
                  <div className="flex items-center gap-2">
                    <input
                      type="text"
                      value={editingTags}
                      onChange={(e) => setEditingTags(e.target.value)}
                      placeholder="e.g. work, watch-later, ideas"
                      className="flex-1 bg-[#101214] border border-[#252b31] rounded-lg px-2.5 py-1.5 text-xs text-[#f3f0ea] focus:border-[#d98b48] focus:outline-none"
                    />
                    <Button
                      variant="outline"
                      onClick={handleSaveNotesAndTags}
                      disabled={isActionPending}
                      className="text-xs border-[#30363d] text-[#f3f0ea] hover:bg-[#1a1e22]"
                    >
                      Save Notes
                    </Button>
                  </div>
                </div>
              </div>

              {/* Conversion Step */}
              {isConverting && (
                <div className="space-y-4 border-t border-[#252b31] pt-4 animate-in fade-in duration-150">
                  <h4 className="font-semibold text-xs text-[#d98b48] uppercase tracking-wider">
                    Choose where to save
                  </h4>

                  {/* Entity Type Picker */}
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                    {(Object.keys(ENTITY_CONFIG) as EntityType[]).map((type) => {
                      const cfg = ENTITY_CONFIG[type];
                      const Icon = cfg.icon;
                      const isSelected = selectedEntityType === type;

                      return (
                        <button
                          key={type}
                          type="button"
                          onClick={() => {
                            setSelectedEntityType(type);
                            initEntityForm(
                              type,
                              String(reviewItem.payload?.raw_text || ""),
                              typeof reviewItem.payload?.detected_url === "string" ? reviewItem.payload.detected_url : undefined
                            );
                          }}
                          className={`p-2.5 rounded-lg border text-left flex flex-col gap-1 transition-all ${
                            isSelected
                              ? "bg-[#d98b48]/15 border-[#d98b48] text-[#f3f0ea]"
                              : "bg-[#111315] border-[#252b31] text-[#a0988c] hover:bg-[#1a1e22]"
                          }`}
                        >
                          <Icon className={`w-4 h-4 ${isSelected ? "text-[#d98b48]" : "text-[#706a62]"}`} />
                          <span className="font-semibold text-[11px]">{cfg.label}</span>
                        </button>
                      );
                    })}
                  </div>

                  {/* Dynamic Form per Entity Type */}
                  <div className="bg-[#121517] p-3.5 rounded-lg border border-[#252b31] space-y-3">
                    <div className="text-[11px] text-[#a0988c] font-medium border-b border-[#20252a] pb-1.5">
                      {ENTITY_CONFIG[selectedEntityType].description}
                    </div>

                    {/* Form Fields: Website */}
                    {selectedEntityType === "website" && (
                      <>
                        <div>
                          <label className="block text-[11px] text-[#a0988c] mb-1">Target URL *</label>
                          <input
                            type="url"
                            required
                            value={entityFormData.url || ""}
                            onChange={(e) =>
                              setEntityFormData({ ...entityFormData, url: e.target.value })
                            }
                            className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                          />
                        </div>
                        <div>
                          <label className="block text-[11px] text-[#a0988c] mb-1">Title *</label>
                          <input
                            type="text"
                            required
                            value={entityFormData.title || ""}
                            onChange={(e) =>
                              setEntityFormData({ ...entityFormData, title: e.target.value })
                            }
                            className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                          />
                        </div>
                      </>
                    )}

                    {/* Form Fields: Project */}
                    {selectedEntityType === "project" && (
                      <>
                        <div>
                          <label className="block text-[11px] text-[#a0988c] mb-1">Project Title *</label>
                          <input
                            type="text"
                            required
                            value={entityFormData.title || ""}
                            onChange={(e) =>
                              setEntityFormData({ ...entityFormData, title: e.target.value })
                            }
                            className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                          />
                        </div>
                        <div className="grid grid-cols-2 gap-2">
                          <div>
                            <label className="block text-[11px] text-[#a0988c] mb-1">Category</label>
                            <select
                              value={entityFormData.category || "software"}
                              onChange={(e) =>
                                setEntityFormData({ ...entityFormData, category: e.target.value })
                              }
                              className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                            >
                              <option value="software">Software</option>
                              <option value="tool">Tool</option>
                              <option value="library">Library</option>
                              <option value="infra">Infra</option>
                              <option value="research">Research</option>
                              <option value="personal">Personal</option>
                            </select>
                          </div>
                          <div>
                            <label className="block text-[11px] text-[#a0988c] mb-1">Status</label>
                            <select
                              value={entityFormData.status || "current"}
                              onChange={(e) =>
                                setEntityFormData({ ...entityFormData, status: e.target.value })
                              }
                              className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                            >
                              <option value="current">Current</option>
                              <option value="future">Future</option>
                              <option value="paused">Paused</option>
                              <option value="completed">Completed</option>
                            </select>
                          </div>
                        </div>
                      </>
                    )}

                    {/* Form Fields: Idea */}
                    {selectedEntityType === "idea" && (
                      <>
                        <div>
                          <label className="block text-[11px] text-[#a0988c] mb-1">Idea Title (optional)</label>
                          <input
                            type="text"
                            value={entityFormData.title || ""}
                            onChange={(e) =>
                              setEntityFormData({ ...entityFormData, title: e.target.value })
                            }
                            className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                          />
                        </div>
                        <div>
                          <label className="block text-[11px] text-[#a0988c] mb-1">Raw Input *</label>
                          <textarea
                            rows={3}
                            required
                            value={entityFormData.raw_input || ""}
                            onChange={(e) =>
                              setEntityFormData({ ...entityFormData, raw_input: e.target.value })
                            }
                            className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                          />
                        </div>
                      </>
                    )}

                    {/* Form Fields: Game, Movie, Series, Anime, Book */}
                    {["game", "movie", "series", "anime", "book"].includes(selectedEntityType) && (
                      <>
                        <div>
                          <label className="block text-[11px] text-[#a0988c] mb-1">Title *</label>
                          <input
                            type="text"
                            required
                            value={entityFormData.title || ""}
                            onChange={(e) =>
                              setEntityFormData({ ...entityFormData, title: e.target.value })
                            }
                            className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                          />
                        </div>
                        {selectedEntityType === "book" && (
                          <div>
                            <label className="block text-[11px] text-[#a0988c] mb-1">Author(s) *</label>
                            <input
                              type="text"
                              required
                              value={entityFormData.authors || "Unknown"}
                              onChange={(e) =>
                                setEntityFormData({ ...entityFormData, authors: e.target.value })
                              }
                              className="w-full bg-[#101214] border border-[#252b31] rounded p-1.5 text-xs text-[#f3f0ea]"
                            />
                          </div>
                        )}
                      </>
                    )}
                  </div>
                </div>
              )}
            </div>

            {/* Modal Footer / Actions */}
            <div className="px-5 py-3.5 border-t border-[#252b31] bg-[#111315] flex items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                {/* Reject Button: Available for pending or accepted (unsaved) messages */}
                {reviewItem.review_status !== "rejected" && !reviewItem.converted_entity_id && (
                  <Button
                    variant="outline"
                    onClick={() => handleReviewDecision("rejected")}
                    disabled={isActionPending}
                    className="text-xs text-rose-400 hover:text-rose-300 hover:bg-rose-950/40 border-rose-900/50"
                  >
                    <XCircle className="w-3.5 h-3.5 mr-1.5" />
                    Reject
                  </Button>
                )}
                {reviewItem.review_status === "rejected" && (
                  <Button
                    variant="outline"
                    onClick={() => handleReviewDecision("approved")}
                    disabled={isActionPending}
                    className="text-xs text-emerald-400 hover:text-emerald-300 hover:bg-emerald-950/40 border-emerald-900/50"
                  >
                    <Check className="w-3.5 h-3.5 mr-1.5" />
                    Accept Again
                  </Button>
                )}
              </div>

              <div className="flex items-center gap-2">
                {!isConverting ? (
                  <>
                    {reviewItem.review_status === "pending_review" && (
                      <Button
                        variant="outline"
                        onClick={() => handleReviewDecision("approved")}
                        disabled={isActionPending}
                        className="text-xs text-emerald-400 hover:text-emerald-300 hover:bg-emerald-950/40 border-emerald-900/50"
                      >
                        <Check className="w-3.5 h-3.5 mr-1.5" />
                        Accept
                      </Button>
                    )}

                    <Button
                      variant="default"
                      onClick={() => setIsConverting(true)}
                      disabled={isActionPending || reviewItem.review_status !== "approved" || !!reviewItem.converted_entity_id}
                      title={
                        reviewItem.review_status !== "approved"
                          ? "Accept this message before saving to library"
                          : reviewItem.converted_entity_id
                          ? "Already saved to library"
                          : "Save this message to your library"
                      }
                      className="text-xs bg-[#d98b48] hover:bg-[#c47a38] text-[#101214] font-semibold disabled:opacity-40"
                    >
                      {reviewItem.converted_entity_id
                        ? "Already Saved"
                        : "Save to Library"}
                      <ArrowRight className="w-3.5 h-3.5 ml-1.5" />
                    </Button>
                  </>
                ) : (
                  <>
                    <Button
                      variant="outline"
                      onClick={() => setIsConverting(false)}
                      disabled={isActionPending}
                      className="text-xs border-[#30363d] text-[#a0988c]"
                    >
                      Back
                    </Button>
                    <Button
                      variant="default"
                      onClick={handleConvertSubmit}
                      disabled={isActionPending}
                      className="text-xs bg-[#d98b48] hover:bg-[#c47a38] text-[#101214] font-semibold flex items-center gap-1.5"
                    >
                      {isActionPending ? (
                        <>
                          <RefreshCw className="w-3 h-3 animate-spin" />
                          Saving...
                        </>
                      ) : (
                        <>
                          <Check className="w-3.5 h-3.5" />
                          Save
                        </>
                      )}
                    </Button>
                  </>
                )}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Conflict Review Modal */}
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
