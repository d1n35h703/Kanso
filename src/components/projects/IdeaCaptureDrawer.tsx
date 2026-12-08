import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Lightbulb,
  X,
  Sparkles,
  Save,
  CheckCircle2,
  AlertCircle,
  ArrowRight,
} from "lucide-react";
import { Button } from "../ui/Button";
import { Badge } from "../ui/Badge";
import type { IdeaRecord, IdeaAnalysisRecord } from "../../types/projects";

interface IdeaCaptureDrawerProps {
  isOpen: boolean;
  onClose: () => void;
  ideaToEdit?: IdeaRecord | null;
  onSaved: (idea: IdeaRecord) => void;
  onViewAnalysis?: (idea: IdeaRecord, analysis: IdeaAnalysisRecord) => void;
}

export function IdeaCaptureDrawer({
  isOpen,
  onClose,
  ideaToEdit,
  onSaved,
  onViewAnalysis,
}: IdeaCaptureDrawerProps) {
  const [title, setTitle] = useState("");
  const [rawInput, setRawInput] = useState("");
  const [summary, setSummary] = useState("");
  const [problemStatement, setProblemStatement] = useState("");
  const [targetAudience, setTargetAudience] = useState("");
  const [status, setStatus] = useState<string>("captured");

  const [isSubmitting, setIsSubmitting] = useState(false);
  const [isAnalyzing, setIsAnalyzing] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [successMessage, setSuccessMessage] = useState<string | null>(null);
  const [latestAnalysis, setLatestAnalysis] = useState<IdeaAnalysisRecord | null>(null);

  // Sync state with incoming ideaToEdit
  useEffect(() => {
    if (ideaToEdit) {
      setTitle(ideaToEdit.title);
      setRawInput(ideaToEdit.raw_input);
      setSummary(ideaToEdit.summary || "");
      setProblemStatement(ideaToEdit.problem_statement || "");
      setTargetAudience(ideaToEdit.target_audience || "");
      setStatus(ideaToEdit.status || "captured");
      setErrorMessage(null);
      setSuccessMessage(null);

      // Fetch latest analysis if idea was previously analyzed (with cancellation guard)
      let active = true;
      invoke<IdeaAnalysisRecord | null>("get_latest_idea_analysis_cmd", {
        ideaId: ideaToEdit.id,
      })
        .then((res) => {
          if (active) setLatestAnalysis(res);
        })
        .catch(() => {
          if (active) setLatestAnalysis(null);
        });
      return () => {
        active = false;
      };
    } else {
      setTitle("");
      setRawInput("");
      setSummary("");
      setProblemStatement("");
      setTargetAudience("");
      setStatus("captured");
      setErrorMessage(null);
      setSuccessMessage(null);
      setLatestAnalysis(null);
    }
  }, [ideaToEdit, isOpen]);

  // Handle escape and Ctrl+Enter keys only while open
  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        handleSave();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    isOpen,
    ideaToEdit,
    isSubmitting,
    isAnalyzing,
    onClose,
    onSaved,
    title,
    rawInput,
    summary,
    problemStatement,
    targetAudience,
    status,
  ]);

  if (!isOpen) return null;

  async function handleSave() {
    if (isSubmitting || isAnalyzing) return;
    if (!rawInput.trim()) {
      setErrorMessage("Idea raw input or description is required.");
      return;
    }

    setIsSubmitting(true);
    setErrorMessage(null);
    setSuccessMessage(null);

    try {
      if (ideaToEdit) {
        // Update existing idea
        const updated = await invoke<IdeaRecord>("update_idea_cmd", {
          input: {
            id: ideaToEdit.id,
            title: title.trim() || null,
            summary: summary.trim() || null,
            problem_statement: problemStatement.trim() || null,
            target_audience: targetAudience.trim() || null,
            status,
          },
        });
        setSuccessMessage("Idea updated successfully.");
        onSaved(updated);
      } else {
        // Create new idea
        const created = await invoke<IdeaRecord>("create_idea_cmd", {
          input: {
            title: title.trim() || null,
            raw_input: rawInput.trim(),
            summary: summary.trim() || null,
            problem_statement: problemStatement.trim() || null,
            target_audience: targetAudience.trim() || null,
          },
        });
        setSuccessMessage("Idea captured successfully.");
        onSaved(created);
        onClose();
      }
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      setErrorMessage(msg);
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleRunAnalysis() {
    if (!ideaToEdit) return;

    setIsAnalyzing(true);
    setErrorMessage(null);
    setSuccessMessage(null);

    try {
      const analysis = await invoke<IdeaAnalysisRecord>("analyze_idea_overlap_cmd", {
        ideaId: ideaToEdit.id,
        allowAi: true,
      });
      setLatestAnalysis(analysis);
      setSuccessMessage(`Analysis complete: recommendation is '${analysis.recommendation}'.`);
      // Update parent idea status to 'analyzed'
      onSaved({ ...ideaToEdit, status: "analyzed" });
      setStatus("analyzed");
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      setErrorMessage(`Analysis failed: ${msg}`);
    } finally {
      setIsAnalyzing(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs transition-opacity duration-200">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="drawer-title"
        className="w-full max-w-xl h-full bg-[var(--color-paper)] border-l border-[var(--color-rule)] shadow-[6px_6px_0_var(--color-ink)] flex flex-col overflow-hidden animate-in slide-in-from-right duration-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-[var(--color-rule)] bg-[var(--color-surface)]">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-[2px] bg-[var(--color-accent-soft)] border border-[var(--color-accent)] flex items-center justify-center text-[var(--color-accent)]">
              <Lightbulb className="w-5 h-5" />
            </div>
            <div>
              <h2 id="drawer-title" className="text-base font-semibold text-[var(--color-ink)]">
                {ideaToEdit ? "Refine Project Idea" : "Quick Capture Idea"}
              </h2>
              <p className="text-xs text-[var(--color-ink-2)]">
                {ideaToEdit
                  ? "Flesh out details, define scope, or run overlap analysis."
                  : "Quickly jot down a concept. You can refine and analyze it anytime."}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-[2px] text-[var(--color-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] transition-colors cursor-pointer"
            title="Close Drawer (Esc)"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Form Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-5">
          {errorMessage && (
            <div className="p-3.5 rounded-[2px] bg-red-950/40 border border-red-800/60 text-xs text-red-200 flex items-start gap-2.5">
              <AlertCircle className="w-4 h-4 shrink-0 text-[var(--color-danger)] mt-0.5" />
              <div className="leading-relaxed">{errorMessage}</div>
            </div>
          )}

          {successMessage && (
            <div className="p-3.5 rounded-[2px] bg-[var(--color-ok-soft)] border border-[var(--color-ok)] text-xs text-emerald-200 flex items-start gap-2.5">
              <CheckCircle2 className="w-4 h-4 shrink-0 text-[var(--color-ok)] mt-0.5" />
              <div className="leading-relaxed">{successMessage}</div>
            </div>
          )}

          {/* Quick Capture Input */}
          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[var(--color-ink)]">
              Idea Thought / Raw Concept <span className="text-[var(--color-accent)]">*</span>
            </label>
            <textarea
              rows={ideaToEdit ? 4 : 5}
              disabled={Boolean(ideaToEdit)}
              placeholder="e.g. Build an offline RSS feed reader for the desktop catalog using Rust and Tauri with full-text search."
              value={rawInput}
              onChange={(e) => setRawInput(e.target.value)}
              className="w-full px-3.5 py-2.5 text-xs rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)] disabled:opacity-60 resize-none font-sans"
            />
            {ideaToEdit && (
              <p className="text-[11px] text-[var(--color-muted)]">
                Raw capture input is immutable for provenance. Refine the title and details below.
              </p>
            )}
          </div>

          {/* Title */}
          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[var(--color-ink)]">
              Idea Title {ideaToEdit ? "" : "(optional - auto-derived if empty)"}
            </label>
            <input
              type="text"
              placeholder="e.g. Desktop RSS Feed Reader"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              className="w-full px-3.5 py-2 text-xs rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
            />
          </div>

          {/* Additional Refinement Fields */}
          <div className="pt-2 border-t border-[var(--color-rule)] space-y-4">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold  text-[var(--color-accent)]">
                Refinement Dimensions
              </h3>
              {ideaToEdit && (
                <Badge variant="outline" className="text-[10px] capitalize">
                  Status: {status}
                </Badge>
              )}
            </div>

            <div className="space-y-1.5">
              <label className="block text-xs font-medium text-[var(--color-ink-2)]">Summary & Core Value</label>
              <input
                type="text"
                placeholder="High-level 1-sentence value proposition"
                value={summary}
                onChange={(e) => setSummary(e.target.value)}
                className="w-full px-3.5 py-2 text-xs rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
              />
            </div>

            <div className="space-y-1.5">
              <label className="block text-xs font-medium text-[var(--color-ink-2)]">Problem Statement</label>
              <textarea
                rows={3}
                placeholder="What specific friction or problem does this idea solve?"
                value={problemStatement}
                onChange={(e) => setProblemStatement(e.target.value)}
                className="w-full px-3.5 py-2 text-xs rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)] resize-none"
              />
            </div>

            <div className="space-y-1.5">
              <label className="block text-xs font-medium text-[var(--color-ink-2)]">Target Audience / User</label>
              <input
                type="text"
                placeholder="e.g. Self, Desktop Power Users, Arch Linux Community"
                value={targetAudience}
                onChange={(e) => setTargetAudience(e.target.value)}
                className="w-full px-3.5 py-2 text-xs rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
              />
            </div>

            {ideaToEdit && (
              <div className="space-y-1.5">
                <label className="block text-xs font-medium text-[var(--color-ink-2)]">Lifecycle Status</label>
                <select
                  value={status}
                  onChange={(e) => setStatus(e.target.value)}
                  className="w-full px-3.5 py-2 text-xs rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)]"
                >
                  <option value="captured">Captured (Unrefined)</option>
                  <option value="refining">Refining (In Progress)</option>
                  <option value="analyzed">Analyzed (Overlap Evaluated)</option>
                  <option value="converted">Converted (Turned into Project)</option>
                  <option value="archived">Archived</option>
                  <option value="discarded">Discarded</option>
                </select>
              </div>
            )}
          </div>

          {/* Intelligence Overlap Section if Editing */}
          {ideaToEdit && (
            <div className="p-4 rounded-none bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-3">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Sparkles className="w-4 h-4 text-[var(--color-accent)]" />
                  <span className="text-xs font-semibold text-[var(--color-ink)]">
                    Project Intelligence & Overlap
                  </span>
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  isLoading={isAnalyzing}
                  onClick={handleRunAnalysis}
                  className="text-xs h-7 gap-1"
                >
                  <Sparkles className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                  {latestAnalysis ? "Re-Analyze" : "Analyze Overlap"}
                </Button>
              </div>

              {latestAnalysis ? (
                <div className="p-3 rounded-[2px] bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] text-[var(--color-ink-2)]">Recommendation:</span>
                    <Badge variant="accent" className="uppercase font-mono tracking-wider text-[10px]">
                      {latestAnalysis.recommendation}
                    </Badge>
                  </div>
                  <p className="text-xs text-[var(--color-ink)] leading-relaxed line-clamp-2">
                    {latestAnalysis.reasoning}
                  </p>
                  <div className="flex items-center justify-between pt-1">
                    <span className="text-[10px] text-[var(--color-muted)] font-mono">
                      Score: {(latestAnalysis.deterministic_score * 100).toFixed(0)}% • {latestAnalysis.provider_used}
                    </span>
                    {onViewAnalysis && (
                      <button
                        onClick={() => onViewAnalysis(ideaToEdit, latestAnalysis)}
                        className="text-xs text-[var(--color-accent)] hover:text-[var(--color-accent)] flex items-center gap-1 font-medium cursor-pointer"
                      >
                        Inspect Review Drawer <ArrowRight className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                </div>
              ) : (
                <p className="text-xs text-[var(--color-muted)]">
                  Run overlap analysis to evaluate similarity against existing projects and receive recommendations (feature, merge, extend, reuse, or standalone).
                </p>
              )}
            </div>
          )}
        </div>

        {/* Footer Actions */}
        <div className="p-4 border-t border-[var(--color-rule)] bg-[var(--color-surface)] flex items-center justify-between">
          <div className="text-[11px] text-[var(--color-muted)]">
            <kbd className="px-1.5 py-0.5 rounded bg-[var(--color-surface)] border border-[var(--color-rule)] text-[10px] text-[var(--color-ink-2)] mr-1">
              Ctrl+Enter
            </kbd>
            to save
          </div>
          <div className="flex items-center gap-2">
            <Button variant="ghost" size="sm" onClick={onClose} disabled={isSubmitting || isAnalyzing}>
              Cancel
            </Button>
            <Button
              variant="accent"
              size="sm"
              isLoading={isSubmitting}
              disabled={isAnalyzing}
              onClick={handleSave}
              className="gap-1.5"
            >
              <Save className="w-3.5 h-3.5" />
              {ideaToEdit ? "Save Changes" : "Capture Idea"}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
