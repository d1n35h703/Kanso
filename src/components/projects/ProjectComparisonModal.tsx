import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Scale,
  X,
  Sparkles,
  Layers,
  Code2,
  AlertCircle,
  HelpCircle,
} from "lucide-react";
import { Button } from "../ui/Button";
import { Badge } from "../ui/Badge";
import type {
  ProjectRecord,
  ProjectComparisonResult,
  ProjectDetailRecord,
} from "../../types/projects";

interface ProjectComparisonModalProps {
  isOpen: boolean;
  onClose: () => void;
  projects: ProjectRecord[];
  initialProjectAId?: string | null;
  initialProjectBId?: string | null;
}

export function ProjectComparisonModal({
  isOpen,
  onClose,
  projects,
  initialProjectAId,
  initialProjectBId,
}: ProjectComparisonModalProps) {
  const [projectAId, setProjectAId] = useState<string>("");
  const [projectBId, setProjectBId] = useState<string>("");

  const [projectADetail, setProjectADetail] = useState<ProjectDetailRecord | null>(null);
  const [projectBDetail, setProjectBDetail] = useState<ProjectDetailRecord | null>(null);

  const [comparisonResult, setComparisonResult] = useState<ProjectComparisonResult | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Initialize selected IDs
  useEffect(() => {
    if (projects.length >= 2) {
      setProjectAId(initialProjectAId || projects[0]?.id || "");
      setProjectBId(
        initialProjectBId || (projects[1]?.id !== initialProjectAId ? projects[1]?.id : projects[0]?.id) || ""
      );
    } else if (projects.length === 1) {
      setProjectAId(projects[0].id);
      setProjectBId("");
    }
  }, [projects, initialProjectAId, initialProjectBId, isOpen]);

  // Run comparison when projectAId and projectBId are valid
  useEffect(() => {
    if (!isOpen || !projectAId || !projectBId || projectAId === projectBId) {
      setComparisonResult(null);
      return;
    }

    let isMounted = true;
    setIsLoading(true);
    setErrorMessage(null);

    Promise.all([
      invoke<ProjectDetailRecord | null>("get_project_cmd", { id: projectAId }),
      invoke<ProjectDetailRecord | null>("get_project_cmd", { id: projectBId }),
      invoke<ProjectComparisonResult>("compare_projects_cmd", {
        projectAId,
        projectBId,
      }),
    ])
      .then(([aDetail, bDetail, comp]) => {
        if (!isMounted) return;
        setProjectADetail(aDetail);
        setProjectBDetail(bDetail);
        setComparisonResult(comp);
      })
      .catch((err: unknown) => {
        if (!isMounted) return;
        const msg =
          typeof err === "object" && err !== null && "message" in err
            ? (err as { message: string }).message
            : String(err);
        setErrorMessage(msg);
      })
      .finally(() => {
        if (isMounted) setIsLoading(false);
      });

    return () => {
      isMounted = false;
    };
  }, [projectAId, projectBId, isOpen]);

  // Handle escape key
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (!isOpen) return;
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen]);

  if (!isOpen) return null;

  const recBadgeColor: Record<string, string> = {
    merge: "bg-[var(--color-warn-soft)] text-[var(--color-warn)] border-amber-700/50",
    modularize: "bg-[var(--color-info-soft)] text-blue-300 border-blue-700/50",
    shared_library: "bg-[var(--color-accent-soft)] text-purple-300 border-purple-700/50",
    independent: "bg-[var(--color-info-soft)] text-teal-300 border-teal-700/50",
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md transition-opacity duration-200">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="comparison-title"
        className="w-full max-w-4xl max-h-[90vh] bg-[var(--color-paper)] border border-[var(--color-rule)] rounded-2xl spatial-modal flex flex-col overflow-hidden animate-in zoom-in-95 duration-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-[var(--color-rule)] bg-[var(--color-surface)]">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] border border-[var(--color-accent)] flex items-center justify-center text-[var(--color-accent)]">
              <Scale className="w-5 h-5" />
            </div>
            <div>
              <h2 id="comparison-title" className="text-base font-semibold text-[var(--color-ink)]">
                Project Intelligence Comparison Matrix
              </h2>
              <p className="text-xs text-[var(--color-ink-2)]">
                Compare architectural alignment, shared technologies, and consolidation opportunities.
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] transition-colors cursor-pointer"
            title="Close Modal (Esc)"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Project Selectors */}
        <div className="px-6 py-4 border-b border-[var(--color-rule)] bg-[var(--color-paper-2)] grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[var(--color-ink-2)]">Project A</label>
            <select
              value={projectAId}
              onChange={(e) => setProjectAId(e.target.value)}
              className="w-full px-3 py-2 text-xs rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)]"
            >
              {projects.map((p) => (
                <option key={p.id} value={p.id} disabled={p.id === projectBId}>
                  {p.title} ({p.category} • {p.status})
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[var(--color-ink-2)]">Project B</label>
            <select
              value={projectBId}
              onChange={(e) => setProjectBId(e.target.value)}
              className="w-full px-3 py-2 text-xs rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)]"
            >
              {projects.map((p) => (
                <option key={p.id} value={p.id} disabled={p.id === projectAId}>
                  {p.title} ({p.category} • {p.status})
                </option>
              ))}
            </select>
          </div>
        </div>

        {/* Comparison Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-6">
          {errorMessage && (
            <div className="p-3.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/35 text-xs text-[var(--color-danger)] flex items-start gap-2.5">
              <AlertCircle className="w-4 h-4 shrink-0 text-[var(--color-danger)] mt-0.5" />
              <div>{errorMessage}</div>
            </div>
          )}

          {isLoading ? (
            <div className="py-16 text-center space-y-3">
              <div className="w-7 h-7 border-2 border-[var(--color-accent)] border-t-transparent rounded-full animate-spin mx-auto" />
              <p className="text-xs text-[var(--color-ink-2)]">Evaluating technical overlap and synergies...</p>
            </div>
          ) : !comparisonResult || !projectADetail || !projectBDetail ? (
            <div className="py-16 text-center space-y-2">
              <HelpCircle className="w-8 h-8 text-[var(--color-muted)] mx-auto" />
              <p className="text-sm font-medium text-[var(--color-ink)]">Select two distinct projects to compare</p>
              <p className="text-xs text-[var(--color-muted)]">
                At least two projects must exist in the workspace to perform cross-comparison.
              </p>
            </div>
          ) : (
            <>
              {/* Architectural Alignment & Recommendation */}
              <div className="p-4 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-3">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Sparkles className="w-4 h-4 text-[var(--color-accent)]" />
                    <span className="text-xs font-semibold text-[var(--color-ink)]">
                      Architectural Alignment & Recommendation
                    </span>
                  </div>
                  <div
                    className={`px-3 py-1 rounded-full text-xs font-semibold  border ${
                      recBadgeColor[comparisonResult.recommendation] ||
                      "bg-[var(--color-surface)] text-[var(--color-ink)] border-[var(--color-rule)]"
                    }`}
                  >
                    {comparisonResult.recommendation}
                  </div>
                </div>

                <p className="text-xs text-[var(--color-ink)] leading-relaxed">
                  {comparisonResult.reasoning}
                </p>

                <div className="flex items-center gap-4 pt-2 border-t border-[var(--color-rule)] text-xs">
                  <span className="text-[var(--color-ink-2)]">
                    Overall Similarity Score:{" "}
                    <strong className="text-[var(--color-ink)]">
                      {(comparisonResult.similarity_score * 100).toFixed(1)}%
                    </strong>
                  </span>
                  <span className="text-[var(--color-muted)]">|</span>
                  <span className="text-[var(--color-muted)] text-[11px]">
                    Evaluates purpose, tech stack, and functional boundaries
                  </span>
                </div>
              </div>

              {/* Side-by-Side Comparison Grid */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                {/* Project A Card */}
                <div className="p-4 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-3">
                  <div className="flex items-start justify-between">
                    <div>
                      <span className="text-[10px] uppercase font-mono tracking-wider text-[var(--color-accent)]">
                        Project A
                      </span>
                      <h4 className="text-sm font-semibold text-[var(--color-ink)]">
                        {projectADetail.project.title}
                      </h4>
                    </div>
                    <Badge variant="outline" className="text-[10px] capitalize">
                      {projectADetail.project.status}
                    </Badge>
                  </div>

                  <p className="text-xs text-[var(--color-ink-2)] leading-relaxed">
                    {projectADetail.project.description || "No description provided."}
                  </p>

                  <div className="space-y-1.5 pt-2 border-t border-[var(--color-rule)]">
                    <span className="text-[11px] font-medium text-[var(--color-muted)]">Problem Statement</span>
                    <p className="text-xs text-[var(--color-ink)]">
                      {projectADetail.project.problem_statement || "None documented."}
                    </p>
                  </div>

                  <div className="space-y-1.5">
                    <span className="text-[11px] font-medium text-[var(--color-muted)]">Tech Stack</span>
                    <p className="text-xs font-mono text-[var(--color-ink)]">
                      {projectADetail.project.tech_stack || "None specified."}
                    </p>
                  </div>
                </div>

                {/* Project B Card */}
                <div className="p-4 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-3">
                  <div className="flex items-start justify-between">
                    <div>
                      <span className="text-[10px] uppercase font-mono tracking-wider text-[var(--color-accent)]">
                        Project B
                      </span>
                      <h4 className="text-sm font-semibold text-[var(--color-ink)]">
                        {projectBDetail.project.title}
                      </h4>
                    </div>
                    <Badge variant="outline" className="text-[10px] capitalize">
                      {projectBDetail.project.status}
                    </Badge>
                  </div>

                  <p className="text-xs text-[var(--color-ink-2)] leading-relaxed">
                    {projectBDetail.project.description || "No description provided."}
                  </p>

                  <div className="space-y-1.5 pt-2 border-t border-[var(--color-rule)]">
                    <span className="text-[11px] font-medium text-[var(--color-muted)]">Problem Statement</span>
                    <p className="text-xs text-[var(--color-ink)]">
                      {projectBDetail.project.problem_statement || "None documented."}
                    </p>
                  </div>

                  <div className="space-y-1.5">
                    <span className="text-[11px] font-medium text-[var(--color-muted)]">Tech Stack</span>
                    <p className="text-xs font-mono text-[var(--color-ink)]">
                      {projectBDetail.project.tech_stack || "None specified."}
                    </p>
                  </div>
                </div>
              </div>

              {/* Shared Elements & Detailed Evidence */}
              <div className="p-4 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-4">
                <h4 className="text-xs font-semibold  text-[var(--color-accent)]">
                  Detailed Comparison Evidence
                </h4>

                {/* Shared Technologies */}
                <div className="space-y-1.5">
                  <span className="text-xs font-medium text-[var(--color-ink-2)] flex items-center gap-1.5">
                    <Code2 className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                    Shared Technologies & Frameworks
                  </span>
                  {comparisonResult.shared_technologies.length > 0 ? (
                    <div className="flex flex-wrap gap-1.5">
                      {comparisonResult.shared_technologies.map((tech, idx) => (
                        <span
                          key={idx}
                          className="px-2.5 py-1 rounded-md bg-[var(--color-surface)] border border-[var(--color-rule)] text-xs font-mono text-[var(--color-accent)]"
                        >
                          {tech}
                        </span>
                      ))}
                    </div>
                  ) : (
                    <p className="text-xs text-[var(--color-muted)]">
                      No shared technologies detected between the two projects.
                    </p>
                  )}
                </div>

                {/* Shared Functional Keywords */}
                <div className="space-y-1.5 pt-2 border-t border-[var(--color-rule)]">
                  <span className="text-xs font-medium text-[var(--color-ink-2)] flex items-center gap-1.5">
                    <Layers className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                    Overlapping Domain Keywords & Concepts
                  </span>
                  {comparisonResult.overlapping_keywords.length > 0 ? (
                    <div className="flex flex-wrap gap-1.5">
                      {comparisonResult.overlapping_keywords.map((kw, idx) => (
                        <span
                          key={idx}
                          className="px-2.5 py-1 rounded-md bg-[var(--color-surface)] border border-[var(--color-rule)] text-xs text-[var(--color-ink)]"
                        >
                          {kw}
                        </span>
                      ))}
                    </div>
                  ) : (
                    <p className="text-xs text-[var(--color-muted)]">
                      Distinct functional vocabularies and domain boundaries.
                    </p>
                  )}
                </div>
              </div>
            </>
          )}
        </div>

        {/* Footer */}
        <div className="p-4 border-t border-[var(--color-rule)] bg-[var(--color-surface)] flex items-center justify-end">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Close
          </Button>
        </div>
      </div>
    </div>
  );
}
