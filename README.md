# Kanso

\<p align="center">
&#x20; \<strong>Your personal space. Everything in its place.\</strong>
\</p>

\<p align="center">   A local-first desktop workspace for your digital life — bringing together your media library, projects, ideas, saved websites, Telegram captures, and privacy-conscious AI in one place. \</p>

\<p align="center">   \<img src="[https://img.shields.io/badge/Platform-Linux-f5a623?style=flat-square](https://img.shields.io/badge/Platform-Linux-f5a623?style=flat-square)" alt="Platform: Linux" />   \<img src="[https://img.shields.io/badge/Desktop-Tauri%202-24C8DB?style=flat-square](https://img.shields.io/badge/Desktop-Tauri%202-24C8DB?style=flat-square)" alt="Tauri 2" />   \<img src="[https://img.shields.io/badge/Frontend-React%2019-61DAFB?style=flat-square](https://img.shields.io/badge/Frontend-React%2019-61DAFB?style=flat-square)" alt="React 19" />   \<img src="[https://img.shields.io/badge/Language-TypeScript%20%7C%20Rust-blue?style=flat-square](https://img.shields.io/badge/Language-TypeScript%20%7C%20Rust-blue?style=flat-square)" alt="TypeScript and Rust" />   \<img src="[https://img.shields.io/badge/Database-SQLite-003B57?style=flat-square](https://img.shields.io/badge/Database-SQLite-003B57?style=flat-square)" alt="SQLite" /> \</p>

---

## What is Kanso?

Kanso is a personal desktop workspace designed to bring the scattered pieces of your digital life into one organized environment.

Your watchlist lives in one application. Your reading list lives somewhere else. Projects are scattered across folders, interesting links disappear into browser bookmarks, and ideas get lost in messaging apps.

Kanso brings these things together.

It combines a personal media and content library, project workspace, idea manager, website collection, Telegram-powered capture inbox, and AI assistance into a single desktop application.

Rather than depending on a collection of cloud services, Kanso follows a **local-first approach**: your primary data lives on your own machine, remains accessible offline, and stays under your control.

Kanso is built primarily for Linux, with Arch Linux and KDE Plasma (Wayland) as its target environment.

## Core Features

### 1. Your Personal Library

One organized place for the things you watch, play, read, and collect.

- **Movies & TV Series** — Maintain your personal catalog, track watched and planned-to-watch titles, and organize your collection.
- **Anime** — Discover and organize anime with dedicated tracking and metadata.
- **Books** — Maintain a reading collection and track books you want to read or have completed.
- **Games** — Organize your gaming library, track your gaming progress, and maintain personal records.
- **Websites** — Save useful websites, articles, tools, and resources for later.
- **Ideas** — Capture interesting concepts and keep potential projects from getting lost.

The goal is not to replace dedicated media platforms. It is to give you one personal place to organize and track your collections.

### 2. Project Workspace

Your projects deserve more than a folder on your computer.

Kanso provides a dedicated workspace for keeping track of your software projects, ideas, and development activities.

- Maintain a collection of active, completed, and future projects.
- Keep project information organized.
- Scan local Git repositories for project intelligence.
- Identify technologies and frameworks used across your projects.
- Compare technologies between your existing projects and captured ideas.

Repository intelligence is designed around read-only inspection rather than allowing the application to modify your source code.

### 3. Telegram Capture Inbox

Interesting things often appear when you are away from your computer.

Kanso uses a Telegram bot as a lightweight capture channel. Send something to your bot and retrieve it later through the desktop application.

Supported capture categories include:

| Command    | Purpose           |
| ---------- | ----------------- |
| `/movie`   | Save a movie      |
| `/series`  | Save a TV series  |
| `/anime`   | Save anime        |
| `/book`    | Save a book       |
| `/game`    | Save a game       |
| `/web`     | Save a website    |
| `/idea`    | Capture an idea   |
| `/project` | Capture a project |

You can also send links and titles for processing.

Captured items are synchronized through a Cloudflare Worker and D1 bridge and appear in your desktop Inbox for review.

The Inbox acts as a staging area where you can review incoming information, assign categories, and enrich metadata before organizing it into your library.

### 4. Privacy-First Hybrid AI

Kanso is designed to make AI useful without sending everything to external services.

It uses a hybrid approach:

- **Local AI — Ollama:** Intended for private project information, source-code context, repositories, and project notes.
- **Cloud AI — OpenRouter:** Uses available free models for suitable non-project tasks, such as organizing incoming captures.

The underlying principle is simple:

**Private information should stay local unless you explicitly decide otherwise.**

AI is intended to assist with organizing and understanding information, while keeping important decisions and modifications under user control.

### 5. Local-First Architecture

Kanso is built around local ownership and offline availability.

- SQLite stores the primary application data.
- SQLite WAL mode supports database concurrency.
- Application data remains available without an internet connection.
- Cloud services support specific integrations rather than acting as the primary data store.
- Credentials are stored using the operating system's keyring.

Internet connectivity is required for services such as Telegram synchronization, metadata enrichment, and cloud AI, but not for the core local library.

### 6. Focused Desktop Experience

Kanso aims to make managing your digital life feel like using one cohesive application rather than switching between disconnected tools.

- Minimalist frosted-glass interface.
- Light and dark themes.
- Global `Ctrl + K` command palette.
- Dedicated sections for different types of information.
- Desktop-native integration through Tauri.

---

## Architecture

Kanso uses a local-first desktop architecture with a separate cloud integration layer.

