---
title: Vanta Studio — Design System
kind: concept
status: active
description: Token, typography, density, motion, component and accessibility contract for the Vanta Studio redesign, with measured contrast ratios for both themes
tags: [desktop, architecture, plan]
---

# Vanta Studio — Design System

**Scope:** every pixel rendered by `desktop/`. This document is normative: a colour pair that
is not in these tables must be added here with its measured ratio before it merges (the same
rule `src/index.css` already states). Companion: [REDESIGN](../plans/REDESIGN.md).

---

## 0. Position: evolve the identity, do not rebrand it

`DESIGN_DECISIONS.md` §1-§3 pins the brand: cream `#FBF9F5`, ink black, brand orange
`#FF5500`, Geist + Geist Mono + Anton + Space Mono, WCAG-AA-audited values, decorative
linocut glyphs. That identity is distinctive and it is *owned*. Replacing it would throw away
the only thing that makes the app recognisable.

What is wrong today is not the palette — it is **how it is applied**: 2-4 px black strokes on
every surface, Anton for data, 10 px labels, no elevation model, no density model, and a dark
theme produced by inversion.

So the redesign makes five moves and nothing more:

| Move | From | To |
|---|---|---|
| **1. Borders become a ranking system** | every surface 2-4 px black | three weights with explicit rules (§4) |
| **2. Ink becomes an accent, not the default** | `--border: #000000` globally | ink reserved for *identity* surfaces (brand mark, focus, selected) |
| **3. Surfaces get an elevation ladder** | two flat planes (cream/paper) | 4 planes per theme, defined by fill not stroke |
| **4. Type gets roles and a floor** | Anton for numbers, 10 px labels | Anton only for display; **12 px minimum** for chrome, 13 px body |
| **5. Dark is designed, not inverted** | `.dark` flips the same tokens | a separate warm-dark ramp with its own accent and stroke weights |

The result should still read as the same product: cream paper, orange stamp, condensed
display type, monochrome glyphs. Just calmer at 6 p.m. on a 27-inch screen.

---

## 1. Colour

### 1.1 Method

- Tokens are **roles**, not colours: `--surface-1`, not `--grey-100`. A component may only use
  role tokens.
- Every text pair is measured. Every **control** boundary is measured at ≥3:1 (WCAG 2.2
  §1.4.11). Decorative separators are exempt and are marked as such — a 1.32:1 separator is
  legal *because* it is not the only indicator of a boundary.
- Nothing is pure black or pure white: ink is `#12100D` on light (18.06:1, plenty) and
  `#F5F1E8` on dark (16.60:1). Pure `#000`/`#FFF` flash on OLED and increase halation.

### 1.2 Brand constants (unchanged, shared with the marketing site)

| Token | Value | Note |
|---|---|---|
| `--brand` | `#FF5500` | the stamp. Background/border/fill only |
| `--brand-ink` | `#000000` | on brand: **6.55:1** — never cream/white (**3.21:1**, fails) |

### 1.3 Light theme

Affirmed values (FIND-24 audit + daud01-temas.spec.ts pin these — do not change
without updating both) plus P3-1 additions (measured 2026-10-30).

