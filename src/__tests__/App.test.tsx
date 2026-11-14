import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import App from "../App";

// Mock Tauri core invoke function
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

describe("Personal Desktop Hub - Phase 2 Design System & App Shell", () => {
  beforeEach(() => {
    vi.clearAllMocks();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "get_app_info") {
        return Promise.resolve({
          name: "Personal Desktop Hub",
          version: "0.1.0",
          target_os: "linux",
          environment: "Arch Linux / KDE Plasma / Wayland",
          timestamp: "2026-11-15T00:00:00Z",
        });
      }
      if (cmd === "check_health") {
        return Promise.resolve({
          status: "healthy",
          db_connected: true,
          session_count: 5,
          message: "Phase 2 Desktop Shell operational",
        });
      }
      if (cmd === "get_database_status") {
        return Promise.resolve({
          path: "/home/r3ge/.local/data/com.personaldesktophub.app/personal-desktop-hub.db",
          session_count: 5,
          event_count: 3,
          metadata: {
            schema_version: "1.0.0",
            app_name: "Personal Desktop Hub",
          },
        });
      }
      if (cmd === "list_session_events") {
        return Promise.resolve([
          {
            id: "evt-uuid-1",
            event_type: "SESSION_START",
            payload: "Desktop shell mounted",
            created_at: "2026-11-15T00:00:00Z",
          },
        ]);
      }
      if (cmd === "list_websites") {
        return Promise.resolve([]);
      }
      if (cmd === "list_website_categories") {
        return Promise.resolve([
          { id: "cat_tools", name: "Developer Tools", icon: "wrench", is_custom: false, created_at: "" },
        ]);
      }
      return Promise.resolve({});
    });
  });

  it("renders the application shell with sidebar navigation and dashboard overview", async () => {
    render(<App />);

    // Brand and TopBar
    expect(screen.getByText("Personal Hub")).toBeInTheDocument();
    expect(screen.getByText("Dashboard Overview")).toBeInTheDocument();

    // Module links in Sidebar
    expect(screen.getByRole("link", { name: /Dashboard/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Games/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Movies/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Series/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Anime/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Books/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Websites/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Projects/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /AI Assistant/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Inbox/i })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Settings/i })).toBeInTheDocument();

    // Wait for async backend data
    await waitFor(() => {
      expect(screen.getByText("5 Launches")).toBeInTheDocument();
    });
  });

  it("navigates to Websites module shell when clicked", async () => {
    render(<App />);

    const websitesLink = screen.getByRole("link", { name: /Websites/i });
    fireEvent.click(websitesLink);

    await waitFor(() => {
      expect(screen.getByRole("heading", { level: 1, name: "Websites & Bookmarks" })).toBeInTheDocument();
      expect(screen.getByText("Phase 3 Vertical Slice")).toBeInTheDocument();
    });
  });

  it("navigates to Settings page and inspects local database storage details", async () => {
    render(<App />);

    const settingsLink = screen.getByRole("link", { name: /Settings/i });
    fireEvent.click(settingsLink);

    await waitFor(() => {
      expect(screen.getByText("System Settings & Preferences")).toBeInTheDocument();
      expect(screen.getByText("Storage & Local Database")).toBeInTheDocument();
      expect(screen.getByText("WAL (Write-Ahead Logging)")).toBeInTheDocument();
      expect(screen.getByText("Strict ₹0/month")).toBeInTheDocument();
    });
  });

  it("opens Command Palette on Ctrl+K and displays searchable navigation options", async () => {
    render(<App />);

    // Trigger Ctrl+K
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });

    await waitFor(() => {
      expect(screen.getByPlaceholderText(/Type a command, module name, or search action.../i)).toBeInTheDocument();
    });

    // Close on Escape
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByPlaceholderText(/Type a command, module name, or search action.../i)).not.toBeInTheDocument();
    });
  });
});
