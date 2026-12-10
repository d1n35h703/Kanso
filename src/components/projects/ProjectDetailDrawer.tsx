import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  FolderGit2,
  X,
  CheckCircle2,
  Circle,
  Layers,
  Code2,
  Plus,
  Trash2,
  Scale,
  AlertCircle,
} from "lucide-react";
import { Button } from "../ui/Button";
import { Badge } from "../ui/Badge";
import type {
  ProjectDetailRecord,
  ProjectTaskRecord,
  ProjectMilestoneRecord,
} from "../../types/projects";

interface ProjectDetailDrawerProps {
  isOpen: boolean;
  onClose: () => void;
  projectId: string | null;
  onProjectUpdated: () => void;
  onOpenComparison: (projectId: string) => void;
}

export function ProjectDetailDrawer({
  isOpen,
  onClose,
  projectId,
  onProjectUpdated,
  onOpenComparison,
}: ProjectDetailDrawerProps) {
  const [detail, setDetail] = useState<ProjectDetailRecord | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // New Task form state
  const [newTaskTitle, setNewTaskTitle] = useState("");
  const [isAddingTask, setIsAddingTask] = useState(false);

  // New Milestone form state
  const [newMilestoneTitle, setNewMilestoneTitle] = useState("");
  const [isAddingMilestone, setIsAddingMilestone] = useState(false);

  const loadProjectDetail = useCallback(async () => {
    if (!projectId) return;
    setIsLoading(true);
    setErrorMessage(null);

    try {
      const res = await invoke<ProjectDetailRecord | null>("get_project_cmd", {
        id: projectId,
      });
      setDetail(res);
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      setErrorMessage(msg);
    } finally {
      setIsLoading(false);
    }
  }, [projectId]);

  useEffect(() => {
    if (isOpen && projectId) {
      loadProjectDetail();
    } else {
      setDetail(null);
    }
  }, [isOpen, projectId, loadProjectDetail]);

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

  if (!isOpen || !projectId) return null;

  async function handleToggleTask(taskId: string, currentStatus: string) {
    const isDone = currentStatus !== "done";
    try {
      await invoke<ProjectTaskRecord>("toggle_project_task_cmd", {
        taskId,
        isDone,
      });
      await loadProjectDetail();
      onProjectUpdated();
    } catch (err: unknown) {
      console.error("Failed to toggle task:", err);
    }
  }

  async function handleAddTask(e: React.FormEvent) {
    e.preventDefault();
    if (!newTaskTitle.trim() || !projectId) return;

    setIsAddingTask(true);
    try {
      await invoke<ProjectTaskRecord>("create_project_task_cmd", {
        input: {
          project_id: projectId,
          title: newTaskTitle.trim(),
        },
      });
      setNewTaskTitle("");
      await loadProjectDetail();
      onProjectUpdated();
    } catch (err: unknown) {
      console.error("Failed to add task:", err);
    } finally {
      setIsAddingTask(false);
    }
  }

  async function handleDeleteTask(taskId: string) {
    try {
      await invoke<boolean>("delete_project_task_cmd", { taskId });
      await loadProjectDetail();
      onProjectUpdated();
    } catch (err: unknown) {
      console.error("Failed to delete task:", err);
    }
  }

  async function handleAddMilestone(e: React.FormEvent) {
    e.preventDefault();
    if (!newMilestoneTitle.trim() || !projectId) return;

    setIsAddingMilestone(true);
    try {
      await invoke<ProjectMilestoneRecord>("create_project_milestone_cmd", {
        input: {
          project_id: projectId,
          title: newMilestoneTitle.trim(),
        },
      });
      setNewMilestoneTitle("");
      await loadProjectDetail();
      onProjectUpdated();
    } catch (err: unknown) {
      console.error("Failed to add milestone:", err);
    } finally {
      setIsAddingMilestone(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs transition-opacity duration-200">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="detail-title"
        className="w-full max-w-2xl h-full bg-[var(--color-paper)] border-l border-[var(--color-rule)] spatial-modal flex flex-col overflow-hidden animate-in slide-in-from-right duration-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-[var(--color-rule)] bg-[var(--color-surface)]">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] border border-[var(--color-accent)] flex items-center justify-center text-[var(--color-accent)]">
              <FolderGit2 className="w-5 h-5" />
            </div>
            <div>
              <h2 id="detail-title" className="text-base font-semibold text-[var(--color-ink)]">
                {detail ? detail.project.title : "Project Details"}
              </h2>
              {detail && (
                <div className="flex items-center gap-2 mt-0.5">
                  <Badge variant="outline" className="text-[10px] capitalize">
                    {detail.project.category}
                  </Badge>
                  <span className="text-xs text-[var(--color-muted)]">•</span>
                  <span className="text-xs text-[var(--color-ink-2)] capitalize">
                    {detail.project.status}
                  </span>
                </div>
              )}
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant="outline"
              onClick={() => onOpenComparison(projectId)}
              className="text-xs h-8 gap-1.5"
            >
              <Scale className="w-3.5 h-3.5 text-[var(--color-accent)]" />
              Compare
            </Button>
            <button
              onClick={onClose}
              className="p-1.5 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] transition-colors cursor-pointer"
              title="Close Drawer (Esc)"
            >
              <X className="w-5 h-5" />
            </button>
          </div>
        </div>

        {/* Content Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-6">
          {errorMessage && (
            <div className="p-3.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/35 text-xs text-[var(--color-danger)] flex items-start gap-2.5">
              <AlertCircle className="w-4 h-4 shrink-0 text-[var(--color-danger)] mt-0.5" />
              <div>{errorMessage}</div>
            </div>
          )}

          {isLoading || !detail ? (
            <div className="py-20 text-center space-y-3">
              <div className="w-7 h-7 border-2 border-[var(--color-accent)] border-t-transparent rounded-full animate-spin mx-auto" />
              <p className="text-xs text-[var(--color-ink-2)]">Loading project details...</p>
            </div>
          ) : (
            <>
              {/* Progress & Overview */}
              <div className="p-4 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-3">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-[var(--color-ink-2)] font-medium">Task Completion Progress</span>
                  <span className="font-semibold text-[var(--color-accent)]">
                    {detail.project.progress_percentage.toFixed(0)}%
                  </span>
                </div>
                <div className="w-full h-2 rounded-full bg-[var(--color-surface)] overflow-hidden">
                  <div
                    className="h-full bg-[var(--color-accent)] transition-colors duration-300 rounded-full"
                    style={{ width: `${Math.min(detail.project.progress_percentage, 100)}%` }}
                  />
                </div>
                <p className="text-xs text-[var(--color-ink)] leading-relaxed pt-1">
                  {detail.project.description || "No description provided."}
                </p>
              </div>

              {/* Problem Statement & Goals */}
              {(detail.project.problem_statement || detail.project.goals) && (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  {detail.project.problem_statement && (
                    <div className="p-3.5 rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-1">
                      <span className="text-[11px] font-medium text-[var(--color-muted)]">Problem Statement</span>
                      <p className="text-xs text-[var(--color-ink)] leading-relaxed">
                        {detail.project.problem_statement}
                      </p>
                    </div>
                  )}
                  {detail.project.goals && (
                    <div className="p-3.5 rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] space-y-1">
                      <span className="text-[11px] font-medium text-[var(--color-muted)]">Key Goals</span>
                      <p className="text-xs text-[var(--color-ink)] leading-relaxed">
                        {detail.project.goals}
                      </p>
                    </div>
                  )}
                </div>
              )}

              {/* Tech Stack */}
              {detail.project.tech_stack && (
                <div className="space-y-1.5">
                  <span className="text-xs font-semibold  text-[var(--color-accent)] flex items-center gap-1.5">
                    <Code2 className="w-3.5 h-3.5" />
                    Detected / Declared Tech Stack
                  </span>
                  <div className="flex flex-wrap gap-1.5">
                    {detail.project.tech_stack.split(",").map((t, idx) => (
                      <span
                        key={idx}
                        className="px-2.5 py-1 rounded-md bg-[var(--color-surface)] border border-[var(--color-rule)] text-xs font-mono text-[var(--color-accent)]"
                      >
                        {t.trim()}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              {/* Tasks Section */}
              <div className="space-y-3 pt-2 border-t border-[var(--color-rule)]">
                <div className="flex items-center justify-between">
                  <h3 className="text-xs font-semibold  text-[var(--color-accent)]">
                    Tasks ({detail.tasks.filter((t) => t.status === "done").length}/{detail.tasks.length})
                  </h3>
                </div>

                {/* Add Task input */}
                <form onSubmit={handleAddTask} className="flex gap-2">
                  <input
                    type="text"
                    placeholder="Add a new project task..."
                    value={newTaskTitle}
                    onChange={(e) => setNewTaskTitle(e.target.value)}
                    className="flex-1 px-3 py-1.5 text-xs rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
                  />
                  <Button
                    type="submit"
                    size="sm"
                    variant="accent"
                    isLoading={isAddingTask}
                    className="text-xs h-8 px-3"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    Add
                  </Button>
                </form>

                {/* Tasks list */}
                {detail.tasks.length === 0 ? (
                  <p className="text-xs text-[var(--color-muted)] italic py-2">No tasks added yet.</p>
                ) : (
                  <div className="space-y-1.5">
                    {detail.tasks.map((task) => (
                      <div
                        key={task.id}
                        className="flex items-center justify-between p-2.5 rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] hover:border-[var(--color-accent)] transition-colors"
                      >
                        <button
                          onClick={() => handleToggleTask(task.id, task.status)}
                          className="flex items-center gap-2.5 text-left cursor-pointer group flex-1 mr-2"
                        >
                          {task.status === "done" ? (
                            <CheckCircle2 className="w-4 h-4 text-[var(--color-ok)] shrink-0" />
                          ) : (
                            <Circle className="w-4 h-4 text-[var(--color-muted)] group-hover:text-[var(--color-accent)] shrink-0" />
                          )}
                          <span
                            className={`text-xs ${
                              task.status === "done"
                                ? "line-through text-[var(--color-muted)]"
                                : "text-[var(--color-ink)]"
                            }`}
                          >
                            {task.title}
                          </span>
                        </button>
                        <button
                          onClick={() => handleDeleteTask(task.id)}
                          className="p-1 rounded text-[var(--color-muted)] hover:text-[var(--color-danger)] hover:bg-[var(--color-danger-soft)] transition-colors"
                          title="Delete Task"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Milestones Section */}
              <div className="space-y-3 pt-2 border-t border-[var(--color-rule)]">
                <h3 className="text-xs font-semibold  text-[var(--color-accent)]">
                  Milestones ({detail.milestones.length})
                </h3>

                <form onSubmit={handleAddMilestone} className="flex gap-2">
                  <input
                    type="text"
                    placeholder="Add a milestone (e.g. Phase 1 Release)..."
                    value={newMilestoneTitle}
                    onChange={(e) => setNewMilestoneTitle(e.target.value)}
                    className="flex-1 px-3 py-1.5 text-xs rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)] text-[var(--color-ink)] placeholder-[var(--color-muted)] focus:outline-none focus:border-[var(--color-accent)]"
                  />
                  <Button
                    type="submit"
                    size="sm"
                    variant="outline"
                    isLoading={isAddingMilestone}
                    className="text-xs h-8 px-3"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    Add
                  </Button>
                </form>

                {detail.milestones.length === 0 ? (
                  <p className="text-xs text-[var(--color-muted)] italic py-2">No milestones defined yet.</p>
                ) : (
                  <div className="space-y-1.5">
                    {detail.milestones.map((ms) => (
                      <div
                        key={ms.id}
                        className="flex items-center justify-between p-2.5 rounded-xl bg-[var(--color-surface)] border border-[var(--color-rule)]"
                      >
                        <div className="flex items-center gap-2">
                          <Layers className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                          <span className="text-xs font-medium text-[var(--color-ink)]">{ms.title}</span>
                        </div>
                        <Badge variant="outline" className="text-[10px] capitalize">
                          {ms.status}
                        </Badge>
                      </div>
                    ))}
                  </div>
                )}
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
