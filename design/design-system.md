# Design System

## Foundations

CSS variables are the source of truth. Define color, semantic status,
spacing, radius, typography, elevation and motion tokens. Proposed
spacing scale: 4/8/12/16/20/24/32/40/48/64px. Geist Sans for UI, Geist
Mono for technical metadata.

### Implemented Token Architecture (Phase 2 CONFIRMED)
- **Colors:**
  - Background: `--color-hub-bg: #101214`
  - Surface: `--color-hub-surface: #191D20`
  - Elevated: `--color-hub-elevated: #252A2E`
  - Borders: `--color-hub-border: #2D3338`, subtle: `#202428`
  - Accent (Amber): `--color-hub-accent: #D98B48`, hover: `#E49856`
  - Highlight: `--color-hub-highlight: #F0B77D`
  - Typography: Primary `#F3F0EA`, Secondary `#A3A6A8`, Muted `#747A7D`
- **Typography:** `@fontsource/geist-sans` and `@fontsource/geist-mono` bundled for 100% offline typography.
- **Glassmorphism:** Restrained `backdrop-blur-md` on Sidebar, TopBar, and CommandPalette; solid surfaces on dense data cards.
- **Implemented Primitives:** `Button`, `Card`, `Badge`, `StatusPill`, `CommandPalette` (`cmdk`), `Sidebar`, `TopBar`, and `AppShell`.
- **Phase 3 Catalog Components:**
  - `WebsiteCard`: Grid card featuring favicon, domain pill, title, personal notes, tags, favorite toggle button, edit action, and safe external link trigger.
  - `Catalog Toolbar`: Integrated search input with debounce, category tab selection, favorites filter toggle, and 'Add Item' action button.
  - `Catalog Dialogs`: Add/Edit Website dialog with live URL preview extraction, custom category creation modal, and destructive Delete Confirmation dialog.

## Components

AppShell, Sidebar, TopBar, PageHeader, GlobalSearch, CommandPalette,
AIEntry, Button, Input, Select, Dialog, AlertDialog, Popover, Tooltip,
Card, MediaCard, ProjectCard, WebsiteCard, Tabs, Badge, StatusPill,
Progress, Skeleton, EmptyState, ErrorState, FilterBar, ApprovalPreview,
DiffViewer, ConflictResolver, SyncStatus, AIProviderIndicator,
AIActionPreview and Toast.

## Rules

Use semantic HTML and accessible Base UI primitives via shadcn/ui. Every
control needs keyboard operation, accessible name and visible focus.
Dialogs manage focus and Escape. Forms validate and show actionable
errors. Loading states preserve layout. AI proposals must be distinct
from persisted data. Destructive actions require confirmation.

## Accessibility

Target WCAG 2.2 AA where applicable: contrast, keyboard access, focus,
labels, error association, non-color status, reduced motion and logical
heading order.

## Desktop behaviour

Test window resizing, HiDPI, compact widths, focus, dialogs/popovers,
native file dialogs and Wayland/XWayland. Do not assume browser APIs are
available inside Tauri.

## Optional UI Component Registries & Libraries (Configured for Future Use)

Path alias `@/*` → `./src/*` is configured in `tsconfig.json` and `vite.config.ts`.

### shadcn-Compatible Remote Registries (in `components.json`)
- **Obsidian UI (`@obsidian`):** `https://www.obsidianui.dev/r/{name}.json`
  - Install a component: `npx shadcn@latest add @obsidian/<component-name>`
- **coss ui (`@coss`):** `https://coss.com/ui/r/{name}.json` (Base UI + Tailwind CSS v4)
  - Install a component: `npx shadcn@latest add @coss/<component-name>`
- **MCP Server Setup:** `npx shadcn@latest mcp init` (or `npx shadcn@latest mcp init --client cursor`)

### Additional Approved UI Libraries (Install / Copy on Demand)
- **AlignUI (`https://alignui.com`):** Copy-and-paste Tailwind CSS + Radix UI design system and blocks.
- **daisyUI (`https://daisyui.com`):** Tailwind CSS v4 component plugin (`npm i -D daisyui` + `@plugin "daisyui";` in `src/index.css`).
- **HeroUI (`https://heroui.com`):** React + Tailwind CSS component library (`npm i @heroui/react framer-motion`).
- **Ant Design (`https://ant.design`):** React UI component library (`npm i antd`).
