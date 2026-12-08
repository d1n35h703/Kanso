import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { BookOpen, Plus, Star, Sparkles, Edit3, Trash2, Layers, Search, Bookmark } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { ProgressBar } from "../components/media/ProgressBar";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";
import { ConfirmDeleteModal } from "../components/ui/ConfirmDeleteModal";

export interface Book {
  id: string;
  title: string;
  subtitle: string | null;
  authors: string;
  publisher: string | null;
  publication_year: number | null;
  isbn10: string | null;
  isbn13: string | null;
  remote_artwork_url: string | null;
  local_artwork_path: string | null;
  artwork_provider: string;
  page_count: number | null;
  current_page: number;
  status: string;
  rating: number | null;
  is_favorite: boolean;
  started_at: string | null;
  finished_at: string | null;
  notes: string | null;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface BookMetadataItem {
  title: string;
  subtitle: string | null;
  authors: string;
  publisher: string | null;
  publication_year: number | null;
  isbn10: string | null;
  isbn13: string | null;
  remote_artwork_url: string | null;
  page_count: number | null;
}

export const BOOK_STATUSES = ["Want to Read", "Reading", "Read", "On Hold", "Dropped"];

export const BooksPage: React.FC<{ isTauriEnv?: boolean }> = () => {
  const [books, setBooks] = useState<Book[]>([]);
  const [selectedStatus, setSelectedStatus] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [isLoading, setIsLoading] = useState(true);
  const [, startTransition] = useTransition();

  // Modals
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [editBook, setEditBook] = useState<Book | null>(null);
  const [deleteCandidate, setDeleteCandidate] = useState<Book | null>(null);
  const [collectionCandidate, setCollectionCandidate] = useState<Book | null>(null);
  const [pageUpdateCandidate, setPageUpdateCandidate] = useState<Book | null>(null);
  const [targetPageInput, setTargetPageInput] = useState<number>(0);

  // Metadata Search Modal (Open Library)
  const [metaSearchOpen, setMetaSearchOpen] = useState(false);
  const [metaSearchQuery, setMetaSearchQuery] = useState("");
  const [metaResults, setMetaResults] = useState<BookMetadataItem[]>([]);
  const [isSearchingMeta, setIsSearchingMeta] = useState(false);

  // Form State
  const [formTitle, setFormTitle] = useState("");
  const [formSubtitle, setFormSubtitle] = useState("");
  const [formAuthors, setFormAuthors] = useState("");
  const [formPublisher, setFormPublisher] = useState("");
  const [formYear, setFormYear] = useState<number | "">("");
  const [formIsbn10, setFormIsbn10] = useState("");
  const [formIsbn13, setFormIsbn13] = useState("");
  const [formArtwork, setFormArtwork] = useState("");
  const [formPageCount, setFormPageCount] = useState<number | "">("");
  const [formCurrentPage, setFormCurrentPage] = useState<number>(0);
  const [formStatus, setFormStatus] = useState("Want to Read");
  const [formRating, setFormRating] = useState<number | null>(null);
  const [formFavorite, setFormFavorite] = useState(false);
  const [formStartedAt, setFormStartedAt] = useState("");
  const [formFinishedAt, setFormFinishedAt] = useState("");
  const [formTags, setFormTags] = useState("");
  const [formNotes, setFormNotes] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const debouncedSearch = useDebouncedValue(searchQuery, 150);

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    invoke<Book[]>("list_books_cmd", {
      filter: {
        query: debouncedSearch.trim() || null,
        status: selectedStatus === "all" ? null : selectedStatus,
        is_favorite: favoritesOnly ? true : null,
      },
    })
      .then((res) => {
        if (!active) return;
        startTransition(() => {
          setBooks(res);
        });
      })
      .catch((err) => console.error("Failed to load books:", err))
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, [selectedStatus, favoritesOnly, debouncedSearch]);

  const loadData = async () => {
    try {
      setIsLoading(true);
      const res = await invoke<Book[]>("list_books_cmd", {
        filter: {
          query: debouncedSearch.trim() || null,
          status: selectedStatus === "all" ? null : selectedStatus,
          is_favorite: favoritesOnly ? true : null,
        },
      });
      startTransition(() => {
        setBooks(res);
      });
    } catch (err) {
      console.error("Failed to load books:", err);
    } finally {
      setIsLoading(false);
    }
  };

