# Esploro state machines

Use this map to find what owns a transition, what can interrupt it, and which work can be retried. A profile ID identifies a saved target. A Session ID identifies one live opening of that target. A tab can outlive a Session.

## How to change a workflow

Keep decisions at the smallest owner shared by all entry points. Derive a disabled control, tab badge, or status label from that decision. Check the same condition in keyboard shortcuts and commands. Use a typed phase when a resource or result only exists in certain states. Keep independent concerns separate, such as a completed query and its short-lived success indicator.

For asynchronous work, identify the owner before starting. Check what happens if that owner is hidden, closed, replaced, or disconnected before completion. Test a late response and a second action while pending. A UI cancellation alone cannot prove a database operation stopped.

## Desktop shell, tabs, and overlays

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Process lifetime | `crates/esploro-app/src/main.rs`, `lib.rs` | Launch arguments and runtime handles | Select desktop or `mcp --stdio` on launch. Desktop initializes state, menu, background work, and MCP. Exit stops the listener. |
| Appearance | `settings_ui.rs`, `ui.rs` | Theme preference and dark flag | Theme choices update preferences; System follows the OS appearance. Settings confirmations use native dialogs when available. |
| Sidebar | `ui.rs` | Sidebar visibility, search text, expanded nodes | Filtering hides non-matching connections, schema objects, and saved queries. Expanding a node loads its children. |
| Command palette | `ui.rs` | Open flag and search text | Open with ⌘K, filter commands, execute or dismiss. |
| Tab lifetime | `lib.rs`, `ui.rs` | Tab IDs and active index | Add or focus, switch, close, close others, select a survivor; closing the last tab opens Welcome. Hidden tabs retain their document and results. |
| Overlays | `ui.rs` | Form, confirm, toast, context menu | A modal or yes/no dialog blocks background input until resolved. Toasts dismiss on press. Context menus resolve a pick or dismiss. |
| Notices | `lib.rs`, `ui.rs` | Toast message and error flag | Success and error notices replace each other and can be dismissed. |
| Self-update | `update.rs`, `lib.rs`, `ui.rs` | Available version, installing flag, checking flag | Check GitHub latest release once a day or manually; silent unless a version is found. Install downloads the arch zip, verifies codesign and version, swaps the app bundle, then relaunches. Failed swaps restore the old bundle and show an error. |

## Profiles, Sessions, and schema

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Profile form | `connections_ui.rs`, `lib.rs` | Form fields, driver, SSL mode, testing and saving flags | Create or edit, test, save, or cancel. Testing and saving block concurrent actions. Validation errors remain on the form. |
| Profile storage | `connections.rs`, `lib.rs` | Profile ID, Keychain password, saved file | Create, update, or confirm removal. Deleting a profile removes its Keychain credential and retires the Session. |
| Desktop connection | `connections.rs`, `lib.rs` | Session ID, connection/profile identity, schema tree | Connect or disconnect. One live Session per profile revision; disconnect clears the Session and tree. |
| Pool ownership | `connections.rs` | Session registry and pool handles | Acquire or reuse a matching profile and pool under a lock. Disconnect removes the Session from the registry and invalidates schema cache. |
| Schema expansion | `lib.rs`, `ui.rs` | Expanded keys, loading keys, cached objects and columns | Expand a node to load children lazily; render loading, error, empty, or populated rows. Refresh reloads the tree. |
| Schema freshness | `schema.rs`, `data.rs` | Cache keys and refresh scope | Cache by Session, database, and schema. Refresh, disconnect, and DDL invalidate affected entries. |
| Roles | `roles_ui.rs`, `roles.rs` | Selected role, loading, error, create form | List and select roles; load properties, memberships, and privileges; create or confirm drop. Mutations refresh role data. |

