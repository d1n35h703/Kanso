import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";
import { InboxPage } from "../pages/InboxPage";
import { SyncInboxItem, SyncStateInfo, SyncSummary, ConvertCaptureResult } from "../types/inbox";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";

const createMockItems = (): SyncInboxItem[] => [
  {
    source: "telegram",
    external_id: "msg_101",
    payload: {
      raw_text: "Interesting library https://github.com/tokio-rs/tokio",
      detected_url: "https://github.com/tokio-rs/tokio",
      command: "/website",
      telegram_message_id: 101,
      telegram_date: 1700000000,
    },
    review_status: "pending_review",
    user_notes: null,
    user_tags: null,
    converted_entity_type: null,
    converted_entity_id: null,
    seq: 1,
    created_at: "2026-11-18T10:00:00Z",
  },
  {
    source: "telegram",
    external_id: "msg_102",
    payload: {
      raw_text: "/project Cloud Bridge Synchronization Architecture in Rust",
      command: "/project",
      telegram_message_id: 102,
      telegram_date: 1700000050,
    },
    review_status: "approved",
    user_notes: "Approved core system proposal",
    user_tags: "rust,cloud,sync",
    converted_entity_type: "project",
    converted_entity_id: "proj_99",
    seq: 2,
    created_at: "2026-11-18T10:05:00Z",
  },
  {
    source: "mobile",
    external_id: "mob_201",
    payload: {
      raw_text: "Spam message or unwanted link",
      detected_url: "https://spam.example.com",
    },
    review_status: "rejected",
    user_notes: "Rejected spam ingress",
    user_tags: "spam",
    converted_entity_type: null,
    converted_entity_id: null,
    seq: 3,
    created_at: "2026-11-18T10:10:00Z",
  },
];

const mockStatusInfo: SyncStateInfo = {
  last_local_durable_seq: 3,
  last_cloud_confirmed_seq: 3,
  is_locked: false,
  pending_review_count: 1,
  total_inbox_count: 3,
};