  const openAddModal = () => {
    setEditBook(null);
    setFormTitle("");
    setFormSubtitle("");
    setFormAuthors("");
    setFormPublisher("");
    setFormYear("");
    setFormIsbn10("");
    setFormIsbn13("");
    setFormArtwork("");
    setFormPageCount("");
    setFormCurrentPage(0);
    setFormStatus("Want to Read");
    setFormRating(null);
    setFormFavorite(false);
    setFormStartedAt("");
    setFormFinishedAt("");
    setFormTags("");
    setFormNotes("");
    setFormError(null);
    setAddModalOpen(true);
  };

  const openEditModal = (book: Book) => {
    setEditBook(book);
    setFormTitle(book.title);
    setFormSubtitle(book.subtitle || "");
    setFormAuthors(book.authors);
    setFormPublisher(book.publisher || "");
    setFormYear(book.publication_year || "");
    setFormIsbn10(book.isbn10 || "");
    setFormIsbn13(book.isbn13 || "");
    setFormArtwork(book.remote_artwork_url || "");
    setFormPageCount(book.page_count || "");
    setFormCurrentPage(book.current_page);
    setFormStatus(book.status);
    setFormRating(book.rating);
    setFormFavorite(book.is_favorite);
    setFormStartedAt(book.started_at ? book.started_at.substring(0, 10) : "");
    setFormFinishedAt(book.finished_at ? book.finished_at.substring(0, 10) : "");
    setFormTags(book.tags.join(", "));
    setFormNotes(book.notes || "");
    setFormError(null);
    setAddModalOpen(true);
  };

