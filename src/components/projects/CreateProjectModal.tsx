import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderGit2, X, Plus, AlertCircle } from "lucide-react";
import { Button } from "../ui/Button";
import type { ProjectRecord, CreateProjectInput } from "../../types/projects";

interface CreateProjectModalProps {
  isOpen: boolean;
  onClose: () => void;
  onProjectCreated: (project: ProjectRecord) => void;
}

export function CreateProjectModal({
  isOpen,
  onClose,
  onProjectCreated,
}: CreateProjectModalProps) {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [category, setCategory] = useState("software");
  const [status, setStatus] = useState("current");
  const [priority, setPriority] = useState("medium");
  const [techStack, setTechStack] = useState("");
  const [problemStatement, setProblemStatement] = useState("");
  const [goals, setGoals] = useState("");

  const [isSubmitting, setIsSubmitting] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    if (isOpen) {
      setTitle("");
      setDescription("");
      setCategory("software");
      setStatus("current");
      setPriority("medium");
      setTechStack("");
      setProblemStatement("");
      setGoals("");
      setErrorMessage(null);
    }
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        handleSubmit();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    isOpen,
    isSubmitting,
    onClose,
    onProjectCreated,
    title,
    description,
    category,
    status,
    priority,
    techStack,
    problemStatement,
    goals,
  ]);

  if (!isOpen) return null;

  async function handleSubmit() {
    if (isSubmitting) return;
    if (!title.trim()) {
      setErrorMessage("Project title is required.");
      return;
    }

    setIsSubmitting(true);
    setErrorMessage(null);

    try {
      const input: CreateProjectInput = {
        title: title.trim(),
        description: description.trim() || null,
        category,
        status,
        priority,
        tech_stack: techStack.trim() || null,
        problem_statement: problemStatement.trim() || null,
        goals: goals.trim() || null,
      };

      const created = await invoke<ProjectRecord>("create_project_cmd", { input });
      onProjectCreated(created);
      onClose();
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

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-xs transition-opacity duration-200">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="modal-title"
        className="w-full max-w-lg bg-[#101214] border border-[#202428] rounded-2xl shadow-2xl flex flex-col overflow-hidden animate-in zoom-in-95 duration-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-[#202428] bg-[#14171a]">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-lg bg-[#d98b48]/10 border border-[#d98b48]/30 flex items-center justify-center text-[#d98b48]">
              <FolderGit2 className="w-5 h-5" />
            </div>
            <div>
              <h2 id="modal-title" className="text-base font-semibold text-[#f3f0ea]">
                Create New Project
              </h2>
              <p className="text-xs text-[#a3a6a8]">Add an initiative to your desktop workspace</p>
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

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4 max-h-[75vh]">
          {errorMessage && (
            <div className="p-3.5 rounded-lg bg-red-950/40 border border-red-800/60 text-xs text-red-200 flex items-start gap-2.5">
              <AlertCircle className="w-4 h-4 shrink-0 text-red-400 mt-0.5" />
              <div>{errorMessage}</div>
            </div>
          )}

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#f3f0ea]">
              Project Title <span className="text-[#d98b48]">*</span>
            </label>
            <input
              type="text"
              placeholder="e.g. Personal Desktop Hub"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              className="w-full px-3.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] placeholder-[#747a7d] focus:outline-none focus:border-[#d98b48]"
            />
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="space-y-1.5">
              <label className="block text-xs font-medium text-[#a3a6a8]">Category</label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value)}
                className="w-full px-2.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48]"
              >
                <option value="software">Software</option>
                <option value="tool">Tool</option>
                <option value="infrastructure">Infrastructure</option>
                <option value="research">Research</option>
                <option value="creative">Creative</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-xs font-medium text-[#a3a6a8]">Status</label>
              <select
                value={status}
                onChange={(e) => setStatus(e.target.value)}
                className="w-full px-2.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48]"
              >
                <option value="current">Current (Active)</option>
                <option value="future">Future (Backlog)</option>
                <option value="maintenance">Maintenance</option>
                <option value="completed">Completed</option>
                <option value="archived">Archived</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="block text-xs font-medium text-[#a3a6a8]">Priority</label>
              <select
                value={priority}
                onChange={(e) => setPriority(e.target.value)}
                className="w-full px-2.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] focus:outline-none focus:border-[#d98b48]"
              >
                <option value="low">Low</option>
                <option value="medium">Medium</option>
                <option value="high">High</option>
                <option value="urgent">Urgent</option>
              </select>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#a3a6a8]">Description</label>
            <textarea
              rows={2}
              placeholder="Short overview of the project scope and purpose"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              className="w-full px-3.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] placeholder-[#747a7d] focus:outline-none focus:border-[#d98b48] resize-none"
            />
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#a3a6a8]">Tech Stack (Comma-separated)</label>
            <input
              type="text"
              placeholder="e.g. Rust, Tauri, React, SQLite, TypeScript"
              value={techStack}
              onChange={(e) => setTechStack(e.target.value)}
              className="w-full px-3.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] placeholder-[#747a7d] focus:outline-none focus:border-[#d98b48] font-mono"
            />
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#a3a6a8]">Problem Statement</label>
            <input
              type="text"
              placeholder="What core friction does this project solve?"
              value={problemStatement}
              onChange={(e) => setProblemStatement(e.target.value)}
              className="w-full px-3.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] placeholder-[#747a7d] focus:outline-none focus:border-[#d98b48]"
            />
          </div>

          <div className="space-y-1.5">
            <label className="block text-xs font-medium text-[#a3a6a8]">Key Goals</label>
            <input
              type="text"
              placeholder="Primary milestone or success criteria"
              value={goals}
              onChange={(e) => setGoals(e.target.value)}
              className="w-full px-3.5 py-2 text-xs rounded-lg bg-[#191d20] border border-[#2d3338] text-[#f3f0ea] placeholder-[#747a7d] focus:outline-none focus:border-[#d98b48]"
            />
          </div>
        </div>

        {/* Footer */}
        <div className="p-4 border-t border-[#202428] bg-[#14171a] flex items-center justify-between">
          <div className="text-[11px] text-[#747a7d]">
            <kbd className="px-1.5 py-0.5 rounded bg-[#191d20] border border-[#2d3338] text-[10px] text-[#a3a6a8] mr-1">
              Ctrl+Enter
            </kbd>
            to create
          </div>
          <div className="flex items-center gap-2">
            <Button variant="ghost" size="sm" onClick={onClose} disabled={isSubmitting}>
              Cancel
            </Button>
            <Button
              variant="accent"
              size="sm"
              isLoading={isSubmitting}
              onClick={handleSubmit}
              className="gap-1.5"
            >
              <Plus className="w-3.5 h-3.5" />
              Create Project
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
