import React, { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card, CardHeader, CardTitle, CardContent } from "../components/ui/Card";
import { Button } from "../components/ui/Button";
import { Badge } from "../components/ui/Badge";
import { ConfirmDeleteModal } from "../components/ui/ConfirmDeleteModal";
import { parseCommaTags } from "../lib/utils";
import { useEscapeKey } from "../hooks/useEscapeKey";
import { useInboxSyncRefresh } from "../hooks/useInboxSyncRefresh";
import {
  Globe,
  Plus,
  Search,
  Star,
  ExternalLink,
  Trash2,
  Edit3,
  Tag as TagIcon,
  Filter,
  AlertCircle,
  FolderPlus,
  BookOpen,
} from "lucide-react";

export interface Website {
  id: string;
  raw_url: string;
  normalized_url: string;
  title: string;
  description: string | null;
  favicon_url: string | null;
  category_id: string | null;
  category_name: string | null;
  is_favorite: boolean;
  is_archived: boolean;
  notes: string | null;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface WebsiteCategory {
  id: string;
  name: string;
  icon: string | null;
  is_custom: boolean;
  created_at: string;
}

interface WebsitesPageProps {
  isTauriEnv?: boolean;
}

export function WebsitesPage({ isTauriEnv = true }: WebsitesPageProps) {
  const [websites, setWebsites] = useState<Website[]>([]);
  const [categories, setCategories] = useState<WebsiteCategory[]>([]);
  const [selectedCategory, setSelectedCategory] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [favoritesOnly, setFavoritesOnly] = useState<boolean>(false);
  const [selectedTag, setSelectedTag] = useState<string | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Modals state
  const [addModalOpen, setAddModalOpen] = useState<boolean>(false);
  const [editWebsite, setEditWebsite] = useState<Website | null>(null);
  const [detailWebsite, setDetailWebsite] = useState<Website | null>(null);
  const [deleteCandidate, setDeleteCandidate] = useState<Website | null>(null);
  const [newCategoryModalOpen, setNewCategoryModalOpen] = useState<boolean>(false);

  useEscapeKey(newCategoryModalOpen || addModalOpen || !!detailWebsite, () => {
    if (newCategoryModalOpen) {
      setNewCategoryModalOpen(false);
    } else if (addModalOpen) {
      setAddModalOpen(false);
      setEditWebsite(null);
    } else if (detailWebsite) {
      setDetailWebsite(null);
    }
  });

  // Add form fields
  const [formUrl, setFormUrl] = useState("");
  const [formTitle, setFormTitle] = useState("");
  const [formDescription, setFormDescription] = useState("");
  const [formCategory, setFormCategory] = useState("");
  const [formTags, setFormTags] = useState("");
  const [formNotes, setFormNotes] = useState("");
  const [formFavorite, setFormFavorite] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  // New Category field
  const [newCatName, setNewCatName] = useState("");

  useEffect(() => {
    let active = true;
    invoke<WebsiteCategory[]>("list_website_categories")
      .then((catList) => {
        if (active) setCategories(Array.isArray(catList) ? catList : []);
      })
      .catch((err: unknown) => {
        console.warn("Failed to load website categories:", err);
        if (active && !isTauriEnv) {
          setCategories([
            { id: "cat_articles", name: "Articles & Reading", icon: "newspaper", is_custom: false, created_at: "" },
            { id: "cat_tools", name: "Developer Tools", icon: "wrench", is_custom: false, created_at: "" },
          ]);
        }
      });
    return () => {
      active = false;
    };
  }, [isTauriEnv]);

  useInboxSyncRefresh(() => {
    void loadData();
  });

  const loadData = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);
    try {
      const siteList = await invoke<Website[]>("list_websites", {
        filter: {
          query: searchQuery.trim() || null,
          category_id: selectedCategory === "all" ? null : selectedCategory,
          favorites_only: favoritesOnly || null,
          tag: selectedTag || null,
        },
      });

      setWebsites(Array.isArray(siteList) ? siteList : []);
    } catch (err: unknown) {
      console.warn("Failed to load websites:", err);
      // In mock/preview browser mode
      if (!isTauriEnv) {
        setWebsites([]);
      } else {
        const msg = typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
        setErrorMessage(msg);
      }
    } finally {
      setIsLoading(false);
    }
  }, [searchQuery, selectedCategory, favoritesOnly, selectedTag, isTauriEnv]);

  useEffect(() => {
    const timer = setTimeout(() => {
      loadData();
    }, searchQuery ? 150 : 0);
    return () => clearTimeout(timer);
  }, [loadData, searchQuery]);

  async function handleOpenUrl(url: string, e?: React.MouseEvent) {
    if (e) e.stopPropagation();
    try {
      await invoke("open_website_url", { url });
    } catch (err) {
      console.error("Failed to open browser:", err);
      alert(`Could not open URL: ${err}`);
    }
  }

  async function handleCreateWebsite(e: React.FormEvent) {
    e.preventDefault();
    setFormError(null);

    if (!formUrl.trim()) {
      setFormError("URL is required");
      return;
    }
    if (!formTitle.trim()) {
      setFormError("Title is required");
      return;
    }

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);

      await invoke("create_website", {
        input: {
          url: formUrl.trim(),
          title: formTitle.trim(),
          description: formDescription.trim() || null,
          category_id: formCategory || null,
          is_favorite: formFavorite,
          notes: formNotes.trim() || null,
          tags: tagsArray.length > 0 ? tagsArray : null,
        },
      });

      // Reset and close
      setFormUrl("");
      setFormTitle("");
      setFormDescription("");
      setFormCategory("");
      setFormTags("");
      setFormNotes("");
      setFormFavorite(false);
      setAddModalOpen(false);
      loadData();
    } catch (err: unknown) {
      const msg = typeof err === "object" && err !== null && "message" in err
        ? (err as { message: string }).message
        : String(err);
      setFormError(msg);
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleUpdateWebsite(e: React.FormEvent) {
    e.preventDefault();
    if (!editWebsite) return;
    setFormError(null);

    setIsSubmitting(true);
    try {
      const tagsArray = parseCommaTags(formTags);

      await invoke("update_website", {
        input: {
          id: editWebsite.id,
          url: formUrl.trim() || null,
          title: formTitle.trim() || null,
          description: formDescription.trim() || null,
          category_id: formCategory || null,
          is_favorite: formFavorite,
          is_archived: editWebsite.is_archived,
          notes: formNotes.trim() || null,
          tags: tagsArray,
        },
      });

      setEditWebsite(null);
      loadData();
    } catch (err: unknown) {
      const msg = typeof err === "object" && err !== null && "message" in err
        ? (err as { message: string }).message
        : String(err);
      setFormError(msg);
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleDeleteWebsite() {
    if (!deleteCandidate) return;
    try {
      await invoke("delete_website", { id: deleteCandidate.id });
      setDeleteCandidate(null);
      if (detailWebsite?.id === deleteCandidate.id) {
        setDetailWebsite(null);
      }
      loadData();
    } catch (err) {
      console.error("Delete failed:", err);
      alert(`Delete failed: ${err}`);
    }
  }

  async function handleCreateCategory(e: React.FormEvent) {
    e.preventDefault();
    if (!newCatName.trim()) return;

    try {
      const newCat = await invoke<WebsiteCategory>("create_website_category", {
        name: newCatName.trim(),
        icon: "folder",
      });
      setCategories((prev) => [...prev, newCat]);
      setFormCategory(newCat.id);
      setNewCatName("");
      setNewCategoryModalOpen(false);
    } catch (err) {
      alert(`Failed to create category: ${err}`);
    }
  }

  function startEdit(site: Website, e?: React.MouseEvent) {
    if (e) e.stopPropagation();
    setEditWebsite(site);
    setFormUrl(site.raw_url);
    setFormTitle(site.title);
    setFormDescription(site.description ?? "");
    setFormCategory(site.category_id ?? "");
    setFormTags(site.tags.join(", "));
    setFormNotes(site.notes ?? "");
    setFormFavorite(site.is_favorite);
    setFormError(null);
  }

  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      {/* Top Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-5 border-b border-[var(--color-rule-subtle)]">
        <div>
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-2xl bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] flex items-center justify-center text-[var(--color-accent)]">
              <Globe className="w-5 h-5" />
            </div>
            <div>
              <h1 className="text-xl font-bold text-[var(--color-ink)]">Websites</h1>
              <p className="text-xs text-[var(--color-ink-2)] mt-0.5">
                Your saved bookmarks and links.
              </p>
            </div>
          </div>
        </div>

        <div className="flex items-center gap-2.5">
          <Button
            variant="accent"
            size="sm"
            onClick={() => {
              setFormUrl("");
              setFormTitle("");
              setFormDescription("");
              setFormCategory("");
              setFormTags("");
              setFormNotes("");
              setFormFavorite(false);
              setFormError(null);
              setAddModalOpen(true);
            }}
          >
            <Plus className="w-4 h-4 mr-1" />
            Add Website
          </Button>
        </div>
      </div>

      {/* Filter & Search Bar */}
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] p-3 rounded-2xl">
        <div className="flex items-center gap-2 flex-1 max-w-md bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-3 py-1.5 focus-within:border-[var(--color-accent)]">
          <Search className="w-3.5 h-3.5 text-[var(--color-muted)]" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search titles, URLs, notes, or tags..."
            className="w-full bg-transparent outline-none text-xs text-[var(--color-ink)] placeholder-[var(--color-muted)]"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Category Dropdown */}
          <div className="flex items-center gap-1.5 bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-xl px-2.5 py-1 text-xs text-[var(--color-ink-2)]">
            <Filter className="w-3.5 h-3.5 text-[var(--color-muted)]" />
            <select
              value={selectedCategory}
              onChange={(e) => setSelectedCategory(e.target.value)}
              className="bg-transparent outline-none text-xs text-[var(--color-ink)] cursor-pointer"
            >
              <option value="all" className="bg-[var(--color-surface)]">All Categories</option>
              {categories.map((cat) => (
                <option key={cat.id} value={cat.id} className="bg-[var(--color-surface)]">
                  {cat.name}
                </option>
              ))}
            </select>
          </div>

          {/* Favorites Filter Toggle */}
          <button
            onClick={() => setFavoritesOnly(!favoritesOnly)}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl border text-xs transition-colors cursor-pointer ${
              favoritesOnly
                ? "bg-[var(--color-accent-soft)] border-[var(--color-accent)] text-[var(--color-accent)] font-semibold"
                : "bg-[var(--color-paper)] border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-ink)]"
            }`}
          >
            <Star className={`w-3.5 h-3.5 ${favoritesOnly ? "fill-[var(--color-accent)]" : ""}`} />
            <span>Favorites</span>
          </button>

          {/* Tag Filter Indicator if active */}
          {selectedTag && (
            <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-xl bg-[var(--color-paper-2)] border border-[var(--color-rule-subtle)] text-xs text-[var(--color-accent)]">
              <TagIcon className="w-3 h-3 text-[var(--color-accent)]" />
              <span>#{selectedTag}</span>
              <button
                onClick={() => setSelectedTag(null)}
                className="text-[var(--color-ink-2)] hover:text-[var(--color-ink)] ml-1 font-bold"
              >
                ×
              </button>
            </div>
          )}
        </div>
      </div>

      {errorMessage && (
        <div className="p-3 bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 rounded-xl text-xs text-[var(--color-danger)] flex items-center gap-2">
          <AlertCircle className="w-4 h-4 text-[var(--color-danger)] shrink-0" />
          <span>{errorMessage}</span>
        </div>
      )}

      {/* Website Cards Grid */}
      {isLoading ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {[1, 2, 3].map((n) => (
            <Card key={n} className="animate-pulse h-44 bg-[var(--color-surface)]" />
          ))}
        </div>
      ) : websites.length === 0 ? (
        <div className="py-16 text-center border border-dashed border-[var(--color-rule-subtle)] rounded-2xl bg-[var(--color-surface)] space-y-3">
          <Globe className="w-10 h-10 text-[var(--color-muted)] mx-auto stroke-1" />
          <h3 className="text-sm font-semibold text-[var(--color-ink)]">No websites found</h3>
          <p className="text-xs text-[var(--color-ink-2)] max-w-md mx-auto">
            {searchQuery || selectedCategory !== "all" || favoritesOnly || selectedTag
              ? "No bookmarks match your search or filter criteria. Try clearing filters."
              : "Start by adding your first website bookmark to organize links, docs, and articles."}
          </p>
          {searchQuery || selectedCategory !== "all" || favoritesOnly || selectedTag ? (
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setSearchQuery("");
                setSelectedCategory("all");
                setFavoritesOnly(false);
                setSelectedTag(null);
              }}
            >
              Clear Filters
            </Button>
          ) : (
            <Button
              variant="accent"
              size="sm"
              onClick={() => {
                setEditWebsite(null);
                setAddModalOpen(true);
              }}
            >
              Add Website
            </Button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {websites.map((site) => (
            <Card
              key={site.id}
              onClick={() => setDetailWebsite(site)}
              className="group hover:border-[var(--color-ink)] transition-colors cursor-pointer flex flex-col justify-between"
            >
              <CardHeader className="pb-2">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2 truncate">
                    <div className="w-7 h-7 rounded-xl bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] flex items-center justify-center shrink-0 text-[var(--color-accent)]">
                      <Globe className="w-3.5 h-3.5" />
                    </div>
                    <CardTitle className="truncate group-hover:text-[var(--color-accent)] transition-colors">
                      {site.title}
                    </CardTitle>
                  </div>
                  <button
                    type="button"
                    onClick={async (e) => {
                      e.stopPropagation();
                      try {
                        await invoke("update_website_cmd", {
                          input: { id: site.id, is_favorite: !site.is_favorite },
                        });
                        loadData();
                      } catch {
                        // ignore
                      }
                    }}
                    title={site.is_favorite ? "Remove favorite" : "Mark as favorite"}
                    className="p-1 rounded-xl text-[var(--color-muted)] hover:text-[var(--color-accent)] transition-colors cursor-pointer shrink-0"
                  >
                    <Star
                      className={`w-4 h-4 ${
                        site.is_favorite ? "fill-[var(--color-accent)] text-[var(--color-accent)]" : ""
                      }`}
                    />
                  </button>
                </div>
                <span className="text-[11px] font-mono text-[var(--color-muted)] truncate block mt-0.5">
                  {site.raw_url}
                </span>
              </CardHeader>

              <CardContent className="space-y-3">
                {site.description && (
                  <p className="text-xs text-[var(--color-ink-2)] line-clamp-2 leading-relaxed">
                    {site.description}
                  </p>
                )}

                <div className="flex flex-wrap items-center gap-1.5 pt-1">
                  {site.category_name && (
                    <Badge variant="subtle">{site.category_name}</Badge>
                  )}
                  {site.tags.map((tag) => (
                    <span
                      key={tag}
                      onClick={(e) => {
                        e.stopPropagation();
                        setSelectedTag(tag);
                      }}
                      className="text-[10px] px-2 py-0.5 rounded-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] text-[var(--color-ink-2)] hover:text-[var(--color-accent)] transition-colors"
                    >
                      #{tag}
                    </span>
                  ))}
                </div>

                {/* Card Actions Footer */}
                <div className="mt-3 pt-3 border-t border-[var(--color-rule-subtle)] flex items-center justify-between text-xs">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={(e) => handleOpenUrl(site.raw_url, e)}
                    className="text-[11px] text-[var(--color-accent)] hover:text-[var(--color-accent)]"
                  >
                    <ExternalLink className="w-3.5 h-3.5 mr-1" />
                    Open Browser
                  </Button>

                  <div className="flex items-center gap-1">
                    <button
                      onClick={(e) => startEdit(site, e)}
                      title="Edit website"
                      className="p-1.5 rounded hover:bg-[var(--color-paper-2)] text-[var(--color-muted)] hover:text-[var(--color-ink)] transition-colors cursor-pointer"
                    >
                      <Edit3 className="w-3.5 h-3.5" />
                    </button>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        setDeleteCandidate(site);
                      }}
                      title="Delete website"
                      className="p-1.5 rounded-xl hover:bg-[var(--color-danger-soft)] text-[var(--color-muted)] hover:text-[var(--color-danger)] transition-colors cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}

      {/* Detail / Preview Modal */}
      {detailWebsite && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => setDetailWebsite(null)}
        >
          <div
            className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal overflow-hidden p-6 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between gap-3 border-b border-[var(--color-rule-subtle)] pb-3">
              <div>
                <h2 className="text-base font-bold text-[var(--color-ink)]">{detailWebsite.title}</h2>
                <button
                  type="button"
                  onClick={() => handleOpenUrl(detailWebsite.raw_url)}
                  className="text-xs font-mono text-[var(--color-accent)] hover:underline flex items-center gap-1 mt-0.5 cursor-pointer bg-transparent border-0 p-0 text-left"
                >
                  {detailWebsite.raw_url}
                  <ExternalLink className="w-3 h-3" />
                </button>
              </div>
              <button
                onClick={() => setDetailWebsite(null)}
                className="text-[var(--color-muted)] hover:text-[var(--color-ink)] text-lg font-bold p-1 cursor-pointer"
              >
                ×
              </button>
            </div>

            {detailWebsite.description && (
              <div>
                <span className="text-[10px] font-semibold text-[var(--color-muted)]  block mb-1">
                  Description
                </span>
                <p className="text-xs text-[var(--color-ink-2)] leading-relaxed">{detailWebsite.description}</p>
              </div>
            )}

            {detailWebsite.notes && (
              <div className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-2xl p-3">
                <span className="text-[10px] font-semibold text-[var(--color-muted)]  flex items-center gap-1.5 mb-1.5">
                  <BookOpen className="w-3.5 h-3.5 text-[var(--color-accent)]" />
                  Personal Notes
                </span>
                <p className="text-xs text-[var(--color-ink)] whitespace-pre-wrap">{detailWebsite.notes}</p>
              </div>
            )}

            <div className="flex flex-wrap gap-2 text-xs">
              {detailWebsite.category_name && (
                <Badge variant="subtle">Category: {detailWebsite.category_name}</Badge>
              )}
              {detailWebsite.is_favorite && <Badge variant="accent">★ Favorite</Badge>}
              {detailWebsite.tags.map((t) => (
                <Badge key={t} variant="outline">
                  #{t}
                </Badge>
              ))}
            </div>

            <div className="pt-4 border-t border-[var(--color-rule-subtle)] flex items-center justify-between">
              <span className="text-[10px] text-[var(--color-muted)] font-mono">
                Added: {new Date(detailWebsite.created_at).toLocaleDateString()}
              </span>

              <div className="flex items-center gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    const site = detailWebsite;
                    setDetailWebsite(null);
                    startEdit(site);
                  }}
                >
                  <Edit3 className="w-3.5 h-3.5 mr-1" />
                  Edit
                </Button>
                <Button
                  variant="accent"
                  size="sm"
                  onClick={() => handleOpenUrl(detailWebsite.raw_url)}
                >
                  <ExternalLink className="w-3.5 h-3.5 mr-1" />
                  Open in Browser
                </Button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Add / Edit Website Modal */}
      {(addModalOpen || editWebsite) && (() => {
        const isEditing = editWebsite !== null;
        const closeFormModal = () => {
          setAddModalOpen(false);
          setEditWebsite(null);
        };
        return (
          <div
            className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
            onClick={closeFormModal}
          >
            <div
              className="w-full max-w-lg bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-6 space-y-4"
              onClick={(e) => e.stopPropagation()}
            >
              <div className="flex items-center justify-between border-b border-[var(--color-rule-subtle)] pb-3">
                <h2 className="text-sm font-bold text-[var(--color-ink)]">
                  {isEditing ? "Edit Website Bookmark" : "Add New Website Bookmark"}
                </h2>
                <button
                  onClick={closeFormModal}
                  className="text-[var(--color-muted)] hover:text-[var(--color-ink)] text-lg font-bold"
                >
                  ×
                </button>
              </div>

              {formError && (
                <div className="p-2.5 bg-[var(--color-danger-soft)] border border-[var(--color-danger)]/40 text-[var(--color-danger)] text-xs rounded-xl flex items-center gap-2">
                  <AlertCircle className="w-4 h-4 shrink-0" />
                  <span>{formError}</span>
                </div>
              )}

              <form
                onSubmit={isEditing ? handleUpdateWebsite : handleCreateWebsite}
                className="space-y-3.5 text-xs"
              >
                {!isEditing && (
                  <div>
                    <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                      URL <span className="text-[var(--color-accent)]">*</span>
                    </label>
                    <input
                      type="text"
                      value={formUrl}
                      onChange={(e) => {
                        setFormUrl(e.target.value);
                        if (!formTitle && e.target.value.includes("://")) {
                          try {
                            const host = new URL(e.target.value).hostname.replace("www.", "");
                            setFormTitle(host);
                          } catch {}
                        }
                      }}
                      placeholder="https://example.com"
                      required
                      className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)]"
                    />
                  </div>
                )}

                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    Title {!isEditing && <span className="text-[var(--color-accent)]">*</span>}
                  </label>
                  <input
                    type="text"
                    value={formTitle}
                    onChange={(e) => setFormTitle(e.target.value)}
                    placeholder={isEditing ? undefined : "Website Name / Article Title"}
                    required
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)]"
                  />
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <div className="flex items-center justify-between mb-1">
                      <label className="text-[11px] font-medium text-[var(--color-ink-2)]">Category</label>
                      {!isEditing && (
                        <button
                          type="button"
                          onClick={() => setNewCategoryModalOpen(true)}
                          className="text-[10px] text-[var(--color-accent)] hover:underline cursor-pointer"
                        >
                          + New
                        </button>
                      )}
                    </div>
                    <select
                      value={formCategory}
                      onChange={(e) => setFormCategory(e.target.value)}
                      className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)] cursor-pointer"
                    >
                      <option value="">No Category</option>
                      {categories.map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                      {isEditing ? "Tags" : "Tags (comma separated)"}
                    </label>
                    <input
                      type="text"
                      value={formTags}
                      onChange={(e) => setFormTags(e.target.value)}
                      placeholder={isEditing ? undefined : "rust, docs, tool"}
                      className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)]"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">Description</label>
                  <textarea
                    value={formDescription}
                    onChange={(e) => setFormDescription(e.target.value)}
                    rows={2}
                    placeholder={isEditing ? undefined : "Optional brief description or summary..."}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)] resize-none"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-medium text-[var(--color-ink-2)] mb-1">
                    {isEditing ? "Notes" : "Personal Notes"}
                  </label>
                  <textarea
                    value={formNotes}
                    onChange={(e) => setFormNotes(e.target.value)}
                    rows={2}
                    placeholder={isEditing ? undefined : "Personal thoughts, quotes, or why you saved this..."}
                    className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)] resize-none"
                  />
                </div>

                <div className="flex items-center gap-2 pt-1">
                  <input
                    type="checkbox"
                    id={isEditing ? "edit-fav" : "add-fav"}
                    checked={formFavorite}
                    onChange={(e) => setFormFavorite(e.target.checked)}
                    className="rounded border-[var(--color-rule-subtle)] accent-[var(--color-accent)] cursor-pointer"
                  />
                  <label htmlFor={isEditing ? "edit-fav" : "add-fav"} className="text-xs text-[var(--color-ink)] cursor-pointer">
                    Mark as Favorite
                  </label>
                </div>

                <div className="pt-3 border-t border-[var(--color-rule-subtle)] flex justify-end gap-2">
                  <Button variant="outline" size="sm" type="button" onClick={closeFormModal}>
                    Cancel
                  </Button>
                  <Button variant="accent" size="sm" type="submit" disabled={isSubmitting}>
                    {isSubmitting
                      ? isEditing ? "Updating..." : "Saving..."
                      : isEditing ? "Update Website" : "Save Website"}
                  </Button>
                </div>
              </form>
            </div>
          </div>
        );
      })()}

      {/* Delete Confirmation Alert */}
      <ConfirmDeleteModal
        open={deleteCandidate !== null}
        title="Confirm Permanent Deletion"
        confirmLabel="Delete Permanently"
        description={
          <>
            Are you sure you want to delete{" "}
            <strong className="text-[var(--color-ink)]">{deleteCandidate?.title}</strong>? This will
            remove the website from your local library and create a tombstone for synchronization.
          </>
        }
        onCancel={() => setDeleteCandidate(null)}
        onConfirm={handleDeleteWebsite}
      />

      {/* New Custom Category Modal */}
      {newCategoryModalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/45 backdrop-blur-md"
          onClick={() => setNewCategoryModalOpen(false)}
        >
          <div
            className="w-full max-w-xs bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-2xl spatial-modal p-5 space-y-3"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-2">
              <FolderPlus className="w-4 h-4 text-[var(--color-accent)]" />
              <h3 className="text-sm font-bold text-[var(--color-ink)]">New Custom Category</h3>
            </div>
            <form onSubmit={handleCreateCategory} className="space-y-3 text-xs">
              <input
                type="text"
                value={newCatName}
                onChange={(e) => setNewCatName(e.target.value)}
                placeholder="Category name (e.g., Cloud Arch)"
                required
                autoFocus
                className="w-full bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] focus:border-[var(--color-accent)] outline-none rounded-xl p-2.5 text-[var(--color-ink)]"
              />
              <div className="flex justify-end gap-2 pt-1">
                <Button variant="outline" size="sm" type="button" onClick={() => setNewCategoryModalOpen(false)}>
                  Cancel
                </Button>
                <Button variant="accent" size="sm" type="submit">
                  Create
                </Button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