  const handleSaveBook = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!formTitle.trim()) {
      setFormError("Title is required");
      return;
    }
    if (!formAuthors.trim()) {
      setFormError("Authors field is required");
      return;
    }

    const pageCountNum = formPageCount === "" ? null : Number(formPageCount);
    if (pageCountNum !== null && formCurrentPage > pageCountNum) {
      setFormError(`Current page (${formCurrentPage}) cannot exceed page count (${pageCountNum})`);
      return;
    }

    try {
      setIsSubmitting(true);
      setFormError(null);

      const parsedTags = formTags
        .split(",")
        .map((t) => t.trim())
        .filter((t) => t.length > 0);

      if (editBook) {
        await invoke("update_book_cmd", {
          input: {
            id: editBook.id,
            title: formTitle.trim(),
            subtitle: formSubtitle.trim() || null,
            authors: formAuthors.trim(),
            publisher: formPublisher.trim() || null,
            publication_year: formYear === "" ? null : Number(formYear),
            isbn10: formIsbn10.trim() || null,
            isbn13: formIsbn13.trim() || null,
            remote_artwork_url: formArtwork.trim() || null,
            page_count: pageCountNum,
            current_page: Number(formCurrentPage),
            status: formStatus,
            rating: formRating,
            is_favorite: formFavorite,
            started_at: formStartedAt || null,
            finished_at: formFinishedAt || null,
            notes: formNotes.trim() || null,
            tags: parsedTags,
          },
        });
      } else {
        await invoke("create_book_cmd", {
          input: {
            title: formTitle.trim(),
            subtitle: formSubtitle.trim() || null,
            authors: formAuthors.trim(),
            publisher: formPublisher.trim() || null,
            publication_year: formYear === "" ? null : Number(formYear),
            isbn10: formIsbn10.trim() || null,
            isbn13: formIsbn13.trim() || null,
            remote_artwork_url: formArtwork.trim() || null,
            page_count: pageCountNum,
            current_page: Number(formCurrentPage),
            status: formStatus,
            rating: formRating,
            is_favorite: formFavorite,
            started_at: formStartedAt || null,
            finished_at: formFinishedAt || null,
            notes: formNotes.trim() || null,
            tags: parsedTags,
          },
        });
      }

      setAddModalOpen(false);
      await loadData();
    } catch (err: any) {
      setFormError(err.toString());
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleToggleFavorite = async (book: Book, e?: React.MouseEvent) => {
    e?.stopPropagation();
    try {
      await invoke("update_book_cmd", {
        input: {
          id: book.id,
          is_favorite: !book.is_favorite,
        },
      });
      await loadData();
    } catch (err) {
      console.error("Failed to toggle favorite:", err);
    }
  };

  const handleDelete = async () => {
    if (!deleteCandidate) return;
    try {
      await invoke("delete_book_cmd", { id: deleteCandidate.id });
      setDeleteCandidate(null);
      await loadData();
    } catch (err) {
      console.error("Failed to delete book:", err);
    }
  };

  const handleUpdateCurrentPage = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!pageUpdateCandidate) return;

    const newPage = Number(targetPageInput);
    if (pageUpdateCandidate.page_count && newPage > pageUpdateCandidate.page_count) {
      alert(`Current page cannot exceed total pages (${pageUpdateCandidate.page_count})`);
      return;
    }

    try {
      let nextStatus = pageUpdateCandidate.status;
      if (pageUpdateCandidate.page_count && newPage >= pageUpdateCandidate.page_count) {
        nextStatus = "Read";
      } else if (newPage > 0 && nextStatus === "Want to Read") {
        nextStatus = "Reading";
      }

      await invoke("update_book_cmd", {
        input: {
          id: pageUpdateCandidate.id,
          current_page: newPage,
          status: nextStatus,
        },
      });
      setPageUpdateCandidate(null);
      await loadData();
    } catch (err: any) {
      alert(`Failed to update page progress: ${err}`);
    }
  };

  const handleSearchMeta = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!metaSearchQuery.trim()) return;

    try {
      setIsSearchingMeta(true);
      const results = await invoke<BookMetadataItem[]>("search_book_metadata_cmd", {
        query: metaSearchQuery.trim(),
      });
      setMetaResults(results);
    } catch (err) {
      console.error("Open Library metadata search failed:", err);
    } finally {
      setIsSearchingMeta(false);
    }
  };

  const handleSelectMetadata = (item: BookMetadataItem) => {
    setEditBook(null);
    setFormTitle(item.title);
    setFormSubtitle(item.subtitle || "");
    setFormAuthors(item.authors);
    setFormPublisher(item.publisher || "");
    setFormYear(item.publication_year || "");
    setFormIsbn10(item.isbn10 || "");
    setFormIsbn13(item.isbn13 || "");
    setFormArtwork(item.remote_artwork_url || "");
    setFormPageCount(item.page_count || "");
    setFormCurrentPage(0);
    setFormStatus("Want to Read");
    setFormRating(null);
    setFormFavorite(false);
    setFormStartedAt("");
    setFormFinishedAt("");
    setFormTags("");
    setFormNotes("");
    setFormError(null);
    setMetaSearchOpen(false);
    setAddModalOpen(true);
  };

  return (
    <div className="flex flex-col h-full overflow-y-auto bg-[var(--color-paper)] text-[var(--color-ink)] p-6 space-y-6">
      {/* Page Title & Stats */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-[var(--color-rule-subtle)]">
        <div>
          <h1 className="text-2xl font-bold flex items-center gap-2">
            <BookOpen className="w-7 h-7 text-[var(--color-ok)]" />
            Books
          </h1>
          <p className="text-sm text-[var(--color-muted)] mt-1">
            Track books you are reading or want to read.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => setMetaSearchOpen(true)}
            className="gap-1.5 border-emerald-500/30 text-[var(--color-ok)] hover:bg-[var(--color-ok-soft)]"
          >
            <Sparkles className="w-4 h-4 text-[var(--color-ok)]" />
            Find Book Online
          </Button>
          <Badge variant="outline" className="text-xs bg-[var(--color-surface)] px-3 py-1">
            {books.length} Books
          </Badge>
        </div>
      </div>

      {/* Media Toolbar */}
      <MediaToolbar
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        statusList={BOOK_STATUSES}
        selectedStatus={selectedStatus}
        onStatusChange={setSelectedStatus}
        favoritesOnly={favoritesOnly}
        onToggleFavorites={() => setFavoritesOnly(!favoritesOnly)}
        onAddNew={openAddModal}
        addNewLabel="Add Book"
      />

      {/* Books Grid */}
      {isLoading ? (
        <div className="flex items-center justify-center py-20 text-[var(--color-muted)]">
          Loading books...
        </div>
      ) : books.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-20 border border-dashed border-[var(--color-rule-subtle)] rounded-none bg-[var(--color-paper)] text-center p-6">
          <BookOpen className="w-12 h-12 text-slate-600 mb-3" />
          <h3 className="text-lg font-medium text-[var(--color-ink-2)]">No books found</h3>
          <p className="text-sm text-[var(--color-muted)] max-w-sm mt-1">
            {searchQuery || selectedStatus !== "all" || favoritesOnly
              ? "Try adjusting your search filters or status selection."
              : "Start by adding books you are reading or want to read."}
          </p>
          <div className="flex gap-2 mt-4">
            <Button onClick={() => setMetaSearchOpen(true)} variant="outline" size="sm" className="gap-1.5">
              <Sparkles className="w-4 h-4 text-[var(--color-ok)]" /> Search Open Library
            </Button>
            <Button onClick={openAddModal} size="sm" className="gap-1.5">
              <Plus className="w-4 h-4" /> Add Manually
            </Button>
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-5">
          {books.map((book) => (
            <Card
              key={book.id}
              className="group overflow-hidden bg-[var(--color-surface)] border-[var(--color-rule-subtle)] hover:border-emerald-500/50 transition-colors flex flex-col justify-between"
            >
              <div>
                {/* Book Cover (1:1.5 standard ratio) */}
                <div className="aspect-[2/3] w-full relative bg-[var(--color-paper-2)] overflow-hidden">
                  {book.remote_artwork_url ? (
                    <img
                      src={book.remote_artwork_url}
                      alt={book.title}
                      className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    />
                  ) : (
                    <div className="w-full h-full flex flex-col items-center justify-center text-slate-700 bg-[var(--color-paper)] p-4 text-center">
                      <BookOpen className="w-12 h-12 mb-2 text-slate-600" />
                      <span className="text-xs font-semibold text-[var(--color-muted)] line-clamp-2">{book.title}</span>
                      <span className="text-[10px] text-[var(--color-muted)] mt-1 line-clamp-1">{book.authors}</span>
                    </div>
                  )}

                  {/* Status Overlay Badge */}
                  <div className="absolute top-2 left-2 flex flex-col gap-1">
                    <Badge
                      variant="outline"
                      className={`text-xs px-2 py-0.5 backdrop-blur-md shadow-md ${
                        book.status === "Read"
                          ? "bg-[var(--color-ok-soft)] text-[var(--color-ok)] border-emerald-600/60"
                          : book.status === "Reading"
                          ? "bg-sky-950/80 text-sky-300 border-sky-600/60"
                          : book.status === "On Hold"
                          ? "bg-amber-950/80 text-[var(--color-warn)] border-amber-600/60"
                          : book.status === "Dropped"
                          ? "bg-[var(--color-danger-soft)] text-[var(--color-danger)] border-rose-600/60"
                          : "bg-[var(--color-paper)] text-[var(--color-ink-2)] border-[var(--color-rule-subtle)]"
                      }`}
                    >
                      {book.status}
                    </Badge>
                  </div>

                  {/* Favorite Toggle Overlay */}
                  <button
                    onClick={(e) => handleToggleFavorite(book, e)}
                    className={`absolute top-2 right-2 p-1.5 rounded-full backdrop-blur-md transition-colors ${
                      book.is_favorite
                        ? "bg-[var(--color-danger-soft)] text-[var(--color-danger)] hover:bg-rose-900"
                        : "bg-[var(--color-paper)] text-[var(--color-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-surface)]"
                    }`}
                    title={book.is_favorite ? "Favorited" : "Favorite"}
                  >
                    <Star className={`w-4 h-4 ${book.is_favorite ? "fill-rose-400 text-[var(--color-danger)]" : ""}`} />
                  </button>

                  {/* Rating Stars Overlay at Bottom */}
                  {book.rating && (
                    <div className="absolute bottom-2 left-2 bg-[var(--color-paper-2)] px-2 py-0.5 rounded backdrop-blur-md flex items-center gap-1 text-xs text-[var(--color-accent)]">
                      <Star className="w-3.5 h-3.5 fill-amber-400 text-[var(--color-accent)]" />
                      <span className="font-semibold">{book.rating}</span>
                      <span className="text-[10px] text-[var(--color-muted)]">/10</span>
                    </div>
                  )}
                </div>

                {/* Content */}
                <div className="p-4 space-y-2.5">
                  <div>
                    <h3 className="font-semibold text-[var(--color-ink)] text-sm leading-snug line-clamp-1 group-hover:text-[var(--color-ok)] transition-colors">
                      {book.title}
                    </h3>
                    {book.subtitle && (
                      <p className="text-xs text-[var(--color-muted)] line-clamp-1 italic mt-0.5">
                        {book.subtitle}
                      </p>
                    )}
                    <p className="text-xs text-[var(--color-ink-2)] font-medium mt-1 line-clamp-1">
                      by {book.authors}
                    </p>
                    <div className="flex items-center gap-2 text-[11px] text-[var(--color-muted)] mt-0.5">
                      {book.publisher && <span>{book.publisher}</span>}
                      {book.publication_year && <span>• {book.publication_year}</span>}
                    </div>
                  </div>

                  {/* Reading Progress */}
                  <div className="space-y-1 pt-1">
                    <ProgressBar
                      current={book.current_page}
                      total={book.page_count || undefined}
                      unit="pages"
                    />
                    <div className="flex justify-between items-center text-[11px] text-[var(--color-muted)]">
                      <span>
                        Page {book.current_page} {book.page_count ? `/ ${book.page_count}` : ""}
                      </span>
                      <button
                        onClick={() => {
                          setPageUpdateCandidate(book);
                          setTargetPageInput(book.current_page);
                        }}
                        className="text-[var(--color-ok)] hover:text-[var(--color-ok)] hover:underline flex items-center gap-1 font-medium"
                      >
                        <Bookmark className="w-3 h-3" /> Update
                      </button>
                    </div>
                  </div>

                  {/* Tags */}
                  {book.tags.length > 0 && (
                    <div className="flex flex-wrap gap-1 pt-1">
                      {book.tags.slice(0, 3).map((tag) => (
                        <span key={tag} className="text-[10px] bg-[var(--color-surface)] text-[var(--color-muted)] px-1.5 py-0.5 rounded">
                          #{tag}
                        </span>
                      ))}
                      {book.tags.length > 3 && (
                        <span className="text-[10px] text-[var(--color-muted)]">+{book.tags.length - 3}</span>
                      )}
                    </div>
                  )}
                </div>
              </div>

              {/* Card Footer Actions */}
              <div className="p-3 pt-0 border-t border-[var(--color-rule-subtle)] flex items-center justify-between text-xs text-[var(--color-muted)] mt-2">
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => setCollectionCandidate(book)}
                    className="p-1 hover:text-[var(--color-ok)] hover:bg-[var(--color-paper-2)] rounded"
                    title="Add to Collection"
                  >
                    <Layers className="w-4 h-4" />
                  </button>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => openEditModal(book)}
                    className="p-1 hover:text-[var(--color-ink)] hover:bg-[var(--color-paper-2)] rounded"
                    title="Edit Book"
                  >
                    <Edit3 className="w-4 h-4" />
                  </button>
                  <button
                    onClick={() => setDeleteCandidate(book)}
                    className="p-1 hover:text-[var(--color-danger)] hover:bg-[var(--color-paper-2)] rounded"
                    title="Delete Book"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>
            </Card>
          ))}
        </div>
      )}

      {/* Quick Page Update Modal */}
      {pageUpdateCandidate && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <form
            onSubmit={handleUpdateCurrentPage}
            className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-none w-full max-w-sm p-6 space-y-4 shadow-[6px_6px_0_var(--color-ink)]"
          >
            <h3 className="text-base font-bold text-[var(--color-ink)] flex items-center gap-2">
              <Bookmark className="w-5 h-5 text-[var(--color-ok)]" />
              Update Reading Page
            </h3>
            <p className="text-xs text-[var(--color-muted)] line-clamp-1 font-medium">
              {pageUpdateCandidate.title}
            </p>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">
                Current Page (out of {pageUpdateCandidate.page_count ?? "unknown"})
              </label>
              <input
                type="number"
                min={0}
                max={pageUpdateCandidate.page_count || undefined}
                value={targetPageInput}
                onChange={(e) => setTargetPageInput(Number(e.target.value))}
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1 font-mono"
                autoFocus
              />
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setPageUpdateCandidate(null)}
              >
                Cancel
              </Button>
              <Button type="submit" size="sm">
                Save Progress
              </Button>
            </div>
          </form>
        </div>
      )}

      {/* Open Library Search Modal */}
      {metaSearchOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-none w-full max-w-2xl overflow-hidden shadow-[6px_6px_0_var(--color-ink)] flex flex-col max-h-[85vh]">
            <div className="p-5 border-b border-[var(--color-rule-subtle)] flex items-center justify-between">
              <div>
                <h3 className="text-lg font-bold text-[var(--color-ink)] flex items-center gap-2">
                  <Sparkles className="w-5 h-5 text-[var(--color-ok)]" />
                  Search Open Library
                </h3>
                <p className="text-xs text-[var(--color-muted)] mt-0.5">
                  Search book titles, authors, or ISBN via Open Library's free community catalog.
                </p>
              </div>
              <Button
                variant="outline"
                size="sm"
                onClick={() => setMetaSearchOpen(false)}
              >
                Close
              </Button>
            </div>

            <form onSubmit={handleSearchMeta} className="p-4 border-b border-[var(--color-rule-subtle)] flex gap-2">
              <input
                type="text"
                placeholder="e.g. Dune Frank Herbert or 9780441172719..."
                value={metaSearchQuery}
                onChange={(e) => setMetaSearchQuery(e.target.value)}
                className="flex-1 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] placeholder-slate-500"
                autoFocus
              />
              <Button type="submit" disabled={isSearchingMeta || !metaSearchQuery.trim()} className="gap-1.5">
                <Search className="w-4 h-4" />
                {isSearchingMeta ? "Searching..." : "Search"}
              </Button>
            </form>

            <div className="p-4 overflow-y-auto space-y-3 flex-1">
              {isSearchingMeta ? (
                <div className="py-12 text-center text-sm text-[var(--color-muted)]">
                  Querying Open Library metadata...
                </div>
              ) : metaResults.length === 0 ? (
                <div className="py-12 text-center text-sm text-[var(--color-muted)]">
                  {metaSearchQuery
                    ? "No books found matching this query."
                    : "Enter a book title or author name to search."}
                </div>
              ) : (
                metaResults.map((item, idx) => (
                  <div
                    key={idx}
                    className="p-3 bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded-[2px] flex items-center justify-between gap-4 hover:border-emerald-500/40 transition-colors"
                  >
                    <div className="flex items-center gap-3 overflow-hidden">
                      {item.remote_artwork_url ? (
                        <img
                          src={item.remote_artwork_url}
                          alt={item.title}
                          className="w-12 h-16 object-cover rounded bg-[var(--color-paper-2)] shrink-0"
                        />
                      ) : (
                        <div className="w-12 h-16 bg-[var(--color-paper)] rounded flex items-center justify-center shrink-0">
                          <BookOpen className="w-5 h-5 text-slate-600" />
                        </div>
                      )}
                      <div className="overflow-hidden">
                        <h4 className="font-semibold text-sm text-[var(--color-ink)] truncate">{item.title}</h4>
                        {item.subtitle && (
                          <p className="text-xs text-[var(--color-muted)] truncate italic">{item.subtitle}</p>
                        )}
                        <p className="text-xs text-[var(--color-ink-2)] truncate">by {item.authors}</p>
                        <div className="flex items-center gap-2 text-[11px] text-[var(--color-muted)] mt-1">
                          {item.publisher && <span>{item.publisher}</span>}
                          {item.publication_year && <span>• {item.publication_year}</span>}
                          {item.page_count && <span>• {item.page_count} pages</span>}
                        </div>
                      </div>
                    </div>
                    <Button
                      size="sm"
                      onClick={() => handleSelectMetadata(item)}
                      className="shrink-0 gap-1"
                    >
                      <Plus className="w-4 h-4" /> Import
                    </Button>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      {/* Add / Edit Book Modal */}
      {addModalOpen && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4 overflow-y-auto">
          <form
            onSubmit={handleSaveBook}
            className="bg-[var(--color-paper)] border border-[var(--color-rule-subtle)] rounded-none w-full max-w-lg p-6 space-y-4 shadow-[6px_6px_0_var(--color-ink)] my-8"
          >
            <h3 className="text-lg font-bold text-[var(--color-ink)]">
              {editBook ? "Edit Book" : "Add New Book"}
            </h3>

            {formError && (
              <div className="bg-[var(--color-danger-soft)] border border-rose-700/60 text-[var(--color-danger)] text-xs p-3 rounded">
                {formError}
              </div>
            )}

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Title *</label>
              <input
                type="text"
                required
                value={formTitle}
                onChange={(e) => setFormTitle(e.target.value)}
                placeholder="e.g. Clean Code"
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Subtitle</label>
                <input
                  type="text"
                  value={formSubtitle}
                  onChange={(e) => setFormSubtitle(e.target.value)}
                  placeholder="e.g. A Handbook of Agile Craftsmanship"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Authors *</label>
                <input
                  type="text"
                  required
                  value={formAuthors}
                  onChange={(e) => setFormAuthors(e.target.value)}
                  placeholder="e.g. Robert C. Martin"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Publisher</label>
                <input
                  type="text"
                  value={formPublisher}
                  onChange={(e) => setFormPublisher(e.target.value)}
                  placeholder="e.g. Prentice Hall"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Publication Year</label>
                <input
                  type="number"
                  value={formYear}
                  onChange={(e) => setFormYear(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 2008"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">ISBN-10</label>
                <input
                  type="text"
                  value={formIsbn10}
                  onChange={(e) => setFormIsbn10(e.target.value)}
                  placeholder="0132350882"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">ISBN-13</label>
                <input
                  type="text"
                  value={formIsbn13}
                  onChange={(e) => setFormIsbn13(e.target.value)}
                  placeholder="9780132350884"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Total Pages</label>
                <input
                  type="number"
                  min={1}
                  value={formPageCount}
                  onChange={(e) => setFormPageCount(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 464"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Current Page</label>
                <input
                  type="number"
                  min={0}
                  value={formCurrentPage}
                  onChange={(e) => setFormCurrentPage(Number(e.target.value))}
                  placeholder="e.g. 120"
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Status</label>
                <select
                  value={formStatus}
                  onChange={(e) => setFormStatus(e.target.value)}
                  className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
                >
                  {BOOK_STATUSES.map((st) => (
                    <option key={st} value={st}>
                      {st}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="text-xs font-semibold text-[var(--color-muted)]">Rating (1-10)</label>
                <div className="mt-2">
                  <RatingStars value={formRating} onChange={setFormRating} />
                </div>
              </div>
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Cover Artwork URL</label>
              <input
                type="url"
                value={formArtwork}
                onChange={(e) => setFormArtwork(e.target.value)}
                placeholder="https://covers.openlibrary.org/b/id/..."
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Tags (Comma separated)</label>
              <input
                type="text"
                value={formTags}
                onChange={(e) => setFormTags(e.target.value)}
                placeholder="programming, architecture, clean-code"
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-[var(--color-muted)]">Personal Notes</label>
              <textarea
                rows={2}
                value={formNotes}
                onChange={(e) => setFormNotes(e.target.value)}
                placeholder="Key takeaways, quotes, bookmarks..."
                className="w-full bg-[var(--color-surface)] border border-[var(--color-rule-subtle)] rounded px-3 py-2 text-sm text-[var(--color-ink)] mt-1"
              />
            </div>

            <div className="flex items-center gap-2 pt-1">
              <input
                type="checkbox"
                id="book-fav"
                checked={formFavorite}
                onChange={(e) => setFormFavorite(e.target.checked)}
                className="rounded border-[var(--color-rule-subtle)] text-emerald-500 focus:ring-0"
              />
              <label htmlFor="book-fav" className="text-sm text-[var(--color-ink-2)]">
                Mark as Favorite
              </label>
            </div>

            <div className="flex justify-end gap-2 pt-3 border-t border-[var(--color-rule-subtle)]">
              <Button
                type="button"
                variant="outline"
                onClick={() => setAddModalOpen(false)}
                disabled={isSubmitting}
              >
                Cancel
              </Button>
              <Button type="submit" disabled={isSubmitting}>
                {isSubmitting ? "Saving..." : editBook ? "Update Book" : "Create Book"}
              </Button>
            </div>
          </form>
        </div>
      )}

      {/* Delete Confirmation Modal */}
      <ConfirmDeleteModal
        open={deleteCandidate !== null}
        title="Delete Book?"
        confirmLabel="Delete"
        description={
          <>
            Are you sure you want to delete{" "}
            <span className="font-semibold text-[var(--color-ink)]">{deleteCandidate?.title}</span>?
            This will also remove all collection references.
          </>
        }
        onCancel={() => setDeleteCandidate(null)}
        onConfirm={handleDelete}
      />

      {/* Cross-Media Collection Modal */}
      {collectionCandidate && (
        <CollectionModal
          isOpen={true}
          onClose={() => setCollectionCandidate(null)}
          entityType="book"
          entityId={collectionCandidate.id}
          entityTitle={collectionCandidate.title}
        />
      )}
    </div>
  );
};