## Tables, SQL, and WHERE filters

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Table paging | `table_ui.rs`, `lib.rs`, `data.rs` | Page, request generation, loading, error, data, count | Previous/next and refresh request a page; stale replies are dropped by generation fence. Page size comes from preferences. |
| Table sort | `table_ui.rs`, `lib.rs` | Sort column and direction | Header click cycles sort; page resets and data reloads. |
| WHERE filter | `table_ui.rs`, `where_clause.rs` | Input text, caret, focus, pick index, dismissed flag, applied WHERE | Highlight operators; complete columns, operators, and logical keywords; preview suggests; Enter applies or accepts; Escape dismisses or clears. Applied WHERE is normalized and stored separately from the draft input. |
| Cell editing | `grid_ui.rs`, `lib.rs` | Selected cell/row, editing pair, editor text | Select, begin edit, commit or cancel. Edits use primary-key or ctid conditions and reload on success. Delete row requires confirmation. |
| Row selection | `grid_ui.rs`, `table_ui.rs`, `lib.rs` | Selected row set, anchor, selection action bar | Gutter click selects one row; Shift extends a range; Cmd toggles. Cell clicks clear row selection. Delete selected confirms once and deletes every selected row. Selections reset on data reload. |
| Row copy | `table_ui.rs`, `grid_ui.rs` | Selected row | Copy row as JSON or CSV, or copy a cell value. |
| Query run | `query_ui.rs`, `lib.rs`, `data.rs` | Query text, running flag, results, error, per-tab generation | One run pending per tab. Statements execute sequentially and stop at the first error. Late replies are dropped. |
| Saved queries | `query_ui.rs`, `saved_queries.rs` | Name input and saved list | Save or save-as by name; delete requires confirmation and refreshes the sidebar list. |
| License activation | `settings_ui.rs`, `license.rs`, `dodo.rs` | Key input, busy flags, cached license status | Activate stores validation in Keychain; failure keeps an error. Background revalidation refreshes or clears the cached license. Offline grace expires after 14 days. |
| MCP policy | `settings_ui.rs`, `mcp/lifecycle.rs` | Policy, listener status, token, grants | Enable, disable, retry, grant changes, and confirm token replacement. Revocation and replacement cancel MCP work. |
| MCP activity | `settings_ui.rs`, `mcp/activity.rs` | History, degraded storage flag | Show or clear the latest 20 attempts; retry storage after a failure. |
| Demo database | `demo.rs` | Mock schemas, tables, roles, pending edits | Demo uses the same UI paths as a live connection without writing app data or Keychain. |

## MCP transports

Backend owners live in `crates/esploro-core/src/mcp`. The [protocol reference](mcp.md) defines client behavior and limits.

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| MCP lifecycle | `mcp/lifecycle.rs`, `mcp/server.rs` | Enabled flag, listener binding, token state | Disabled does not bind. Enable binds port 19482; disable cancels work and releases the port. Retry after a port or Keychain conflict. |
| MCP authorization | `mcp/dispatch.rs`, `mcp/tools.rs` | Policy revision, grants, Session registry | Denied and unknown IDs return the same error before credentials or database work. Grant changes cancel work. |
| Query admission | `mcp/query.rs`, `mcp/mod.rs` | Two execution slots, deadline, cancellation signal | Accepted work has a 30-second deadline; a third concurrent request gets a retryable busy error. Cancellation and revocation stop work. |
| Streamable HTTP | `mcp/server.rs`, `mcp/transport.rs` | Socket admission, headers/body deadlines, keep-alive | Requires loopback Host, bearer token, negotiated protocol version; token replacement rejects the old token on new and existing connections. |
| Stdio | `mcp/stdio.rs` | Window/policy revision, child process | One JSON-RPC message per line; policy changes cancel active work. Child uses saved profiles and its own pools. |

## Verification

Run `make verify` for formatting, Clippy, and Rust unit/headless tests. Run `npm run verify:mcp` for live database and transport acceptance plus the macOS app build. For table viewer changes, exercise the demo connection, edit and cancel cells, filter, sort, and page; for MCP changes, also run the manual release checks in the [development guide](development.md).