| CSS token | Value | Measured | Use |
|---|---|---|---|
| `--background` | `#FBF9F5` | -- | window / app background |
| `--foreground` | `#000000` | 19.97 on bg (FIND-24) | primary text, headings, data |
| `--card` / `--popover` | `#FBF9F5` | 19.97 w/ fg (FIND-24) | panels, table rows, inspector, popovers |
| `--primary` | `#000000` | 19.97 w/ cream fg (FIND-24) | -- |
| `--secondary` | `#F2EDE2` | 17.99 (FIND-24) | -- |
| `--muted` | `#ECE6D8` | 9.14 w/ `#3A3A3A` fg (FIND-24) | -- |
| `--muted-foreground` | `#3A3A3A` | (above) | secondary text, descriptions |
| `--surface-1` | `#FFFFFF` | fill (decorative) | primary panels (P3-1) |
| `--surface-2` | `#F5F1E8` | fill (decorative) | nested panels, headers |
| `--surface-3` | `#EDE7D9` | fill (decorative) | hover, selected row |
| `--surface-inset` | `#F7F3EA` | fill (decorative) | inputs, code blocks |
| `--border` | `#000000` | identity, not a contrast promise | brand strokes, selected tab |
| `--border-separator` | `#E2DACB` | 1.32 (decorative) | row dividers, panel seams |
| `--border-control` | `#7C756A` | 4.33 on bg, 4.04 on surface-2 | input/button outlines (P3-1) |
| `--accent` | `#FF5500` | bg/border/fill only | brand fill, stamps |
| `--accent-foreground` | `#000000` | 6.55 on accent (FIND-24) | text on brand (never cream: 3.21 fail) |
| `--accent-text` | `#C24000` | 4.96 on bg (UX-06) | links, accent text |
| `--accent-hover` | `#E64D00` | 5.43 w/ ink (P3-1) | hover of the fill (new code) |
| `--ring` | `#000000` | -- | control outlines via var (TitleBar); the global `:focus-visible` ring is 3px `#FF5500` + 2px offset (kept) |
| `--destructive` | `#C41E25` | 5.61 as text (FIND-24) | destructive, error |
| `--success` | `#17692F` | 6.45 on bg (P3-1) | healthy, saved (new) |
| `--warning` | `#8A5600` | 5.85 on bg (P3-1) | degraded, expiring (new) |
| `--info` | `#2A5CC4` | 5.83 on bg (P3-1) | neutral notice (new) |
| `--sidebar` (+fg/primary/accent/border/ring) | cream/ink/orange | FIND-24 pairs | sidebar (pinned to bg by daud01) |

### 1.4 Dark theme

A designed warm-dark ramp (not an inversion): strokes go hairline warm-gray,
surfaces lift toward `#1A1A1A`-`#2B2825`, accent stays `#FF5500`.

| CSS token | Value | Measured | Use |
|---|---|---|---|
| `--background` | `#0a0a0a` | -- | window (pinned by daud01) |
| `--foreground` | `#FBF9F5` | 18.83 on bg (FIND-24) | primary |
| `--card` / `--popover` | `#0a0a0a` | 18.83 (FIND-24) | panels, inspector (pinned by daud01) |
| `--primary` | `#FBF9F5` | 18.83 | -- |
| `--secondary` / `--muted` | `#1A1A1A` | 16.55 / 9.63 w/ `#C9C0AC` (FIND-24) | -- |
| `--muted-foreground` | `#C9C0AC` | (above) | secondary |
| `--surface-1` | `#1A1917` | fill (decorative) | panels (P3-1) |
| `--surface-2` | `#22201D` | fill (decorative) | nested, header, sidebar-alt |
| `--surface-3` | `#2B2825` | fill (decorative) | hover, selected |
| `--surface-inset` | `#0E0D0C` | fill (decorative) | inputs, code |
| `--border` / `--input` | `#645F57` | 3.13 non-text (FIND-24) | strokes (softened from cream glare) |
| `--border-separator` | `#2E2B27` | 1.33 (decorative) | dividers |
| `--border-control` | `#8A8275` | 4.93 on bg, 4.28 on surface-2 (P3-1) | control outlines |
| `--accent` | `#FF5500` | bg/border/fill only | brand fill (unchanged) |
| `--accent-foreground` | `#000000` | 6.55 | text on brand |
| `--accent-text` | `#FF8A4D` | 8.01 / 6.96 on surface-2 (P3-1) | accent text |
| `--ring` | `#FF5500` | 6.55+ | focus ring |
| `--destructive` | `#F26D6D` | 6.40 as text (P3-1) | destructive, error |
| `--success` | `#4EBE7A` | 7.99 (P3-1) | -- |
| `--warning` | `#E0A93B` | 8.83 (P3-1) | -- |
| `--info` | `#7DA2FF` | 7.56 (P3-1) | -- |
| `--sidebar` (+fg/primary/accent/border/ring) | `#0a0a0a`/cream/orange/`#645F57` | FIND-24 | sidebar (pinned by daud01) |
| `--cream` / `--ink` / `--paper` | `#1A1A1A` / `#645F57` / `#141412` | grid tokens (MEMORIAS audit) | record grid |
| `--ink-shadow-raw` | `#FBF9F5` | shadow ink flips with theme | hard shadow (daud01 asserts) |

### 1.5 Theme contract

- Three preferences: `light` · `dark` · `system` (**default**). `system` stays subscribed to
  `prefers-color-scheme` for the whole session — the current "follow the OS until the first
  toggle, then never again" behaviour is a bug, not a feature.
