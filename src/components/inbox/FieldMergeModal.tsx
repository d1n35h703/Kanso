import { useState, useMemo } from "react";
import { ActiveConflictRecord } from "../../types/inbox";
import { Button } from "../ui/Button";
import { AlertTriangle, X, ArrowRight, ShieldAlert } from "lucide-react";

interface FieldMergeModalProps {
  conflict: ActiveConflictRecord;
  isOpen: boolean;
  onClose: () => void;
  onCommitMerge: (mergedFields: Record<string, any>) => Promise<void>;
  isResolving: boolean;
}

export function FieldMergeModal({
  conflict,
  isOpen,
  onClose,
  onCommitMerge,
  isResolving,
}: FieldMergeModalProps) {
  // Extract all distinct keys from both local and remote payloads excluding identity keys
  const mergeableKeys = useMemo(() => {
    const keys = new Set<string>();
    if (conflict.local_payload && typeof conflict.local_payload === "object") {
      Object.keys(conflict.local_payload).forEach((k) => keys.add(k));
    }
    if (conflict.remote_payload && typeof conflict.remote_payload === "object") {
      Object.keys(conflict.remote_payload).forEach((k) => keys.add(k));
    }
    keys.delete("id");
    keys.delete("entity_type");
    keys.delete("created_at");
    keys.delete("updated_at");
    return Array.from(keys);
  }, [conflict]);

  // Track selection for each key: 'local' | 'remote'
  const [fieldSource, setFieldSource] = useState<Record<string, "local" | "remote">>(() => {
    const initial: Record<string, "local" | "remote"> = {};
    mergeableKeys.forEach((k) => {
      initial[k] = "local";
    });
    return initial;
  });

  const [showConfirm, setShowConfirm] = useState<boolean>(false);
  const [validationError, setValidationError] = useState<string | null>(null);

  // Compute final merged snapshot
  const mergedSnapshot = useMemo(() => {
    const result: Record<string, any> = {
      id: conflict.entity_id,
      entity_type: conflict.entity_type,
    };

    mergeableKeys.forEach((k) => {
      const source = fieldSource[k] || "local";
      const val = source === "local" ? conflict.local_payload[k] : conflict.remote_payload[k];
      if (val !== undefined) {
        result[k] = val;
      }
    });

    return result;
  }, [conflict, mergeableKeys, fieldSource]);

  // Validation
  const validateSnapshot = (): boolean => {
    setValidationError(null);

    // Title validation
    if ("title" in mergedSnapshot) {
      const title = String(mergedSnapshot.title || "").trim();
      if (!title) {
        setValidationError("Title cannot be empty.");
        return false;
      }
    }

    // Website URL validation
    if (conflict.entity_type === "website") {
      const url = String(mergedSnapshot.url || mergedSnapshot.raw_url || "").trim();
      if (!url) {
        setValidationError("Website URL cannot be empty.");
        return false;
      }
      if (!url.startsWith("http://") && !url.startsWith("https://")) {
        setValidationError("Website URL must start with http:// or https://");
        return false;
      }
    }

    // Book authors validation
    if (conflict.entity_type === "book") {
      const authors = String(mergedSnapshot.authors || "").trim();
      if (!authors) {
        setValidationError("Book authors field cannot be empty.");
        return false;
      }
    }

    return true;
  };

  const handleProceedToConfirm = () => {
    if (validateSnapshot()) {
      setShowConfirm(true);
    }
  };

  const handleFinalSubmit = async () => {
    const fieldsToSubmit: Record<string, any> = {};
    mergeableKeys.forEach((k) => {
      fieldsToSubmit[k] = mergedSnapshot[k];
    });
    await onCommitMerge(fieldsToSubmit);
    setShowConfirm(false);
  };

  if (!isOpen) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="merge-modal-title"
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-background/80 backdrop-blur-sm animate-in fade-in duration-200"
    >
      <div className="relative w-full max-w-4xl max-h-[90vh] flex flex-col bg-card border border-border rounded-none shadow-[6px_6px_0_var(--color-ink)] overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-border bg-muted/40">
          <div>
            <h2 id="merge-modal-title" className="text-lg font-semibold text-foreground flex items-center gap-2">
              <span className="text-amber-500 font-mono text-sm uppercase px-2 py-0.5 rounded bg-[var(--color-accent-soft)] border border-amber-500/20">
                {conflict.entity_type}
              </span>
              Manual Field-by-Field Merge
            </h2>
            <p className="text-xs text-muted-foreground mt-0.5">
              Select values from Local (v{conflict.local_version}) or Remote (v{conflict.remote_version}) for each attribute.
            </p>
          </div>
          <button
            onClick={onClose}
            disabled={isResolving}
            className="p-1 rounded-[2px] text-muted-foreground hover:text-foreground hover:bg-muted transition-colors"
            aria-label="Close merge dialog"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-y-auto p-6 space-y-6">
          {validationError && (
            <div className="flex items-center gap-2 p-3 text-sm rounded-[2px] bg-destructive/10 text-destructive border border-destructive/20">
              <ShieldAlert className="w-4 h-4 shrink-0" />
              <span>{validationError}</span>
            </div>
          )}

          {/* Merge Table */}
          <div className="border border-border rounded-[2px] overflow-hidden">
            <div className="grid grid-cols-12 bg-muted/60 px-4 py-2 text-xs font-semibold text-muted-foreground border-b border-border ">
              <div className="col-span-3">Field</div>
              <div className="col-span-4">Local Value (v{conflict.local_version})</div>
              <div className="col-span-4">Remote Value (v{conflict.remote_version})</div>
              <div className="col-span-1 text-right">Choice</div>
            </div>

            <div className="divide-y divide-border">
              {mergeableKeys.map((key) => {
                const isDiff = key in (conflict.field_diff || {});
                const localVal = conflict.local_payload[key];
                const remoteVal = conflict.remote_payload[key];
                const selected = fieldSource[key] || "local";

                const formatValue = (v: any) => {
                  if (v === null || v === undefined) return <span className="text-muted-foreground/60 italic">empty</span>;
                  if (typeof v === "boolean") return v ? "true" : "false";
                  if (Array.isArray(v)) return v.join(", ");
                  if (typeof v === "object") return JSON.stringify(v);
                  return String(v);
                };

                return (
                  <div
                    key={key}
                    className={`grid grid-cols-12 px-4 py-3 items-center text-sm transition-colors ${
                      isDiff ? "bg-[var(--color-accent-soft)] hover:bg-[var(--color-accent-soft)]" : "hover:bg-muted/30"
                    }`}
                  >
                    <div className="col-span-3 font-mono text-xs font-medium text-foreground flex items-center gap-1.5">
                      {isDiff && <span className="w-1.5 h-1.5 rounded-full bg-amber-500" title="Different" />}
                      {key}
                    </div>

                    <div className="col-span-4 pr-3">
                      <button
                        type="button"
                        onClick={() => setFieldSource((prev) => ({ ...prev, [key]: "local" }))}
                        className={`w-full text-left p-2 rounded border text-xs break-words transition-colors ${
                          selected === "local"
                            ? "border-amber-500 bg-[var(--color-accent-soft)] text-foreground font-medium shadow-sm ring-1 ring-amber-500/20"
                            : "border-border/60 bg-card hover:border-border text-muted-foreground"
                        }`}
                      >
                        {formatValue(localVal)}
                      </button>
                    </div>

                    <div className="col-span-4 pr-3">
                      <button
                        type="button"
                        onClick={() => setFieldSource((prev) => ({ ...prev, [key]: "remote" }))}
                        className={`w-full text-left p-2 rounded border text-xs break-words transition-colors ${
                          selected === "remote"
                            ? "border-blue-500 bg-blue-500/10 text-foreground font-medium shadow-sm ring-1 ring-blue-500/20"
                            : "border-border/60 bg-card hover:border-border text-muted-foreground"
                        }`}
                      >
                        {formatValue(remoteVal)}
                      </button>
                    </div>

                    <div className="col-span-1 text-right">
                      <span
                        className={`inline-block px-1.5 py-0.5 rounded text-[10px] font-mono uppercase font-semibold ${
                          selected === "local"
                            ? "bg-[var(--color-accent-soft)] text-amber-500"
                            : "bg-blue-500/20 text-blue-500"
                        }`}
                      >
                        {selected}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {/* Live Resulting Snapshot Preview */}
          <div className="space-y-2">
            <h3 className="text-xs font-semibold  text-muted-foreground flex items-center gap-1.5">
              <span>Resulting Merged Snapshot Preview</span>
              <span className="text-[10px] font-normal lowercase">(will be written to local database)</span>
            </h3>
            <pre className="p-3 rounded-[2px] bg-muted font-mono text-xs text-foreground overflow-x-auto max-h-40 border border-border">
              {JSON.stringify(mergedSnapshot, null, 2)}
            </pre>
          </div>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between px-6 py-4 border-t border-border bg-muted/40">
          <Button variant="ghost" onClick={onClose} disabled={isResolving}>
            Cancel
          </Button>

          <Button
            onClick={handleProceedToConfirm}
            disabled={isResolving}
            className="bg-amber-500 hover:bg-amber-600 text-black font-semibold flex items-center gap-2"
          >
            Review & Commit Merge
            <ArrowRight className="w-4 h-4" />
          </Button>
        </div>

        {/* Explicit Confirmation Dialog */}
        {showConfirm && (
          <div
            role="alertdialog"
            aria-labelledby="confirm-merge-title"
            aria-describedby="confirm-merge-desc"
            className="absolute inset-0 z-50 flex items-center justify-center p-6 bg-background/90 backdrop-blur-md animate-in fade-in"
          >
            <div className="max-w-md w-full bg-card border border-border rounded-none p-6 shadow-[6px_6px_0_var(--color-ink)] space-y-4">
              <div className="flex items-center gap-3">
                <div className="p-2.5 rounded-full bg-[var(--color-accent-soft)] text-amber-500">
                  <AlertTriangle className="w-6 h-6" />
                </div>
                <div>
                  <h3 id="confirm-merge-title" className="text-base font-semibold text-foreground">
                    Confirm Merged Resolution
                  </h3>
                  <p id="confirm-merge-desc" className="text-xs text-muted-foreground">
                    This will commit the merged snapshot into your local library and queue a new synchronization mutation at version{" "}
                    {Math.max(conflict.local_version, conflict.remote_version) + 1}.
                  </p>
                </div>
              </div>

              <div className="p-3 rounded bg-muted/60 border border-border text-xs text-muted-foreground space-y-1">
                <div><strong>Entity:</strong> {conflict.entity_type} ({conflict.entity_id})</div>
                <div><strong>Target Version:</strong> {Math.max(conflict.local_version, conflict.remote_version) + 1}</div>
                <div><strong>Resolution Status:</strong> resolved_merged</div>
              </div>

              <div className="flex items-center justify-end gap-3 pt-2">
                <Button
                  variant="ghost"
                  onClick={() => setShowConfirm(false)}
                  disabled={isResolving}
                >
                  Back to Merge
                </Button>
                <Button
                  onClick={handleFinalSubmit}
                  disabled={isResolving}
                  className="bg-amber-500 hover:bg-amber-600 text-black font-semibold flex items-center gap-1.5"
                >
                  {isResolving ? "Committing..." : "Confirm & Save"}
                </Button>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
