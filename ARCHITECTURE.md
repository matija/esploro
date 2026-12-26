# Esploro Architecture

## Overview

Esploro is a native macOS database client written in Rust and drawn with [Rune](https://github.com/anomalyco/rune). It connects to PostgreSQL, MySQL, and MariaDB databases, provides a schema browser, table editor, SQL query editor, roles management, and read-only MCP access for AI agents.

## Stack

| Layer | Technology |
| --- | --- |
| Desktop shell and UI | Rune + rune-kit |
| Backend library | Rust, `crates/esploro-core` |
| Async runtime | Tokio |
| PostgreSQL driver | tokio-postgres + deadpool-postgres |
| MySQL/MariaDB driver | mysql_async |
| Secrets | macOS Keychain (`keyring`, `security-framework`) |
| Packaging | `build/mac-app.sh` |

Rune is pinned to one git revision in the workspace `Cargo.toml`. The Rust toolchain is pinned in `rust-toolchain.toml` to 1.99.1.

## Directory Structure

```
esploro/
├── crates/
│   ├── esploro-app/            # Rune binary: state, views, theme, headless tests
│   │   └── src/
│   │       ├── lib.rs          # Owned Esploro state, tabs, async bridge, scenes
│   │       ├── ui.rs           # Shell, sidebar, toolbar, tabs, status bar, overlays
│   │       ├── grid_ui.rs      # Virtualized data grid and cell context menus
│   │       ├── table_ui.rs     # Table toolbar, WHERE bar, footer
│   │       ├── where_clause.rs # WHERE highlighting, completion, normalization
│   │       ├── query_ui.rs     # SQL editor and result grids
│   │       ├── roles_ui.rs     # Roles list, properties, grants
│   │       ├── settings_ui.rs  # Settings sections
│   │       ├── connections_ui.rs
│   │       ├── demo.rs         # Built-in Atelier Demo database
│   │       ├── theme.rs        # Palette, typography, Rune Kit and syntax theme
│   │       └── icons.rs        # Vector icons
│   └── esploro-core/           # Backend with no UI dependency
│       ├── src/
│       │   ├── connections.rs  # Profiles, Keychain, driver pools, sessions
│       │   ├── data.rs         # Table queries, mutations, SQL execution
│       │   ├── schema.rs       # Schema introspection and cache
│       │   ├── roles.rs        # Role and privilege operations
│       │   ├── saved_queries.rs
│       │   ├── license.rs      # Dodo Payments validation and preferences
│       │   └── mcp/            # Policy, activity, HTTP server, stdio, tools
│       └── tests/              # integration-db acceptance suite
├── build/                      # App bundle, bump, release and notarization scripts
├── docs/                       # Development, MCP, dependency and state references
├── tools/                      # MCP acceptance client, benchmarks, cooldown gate
└── assets/                     # App icons and README images
```

## State and async model

- One owned `Esploro` struct holds shell state, connections, session, schema tree, tabs, settings, license, MCP state, saved queries, demo database, and overlays.
- Tabs own their document and result state. Table views own grid edit state keyed per tab; query results own selection per result set.
- Backend work runs on one shared Tokio runtime started with the app. Results apply on the UI thread through `AppHandle::update`, with a per-tab generation fence dropping stale replies.
- Secrets stay in Keychain with the existing `esploro` service and `connection:{id}` account. Data files keep their existing names and formats in `~/Library/Application Support/app.esploro`.
- MCP starts from the existing policy store. Default policy is disabled; enabling, grants, listener retry, token replacement, local launch, and activity history are exposed in Settings.

## Theme and native UI

- `theme.rs` maps the Tairiki light/dark tokens onto a Rune palette and `rune-kit` `Kit`, including a SQL syntax theme. `icons.rs` draws vector icons.
- The shell uses a 44px top bar under a transparent macOS title bar with traffic lights centered in the sidebar header, a 260px sidebar, tab strip, 22px status bar, and sidebar/content two-layer surfaces.
- macOS uses system sans and mono families (`system-ui`, `ui-monospace`), half-point hairlines on Retina, and system appearance when the theme is set to System.
- Native patterns include right-click context menus, native warning dialogs for destructive confirms, native scroll bars, a live sidebar search field, a SQL-highlighted WHERE bar with column/operator completion and normalization, a Spotlight-style command palette with keyboard navigation, grouped settings cards with native switches, steppers, and segmented controls, and a self-updater that verifies Developer ID signatures before swapping the app bundle.
- The built-in **Atelier Demo** database (`atelier_demo`) has schemas `shop` and `public` with mock tables, a view, sequence, function, and roles so the app is usable without a database.

## Request lifecycle

The [state machine inventory](docs/state-machines.md) maps user actions, background work, and agent requests to their owners. A profile ID identifies a saved target; a Session ID identifies one live opening of that target.

Desktop actions update `Esploro` state and call `esploro_core` functions. Database operations resolve a Session and borrow a connection from its pool. Schema reads use `SchemaCache` keyed by session, database, and schema; refresh, disconnect, and DDL invalidate affected entries.

MCP runs in the desktop app over HTTP or in a separate process over stdio. Both use the same policy, authorization, execution limits, activity store, and cancellation rules. See the [MCP reference](docs/mcp.md).

## Sessions and pools

`esploro-core` owns Session metadata and driver pools in `AppState`. The default pool limit is four connections per Session; profiles can override it. Disconnect removes the Session from the registry and invalidates its schema cache. Session reuse requires the same serialized saved profile, and profile updates retire cached sessions. Local MCP processes own separate pools.

## Table viewer

The table viewer pages data with LIMIT/OFFSET and a probe row, supports sorting, raw WHERE filters, WHERE autocompletion, cell edits with primary-key or ctid conditions, row selection (Shift range, Cmd toggle) with multi-row delete, and JSON/CSV copy. The grid is virtualized and draws a sticky header, row-number gutter, type badges, enum chips, NULL/boolean/number coloring, and an inline editor.

Drivers return typed cells, clip large values at 256 KiB, and enforce a 32 MiB page payload budget. Those limits apply to table output; drivers can still allocate more memory while fetching. Deep offsets and exact counts can be expensive.

The WHERE bar is a `rune-kit` `CodeEditor` with SQL syntax colors, operator badges, and schema completion (`where_clause.rs`). Applying normalizes unquoted values and unsafe identifiers for the active driver.

## Query editor

One query run is pending per tab. `esploro_core` splits the input on semicolons and executes statements sequentially through the selected driver, stopping at the first error. Results are buffered in memory; table page limits do not bound ad hoc SQL results. Hidden query tabs keep their document and results until closed.

## Data persistence

| Data | Storage |
| --- | --- |
| Connection profiles | `connections.json` in app data |
| Database passwords, commercial license, and HTTP token | macOS Keychain |
| Saved queries | `saved_queries.json` in app data |
| UI preferences | `prefs.json` in app data |
| MCP policy and activity | `mcp_policy.json` and `mcp_activity.json` in app data |
| Open tabs, unsaved edits, and active Session IDs | In memory for the running app |

## Complexity budget

Keep each source file focused on one responsibility. Soft targets:

- **App view modules:** keep each view near 700 lines or less; move formatting, completion, or theme helpers into local modules when they become independently named responsibilities.
- **Core modules:** keep each module near 700 lines or less unless it is a narrow table of cases; split SQL building, row decoding, and driver execution by responsibility.
- **Extracted units:** keep helper modules around 400 lines or less.

These are review guidelines, not a lint gate.
