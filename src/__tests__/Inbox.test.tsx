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

describe("Inbox UI: Clean Waiting Queue, History, Clear All & Simple Wording", () => {
  let mockItems: SyncInboxItem[];

  const getDynamicStatus = (): SyncStateInfo => ({
    last_local_durable_seq: 3,
    last_cloud_confirmed_seq: 3,
    is_locked: false,
    pending_review_count: mockItems.filter((i) => i.review_status === "pending_review").length,
    total_inbox_count: mockItems.length,
  });

  beforeEach(() => {
    vi.clearAllMocks();
    mockItems = createMockItems();

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args?: any) => {
      if (cmd === "list_sync_inbox") {
        if (args?.reviewStatus) {
          return Promise.resolve(mockItems.filter((i) => i.review_status === args.reviewStatus));
        }
        return Promise.resolve([...mockItems]);
      }
      if (cmd === "get_sync_status") {
        return Promise.resolve(getDynamicStatus());
      }
      if (cmd === "list_sync_conflicts") {
        return Promise.resolve([]);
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
      if (cmd === "clear_inbox_history") {
        const before = mockItems.length;
        mockItems = mockItems.filter((i) => i.review_status === "pending_review");
        return Promise.resolve(before - mockItems.length);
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

  it("1. shows only waiting messages in main Inbox and hides accepted/rejected items in History", async () => {
    render(<InboxPage isTauriEnv={true} />);

    expect(screen.getByText("Loading messages...")).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Inbox" })).toBeInTheDocument();
      expect(screen.getByText("Waiting:")).toBeInTheDocument();
    });

    // Pending message is shown
    expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    // Accepted and rejected messages do NOT clutter the main Inbox
    expect(screen.queryByText("/project Cloud Bridge Synchronization Architecture in Rust")).not.toBeInTheDocument();
    expect(screen.queryByText("Spam message or unwanted link")).not.toBeInTheDocument();

    // History button displays count of reviewed items (2)
    const historyBtn = screen.getByRole("button", { name: /History/i });
    expect(historyBtn).toHaveTextContent("2");
  });

  it("2. opens History view, filters by Accepted/Rejected, and clears all history with confirmation", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Switch to History view
    fireEvent.click(screen.getByRole("button", { name: /History/i }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Inbox History" })).toBeInTheDocument();
      expect(screen.getByText("/project Cloud Bridge Synchronization Architecture in Rust")).toBeInTheDocument();
      expect(screen.getByText("Spam message or unwanted link")).toBeInTheDocument();
    });

    // Waiting message is NOT in History
    expect(screen.queryByText("Interesting library https://github.com/tokio-rs/tokio")).not.toBeInTheDocument();

    // Filter to Accepted only
    fireEvent.click(screen.getByRole("button", { name: /^Accepted$/i }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("list_sync_inbox", { reviewStatus: "approved", limit: 100 });
    });

    // Click Clear All -> shows inline confirmation
    fireEvent.click(screen.getByRole("button", { name: /Clear All/i }));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    expect(screen.getByText(/Items already saved to your library won't be deleted/i)).toBeInTheDocument();

    // Confirm Clear All
    fireEvent.click(screen.getByRole("button", { name: /Yes, Clear All/i }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("clear_inbox_history");
      expect(screen.getByText("Cleared 2 items from history.")).toBeInTheDocument();
      expect(screen.getByText("No history yet")).toBeInTheDocument();
    });

    // Return to Messages tab -> waiting message is still intact
    fireEvent.click(screen.getByRole("tab", { name: /Messages/i }));
    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });
  });

  it("3. accepting or rejecting a message removes it from main Inbox immediately", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Click Accept on card
    fireEvent.click(screen.getByRole("button", { name: /^Accept$/i }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_sync_inbox_item", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        reviewStatus: "approved",
      }));
      expect(screen.getByText("Message accepted and moved to History.")).toBeInTheDocument();
      expect(screen.getByText("All caught up!")).toBeInTheDocument();
    });

    // Message is now visible in History
    fireEvent.click(screen.getByRole("button", { name: /History/i }));
    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });
  });

  it("4. searches messages by text and notes", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    const searchInput = screen.getByPlaceholderText("Search messages, notes, links...");
    fireEvent.change(searchInput, { target: { value: "nonexistent-term" } });

    expect(screen.getByText("No matching messages")).toBeInTheDocument();
  });

  it("5. complete flow: open waiting -> save notes -> accept -> save to library -> prevent duplicate", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    // Open details modal
    fireEvent.click(screen.getByRole("button", { name: /^Open$/i }));

    await waitFor(() => {
      expect(screen.getByText("Message Details")).toBeInTheDocument();
    });

    // Save to Library button is disabled until accepted
    const initialSaveBtn = screen.getByRole("button", { name: /Save to Library/i });
    expect(initialSaveBtn).toBeDisabled();

    // Edit notes and tags, save them
    fireEvent.change(screen.getByPlaceholderText(/Add a note/i), {
      target: { value: "Async runtime for Rust networking" },
    });
    fireEvent.change(screen.getByPlaceholderText(/e\.g\. work/i), {
      target: { value: "async,tokio,rust" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Save Notes/i }));

    await waitFor(() => {
      expect(screen.getByText("Notes saved.")).toBeInTheDocument();
    });

    // Accept the message in the modal
    const acceptButtons = screen.getAllByRole("button", { name: /^Accept$/i });
    fireEvent.click(acceptButtons[acceptButtons.length - 1]);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_sync_inbox_item", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        reviewStatus: "approved",
      }));
    });

    // Save to Library is now enabled
    const saveToLibBtn = screen.getByRole("button", { name: /Save to Library/i });
    expect(saveToLibBtn).not.toBeDisabled();
    fireEvent.click(saveToLibBtn);

    await waitFor(() => {
      expect(screen.getByText("Choose where to save")).toBeInTheDocument();
    });

    // Pre-filled from detected URL
    expect(screen.getByDisplayValue("https://github.com/tokio-rs/tokio")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("convert_capture_to_entity", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        entityType: "website",
      }));
      expect(screen.getByText("Saved to library (website).")).toBeInTheDocument();
    });

    // Check History: shows "Saved as website" and modal disables duplicate save
    fireEvent.click(screen.getByRole("button", { name: /History/i }));
    await waitFor(() => {
      expect(screen.getByText("Saved as website")).toBeInTheDocument();
    });

    const openButtons = screen.getAllByRole("button", { name: /^Open$/i });
    fireEvent.click(openButtons[0]);

    await waitFor(() => {
      expect(screen.getByText("Message Details")).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: /Already Saved/i })).toBeDisabled();
  });

  it("6. rejects message and disables Save to Library", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /^Open$/i }));
    await waitFor(() => {
      expect(screen.getByText("Message Details")).toBeInTheDocument();
    });

    const rejectButtons = screen.getAllByRole("button", { name: /^Reject$/i });
    fireEvent.click(rejectButtons[rejectButtons.length - 1]);

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("update_sync_inbox_item", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        reviewStatus: "rejected",
      }));
    });

    expect(screen.getByRole("button", { name: /Save to Library/i })).toBeDisabled();
  });

  it("7. validates required fields when saving to library from History", async () => {
    mockItems[0].review_status = "approved";

    render(<InboxPage isTauriEnv={true} />);

    // Switch to History where accepted items live
    fireEvent.click(screen.getByRole("button", { name: /History/i }));
    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Save to Library/i }));
    await waitFor(() => {
      expect(screen.getByText("Choose where to save")).toBeInTheDocument();
    });

    // Clear URL to trigger validation error
    const urlInput = screen.getByDisplayValue("https://github.com/tokio-rs/tokio");
    fireEvent.change(urlInput, { target: { value: "" } });

    fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(screen.getByText("Website URL is required.")).toBeInTheDocument();
    });
  });

  it("8. handles failed save to library without corrupting status", async () => {
    mockItems[0].review_status = "approved";

    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args?: any) => {
      if (cmd === "list_sync_inbox") {
        if (args?.reviewStatus) {
          return Promise.resolve(mockItems.filter((i) => i.review_status === args.reviewStatus));
        }
        return Promise.resolve([...mockItems]);
      }
      if (cmd === "get_sync_status") return Promise.resolve(getDynamicStatus());
      if (cmd === "list_sync_conflicts") return Promise.resolve([]);
      if (cmd === "convert_capture_to_entity") {
        return Promise.reject(new Error("Database disk I/O error or constraint failure"));
      }
      return Promise.resolve(true);
    });

    render(<InboxPage isTauriEnv={true} />);

    fireEvent.click(screen.getByRole("button", { name: /History/i }));
    await waitFor(() => {
      expect(screen.getByText("Interesting library https://github.com/tokio-rs/tokio")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Save to Library/i }));
    fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    await waitFor(() => {
      expect(screen.getByText(/Could not save: Error: Database disk I\/O error/i)).toBeInTheDocument();
    });

    expect(mockItems[0].review_status).toBe("approved");
    expect(mockItems[0].converted_entity_id).toBeNull();
  });

  it("9. handles empty inbox state gracefully", async () => {
    mockItems = [];

    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText("All caught up!")).toBeInTheDocument();
    });
  });

  it("10. handles Auto-Sync button and displays plain-English summary", async () => {
    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Inbox" })).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: /Auto-Sync/i }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("sync_now");
      expect(screen.getByText("Synced 2 new messages.")).toBeInTheDocument();
    });
  });

  it("11. runs Auto-Sort and renders one-click Save buttons for unsure AI suggestions", async () => {
    mockItems[0].payload.ai_suggestion = {
      entity_type: "book",
      title: "Dune",
      creator: "Frank Herbert",
      year: 1965,
      confidence: 0.6,
      reason: "Famous as both a sci-fi novel and film.",
      alternatives: ["movie"],
      provider: "openrouter",
    };

    const baseImpl = (invoke as unknown as ReturnType<typeof vi.fn>).getMockImplementation() as
      | ((cmd: string, args?: any) => any)
      | undefined;
    (invoke as unknown as ReturnType<typeof vi.fn>).mockImplementation((cmd: string, args?: any) => {
      if (cmd === "auto_sort_inbox") {
        return Promise.resolve({
          processed_count: 1,
          auto_saved_count: 0,
          needs_review_count: 1,
          skipped_count: 0,
          used_openrouter: true,
          openrouter_error: null,
          items: [],
        });
      }
      return baseImpl ? baseImpl(cmd, args) : Promise.resolve(null);
    });

    render(<InboxPage isTauriEnv={true} />);

    await waitFor(() => {
      expect(screen.getByText(/Famous as both a sci-fi novel and film/i)).toBeInTheDocument();
    });

    // Click Auto-Sort button
    fireEvent.click(screen.getByRole("button", { name: /Auto-Sort/i }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("auto_sort_inbox");
    });

    // Click one-click "Save as Movie" suggestion chip
    fireEvent.click(screen.getByRole("button", { name: /Save as Movie/i }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("convert_capture_to_entity", expect.objectContaining({
        source: "telegram",
        externalId: "msg_101",
        entityType: "movie",
      }));
      expect(screen.getByText(/Saved "Dune" to movies/i)).toBeInTheDocument();
    });
  });
});
