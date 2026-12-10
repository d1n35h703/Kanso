import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowRight,
  Check,
  Clock,
  ExternalLink,
  FolderInput,
  Sparkles,
  Tag,
  XCircle,
} from "lucide-react";
import { AiInboxSuggestion, EntityType, SyncInboxItem } from "../../types/inbox";
import { Card } from "../ui/Card";
import { Button } from "../ui/Button";
import {
  ENTITY_CONFIG,
  extractSuggestionCandidates,
  inferDefaultEntityType,
} from "../../lib/inboxConversion";

const ALL_CATEGORIES: EntityType[] = [
  "movie",
  "series",
  "anime",
  "book",
  "game",
  "website",
  "idea",
  "project",
];

interface InboxItemCardProps {
  item: SyncInboxItem;
  isActionPending: boolean;
  onQuickDecision: (item: SyncInboxItem, status: "approved" | "rejected") => void;
  onQuickSaveSuggestion: (
    item: SyncInboxItem,
    entityType: EntityType,
    suggestion: AiInboxSuggestion
  ) => void;
  onQuickSaveToCategory?: (item: SyncInboxItem, entityType: EntityType) => void;
  onOpenConvertDirect: (item: SyncInboxItem) => void;
  onOpenReview: (item: SyncInboxItem) => void;
  onError: (msg: string) => void;
}

