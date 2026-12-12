import React, { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowRight,
  Check,
  Copy,
  Inbox,
  RefreshCw,
  XCircle,
} from "lucide-react";
import {
  ConvertCaptureResult,
  EntityType,
  ReviewStatus,
  SyncInboxItem,
} from "../../types/inbox";
import { Button } from "../ui/Button";
import { useEscapeKey } from "../../hooks/useEscapeKey";
import {
  buildDefaultEntityData,
  ENTITY_CONFIG,
  inferDefaultEntityType,
} from "../../lib/inboxConversion";

interface CaptureReviewModalProps {
  item: SyncInboxItem;
  initialConverting?: boolean;
  onClose: () => void;
  onUpdated: (updatedItem: SyncInboxItem, successMessage: string) => Promise<void>;
  onConverted: (successMessage: string) => Promise<void>;
  onError: (msg: string) => void;
}

export function CaptureReviewModal({
  item,
  initialConverting = false,
  onClose,
  onUpdated,
  onConverted,
  onError,
}: CaptureReviewModalProps) {
  const rawText = String(item.payload?.raw_text || "").trim();
  const command = String(item.payload?.command || "");
  const detectedUrl =
    typeof item.payload?.detected_url === "string" ? item.payload.detected_url : undefined;

  const [reviewItem, setReviewItem] = useState<SyncInboxItem>(item);
  const [editingNotes, setEditingNotes] = useState<string>(item.user_notes || "");
  const [editingTags, setEditingTags] = useState<string>(item.user_tags || "");
  const [isConverting, setIsConverting] = useState<boolean>(initialConverting);
  const [selectedEntityType, setSelectedEntityType] = useState<EntityType>(() =>
    inferDefaultEntityType(command, detectedUrl)
  );
  const [entityFormData, setEntityFormData] = useState<Record<string, any>>(() =>
    buildDefaultEntityData(inferDefaultEntityType(command, detectedUrl), rawText, detectedUrl)
  );
  const [conversionError, setConversionError] = useState<string | null>(null);
  const [copiedText, setCopiedText] = useState<boolean>(false);
  const [isActionPending, setIsActionPending] = useState<boolean>(false);

  useEscapeKey(true, onClose);

  useEffect(() => {
    setReviewItem(item);
    setEditingNotes(item.user_notes || "");
    setEditingTags(item.user_tags || "");
    setIsConverting(initialConverting);
    setConversionError(null);
    const defaultType = inferDefaultEntityType(command, detectedUrl);
    setSelectedEntityType(defaultType);
    setEntityFormData(buildDefaultEntityData(defaultType, rawText, detectedUrl));
  }, [item.source, item.external_id, initialConverting]);

  const handleCopyText = (text: string) => {
    navigator.clipboard.writeText(text);
    setCopiedText(true);
    setTimeout(() => setCopiedText(false), 2000);
  };

  const handleSaveNotesAndTags = async () => {
    setIsActionPending(true);
    try {
      await invoke("update_sync_inbox_item", {
        source: reviewItem.source,
        externalId: reviewItem.external_id,
        reviewStatus: reviewItem.review_status,
        userNotes: editingNotes.trim(),
        userTags: editingTags.trim(),
      });
      const updated: SyncInboxItem = {
        ...reviewItem,
        user_notes: editingNotes.trim() || null,
        user_tags: editingTags.trim() || null,
      };
      setReviewItem(updated);
      await onUpdated(updated, "Notes saved.");
    } catch (err) {
      onError(`Could not save notes: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  const handleReviewDecision = async (status: ReviewStatus) => {
    setIsActionPending(true);
    try {
      await invoke("update_sync_inbox_item", {
        source: reviewItem.source,
        externalId: reviewItem.external_id,
        reviewStatus: status,
        userNotes: editingNotes.trim(),
        userTags: editingTags.trim(),
      });
      const updated: SyncInboxItem = {
        ...reviewItem,
        review_status: status,
        user_notes: editingNotes.trim() || null,
        user_tags: editingTags.trim() || null,
      };
      setReviewItem(updated);
      await onUpdated(
        updated,
        status === "approved"
          ? "Message accepted and moved to History."
          : "Message rejected and moved to History."
      );
    } catch (err) {
      onError(`Could not update message: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  const handleConvertSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

    if (reviewItem.review_status !== "approved") {
      setConversionError(
        `Capture must be approved before conversion (current status: ${reviewItem.review_status}).`
      );
      return;
    }

    if (reviewItem.converted_entity_id) {
      setConversionError(
        "This capture has already been converted (duplicate conversion prevented)."
      );
      return;
    }

    setIsActionPending(true);
    setConversionError(null);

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

      await onConverted(`Saved to library (${res.entity_type}).`);
    } catch (err) {
      setConversionError(`Could not save: ${String(err)}`);
    } finally {
      setIsActionPending(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      onClick={onClose}
      className="fixed inset-0 z-50 bg-slate-950/45 backdrop-blur-md flex items-center justify-center p-4"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="bg-[var(--color-surface)] border border-[var(--color-rule)] rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col spatial-modal overflow-hidden animate-in fade-in zoom-in-95 duration-150"
      >
        {/* Modal Header */}
        <div className="px-5 py-4 border-b border-[var(--color-rule-subtle)] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Inbox className="w-4 h-4 text-[var(--color-accent)]" />
            <h3 className="text-sm font-bold text-[var(--color-ink)]">
              {isConverting ? "Save to Library" : "Message Details"}
            </h3>
          </div>
          <button
            onClick={onClose}
            className="text-[var(--color-ink-2)] hover:text-[var(--color-ink)] text-sm p-1 rounded hover:bg-[var(--color-paper-2)]"
          >
            ✕
          </button>
        </div>

        {/* Modal Body */}
        <div className="p-5 overflow-y-auto space-y-4 flex-1 text-xs">
          {conversionError && (
            <div className="p-3 rounded bg-[var(--color-danger-soft)] border border-[var(--color-danger)] text-[var(--color-danger)]">
              {conversionError}
            </div>
          )}

          {/* Raw Payload Preview Box */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-[var(--color-ink-2)] text-[11px]">
              <span>Message ({reviewItem.source})</span>
              <button
                onClick={() => handleCopyText(String(reviewItem.payload?.raw_text || ""))}
                className="flex items-center gap-1 hover:text-[var(--color-ink)]"
              >
                {copiedText ? (
                  <Check className="w-3 h-3 text-[var(--color-ok)]" />
                ) : (
                  <Copy className="w-3 h-3" />
                )}
                {copiedText ? "Copied" : "Copy"}
              </button>
            </div>
            <div className="bg-[var(--color-paper)] p-3 rounded-xl border border-[var(--color-rule-subtle)] font-mono whitespace-pre-wrap max-h-40 overflow-y-auto text-[var(--color-ink)]">
              {String(reviewItem.payload?.raw_text || "<empty message>")}
            </div>
          </div>

          {/* Metadata Fields */}
          <div className="grid grid-cols-2 gap-3 text-[11px] bg-[var(--color-paper-2)] p-3 rounded border border-[var(--color-rule-subtle)]">
            <div>
              <span className="text-[var(--color-ink-2)]">Received:</span>
              <p className="font-semibold">{new Date(reviewItem.created_at).toLocaleString()}</p>
            </div>
            <div>
              <span className="text-[var(--color-ink-2)]">Status:</span>
              <p className="font-semibold text-[var(--color-accent)]">
                {reviewItem.review_status === "pending_review"
                  ? "Waiting"
                  : reviewItem.review_status === "approved"
                  ? "Accepted"
                  : "Rejected"}
              </p>
            </div>
            {reviewItem.payload?.detected_url && (
              <div className="col-span-2 truncate">
                <span className="text-[var(--color-ink-2)]">Link:</span>
                <p className="text-[var(--color-accent)] truncate">
                  {String(reviewItem.payload.detected_url)}
                </p>
              </div>
            )}
            {reviewItem.converted_entity_id && (
              <div className="col-span-2">
                <span className="text-[var(--color-ink-2)]">Saved in Library:</span>
                <p className="text-[var(--color-info)] font-mono font-medium">
                  {String(reviewItem.converted_entity_type)}
                </p>
              </div>
            )}
          </div>

          {/* Edit Notes & Tags */}
          <div className="space-y-3">
            <div>
              <label className="block text-[var(--color-ink-2)] text-[11px] mb-1 font-medium">
                Notes
              </label>
              <textarea
                rows={2}
                value={editingNotes}
                onChange={(e) => setEditingNotes(e.target.value)}
                placeholder="Add a note about this message..."
                className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl p-2 text-xs text-[var(--color-ink)] focus:border-[var(--color-accent)] focus:outline-none"
              />
            </div>

            <div>
              <label className="block text-[var(--color-ink-2)] text-[11px] mb-1 font-medium">
                Tags (comma-separated)
              </label>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={editingTags}
                  onChange={(e) => setEditingTags(e.target.value)}
                  placeholder="e.g. work, watch-later, ideas"
                  className="flex-1 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] focus:border-[var(--color-accent)] focus:outline-none"
                />
                <Button
                  variant="outline"
                  onClick={handleSaveNotesAndTags}
                  disabled={isActionPending}
                  className="text-xs border-[var(--color-rule-subtle)] text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]"
                >
                  Save Notes
                </Button>
              </div>
            </div>
          </div>

          {/* Conversion Step */}
          {isConverting && (
            <div className="space-y-4 border-t border-[var(--color-rule-subtle)] pt-4 animate-in fade-in duration-150">
              <h4 className="font-semibold text-xs text-[var(--color-accent)] ">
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
                        setEntityFormData(
                          buildDefaultEntityData(type, rawText, detectedUrl)
                        );
                      }}
                      className={`p-2.5 rounded-xl border text-left flex flex-col gap-1 transition-colors ${
                        isSelected
                          ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)] text-[var(--color-ink)]"
                          : "bg-[var(--color-paper-2)] border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:bg-[var(--color-paper-2)]"
                      }`}
                    >
                      <Icon
                        className={`w-4 h-4 ${
                          isSelected ? "text-[var(--color-accent)]" : "text-[var(--color-muted)]"
                        }`}
                      />
                      <span className="font-semibold text-[11px]">{cfg.label}</span>
                    </button>
                  );
                })}
              </div>

              {/* Dynamic Form per Entity Type */}
              <div className="bg-[var(--color-paper-2)] p-3.5 rounded-xl border border-[var(--color-rule-subtle)] space-y-3">
                <div className="text-[11px] text-[var(--color-ink-2)] font-medium border-b border-[var(--color-rule-subtle)] pb-1.5">
                  {ENTITY_CONFIG[selectedEntityType].description}
                </div>

                {selectedEntityType === "website" && (
                  <>
                    <div>
                      <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                        Target URL *
                      </label>
                      <input
                        type="url"
                        required
                        value={entityFormData.url || ""}
                        onChange={(e) =>
                          setEntityFormData({ ...entityFormData, url: e.target.value })
                        }
                        className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
                      />
                    </div>
                    <div>
                      <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                        Title *
                      </label>
                      <input
                        type="text"
                        required
                        value={entityFormData.title || ""}
                        onChange={(e) =>
                          setEntityFormData({ ...entityFormData, title: e.target.value })
                        }
                        className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
                      />
                    </div>
                  </>
                )}

                {selectedEntityType === "project" && (
                  <>
                    <div>
                      <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                        Project Title *
                      </label>
                      <input
                        type="text"
                        required
                        value={entityFormData.title || ""}
                        onChange={(e) =>
                          setEntityFormData({ ...entityFormData, title: e.target.value })
                        }
                        className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
                      />
                    </div>
                    <div className="grid grid-cols-2 gap-2">
                      <div>
                        <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                          Category
                        </label>
                        <select
                          value={entityFormData.category || "software"}
                          onChange={(e) =>
                            setEntityFormData({ ...entityFormData, category: e.target.value })
                          }
                          className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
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
                        <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                          Status
                        </label>
                        <select
                          value={entityFormData.status || "current"}
                          onChange={(e) =>
                            setEntityFormData({ ...entityFormData, status: e.target.value })
                          }
                          className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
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

                {selectedEntityType === "idea" && (
                  <>
                    <div>
                      <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                        Idea Title (optional)
                      </label>
                      <input
                        type="text"
                        value={entityFormData.title || ""}
                        onChange={(e) =>
                          setEntityFormData({ ...entityFormData, title: e.target.value })
                        }
                        className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
                      />
                    </div>
                    <div>
                      <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                        Raw Input *
                      </label>
                      <textarea
                        rows={3}
                        required
                        value={entityFormData.raw_input || ""}
                        onChange={(e) =>
                          setEntityFormData({ ...entityFormData, raw_input: e.target.value })
                        }
                        className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
                      />
                    </div>
                  </>
                )}

                {["game", "movie", "series", "anime", "book"].includes(selectedEntityType) && (
                  <>
                    <div>
                      <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                        Title *
                      </label>
                      <input
                        type="text"
                        required
                        value={entityFormData.title || ""}
                        onChange={(e) =>
                          setEntityFormData({ ...entityFormData, title: e.target.value })
                        }
                        className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
                      />
                    </div>
                    {selectedEntityType === "book" && (
                      <div>
                        <label className="block text-[11px] text-[var(--color-ink-2)] mb-1">
                          Author(s) *
                        </label>
                        <input
                          type="text"
                          required
                          value={entityFormData.authors || "Unknown"}
                          onChange={(e) =>
                            setEntityFormData({ ...entityFormData, authors: e.target.value })
                          }
                          className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded p-1.5 text-xs text-[var(--color-ink)]"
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
        <div className="px-5 py-3.5 border-t border-[var(--color-rule-subtle)] bg-[var(--color-paper-2)] flex items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            {reviewItem.review_status !== "rejected" && !reviewItem.converted_entity_id && (
              <Button
                variant="outline"
                onClick={() => handleReviewDecision("rejected")}
                disabled={isActionPending}
                className="text-xs text-[var(--color-danger)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] border-[var(--color-danger)]"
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
                className="text-xs text-[var(--color-ok)] hover:text-[var(--color-ok)] hover:bg-[var(--color-ok-soft)] border-[var(--color-ok)]"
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
                    className="text-xs text-[var(--color-ok)] hover:text-[var(--color-ok)] hover:bg-[var(--color-ok-soft)] border-[var(--color-ok)]"
                  >
                    <Check className="w-3.5 h-3.5 mr-1.5" />
                    Accept
                  </Button>
                )}

                <Button
                  variant="default"
                  onClick={() => setIsConverting(true)}
                  disabled={
                    isActionPending ||
                    reviewItem.review_status !== "approved" ||
                    !!reviewItem.converted_entity_id
                  }
                  title={
                    reviewItem.review_status !== "approved"
                      ? "Accept this message before saving to library"
                      : reviewItem.converted_entity_id
                      ? "Already saved to library"
                      : "Save this message to your library"
                  }
                  className="text-xs bg-[var(--color-accent)] hover:bg-[var(--color-accent-hover)] text-[var(--color-accent-ink)] font-semibold disabled:opacity-40"
                >
                  {reviewItem.converted_entity_id ? "Already Saved" : "Save to Library"}
                  <ArrowRight className="w-3.5 h-3.5 ml-1.5" />
                </Button>
              </>
            ) : (
              <>
                <Button
                  variant="outline"
                  onClick={() => setIsConverting(false)}
                  disabled={isActionPending}
                  className="text-xs border-[var(--color-rule-subtle)] text-[var(--color-ink-2)]"
                >
                  Back
                </Button>
                <Button
                  variant="default"
                  onClick={handleConvertSubmit}
                  disabled={isActionPending}
                  className="text-xs bg-[var(--color-accent)] hover:bg-[var(--color-accent-hover)] text-[var(--color-accent-ink)] font-semibold flex items-center gap-1.5"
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
  );
}
