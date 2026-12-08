import { useState, useEffect } from "react";

function formatConflictValue(val: unknown): string {
  if (typeof val === "object" && val !== null) {
    try {
      return JSON.stringify(val);
    } catch {
      return String(val);
    }
  }
  return String(val);
}
import { ActiveConflictRecord, ConflictResolutionStrategy } from "../../types/inbox";
import { Button } from "../ui/Button";
import { FieldMergeModal } from "./FieldMergeModal";
import {
  AlertTriangle,
  CheckCircle2,
  GitMerge,
  Info,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";

interface ConflictReviewModalProps {
  conflict: ActiveConflictRecord;
  isOpen: boolean;
  onClose: () => void;
  onResolve: (strategy: ConflictResolutionStrategy) => Promise<void>;
  isResolving: boolean;
}

export function ConflictReviewModal({
  conflict,
  isOpen,
  onClose,
  onResolve,
  isResolving,
}: ConflictReviewModalProps) {
  const [isMergeModalOpen, setIsMergeModalOpen] = useState<boolean>(false);
  const [confirmAction, setConfirmAction] = useState<"keep_local" | "accept_remote" | null>(null);

  useEffect(() => {
    setConfirmAction(null);
    setIsMergeModalOpen(false);
  }, [conflict.id, isOpen]);

  const isRemoteTombstone =
    !conflict.remote_payload ||
    Object.keys(conflict.remote_payload).length === 0 ||
    conflict.remote_payload.is_deleted === true;

  const isLocalTombstone =
    !conflict.local_payload ||
    Object.keys(conflict.local_payload).length === 0 ||
    conflict.local_payload.is_deleted === true;

  // Aggregate all keys to compare
  const allKeys = Array.from(
    new Set([
      ...Object.keys(conflict.local_payload || {}),
      ...Object.keys(conflict.remote_payload || {}),
    ])
  ).filter((k) => k !== "id" && k !== "entity_type");

  const diffKeySet = new Set(Object.keys(conflict.field_diff || {}));

  const handleConfirmAction = async () => {
    if (!confirmAction) return;
    const strategy: ConflictResolutionStrategy =
      confirmAction === "keep_local" ? { type: "keep_local" } : { type: "accept_remote" };
    await onResolve(strategy);
    setConfirmAction(null);
  };

  const handleCommitMerge = async (fields: Record<string, any>) => {
    await onResolve({ type: "manual_merge", fields });
    setIsMergeModalOpen(false);
  };

  if (!isOpen) return null;

  return (
    <>
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="conflict-modal-title"
        className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-background/80 backdrop-blur-sm animate-in fade-in duration-200"
      >
        <div className="relative w-full max-w-4xl max-h-[90vh] flex flex-col bg-card border border-border rounded-none shadow-[6px_6px_0_var(--color-ink)] overflow-hidden">
          {/* Header */}
          <div className="flex items-center justify-between px-6 py-4 border-b border-border bg-muted/40">
            <div className="space-y-1">
              <div className="flex items-center gap-2">
                <span className="text-amber-500 font-mono text-xs uppercase px-2 py-0.5 rounded bg-[var(--color-accent-soft)] border border-amber-500/20 font-semibold">
                  {conflict.entity_type}
                </span>
                <h2 id="conflict-modal-title" className="text-lg font-semibold text-foreground">
                  Conflict Review: {conflict.local_payload?.title || conflict.remote_payload?.title || conflict.entity_id}
                </h2>
              </div>
              <div className="flex items-center gap-3 text-xs text-muted-foreground">
                <span>Base: v{conflict.base_version}</span>
                <span>•</span>
                <span>Local: v{conflict.local_version}</span>
                <span>•</span>
                <span>Remote: v{conflict.remote_version}</span>
                <span>•</span>
                <span className="font-mono">Peer: {conflict.remote_device_id.slice(0, 8)}...</span>
              </div>
            </div>
            <button
              onClick={onClose}
              disabled={isResolving}
              className="p-1 rounded-[2px] text-muted-foreground hover:text-foreground hover:bg-muted transition-colors"
              aria-label="Close dialog"
            >
              <X className="w-5 h-5" />
            </button>
          </div>

          {/* Banner if Tombstone */}
          {isRemoteTombstone && (
            <div className="flex items-start gap-3 px-6 py-3 bg-destructive/10 border-b border-destructive/20 text-xs text-destructive">
              <ShieldAlert className="w-5 h-5 shrink-0 mt-0.5" />
              <div>
                <strong className="font-semibold">Remote Deletion Tombstone Detected:</strong> This entity was deleted on a remote device. Under the Stage 7.2 replication contract, silent resurrection is prohibited. Choosing "Keep Local" or "Merge" is disabled to prevent replication deadlock. Choose "Accept Remote" to delete locally, or leave pending.
              </div>
            </div>
          )}

          {isLocalTombstone && !isRemoteTombstone && (
            <div className="flex items-start gap-3 px-6 py-3 bg-[var(--color-accent-soft)] border-b border-amber-500/20 text-xs text-amber-500">
              <Info className="w-5 h-5 shrink-0 mt-0.5" />
              <div>
                <strong className="font-semibold">Local Deletion Tombstone:</strong> This entity was deleted locally while a peer made updates remotely. Choose "Keep Local" to confirm deletion or "Accept Remote" to recreate the entity in your library.
              </div>
            </div>
          )}

          {/* Side-by-Side Comparison */}
          <div className="flex-1 overflow-y-auto p-6 space-y-4">
            <div className="grid grid-cols-2 gap-4">
              {/* Local Column */}
              <div className="space-y-3">
                <div className="flex items-center justify-between pb-2 border-b border-border">
                  <span className="text-sm font-semibold text-foreground flex items-center gap-1.5">
                    <span className="w-2 h-2 rounded-full bg-amber-500" />
                    Local Snapshot (v{conflict.local_version})
                  </span>
                  {isLocalTombstone && (
                    <span className="px-2 py-0.5 text-[10px] font-mono rounded bg-destructive/20 text-destructive font-semibold uppercase">
                      Deleted (Tombstone)
                    </span>
                  )}
                </div>

                {isLocalTombstone ? (
                  <div className="p-6 rounded-[2px] bg-muted/40 border border-border text-center text-xs text-muted-foreground italic">
                    Entity is deleted in local library.
                  </div>
                ) : (
                  <div className="space-y-2">
                    {allKeys.map((k) => {
                      const isDiff = diffKeySet.has(k);
                      const val = conflict.local_payload[k];
                      return (
                        <div
                          key={k}
                          className={`p-2.5 rounded border text-xs transition-colors ${
                            isDiff
                              ? "bg-[var(--color-accent-soft)] border-amber-500/30 text-foreground"
                              : "bg-card border-border/60 text-muted-foreground"
                          }`}
                        >
                          <div className="font-mono text-[10px] uppercase font-semibold text-muted-foreground mb-0.5">
                            {k}
                          </div>
                          <div className="break-words font-medium">
                            {val !== undefined && val !== null ? formatConflictValue(val) : <span className="italic text-muted-foreground/60">empty</span>}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Remote Column */}
              <div className="space-y-3">
                <div className="flex items-center justify-between pb-2 border-b border-border">
                  <span className="text-sm font-semibold text-foreground flex items-center gap-1.5">
                    <span className="w-2 h-2 rounded-full bg-blue-500" />
                    Remote Snapshot (v{conflict.remote_version})
                  </span>
                  {isRemoteTombstone && (
                    <span className="px-2 py-0.5 text-[10px] font-mono rounded bg-destructive/20 text-destructive font-semibold uppercase">
                      Deleted (Tombstone)
                    </span>
                  )}
                </div>

                {isRemoteTombstone ? (
                  <div className="p-6 rounded-[2px] bg-muted/40 border border-border text-center text-xs text-destructive italic font-medium">
                    Entity was deleted on remote device. No attributes present.
                  </div>
                ) : (
                  <div className="space-y-2">
                    {allKeys.map((k) => {
                      const isDiff = diffKeySet.has(k);
                      const val = conflict.remote_payload[k];
                      return (
                        <div
                          key={k}
                          className={`p-2.5 rounded border text-xs transition-colors ${
                            isDiff
                              ? "bg-blue-500/10 border-blue-500/30 text-foreground"
                              : "bg-card border-border/60 text-muted-foreground"
                          }`}
                        >
                          <div className="font-mono text-[10px] uppercase font-semibold text-muted-foreground mb-0.5">
                            {k}
                          </div>
                          <div className="break-words font-medium">
                            {val !== undefined && val !== null ? formatConflictValue(val) : <span className="italic text-muted-foreground/60">empty</span>}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Footer Actions */}
          <div className="flex items-center justify-between px-6 py-4 border-t border-border bg-muted/40">
            <Button variant="ghost" onClick={onClose} disabled={isResolving}>
              Cancel
            </Button>

            <div className="flex items-center gap-3">
              {/* Keep Local */}
              <Button
                variant="outline"
                disabled={isResolving || isRemoteTombstone}
                onClick={() => setConfirmAction("keep_local")}
                className="flex items-center gap-1.5"
                title={
                  isRemoteTombstone
                    ? "Disabled: Silent resurrection of remotely deleted entities is prohibited."
                    : "Preserve local version and overwrite remote"
                }
              >
                Keep Local
              </Button>

              {/* Accept Remote */}
              <Button
                variant={isRemoteTombstone ? "destructive" : "outline"}
                disabled={isResolving}
                onClick={() => setConfirmAction("accept_remote")}
                className="flex items-center gap-1.5"
              >
                {isRemoteTombstone ? (
                  <>
                    <Trash2 className="w-4 h-4" />
                    Accept Remote Deletion
                  </>
                ) : (
                  <>
                    <CheckCircle2 className="w-4 h-4" />
                    Accept Remote
                  </>
                )}
              </Button>

              {/* Manual Merge */}
              <Button
                disabled={isResolving || isRemoteTombstone || isLocalTombstone}
                onClick={() => setIsMergeModalOpen(true)}
                className="bg-amber-500 hover:bg-amber-600 text-black font-semibold flex items-center gap-1.5"
                title={
                  isRemoteTombstone || isLocalTombstone
                    ? "Cannot merge with a deleted entity"
                    : "Interactively merge fields from local and remote"
                }
              >
                <GitMerge className="w-4 h-4" />
                Manual Merge...
              </Button>
            </div>
          </div>

          {/* Confirmation Modal for Keep Local or Accept Remote */}
          {confirmAction && (
            <div
              role="alertdialog"
              aria-labelledby="confirm-action-title"
              aria-describedby="confirm-action-desc"
              className="absolute inset-0 z-50 flex items-center justify-center p-6 bg-background/90 backdrop-blur-md animate-in fade-in"
            >
              <div className="max-w-md w-full bg-card border border-border rounded-none p-6 shadow-[6px_6px_0_var(--color-ink)] space-y-4">
                <div className="flex items-center gap-3">
                  <div
                    className={`p-2.5 rounded-full ${
                      confirmAction === "accept_remote" && isRemoteTombstone
                        ? "bg-destructive/10 text-destructive"
                        : "bg-[var(--color-accent-soft)] text-amber-500"
                    }`}
                  >
                    <AlertTriangle className="w-6 h-6" />
                  </div>
                  <div>
                    <h3 id="confirm-action-title" className="text-base font-semibold text-foreground">
                      {confirmAction === "keep_local"
                        ? "Confirm Keep Local Version"
                        : isRemoteTombstone
                        ? "Confirm Permanent Local Deletion"
                        : "Confirm Accept Remote Version"}
                    </h3>
                    <p id="confirm-action-desc" className="text-xs text-muted-foreground mt-0.5">
                      {confirmAction === "keep_local"
                        ? "Local data will be preserved, advancing local version and queuing an update to overwrite the remote replica on next sync."
                        : isRemoteTombstone
                        ? "This will delete the local entity and all related collection records, writing a permanent deletion tombstone."
                        : "Local entity will be replaced with remote data and advance to the next version."}
                    </p>
                  </div>
                </div>

                <div className="p-3 rounded bg-muted/60 border border-border text-xs text-muted-foreground space-y-1">
                  <div><strong>Action:</strong> {confirmAction}</div>
                  <div><strong>Entity:</strong> {conflict.entity_type} ({conflict.entity_id})</div>
                  <div><strong>Next Version:</strong> {Math.max(conflict.local_version, conflict.remote_version) + 1}</div>
                </div>

                <div className="flex items-center justify-end gap-3 pt-2">
                  <Button variant="ghost" onClick={() => setConfirmAction(null)} disabled={isResolving}>
                    Cancel
                  </Button>
                  <Button
                    variant={confirmAction === "accept_remote" && isRemoteTombstone ? "destructive" : "default"}
                    onClick={handleConfirmAction}
                    disabled={isResolving}
                    className={
                      confirmAction === "accept_remote" && isRemoteTombstone
                        ? ""
                        : "bg-amber-500 hover:bg-amber-600 text-black font-semibold"
                    }
                  >
                    {isResolving ? "Resolving..." : "Confirm Resolution"}
                  </Button>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Field-by-Field Merge Modal */}
      {isMergeModalOpen && (
        <FieldMergeModal
          conflict={conflict}
          isOpen={isMergeModalOpen}
          onClose={() => setIsMergeModalOpen(false)}
          onCommitMerge={handleCommitMerge}
          isResolving={isResolving}
        />
      )}
    </>
  );
}
