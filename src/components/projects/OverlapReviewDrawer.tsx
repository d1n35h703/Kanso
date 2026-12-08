import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Sparkles,
  X,
  Check,
  Ban,
  Slash,
  FolderGit2,
  Cpu,
  ShieldCheck,
  AlertTriangle,
  ExternalLink,
  Info,
} from "lucide-react";
import { Button } from "../ui/Button";
import { Badge } from "../ui/Badge";
import type {
  IdeaRecord,
  IdeaAnalysisRecord,
  ProjectDetailRecord,
} from "../../types/projects";

interface OverlapReviewDrawerProps {
  isOpen: boolean;
  onClose: () => void;
  idea: IdeaRecord | null;
  analysis: IdeaAnalysisRecord | null;
  onAnalysisUpdated: (updated: IdeaAnalysisRecord) => void;
  onOpenProject?: (projectId: string) => void;
}

export function OverlapReviewDrawer({
  isOpen,
  onClose,
  idea,
  analysis,
  onAnalysisUpdated,
  onOpenProject,
}: OverlapReviewDrawerProps) {
  const [matchedProject, setMatchedProject] = useState<ProjectDetailRecord | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  // Fetch matched project if primary_matched_project_id exists (with cancellation guard)
  useEffect(() => {
    if (!analysis?.primary_matched_project_id) {
      setMatchedProject(null);
      return;
    }
    let active = true;
    invoke<ProjectDetailRecord | null>("get_project_cmd", {
      id: analysis.primary_matched_project_id,
    })
      .then((res) => {
        if (active) setMatchedProject(res);
      })
      .catch(() => {
        if (active) setMatchedProject(null);
      });
    return () => {
      active = false;
    };
  }, [analysis]);

  // Handle escape key
  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, onClose]);

  if (!isOpen || !analysis || !idea) return null;

  const matchedFeatures: string[] = analysis.matched_features
    ? (() => {
        try {
          const parsed: unknown = JSON.parse(analysis.matched_features);
          return Array.isArray(parsed) ? parsed.map(String) : [];
        } catch {
          return [];
        }
      })()
    : [];

  async function handleReviewAction(decision: "accepted" | "overridden" | "dismissed") {
    if (!analysis) return;
    setIsSubmitting(true);
    setActionError(null);

    try {
      const updated = await invoke<IdeaAnalysisRecord>("review_idea_analysis_cmd", {
        analysisId: analysis.id,
        status: decision,
      });
      onAnalysisUpdated(updated);
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      setActionError(msg);
    } finally {
      setIsSubmitting(false);
    }
  }

  const recBadgeColor: Record<string, string> = {
    feature: "bg-emerald-950/60 text-emerald-300 border-emerald-700/50",
    merge: "bg-amber-950/60 text-amber-300 border-amber-700/50",
    extend: "bg-blue-950/60 text-blue-300 border-blue-700/50",
    reuse: "bg-purple-950/60 text-purple-300 border-purple-700/50",
    standalone: "bg-teal-950/60 text-teal-300 border-teal-700/50",
    save_for_later: "bg-neutral-900 text-neutral-400 border-neutral-700",
    need_info: "bg-rose-950/60 text-rose-300 border-rose-700/50",
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs transition-opacity duration-200">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="review-drawer-title"
        className="w-full max-w-xl h-full bg-[#101214] border-l border-[#202428] shadow-2xl flex flex-col overflow-hidden animate-in slide-in-from-right duration-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-[#202428] bg-[#14171a]">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-lg bg-[#d98b48]/10 border border-[#d98b48]/30 flex items-center justify-center text-[#d98b48]">
              <Sparkles className="w-5 h-5" />
            </div>
            <div>
              <h2 id="review-drawer-title" className="text-base font-semibold text-[#f3f0ea]">
                Overlap Recommendation Review
              </h2>
              <p className="text-xs text-[#a3a6a8] truncate max-w-sm">
                Evaluating: {idea.title}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-[#747a7d] hover:text-[#f3f0ea] hover:bg-[#191d20] transition-colors cursor-pointer"
            title="Close Drawer (Esc)"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-6">
          {actionError && (
            <div className="p-3.5 rounded-lg bg-red-950/40 border border-red-800/60 text-xs text-red-200 flex items-start gap-2.5">
              <AlertTriangle className="w-4 h-4 shrink-0 text-red-400 mt-0.5" />
              <div>{actionError}</div>
            </div>
          )}

          {/* Recommendation Banner */}
          <div className="p-4 rounded-xl bg-[#14171a] border border-[#202428] space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-xs text-[#a3a6a8] font-medium">Recommended Action</span>
              <div
                className={`px-3 py-1 rounded-full text-xs font-semibold uppercase tracking-wider border ${
                  recBadgeColor[analysis.recommendation] || "bg-[#191d20] text-[#f3f0ea] border-[#2d3338]"
                }`}
              >
                {analysis.recommendation}
              </div>
            </div>

            <p className="text-xs text-[#f3f0ea] leading-relaxed">
              {analysis.reasoning}
            </p>

            <div className="flex flex-wrap items-center gap-4 pt-2 border-t border-[#202428] text-[11px] text-[#747a7d]">
              <div className="flex items-center gap-1.5">
                <ShieldCheck className="w-3.5 h-3.5 text-[#d98b48]" />
                <span>Confidence: {(analysis.confidence * 100).toFixed(0)}%</span>
              </div>
              <div className="flex items-center gap-1.5">
                <Cpu className="w-3.5 h-3.5 text-[#747a7d]" />
                <span>Provider: {analysis.provider_used}</span>
              </div>
              <div className="flex items-center gap-1.5">
                <span>Deterministic Score: {(analysis.deterministic_score * 100).toFixed(1)}%</span>
              </div>
            </div>
          </div>

          {/* Current Review State */}
          <div className="flex items-center justify-between p-3 rounded-lg bg-[#191d20] border border-[#2d3338]">
            <span className="text-xs text-[#a3a6a8]">Review Decision Status:</span>
            <Badge
              variant={
                analysis.status === "accepted"
                  ? "accent"
                  : analysis.status === "dismissed"
                  ? "warning"
                  : "default"
              }
              className="uppercase tracking-wider text-[10px]"
            >
              {analysis.status}
            </Badge>
          </div>

          {/* Matched Project Card */}
          {analysis.primary_matched_project_id && (
            <div className="space-y-2">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-[#d98b48]">
                Matched Project
              </h3>
              {matchedProject ? (
                <div className="p-4 rounded-xl bg-[#14171a] border border-[#202428] space-y-3">
                  <div className="flex items-start justify-between">
                    <div>
                      <div className="flex items-center gap-2">
                        <FolderGit2 className="w-4 h-4 text-[#d98b48]" />
                        <span className="text-sm font-semibold text-[#f3f0ea]">
                          {matchedProject.project.title}
                        </span>
                      </div>
                      <p className="text-xs text-[#a3a6a8] mt-1 line-clamp-2">
                        {matchedProject.project.description || "No description provided."}
                      </p>
                    </div>
                    {onOpenProject && (
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => onOpenProject(matchedProject.project.id)}
                        className="text-xs h-7 gap-1 shrink-0"
                      >
                        Inspect <ExternalLink className="w-3 h-3" />
                      </Button>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 pt-1">
                    <Badge variant="outline" className="text-[10px] capitalize">
                      Status: {matchedProject.project.status}
                    </Badge>
                    <Badge variant="outline" className="text-[10px] capitalize">
                      Category: {matchedProject.project.category}
                    </Badge>
                    {matchedProject.project.tech_stack && (
                      <span className="text-[11px] text-[#747a7d] font-mono">
                        Tech: {matchedProject.project.tech_stack}
                      </span>
                    )}
                  </div>
                </div>
              ) : (
                <div className="p-3 rounded-lg bg-[#191d20] border border-[#2d3338] text-xs text-[#747a7d]">
                  Project ID: {analysis.primary_matched_project_id}
                </div>
              )}
            </div>
          )}

          {/* Matched Evidence / Features */}
          {matchedFeatures.length > 0 && (
            <div className="space-y-2">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-[#d98b48]">
                Evidence & Shared Elements
              </h3>
              <div className="flex flex-wrap gap-1.5">
                {matchedFeatures.map((feat, idx) => (
                  <span
                    key={idx}
                    className="px-2.5 py-1 rounded-md bg-[#191d20] border border-[#2d3338] text-xs text-[#f3f0ea]"
                  >
                    {feat}
                  </span>
                ))}
              </div>
            </div>
          )}

          {/* Idea Details Recap */}
          <div className="space-y-2">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-[#d98b48]">
              Idea Context
            </h3>
            <div className="p-3.5 rounded-lg bg-[#14171a] border border-[#202428] space-y-2 text-xs">
              <div>
                <span className="text-[#747a7d]">Raw Input: </span>
                <span className="text-[#f3f0ea]">{idea.raw_input}</span>
              </div>
              {idea.summary && (
                <div>
                  <span className="text-[#747a7d]">Summary: </span>
                  <span className="text-[#a3a6a8]">{idea.summary}</span>
                </div>
              )}
              {idea.problem_statement && (
                <div>
                  <span className="text-[#747a7d]">Problem: </span>
                  <span className="text-[#a3a6a8]">{idea.problem_statement}</span>
                </div>
              )}
            </div>
          </div>

          <div className="p-3.5 rounded-lg bg-[#191d20]/50 border border-[#2d3338] flex items-start gap-2 text-xs text-[#a3a6a8]">
            <Info className="w-4 h-4 shrink-0 text-[#d98b48] mt-0.5" />
            <p className="leading-relaxed">
              Review decisions update the analysis status in the database. Decisions do not mutate existing project records or delete files.
            </p>
          </div>
        </div>

        {/* Action Buttons */}
        <div className="p-4 border-t border-[#202428] bg-[#14171a] flex items-center justify-between">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Close
          </Button>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              disabled={isSubmitting || analysis.status === "dismissed"}
              onClick={() => handleReviewAction("dismissed")}
              className="text-xs gap-1.5"
            >
              <Ban className="w-3.5 h-3.5 text-neutral-400" />
              Dismiss
            </Button>
            <Button
              variant="outline"
              size="sm"
              disabled={isSubmitting || analysis.status === "overridden"}
              onClick={() => handleReviewAction("overridden")}
              className="text-xs gap-1.5"
            >
              <Slash className="w-3.5 h-3.5 text-amber-400" />
              Override
            </Button>
            <Button
              variant="accent"
              size="sm"
              disabled={isSubmitting || analysis.status === "accepted"}
              onClick={() => handleReviewAction("accepted")}
              className="text-xs gap-1.5"
            >
              <Check className="w-3.5 h-3.5" />
              Accept
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