```mermaid
flowchart TB
    TG[Telegram Bot]

    subgraph Cloud["Cloud Integration"]
        CW[Cloudflare Worker]
        D1[(Cloudflare D1)]
        CW <--> D1
    end

    TG <--> CW

    subgraph Desktop["Kanso Desktop Application"]
        UI[React + TypeScript UI]
        CORE[Tauri 2 + Rust]
        DB[(Local SQLite Database)]
        KEY[OS Keyring]

        UI <--> CORE
        CORE <--> DB
        CORE <--> KEY
    end

    CW <-->|Capture Sync| CORE

    subgraph AI["Hybrid AI"]
        LOCAL[Ollama - Local AI]
        REMOTE[OpenRouter - Free Models]
    end

    CORE <--> LOCAL
    CORE <--> REMOTE

    subgraph Metadata["Metadata Providers"]
        TMDB[TMDB]
        ANI[AniList]
        OL[Open Library]
        STEAM[Steam]
    end

    CORE <--> Metadata
```

### Technology Stack

| Layer                | Technologies                              |
| -------------------- | ----------------------------------------- |
| Desktop Framework    | Tauri 2                                   |
| Frontend             | React 19, TypeScript                      |
| Backend              | Rust                                      |
| Database             | SQLite, rusqlite                          |
| Database Migrations  | Refinery                                  |
| State Management     | Zustand                                   |
| Routing              | React Router                              |
| Styling              | Tailwind CSS v4                           |
| UI Primitives        | Base UI                                   |
| Icons                | Lucide React                              |
| Cloud Infrastructure | Cloudflare Workers, D1                    |
| Local AI             | Ollama                                    |
| Cloud AI             | OpenRouter                                |
| Testing              | Vitest, React Testing Library, Playwright |

### External Integrations

| Service            | Purpose                               |
| ------------------ | ------------------------------------- |
| Telegram Bot API   | Remote information capture            |
| Cloudflare Workers | Cloud integration and synchronization |
| Cloudflare D1      | Cloud-side capture storage            |
| TMDB               | Movie and TV metadata                 |
| AniList            | Anime metadata                        |
| Open Library       | Book metadata                         |
| Steam              | Gaming metadata                       |
| Ollama             | Local AI inference                    |
| OpenRouter         | Free cloud AI models                  |

---

## Installation

Kanso currently targets Arch Linux and KDE Plasma.

### Option 1: Install a Pre-built Package

Download the latest available package from [GitHub Releases](https://github.com/d1n35h703/Kanso/releases).

Alternatively, using GitHub CLI:

```bash
gh release download v0.2.0 \
  -R d1n35h703/Kanso \
  -p "kanso-*.pkg.tar.zst"
```

Install the downloaded package:

```bash
sudo pacman -U kanso-0.2.0-1-x86_64.pkg.tar.zst
```

Launch Kanso from your application launcher or run:

```bash
kanso
```

### Option 2: Build from Source

Clone the repository:

```bash
git clone https://github.com/d1n35h703/Kanso.git
cd Kanso
```

Install the required system dependencies for Tauri development on Linux. Refer to the [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux).

Install Node.js dependencies:

```bash
pnpm install
```

Build and install the Arch Linux package:

```bash
cd packaging/arch
makepkg -si
```

---

## Development

### Prerequisites

- Arch Linux (primary target)
- Node.js
- pnpm
- Rust toolchain (`rustc` and `cargo`)
- Tauri 2 Linux development dependencies
- Git

### Start the Development Server

```bash
pnpm install
pnpm dev
```

### Run the Full Desktop Application

```bash
pnpm tauri dev
```

### Build the Frontend

```bash
pnpm build
```

### Run Type Checking

```bash
pnpm typecheck
```

### Run Unit Tests

```bash
pnpm test
```

### Run End-to-End Tests

```bash
pnpm exec playwright test
```

---

## Project Structure

```text
Kanso/
├── cloud/                 # Cloudflare Worker and D1 integration
├── e2e/                   # End-to-end tests
├── packaging/
│   └── arch/              # Arch Linux packaging
├── public/                # Static assets
├── scripts/               # Development and utility scripts
├── src/
│   ├── components/        # React UI components
│   ├── ...                # Application frontend
├── src-tauri/
│   ├── src/               # Rust application backend
│   ├── migrations/        # Database migrations
│   └── ...                # Tauri configuration
├── README.md
├── package.json
├── pnpm-lock.yaml
└── vite.config.ts
```

---

## Design Principles

Kanso is guided by a few fundamental principles:

**Local ownership over cloud dependency**

Your personal information should primarily belong to you and remain accessible on your own machine.

**Privacy over convenience**

Private project information and source-code context should not automatically be sent to external AI services.

**One workspace, not another ecosystem**

Kanso brings existing personal workflows together instead of trying to replace every dedicated application.

**Automation with user control**

Automation should reduce repetitive work without taking away your ability to review and control your information.

**Useful even without AI**

AI should enhance the experience, not become a requirement for the application to function.

---

## Project Status

Kanso is an actively developed personal desktop application.

The project is evolving around its core areas:

- Personal library and collection management.
- Project and repository intelligence.
- Telegram capture and synchronization.
- Hybrid local and cloud AI.
- Linux desktop integration and packaging.

Some capabilities depend on external service configuration and may require additional setup.

---

## Contributing

Kanso is currently developed as a personal project. Contributions, suggestions, bug reports, and discussions are welcome.

If you encounter a problem or have an idea for improvement, open an issue in the repository.

[Report a bug](https://github.com/d1n35h703/Kanso/issues) · [Explore the source code](https://github.com/d1n35h703/Kanso)

---

## License

Check the repository for licensing information before redistributing or modifying Kanso.

---

\<p align="center">
&#x20; \<strong>Kanso\</strong>
&#x20; \<br />
&#x20; Less clutter. More clarity. Your digital life, in one place.
\</p>
