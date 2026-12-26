# Design System: Esploro

## 1. Overview

**Creative North Star: "The Quiet Workbench"**

Esploro is a craftsman's bench for databases: everything within reach, dense, nothing ornamental. The data — grids, schema trees, query results — carries the visual weight, while chrome recedes into flat, hairline-separated surfaces. It reads as a native macOS tool, not a web app that happens to run in a window.

The design explicitly rejects the pgAdmin/DBeaver school of enterprise clutter (toolbar sprawl, dialog mazes) and generic SaaS styling (cards, decorative shadows, marketing gradients).

**Key characteristics:**
- Professional-tool density: 13px UI type, 12px mono data, compact rows
- Flat surfaces separated by hairlines; shadows mean "floats above the workspace"
- Restrained color: accent blue for actions/selection/focus only; rich color lives in data (syntax, type badges, enum chips)
- Fast, functional motion; nothing choreographed
- Full light/dark parity through one palette contract

## 2. Colors

Palette values live in `crates/esploro-app/src/theme.rs`; every view consumes the palette and `rune-kit` `Kit` tokens instead of raw hex values.

### Primary
- **Action Blue** (`#2563eb` light / `#60a5fa` dark): primary buttons, current selection, focus rings, running state, filtered/sorted indicators. Used on well under 10% of any screen.
- **Action Hover** (`#1d4ed8` / `#93c5fd`) and **Blue Tint** (`#dbeafe` / `#1e3a5f`) for hover states and chip/badge tints.

### Secondary — syntax palette
The syntax palette carries meaning in tree icons, type badges, column coloring, enum chips, and the SQL editor:
- **Keyword Violet** (`#7c3aed`): SQL keywords, schemas, foreign keys
- **Type Amber** (`#b45309`): type names, timestamps, dates
- **String Green** (`#15803d`): strings, text columns, tables
- **Number Cyan** (`#0891b2`): numeric columns, views, JSON
- **Enum Orange** (`#ea580c`): enums, custom types, sequences

### Tertiary — semantic state
**Success Green** (`#16a34a`), **Warning Amber** (`#d97706`, also "modified cell" and primary-key gold), **Destructive Red** (`#dc2626`). Dark theme uses the -400 equivalents.

### Neutral
Two layers separate chrome from workspace:
- **Content** (`#ffffff` light / `#1c1c1e` dark)
- **Sidebar** (`#f5f5f7` light / `#161618` dark)
- **Hover → Selected** (`#f0efed` → `#e4e2df` light; `#252527` → `#323234` dark)
- **Ink** (`#1b1b1f`), **Secondary** (`#6b7280`), **Tertiary** (`#9ca3af`); never pure black.
- **Separators** (`#d4d2ce`) and **border strong** (`#bab8b4`) as hairlines.

### Named rules
**The Contract Rule.** Components consume palette tokens, never raw hex values.

**The Data-Owns-Color Rule.** Chrome is neutral; saturation belongs to meaning: syntax highlighting, type badges, enum chips, state indicators.

**The Tint Formula.** Colored chips and selection tints use alpha fills of their hue (roughly 12–18% background, 28% border, full-strength text), never solid decorative fills.

## 3. Typography

macOS uses system sans and mono families (`system-ui`, `ui-monospace`) so the app matches SF Pro and SF Mono. Other platforms fall back to Inter and the system mono stack. SQL, data values, and identifiers are monospace; UI chrome is proportional.

### Hierarchy
- **Title** (600, 14px): dialog titles, panel headers
- **Body** (400, 13px): default UI chrome — sidebar, tabs, menus, forms
- **Label** (500, 12px): buttons, badges, column headers, secondary labels
- **Mono** (400, 12px; tabular digits in data): SQL editor, grid values, type names, keys

**The One-Notch Rule.** Adjacent hierarchy levels differ by one step (12 → 13 → 14px) and/or one weight grade. No display sizes.

**The Mono-Means-Data Rule.** Monospace marks database content. UI chrome is never mono; data is never proportional.

## 4. Elevation and shape

- Flat workspace surfaces use hairlines (`0.5px` on Retina, `1px` otherwise) and no shadows.
- **Floating panels** (popovers, completion lists, command palette): 10–12px radius, 1px border, soft panel fill, shadow.
- **Modals**: 12px radius, 40% scrim, soft shadow; native warning dialogs are used for destructive confirmations when the host supports them.
- **Controls**: 6–8px radius. Sidebar rows and inputs use 8px; buttons and chips use 6–7px.

## 5. Components and native patterns

- **Shell**: 44px title bar under a transparent macOS title bar with traffic lights centered in the sidebar header; 260px sidebar; 34px tab strip; 22px status bar.
- **Toolbar controls**: borderless filled fields and quiet icon buttons with hover/press fills; primary actions use accent fill with a subtle press scale.
- **Sidebar**: live search filtering connections, schema objects, and saved queries; selected rows use accent alpha tint rather than opaque gray; active tree rows match the open table.
- **Tabs**: active tab joins the content surface; inactive tabs sit on the sidebar surface. Right-click closes a tab or others.
- **Data grid**: dense 26px rows, 28px header, tabular numerals, sticky header and gutter, type badges, enum chips, NULL/boolean/number coloring, row selection with Shift range and Cmd toggle plus a selection action bar for multi-row delete, selection ring, inline editor, context menu for copy/delete.
- **WHERE bar**: SQL-highlighted single-line editor with operator badges, column/operator/keyword completion, and normalization on apply.
- **Query editor**: SQL syntax highlighting, line numbers, active line, word wrap, save/save-as, run, virtualized result grids.
- **Context menus**: native popup menus with SF Symbols where available, panel fill, consistent padding and separators.
- **Scroll bars**: native Rune scroll bars that follow the system scroll-bar preference.

## 6. Do's and Don'ts

### Do
- Route colors through the palette and `Kit` tokens; keep light/dark parity.
- Keep controls compact and quiet: 6–8px radius, 12–13px labels, accent only on primary actions.
- Use data colors for meaning, not decoration.
- Use native dialogs, context menus, and scroll bars where they fit.
- Keep motion fast and functional; respect reduced motion.

### Don't
- Look like pgAdmin or DBeaver: no toolbar sprawl, no dialog mazes.
- Import web-app idioms: no cards with decorative shadows, no marketing gradients, no hero metrics.
- Put drop shadows on resting surfaces.
- Use accent fills for passive selection in data surfaces; selection is a tint so value colors stay legible.
- Use proportional type for data or monospace for chrome.
