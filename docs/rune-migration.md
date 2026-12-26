# Rune migration

Esploro is moving from Tauri 2 + React to a single native Rust binary drawn with
[Rune](https://github.com/anomalyco/rune). The Tauri application under `src/` and
`src-tauri/` stays the shipped app until the Rune build passes signed release checks.

## Layout

| Path | Role |
| --- | --- |
| `crates/esploro-core` | Backend with no Tauri or Rune dependency: profiles, Keychain, drivers and pools, schema cache, data queries and mutations, SQL execution, roles, saved queries, preferences, license, MCP policy/activity/server/stdio |
| `crates/esploro-app` | Rune binary (`esploro`): one owned `Esploro` state, views, headless tests, scene snapshots |
| `src/`, `src-tauri/` | Current Tauri app, kept until cutover |
| `build/mac-app-rune.sh` | Builds and signs `dist/Esploro.app` from the Rune binary |

`Cargo.toml` is the workspace root. `rust-toolchain.toml` pins Rust 1.99.1, the toolchain
Rune requires. Rune dependencies are pinned to one git revision in the workspace
`Cargo.toml`.

## Local development

```sh
make dev
```

This runs `cargo run -p esploro-app`. The sidebar and welcome screen include **Atelier Demo**,
a built-in mock database (`atelier_demo`) with schemas `shop` and `public`. It has tables
`shop.orders` (120 rows), `shop.customers`, `shop.products`, `shop.order_items`,
`shop.categories`, the view `shop.recent_orders`, a sequence, a function, and roles. Clicking
it opens the schema tree and a query tab. Table paging, sorting, WHERE filters, cell edits,
row delete, copy as JSON/CSV, and SQL `SELECT` queries (columns, WHERE, ORDER BY, LIMIT)
work against the mock data. Nothing is written to `connections.json` or Keychain.

```sh
cargo run -p esploro-app
```

Use `ESPLORO_APP_DATA_DIR=/tmp/esploro-dev` to keep saved connections and preferences away
from installed app data.

## Commands

```sh
make dev
cargo test -p esploro-core --lib
cargo test -p esploro-app --lib
cargo run -p esploro-app -- --scene demo --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene dark-demo --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene table --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene filter --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene suggest --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene query --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene form --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene settings --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene table --tree /tmp/esploro-tree.json
```

`ESPLORO_APP_DATA_DIR` points the Rune app at a throwaway app-data directory so tests and
snapshots do not read or write the installed app's data.

The Rune binary also serves local MCP launch: `esploro mcp --stdio`. Desktop HTTP uses the
same loopback endpoint, bearer token, policy, activity store, and cancellation rules as the
Tauri app.

## State and async model

- One owned `Esploro` struct holds shell, connections, session, schema tree, tabs, settings,
  license, MCP, saved queries, demo database, and overlays.
- `theme.rs` maps the Tairiki light/dark tokens from `src/styles/tokens.css` onto a Rune
  palette and `rune-kit` `Kit` (including a SQL syntax theme). `icons.rs` draws the vector
  icons. The shell uses a 44px top bar under a transparent macOS title bar (traffic lights
  centered in the sidebar header), 260px sidebar, tab strip, 22px status bar, and
  sidebar/content two-layer surfaces. macOS uses the system sans and mono families
  (`system-ui`, `ui-monospace`), half-point hairlines on Retina, and system appearance when the
  theme is set to System.
- Native macOS patterns: right-click context menus for connections, tables, views, tabs, and
  grid cells; native warning dialogs for destructive confirmations (in-window fallback when the
  host has no native dialog); native scroll bars; and a live sidebar search field that filters
  connections, schema objects, and saved queries.
- Tabs own their document/result state. Table views own a `GridEditState` keyed per tab;
  query results own a `TableState` per result set.
- Backend work runs on one shared Tokio runtime started with the app. Results apply on the
  UI thread through `AppHandle::update` and a per-tab generation fence drops stale replies.
- Secrets stay in Keychain with the existing `esploro` service and `connection:{id}`
  account. Files keep their existing names and formats in
  `~/Library/Application Support/app.esploro`.
- MCP is started from the existing policy store. Default policy is disabled; enabling,
  grants, listener retry, token replacement, local launch, and activity history are exposed
  in Settings.

## Implemented surfaces

- Sidebar connection list and schema tree with lazy object and column loads.
- Connection form with PostgreSQL/MySQL driver switch, SSL mode cycle, socket, folder,
  Keychain password, test connection, save, delete confirmation.
- Table viewer with server paging, SQL-highlighted WHERE bar, total count, sorting, cell editing
  with primary-key/ctid conditions, delete row confirmation, JSON/CSV row copy, and a custom
  virtualized grid (`grid_ui.rs`) with sticky header, row-number gutter, primary-key icons,
  type badges, NULL/boolean/number coloring, enum chips, selection ring, and inline editor.
- WHERE bar uses `rune-kit` `CodeEditor` with SQL syntax colors, operator badges, and schema
  completion (`where_clause.rs`): columns with type details, WHERE operators (`=`, `LIKE`,
  `ILIKE`, `IS NULL`, `IS NOT NULL`, and friends), and logical keywords; Enter/Tab accepts,
  arrows move, Escape dismisses or clears, and applying normalizes unquoted values and unsafe
  identifiers to valid SQL for the active driver.
- Built-in **Atelier Demo** mock database with mock storefront tables, schema tree data,
  roles, read/write table operations, and a small `SELECT` SQL evaluator.
- Query tabs on `rune-kit` `CodeEditor` with SQL highlighting, line numbers, active line,
  word wrap, save/save-as name, run, and virtualized result grids.
- Roles tab: role list, properties, memberships, privileges, create role, drop role.
- Settings: appearance/theme, editor, data grid, MCP policy and grants, MCP activity,
  license activation/deactivation, about links.
- Native menu items and keyboard shortcuts for new connection, new query, roles, settings,
  command palette, theme toggle.
- Headless tests for connection form, validation, typing, settings navigation and theme,
  table cell editing, query warning, delete confirmation, command palette, toast, demo
  connection/schema/table, demo edits and queries, demo roles, unsupported demo SQL, sidebar
  search filtering, and sidebar/grid context menus.

## Known gaps before replacing Tauri

- Table viewer: insert rows, column filter popovers, copy as JSON/CSV, cell context menu,
  JSON array editor, unsaved-edit pinning across page changes.
- Query editor: schema-aware autocomplete, diagnostics line fills, find bar, fold gutter,
  persisted result split height.
- Roles: alter role, membership changes, privilege editing, virtualized role pickers,
  table/schema privilege views.
- Settings: license usage dialog dismissal persistence, updater sheet and install flow.
- Migration of browser `localStorage` UI state (theme, sidebar width, expanded nodes,
  recent objects, column widths, result height) into `prefs.json` or app state.
- Full port of the Vitest suites to headless Rune tests and accessibility assertions.
- Packaging: verify the script output on signed Intel and Apple Silicon builds, notarize,
  and validate an update from the last Tauri release.
