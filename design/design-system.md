# Design System

## Foundations

CSS variables are the source of truth. Define color, semantic status,
spacing, radius, typography, elevation and motion tokens. Proposed
spacing scale: 4/8/12/16/20/24/32/40/48/64px. Geist Sans for UI, Geist
Mono for technical metadata.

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