- `prefers-contrast: more` → raise `--text-3` to `--text-2`, thicken `--border-control` to
  2 px, add a 1 px outline to every interactive control.
- `forced-colors: active` → drop all custom fills, keep `ButtonText`/`Canvas`/`Highlight`,
  and ensure every state that used colour also carries an icon or a text label.
- No colour is the sole carrier of meaning anywhere (§8).

---

## 2. Typography

Four families, all bundled, no network fetch (unchanged from `DESIGN_DECISIONS.md` §3):

| Family | Role | Where |
|---|---|---|
| **Geist** | UI text and data | everything by default |
| **Geist Mono** | code, vectors, ids, hashes, terminal | IQL, JSON, keys, latencies |
| **Anton** | display only | page titles, the brand block, big single metrics, empty-state headlines |
| **Space Mono** | technical labels | overline labels, badge counters, keyboard hints |

**Hard rules**

1. **12 px is the floor** for any rendered text; 11 px only for `Space Mono` uppercase labels
   with at least `0.08em` tracking, and never for data.
2. **Anton never renders data.** Not counts, not ids, not timestamps. One Anton element per
   screen (the page title) plus optionally one hero metric.
3. **Numbers are tabular** — `font-variant-numeric: tabular-nums` on every table, metric and
   score, so columns align and values do not jitter during polling.
4. Line height ≥1.45 for body, ≥1.25 for headings. Never a `leading-none` on multi-line text.

**Scale** (rem, `16px` root; UI scale multiplies the root, tokens stay in rem):

| Token | Size / line-height | Tracking | Role |
|---|---|---|---|
| `--fs-display` | 32/36 | -0.01em | page title (Anton) |
| `--fs-h1` | 20/26 | -0.01em | section title |
| `--fs-h2` | 16/22 | 0 | panel title |
| `--fs-body` | 13/19 | 0 | data, descriptions, forms |
| `--fs-body-sm` | 12/17 | 0 | dense tables, secondary |
| `--fs-label` | 11/14 | 0.08em, uppercase | Space Mono overline labels |
| `--fs-mono` | 12/18 | 0 | code, vectors |
| `--fs-metric` | 28/30 | -0.02em, tabular | KPI value |

---

## 3. Space, radius, density

**Space scale** — 4 px base: `1=4 · 2=8 · 3=12 · 4=16 · 5=20 · 6=24 · 8=32 · 10=40 · 12=48`.
No arbitrary values; a `13px` gap is a bug.

**Radius** — two values only:

| Token | Value | Use |
|---|---|---|
| `--r-0` | `0` | identity surfaces: brand block, stamps, table cells, tabs |
| `--r-1` | `4px` | controls: buttons, inputs, chips, badges, popovers |
| `--r-2` | `8px` | overlays: dialogs, drawers, toasts |

Mixed radii per component are forbidden. The linocut identity lives in `--r-0` + `--border-ink`;
4 px on controls reads as "made", not "generic".

**Density** — a user setting, changing row height and padding only (never font size below the
floor):

| Mode | Row height | Cell padding-x | Control height | Where it applies |
|---|---|---|---|---|
| Compact (default) | 28 px | 8 px | 28 px | tables, lists, sidebar |
| Comfortable | 36 px | 12 px | 32 px | same |
| Roomy | 44 px | 16 px | 36 px | accessibility / touch |

**Minimum target size**: 24×24 px for any pointer target (WCAG 2.2 §2.5.8). Icon-only buttons
are 28×28 with the glyph at 16 px; in Compact mode the *hit area* stays 24 px minimum even when
the visual is smaller.

---

## 4. Borders and elevation — the ranking system

This is the single biggest visual change. Rules, in priority order:

| Weight | Token | When |
|---|---|---|
| 0 | none | the default. Panels are separated by **fill** (`--surface-1` vs `--surface-2`), not by a stroke |
| 1 px | `--border-separator` | row dividers, panel seams, table cell borders (horizontal only) |
| 1 px | `--border-control` | interactive boundaries: inputs, buttons, checkboxes, selects, focusable cards |
| 2 px | `--border-ink` | *identity and state only*: active rail item, selected tab, the brand block, a drop-target, a modal edge |

Forbidden: 3 px or 4 px borders anywhere. `border-4` is how the current app turned every panel
into a shout.

**Elevation** — keep the hard ink shadow, but only where something genuinely floats:

```css
--shadow-overlay: 4px 4px 0 var(--shadow-ink);   /* dialogs, drawers, popovers, toasts */
```

Cards, panels, tables and inputs have **no shadow**. In dark mode `--shadow-ink` becomes
`rgba(0,0,0,.55)` — a cream shadow on dark (today's inversion) looks like a printing error.

---

## 5. Motion

Motion in a data console earns its place or it does not ship. Research
([03 §B.6](../research/03-local-ai-and-desktop-standards.md#b6-motion)) and the LM Studio regression
(#1536, animation in a dense list) both point the same way.

| Token | Value | Use |
|---|---|---|
| `--duration-fast` | 90 ms | hover/press feedback, tabs, chips (kept) |
| `--duration-normal` | 200 ms | popovers, drawers, toasts (kept) |
| `--duration-slow` | 300 ms | dialogs, route cross-fades (kept) |
| `--ease-default` | `cubic-bezier(.2,.8,.2,1)` | enter (kept) |
| `--ease-exit` | `cubic-bezier(.4,0,1,1)` | exit (P3-1) |
| `--ease-spring` | `cubic-bezier(.34,1.56,.64,1)` | **only** the command palette and the job-complete check; nowhere else (P3-1) |

**What animates**

- Overlays: opacity + 4 px translate (never scale from 0.8 — it is a toy gesture).
- Drawer: translate-x 200 ms out, 140 ms in.
- Tabs: 1 px underline slides 140 ms; content cross-fades 120 ms.
- Row selection: background colour 80 ms; **no** transform, no row height change.
- Toast: translate-y 8 px + opacity 200 ms.
- Graph canvas: node settle is *physics*, not animation; respect `--dur-*` only for UI chrome.
- Job progress: a linear width transition, no shimmer, no indeterminate spinner where a real
  percentage exists.

**What must never animate**

Table rows, cell contents, numbers, sorting, filtering, virtualised list scrolling, the graph
canvas while dragging, streaming text, or anything on a poll tick. A metric that counts up is a
lie about latency.

**Reduced motion** — `@media (prefers-reduced-motion: reduce)` collapses every duration to
`0.01ms` and removes all translates. Non-negotiable; it does not exist today.

---

## 6. Icons

Keep the documented convention (`DESIGN_DECISIONS.md` §5) and tighten it:

- **Functional** icons: Lucide, `strokeWidth={1.75}` at 16 px (was 2.5 — too heavy against
  thinner borders), 20 px for rail.
- **Identity/decoration**: monochrome geometric glyphs stay (◆ ▫ ▦ ◷ ⛁ ⠿ ⇄ ◉ ⇋ ★ ⧩ ⤒ ⤓ ◈ ✓).
- **Emoji-presentation codepoints remain banned** on Windows.
- Icons never carry meaning alone: an icon-only button has `aria-label` + `title`; a status dot
  has a text label or a tooltip that states the state in words.

---

## 7. Components (the 24 that carry the app)

Each entry is a contract: anatomy, states, and the one thing that most often goes wrong.

**Primitives** — Button (`primary`/`secondary`/`ghost`/`danger`, `sm`/`md`), IconButton,
Input, Textarea, Select, Combobox, Checkbox, Radio, Switch, Badge, Chip, Tooltip, Kbd.

- *Button*: 1 px control outline; `primary` uses brand fill + ink text.
  States: rest / hover / active (1 px translate down, no scale) / focus
  (3 px ring, 2 px offset) / disabled (`--text-disabled` + `cursor: not-allowed`) /
  loading (label stays, a 12 px spinner replaces the leading icon). **Never** a bare spinner
  with no label for a control that is still clickable.
- *Input*: `--surface-inset` fill, 1 px `--border-control`, error state adds a 2 px danger
  outline **and** an inline message under the field. Errors are never tooltip-only.

**Data** — DataTable, TableToolbar, ColumnChooser, FilterBar, PaginationBar, ScoreChip,
JsonViewer, VectorViewer, DiffView.

- *DataTable*: sticky header, virtualised rows, zebra via `--surface-1`/`--surface-2` (not
  colour stripes — 1 px `--border-separator` only), row hover `--surface-3`, selection
  `--surface-3` + 2 px left ink bar. Sort indicator in the header, tabular numerals,
  right-aligned numbers, truncation with a title tooltip. Loading = skeleton rows at the same
  height; **never** a layout jump when data lands.
- *ScoreChip*: shows the number, expands to the decomposition. Colour is not the only signal
  (a bar plus the number).
- *JsonViewer*: monospace, collapsed depth 2, copy-subtree, search-in-document.

**Surfaces** — AppShell, Rail, Sidebar, Breadcrumb, Tabs, Panel, SplitPane, Drawer,
Dialog, CommandPalette, StatusBar, Toolbar.

- *Tabs*: 1 px underline for active, label 12 px; overflow becomes a `»` menu, never a
  horizontally scrolling row.
- *Drawer*: right side, 420 px default (320–640 resizable), `Esc` closes, focus traps, returns
  focus to the invoking row.
- *CommandPalette*: 560 px, max 8 results + "show all", grouping by destination, `↑↓` `Enter`
  `Esc`, recent actions first, and a `?` entry that shows the full shortcut map.

**Feedback** — Toast, InlineBanner, EmptyState, Skeleton, ProgressBar, JobChip, ErrorBlock.

- *Toast*: bottom-right, 4 s for success, **never auto-dismiss for errors**, max 3 stacked,
  each with an optional action ("Undo", "View").
- *EmptyState*: icon + one-sentence explanation + exactly one primary action + optional
  secondary link. No illustrations.
- *ErrorBlock*: `what failed` / `which object` / engine text (collapsible) / one next action.

---

## 8. Accessibility contract (WCAG 2.2 AA)

| Requirement | Implementation |
|---|---|
| Contrast | every pair in §1.3/§1.4 measured; control boundaries ≥3:1 |
| Keyboard | 100% operable; documented map in REDESIGN §6.1; visible focus at all times |
| Focus | `:focus-visible` ring 3 px + 2 px offset (kept), never `outline: none` without a replacement |
| Targets | ≥24×24 px (Compact included) |
| Motion | `prefers-reduced-motion` honoured everywhere |
| Colour independence | status = colour **+** icon **+** text; charts use shape/pattern too |
| Names | every control has an accessible name; icon buttons use `aria-label` |
| Live regions | job progress and notices use `aria-live="polite"`; errors `assertive` |
| Structure | one `h1` per screen, headings do not skip levels, landmarks (`nav`, `main`, `complementary`) |
| Zoom | usable at 200 % and at 400 % reflow (single column) |
| Announcements | route changes announce the new screen name |

Automated gate: `axe-core` in the Playwright suite on every route, zero serious/critical
violations. Manual gate per release: keyboard-only pass through the critical flow.

---

## 9. Performance budget

Measured baseline today (§1 of the audit): **2.56 MB JS**, two chunks over 500 kB, main shell
588 kB / 174 kB gzip.

| Metric | Budget | Enforced by |
|---|---|---|
| Cold start → interactive (Tauri, warm FS) | **≤ 1 200 ms** | manual stopwatch in the release checklist + `performance.mark` in dev |
| Tauri command round-trip (local) | ≤ 15 ms p95 | the metrics panel already measures this |
| Table scroll | 60 fps at 10 000 rows | virtualised; a scroll trace in the perf test |
| Graph | ≤ 2 000 nodes / 4 000 edges without a warning; ≥ 30 fps | canvas, not DOM; a hard counter in the footer |
| Initial JS (gzip) for the shell route | **≤ 200 kB** | `vite build` size assertion in CI |
| Any lazy chunk | ≤ 400 kB raw, 120 kB gzip | CI assertion (GraphLens at 968 kB must come down or load behind an explicit user action) |
| Idle memory | ≤ 180 MB RSS | release checklist |
| Feedback latency | every click shows a state within 100 ms | inline state, not a spinner |

---

## 10. What not to do (the anti-slop list)

1. No gradient meshes, glassmorphism, or blurred "AI" orbs.
2. No card inside a card inside a card. One nesting level for panels, and only for a genuine
   sub-object.
3. No emoji as UI. No decorative illustrations in empty states.
4. No animation on data (§5).
5. No `border-4`. No drop shadows on flat content. No more than one accent-coloured element
   per viewport region competing for attention.
6. No 10 px text. No Anton for numbers.
7. No modal for something that fits in a drawer; no drawer for something that fits inline.
8. No spinner where a percentage exists; no percentage where the engine cannot report one
   (say "working", not a fake 60 %).
9. No colour-only status. No tooltip-only labels for required information.
10. No raw exception text in a toast.
