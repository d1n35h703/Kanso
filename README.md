# Kanso

A local-first personal desktop library, project workspace, Telegram capture inbox, and hybrid AI hub built for **Arch Linux + KDE Plasma (Wayland)** with **Tauri 2, React, TypeScript, Rust, and SQLite**.

## Highlights

- **Local-First Library:** Track Movies, TV Series, Anime, Books, Games, Websites, Ideas, and Software Projects offline in a local SQLite database (`WAL` mode) with OS keyring credential storage.
- **Telegram Capture & Cloud Sync:** Send links, titles, or slash commands (`/movie`, `/series`, `/anime`, `/book`, `/game`, `/web`, `/idea`, `/project`) from Telegram via a zero-cost Cloudflare Worker + D1 bridge. Auto-sync pulls captures into your Inbox with one-click category assignment and metadata enrichment (TMDB, AniList, Open Library, Steam).
- **Privacy-First Hybrid AI:** Non-project inbox captures can be auto-sorted with free OpenRouter `:free` models, while private code, repositories, and project notes stay local with Ollama.
- **Read-Only Project Intelligence:** Scan local Git repositories read-only to detect tech stacks and compare overlap with captured ideas.
- **Spatial UI:** Minimalist frosted-glass interface with Light & Dark modes and a global `Ctrl+K` command palette.

## Install on Arch Linux

### Option 1: Pre-built package from GitHub Releases
```bash
gh release download v0.2.0 -R d1n35h703/Kanso -p "kanso-*.pkg.tar.zst"
sudo pacman -U kanso-0.2.0-1-x86_64.pkg.tar.zst
```

### Option 2: Build locally with `makepkg`
```bash
git clone https://github.com/d1n35h703/Kanso.git kanso
cd kanso/packaging/arch
makepkg -si
```

Then launch **Kanso** from your application launcher or run `kanso` in a terminal.

## Development

```bash
pnpm install
pnpm dev          # Frontend dev server
pnpm tauri dev    # Full Tauri desktop app
pnpm test         # Frontend unit tests (Vitest)
```

## Tech Stack

- **Desktop & Backend:** Tauri 2, Rust, SQLite (`rusqlite` + `refinery`), OS Keyring (`keyring`)
- **Frontend:** React 19, TypeScript, Tailwind CSS v4, Zustand, React Router
- **Cloud Bridge:** Cloudflare Workers + D1 (`cloud/`)
