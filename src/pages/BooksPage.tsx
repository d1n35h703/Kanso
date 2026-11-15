import React, { useState, useEffect, useTransition } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BookOpen, Plus, Star, Sparkles, Edit3, Trash2, Layers, Search, Bookmark } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Card } from "../components/ui/Card";
import { Badge } from "../components/ui/Badge";
import { RatingStars } from "../components/media/RatingStars";
import { ProgressBar } from "../components/media/ProgressBar";
import { MediaToolbar } from "../components/media/MediaToolbar";
import { CollectionModal } from "../components/media/CollectionModal";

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

  useEffect(() => {
    loadData();
  }, [selectedStatus, favoritesOnly, searchQuery]);

  const loadData = async () => {
    try {
      setIsLoading(true);
      const res = await invoke<Book[]>("list_books_cmd", {
        filter: {
          search: searchQuery.trim() || null,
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
    <div className="flex flex-col h-full overflow-y-auto bg-slate-900 text-slate-100 p-6 space-y-6">
      {/* Page Title & Stats */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-slate-800">
        <div>
          <h1 className="text-2xl font-bold flex items-center gap-2">
            <BookOpen className="w-7 h-7 text-emerald-400" />
            Books Library
          </h1>
          <p className="text-sm text-slate-400 mt-1">
            Track reading progress, library catalog, authors, and page milestones.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => setMetaSearchOpen(true)}
            className="gap-1.5 border-emerald-500/30 text-emerald-300 hover:bg-emerald-950/40"
          >
            <Sparkles className="w-4 h-4 text-emerald-400" />
            Search Open Library
          </Button>
          <Badge variant="outline" className="text-xs bg-slate-800/80 px-3 py-1">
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
        <div className="flex items-center justify-center py-20 text-slate-500">
          Loading books...
        </div>
      ) : books.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-20 border border-dashed border-slate-800 rounded-xl bg-slate-900/40 text-center p-6">
          <BookOpen className="w-12 h-12 text-slate-600 mb-3" />
          <h3 className="text-lg font-medium text-slate-300">No books found</h3>
          <p className="text-sm text-slate-500 max-w-sm mt-1">
            {searchQuery || selectedStatus !== "all" || favoritesOnly
              ? "Try adjusting your search filters or status selection."
              : "Start by adding books you are reading or want to read."}
          </p>
          <div className="flex gap-2 mt-4">
            <Button onClick={() => setMetaSearchOpen(true)} variant="outline" size="sm" className="gap-1.5">
              <Sparkles className="w-4 h-4 text-emerald-400" /> Search Open Library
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
              className="group overflow-hidden bg-slate-800/70 border-slate-700/60 hover:border-emerald-500/50 transition-all flex flex-col justify-between"
            >
              <div>
                {/* Book Cover (1:1.5 standard ratio) */}
                <div className="aspect-[2/3] w-full relative bg-slate-950 overflow-hidden">
                  {book.remote_artwork_url ? (
                    <img
                      src={book.remote_artwork_url}
                      alt={book.title}
                      className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    />
                  ) : (
                    <div className="w-full h-full flex flex-col items-center justify-center text-slate-700 bg-slate-900/90 p-4 text-center">
                      <BookOpen className="w-12 h-12 mb-2 text-slate-600" />
                      <span className="text-xs font-semibold text-slate-400 line-clamp-2">{book.title}</span>
                      <span className="text-[10px] text-slate-500 mt-1 line-clamp-1">{book.authors}</span>
                    </div>
                  )}

                  {/* Status Overlay Badge */}
                  <div className="absolute top-2 left-2 flex flex-col gap-1">
                    <Badge
                      variant="outline"
                      className={`text-xs px-2 py-0.5 backdrop-blur-md shadow-md ${
                        book.status === "Read"
                          ? "bg-emerald-950/80 text-emerald-300 border-emerald-600/60"
                          : book.status === "Reading"
                          ? "bg-sky-950/80 text-sky-300 border-sky-600/60"
                          : book.status === "On Hold"
                          ? "bg-amber-950/80 text-amber-300 border-amber-600/60"
                          : book.status === "Dropped"
                          ? "bg-rose-950/80 text-rose-300 border-rose-600/60"
                          : "bg-slate-900/80 text-slate-300 border-slate-700/60"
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
                        ? "bg-rose-950/80 text-rose-400 hover:bg-rose-900"
                        : "bg-slate-900/60 text-slate-400 hover:text-white hover:bg-slate-800"
                    }`}
                    title={book.is_favorite ? "Favorited" : "Favorite"}
                  >
                    <Star className={`w-4 h-4 ${book.is_favorite ? "fill-rose-400 text-rose-400" : ""}`} />
                  </button>

                  {/* Rating Stars Overlay at Bottom */}
                  {book.rating && (
                    <div className="absolute bottom-2 left-2 bg-slate-950/80 px-2 py-0.5 rounded backdrop-blur-md flex items-center gap-1 text-xs text-amber-400">
                      <Star className="w-3.5 h-3.5 fill-amber-400 text-amber-400" />
                      <span className="font-semibold">{book.rating}</span>
                      <span className="text-[10px] text-slate-400">/10</span>
                    </div>
                  )}
                </div>

                {/* Content */}
                <div className="p-4 space-y-2.5">
                  <div>
                    <h3 className="font-semibold text-slate-100 text-sm leading-snug line-clamp-1 group-hover:text-emerald-300 transition-colors">
                      {book.title}
                    </h3>
                    {book.subtitle && (
                      <p className="text-xs text-slate-400 line-clamp-1 italic mt-0.5">
                        {book.subtitle}
                      </p>
                    )}
                    <p className="text-xs text-slate-300 font-medium mt-1 line-clamp-1">
                      by {book.authors}
                    </p>
                    <div className="flex items-center gap-2 text-[11px] text-slate-500 mt-0.5">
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
                    <div className="flex justify-between items-center text-[11px] text-slate-400">
                      <span>
                        Page {book.current_page} {book.page_count ? `/ ${book.page_count}` : ""}
                      </span>
                      <button
                        onClick={() => {
                          setPageUpdateCandidate(book);
                          setTargetPageInput(book.current_page);
                        }}
                        className="text-emerald-400 hover:text-emerald-300 hover:underline flex items-center gap-1 font-medium"
                      >
                        <Bookmark className="w-3 h-3" /> Update
                      </button>
                    </div>
                  </div>

                  {/* Tags */}
                  {book.tags.length > 0 && (
                    <div className="flex flex-wrap gap-1 pt-1">
                      {book.tags.slice(0, 3).map((tag) => (
                        <span key={tag} className="text-[10px] bg-slate-800 text-slate-400 px-1.5 py-0.5 rounded">
                          #{tag}
                        </span>
                      ))}
                      {book.tags.length > 3 && (
                        <span className="text-[10px] text-slate-500">+{book.tags.length - 3}</span>
                      )}
                    </div>
                  )}
                </div>
              </div>

              {/* Card Footer Actions */}
              <div className="p-3 pt-0 border-t border-slate-800/80 flex items-center justify-between text-xs text-slate-400 mt-2">
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => setCollectionCandidate(book)}
                    className="p-1 hover:text-emerald-300 hover:bg-slate-700/60 rounded"
                    title="Add to Collection"
                  >
                    <Layers className="w-4 h-4" />
                  </button>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    onClick={() => openEditModal(book)}
                    className="p-1 hover:text-slate-200 hover:bg-slate-700/60 rounded"
                    title="Edit Book"
                  >
                    <Edit3 className="w-4 h-4" />
                  </button>
                  <button
                    onClick={() => setDeleteCandidate(book)}
                    className="p-1 hover:text-rose-400 hover:bg-slate-700/60 rounded"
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
            className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-sm p-6 space-y-4 shadow-2xl"
          >
            <h3 className="text-base font-bold text-slate-100 flex items-center gap-2">
              <Bookmark className="w-5 h-5 text-emerald-400" />
              Update Reading Page
            </h3>
            <p className="text-xs text-slate-400 line-clamp-1 font-medium">
              {pageUpdateCandidate.title}
            </p>

            <div>
              <label className="text-xs font-semibold text-slate-400">
                Current Page (out of {pageUpdateCandidate.page_count ?? "unknown"})
              </label>
              <input
                type="number"
                min={0}
                max={pageUpdateCandidate.page_count || undefined}
                value={targetPageInput}
                onChange={(e) => setTargetPageInput(Number(e.target.value))}
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1 font-mono"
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
          <div className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-2xl overflow-hidden shadow-2xl flex flex-col max-h-[85vh]">
            <div className="p-5 border-b border-slate-800 flex items-center justify-between">
              <div>
                <h3 className="text-lg font-bold text-slate-100 flex items-center gap-2">
                  <Sparkles className="w-5 h-5 text-emerald-400" />
                  Search Open Library
                </h3>
                <p className="text-xs text-slate-400 mt-0.5">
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

            <form onSubmit={handleSearchMeta} className="p-4 border-b border-slate-800 flex gap-2">
              <input
                type="text"
                placeholder="e.g. Dune Frank Herbert or 9780441172719..."
                value={metaSearchQuery}
                onChange={(e) => setMetaSearchQuery(e.target.value)}
                className="flex-1 bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 placeholder-slate-500"
                autoFocus
              />
              <Button type="submit" disabled={isSearchingMeta || !metaSearchQuery.trim()} className="gap-1.5">
                <Search className="w-4 h-4" />
                {isSearchingMeta ? "Searching..." : "Search"}
              </Button>
            </form>

            <div className="p-4 overflow-y-auto space-y-3 flex-1">
              {isSearchingMeta ? (
                <div className="py-12 text-center text-sm text-slate-400">
                  Querying Open Library metadata...
                </div>
              ) : metaResults.length === 0 ? (
                <div className="py-12 text-center text-sm text-slate-500">
                  {metaSearchQuery
                    ? "No books found matching this query."
                    : "Enter a book title or author name to search."}
                </div>
              ) : (
                metaResults.map((item, idx) => (
                  <div
                    key={idx}
                    className="p-3 bg-slate-800/60 border border-slate-700/60 rounded-lg flex items-center justify-between gap-4 hover:border-emerald-500/40 transition-colors"
                  >
                    <div className="flex items-center gap-3 overflow-hidden">
                      {item.remote_artwork_url ? (
                        <img
                          src={item.remote_artwork_url}
                          alt={item.title}
                          className="w-12 h-16 object-cover rounded bg-slate-950 shrink-0"
                        />
                      ) : (
                        <div className="w-12 h-16 bg-slate-900 rounded flex items-center justify-center shrink-0">
                          <BookOpen className="w-5 h-5 text-slate-600" />
                        </div>
                      )}
                      <div className="overflow-hidden">
                        <h4 className="font-semibold text-sm text-slate-100 truncate">{item.title}</h4>
                        {item.subtitle && (
                          <p className="text-xs text-slate-400 truncate italic">{item.subtitle}</p>
                        )}
                        <p className="text-xs text-slate-300 truncate">by {item.authors}</p>
                        <div className="flex items-center gap-2 text-[11px] text-slate-400 mt-1">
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
            className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-lg p-6 space-y-4 shadow-2xl my-8"
          >
            <h3 className="text-lg font-bold text-slate-100">
              {editBook ? "Edit Book" : "Add New Book"}
            </h3>

            {formError && (
              <div className="bg-rose-950/60 border border-rose-700/60 text-rose-300 text-xs p-3 rounded">
                {formError}
              </div>
            )}

            <div>
              <label className="text-xs font-semibold text-slate-400">Title *</label>
              <input
                type="text"
                required
                value={formTitle}
                onChange={(e) => setFormTitle(e.target.value)}
                placeholder="e.g. Clean Code"
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Subtitle</label>
                <input
                  type="text"
                  value={formSubtitle}
                  onChange={(e) => setFormSubtitle(e.target.value)}
                  placeholder="e.g. A Handbook of Agile Craftsmanship"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">Authors *</label>
                <input
                  type="text"
                  required
                  value={formAuthors}
                  onChange={(e) => setFormAuthors(e.target.value)}
                  placeholder="e.g. Robert C. Martin"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Publisher</label>
                <input
                  type="text"
                  value={formPublisher}
                  onChange={(e) => setFormPublisher(e.target.value)}
                  placeholder="e.g. Prentice Hall"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">Publication Year</label>
                <input
                  type="number"
                  value={formYear}
                  onChange={(e) => setFormYear(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 2008"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">ISBN-10</label>
                <input
                  type="text"
                  value={formIsbn10}
                  onChange={(e) => setFormIsbn10(e.target.value)}
                  placeholder="0132350882"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">ISBN-13</label>
                <input
                  type="text"
                  value={formIsbn13}
                  onChange={(e) => setFormIsbn13(e.target.value)}
                  placeholder="9780132350884"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Total Pages</label>
                <input
                  type="number"
                  min={1}
                  value={formPageCount}
                  onChange={(e) => setFormPageCount(e.target.value === "" ? "" : Number(e.target.value))}
                  placeholder="e.g. 464"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">Current Page</label>
                <input
                  type="number"
                  min={0}
                  value={formCurrentPage}
                  onChange={(e) => setFormCurrentPage(Number(e.target.value))}
                  placeholder="e.g. 120"
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <div>
                <label className="text-xs font-semibold text-slate-400">Status</label>
                <select
                  value={formStatus}
                  onChange={(e) => setFormStatus(e.target.value)}
                  className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
                >
                  {BOOK_STATUSES.map((st) => (
                    <option key={st} value={st}>
                      {st}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="text-xs font-semibold text-slate-400">Rating (1-10)</label>
                <div className="mt-2">
                  <RatingStars value={formRating} onChange={setFormRating} />
                </div>
              </div>
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Cover Artwork URL</label>
              <input
                type="url"
                value={formArtwork}
                onChange={(e) => setFormArtwork(e.target.value)}
                placeholder="https://covers.openlibrary.org/b/id/..."
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Tags (Comma separated)</label>
              <input
                type="text"
                value={formTags}
                onChange={(e) => setFormTags(e.target.value)}
                placeholder="programming, architecture, clean-code"
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div>
              <label className="text-xs font-semibold text-slate-400">Personal Notes</label>
              <textarea
                rows={2}
                value={formNotes}
                onChange={(e) => setFormNotes(e.target.value)}
                placeholder="Key takeaways, quotes, bookmarks..."
                className="w-full bg-slate-800 border border-slate-700 rounded px-3 py-2 text-sm text-slate-100 mt-1"
              />
            </div>

            <div className="flex items-center gap-2 pt-1">
              <input
                type="checkbox"
                id="book-fav"
                checked={formFavorite}
                onChange={(e) => setFormFavorite(e.target.checked)}
                className="rounded border-slate-700 text-emerald-500 focus:ring-0"
              />
              <label htmlFor="book-fav" className="text-sm text-slate-300">
                Mark as Favorite
              </label>
            </div>

            <div className="flex justify-end gap-2 pt-3 border-t border-slate-800">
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
      {deleteCandidate && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="bg-slate-900 border border-slate-800 rounded-xl w-full max-w-md p-6 space-y-4 shadow-2xl">
            <h3 className="text-lg font-bold text-slate-100">Delete Book?</h3>
            <p className="text-sm text-slate-400">
              Are you sure you want to delete{" "}
              <span className="font-semibold text-slate-200">{deleteCandidate.title}</span>?
              This will also remove all collection references.
            </p>
            <div className="flex justify-end gap-2 pt-2">
              <Button variant="outline" onClick={() => setDeleteCandidate(null)}>
                Cancel
              </Button>
              <Button variant="destructive" onClick={handleDelete}>
                Delete
              </Button>
            </div>
          </div>
        </div>
      )}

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
