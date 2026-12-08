import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import { WebsitesPage } from "../pages/WebsitesPage";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

const mockWebsites = [
  {
    id: "web-1",
    raw_url: "https://archlinux.org",
    normalized_url: "https://archlinux.org/",
    title: "Arch Linux Official",
    description: "A lightweight and flexible Linux distribution",
    favicon_url: null,
    category_id: "cat_tools",
    category_name: "Developer Tools",
    is_favorite: true,
    is_archived: false,
    notes: "Arch package repository and wiki reference",
    tags: ["linux", "arch"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
  {
    id: "web-2",
    raw_url: "https://rust-lang.org",
    normalized_url: "https://rust-lang.org/",
    title: "Rust Language",
    description: "Empowering everyone to build reliable and efficient software",
    favicon_url: null,
    category_id: "cat_docs",
    category_name: "Documentation",
    is_favorite: false,
    is_archived: false,
    notes: null,
    tags: ["rust", "programming"],
    created_at: "2026-11-15T00:00:00Z",
    updated_at: "2026-11-15T00:00:00Z",
  },
];

const mockCategories = [
  { id: "cat_tools", name: "Developer Tools", icon: "wrench", is_custom: false, created_at: "" },
  { id: "cat_docs", name: "Documentation", icon: "book", is_custom: false, created_at: "" },
];

describe("Personal Desktop Hub - Phase 3 Websites Vertical Slice", () => {
  beforeEach(() => {
    vi.clearAllMocks();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "list_websites") {
        return Promise.resolve(mockWebsites);
      }
      if (cmd === "list_website_categories") {
        return Promise.resolve(mockCategories);
      }
      if (cmd === "open_website_url") {
        return Promise.resolve();
      }
      if (cmd === "create_website") {
        return Promise.resolve({
          id: "web-new",
          raw_url: "https://tauri.app",
          normalized_url: "https://tauri.app/",
          title: "Tauri Studio",
          description: null,
          category_id: null,
          category_name: null,
          is_favorite: false,
          is_archived: false,
          notes: null,
          tags: [],
          created_at: "2026-11-15T00:00:00Z",
          updated_at: "2026-11-15T00:00:00Z",
        });
      }
      if (cmd === "delete_website") {
        return Promise.resolve(true);
      }
      return Promise.resolve({});
    });
  });

  it("renders website catalog and bookmarks correctly", async () => {
    render(<WebsitesPage isTauriEnv={true} />);

    expect(screen.getByRole("heading", { level: 1, name: "Websites" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Add Website/i })).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText("Arch Linux Official")).toBeInTheDocument();
      expect(screen.getByText("Rust Language")).toBeInTheDocument();
    });

    expect(screen.getByText("#linux")).toBeInTheDocument();
    expect(screen.getByText("#rust")).toBeInTheDocument();
  });

  it("opens system default browser safely via open_website_url command", async () => {
    render(<WebsitesPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Arch Linux Official")).toBeInTheDocument();
    });

    const openButtons = screen.getAllByRole("button", { name: /Open Browser/i });
    fireEvent.click(openButtons[0]);

    expect(invoke).toHaveBeenCalledWith("open_website_url", {
      url: "https://archlinux.org",
    });
  });

  it("opens Add Website modal, validates input, and submits successfully", async () => {
    render(<WebsitesPage isTauriEnv={true} />);

    const addButton = screen.getByRole("button", { name: /Add Website/i });
    fireEvent.click(addButton);

    await waitFor(() => {
      expect(screen.getByText("Add New Website Bookmark")).toBeInTheDocument();
    });

    // Fill form
    const urlInput = screen.getByPlaceholderText("https://example.com");
    const titleInput = screen.getByPlaceholderText("Website Name / Article Title");

    fireEvent.change(urlInput, { target: { value: "https://tauri.app" } });
    fireEvent.change(titleInput, { target: { value: "Tauri Studio" } });

    const submitBtn = screen.getByRole("button", { name: "Save Website" });
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("create_website", expect.objectContaining({
        input: expect.objectContaining({
          url: "https://tauri.app",
          title: "Tauri Studio",
        }),
      }));
    });
  });

  it("prompts confirmation before permanent deletion", async () => {
    render(<WebsitesPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Arch Linux Official")).toBeInTheDocument();
    });

    const deleteButtons = screen.getAllByTitle("Delete website");
    fireEvent.click(deleteButtons[0]);

    await waitFor(() => {
      expect(screen.getByText("Confirm Permanent Deletion")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Delete Permanently" })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Delete Permanently" }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("delete_website", { id: "web-1" });
    });
  });

  it("opens Edit modal, edits fields, and persists via update_website", async () => {
    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "list_websites") return Promise.resolve(mockWebsites);
      if (cmd === "list_website_categories") return Promise.resolve(mockCategories);
      if (cmd === "update_website") {
        return Promise.resolve({
          ...mockWebsites[0],
          title: "Arch Linux - Rolling Distribution",
        });
      }
      return Promise.resolve({});
    });

    render(<WebsitesPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Arch Linux Official")).toBeInTheDocument();
    });

    const editButtons = screen.getAllByTitle("Edit website");
    fireEvent.click(editButtons[0]);

    await waitFor(() => {
      expect(screen.getByText("Edit Website Bookmark")).toBeInTheDocument();
    });

    const titleInput = screen.getByDisplayValue("Arch Linux Official");
    fireEvent.change(titleInput, { target: { value: "Arch Linux - Rolling Distribution" } });

    const saveButton = screen.getByRole("button", { name: "Update Website" });
    fireEvent.click(saveButton);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_website", expect.objectContaining({
        input: expect.objectContaining({
          id: "web-1",
          title: "Arch Linux - Rolling Distribution",
        }),
      }));
    });
  });

  it("displays an error message when adding a duplicate URL", async () => {
    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "list_websites") return Promise.resolve(mockWebsites);
      if (cmd === "list_website_categories") return Promise.resolve(mockCategories);
      if (cmd === "create_website") {
        return Promise.reject(new Error("URL already exists in your website catalog: https://archlinux.org/"));
      }
      return Promise.resolve({});
    });

    render(<WebsitesPage isTauriEnv={true} />);

    const addButton = screen.getByRole("button", { name: /Add Website/i });
    fireEvent.click(addButton);

    await waitFor(() => {
      expect(screen.getByText("Add New Website Bookmark")).toBeInTheDocument();
    });

    const urlInput = screen.getByPlaceholderText("https://example.com");
    const titleInput = screen.getByPlaceholderText("Website Name / Article Title");

    fireEvent.change(urlInput, { target: { value: "https://archlinux.org" } });
    fireEvent.change(titleInput, { target: { value: "Arch Duplicate" } });

    const submitBtn = screen.getByRole("button", { name: "Save Website" });
    fireEvent.click(submitBtn);

    await waitFor(() => {
      expect(screen.getByText(/URL already exists in your website catalog/i)).toBeInTheDocument();
    });
  });
});
