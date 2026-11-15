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
    merge: "bg-amber-950/60 text-amber-300 border-amber-700/50",
    modularize: "bg-blue-950/60 text-blue-300 border-blue-700/50",
    shared_library: "bg-purple-950/60 text-purple-300 border-purple-700/50",
    independent: "bg-teal-950/60 text-teal-300 border-teal-700/50",
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-xs transition-opacity duration-200">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="comparison-title"
        className="w-full max-w-4xl max-h-[90vh] bg-[#101214] border border-[#202428] rounded-2xl shadow-2xl flex flex-col overflow-hidden animate-in zoom-in-95 duration-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-[#202428] bg-[#14171a]">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-lg bg-[#d98b48]/10 border border-[#d98b48]/30 flex items-center justify-center text-[#d98b48]">
              <Scale className="w-5 h-5" />
            </div>
            <div>
              <h2 id="comparison-title" className="text-base font-semibold text-[#f3f0ea]">
                Project Intelligence Comparison Matrix
              </h2>
              <p className="text-xs text-[#a3a6a8]">
                Compare architectural alignment, shared technologies, and consolidation opportunities.
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-[#747a7d] hover:text-[#f3f0ea] hover:bg-[#191d20] transition-colors cursor-pointer"
            title="Close Modal (Esc)"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Project Selectors */}
        <div className="px-6 py-4 border-b border-[#202428] bg-[#121517] grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#a3a6a8]">Project A</label>
            <select
              value={projectAId}
              onChange={(e) => setProjectAId(e.target.value)}
              className="w-full px-3 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48]"
            >
              {projects.map((p) => (
                <option key={p.id} value={p.id} disabled={p.id === projectBId}>
                  {p.title} ({p.category} • {p.status})
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#a3a6a8]">Project B</label>
            <select
              value={projectBId}
              onChange={(e) => setProjectBId(e.target.value)}
              className="w-full px-3 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48]"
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
            <div className="p-3.5 rounded-lg bg-red-950/40 border border-red-800/60 text-xs text-red-200 flex items-start gap-2.5">
              <AlertCircle className="w-4 h-4 shrink-0 text-red-400 mt-0.5" />
              <div>{errorMessage}</div>
            </div>
          )}

          {isLoading ? (
            <div className="py-16 text-center space-y-3">
              <div className="w-7 h-7 border-2 border-[#d98b48] border-t-transparent rounded-full animate-spin mx-auto" />
              <p className="text-xs text-[#a3a6a8]">Evaluating technical overlap and synergies...</p>
            </div>
          ) : !comparisonResult || !projectADetail || !projectBDetail ? (
            <div className="py-16 text-center space-y-2">
              <HelpCircle className="w-8 h-8 text-[#747a7d] mx-auto" />
              <p className="text-sm font-medium text-[#f3f0ea]">Select two distinct projects to compare</p>
              <p className="text-xs text-[#747a7d]">
                At least two projects must exist in the workspace to perform cross-comparison.
              </p>
            </div>
          ) : (
            <>
              {/* Architectural Alignment & Recommendation */}
              <div className="p-4 rounded-xl bg-[#14171a] border border-[#202428] space-y-3">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Sparkles className="w-4 h-4 text-[#d98b48]" />
                    <span className="text-xs font-semibold text-[#f3f0ea]">
                      Architectural Alignment & Recommendation
                    </span>
                  </div>
                  <div
                    className={`px-3 py-1 rounded-full text-xs font-semibold uppercase tracking-wider border ${
                      recBadgeColor[comparisonResult.recommendation] ||
                      "bg-[#191d20] text-[#f3f0ea] border-[#2d3338]"
                    }`}
                  >
                    {comparisonResult.recommendation}
                  </div>
                </div>

                <p className="text-xs text-[#f3f0ea] leading-relaxed">
                  {comparisonResult.reasoning}
                </p>

                <div className="flex items-center gap-4 pt-2 border-t border-[#202428] text-xs">
                  <span className="text-[#a3a6a8]">
                    Overall Similarity Score:{" "}
                    <strong className="text-[#f3f0ea]">
                      {(comparisonResult.similarity_score * 100).toFixed(1)}%
                    </strong>
                  </span>
                  <span className="text-[#747a7d]">|</span>
                  <span className="text-[#747a7d] text-[11px]">
                    Evaluates purpose, tech stack, and functional boundaries
                  </span>
                </div>
              </div>

              {/* Side-by-Side Comparison Grid */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                {/* Project A Card */}
                <div className="p-4 rounded-xl bg-[#14171a] border border-[#202428] space-y-3">
                  <div className="flex items-start justify-between">
                    <div>
                      <span className="text-[10px] uppercase font-mono tracking-wider text-[#d98b48]">
                        Project A
                      </span>
                      <h4 className="text-sm font-semibold text-[#f3f0ea]">
                        {projectADetail.project.title}
                      </h4>
                    </div>
                    <Badge variant="outline" className="text-[10px] capitalize">
                      {projectADetail.project.status}
                    </Badge>
                  </div>

                  <p className="text-xs text-[#a3a6a8] leading-relaxed">
                    {projectADetail.project.description || "No description provided."}
                  </p>

                  <div className="space-y-1.5 pt-2 border-t border-[#202428]">
                    <span className="text-[11px] font-medium text-[#747a7d]">Problem Statement</span>
                    <p className="text-xs text-[#f3f0ea]">
                      {projectADetail.project.problem_statement || "None documented."}
                    </p>
                  </div>

                  <div className="space-y-1.5">
                    <span className="text-[11px] font-medium text-[#747a7d]">Tech Stack</span>
                    <p className="text-xs font-mono text-[#f3f0ea]">
                      {projectADetail.project.tech_stack || "None specified."}
                    </p>
                  </div>
                </div>

                {/* Project B Card */}
                <div className="p-4 rounded-xl bg-[#14171a] border border-[#202428] space-y-3">
                  <div className="flex items-start justify-between">
                    <div>
                      <span className="text-[10px] uppercase font-mono tracking-wider text-[#d98b48]">
                        Project B
                      </span>
                      <h4 className="text-sm font-semibold text-[#f3f0ea]">
                        {projectBDetail.project.title}
                      </h4>
                    </div>
                    <Badge variant="outline" className="text-[10px] capitalize">
                      {projectBDetail.project.status}
                    </Badge>
                  </div>

                  <p className="text-xs text-[#a3a6a8] leading-relaxed">
                    {projectBDetail.project.description || "No description provided."}
                  </p>

                  <div className="space-y-1.5 pt-2 border-t border-[#202428]">
                    <span className="text-[11px] font-medium text-[#747a7d]">Problem Statement</span>
                    <p className="text-xs text-[#f3f0ea]">
                      {projectBDetail.project.problem_statement || "None documented."}
                    </p>
                  </div>

                  <div className="space-y-1.5">
                    <span className="text-[11px] font-medium text-[#747a7d]">Tech Stack</span>
                    <p className="text-xs font-mono text-[#f3f0ea]">
                      {projectBDetail.project.tech_stack || "None specified."}
                    </p>
                  </div>
                </div>
              </div>

              {/* Shared Elements & Detailed Evidence */}
              <div className="p-4 rounded-xl bg-[#14171a] border border-[#202428] space-y-4">
                <h4 className="text-xs font-semibold uppercase tracking-wider text-[#d98b48]">
                  Detailed Comparison Evidence
                </h4>

                {/* Shared Technologies */}
                <div className="space-y-1.5">
                  <span className="text-xs font-medium text-[#a3a6a8] flex items-center gap-1.5">
                    <Code2 className="w-3.5 h-3.5 text-[#d98b48]" />
                    Shared Technologies & Frameworks
                  </span>
                  {comparisonResult.shared_technologies.length > 0 ? (
                    <div className="flex flex-wrap gap-1.5">
                      {comparisonResult.shared_technologies.map((tech, idx) => (
                        <span
                          key={idx}
                          className="px-2.5 py-1 rounded-md bg-[#191d20] border border-[#2d3338] text-xs font-mono text-[#f0b77d]"
                        >
                          {tech}
                        </span>
                      ))}
                    </div>
                  ) : (
                    <p className="text-xs text-[#747a7d]">
                      No shared technologies detected between the two projects.
                    </p>
                  )}
                </div>

                {/* Shared Functional Keywords */}
                <div className="space-y-1.5 pt-2 border-t border-[#202428]">
                  <span className="text-xs font-medium text-[#a3a6a8] flex items-center gap-1.5">
                    <Layers className="w-3.5 h-3.5 text-[#d98b48]" />
                    Overlapping Domain Keywords & Concepts
                  </span>
                  {comparisonResult.overlapping_keywords.length > 0 ? (
                    <div className="flex flex-wrap gap-1.5">
                      {comparisonResult.overlapping_keywords.map((kw, idx) => (
                        <span
                          key={idx}
                          className="px-2.5 py-1 rounded-md bg-[#191d20] border border-[#2d3338] text-xs text-[#f3f0ea]"
                        >
                          {kw}
                        </span>
                      ))}
                    </div>
                  ) : (
                    <p className="text-xs text-[#747a7d]">
                      Distinct functional vocabularies and domain boundaries.
                    </p>
                  )}
                </div>
              </div>
            </>
          )}
        </div>

        {/* Footer */}
        <div className="p-4 border-t border-[#202428] bg-[#14171a] flex items-center justify-end">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Close
          </Button>
        </div>
      </div>
    </div>
  );
}
