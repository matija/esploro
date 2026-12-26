# Esploro Architecture

## Overview

Esploro is a native macOS database client built with Tauri 2 (Rust backend + React frontend). It connects to PostgreSQL and MySQL/MariaDB databases, provides a table browser, and a multi-statement SQL editor.

---

## Rune migration

A native Rune migration lives in `crates/esploro-core` (shared backend without Tauri or Rune) and `crates/esploro-app` (Rune UI and binary). The Tauri app remains the shipped app until signed Rune release checks pass. See [docs/rune-migration.md](docs/rune-migration.md) for layout, commands, and remaining parity gaps.

---

## Stack

| Layer | Technology |
|---|---|
| Desktop shell | Tauri 2 |
| Backend | Rust, Tokio async runtime |
| PostgreSQL driver | tokio-postgres 0.7 + deadpool-postgres 0.12 |
| MySQL driver | mysql_async 0.34 (built-in pool) |
| Frontend | React 19 + TypeScript |
| State management | Zustand (ephemeral + localStorage persistence) |
| Data fetching | TanStack Query v5 |
| UI | Tailwind CSS + shadcn/ui |
| Virtualized grids | @tanstack/react-virtual |
| Build tool | Vite + tsc |

---

## Directory Structure

```
esploro/
├── src/                        # React frontend
│   ├── components/             # Shared UI components
│   ├── features/               # Feature modules
│   │   ├── connections/        # Connection management
│   │   ├── table-viewer/       # Table data browser
│   │   ├── query-editor/       # SQL editor + results
│   │   └── schema/             # Object explorer
│   ├── store/                  # Zustand store
│   └── main.tsx                # React Query setup, entry point
└── src-tauri/
    ├── src/
    │   ├── lib.rs              # AppState, session map, command registration
    │   ├── mcp/                # MCP policy, transports, tools and history
    │   └── commands/
    │       ├── connections.rs  # Connect / disconnect / pool lifecycle
    │       ├── schema.rs       # DB introspection
    │       ├── data.rs         # Table queries + free-form SQL execution
    │       ├── saved_queries.rs
    │       └── license.rs
    └── tauri.conf.json
```

---

## Complexity Budget

Large files are treated as a maintenance risk, not just a style issue. Keep each
source file focused on one responsibility, and split it once a second clear
responsibility appears (for example, command dispatch vs. SQL construction vs.
row decoding).

Soft line-count targets:

- **Frontend feature components:** keep the exported tab/page component near 500
  lines or less; move data loading, grid rendering, editing, toolbar/filter
  state, and formatting helpers into local hooks or child components when they
  become independently named responsibilities.
- **Rust command files:** keep the exported command module near 700 lines or
  less; move SQL builders, type/value mapping, row decoding, and backend-specific
  execution helpers into private submodules.
- **Extracted units:** keep helper modules around 400 lines or less unless they
  are a narrow table of cases. If an extracted file starts mixing orchestration,
  SQL construction, and decoding, split it again by responsibility.

These are review guidelines, not a lint gate. Exceeding a target is acceptable
when the file still has one coherent job, but a new feature should not make an
already-large file larger without either extracting a named responsibility or
recording why the split would be premature.

---

## Request lifecycle

The [state machine inventory](docs/state-machines.md) maps user actions, background work and agent requests to their owners. A profile ID identifies a saved target. A Session ID identifies one live opening of that target.

Desktop requests go through feature APIs, the generated Tauri bindings and Rust command handlers. Database commands resolve a Session and borrow a connection from its pool. The webview receives serialized results over IPC. TanStack Query owns reusable reads. A Query editor owns the result of its own SQL run.

MCP runs in the desktop app over HTTP or in a separate process over stdio. Both use the same tool authorization and execution limits. See the [MCP reference](src-tauri/src/mcp/README.md) for the policy, transports, error contract and cancellation behavior.

## Sessions and pools

The desktop store maps profile IDs to live Session IDs. Opening and closing are serialized per profile in `src/lib/sessionRetry.ts`. Work requires an active Session. A missing Session can trigger one recovery attempt if the mapping is still current.

Rust keeps Session metadata and driver pools in `AppState`. The default pool limit is four connections per Session. Profiles can override it. Disconnect removes the Session from the registry and invalidates its schema cache. Local MCP processes own separate pools.

## Table viewer

`useTablePage` keys reads by Session and page request, including predicates, sort, page and page size. The optional count has a separate 60-second freshness window and can be reused across pages. Editing pins the source page while changes are pending.

The drivers fetch a page plus a probe row using LIMIT and OFFSET. Rust returns typed cells, clips large values at 256 KiB and uses a 32 MiB page payload budget. These limits apply to table output. The driver can still allocate more memory while fetching. Deep offsets and exact counts can be expensive.

## Query editor

`useQueryRun` manages one pending run per tab. Rust splits the input on semicolons and executes sequentially through the selected driver. The splitter does not parse quoted semicolons. Each result includes timing and any statement error. Execution stops at the first error.

Results are buffered before IPC transfer. The table page limits do not bound ad hoc SQL results. Both grids virtualize visible rows and columns. Hidden query tabs keep their document and results in memory until replaced or closed.

## Data persistence

| Data | Storage |
| --- | --- |
| Connection profiles | `connections.json` in app data |
| Database passwords, commercial license and HTTP token | macOS Keychain |
| Saved queries | `saved_queries.json` in app data |
| UI preferences | `prefs.json` in app data and a local bootstrap cache |
| Sidebar width, theme, expanded nodes and Recent objects | Zustand persistence in localStorage |
| Column widths and query result height | localStorage |
| MCP policy and activity | `mcp_policy.json` and `mcp_activity.json` in app data |
| Open tabs, unsaved edits and active Session IDs | In memory for the running app |
