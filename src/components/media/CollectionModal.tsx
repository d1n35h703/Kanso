import React, { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Folder, Plus, Trash2, X, Check, Tag } from "lucide-react";
import { Button } from "../ui/Button";
import { useEscapeKey } from "../../hooks/useEscapeKey";

interface CollectionRecord {
  id: String;
  name: String;
  description: String | null;
  icon: String | null;
  color: String | null;
  item_count: number;
  created_at: String;
  updated_at: String;
}

interface CollectionItemRecord {
  id: String;
  collection_id: String;
  entity_type: String;
  entity_id: String;
  sort_order: number;
  added_at: String;
}

interface CollectionModalProps {
  isOpen: boolean;
  onClose: () => void;
  entityType?: "game" | "movie" | "series" | "anime" | "book" | "website";
  entityId?: string;
  entityTitle?: string;
}

export const CollectionModal: React.FC<CollectionModalProps> = ({
  isOpen,
  onClose,
  entityType,
  entityId,
  entityTitle,
}) => {
  const [collections, setCollections] = useState<CollectionRecord[]>([]);
  const [activeItems, setActiveItems] = useState<Record<string, boolean>>({});
  const [isLoading, setIsLoading] = useState(false);
  const [newColName, setNewColName] = useState("");
  const [newColDesc, setNewColDesc] = useState("");
  const [isCreating, setIsCreating] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEscapeKey(isOpen, onClose);

  useEffect(() => {
    if (isOpen) {
      loadCollections();
    }
  }, [isOpen, entityId]);

  async function loadCollections() {
    setIsLoading(true);
    try {
      const list = await invoke<CollectionRecord[]>("list_collections_cmd");
      setCollections(Array.isArray(list) ? list : []);

      if (entityId && entityType) {
        // Find which collections this entity belongs to
        const membership: Record<string, boolean> = {};
        for (const col of list) {
          try {
            const items = await invoke<CollectionItemRecord[]>("list_collection_items_cmd", {
              collectionId: col.id,
            });
            if (items.some((it) => it.entity_type === entityType && it.entity_id === entityId)) {
              membership[String(col.id)] = true;
            }
          } catch {
            // ignore
          }
        }
        setActiveItems(membership);
      }
    } catch (err) {
      console.error("Failed to load collections:", err);
    } finally {
      setIsLoading(false);
    }
  }

  async function handleCreateCollection(e: React.FormEvent) {
    e.preventDefault();
    if (!newColName.trim()) return;

    try {
      setErrorMessage(null);
      await invoke("create_collection_cmd", {
        input: {
          name: newColName.trim(),
          description: newColDesc.trim() || null,
          icon: "folder",
          color: "#2E64A8",
        },
      });
      setNewColName("");
      setNewColDesc("");
      setIsCreating(false);
      loadCollections();
    } catch (err) {
      setErrorMessage(`Failed to create collection: ${err}`);
    }
  }

  async function handleToggleMembership(collectionId: string) {
    if (!entityId || !entityType) return;
    const isCurrentlyIn = !!activeItems[collectionId];

    try {
      setErrorMessage(null);
      if (isCurrentlyIn) {
        await invoke("remove_item_from_collection_cmd", {
          collectionId,
          entityType,
          entityId,
        });
        setActiveItems((prev) => ({ ...prev, [collectionId]: false }));
      } else {
        await invoke("add_item_to_collection_cmd", {
          collectionId,
          entityType,
          entityId,
        });
        setActiveItems((prev) => ({ ...prev, [collectionId]: true }));
      }
      loadCollections();
    } catch (err) {
      setErrorMessage(`Failed to update collection membership: ${err}`);
    }
  }

  async function handleDeleteCollection(id: string) {
    if (!confirm("Are you sure you want to permanently delete this collection?")) return;
    try {
      setErrorMessage(null);
      await invoke("delete_collection_cmd", { id });
      loadCollections();
    } catch (err) {
      setErrorMessage(`Delete collection failed: ${err}`);
    }
  }

  if (!isOpen) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl spatial-modal p-6 space-y-5"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3.5">
          <div className="flex items-center gap-2.5">
            <div className="w-9 h-9 rounded-xl bg-[var(--color-accent-soft)] flex items-center justify-center text-[var(--color-accent)]">
              <Folder className="w-4 h-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[var(--color-ink)]">
                {entityTitle ? `Add "${entityTitle}" to Collection` : "Manage Collections"}
              </h2>
              <p className="text-[11px] text-[var(--color-ink-2)]">Cross-media curated lists and shelves</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close modal"
            className="p-1 text-[var(--color-muted)] hover:text-[var(--color-ink)] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {errorMessage && (
          <div className="p-2.5 rounded-xl bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 text-xs text-[var(--color-danger)]">
            {errorMessage}
          </div>
        )}

        {/* Create Collection Form */}
        {isCreating ? (
          <form onSubmit={handleCreateCollection} className="space-y-3 bg-[var(--color-paper)] border border-[var(--color-rule)] p-3 rounded-2xl">
            <h3 className="text-xs font-semibold text-[var(--color-ink)]">Create New Collection</h3>
            <input
              type="text"
              placeholder="Collection Name (e.g. Cyberpunk Favorites)"
              value={newColName}
              onChange={(e) => setNewColName(e.target.value)}
              className="w-full bg-[var(--color-surface)] border border-[var(--color-rule)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
              autoFocus
            />
            <input
              type="text"
              placeholder="Description (optional)"
              value={newColDesc}
              onChange={(e) => setNewColDesc(e.target.value)}
              className="w-full bg-[var(--color-surface)] border border-[var(--color-rule)] rounded-xl px-2.5 py-1.5 text-xs text-[var(--color-ink)] outline-none focus:border-[var(--color-accent)]"
            />
            <div className="flex justify-end gap-2 pt-1">
              <Button variant="ghost" size="sm" type="button" onClick={() => setIsCreating(false)}>
                Cancel
              </Button>
              <Button variant="accent" size="sm" type="submit">
                Create
              </Button>
            </div>
          </form>
        ) : (
          <Button
            variant="outline"
            size="sm"
            onClick={() => setIsCreating(true)}
            className="w-full justify-center gap-1.5 text-xs"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>Create New Collection</span>
          </Button>
        )}

        {/* Collections List */}
        <div className="space-y-2 max-h-60 overflow-y-auto pr-1">
          {isLoading ? (
            <p className="text-xs text-[var(--color-muted)] py-4 text-center">Loading collections...</p>
          ) : collections.length === 0 ? (
            <p className="text-xs text-[var(--color-muted)] py-4 text-center border border-dashed border-[var(--color-rule)] rounded-2xl">
              No collections created yet.
            </p>
          ) : (
            collections.map((col) => {
              const colId = String(col.id);
              const isIn = !!activeItems[colId];

              return (
                <div
                  key={colId}
                  className={`flex items-center justify-between p-2.5 rounded-xl border transition-colors ${
                    isIn
                      ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)]"
                      : "bg-[var(--color-paper)] border-[var(--color-rule-subtle)] hover:border-[var(--color-ink)]"
                  }`}
                >
                  <div className="flex items-center gap-2.5 flex-1 min-w-0">
                    <Tag className="w-3.5 h-3.5 text-[var(--color-accent)] shrink-0" />
                    <div className="truncate">
                      <div className="text-xs font-semibold text-[var(--color-ink)] truncate">
                        {String(col.name)}
                      </div>
                      <div className="text-[10px] text-[var(--color-muted)]">
                        {col.item_count} items
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    {entityId && (
                      <button
                        onClick={() => handleToggleMembership(colId)}
                        className={`p-1.5 rounded-xl border text-xs flex items-center gap-1 cursor-pointer transition-colors ${
                          isIn
                            ? "bg-[var(--color-accent)] text-[var(--color-accent-ink)] border-[var(--color-accent)]"
                            : "bg-[var(--color-surface)] border-[var(--color-rule)] text-[var(--color-ink-2)] hover:text-[var(--color-ink)]"
                        }`}
                      >
                        {isIn ? <Check className="w-3 h-3" /> : <Plus className="w-3 h-3" />}
                        <span className="text-[11px]">{isIn ? "Added" : "Add"}</span>
                      </button>
                    )}

                    <button
                      type="button"
                      onClick={() => handleDeleteCollection(colId)}
                      title="Delete collection"
                      className="p-1.5 rounded-xl hover:bg-[var(--color-danger-soft)] text-[var(--color-muted)] hover:text-[var(--color-danger)] transition-colors cursor-pointer"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>

        <div className="flex justify-end pt-2 border-t border-[var(--color-rule)]">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Done
          </Button>
        </div>
      </div>
    </div>
  );
};
