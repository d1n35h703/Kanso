import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import App from "../App";

// Mock Tauri core invoke function
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

describe("Personal Desktop Hub - Phase 1 Foundation UI", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("renders desktop foundation verification header", async () => {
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
          session_count: 3,
          message: "Phase 1 Desktop Foundation fully operational",
        });
      }
      if (cmd === "get_database_status") {
        return Promise.resolve({
          path: "/home/user/.local/share/personal-desktop-hub/personal-desktop-hub.db",
          session_count: 3,
          event_count: 2,
          metadata: {
            schema_version: "1.0.0",
            app_name: "Personal Desktop Hub",
          },
        });
      }
      if (cmd === "list_session_events") {
        return Promise.resolve([
          {
            id: "test-uuid-1",
            event_type: "VERIFICATION_CHECK",
            payload: "Initial migration verified",
            created_at: "2026-11-15T00:00:00Z",
          },
        ]);
      }
      return Promise.reject(new Error(`Unhandled mock command: ${cmd}`));
    });

    render(<App />);

    expect(screen.getByText("Personal Desktop Hub")).toBeInTheDocument();
    expect(screen.getByText("Phase 1: Foundation")).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText("SQLite Connected (WAL)")).toBeInTheDocument();
    });

    expect(screen.getByText("Arch Linux / KDE Plasma / Wayland")).toBeInTheDocument();
    expect(screen.getByText("1.0.0")).toBeInTheDocument();
    expect(screen.getByText("3 launches")).toBeInTheDocument();
    expect(screen.getByText("Initial migration verified")).toBeInTheDocument();
  });

  it("displays security perimeter bounds correctly", async () => {
    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "get_app_info") {
        return Promise.resolve({
          name: "Personal Desktop Hub",
          version: "0.1.0",
          target_os: "linux",
          environment: "Arch Linux / Wayland",
          timestamp: "2026-11-15T00:00:00Z",
        });
      }
      if (cmd === "check_health") {
        return Promise.resolve({
          status: "healthy",
          db_connected: true,
          session_count: 1,
          message: "OK",
        });
      }
      if (cmd === "get_database_status") {
        return Promise.resolve({
          path: "/tmp/test.db",
          session_count: 1,
          event_count: 0,
          metadata: { schema_version: "1.0.0", app_name: "Personal Desktop Hub" },
        });
      }
      if (cmd === "list_session_events") {
        return Promise.resolve([]);
      }
      return Promise.resolve({});
    });

    render(<App />);

    await waitFor(() => {
      expect(screen.getByText("Blocked (0 Access)")).toBeInTheDocument();
      expect(screen.getByText("Blocked (Least Privilege)")).toBeInTheDocument();
      expect(screen.getByText("None (0 Secrets)")).toBeInTheDocument();
    });
  });
});
