import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor, fireEvent, within } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import { InboxPage } from "../pages/InboxPage";
import { ActiveConflictRecord, SyncStateInfo, SyncInboxItem } from "../types/inbox";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

const mockStatusInfo: SyncStateInfo = {
  last_local_durable_seq: 3,
  last_cloud_confirmed_seq: 3,
  is_locked: false,
  pending_review_count: 0,
  total_inbox_count: 0,
};

const createMockConflicts = (): ActiveConflictRecord[] => [
  {
    id: "conflict-1",
    entity_type: "website",
    entity_id: "site-123",
    base_version: 1,
    local_version: 1,
    remote_version: 2,
    local_payload: {
      id: "site-123",
      title: "Local Title",
      url: "https://example.com/local",
      description: "Local description",
      category: "tech",
    },
    remote_payload: {
      id: "site-123",
      title: "Remote Title",
      url: "https://example.com/remote",
      description: "Remote description",
      category: "tech",
    },
    field_diff: {
      title: { local: "Local Title", remote: "Remote Title" },
      url: { local: "https://example.com/local", remote: "https://example.com/remote" },
    },
    remote_device_id: "d0000000-0000-4000-8000-000000000002",
    remote_timestamp: 1700000000,
    resolution_status: "pending",
    created_at: "2026-11-25T10:00:00Z",
  },
  {
    id: "conflict-tombstone",
    entity_type: "project",
    entity_id: "proj-456",
    base_version: 2,
    local_version: 2,
    remote_version: 3,
    local_payload: {
      id: "proj-456",
      title: "Desktop App",
      name: "Desktop App",
      status: "current",
    },
    remote_payload: {
      is_deleted: true,
    },
    field_diff: {},
    remote_device_id: "d0000000-0000-4000-8000-000000000004",
    remote_timestamp: 1700000000,
    resolution_status: "pending",
    created_at: "2026-11-25T11:00:00Z",
  },
];

