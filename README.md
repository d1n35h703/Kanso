# Kanso

\<p align="center">   \<strong>Your digital life. One little corner of the universe.\</strong> \</p>

\<p align="center">   A local-first desktop workspace for your media, books, games, projects, ideas, saved websites, and everything else you don't want to lose track of. \</p>

\<p align="center">   \<a href="[https://github.com/d1n35h703/Kanso/releases](https://github.com/d1n35h703/Kanso/releases)">\<img src="[https://img.shields.io/github/v/release/d1n35h703/Kanso?style=flat-square&color=f5a623](https://img.shields.io/github/v/release/d1n35h703/Kanso?style=flat-square\&color=f5a623)" alt="Latest Release" />\</a>   \<img src="[https://img.shields.io/badge/Platform-Arch%20Linux-f5a623?style=flat-square](https://img.shields.io/badge/Platform-Arch%20Linux-f5a623?style=flat-square)" alt="Arch Linux" />   \<img src="[https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square)" alt="Tauri 2" />   \<img src="[https://img.shields.io/badge/React-19-61DAFB?style=flat-square](https://img.shields.io/badge/React-19-61DAFB?style=flat-square)" alt="React 19" />   \<img src="[https://img.shields.io/badge/TypeScript-%7C%20Rust-blue?style=flat-square](https://img.shields.io/badge/TypeScript-%7C%20Rust-blue?style=flat-square)" alt="TypeScript and Rust" />   \<img src="[https://img.shields.io/badge/Database-SQLite-003B57?style=flat-square](https://img.shields.io/badge/Database-SQLite-003B57?style=flat-square)" alt="SQLite" /> \</p>

---

## So... what is Kanso?

Let's be honest. Our digital lives are a mess.

Your games are in one place. Your movies are somewhere else. Your reading list is probably a forgotten browser tab. That interesting GitHub repository you found last week? Gone. And that brilliant project idea you had at 2 AM? Well... good luck finding it.

**Kanso brings the scattered pieces together.**

Kanso is a personal desktop workspace that combines your media collections, reading lists, websites, ideas, software projects, Telegram captures, and AI assistance into one organized environment.

Think of it as your personal command center — not another cloud service trying to own your data, and definitely not another app that needs twelve subscriptions to be useful.

It's built around a simple idea:

**Your digital life should be organized, private, and yours.**

Kanso follows a local-first approach, keeping your primary data on your own machine and making your workspace useful even when the internet decides to take a day off.

Built with Linux in mind, with Arch Linux and KDE Plasma (Wayland) as its primary home.

## What's inside?

### 🎬 Your personal library

One home for everything you watch, play, read, and collect.

- **Movies & Series** — Keep track of what you've watched, what you're watching, and what you swear you'll watch someday.
- **Anime** — Organize your anime collection and keep your watchlist in order.
- **Books** — Build your reading collection and track what you've finished or want to read.
- **Games** — Keep a personal gaming catalog, including your gaming progress and records.
- **Websites** — Save useful websites, articles, tools, and resources before they disappear into the bookmark black hole.
- **Ideas** — Capture interesting concepts before your brain decides to uninstall them.

Kanso isn't trying to replace IMDb, Steam, AniList, or your favorite media platforms. It's your personal collection manager — one place to keep track of what matters to you.

### 💻 Your project workspace

Because your projects deserve more than a collection of folders named `final`, `final-2`, and `final-actually-final`.

Kanso gives your software projects a dedicated space.

- Organize active, completed, and future projects.
- Keep project information together.
- Inspect local Git repositories in read-only mode.
- Identify technologies and frameworks used across your projects.
- Compare technologies across existing projects and captured ideas.

Repository inspection is designed to understand your projects, not modify your source code.

### 📥 Telegram capture inbox

Good ideas don't wait until you're sitting at your desktop.

Find an interesting movie while commuting? Discover a useful website? Spot a project idea while scrolling Telegram?

Send it to your Kanso Telegram bot.

Your captures travel through a Cloudflare Worker and D1 integration and appear in your desktop Inbox, ready for review.

Available capture commands:

| Command    | What it captures |
| ---------- | ---------------- |
| `/movie`   | Movies           |
| `/series`  | TV series        |
| `/anime`   | Anime            |
| `/book`    | Books            |
| `/game`    | Games            |
| `/web`     | Websites         |
| `/idea`    | Ideas            |
| `/project` | Projects         |

The Inbox is your staging area. Review incoming items, organize them, and enrich their metadata before adding them to your personal collections.

**Capture now. Organize later. Forget nothing.**

### 🧠 Hybrid AI assistance

AI is useful. Sending your entire digital life to an external service? Not necessarily.

Kanso uses a hybrid AI approach:

- **Local AI — Ollama:** Intended for private project information, repository context, source code, and project notes.
- **Cloud AI — OpenRouter:** Uses available free models for suitable non-project tasks, such as helping organize incoming captures.

The idea is to use the right AI environment for the right task.

Private project information is intended to stay local unless you explicitly choose otherwise.

AI should help you understand and organize your information — not take control of it.

### 🔒 Local-first by design

Your personal workspace shouldn't stop working because a server is having a bad day.

Kanso is built around local ownership:

- SQLite stores your primary application data.
- SQLite WAL mode supports database concurrency.
- Your local library remains available offline.
- Cloud services handle specific integrations rather than replacing your local database.
- Credentials are stored through the operating system's keyring.

Some features — such as Telegram synchronization, online metadata providers, and cloud AI — need an internet connection. Your core local workspace doesn't.

### ✨ A desktop experience that feels at home

Kanso is designed to feel like one cohesive desktop application, not a website trapped inside a window.

- Spatial, frosted-glass interface.
- Light and dark themes.
- Global `Ctrl + K` command palette.
- Dedicated sections for different parts of your digital life.
- Native desktop integration through Tauri.

