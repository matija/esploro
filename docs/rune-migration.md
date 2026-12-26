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

## Commands

```sh
cargo test -p esploro-core --lib
cargo test -p esploro-app --lib
cargo run -p esploro-app
cargo run -p esploro-app -- --scene table --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene query --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene form --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene settings --snap /tmp/esploro.png
cargo run -p esploro-app -- --scene table --tree /tmp/esploro-tree.json
ESPLORO_APP_DATA_DIR=/tmp/esploro-dev cargo run -p esploro-app
```

`ESPLORO_APP_DATA_DIR` points the Rune app at a throwaway app-data directory so tests and
snapshots do not read or write the installed app's data.

The Rune binary also serves local MCP launch: `esploro mcp --stdio`. Desktop HTTP uses the
same loopback endpoint, bearer token, policy, activity store, and cancellation rules as the
Tauri app.

## State and async model

- One owned `Esploro` struct holds shell, connections, session, schema tree, tabs, settings,
  license, MCP, saved queries, and overlays.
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
- Table viewer with server paging, WHERE filter input, total count, sorting, cell editing
  with primary-key/ctid conditions, delete row confirmation, JSON/CSV row copy, and a
  horizontally scrollable virtualized grid (`rune-kit` `EditableGrid`).
- Query tabs on `rune-kit` `CodeEditor` with SQL highlighting, line numbers, active line,
  word wrap, save/save-as name, run, and virtualized result grids.
- Roles tab: role list, properties, memberships, privileges, create role, drop role.
- Settings: appearance/theme, editor, data grid, MCP policy and grants, MCP activity,
  license activation/deactivation, about links.
- Native menu items and keyboard shortcuts for new connection, new query, roles, settings,
  command palette, theme toggle.
- Headless tests for connection form, validation, typing, settings navigation and theme,
  table cell editing, query warning, delete confirmation, command palette, and toast.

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
