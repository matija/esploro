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

### Surfaces and text

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| Content | `#ffffff` | `#1b1c20` | Workspace and title bar |
| Sidebar | `#f8f8fb` | `#16171b` | Navigation and status bar |
| Inset | `#f7f8fa` | `#22242a` | Grid header and gutter |
| Control | `#f0f2f6` | `#2a2d34` | Search field and active tab |
| Separator | `#dfe2e8` | `#393b42` | Panel boundaries |
| Subtle border | `#eceef2` | `#303239` | Grid rows |
| Text | `#18191d` | `#f0f1f5` | Primary content |
| Secondary | `#515662` | `#bdc2cd` | Supporting labels |
| Tertiary | `#5e6572` | `#a0a7b6` | Row numbers, counts and hints |

### Actions and data

Use blue (`#2256db` light, `#81afff` dark) for the primary action, keyboard focus, and selection. Use the lighter selection surface for the active database object and command palette choice. Secondary toolbar actions use neutral icons or text.

Use the syntax palette for SQL, object types, and data. Type and enum badges use the foreground color over a 10% tint with a 4px radius. Show the literal enum value. Keep the text of every status visible alongside its color.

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

- **Shell** uses a 48px title bar, a 260px sidebar, a 40px tab strip, and a 24px status bar. Place the session beside the sidebar and keep search and actions on the right. Show success messages in the status bar so grid controls remain accessible.
- **Toolbar controls** use filled fields and quiet icon buttons with hover and press feedback. Table, query, and role toolbars share a 48px height and 16px side padding.
- **Sidebar**: live search filtering connections, schema objects, and saved queries; selected rows use accent alpha tint rather than opaque gray; active tree rows match the open table.
- **Tabs** use a neutral fill and medium weight for the active tab. The strip scrolls horizontally. Right-click closes a tab or others.
- **Data grid** uses dense 26px rows, a 32px header, right-aligned numeric values with tabular digits, sticky header and gutter, type badges, enum chips, NULL/boolean/number coloring, row selection with Shift range and Cmd toggle plus a selection action bar for multi-row delete, selection ring, inline editor, context menu for copy/delete.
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