describe("Phase 7 Stage 7.4: Conflict Review UI & Safe Local Resolution", () => {
  let mockConflicts: ActiveConflictRecord[];

  beforeEach(() => {
    vi.clearAllMocks();
    mockConflicts = createMockConflicts();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args?: any) => {
      if (cmd === "list_sync_inbox") {
        return Promise.resolve([] as SyncInboxItem[]);
      }
      if (cmd === "get_sync_status") {
        return Promise.resolve(mockStatusInfo);
      }
      if (cmd === "list_sync_conflicts") {
        return Promise.resolve(mockConflicts);
      }
      if (cmd === "resolve_sync_conflict") {
        const input = args?.input;
        if (input?.conflict_id === "stale-conflict") {
          return Promise.reject(new Error("Staleness error: local version mismatch"));
        }
        return Promise.resolve({
          conflict_id: input.conflict_id,
          entity_type: "website",
          entity_id: "site-123",
          resolution_status:
            input.strategy.type === "keep_local"
              ? "resolved_local"
              : input.strategy.type === "accept_remote"
              ? "resolved_remote"
              : "resolved_merged",
          resolved_version: input.strategy.type === "accept_remote" ? 2 : 3,
          new_mutation_id: input.strategy.type === "accept_remote" ? "" : "outbox-res-1",
        });
      }
      return Promise.resolve(null);
    });
  });

  it("renders conflict count badge and switches between Captures and Conflicts tabs", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByRole("tab", { name: /entity conflicts/i })).toBeInTheDocument();
    });

    const conflictsTab = screen.getByRole("tab", { name: /entity conflicts/i });
    expect(conflictsTab).toHaveTextContent("2");

    fireEvent.click(conflictsTab);

    expect(await screen.findByText("Local Title")).toBeInTheDocument();
    expect(screen.getByText("Desktop App")).toBeInTheDocument();
    expect(screen.getByText("2 Pending Conflicts")).toBeInTheDocument();
  });

  it("lists conflicts without mutating local state or calling resolution", async () => {
    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    expect(await screen.findByText("Local Title")).toBeInTheDocument();
    const invokeMock = invoke as unknown as ReturnType<typeof vi.fn>;
    const resolveCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "resolve_sync_conflict");
    expect(resolveCalls.length).toBe(0);
  });

  it("opens review modal and displays side-by-side local vs remote diffs", async () => {
    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    const reviewButtons = await screen.findAllByRole("button", { name: /review conflict/i });
    expect(reviewButtons.length).toBe(2);

    fireEvent.click(reviewButtons[0]);

    const dialog = await screen.findByRole("dialog");
    expect(dialog).toBeInTheDocument();
    expect(within(dialog).getByText(/Conflict Review: Local Title/i)).toBeInTheDocument();
    expect(within(dialog).getByText(/Local Snapshot \(v1\)/i)).toBeInTheDocument();
    expect(within(dialog).getByText(/Remote Snapshot \(v2\)/i)).toBeInTheDocument();

    expect(within(dialog).getByText("Local Title")).toBeInTheDocument();
    expect(within(dialog).getByText("Remote Title")).toBeInTheDocument();
  });

  it("resolves conflict via 'Keep Local' with confirmation", async () => {
    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    const reviewButtons = await screen.findAllByRole("button", { name: /review conflict/i });
    fireEvent.click(reviewButtons[0]);

    const keepLocalBtn = await screen.findByRole("button", { name: /^keep local$/i });
    fireEvent.click(keepLocalBtn);

    expect(await screen.findByRole("alertdialog")).toBeInTheDocument();
    expect(screen.getByText(/Confirm Keep Local Version/i)).toBeInTheDocument();

    const confirmBtn = screen.getByRole("button", { name: /confirm resolution/i });
    fireEvent.click(confirmBtn);

    await waitFor(() => {
      const invokeMock = invoke as unknown as ReturnType<typeof vi.fn>;
      const resolveCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "resolve_sync_conflict");
      expect(resolveCalls.length).toBe(1);
      expect(resolveCalls[0][1]).toEqual({
        input: {
          conflict_id: "conflict-1",
          expected_local_version: 1,
          expected_remote_version: 2,
          strategy: { type: "keep_local" },
        },
      });
    });

    expect(await screen.findByText(/Conflict for website resolved successfully \(resolved_local\)/i)).toBeInTheDocument();
  });

  it("resolves conflict via 'Accept Remote' with confirmation", async () => {
    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    const reviewButtons = await screen.findAllByRole("button", { name: /review conflict/i });
    fireEvent.click(reviewButtons[0]);

    const acceptRemoteBtn = await screen.findByRole("button", { name: /^accept remote$/i });
    fireEvent.click(acceptRemoteBtn);

    expect(await screen.findByRole("alertdialog")).toBeInTheDocument();
    expect(screen.getByText(/Confirm Accept Remote Version/i)).toBeInTheDocument();

    const confirmBtn = screen.getByRole("button", { name: /confirm resolution/i });
    fireEvent.click(confirmBtn);

    await waitFor(() => {
      const invokeMock = invoke as unknown as ReturnType<typeof vi.fn>;
      const resolveCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "resolve_sync_conflict");
      expect(resolveCalls.length).toBe(1);
      expect(resolveCalls[0][1]).toEqual({
        input: {
          conflict_id: "conflict-1",
          expected_local_version: 1,
          expected_remote_version: 2,
          strategy: { type: "accept_remote" },
        },
      });
    });
  });

  it("opens field-by-field merge modal and submits merged snapshot", async () => {
    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    const reviewButtons = await screen.findAllByRole("button", { name: /review conflict/i });
    fireEvent.click(reviewButtons[0]);

    const mergeBtn = await screen.findByRole("button", { name: /manual merge\.\.\./i });
    fireEvent.click(mergeBtn);

    expect(await screen.findByText(/Manual Field-by-Field Merge/i)).toBeInTheDocument();
    expect(screen.getByText(/Resulting Merged Snapshot Preview/i)).toBeInTheDocument();

    const commitBtn = screen.getByRole("button", { name: /review & commit merge/i });
    fireEvent.click(commitBtn);

    expect(await screen.findByRole("alertdialog")).toBeInTheDocument();
    expect(screen.getByText(/Confirm Merged Resolution/i)).toBeInTheDocument();

    const finalConfirmBtn = screen.getByRole("button", { name: /confirm & save/i });
    fireEvent.click(finalConfirmBtn);

    await waitFor(() => {
      const invokeMock = invoke as unknown as ReturnType<typeof vi.fn>;
      const resolveCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === "resolve_sync_conflict");
      expect(resolveCalls.length).toBe(1);
      const callInput = resolveCalls[0][1].input;
      expect(callInput.conflict_id).toBe("conflict-1");
      expect(callInput.strategy.type).toBe("manual_merge");
      expect(callInput.strategy.fields).toBeDefined();
      expect(callInput.strategy.fields.title).toBe("Local Title");
    });
  });

  it("enforces anti-resurrection guard when remote is a tombstone", async () => {
    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    const reviewButtons = await screen.findAllByRole("button", { name: /review conflict/i });
    fireEvent.click(reviewButtons[1]); // proj-456 with remote tombstone

    expect(await screen.findByText(/Remote Deletion Tombstone Detected:/i)).toBeInTheDocument();

    const keepLocalBtn = screen.getByRole("button", { name: /^keep local$/i });
    const mergeBtn = screen.getByRole("button", { name: /manual merge\.\.\./i });
    expect(keepLocalBtn).toBeDisabled();
    expect(mergeBtn).toBeDisabled();

    expect(
      screen.getByText(/silent resurrection is prohibited/i)
    ).toBeInTheDocument();

    const acceptRemoteBtn = screen.getByRole("button", { name: /accept remote deletion/i });
    expect(acceptRemoteBtn).not.toBeDisabled();
  });

  it("displays error message if conflict resolution fails", async () => {
    mockConflicts = [
      {
        ...createMockConflicts()[0],
        id: "stale-conflict",
      },
    ];

    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(await screen.findByRole("tab", { name: /entity conflicts/i }));

    const reviewButtons = await screen.findAllByRole("button", { name: /review conflict/i });
    fireEvent.click(reviewButtons[0]);

    const keepLocalBtn = await screen.findByRole("button", { name: /^keep local$/i });
    fireEvent.click(keepLocalBtn);

    const confirmBtn = await screen.findByRole("button", { name: /confirm resolution/i });
    fireEvent.click(confirmBtn);

    expect(
      await screen.findByText(/Failed to resolve conflict: Error: Staleness error: local version mismatch/i)
    ).toBeInTheDocument();
  });
});
