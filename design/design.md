# Design Direction

## Intent

Premium, calm, cinematic personal command center. Use the second Figma
Make iteration as foundation; refine, do not redesign from scratch.

## Identity

Near-black surfaces, warm amber/orange accent, selective glassmorphism,
Geist Sans and Geist Mono, spacious layout, collapsible sidebar and
prominent correct media artwork.

## Starting palette (PROPOSED)

Background `#101214`; surface `#191D20`; elevated `#252A2E`; accent
`#D98B48`; highlight `#F0B77D`; primary text `#F3F0EA`; secondary
`#A3A6A8`; muted `#747A7D`. Verify contrast and tune.

## Layout

Collapsible left sidebar; top bar with page context, global
search/command palette and AI access; spacious main area; optional
contextual AI panel. Dashboard widgets can be hidden/reordered.

## Glass and motion

Glass only for sidebar, top bar, dialogs, floating menus and selected
widgets. Dense library surfaces remain solid. Motion communicates state;
avoid constant decorative animation, excessive blur, glow and parallax.
Respect reduced-motion.

## Dashboard

Candidate widgets: stats, continue watching/reading/playing, recent
additions, saved websites, project milestones, achievements, quick add,
recommendations and reading progress.

## Artwork

Use correct provider metadata where possible, cache locally, show
placeholders if absent and allow manual correction. Never imply
unrelated art is correct.

## Interaction

Keyboard-first where practical; Ctrl+K global palette; visible focus;
loading/empty/error/retry states; confirmation for destructive and AI
actions. AI is discoverable but never required for core operations.

## Avoid

Generic admin-dashboard appearance, glass everywhere, excessive
gradients/glow, hover-only actions, low contrast and decorative
animation that slows work.