Less tab-hopping. Less app-switching. More getting things where they belong.

---

## How it fits together

Kanso combines a local desktop application with a small cloud integration layer for remote capture and synchronization.

```mermaid
flowchart TB
    TG[Telegram Bot]

    subgraph Cloud["Cloud Integration"]
        CW[Cloudflare Worker]
        D1[(Cloudflare D1)]
        CW <--> D1
    end

    TG <--> CW

    subgraph Desktop["Kanso Desktop"]
        UI[React + TypeScript]
        CORE[Tauri 2 + Rust]
        DB[(Local SQLite)]
        KEY[OS Keyring]

        UI <--> CORE
        CORE <--> DB
        CORE <--> KEY
    end

    CW <-->|Capture Sync| CORE

    subgraph AI["Hybrid AI"]
        LOCAL[Ollama - Local]
        REMOTE[OpenRouter - Cloud]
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

## Built with

Kanso is powered by a combination of modern web technologies and native desktop tooling.

| Layer               | Technology                                |
| ------------------- | ----------------------------------------- |
| Desktop framework   | Tauri 2                                   |
| Frontend            | React 19, TypeScript                      |
| Backend             | Rust                                      |
| Database            | SQLite, rusqlite                          |
| Database migrations | Refinery                                  |
| State management    | Zustand                                   |
| Routing             | React Router                              |
| Styling             | Tailwind CSS v4                           |
| UI primitives       | Base UI                                   |
| Icons               | Lucide React                              |
| Cloud integration   | Cloudflare Workers, D1                    |
| Local AI            | Ollama                                    |
| Cloud AI            | OpenRouter                                |
| Testing             | Vitest, React Testing Library, Playwright |

### External integrations

| Service            | Purpose                               |
| ------------------ | ------------------------------------- |
| Telegram Bot API   | Remote capture                        |
| Cloudflare Workers | Cloud integration and synchronization |
| Cloudflare D1      | Cloud-side capture storage            |
| TMDB               | Movie and TV metadata                 |
| AniList            | Anime metadata                        |
| Open Library       | Book metadata                         |
| Steam              | Gaming metadata                       |
| Ollama             | Local AI inference                    |
| OpenRouter         | Cloud AI models                       |

---

## Get Kanso

\<blockquote>   \*\*Latest release: v0.2.0\*\*

Check the Releases page for the latest build and release notes.

\</blockquote>

### Option 1 — Install the Arch Linux package

The easiest way to get started.

Download the latest package from [GitHub Releases](https://github.com/d1n35h703/Kanso/releases).

Or use GitHub CLI:

```bash
gh release download v0.2.0 \
  -R d1n35h703/Kanso \
  -p "kanso-*.pkg.tar.zst"
```

Install it:

```bash
sudo pacman -U kanso-0.2.0-1-x86_64.pkg.tar.zst
```

Launch Kanso from your application launcher or run:

```bash
kanso
```

### Option 2 — Build from source

Want to build it yourself? Let's go.

**1. Clone the repository**

```bash
git clone https://github.com/d1n35h703/Kanso.git
cd Kanso
```

**2. Install prerequisites**

Make sure you have Node.js, pnpm, Rust, Cargo, and the required Tauri Linux dependencies.

See the [Tauri 2 Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux) for system dependencies.

**3. Install dependencies**

```bash
pnpm install
```

**4. Build and install the Arch package**

```bash
cd packaging/arch
makepkg -si
```

**5. Launch Kanso**

```bash
kanso
```

Welcome to your new little corner of the universe.

---

## Development

For anyone interested in exploring the code or contributing:

### Start the frontend development server

```bash
pnpm install
pnpm dev
```

### Run the desktop application

```bash
pnpm tauri dev
```

### Build

```bash
pnpm build
```

### Type checking

```bash
pnpm typecheck
```

### Unit tests

```bash
pnpm test
```

### End-to-end tests

```bash
pnpm exec playwright test
```

---

## Project structure

A quick look around the house:

```text
Kanso/
├── cloud/                 # Cloud integration
├── e2e/                   # End-to-end tests
├── packaging/
│   └── arch/              # Arch Linux packaging
├── public/                # Static assets
├── scripts/               # Utility scripts
├── src/                   # Frontend application
├── src-tauri/             # Tauri and Rust backend
├── package.json
├── pnpm-lock.yaml
├── vite.config.ts
└── README.md
```

---

## What Kanso believes in

A few principles guide the project:

- **Your data belongs to you.** Local ownership comes before cloud dependency.
- **Privacy isn't an optional feature.** Private information shouldn't automatically leave your machine.
- **One workspace, not another ecosystem.** Bring your workflows together without replacing every dedicated application.
- **Automation should assist, not take over.** You stay in control of important changes.
- **AI is an assistant, not a dependency.** Kanso should remain useful even when AI is unavailable.

---

## Project status

Kanso is actively being developed. Its current direction focuses on:

- Personal library and collection management.
- Project and repository intelligence.
- Telegram capture and synchronization.
- Hybrid local and cloud AI.
- Linux desktop integration and packaging.

Some features require external services or additional configuration. Check the repository and release notes for the latest implementation details.

## Contributing

Found a bug? Have an idea? Think something could work better?

Contributions, suggestions, and discussions are welcome.

- [Report a bug](https://github.com/d1n35h703/Kanso/issues)
- [Explore the source code](https://github.com/d1n35h703/Kanso)
- [Check out the releases](https://github.com/d1n35h703/Kanso/releases)

---

\<p align="center">
&#x20; \<strong>Kanso\</strong>
&#x20; \<br />
&#x20; Less clutter. More clarity.
&#x20; \<br />
&#x20; Your digital life, in one place.
\</p>
