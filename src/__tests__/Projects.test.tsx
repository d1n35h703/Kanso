import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import { ProjectsPage } from "../pages/ProjectsPage";
import { IdeaCaptureDrawer } from "../components/projects/IdeaCaptureDrawer";
import { OverlapReviewDrawer } from "../components/projects/OverlapReviewDrawer";
import { ProjectComparisonModal } from "../components/projects/ProjectComparisonModal";
import type {
  ProjectRecord,
  ProjectDetailRecord,
  IdeaRecord,
  IdeaAnalysisRecord,
  ProjectComparisonResult,
} from "../types/projects";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

const mockProjects: ProjectRecord[] = [
  {
    id: "proj-1",
    title: "Personal Desktop Hub",
    slug: "personal-desktop-hub",
    description: "Local-first dashboard for media and project intelligence",
    problem_statement: "Scattered personal data across tools",
    goals: "Unified desktop hub with ₹0 cost",
    category: "software",
    status: "current",
    priority: "high",
    start_date: "2026-11-01",
    target_date: "2026-12-01",
    completion_date: null,
    tech_stack: "Rust, Tauri, React, SQLite, TypeScript",
    architecture_notes: "Local-first SQLite with Rust commands",
    documentation_url: null,
    is_favorite: true,
    progress_percentage: 65,
    tags: ["desktop", "tauri"],
    created_at: "2026-11-01T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
  {
    id: "proj-2",
    title: "Crypto Tracker",
    slug: "crypto-tracker",
    description: "Automated crypto price alert and portfolio manager",
    problem_statement: "Tracking multi-exchange prices",
    goals: "Real-time alerts via websockets",
    category: "software",
    status: "future",
    priority: "medium",
    start_date: null,
    target_date: null,
    completion_date: null,
    tech_stack: "Python, FastAPI, Docker",
    architecture_notes: null,
    documentation_url: null,
    is_favorite: false,
    progress_percentage: 0,
    tags: ["crypto", "finance"],
    created_at: "2026-11-10T00:00:00Z",
    updated_at: "2026-11-10T00:00:00Z",
  },
];

const mockProjectDetail: ProjectDetailRecord = {
  project: mockProjects[0],
  milestones: [
    {
      id: "ms-1",
      project_id: "proj-1",
      title: "Phase 5 Release",
      description: "Projects and Ideas Intelligence",
      target_date: "2026-11-20",
      status: "in_progress",
      sort_order: 1,
      completed_at: null,
      progress_percentage: 50,
      created_at: "2026-11-01T00:00:00Z",
      updated_at: "2026-11-15T00:00:00Z",
    },
  ],
  tasks: [
    {
      id: "task-1",
      project_id: "proj-1",
      milestone_id: "ms-1",
      title: "Implement Projects Workspace UI",
      description: "Stage 5.5 Deliverables",
      status: "in_progress",
      priority: "high",
      due_date: "2026-11-16",
      completed_at: null,
      notes: null,
      sort_order: 1,
      created_at: "2026-11-15T00:00:00Z",
      updated_at: "2026-11-15T00:00:00Z",
    },
  ],
  notes: [],
  links: [],
};

const mockIdeas: IdeaRecord[] = [
  {
    id: "idea-1",
    title: "RSS Feed Reader",
    raw_input: "Add an offline RSS news feed reader to desktop hub using Rust and React.",
    summary: "Desktop RSS reader module",
    problem_statement: "Offline news reading in hub",
    target_audience: "Desktop users",
    status: "analyzed",
    converted_project_id: null,
    is_favorite: false,
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockAnalysis: IdeaAnalysisRecord = {
  id: "analysis-1",
  idea_id: "idea-1",
  recommendation: "feature",
  primary_matched_project_id: "proj-1",
  confidence: 0.85,
  reasoning: "High functional synergy with active project 'Personal Desktop Hub'.",
  matched_features: JSON.stringify(["Rust", "React", "Desktop"]),
  deterministic_score: 0.55,
  semantic_score: 0.85,
  provider_used: "ollama (qwen3.5:0.8b)",
  status: "pending",
  created_at: "2026-11-15T00:00:00Z",
};

const mockComparison: ProjectComparisonResult = {
  project_a_id: "proj-1",
  project_a_title: "Personal Desktop Hub",
  project_b_id: "proj-2",
  project_b_title: "Crypto Tracker",
  similarity_score: 0.25,
  shared_technologies: ["Docker"],
  shared_capabilities: ["Dashboard"],
  overlapping_keywords: ["personal", "tracking"],
  recommendation: "independent",
  reasoning: "Distinct domain requirements. Recommend keeping independent.",
};

describe("Phase 5 Stage 5.5 - Projects Workspace UI & Components", () => {
  beforeEach(() => {
    vi.clearAllMocks();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "list_projects_cmd") {
        return Promise.resolve(mockProjects);
      }
      if (cmd === "list_ideas_cmd") {
        return Promise.resolve(mockIdeas);
      }
      if (cmd === "list_repositories_cmd") {
        return Promise.resolve([]);
      }
      if (cmd === "get_latest_idea_analysis_cmd") {
        return Promise.resolve(mockAnalysis);
      }
      if (cmd === "get_project_cmd") {
        return Promise.resolve(mockProjectDetail);
      }
      if (cmd === "compare_projects_cmd") {
        return Promise.resolve(mockComparison);
      }
      return Promise.resolve(null);
    });
  });

  // 1. Projects Workspace Tests
  describe("ProjectsPage", () => {
    it("renders project workspace header and metric cards", async () => {
      render(<ProjectsPage />);

      await waitFor(() => {
        expect(screen.getByText("Projects & Ideas Intelligence")).toBeInTheDocument();
        expect(screen.getByText("Personal Desktop Hub")).toBeInTheDocument();
        expect(screen.getByText("Crypto Tracker")).toBeInTheDocument();
      });

      // Verify metrics
      expect(screen.getByText("Total Projects")).toBeInTheDocument();
      expect(screen.getByText("Active / Current")).toBeInTheDocument();
    });

    it("filters projects by search input", async () => {
      render(<ProjectsPage />);

      await waitFor(() => {
        expect(screen.getByText("Personal Desktop Hub")).toBeInTheDocument();
      });

      const searchInput = screen.getByPlaceholderText("Search projects...");
      fireEvent.change(searchInput, { target: { value: "Crypto" } });

      await waitFor(() => {
        expect(screen.getByText("Crypto Tracker")).toBeInTheDocument();
      });
    });

    it("displays empty state when no projects match", async () => {
      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
        if (cmd === "list_projects_cmd") return Promise.resolve([]);
        if (cmd === "list_ideas_cmd") return Promise.resolve([]);
        if (cmd === "list_repositories_cmd") return Promise.resolve([]);
        return Promise.resolve(null);
      });

      render(<ProjectsPage />);

      await waitFor(() => {
        expect(screen.getByText("No projects found")).toBeInTheDocument();
      });
    });

    it("handles backend error gracefully", async () => {
      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
        if (cmd === "list_projects_cmd") return Promise.reject(new Error("Database disk I/O error"));
        return Promise.resolve([]);
      });

      render(<ProjectsPage />);

      await waitFor(() => {
        expect(screen.getByText("Unable to load workspace data")).toBeInTheDocument();
        expect(screen.getByText("Database disk I/O error")).toBeInTheDocument();
      });
    });

    it("switches to Ideas tab and displays ideas", async () => {
      render(<ProjectsPage />);

      await waitFor(() => {
        expect(screen.getByText("Personal Desktop Hub")).toBeInTheDocument();
      });

      const ideasTabButton = screen.getByRole("button", { name: /Ideas Hub/i });
      fireEvent.click(ideasTabButton);

      await waitFor(() => {
        expect(screen.getByText("RSS Feed Reader")).toBeInTheDocument();
        expect(screen.getByText(/Add an offline RSS news feed reader/i)).toBeInTheDocument();
      });
    });

    it("switches to Repositories tab and handles repository registration", async () => {
      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
        if (cmd === "list_projects_cmd") return Promise.resolve(mockProjects);
        if (cmd === "list_ideas_cmd") return Promise.resolve(mockIdeas);
        if (cmd === "list_repositories_cmd") {
          return Promise.resolve([
            {
              id: "repo-1",
              name: "local-repo",
              repo_type: "local",
              local_path: "/home/r3ge/Projects/local-repo",
              remote_url: null,
              default_branch: "main",
              current_branch: "main",
              last_commit_hash: "a1b2c3d4",
              detected_tech_stack: "Rust, Tauri",
              last_scanned_at: "2026-11-15T00:00:00Z",
            },
          ]);
        }
        return Promise.resolve(null);
      });

      render(<ProjectsPage />);

      await waitFor(() => {
        expect(screen.getByText("Personal Desktop Hub")).toBeInTheDocument();
      });

      const reposTabButton = screen.getByRole("button", { name: /Scanned Repositories/i });
      fireEvent.click(reposTabButton);

      await waitFor(() => {
        expect(screen.getByText("local-repo")).toBeInTheDocument();
        expect(screen.getByText("Rust, Tauri")).toBeInTheDocument();
      });
    });
  });

  // 2. Idea Capture & Refinement Drawer Tests
  describe("IdeaCaptureDrawer", () => {
    it("validates empty raw input on submit", async () => {
      const handleSaved = vi.fn();
      render(
        <IdeaCaptureDrawer
          isOpen={true}
          onClose={vi.fn()}
          onSaved={handleSaved}
        />
      );

      const captureBtn = screen.getByRole("button", { name: "Capture Idea" });
      fireEvent.click(captureBtn);

      await waitFor(() => {
        expect(screen.getByText("Idea raw input or description is required.")).toBeInTheDocument();
      });
      expect(handleSaved).not.toHaveBeenCalled();
    });

    it("submits valid idea capture successfully", async () => {
      const handleSaved = vi.fn();
      const handleClose = vi.fn();

      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
        if (cmd === "create_idea_cmd") {
          return Promise.resolve({
            ...mockIdeas[0],
            title: "CLI Hashing Tool",
            raw_input: "A fast file checksum tool in Rust",
          });
        }
        return Promise.resolve(null);
      });

      render(
        <IdeaCaptureDrawer
          isOpen={true}
          onClose={handleClose}
          onSaved={handleSaved}
        />
      );

      const rawInput = screen.getByPlaceholderText(/Build an offline RSS feed reader/i);
      fireEvent.change(rawInput, { target: { value: "A fast file checksum tool in Rust" } });

      const captureBtn = screen.getByRole("button", { name: "Capture Idea" });
      fireEvent.click(captureBtn);

      await waitFor(() => {
        expect(handleSaved).toHaveBeenCalledWith(
          expect.objectContaining({
            title: "CLI Hashing Tool",
          })
        );
        expect(handleClose).toHaveBeenCalled();
      });
    });

    it("supports refining and saving existing idea", async () => {
      const handleSaved = vi.fn();

      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
        if (cmd === "update_idea_cmd") {
          return Promise.resolve({
            ...mockIdeas[0],
            title: "Updated RSS Feed Title",
          });
        }
        if (cmd === "get_latest_idea_analysis_cmd") {
          return Promise.resolve(mockAnalysis);
        }
        return Promise.resolve(null);
      });

      render(
        <IdeaCaptureDrawer
          isOpen={true}
          ideaToEdit={mockIdeas[0]}
          onClose={vi.fn()}
          onSaved={handleSaved}
        />
      );

      expect(screen.getByText("Refine Project Idea")).toBeInTheDocument();

      const titleInput = screen.getByPlaceholderText("e.g. Desktop RSS Feed Reader");
      fireEvent.change(titleInput, { target: { value: "Updated RSS Feed Title" } });

      const saveBtn = screen.getByRole("button", { name: "Save Changes" });
      fireEvent.click(saveBtn);

      await waitFor(() => {
        expect(handleSaved).toHaveBeenCalledWith(
          expect.objectContaining({
            title: "Updated RSS Feed Title",
          })
        );
      });
    });
  });

  // 3. Overlap Recommendation Review Drawer Tests
  describe("OverlapReviewDrawer", () => {
    it("renders recommendation details, confidence, and reasoning", async () => {
      render(
        <OverlapReviewDrawer
          isOpen={true}
          onClose={vi.fn()}
          idea={mockIdeas[0]}
          analysis={mockAnalysis}
          onAnalysisUpdated={vi.fn()}
        />
      );

      await waitFor(() => {
        expect(screen.getByText("Overlap Recommendation Review")).toBeInTheDocument();
        expect(screen.getByText("feature")).toBeInTheDocument();
        expect(screen.getByText(/High functional synergy with active project/i)).toBeInTheDocument();
        expect(screen.getByText(/Confidence: 85%/i)).toBeInTheDocument();
      });
    });

    it("handles accepting recommendation via review command", async () => {
      const handleAnalysisUpdated = vi.fn();

      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args: unknown) => {
        if (cmd === "review_idea_analysis_cmd") {
          const { status } = args as { status: string };
          return Promise.resolve({
            ...mockAnalysis,
            status,
          });
        }
        if (cmd === "get_project_cmd") {
          return Promise.resolve(mockProjectDetail);
        }
        return Promise.resolve(null);
      });

      render(
        <OverlapReviewDrawer
          isOpen={true}
          onClose={vi.fn()}
          idea={mockIdeas[0]}
          analysis={mockAnalysis}
          onAnalysisUpdated={handleAnalysisUpdated}
        />
      );

      const acceptBtn = screen.getByRole("button", { name: "Accept" });
      fireEvent.click(acceptBtn);

      await waitFor(() => {
        expect(handleAnalysisUpdated).toHaveBeenCalledWith(
          expect.objectContaining({
            status: "accepted",
          })
        );
      });
    });

    it("handles dismissing recommendation", async () => {
      const handleAnalysisUpdated = vi.fn();

      (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args: unknown) => {
        if (cmd === "review_idea_analysis_cmd") {
          const { status } = args as { status: string };
          return Promise.resolve({
            ...mockAnalysis,
            status,
          });
        }
        if (cmd === "get_project_cmd") {
          return Promise.resolve(mockProjectDetail);
        }
        return Promise.resolve(null);
      });

      render(
        <OverlapReviewDrawer
          isOpen={true}
          onClose={vi.fn()}
          idea={mockIdeas[0]}
          analysis={mockAnalysis}
          onAnalysisUpdated={handleAnalysisUpdated}
        />
      );

      const dismissBtn = screen.getByRole("button", { name: "Dismiss" });
      fireEvent.click(dismissBtn);

      await waitFor(() => {
        expect(handleAnalysisUpdated).toHaveBeenCalledWith(
          expect.objectContaining({
            status: "dismissed",
          })
        );
      });
    });
  });

  // 4. Project Comparison Matrix Tests
  describe("ProjectComparisonModal", () => {
    it("renders comparison results and shared technologies", async () => {
      render(
        <ProjectComparisonModal
          isOpen={true}
          onClose={vi.fn()}
          projects={mockProjects}
          initialProjectAId="proj-1"
          initialProjectBId="proj-2"
        />
      );

      await waitFor(() => {
        expect(screen.getByText("Project Intelligence Comparison Matrix")).toBeInTheDocument();
        expect(screen.getByText("independent")).toBeInTheDocument();
        expect(screen.getByText(/Overall Similarity Score:/i)).toBeInTheDocument();
        expect(screen.getByText("25.0%")).toBeInTheDocument();
        expect(screen.getByText("Docker")).toBeInTheDocument();
      });
    });

    it("displays empty state when fewer than two projects are available", async () => {
      render(
        <ProjectComparisonModal
          isOpen={true}
          onClose={vi.fn()}
          projects={[mockProjects[0]]}
        />
      );

      await waitFor(() => {
        expect(screen.getByText("Select two distinct projects to compare")).toBeInTheDocument();
      });
    });
  });
});
