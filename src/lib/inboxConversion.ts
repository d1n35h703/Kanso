import React from "react";
import {
  Globe,
  FolderGit2,
  Lightbulb,
  Gamepad2,
  Film,
  Tv,
  Sparkles,
  BookOpen,
} from "lucide-react";
import { AiInboxSuggestion, EntityType } from "../types/inbox";

export const ENTITY_CONFIG: Record<
  EntityType,
  { label: string; icon: React.ComponentType<{ className?: string }>; description: string }
> = {
  website: { label: "Website", icon: Globe, description: "Add bookmark to Websites Catalog" },
  project: { label: "Project", icon: FolderGit2, description: "Create active or future Project" },
  idea: { label: "Idea", icon: Lightbulb, description: "Record raw Idea in Ideation workspace" },
  game: { label: "Game", icon: Gamepad2, description: "Track video game in Games library" },
  movie: { label: "Movie", icon: Film, description: "Add to Movies library or watchlist" },
  series: { label: "Series", icon: Tv, description: "Track TV / web series in Series library" },
  anime: { label: "Anime", icon: Sparkles, description: "Track anime in Anime catalog" },
  book: { label: "Book", icon: BookOpen, description: "Add reading item to Books library" },
};

const COMMAND_TO_ENTITY: Record<string, EntityType> = {
  "/website": "website",
  "/web": "website",
  "/link": "website",
  "/url": "website",
  "/project": "project",
  "/idea": "idea",
  "/game": "game",
  "/movie": "movie",
  "/series": "series",
  "/anime": "anime",
  "/book": "book",
};

export function inferDefaultEntityType(command?: string, detectedUrl?: string): EntityType {
  const normalized = (command || "").toLowerCase();
  if (normalized in COMMAND_TO_ENTITY) {
    return COMMAND_TO_ENTITY[normalized];
  }
  if (detectedUrl) {
    return "website";
  }
  return "idea";
}

function slugifyTitle(title: string): string {
  return title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

/**
 * Single source of truth for building default entity creation payloads
 * for both one-click AI suggestion saves and the CaptureReviewModal form.
 */
export function buildDefaultEntityData(
  type: EntityType,
  rawText: string,
  detectedUrl?: string,
  suggestion?: AiInboxSuggestion
): Record<string, any> {
  const firstLine = rawText.split("\n")[0] || "";
  const cleanTitle = firstLine.replace(/^\/[a-zA-Z0-9_]+\s*/, "").slice(0, 80);
  const resolvedTitle = suggestion?.title || cleanTitle;
  const fallbackYear = suggestion ? suggestion.year || null : new Date().getFullYear();

  switch (type) {
    case "website": {
      const firstToken = cleanTitle.split(/\s+/)[0] || "";
      const inferredUrl =
        detectedUrl ||
        (rawText.startsWith("http")
          ? rawText.split(/\s+/)[0]
          : /^https?:\/\//i.test(firstToken)
          ? firstToken
          : /^[a-z0-9-]+(\.[a-z0-9-]+)+(\/\S*)?$/i.test(firstToken)
          ? `https://${firstToken}`
          : "");
      return {
        url: inferredUrl,
        title: resolvedTitle || (suggestion ? "Untitled" : "New Website Bookmark"),
        description: suggestion
          ? rawText
          : rawText.length > cleanTitle.length
          ? rawText
          : "",
        notes: "",
        tags: [],
      };
    }
    case "project": {
      const title = resolvedTitle || (suggestion ? "Untitled" : "New Project");
      return {
        title,
        slug: slugifyTitle(title),
        description: rawText,
        category: "software",
        status: "current",
        priority: "medium",
        tags: [],
      };
    }
    case "idea":
      return {
        title: resolvedTitle || (suggestion ? "Untitled" : "Captured Idea"),
        raw_input: rawText,
        summary: suggestion?.reason || "",
        ...(suggestion ? {} : { problem_statement: "", target_audience: "" }),
      };
    case "game":
      return {
        title: resolvedTitle || (suggestion ? "Untitled" : "New Game"),
        developer: suggestion?.creator || (suggestion ? null : ""),
        release_year: fallbackYear,
        status: "Backlog",
        notes: rawText,
      };
    case "movie":
      return {
        title: resolvedTitle || (suggestion ? "Untitled" : "New Movie"),
        director: suggestion?.creator || (suggestion ? null : ""),
        release_year: fallbackYear,
        status: "Plan to Watch",
        notes: rawText,
      };
    case "series":
      return {
        title: resolvedTitle || (suggestion ? "Untitled" : "New Series"),
        network: suggestion?.creator || (suggestion ? null : ""),
        ...(suggestion ? { start_year: suggestion.year || null } : {}),
        status: "Plan to Watch",
        notes: rawText,
      };
    case "anime":
      return {
        title: resolvedTitle || (suggestion ? "Untitled" : "New Anime"),
        format: "TV",
        studio: suggestion?.creator || (suggestion ? null : ""),
        ...(suggestion ? { release_year: suggestion.year || null } : {}),
        status: "Plan to Watch",
        notes: rawText,
      };
    case "book":
      return {
        title: resolvedTitle || (suggestion ? "Untitled" : "New Book"),
        authors: suggestion?.creator || "Unknown",
        ...(suggestion ? { publication_year: suggestion.year || null } : {}),
        status: "Want to Read",
        notes: rawText,
      };
  }
}

export function extractSuggestionCandidates(suggestion: AiInboxSuggestion): EntityType[] {
  const candidates: EntityType[] = [];
  if (suggestion.entity_type && suggestion.entity_type in ENTITY_CONFIG) {
    candidates.push(suggestion.entity_type as EntityType);
  }
  for (const alt of suggestion.alternatives || []) {
    if (alt in ENTITY_CONFIG && !candidates.includes(alt as EntityType)) {
      candidates.push(alt as EntityType);
    }
  }
  return candidates;
}