export function InboxItemCard({
  item,
  isActionPending,
  onQuickDecision,
  onQuickSaveSuggestion,
  onQuickSaveToCategory,
  onOpenConvertDirect,
  onOpenReview,
  onError,
}: InboxItemCardProps) {
  const rawText = String(item.payload?.raw_text || "");
  const detectedUrl =
    typeof item.payload?.detected_url === "string" ? item.payload.detected_url : undefined;
  const command =
    typeof item.payload?.command === "string" ? item.payload.command : undefined;
  const suggestion =
    item.review_status === "pending_review" && item.payload?.ai_suggestion
      ? (item.payload.ai_suggestion as AiInboxSuggestion)
      : null;
  const suggestionCandidates = suggestion ? extractSuggestionCandidates(suggestion) : [];

  const defaultCategory: EntityType =
    suggestion && suggestion.entity_type in ENTITY_CONFIG
      ? (suggestion.entity_type as EntityType)
      : inferDefaultEntityType(command, detectedUrl);

  const [selectedCategory, setSelectedCategory] = useState<EntityType>(defaultCategory);

  return (
    <Card className="bg-[var(--color-surface)] border-[var(--color-rule-subtle)] hover:border-[var(--color-ink)] transition-colors">
      <div className="p-4 flex flex-col md:flex-row md:items-center justify-between gap-4">
        {/* Left Column: Content preview & metadata (clickable to open details) */}
        <div
          onClick={() => onOpenReview(item)}
          className="space-y-2 flex-1 min-w-0 cursor-pointer"
        >
          {/* Header line: badges */}
          <div className="flex items-center gap-2 flex-wrap text-xs">
            <span className="px-2 py-0.5 rounded bg-[var(--color-paper-2)] font-mono text-[11px] text-[var(--color-ink-2)] uppercase font-semibold">
              {item.source}
            </span>
            {item.seq != null && (
              <span className="text-[var(--color-muted)] font-mono text-[11px]">#{item.seq}</span>
            )}

            {item.review_status === "pending_review" && (
              <span className="px-2 py-0.5 rounded bg-[var(--color-accent-soft)] text-[var(--color-accent)] border border-[var(--color-accent)] font-medium text-[11px]">
                Waiting
              </span>
            )}
            {item.review_status === "approved" && (
              <span className="px-2 py-0.5 rounded bg-[var(--color-ok-soft)] text-[var(--color-ok)] border border-[var(--color-ok)] font-medium text-[11px] flex items-center gap-1">
                <Check className="w-3 h-3" /> Accepted
              </span>
            )}
            {item.review_status === "rejected" && (
              <span className="px-2 py-0.5 rounded bg-[var(--color-danger-soft)] text-[var(--color-danger)] border border-[var(--color-danger)] font-medium text-[11px] flex items-center gap-1">
                <XCircle className="w-3 h-3" /> Rejected
              </span>
            )}

            {item.converted_entity_type && (
              <span className="px-2 py-0.5 rounded bg-[var(--color-info-soft)] text-[var(--color-info)] border border-[var(--color-info)] text-[11px] font-medium flex items-center gap-1">
                Saved as {item.converted_entity_type}
              </span>
            )}

            {command && (
              <span className="px-1.5 py-0.5 rounded bg-[var(--color-paper-2)] text-[var(--color-ink-2)] font-mono text-[10px]">
                {command}
              </span>
            )}

            <span className="text-[var(--color-muted)] text-[11px] ml-auto flex items-center gap-1">
              <Clock className="w-3 h-3" />
              {new Date(item.created_at).toLocaleString()}
            </span>
          </div>

          {/* Main Content text */}
          <p className="text-xs text-[var(--color-ink)] leading-relaxed line-clamp-3 font-mono bg-[var(--color-paper-2)] p-2.5 rounded border border-[var(--color-rule-subtle)]">
            {rawText || "<empty payload text>"}
          </p>

          {/* Detected URL link if present — validated http(s) and opened via Rust IPC */}
          {detectedUrl && /^https?:\/\//i.test(detectedUrl) && (
            <div className="flex items-center gap-1.5 text-xs text-[var(--color-accent)]">
              <ExternalLink className="w-3.5 h-3.5 shrink-0" />
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  invoke("open_website_url", { url: detectedUrl }).catch((err) =>
                    onError(`Could not open URL: ${String(err)}`)
                  );
                }}
                className="hover:underline truncate max-w-lg cursor-pointer bg-transparent border-0 p-0 text-left text-[var(--color-accent)]"
              >
                {detectedUrl}
              </button>
            </div>
          )}

          {/* AI Suggestion Strip for unsure waiting messages */}
          {suggestion && (
            <div className="p-2.5 rounded-xl bg-[var(--color-accent-soft)] border border-[var(--color-accent)] space-y-2 text-[11px]">
              <div className="flex items-start gap-2 text-[var(--color-ink)]">
                <Sparkles className="w-3.5 h-3.5 shrink-0 mt-0.5 text-[var(--color-accent)]" />
                <div>
                  <span className="font-semibold text-[var(--color-ink)]">
                    AI needs your confirmation:{" "}
                  </span>
                  <span>{suggestion.reason}</span>
                </div>
              </div>
              {suggestionCandidates.length > 0 && (
                <div className="flex items-center gap-1.5 flex-wrap pl-5">
                  {suggestionCandidates.map((cand) => (
                    <button
                      key={cand}
                      type="button"
                      disabled={isActionPending}
                      onClick={(e) => {
                        e.stopPropagation();
                        onQuickSaveSuggestion(item, cand, suggestion);
                      }}
                      className="px-2.5 py-1 rounded-md bg-[var(--color-accent)] hover:bg-[var(--color-accent-hover)] text-[var(--color-accent-ink)] font-semibold text-[11px] transition-colors disabled:opacity-50"
                    >
                      Save as {ENTITY_CONFIG[cand].label}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {/* Direct Category Assignment Bar (for any unsaved waiting or accepted message) */}
          {onQuickSaveToCategory && !item.converted_entity_id && item.review_status !== "rejected" && (
            <div
              onClick={(e) => e.stopPropagation()}
              className="flex items-center gap-2 flex-wrap pt-1"
            >
              <span className="text-[11px] font-medium text-[var(--color-muted)] flex items-center gap-1">
                <FolderInput className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                Send to:
              </span>
              <select
                aria-label="Target category"
                value={selectedCategory}
                onChange={(e) => setSelectedCategory(e.target.value as EntityType)}
                disabled={isActionPending}
                className="h-7 rounded-xl bg-[var(--color-paper-2)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none px-2.5 text-xs text-[var(--color-ink)] font-medium cursor-pointer"
              >
                {ALL_CATEGORIES.map((cat) => (
                  <option key={cat} value={cat}>
                    {ENTITY_CONFIG[cat].label}
                  </option>
                ))}
              </select>
              <Button
                type="button"
                size="sm"
                variant="accent"
                disabled={isActionPending}
                onClick={(e) => {
                  e.stopPropagation();
                  onQuickSaveToCategory(item, selectedCategory);
                }}
                className="h-7 px-3 text-[11px]"
              >
                Add to {ENTITY_CONFIG[selectedCategory].label}
              </Button>
            </div>
          )}

          {/* Notes & Tags summary */}
          {(item.user_notes || item.user_tags) && (
            <div className="flex items-center gap-3 pt-1 text-[11px] text-[var(--color-ink-2)]">
              {item.user_notes && (
                <span className="truncate max-w-md">
                  <strong className="text-[var(--color-ink)]">Note:</strong> {item.user_notes}
                </span>
              )}
              {item.user_tags && (
                <span className="flex items-center gap-1">
                  <Tag className="w-3 h-3 text-[var(--color-accent)]" />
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
                  onQuickDecision(item, "approved");
                }}
                disabled={isActionPending}
                className="text-xs text-[var(--color-ok)] hover:text-[var(--color-ok)] hover:bg-[var(--color-ok-soft)] border-[var(--color-ok)]"
              >
                <Check className="w-3.5 h-3.5 mr-1" />
                Accept
              </Button>
              <Button
                variant="outline"
                onClick={(e) => {
                  e.stopPropagation();
                  onQuickDecision(item, "rejected");
                }}
                disabled={isActionPending}
                className="text-xs text-[var(--color-danger)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] border-[var(--color-danger)]"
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
                onOpenConvertDirect(item);
              }}
              disabled={isActionPending}
              className="text-xs bg-[var(--color-accent)] hover:bg-[var(--color-accent-hover)] text-[var(--color-accent-ink)] font-semibold"
            >
              Save to Library
              <ArrowRight className="w-3.5 h-3.5 ml-1" />
            </Button>
          )}
          <Button
            variant="default"
            onClick={() => onOpenReview(item)}
            className="text-xs bg-[var(--color-surface)] hover:bg-[var(--color-paper-2)] text-[var(--color-ink)] border border-[var(--color-rule-subtle)]"
          >
            Open
            <ArrowRight className="w-3.5 h-3.5 ml-1.5" />
          </Button>
        </div>
      </div>
    </Card>
  );
}