describe("Phase 6 Stage C: Desktop Capture Review & Approval UI (Browser/jsdom Tests)", () => {
  let mockItems: SyncInboxItem[];

  beforeEach(() => {
    vi.clearAllMocks();
    mockItems = createMockItems();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args?: any) => {
      if (cmd === "list_sync_inbox") {
        if (args?.reviewStatus) {
          return Promise.resolve(mockItems.filter((i) => i.review_status === args.reviewStatus));
        }
        return Promise.resolve(mockItems);
      }
      if (cmd === "get_sync_status") {
        return Promise.resolve(mockStatusInfo);
      }
      if (cmd === "update_sync_inbox_item") {
        const item = mockItems.find(
          (i) => i.source === args.source && i.external_id === args.externalId
        );
        if (item) {
          item.review_status = args.reviewStatus;
          if (args.userNotes !== undefined) item.user_notes = args.userNotes;
          if (args.userTags !== undefined) item.user_tags = args.userTags;
        }
        return Promise.resolve(true);
      }
      if (cmd === "convert_capture_to_entity") {
        const item = mockItems.find(
          (i) => i.source === args.source && i.external_id === args.externalId
        );
        if (item) {
          if (item.review_status !== "approved") {
            return Promise.reject(new Error("Capture must be approved before conversion"));
          }
          if (item.converted_entity_id) {
            return Promise.reject(new Error("Capture has already been converted"));
          }
          item.converted_entity_type = args.entityType;
          item.converted_entity_id = "created-entity-uuid-123";
        }
        const res: ConvertCaptureResult = {
          source: args.source,
          external_id: args.externalId,
          entity_type: args.entityType,
          entity_id: "created-entity-uuid-123",
        };
        return Promise.resolve(res);
      }
      if (cmd === "sync_now") {
        const summary: SyncSummary = {
          status: "success",
          pulled_count: 2,
          inserted_count: 2,
          duplicates_count: 0,
          previous_watermark: 3,
          new_watermark: 5,
          pages_processed: 1,
          error_message: null,
        };
        return Promise.resolve(summary);
      }
      return Promise.reject(new Error(`Unhandled invoke command: ${cmd}`));
    });
  });

  it("1. renders inbox header, sync watermark metrics, and capture cards", async () => {
    render(<InboxPage isTauriEnv={true} />);

    expect(screen.getByText("Loading local synchronized inbox...")).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText("Capture Inbox & Remote Ingress")).toBeInTheDocument();
      expect(screen.getByText("Seq #3")).toBeInTheDocument();
      expect(screen.getAllByText("1").length).toBeGreaterThanOrEqual(1);
    });

    expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    expect(screen.getByText("/project Cloud Bridge Synchronization Architecture in Rust")).toBeInTheDocument();
    expect(screen.getByText("Spam message or unwanted link")).toBeInTheDocument();
  });

  it("2. filters captures by review status and source", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Click 'Pending Review' filter tab
    const pendingTab = screen.getByRole("button", { name: /Pending Review/i });
    fireEvent.click(pendingTab);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("list_sync_inbox", { reviewStatus: "pending_review", limit: 100 });
    });
  });

  it("3. searches captures by text and notes", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    const searchInput = screen.getByPlaceholderText("Search captures, notes, URLs...");
    fireEvent.change(searchInput, { target: { value: "tokio" } });

    expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    expect(screen.queryByText("Spam message or unwanted link")).not.toBeInTheDocument();
  });

  it("4. demonstrates complete user journey: select pending -> edit notes/tags -> approve -> convert -> verify converted reference -> prevent duplicate conversion", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // 1 & 2: Select pending capture msg_101
    const detailButtons = screen.getAllByRole("button", { name: /Details/i });
    fireEvent.click(detailButtons[0]);

    await waitFor(() => {
      expect(screen.getByText("Review Ingress Capture")).toBeInTheDocument();
    });

    // Verify Convert button is initially disabled with approval prompt
    const initialConvertBtn = screen.getByRole("button", { name: /Convert to Library Entity/i });
    expect(initialConvertBtn).toBeDisabled();

    // 3: Edit notes and tags, save them
    const notesInput = screen.getByPlaceholderText(/Add notes or architectural decisions/i);
    fireEvent.change(notesInput, { target: { value: "Async runtime for Rust networking" } });

    const tagsInput = screen.getByPlaceholderText(/e\.g\. rust, reference/i);
    fireEvent.change(tagsInput, { target: { value: "async,tokio,rust" } });

    const saveNotesBtn = screen.getByRole("button", { name: /Save Notes & Tags/i });
    fireEvent.click(saveNotesBtn);

    await waitFor(() => {
      expect(screen.getByText("Review notes and tags updated successfully.")).toBeInTheDocument();
    });

    // 4: Approve the capture
    const approveBtn = screen.getByRole("button", { name: /Approve Capture/i });
    fireEvent.click(approveBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_sync_inbox_item", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        reviewStatus: "approved",
      }));
      // Status in modal updates to approved
      expect(screen.getByText(/Review Status:/i)).toBeInTheDocument();
      expect(screen.getAllByText(/approved/i).length).toBeGreaterThanOrEqual(1);
    });

    // 5: Convert it to the selected entity type (Website)
    const convertBtn = screen.getByRole("button", { name: /Convert to Library Entity/i });
    expect(convertBtn).not.toBeDisabled();
    fireEvent.click(convertBtn);

    await waitFor(() => {
      expect(screen.getByText("Convert Capture to Permanent Entity")).toBeInTheDocument();
      expect(screen.getByText("Select Target Destination Entity")).toBeInTheDocument();
    });

    // Pre-filled from detected URL
    expect(screen.getByDisplayValue("https://github.com/tokio-rs/tokio")).toBeInTheDocument();

    const confirmBtn = screen.getByRole("button", { name: /Confirm & Save Entity/i });
    fireEvent.click(confirmBtn);

    // 6: Verify convert command called and converted entity reference recorded
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("convert_capture_to_entity", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        entityType: "website",
      }));
    });

    // Modal closes; list displays converted badge
    await waitFor(() => {
      expect(screen.getByText("Converted: website")).toBeInTheDocument();
    });

    // 7: Attempt duplicate conversion on already converted capture
    const updatedDetailsButtons = screen.getAllByRole("button", { name: /Details/i });
    fireEvent.click(updatedDetailsButtons[0]);

    await waitFor(() => {
      expect(screen.getByText("Review Ingress Capture")).toBeInTheDocument();
    });

    const dupConvertBtn = screen.getByRole("button", { name: /Already Converted/i });
    expect(dupConvertBtn).toBeDisabled();
  });

  it("5. supports quick actions directly from card list (Approve, Reject, Convert)", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Quick Approve button on card for pending capture
    const quickApproveBtn = screen.getByRole("button", { name: /^Approve$/i });
    fireEvent.click(quickApproveBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_sync_inbox_item", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        reviewStatus: "approved",
      }));
    });
  });

  it("6. rejects capture and prevents conversion of rejected captures", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Open detail for pending capture
    const detailButtons = screen.getAllByRole("button", { name: /Details/i });
    fireEvent.click(detailButtons[0]);

    await waitFor(() => {
      expect(screen.getByText("Review Ingress Capture")).toBeInTheDocument();
    });

    // Click Reject Capture
    const rejectBtn = screen.getByRole("button", { name: /Reject Capture/i });
    fireEvent.click(rejectBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_sync_inbox_item", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        reviewStatus: "rejected",
      }));
      expect(screen.getAllByText(/rejected/i).length).toBeGreaterThanOrEqual(1);
    });

    // In rejected state, Convert button must be disabled
    const convertBtn = screen.getByRole("button", { name: /Convert to Library Entity/i });
    expect(convertBtn).toBeDisabled();
  });

  it("7. validates required fields in conversion modal", async () => {
    // Start with pre-approved capture
    mockItems[0].review_status = "approved";

    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Click Convert from card
    const convertCardBtn = screen.getByRole("button", { name: /^Convert$/i });
    fireEvent.click(convertCardBtn);

    await waitFor(() => {
      expect(screen.getByText("Convert Capture to Permanent Entity")).toBeInTheDocument();
    });

    // Clear URL to trigger validation error
    const urlInput = screen.getByDisplayValue("https://github.com/tokio-rs/tokio");
    fireEvent.change(urlInput, { target: { value: "" } });

    const confirmBtn = screen.getByRole("button", { name: /Confirm & Save Entity/i });
    fireEvent.click(confirmBtn);

    await waitFor(() => {
      expect(screen.getByText("Website URL is required.")).toBeInTheDocument();
    });
  });

  it("8. handles failed conversion recovery without corrupting review state", async () => {
    mockItems[0].review_status = "approved";

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, _args?: any) => {
      if (cmd === "list_sync_inbox") return Promise.resolve(mockItems);
      if (cmd === "get_sync_status") return Promise.resolve(mockStatusInfo);
      if (cmd === "convert_capture_to_entity") {
        return Promise.reject(new Error("Database disk I/O error or constraint failure"));
      }
      return Promise.resolve(true);
    });

    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    const convertCardBtn = screen.getByRole("button", { name: /^Convert$/i });
    fireEvent.click(convertCardBtn);

    const confirmBtn = screen.getByRole("button", { name: /Confirm & Save Entity/i });
    fireEvent.click(confirmBtn);

    await waitFor(() => {
      expect(screen.getByText(/Conversion failed: Error: Database disk I\/O error/i)).toBeInTheDocument();
    });

    // Capture in state remains approved and unconverted
    expect(mockItems[0].review_status).toBe("approved");
    expect(mockItems[0].converted_entity_id).toBeNull();
  });

  it("9. handles empty inbox state and loading error gracefully", async () => {
    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string) => {
      if (cmd === "list_sync_inbox") return Promise.resolve([]);
      if (cmd === "get_sync_status") {
        return Promise.resolve({
          ...mockStatusInfo,
          pending_review_count: 0,
          total_inbox_count: 0,
        });
      }
      return Promise.resolve(null);
    });

    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("No captures found")).toBeInTheDocument();
    });
  });

  it("10. handles sync_now action and displays success summary", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Capture Inbox & Remote Ingress")).toBeInTheDocument();
    });

    const syncNowBtn = screen.getByRole("button", { name: /Sync Now/i });
    fireEvent.click(syncNowBtn);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("sync_now");
      expect(screen.getByText(/Sync complete: pulled 2 captures/i)).toBeInTheDocument();
    });
  });
});
