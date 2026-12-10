import { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { useEscapeKey } from "../hooks/useEscapeKey";
import { useInboxSyncRefresh } from "../hooks/useInboxSyncRefresh";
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

  useEscapeKey(registerRepoOpen, () => setRegisterRepoOpen(false));

  const debouncedSearch = useDebouncedValue(searchQuery, 150);

  // Load projects (filtered server-side, debounced on search)
  const loadProjects = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);
    try {
      const projList = await invoke<ProjectRecord[]>("list_projects_cmd", {
        filter: {
          status: statusFilter === "all" ? null : statusFilter,
          category: categoryFilter === "all" ? null : categoryFilter,
          search: debouncedSearch.trim() || null,
        },
      });
      setProjects(Array.isArray(projList) ? projList : []);
    } catch (err: unknown) {
      console.warn("Failed to load projects data:", err);
      if (!isTauriEnv) {
        setProjects([]);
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
  }, [debouncedSearch, statusFilter, categoryFilter, isTauriEnv]);

  // Load ideas, their latest analyses, and repositories (independent of project search/filters)
  const loadIdeasAndRepos = useCallback(async () => {
    try {
      const [ideaList, repoList] = await Promise.all([
        invoke<IdeaRecord[]>("list_ideas_cmd"),
        invoke<RepositoryRecord[]>("list_repositories_cmd").catch(() => []),
      ]);
      const safeIdeas = Array.isArray(ideaList) ? ideaList : [];
      setIdeas(safeIdeas);
      setRepositories(Array.isArray(repoList) ? repoList : []);

      if (safeIdeas.length > 0) {
        const analysisEntries = await Promise.all(
          safeIdeas.map(async (idea) => {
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
      } else {
        setAnalyses({});
      }
    } catch {
      if (!isTauriEnv) {
        setIdeas([]);
        setRepositories([]);
      }
    }
  }, [isTauriEnv]);

  // Combined refresh helper for mutations
  useInboxSyncRefresh(() => {
    void loadData();
  });

  const loadData = useCallback(async () => {
    await Promise.all([loadProjects(), loadIdeasAndRepos()]);
  }, [loadProjects, loadIdeasAndRepos]);

  useEffect(() => {
    loadProjects();
  }, [loadProjects]);

  useEffect(() => {
    loadIdeasAndRepos();
  }, [loadIdeasAndRepos]);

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
    <div className="flex-1 flex flex-col text-[var(--color-ink)] max-w-7xl mx-auto w-full space-y-6">
      {/* Workspace Header */}
      <div className="space-y-6 pt-1">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="w-10 h-10 rounded-xl bg-[var(--color-accent-soft)] flex items-center justify-center text-[var(--color-accent)] shrink-0">
              <FolderGit2 className="w-5 h-5" />
            </div>
            <div>
              <h1 className="text-2xl font-bold text-[var(--color-ink)] tracking-tight">
                Projects
              </h1>
              <p className="text-xs text-[var(--color-ink-2)] mt-0.5">
                Track your coding projects, ideas, and local folders.
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <Button
              size="sm"
              variant="outline"
              onClick={() => handleOpenComparison()}
              className="text-xs h-9 gap-1.5"
            >
              <Scale className="w-4 h-4 text-[var(--color-accent)]" />
              Compare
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
              <Lightbulb className="w-4 h-4 text-[var(--color-accent)]" />
              New Idea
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

        {/* Overview Spatial Metric Cards */}
        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3.5">
          <div className="p-4 rounded-2xl spatial-card">
            <span className="text-[11px] font-medium text-[var(--color-muted)]">Total</span>
            <div className="text-2xl font-bold font-mono tabular-nums text-[var(--color-ink)] mt-1">{metrics.total}</div>
          </div>
          <div className="p-4 rounded-2xl spatial-card">
            <span className="text-[11px] font-medium text-[var(--color-ok)]">Active</span>
            <div className="text-2xl font-bold font-mono tabular-nums text-[var(--color-ok)] mt-1">{metrics.active}</div>
          </div>
          <div className="p-4 rounded-2xl spatial-card">
            <span className="text-[11px] font-medium text-[var(--color-accent)]">Planned</span>
            <div className="text-2xl font-bold font-mono tabular-nums text-[var(--color-accent)] mt-1">{metrics.future}</div>
          </div>
          <div className="p-4 rounded-2xl spatial-card">
            <span className="text-[11px] font-medium text-[var(--color-muted)]">Done</span>
            <div className="text-2xl font-bold font-mono tabular-nums text-[var(--color-ink)] mt-1">{metrics.completed}</div>
          </div>
          <div className="p-4 rounded-2xl spatial-card">
            <div className="flex items-center justify-between gap-1">
              <span className="text-[11px] font-medium text-[var(--color-accent)]">Ideas</span>
              {metrics.pendingAnalyses > 0 && (
                <span className="px-2 py-0.5 rounded-full bg-[var(--color-warn-soft)] text-[var(--color-warn)] text-[10px] font-mono">
                  {metrics.pendingAnalyses} pending
                </span>
              )}
            </div>
            <div className="text-2xl font-bold font-mono tabular-nums text-[var(--color-accent)] mt-1">{metrics.ideasCount}</div>
          </div>
        </div>

        {/* Spatial Pill Tab Navigation */}
        <div className="inline-flex items-center gap-1 p-1 rounded-2xl spatial-card max-w-full overflow-x-auto">
          <button
            type="button"
            onClick={() => setActiveTab("projects")}
            className={`px-4 py-2 rounded-xl text-xs font-medium transition-all cursor-pointer flex items-center gap-2 shrink-0 ${
              activeTab === "projects"
                ? "bg-[var(--color-accent-soft)] text-[var(--color-accent)] font-semibold"
                : "text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/60"
            }`}
          >
            <FolderGit2 className="w-3.5 h-3.5" />
            Projects ({projects.length})
          </button>
          <button
            type="button"
            onClick={() => setActiveTab("ideas")}
            className={`px-4 py-2 rounded-xl text-xs font-medium transition-all cursor-pointer flex items-center gap-2 shrink-0 ${
              activeTab === "ideas"
                ? "bg-[var(--color-accent-soft)] text-[var(--color-accent)] font-semibold"
                : "text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/60"
            }`}
          >
            <Lightbulb className="w-3.5 h-3.5" />
            Ideas Hub ({ideas.length})
            {metrics.pendingAnalyses > 0 && (
              <span className="w-2 h-2 rounded-full bg-[var(--color-accent)] animate-pulse" />
            )}
          </button>
          <button
            type="button"
            onClick={() => setActiveTab("repositories")}
            className={`px-4 py-2 rounded-xl text-xs font-medium transition-all cursor-pointer flex items-center gap-2 shrink-0 ${
              activeTab === "repositories"
                ? "bg-[var(--color-accent-soft)] text-[var(--color-accent)] font-semibold"
                : "text-[var(--color-ink-2)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)]/60"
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
          <div className="p-4 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 text-xs text-[var(--color-danger)] flex items-start gap-3">
            <AlertCircle className="w-5 h-5 shrink-0 text-[var(--color-danger)] mt-0.5" />
            <div>
              <p className="font-semibold text-red-100">Unable to load workspace data</p>
              <p className="mt-0.5 text-[var(--color-danger)]">{errorMessage}</p>
            </div>
          </div>
        )}

        {/* Toolbar: Search & Filters */}
        <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3">
          <div className="relative flex-1 max-w-md">
            <Search className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--color-muted)]" />
            <input
              type="text"
              placeholder={`Search ${activeTab}...`}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-full pl-9 pr-4 py-2 text-xs rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
            />
          </div>

          {activeTab === "projects" && (
            <div className="flex items-center gap-2 overflow-x-auto pb-1 sm:pb-0">
              {/* Status Filter */}
              <select
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value)}
                className="px-3 py-1.5 text-xs rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] focus:outline-none focus:border-[var(--color-accent)]"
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
                className="px-3 py-1.5 text-xs rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] focus:outline-none focus:border-[var(--color-accent)]"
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
                className="px-3 py-1.5 text-xs rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] focus:outline-none focus:border-[var(--color-accent)]"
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
                <div className="w-8 h-8 border-2 border-[var(--color-accent)] border-t-transparent rounded-full animate-spin mx-auto" />
                <p className="text-xs text-[var(--color-ink-2)]">Loading projects...</p>
              </div>
            ) : sortedProjects.length === 0 ? (
              <div className="py-20 text-center rounded-2xl border border-dashed border-[var(--color-rule-subtle)] bg-[var(--color-surface)] p-8 space-y-3">
                <FolderGit2 className="w-10 h-10 text-[var(--color-muted)] mx-auto" />
                <h3 className="text-sm font-semibold text-[var(--color-ink)]">No projects found</h3>
                <p className="text-xs text-[var(--color-muted)] max-w-sm mx-auto">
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
                    className="p-5 rounded-2xl spatial-card hover:-translate-y-0.5 cursor-pointer flex flex-col justify-between group space-y-4"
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
                                ? "bg-[var(--color-ok-soft)] text-[var(--color-ok)] border border-[var(--color-ok)]"
                                : project.status === "future"
                                ? "bg-[var(--color-warn-soft)] text-[var(--color-warn)] border border-[var(--color-warn)]/40"
                                : "bg-[var(--color-surface)] text-[var(--color-ink-2)] border border-[var(--color-rule-subtle)]"
                            }`}
                          >
                            {project.status}
                          </span>
                          <span className="text-[10px] text-[var(--color-muted)] font-mono capitalize">
                            {project.priority}
                          </span>
                        </div>
                      </div>

                      {/* Title & Description */}
                      <h3 className="text-sm font-bold text-[var(--color-ink)] group-hover:text-[var(--color-accent)] transition-colors mt-2">
                        {project.title}
                      </h3>
                      <p className="text-xs text-[var(--color-ink-2)] line-clamp-2 mt-1 leading-relaxed">
                        {project.description || "No description provided."}
                      </p>

                      {/* Tech Stack Preview */}
                      {project.tech_stack && (
                        <div className="flex flex-wrap gap-1 mt-3">
                          {project.tech_stack.split(",").slice(0, 3).map((t, idx) => (
                            <span
                              key={idx}
                              className="px-2 py-0.5 rounded bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[10px] font-mono text-[var(--color-ink-2)]"
                            >
                              {t.trim()}
                            </span>
                          ))}
                          {project.tech_stack.split(",").length > 3 && (
                            <span className="text-[10px] text-[var(--color-muted)] px-1 self-center">
                              +{project.tech_stack.split(",").length - 3}
                            </span>
                          )}
                        </div>
                      )}
                    </div>

                    {/* Bottom Progress & Actions */}
                    <div className="pt-3 border-t border-[var(--color-rule-subtle)] space-y-2">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="text-[var(--color-muted)]">Progress</span>
                        <span className="font-semibold text-[var(--color-accent)]">
                          {project.progress_percentage.toFixed(0)}%
                        </span>
                      </div>
                      <div className="w-full h-1.5 rounded-full bg-[var(--color-surface)] overflow-hidden">
                        <div
                          className="h-full bg-[var(--color-accent)] rounded-full transition-colors duration-300"
                          style={{ width: `${Math.min(project.progress_percentage, 100)}%` }}
                        />
                      </div>
                      <div className="flex items-center justify-between pt-1 text-[11px] text-[var(--color-muted)]">
                        <span>Updated {new Date(project.updated_at).toLocaleDateString()}</span>
                        <div className="flex items-center gap-1.5 opacity-70 group-hover:opacity-100 focus-within:opacity-100 transition-opacity">
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              handleOpenComparison(project.id);
                            }}
                            className="p-1 rounded text-[var(--color-muted)] hover:text-[var(--color-accent)] hover:bg-[var(--color-paper-2)]"
                            title="Compare Project"
                          >
                            <Scale className="w-3.5 h-3.5" />
                          </button>
                          <button
                            onClick={(e) => handleDeleteProject(project.id, e)}
                            className="p-1 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] cursor-pointer"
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
              <div className="py-20 text-center rounded-2xl border border-dashed border-[var(--color-rule-subtle)] bg-[var(--color-surface)] p-8 space-y-3">
                <Lightbulb className="w-10 h-10 text-[var(--color-muted)] mx-auto" />
                <h3 className="text-sm font-semibold text-[var(--color-ink)]">No ideas captured yet</h3>
                <p className="text-xs text-[var(--color-muted)] max-w-sm mx-auto">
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
                      className="p-5 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] hover:border-[var(--color-accent)] transition-colors flex flex-col justify-between space-y-3"
                    >
                      <div className="space-y-2">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-xs font-semibold text-[var(--color-ink)] truncate">
                            {idea.title}
                          </span>
                          <Badge variant="outline" className="text-[10px] capitalize shrink-0">
                            {idea.status}
                          </Badge>
                        </div>

                        <p className="text-xs text-[var(--color-ink-2)] line-clamp-3 leading-relaxed">
                          {idea.raw_input}
                        </p>

                        {idea.summary && (
                          <div className="text-[11px] text-[var(--color-muted)] pt-1">
                            <span className="font-medium text-[var(--color-ink-2)]">Summary: </span>
                            {idea.summary}
                          </div>
                        )}
                      </div>

                      {/* Overlap Intelligence Snapshot */}
                      {analysis && (
                        <div className="p-3 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] space-y-2">
                          <div className="flex items-center justify-between">
                            <div className="flex items-center gap-1.5">
                              <Sparkles className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                              <span className="text-[11px] text-[var(--color-ink-2)] font-medium">Recommendation:</span>
                            </div>
                            <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold  bg-[var(--color-accent-soft)] text-[var(--color-accent)] border border-[var(--color-accent)] font-mono">
                              {analysis.recommendation}
                            </span>
                          </div>
                          <p className="text-xs text-[var(--color-ink)] line-clamp-2 leading-relaxed">
                            {analysis.reasoning}
                          </p>
                          <div className="flex items-center justify-between pt-1">
                            <span className="text-[10px] text-[var(--color-muted)] font-mono">
                              Match: {(analysis.deterministic_score * 100).toFixed(0)}% • Status: {analysis.status}
                            </span>
                            <button
                              onClick={() => handleOpenReview(idea, analysis)}
                              className="text-xs text-[var(--color-accent)] hover:text-[var(--color-accent)] font-medium cursor-pointer"
                            >
                              Review & Decide →
                            </button>
                          </div>
                        </div>
                      )}

                      {/* Idea Card Footer */}
                      <div className="flex items-center justify-between pt-2 border-t border-[var(--color-rule-subtle)]">
                        <span className="text-[10px] text-[var(--color-muted)]">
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
                            className="p-1 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] cursor-pointer"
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
              <span className="text-xs text-[var(--color-ink-2)]">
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
              <div className="py-20 text-center rounded-2xl border border-dashed border-[var(--color-rule-subtle)] bg-[var(--color-surface)] p-8 space-y-3">
                <GitBranch className="w-10 h-10 text-[var(--color-muted)] mx-auto" />
                <h3 className="text-sm font-semibold text-[var(--color-ink)]">No scanned repositories</h3>
                <p className="text-xs text-[var(--color-muted)] max-w-sm mx-auto">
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
                    className="p-5 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] flex flex-col justify-between space-y-3"
                  >
                    <div className="space-y-2">
                      <div className="flex items-center justify-between">
                        <span className="text-sm font-bold text-[var(--color-ink)]">{repo.name}</span>
                        <Badge variant="outline" className="text-[10px] uppercase font-mono">
                          {repo.repo_type}
                        </Badge>
                      </div>

                      {repo.local_path && (
                        <p className="text-xs font-mono text-[var(--color-muted)] truncate" title={repo.local_path}>
                          {repo.local_path}
                        </p>
                      )}

                      <div className="flex items-center gap-3 text-xs text-[var(--color-ink-2)]">
                        {repo.current_branch && (
                          <div className="flex items-center gap-1">
                            <GitBranch className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                            <span>{repo.current_branch}</span>
                          </div>
                        )}
                        {repo.last_commit_hash && (
                          <span className="font-mono text-[10px] text-[var(--color-muted)]">
                            {repo.last_commit_hash.slice(0, 7)}
                          </span>
                        )}
                      </div>

                      {repo.detected_tech_stack && (
                        <div className="pt-2 border-t border-[var(--color-rule-subtle)]">
                          <span className="text-[10px] font-medium text-[var(--color-muted)] ">
                            Detected Tech
                          </span>
                          <p className="text-xs font-mono text-[var(--color-accent)] mt-0.5">
                            {repo.detected_tech_stack}
                          </p>
                        </div>
                      )}
                    </div>

                    <div className="flex items-center justify-between pt-2 border-t border-[var(--color-rule-subtle)]">
                      <span className="text-[10px] text-[var(--color-muted)]">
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
                          className="p-1 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] cursor-pointer"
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
        <div
          role="dialog"
          aria-modal="true"
          onClick={() => setRegisterRepoOpen(false)}
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-md bg-[var(--color-surface)] border border-[var(--color-rule)] rounded-2xl spatial-modal overflow-hidden p-6 space-y-4"
          >
            <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3">
              <div className="flex items-center gap-2">
                <GitBranch className="w-4 h-4 text-[var(--color-accent)]" />
                <h3 className="text-sm font-semibold text-[var(--color-ink)]">Register Local Repository</h3>
              </div>
              <button
                onClick={() => setRegisterRepoOpen(false)}
                className="text-[var(--color-muted)] hover:text-[var(--color-ink)]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handleRegisterRepo} className="space-y-3">
              <div className="space-y-1">
                <label className="text-xs font-medium text-[var(--color-ink-2)]">Repository Name</label>
                <input
                  type="text"
                  placeholder="e.g. personal-desktop-hub"
                  value={newRepoName}
                  onChange={(e) => setNewRepoName(e.target.value)}
                  className="w-full px-3 py-1.5 text-xs rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)]"
                />
              </div>

              <div className="space-y-1">
                <label className="text-xs font-medium text-[var(--color-ink-2)]">Absolute Directory Path</label>
                <input
                  type="text"
                  placeholder="/home/user/Projects/my-project"
                  value={newRepoPath}
                  onChange={(e) => setNewRepoPath(e.target.value)}
                  className="w-full px-3 py-1.5 text-xs rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] text-[var(--color-ink)] focus:outline-none focus:border-[var(--color-accent)] font-mono"
                />
                <p className="text-[10px] text-[var(--color-muted)]">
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
