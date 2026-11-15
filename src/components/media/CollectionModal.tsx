import React, { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Folder, Plus, Trash2, X, Check, Tag } from "lucide-react";
import { Button } from "../ui/Button";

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
      await invoke("create_collection_cmd", {
        input: {
          name: newColName.trim(),
          description: newColDesc.trim() || null,
          icon: "folder",
          color: "#d98b48",
        },
      });
      setNewColName("");
      setNewColDesc("");
      setIsCreating(false);
      loadCollections();
    } catch (err) {
      alert(`Failed to create collection: ${err}`);
    }
  }

  async function handleToggleMembership(collectionId: string) {
    if (!entityId || !entityType) return;
    const isCurrentlyIn = !!activeItems[collectionId];

    try {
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
      alert(`Failed to update collection membership: ${err}`);
    }
  }

  async function handleDeleteCollection(id: string) {
    if (!confirm("Are you sure you want to permanently delete this collection?")) return;
    try {
      await invoke("delete_collection_cmd", { id });
      loadCollections();
    } catch (err) {
      alert(`Delete collection failed: ${err}`);
    }
  }

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md bg-[#191d20] border border-[#2d3338] rounded-2xl shadow-2xl p-6 space-y-5"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-[#202428] pb-3">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-[#101214] border border-[#252a2e] flex items-center justify-center text-[#d98b48]">
              <Folder className="w-4 h-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-[#f3f0ea]">
                {entityTitle ? `Add "${entityTitle}" to Collection` : "Manage Collections"}
              </h2>
              <p className="text-[11px] text-[#a3a6a8]">Cross-media curated lists and shelves</p>
            </div>
          </div>
          <button onClick={onClose} className="p-1 text-[#747a7d] hover:text-[#f3f0ea]">
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Create Collection Form */}
        {isCreating ? (
          <form onSubmit={handleCreateCollection} className="space-y-3 bg-[#101214] border border-[#252a2e] p-3 rounded-xl">
            <h3 className="text-xs font-semibold text-[#f3f0ea]">Create New Collection</h3>
            <input
              type="text"
              placeholder="Collection Name (e.g. Cyberpunk Favorites)"
              value={newColName}
              onChange={(e) => setNewColName(e.target.value)}
              className="w-full bg-[#191d20] border border-[#2d3338] rounded-lg px-2.5 py-1.5 text-xs text-[#f3f0ea] outline-none focus:border-[#d98b48]"
              autoFocus
            />
            <input
              type="text"
              placeholder="Description (optional)"
              value={newColDesc}
              onChange={(e) => setNewColDesc(e.target.value)}
              className="w-full bg-[#191d20] border border-[#2d3338] rounded-lg px-2.5 py-1.5 text-xs text-[#f3f0ea] outline-none focus:border-[#d98b48]"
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
            <p className="text-xs text-[#747a7d] py-4 text-center">Loading collections...</p>
          ) : collections.length === 0 ? (
            <p className="text-xs text-[#747a7d] py-4 text-center border border-dashed border-[#202428] rounded-xl">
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
                      ? "bg-[#d98b48]/10 border-[#d98b48]/40"
                      : "bg-[#101214] border-[#252a2e] hover:border-[#373e44]"
                  }`}
                >
                  <div className="flex items-center gap-2.5 flex-1 min-w-0">
                    <Tag className="w-3.5 h-3.5 text-[#d98b48] shrink-0" />
                    <div className="truncate">
                      <div className="text-xs font-semibold text-[#f3f0ea] truncate">
                        {String(col.name)}
                      </div>
                      <div className="text-[10px] text-[#747a7d]">
                        {col.item_count} items
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    {entityId && (
                      <button
                        onClick={() => handleToggleMembership(colId)}
                        className={`p-1.5 rounded-lg border text-xs flex items-center gap-1 cursor-pointer transition-colors ${
                          isIn
                            ? "bg-[#d98b48] text-[#101214] border-[#d98b48]"
                            : "bg-[#191d20] border-[#2d3338] text-[#a3a6a8] hover:text-[#f3f0ea]"
                        }`}
                      >
                        {isIn ? <Check className="w-3 h-3" /> : <Plus className="w-3 h-3" />}
                        <span className="text-[11px]">{isIn ? "Added" : "Add"}</span>
                      </button>
                    )}

                    <button
                      onClick={() => handleDeleteCollection(colId)}
                      title="Delete collection"
                      className="p-1.5 rounded hover:bg-red-950/60 text-[#747a7d] hover:text-red-400 transition-colors cursor-pointer"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>

        <div className="flex justify-end pt-2 border-t border-[#202428]">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Done
          </Button>
        </div>
      </div>
    </div>
  );
};
