import { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  FolderGit2,
  Lightbulb,
  Plus,
  Search,
  Scale,
  Sparkles,
  GitBranch,
  Trash2,
  AlertCircle,
  RefreshCw,
  X,
} from "lucide-react";
import { Button } from "../components/ui/Button";
import { Badge } from "../components/ui/Badge";
import { CreateProjectModal } from "../components/projects/CreateProjectModal";
import { ProjectDetailDrawer } from "../components/projects/ProjectDetailDrawer";
import { IdeaCaptureDrawer } from "../components/projects/IdeaCaptureDrawer";
import { OverlapReviewDrawer } from "../components/projects/OverlapReviewDrawer";
import { ProjectComparisonModal } from "../components/projects/ProjectComparisonModal";
import type {
  ProjectRecord,
  IdeaRecord,
  IdeaAnalysisRecord,
} from "../types/projects";

interface RepositoryRecord {
  id: string;
  name: string;
  repo_type: string;
  local_path: string | null;
  remote_url: string | null;
  default_branch: string | null;
  current_branch: string | null;
  last_commit_hash: string | null;
  detected_tech_stack: string | null;
  last_scanned_at: string | null;
}

interface ProjectsPageProps {
  isTauriEnv?: boolean;
}

export function ProjectsPage({ isTauriEnv = true }: ProjectsPageProps) {
  // Main data states
  const [projects, setProjects] = useState<ProjectRecord[]>([]);
  const [ideas, setIdeas] = useState<IdeaRecord[]>([]);
  const [repositories, setRepositories] = useState<RepositoryRecord[]>([]);
  const [analyses, setAnalyses] = useState<Record<string, IdeaAnalysisRecord>>({});

  const [activeTab, setActiveTab] = useState<"projects" | "ideas" | "repositories">("projects");
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Search & Filtering
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [categoryFilter, setCategoryFilter] = useState<string>("all");
  const [sortBy, setSortBy] = useState<"updated" | "title" | "progress">("updated");

  // Modals & Drawers state
  const [createProjectOpen, setCreateProjectOpen] = useState<boolean>(false);
  const [captureIdeaOpen, setCaptureIdeaOpen] = useState<boolean>(false);
  const [ideaToRefine, setIdeaToRefine] = useState<IdeaRecord | null>(null);

  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [comparisonModalOpen, setComparisonModalOpen] = useState<boolean>(false);
  const [comparisonProjectAId, setComparisonProjectAId] = useState<string | null>(null);

  // Overlap Review Drawer state
  const [reviewDrawerOpen, setReviewDrawerOpen] = useState<boolean>(false);
  const [reviewIdea, setReviewIdea] = useState<IdeaRecord | null>(null);
  const [reviewAnalysis, setReviewAnalysis] = useState<IdeaAnalysisRecord | null>(null);

  // Repository Registration & Scanning state
  const [registerRepoOpen, setRegisterRepoOpen] = useState<boolean>(false);
  const [newRepoName, setNewRepoName] = useState<string>("");
  const [newRepoPath, setNewRepoPath] = useState<string>("");
  const [scanningRepoId, setScanningRepoId] = useState<string | null>(null);

  // Load all primary data
  const loadData = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);

    try {
      const [projList, ideaList, repoList] = await Promise.all([
        invoke<ProjectRecord[]>("list_projects_cmd", {
          filter: {
            status: statusFilter === "all" ? null : statusFilter,
            category: categoryFilter === "all" ? null : categoryFilter,
            search: searchQuery.trim() || null,
          },
        }),
        invoke<IdeaRecord[]>("list_ideas_cmd"),
        invoke<RepositoryRecord[]>("list_repositories_cmd").catch(() => []),
      ]);

      setProjects(Array.isArray(projList) ? projList : []);
      setIdeas(Array.isArray(ideaList) ? ideaList : []);
      setRepositories(Array.isArray(repoList) ? repoList : []);

      // Fetch latest analysis for each idea in parallel
      if (Array.isArray(ideaList) && ideaList.length > 0) {
        const analysisEntries = await Promise.all(
          ideaList.map(async (idea) => {
            try {
              const res = await invoke<IdeaAnalysisRecord | null>("get_latest_idea_analysis_cmd", {
                ideaId: idea.id,
              });
              return res ? ([idea.id, res] as [string, IdeaAnalysisRecord]) : null;
            } catch {
              return null;
            }
          })
        );
        const map: Record<string, IdeaAnalysisRecord> = {};
        for (const entry of analysisEntries) {
          if (entry) map[entry[0]] = entry[1];
        }
        setAnalyses(map);
      }
    } catch (err: unknown) {
      console.warn("Failed to load projects data:", err);
      if (!isTauriEnv) {
        setProjects([]);
        setIdeas([]);
        setRepositories([]);
      } else {
        const msg =
          typeof err === "object" && err !== null && "message" in err
            ? (err as { message: string }).message
            : String(err);
        setErrorMessage(msg);
      }
    } finally {
      setIsLoading(false);
    }
  }, [searchQuery, statusFilter, categoryFilter, isTauriEnv]);

  useEffect(() => {
    loadData();
  }, [loadData]);

  // Derived metrics
  const metrics = useMemo(() => {
    const total = projects.length;
    const active = projects.filter((p) => p.status === "current" || p.status === "maintenance").length;
    const future = projects.filter((p) => p.status === "future").length;
    const completed = projects.filter((p) => p.status === "completed").length;
    const pendingAnalyses = Object.values(analyses).filter((a) => a.status === "pending").length;
    return { total, active, future, completed, ideasCount: ideas.length, pendingAnalyses };
  }, [projects, ideas, analyses]);

  // Sorted and searched projects
  const sortedProjects = useMemo(() => {
    const list = [...projects];
    list.sort((a, b) => {
      if (sortBy === "title") return a.title.localeCompare(b.title);
      if (sortBy === "progress") return b.progress_percentage - a.progress_percentage;
      return new Date(b.updated_at).getTime() - new Date(a.updated_at).getTime();
    });
    return list;
  }, [projects, sortBy]);

  // Filtered ideas
  const filteredIdeas = useMemo(() => {
    if (!searchQuery.trim()) return ideas;
    const q = searchQuery.toLowerCase();
    return ideas.filter(
      (i) =>
        i.title.toLowerCase().includes(q) ||
        i.raw_input.toLowerCase().includes(q) ||
        (i.summary && i.summary.toLowerCase().includes(q))
    );
  }, [ideas, searchQuery]);

  // Handlers
  async function handleDeleteProject(id: string, e: React.MouseEvent) {
    e.stopPropagation();
    if (!window.confirm("Are you sure you want to delete this project?")) return;
    try {
      await invoke<boolean>("delete_project_cmd", { id });
      loadData();
    } catch (err: unknown) {
      console.error("Failed to delete project:", err);
    }
  }

  async function handleDeleteIdea(id: string, e: React.MouseEvent) {
    e.stopPropagation();
    if (!window.confirm("Are you sure you want to delete this idea?")) return;
    try {
      await invoke<boolean>("delete_idea_cmd", { id });
      loadData();
    } catch (err: unknown) {
      console.error("Failed to delete idea:", err);
    }
  }

  async function handleRegisterRepo(e: React.FormEvent) {
    e.preventDefault();
    if (!newRepoName.trim() || !newRepoPath.trim()) return;
    try {
      await invoke<RepositoryRecord>("register_repository_cmd", {
        input: {
          name: newRepoName.trim(),
          repo_type: "local",
          local_path: newRepoPath.trim(),
        },
      });
      setRegisterRepoOpen(false);
      setNewRepoName("");
      setNewRepoPath("");
      loadData();
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      alert(`Registration failed: ${msg}`);
    }
  }

  async function handleScanRepo(id: string) {
    setScanningRepoId(id);
    try {
      await invoke("scan_local_repository_cmd", { repositoryId: id });
      loadData();
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      alert(`Scan failed: ${msg}`);
    } finally {
      setScanningRepoId(null);
    }
  }

  async function handleDeleteRepo(id: string) {
    if (!window.confirm("Are you sure you want to remove this repository?")) return;
    try {
      await invoke<boolean>("delete_repository_cmd", { id });
      loadData();
    } catch (err: unknown) {
      console.error("Failed to delete repo:", err);
    }
  }

  function handleOpenComparison(projAId?: string) {
    setComparisonProjectAId(projAId || null);
    setComparisonModalOpen(true);
  }

  function handleOpenReview(idea: IdeaRecord, analysis: IdeaAnalysisRecord) {
    setReviewIdea(idea);
    setReviewAnalysis(analysis);
    setReviewDrawerOpen(true);
  }

  return (
    <div className="flex-1 flex flex-col h-full bg-[#101214] text-[#f3f0ea] overflow-y-auto select-none">
      {/* Workspace Header */}
      <div className="px-8 pt-8 pb-6 border-b border-[#202428] bg-[#101214]">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 rounded-xl bg-[#d98b48]/15 border border-[#d98b48]/30 flex items-center justify-center text-[#d98b48] shadow-[0_0_16px_rgba(217,139,72,0.15)]">
              <FolderGit2 className="w-5 h-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h1 className="text-xl font-bold text-[#f3f0ea] tracking-tight">
                  Projects & Ideas Intelligence
                </h1>
                <Badge variant="accent" className="text-[10px] tracking-wider uppercase font-mono">
                  Phase 5
                </Badge>
              </div>
              <p className="text-xs text-[#a3a6a8] mt-0.5">
                Centralized workspace for software projects, ideas capture, repository scans, and overlap analysis.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2.5">
            <Button
              size="sm"
              variant="outline"
              onClick={() => handleOpenComparison()}
              className="text-xs h-9 gap-1.5"
            >
              <Scale className="w-4 h-4 text-[#d98b48]" />
              Compare Projects
            </Button>
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                setIdeaToRefine(null);
                setCaptureIdeaOpen(true);
              }}
              className="text-xs h-9 gap-1.5"
            >
              <Lightbulb className="w-4 h-4 text-[#d98b48]" />
              Capture Idea
            </Button>
            <Button
              size="sm"
              variant="accent"
              onClick={() => setCreateProjectOpen(true)}
              className="text-xs h-9 gap-1.5"
            >
              <Plus className="w-4 h-4" />
              New Project
            </Button>
          </div>
        </div>

        {/* Overview Metric Cards */}
        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3 mt-6">
          <div className="p-3.5 rounded-xl bg-[#14171a] border border-[#202428]">
            <span className="text-[11px] font-medium text-[#747a7d]">Total Projects</span>
            <div className="text-xl font-bold text-[#f3f0ea] mt-1">{metrics.total}</div>
          </div>
          <div className="p-3.5 rounded-xl bg-[#14171a] border border-[#202428]">
            <span className="text-[11px] font-medium text-emerald-400">Active / Current</span>
            <div className="text-xl font-bold text-emerald-400 mt-1">{metrics.active}</div>
          </div>
          <div className="p-3.5 rounded-xl bg-[#14171a] border border-[#202428]">
            <span className="text-[11px] font-medium text-amber-400">Future Backlog</span>
            <div className="text-xl font-bold text-amber-400 mt-1">{metrics.future}</div>
          </div>
          <div className="p-3.5 rounded-xl bg-[#14171a] border border-[#202428]">
            <span className="text-[11px] font-medium text-[#747a7d]">Completed</span>
            <div className="text-xl font-bold text-[#f3f0ea] mt-1">{metrics.completed}</div>
          </div>
          <div className="p-3.5 rounded-xl bg-[#14171a] border border-[#202428]">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-medium text-[#d98b48]">Ideas Captured</span>
              {metrics.pendingAnalyses > 0 && (
                <span className="px-1.5 py-0.2 rounded-full bg-amber-500/20 text-amber-300 text-[10px] font-mono">
                  {metrics.pendingAnalyses} pending
                </span>
              )}
            </div>
            <div className="text-xl font-bold text-[#d98b48] mt-1">{metrics.ideasCount}</div>
          </div>
        </div>

        {/* Tab Navigation */}
        <div className="flex items-center gap-1 mt-6 border-b border-[#202428]">
          <button
            onClick={() => setActiveTab("projects")}
            className={`px-4 py-2.5 text-xs font-medium border-b-2 transition-all cursor-pointer flex items-center gap-2 ${
              activeTab === "projects"
                ? "border-[#d98b48] text-[#f0b77d] font-semibold"
                : "border-transparent text-[#747a7d] hover:text-[#f3f0ea]"
            }`}
          >
            <FolderGit2 className="w-3.5 h-3.5" />
            Projects ({projects.length})
          </button>
          <button
            onClick={() => setActiveTab("ideas")}
            className={`px-4 py-2.5 text-xs font-medium border-b-2 transition-all cursor-pointer flex items-center gap-2 ${
              activeTab === "ideas"
                ? "border-[#d98b48] text-[#f0b77d] font-semibold"
                : "border-transparent text-[#747a7d] hover:text-[#f3f0ea]"
            }`}
          >
            <Lightbulb className="w-3.5 h-3.5" />
            Ideas Hub ({ideas.length})
            {metrics.pendingAnalyses > 0 && (
              <span className="w-2 h-2 rounded-full bg-[#d98b48] animate-pulse" />
            )}
          </button>
          <button
            onClick={() => setActiveTab("repositories")}
            className={`px-4 py-2.5 text-xs font-medium border-b-2 transition-all cursor-pointer flex items-center gap-2 ${
              activeTab === "repositories"
                ? "border-[#d98b48] text-[#f0b77d] font-semibold"
                : "border-transparent text-[#747a7d] hover:text-[#f3f0ea]"
            }`}
          >
            <GitBranch className="w-3.5 h-3.5" />
            Scanned Repositories ({repositories.length})
          </button>
        </div>
      </div>

      {/* Main Workspace Body */}
      <div className="p-8 space-y-6">
        {errorMessage && (
          <div className="p-4 rounded-xl bg-red-950/40 border border-red-800/60 text-xs text-red-200 flex items-start gap-3">
            <AlertCircle className="w-5 h-5 shrink-0 text-red-400 mt-0.5" />
            <div>
              <p className="font-semibold text-red-100">Unable to load workspace data</p>
              <p className="mt-0.5 text-red-300">{errorMessage}</p>
            </div>
          </div>
        )}

        {/* Toolbar: Search & Filters */}
        <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3">
          <div className="relative flex-1 max-w-md">
            <Search className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-[#747a7d]" />
            <input
              type="text"
              placeholder={`Search ${activeTab}...`}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-full pl-9 pr-4 py-2 text-xs rounded-xl bg-[#14171a] border border-[#202428] text-[#f3f0ea] placeholder-[#747a7d] focus:outline-none focus:border-[#d98b48]"
            />
          </div>

          {activeTab === "projects" && (
            <div className="flex items-center gap-2 overflow-x-auto pb-1 sm:pb-0">
              {/* Status Filter */}
              <select
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value)}
                className="px-3 py-1.5 text-xs rounded-xl bg-[#14171a] border border-[#202428] text-[#a3a6a8] focus:outline-none focus:border-[#d98b48]"
              >
                <option value="all">All Statuses</option>
                <option value="current">Current</option>
                <option value="future">Future</option>
                <option value="maintenance">Maintenance</option>
                <option value="completed">Completed</option>
                <option value="archived">Archived</option>
              </select>

              {/* Category Filter */}
              <select
                value={categoryFilter}
                onChange={(e) => setCategoryFilter(e.target.value)}
                className="px-3 py-1.5 text-xs rounded-xl bg-[#14171a] border border-[#202428] text-[#a3a6a8] focus:outline-none focus:border-[#d98b48]"
              >
                <option value="all">All Categories</option>
                <option value="software">Software</option>
                <option value="tool">Tool</option>
                <option value="infrastructure">Infrastructure</option>
                <option value="research">Research</option>
                <option value="creative">Creative</option>
              </select>

              {/* Sort Order */}
              <select
                value={sortBy}
                onChange={(e) => setSortBy(e.target.value as "updated" | "title" | "progress")}
                className="px-3 py-1.5 text-xs rounded-xl bg-[#14171a] border border-[#202428] text-[#a3a6a8] focus:outline-none focus:border-[#d98b48]"
              >
                <option value="updated">Recently Updated</option>
                <option value="title">Title (A-Z)</option>
                <option value="progress">Highest Progress</option>
              </select>
            </div>
          )}
        </div>

        {/* TAB 1: PROJECTS GRID */}
        {activeTab === "projects" && (
          <div>
            {isLoading ? (
              <div className="py-24 text-center space-y-3">
                <div className="w-8 h-8 border-2 border-[#d98b48] border-t-transparent rounded-full animate-spin mx-auto" />
                <p className="text-xs text-[#a3a6a8]">Loading projects...</p>
              </div>
            ) : sortedProjects.length === 0 ? (
              <div className="py-20 text-center rounded-2xl border border-dashed border-[#202428] bg-[#14171a]/50 p-8 space-y-3">
                <FolderGit2 className="w-10 h-10 text-[#747a7d] mx-auto" />
                <h3 className="text-sm font-semibold text-[#f3f0ea]">No projects found</h3>
                <p className="text-xs text-[#747a7d] max-w-sm mx-auto">
                  {searchQuery || statusFilter !== "all" || categoryFilter !== "all"
                    ? "Try adjusting your search query or status/category filters."
                    : "Create your first project or scan a local repository to populate this workspace."}
                </p>
                <Button
                  size="sm"
                  variant="accent"
                  onClick={() => setCreateProjectOpen(true)}
                  className="mt-2 text-xs gap-1.5"
                >
                  <Plus className="w-3.5 h-3.5" />
                  Create Project
                </Button>
              </div>
            ) : (
              <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
                {sortedProjects.map((project) => (
                  <div
                    key={project.id}
                    onClick={() => setSelectedProjectId(project.id)}
                    className="p-5 rounded-2xl bg-[#14171a] border border-[#202428] hover:border-[#d98b48]/50 hover:shadow-[0_0_20px_rgba(217,139,72,0.06)] transition-all cursor-pointer flex flex-col justify-between group space-y-4"
                  >
                    <div>
                      {/* Top Badges */}
                      <div className="flex items-center justify-between gap-2">
                        <Badge variant="outline" className="text-[10px] capitalize">
                          {project.category}
                        </Badge>
                        <div className="flex items-center gap-1.5">
                          <span
                            className={`px-2 py-0.5 rounded-full text-[10px] font-medium capitalize ${
                              project.status === "current"
                                ? "bg-emerald-950/60 text-emerald-300 border border-emerald-800/40"
                                : project.status === "future"
                                ? "bg-amber-950/60 text-amber-300 border border-amber-800/40"
                                : "bg-[#191d20] text-[#a3a6a8] border border-[#2d3338]"
                            }`}
                          >
                            {project.status}
                          </span>
                          <span className="text-[10px] text-[#747a7d] font-mono capitalize">
                            {project.priority}
                          </span>
                        </div>
                      </div>

                      {/* Title & Description */}
                      <h3 className="text-sm font-bold text-[#f3f0ea] group-hover:text-[#f0b77d] transition-colors mt-2">
                        {project.title}
                      </h3>
                      <p className="text-xs text-[#a3a6a8] line-clamp-2 mt-1 leading-relaxed">
                        {project.description || "No description provided."}
                      </p>

                      {/* Tech Stack Preview */}
                      {project.tech_stack && (
                        <div className="flex flex-wrap gap-1 mt-3">
                          {project.tech_stack.split(",").slice(0, 3).map((t, idx) => (
                            <span
                              key={idx}
                              className="px-2 py-0.5 rounded bg-[#191d20] border border-[#2d3338] text-[10px] font-mono text-[#a3a6a8]"
                            >
                              {t.trim()}
                            </span>
                          ))}
                          {project.tech_stack.split(",").length > 3 && (
                            <span className="text-[10px] text-[#747a7d] px-1 self-center">
                              +{project.tech_stack.split(",").length - 3}
                            </span>
                          )}
                        </div>
                      )}
                    </div>

                    {/* Bottom Progress & Actions */}
                    <div className="pt-3 border-t border-[#202428] space-y-2">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="text-[#747a7d]">Progress</span>
                        <span className="font-semibold text-[#d98b48]">
                          {project.progress_percentage.toFixed(0)}%
                        </span>
                      </div>
                      <div className="w-full h-1.5 rounded-full bg-[#191d20] overflow-hidden">
                        <div
                          className="h-full bg-[#d98b48] rounded-full transition-all duration-300"
                          style={{ width: `${Math.min(project.progress_percentage, 100)}%` }}
                        />
                      </div>
                      <div className="flex items-center justify-between pt-1 text-[11px] text-[#747a7d]">
                        <span>Updated {new Date(project.updated_at).toLocaleDateString()}</span>
                        <div className="flex items-center gap-1.5 opacity-0 group-hover:opacity-100 transition-opacity">
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              handleOpenComparison(project.id);
                            }}
                            className="p-1 rounded text-[#747a7d] hover:text-[#d98b48] hover:bg-[#191d20]"
                            title="Compare Project"
                          >
                            <Scale className="w-3.5 h-3.5" />
                          </button>
                          <button
                            onClick={(e) => handleDeleteProject(project.id, e)}
                            className="p-1 rounded text-[#747a7d] hover:text-red-400 hover:bg-red-950/40"
                            title="Delete Project"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* TAB 2: IDEAS HUB */}
        {activeTab === "ideas" && (
          <div className="space-y-4">
            {filteredIdeas.length === 0 ? (
              <div className="py-20 text-center rounded-2xl border border-dashed border-[#202428] bg-[#14171a]/50 p-8 space-y-3">
                <Lightbulb className="w-10 h-10 text-[#747a7d] mx-auto" />
                <h3 className="text-sm font-semibold text-[#f3f0ea]">No ideas captured yet</h3>
                <p className="text-xs text-[#747a7d] max-w-sm mx-auto">
                  Jot down rough technical thoughts, prospective tools, or features. Run overlap analysis to evaluate synergies with active projects.
                </p>
                <Button
                  size="sm"
                  variant="accent"
                  onClick={() => {
                    setIdeaToRefine(null);
                    setCaptureIdeaOpen(true);
                  }}
                  className="mt-2 text-xs gap-1.5"
                >
                  <Plus className="w-3.5 h-3.5" />
                  Quick Capture Idea
                </Button>
              </div>
            ) : (
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                {filteredIdeas.map((idea) => {
                  const analysis = analyses[idea.id];
                  return (
                    <div
                      key={idea.id}
                      className="p-5 rounded-2xl bg-[#14171a] border border-[#202428] hover:border-[#2d3338] transition-all flex flex-col justify-between space-y-3"
                    >
                      <div className="space-y-2">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-xs font-semibold text-[#f3f0ea] truncate">
                            {idea.title}
                          </span>
                          <Badge variant="outline" className="text-[10px] capitalize shrink-0">
                            {idea.status}
                          </Badge>
                        </div>

                        <p className="text-xs text-[#a3a6a8] line-clamp-3 leading-relaxed">
                          {idea.raw_input}
                        </p>

                        {idea.summary && (
                          <div className="text-[11px] text-[#747a7d] pt-1">
                            <span className="font-medium text-[#a3a6a8]">Summary: </span>
                            {idea.summary}
                          </div>
                        )}
                      </div>

                      {/* Overlap Intelligence Snapshot */}
                      {analysis && (
                        <div className="p-3 rounded-xl bg-[#191d20] border border-[#2d3338] space-y-2">
                          <div className="flex items-center justify-between">
                            <div className="flex items-center gap-1.5">
                              <Sparkles className="w-3.5 h-3.5 text-[#d98b48]" />
                              <span className="text-[11px] text-[#a3a6a8] font-medium">Recommendation:</span>
                            </div>
                            <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wider bg-[#d98b48]/15 text-[#f0b77d] border border-[#d98b48]/30 font-mono">
                              {analysis.recommendation}
                            </span>
                          </div>
                          <p className="text-xs text-[#f3f0ea] line-clamp-2 leading-relaxed">
                            {analysis.reasoning}
                          </p>
                          <div className="flex items-center justify-between pt-1">
                            <span className="text-[10px] text-[#747a7d] font-mono">
                              Match: {(analysis.deterministic_score * 100).toFixed(0)}% • Status: {analysis.status}
                            </span>
                            <button
                              onClick={() => handleOpenReview(idea, analysis)}
                              className="text-xs text-[#d98b48] hover:text-[#f0b77d] font-medium cursor-pointer"
                            >
                              Review & Decide →
                            </button>
                          </div>
                        </div>
                      )}

                      {/* Idea Card Footer */}
                      <div className="flex items-center justify-between pt-2 border-t border-[#202428]">
                        <span className="text-[10px] text-[#747a7d]">
                          Captured {new Date(idea.created_at).toLocaleDateString()}
                        </span>
                        <div className="flex items-center gap-2">
                          <Button
                            size="sm"
                            variant="outline"
                            onClick={() => {
                              setIdeaToRefine(idea);
                              setCaptureIdeaOpen(true);
                            }}
                            className="text-xs h-7 px-2.5"
                          >
                            Refine
                          </Button>
                          <button
                            onClick={(e) => handleDeleteIdea(idea.id, e)}
                            className="p-1 rounded text-[#747a7d] hover:text-red-400 hover:bg-red-950/40"
                            title="Delete Idea"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* TAB 3: SCANNED REPOSITORIES */}
        {activeTab === "repositories" && (
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <span className="text-xs text-[#a3a6a8]">
                Read-only technical profiles of local and connected repositories.
              </span>
              <Button
                size="sm"
                variant="accent"
                onClick={() => setRegisterRepoOpen(true)}
                className="text-xs h-8 gap-1.5"
              >
                <Plus className="w-3.5 h-3.5" />
                Register Local Repo
              </Button>
            </div>

            {repositories.length === 0 ? (
              <div className="py-20 text-center rounded-2xl border border-dashed border-[#202428] bg-[#14171a]/50 p-8 space-y-3">
                <GitBranch className="w-10 h-10 text-[#747a7d] mx-auto" />
                <h3 className="text-sm font-semibold text-[#f3f0ea]">No scanned repositories</h3>
                <p className="text-xs text-[#747a7d] max-w-sm mx-auto">
                  Local repository inspection runs strictly read-only and extracts branch, commit, manifest files, and framework configurations.
                </p>
                <Button
                  size="sm"
                  variant="accent"
                  onClick={() => setRegisterRepoOpen(true)}
                  className="mt-2 text-xs gap-1.5"
                >
                  <Plus className="w-3.5 h-3.5" />
                  Register Local Repo
                </Button>
              </div>
            ) : (
              <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
                {repositories.map((repo) => (
                  <div
                    key={repo.id}
                    className="p-5 rounded-2xl bg-[#14171a] border border-[#202428] flex flex-col justify-between space-y-3"
                  >
                    <div className="space-y-2">
                      <div className="flex items-center justify-between">
                        <span className="text-sm font-bold text-[#f3f0ea]">{repo.name}</span>
                        <Badge variant="outline" className="text-[10px] uppercase font-mono">
                          {repo.repo_type}
                        </Badge>
                      </div>

                      {repo.local_path && (
                        <p className="text-xs font-mono text-[#747a7d] truncate" title={repo.local_path}>
                          {repo.local_path}
                        </p>
                      )}

                      <div className="flex items-center gap-3 text-xs text-[#a3a6a8]">
                        {repo.current_branch && (
                          <div className="flex items-center gap-1">
                            <GitBranch className="w-3.5 h-3.5 text-[#d98b48]" />
                            <span>{repo.current_branch}</span>
                          </div>
                        )}
                        {repo.last_commit_hash && (
                          <span className="font-mono text-[10px] text-[#747a7d]">
                            {repo.last_commit_hash.slice(0, 7)}
                          </span>
                        )}
                      </div>

                      {repo.detected_tech_stack && (
                        <div className="pt-2 border-t border-[#202428]">
                          <span className="text-[10px] font-medium text-[#747a7d] uppercase tracking-wider">
                            Detected Tech
                          </span>
                          <p className="text-xs font-mono text-[#f0b77d] mt-0.5">
                            {repo.detected_tech_stack}
                          </p>
                        </div>
                      )}
                    </div>

                    <div className="flex items-center justify-between pt-2 border-t border-[#202428]">
                      <span className="text-[10px] text-[#747a7d]">
                        {repo.last_scanned_at
                          ? `Scanned ${new Date(repo.last_scanned_at).toLocaleDateString()}`
                          : "Never scanned"}
                      </span>
                      <div className="flex items-center gap-1.5">
                        <Button
                          size="sm"
                          variant="outline"
                          isLoading={scanningRepoId === repo.id}
                          onClick={() => handleScanRepo(repo.id)}
                          className="text-xs h-7 px-2.5 gap-1"
                        >
                          <RefreshCw className="w-3 h-3" />
                          Scan
                        </Button>
                        <button
                          onClick={() => handleDeleteRepo(repo.id)}
                          className="p-1 rounded text-[#747a7d] hover:text-red-400 hover:bg-red-950/40"
                          title="Remove Repository"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Register Repository Modal */}
      {registerRepoOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-xs">
          <div className="w-full max-w-md bg-[#101214] border border-[#202428] rounded-2xl shadow-2xl overflow-hidden p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-[#202428] pb-3">
              <div className="flex items-center gap-2">
                <GitBranch className="w-4 h-4 text-[#d98b48]" />
                <h3 className="text-sm font-semibold text-[#f3f0ea]">Register Local Repository</h3>
              </div>
              <button
                onClick={() => setRegisterRepoOpen(false)}
                className="text-[#747a7d] hover:text-[#f3f0ea]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handleRegisterRepo} className="space-y-3">
              <div className="space-y-1">
                <label className="text-xs font-medium text-[#a3a6a8]">Repository Name</label>
                <input
                  type="text"
                  placeholder="e.g. personal-desktop-hub"
                  value={newRepoName}
                  onChange={(e) => setNewRepoName(e.target.value)}
                  className="w-full px-3 py-1.5 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48]"
                />
              </div>

              <div className="space-y-1">
                <label className="text-xs font-medium text-[#a3a6a8]">Absolute Directory Path</label>
                <input
                  type="text"
                  placeholder="/home/user/Projects/my-project"
                  value={newRepoPath}
                  onChange={(e) => setNewRepoPath(e.target.value)}
                  className="w-full px-3 py-1.5 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48] font-mono"
                />
                <p className="text-[10px] text-[#747a7d]">
                  Inspection is read-only. Scripts and build commands are never executed.
                </p>
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={() => setRegisterRepoOpen(false)}
                >
                  Cancel
                </Button>
                <Button type="submit" variant="accent" size="sm">
                  Register
                </Button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* MODALS & DRAWERS */}
      <CreateProjectModal
        isOpen={createProjectOpen}
        onClose={() => setCreateProjectOpen(false)}
        onProjectCreated={() => {
          loadData();
        }}
      />

      <ProjectDetailDrawer
        isOpen={Boolean(selectedProjectId)}
        projectId={selectedProjectId}
        onClose={() => setSelectedProjectId(null)}
        onProjectUpdated={() => {
          loadData();
        }}
        onOpenComparison={(id) => {
          setSelectedProjectId(null);
          handleOpenComparison(id);
        }}
      />

      <IdeaCaptureDrawer
        isOpen={captureIdeaOpen}
        ideaToEdit={ideaToRefine}
        onClose={() => {
          setCaptureIdeaOpen(false);
          setIdeaToRefine(null);
        }}
        onSaved={() => {
          loadData();
        }}
        onViewAnalysis={(idea, analysis) => {
          setCaptureIdeaOpen(false);
          handleOpenReview(idea, analysis);
        }}
      />

      <OverlapReviewDrawer
        isOpen={reviewDrawerOpen}
        idea={reviewIdea}
        analysis={reviewAnalysis}
        onClose={() => {
          setReviewDrawerOpen(false);
          setReviewIdea(null);
          setReviewAnalysis(null);
        }}
        onAnalysisUpdated={(updated) => {
          setReviewAnalysis(updated);
          loadData();
        }}
        onOpenProject={(projId) => {
          setReviewDrawerOpen(false);
          setSelectedProjectId(projId);
        }}
      />

      <ProjectComparisonModal
        isOpen={comparisonModalOpen}
        projects={projects}
        initialProjectAId={comparisonProjectAId}
        onClose={() => {
          setComparisonModalOpen(false);
          setComparisonProjectAId(null);
        }}
      />
    </div>
  );
}
