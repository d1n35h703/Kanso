# Main Implementation Brief

## Mission

Build Personal Desktop Hub: a private, single-user desktop command
center for personal media libraries, saved websites, projects, ideas and
knowledge. It must work offline on Arch Linux/KDE/Wayland and use
Telegram for remote capture while the computer is off. This is a working
product, not a static dashboard, media player, embedded browser or
Telegram-only bot.

## Confirmed stack

Tauri 2; React + TypeScript + Vite; Rust backend; SQLite; Tailwind CSS
v4; shadcn/ui with Base UI; Lucide React; Motion; React Router; Zustand;
TanStack Query; React Hook Form + Zod; Vitest and Playwright; Ollama
locally; Telegram Bot API remotely.

## Product modules

-   Dashboard with customizable show/hide/reorder widgets.
-   Games: library, status, collections, ratings, notes, Steam
    achievements and PlayStation trophies where feasible.
-   Movies: discovery, lists, watch status, details and ratings.
-   Series: seasons, episodes and progress.
-   Anime: discovery, watch status and episode progress.
-   Books: reading lists, page progress, ratings and collections.
-   Websites: save URLs, metadata, category, tags, notes; open in system
    browser.
-   Projects: current/completed/future projects, tasks, milestones,
    notes and links.
-   Global/contextual AI assistant.

Media modules are cataloguing, discovery and tracking experiences, not
playback applications.

## Design

Preserve the second Figma Make direction: dark cinematic base, warm
amber accent, restrained glassmorphism, Geist Sans/Mono, spacious
layout, collapsible sidebar and prominent correct artwork. Do not
redesign from scratch. See `design/design.md`.

## Telegram

Support explicit commands (`/movie`, `/series`, `/anime`, `/book`,
`/game`, `/web`, `/project`, `/idea`, `/inbox`, `/projects`, `/stats`,
`/help`, `/undo`) and automatic URL detection. Persist raw updates
before processing. Show review previews and require approval before
permanent library insertion. Review and approval work in Telegram and
desktop. Preserve original URL when extraction is unavailable. Do not
rely on unofficial scraping of restricted sources such as Instagram.

## Project intelligence

Support quick idea capture and conversational refinement. Analyze
explicitly selected local folders and authorized GitHub repositories
read-only. Scan daily. Repository-derived profile updates require
review. Compare ideas with current/completed/future projects and
recommend feature extension, reuse, merge, standalone or defer. Owner
decides; preview and final confirmation precede changes.

## Hybrid AI

Intelligent routing between local Ollama and multiple cloud providers.
Respect privacy, capability, availability and free quotas. Private
notes, project details, source code and personal files require explicit
consent before cloud transmission. No paid fallback. Queue work when
cloud is unavailable; local Ollama may process pending work when desktop
returns. AI actions require preview and confirmation.

## Data and synchronization

Hybrid storage: cloud stores durable Telegram inbox and approved
records; desktop SQLite stores the complete local working library.
Automatic two-way sync on startup, periodically and after important
changes. Queue offline edits. Use stable IDs, versions, idempotency and
tombstones. Preserve both versions and ask owner to resolve conflicts.
Cloud retains data until explicit deletion.

## Security

Single user. Strict Telegram numeric user ID allowlist. Secrets remain
server-side or in OS secure storage, never frontend bundle. Rust owns
privileged operations and database writes. Minimal Tauri capabilities.
No arbitrary shell execution from frontend. Repository access read-only
by default.

## Zero-cost requirement

Strict ₹0/month for cloud hosting and AI. Exclude Oracle as a hosting
recommendation. Do not rely on trial credits, expiring storage or paid
overages. Research current quotas, India availability, card
requirements, data policies and failure modes. If no free provider is
suitable, queue/pause safely.

## Implementation sequence

1.  Requirements and architecture baseline.
2.  Desktop bootstrap, security boundary, SQLite and migrations.
3.  Design system and app shell.
4.  Local library vertical slice, then remaining modules.
5.  Projects and ideas.
6.  Cloud feasibility proof and durable Telegram webhook/inbox.
7.  Approval workflows and two-way sync.
8.  Hybrid AI routing and assistant.
9.  Project intelligence.
10. Metadata integrations, achievements and polish.
11. Backup/restore, security review, packaging and release.

Agents must read assigned docs, respect ownership boundaries, add tests,
report actual verification, and never silently change confirmed
decisions.
