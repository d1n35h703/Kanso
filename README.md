# Kanso

A **local-first personal desktop library, project workspace, Telegram inbox, and zero-cost hybrid AI hub** built for **Arch Linux + KDE Plasma (Wayland)** with **Tauri 2, React/TypeScript, Rust, and SQLite**.

## Highlights

- **All-in-One Local-First Library:** Manage Websites, Movies, TV Series, Anime, Books, Games, Ideas, and Software Projects completely offline in an encrypted-keychain-backed SQLite database (`WAL` mode + automatic two-way sync outbox).
- **Telegram Capture + Auto-Sync:** Capture links, titles, or ideas from Telegram even while your desktop is offline via a ₹0/month Cloudflare Worker + D1 bridge. Background Auto-Sync pulls new messages automatically and preserves both versions on sync conflicts.
- **Hybrid Privacy-First AI (₹0/month):** Non-project inbox captures can be auto-sorted via free OpenRouter `:free` models (`openrouter/free`), while private repositories, source code, and project notes stay strictly local with Ollama (`qwen3.5:0.8b`) and deterministic fallbacks.
- **Read-Only Project Intelligence:** Scan local Git repositories read-only to detect tech stacks, manifests, and overlap with captured ideas — all profile changes require preview and explicit owner approval.
- **Tactile Minimalist UI:** Modular Teenage-Engineering-inspired interface with persistent Light & Matte-Black Dark Mode (`Cmd/Ctrl + K` command palette).

## Install on Arch Linux (`pacman`)

### Option 1: Install pre-built package from GitHub Releases (fastest)
```bash
gh release download v0.1.0 -R d1n35h703/personal-desktop-hub -p "kanso-*.pkg.tar.zst"
sudo pacman -U kanso-0.1.0-1-x86_64.pkg.tar.zst
```

### Option 2: Clone from GitHub & build with `makepkg`
```bash
git clone https://github.com/d1n35h703/personal-desktop-hub.git kanso
cd kanso/packaging/arch
makepkg -si
```

Then launch **Kanso** from your KDE application menu or run `kanso` in a terminal.

---

## Documentation Pack 0.2

This pack is the planning and engineering source of truth for a
single-user, local-first desktop hub with Telegram capture and hybrid
AI.

## Documents

- `AGENTS.md` — repository-wide instructions and guardrails for every coding agent

-   `main implementation.md` --- master implementation brief
-   `result.md` --- product outcome and acceptance criteria
-   `product/vision.md` --- vision, principles and non-goals
-   `product/requirements.md` --- functional and non-functional
    requirements
-   `product/user-flows.md` --- principal user journeys
-   `design/design.md` --- visual direction and UX principles
-   `design/design-system.md` --- tokens, components and accessibility
-   `architecture/architecture.md` --- system architecture and
    boundaries
-   `architecture/decisions.md` --- confirmed, proposed and open
    decisions
-   `architecture/data-architecture.md` --- data ownership and lifecycle
-   `architecture/sync-architecture.md` --- two-way sync and conflict
    handling
-   `architecture/ai-architecture.md` --- hybrid AI, routing and privacy
-   `architecture/security.md` --- threat model and controls
-   `backend/api-contracts.md` --- initial API contract
-   `backend/database.md` --- local/cloud data model requirements
-   `integrations/telegram.md` --- bot capture and approval workflows
-   `integrations/providers.md` --- metadata and external providers
-   `projects/project-intelligence.md` --- repository analysis and idea
    comparison
-   `agents/agent-workflow.md` --- agent roles and handoffs
-   `process/process.md` --- SDLC and phase gates
-   `process/quality-strategy.md` --- test and verification strategy
-   `operations/deployment.md` --- deployment and zero-cost constraints
-   `operations/backup-recovery.md` --- backup, export and restore

## Status labels

**CONFIRMED** = explicitly chosen by owner. **PROPOSED** = recommended
but requires validation. **OPEN** = research or decision still required.
Agents must not silently promote OPEN/PROPOSED items to CONFIRMED.

## Important

Cloud hosting, database, queue and AI provider terms must be verified
before implementation. Strict ₹0/month means no trial-credit dependency,
paid overage or paid fallback. If free quotas are exhausted, work
pauses/queues safely.
