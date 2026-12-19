# Esploro state machines

Use this map to find what owns a transition, what can interrupt it, and which work can safely be retried. Each row covers a workflow where earlier events change what can happen next. Repeated controls with the same behavior share a row. The map includes existing explicit machines so callers can follow a transition across the webview, Rust and MCP.

## How to change a workflow

Keep decisions at the smallest owner shared by all entry points. Derive a disabled button, tab badge or status label from that decision. Check the same condition when handling shortcuts and commands. Use a typed phase when a resource or result only exists in certain states. Keep independent concerns separate, such as a completed query and its short-lived success indicator.

For asynchronous work, identify the owner before starting. Check what happens if that owner is hidden, closed, replaced or disconnected before completion. Test a late response and a second action while pending. A UI cancellation alone cannot prove that a database operation stopped.

Frontend owners below are components, hooks and modules under [src](../src). Rust paths start at [src-tauri/src](../src-tauri/src). A profile identifies a saved target. A Session is a live opening of that target. A tab can outlive a Session.

The state column names the values that encode each workflow. **Bold types** explicitly name phases, outcomes or reducer events. Other transitions are implicit in the combination of values, callbacks and resource lifetime. TanStack Query already tracks fetch status for cached reads.

## Desktop and workspace

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Process lifetime | `main.rs`, `lib.rs`, `main.tsx` | Launch arguments and runtime handles | Select desktop or stdio on launch. Desktop initializes state, menu, background checks and MCP. Exit stops the listener. |
| Preferences | `settings/preferences.ts`, `AppShell`, `commands/license/ui_preferences.rs` | Cached and hydrated preferences | Bootstrap cached defaults, hydrate normalized native preferences, then mirror changes to the store and document. |
| Appearance and reset | `AppearanceSettings`, `AdvancedSettings` | Preview values and persistence result | Edit and preview values, validate and save, or confirm reset. Failed persistence leaves an error to resolve. |
| Editor and grid defaults | `EditorSettings`, `DataGridSettings`, `store/index.ts` | Store values and mounted consumers | Changes feed editor extensions, grid density, page size and count fetching. |
| Settings navigation | `SettingsView`, `settingsNav.ts`, `AppShell` | Tab title and section lookup | Menu, palette and keyboard paths open or focus Settings. The tab title selects a section with an Appearance fallback. |
| Sidebar | `Sidebar`, `SidebarSection`, `ConnectionList` | Expansion keys, width and drag position | Sections and folders expand or collapse. Dragging resizes within limits. A new-profile request opens the form. |
| Command palette | `CommandPalette` | Open flag, search text and highlight | Open, filter, move the active choice, execute or dismiss. Live object choices depend on available Sessions and cached schema data. |
| Tab lifetime | `store/index.ts`, `AppShell` | Tab IDs, focus and dirty flags | Add or focus, switch, close and select a survivor. React Activity retains query tabs and dirty panels while hidden and suspends their effects. Clean data panels can remount. |
| Close requests | `TabBar`, `closeTabs` | Target IDs and pending decision | Capture one tab, others or tabs to the right. Ask once about dirty targets. Cancel preserves the set. Confirm removes only captured IDs. The close shortcut shares this path. |
| Tab and status indicators | `TabBar`, `AppShell`, `store/index.ts` | Loading, error, dirty and last action | Loading, dirty and error indicators reflect separate facts. Status resolves the active target and reports the latest recorded action. |
| Recent objects | `RecentObjectsSection`, `store/index.ts` | Ordered entries and live Sessions | Promote and deduplicate, keep 50, or clear. Tables and views require their own profile's live Session. Saved SQL opens offline. |
| Confirmation | `ConfirmProvider` | Pending resolver and dialog options | Idle → pending → accepted or declined. Dismissal and teardown decline. A competing request receives false immediately and leaves the first prompt intact. |
| Transient UI | `Toast`, `useMenuDismiss`, `useClampedMenuPosition` | Timers, anchors and dismissal handlers | Notifications expire or dismiss. Context menus open at an anchor, handle a choice or close on dismissal. |

## Profiles, Sessions and discovery

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Profile draft | `ConnectionForm` | Address mode, **`TestState`**, errors and saving flag | Create or edit, select driver and address mode, parse pasted input, validate and save. Test has independent pending, latency and error feedback. |
| Profile storage | `ConnectionList`, `commands/connections.rs` | Profile ID, credential and saved file | Create, duplicate, update or confirm removal. Credentials and profile JSON have separate lifetimes. Editing or deleting retires the old Session. |
| Desktop connection | [sessionRetry.ts](../src/lib/sessionRetry.ts), `activeSessions` | **`Transition`** and active Session map | Explicit open → connecting → active or offline. Concurrent opens share an attempt per profile. Closing blocks new work and drains a pending attempt before disconnect or profile mutation. |
| Session recovery | `withSessionRetry` | **`Transition`**, expected ID and retry count | Only a missing Session that is still current can start recovery. Retry the operation once on the replacement. Failed recovery or a second missing Session clears the stale mapping. Offline actions cannot open a Session. |
| Pool ownership | `ensure_session`, `commands/connections.rs` | Session registry and pool handles | Acquire or reuse a matching profile and pool under a lock. A test connection is temporary. Disconnect removes the Session from the registry. |
| Driver recovery | `commands/data.rs` | Driver, error category and attempt | A retryable PostgreSQL pool operation can retry once. This operates inside a Session, independently of frontend Session replacement. |
| Schema expansion | `SchemaTree`, `SchemaRows`, `store/index.ts` | Expanded keys and query status | Expand a node to request children, then render loading, error, empty or populated rows. Persist up to 200 expansion keys. Disconnect clears that Session's branch. |
| Tree navigation | `SchemaTree`, `SchemaRows` | Search, focus key and menu target | Deferred filtering changes visible rows. Keyboard focus, activation and context actions use node identity across virtualized rows. |
| Schema freshness | `commands/schema.rs`, `commands/data.rs`, `useQueryRun` | Cache keys and refresh scope | Load and cache by Session. Refresh, disconnect and SQL that may change metadata invalidate affected entries. |
| Role lifecycle | `SchemaTree`, `RoleDetailPanel`, `commands/roles.rs` | Dialog fields, dependents and submission status | Create a role, edit attributes or inspect dependents before dropping. Mutations refresh the relevant role data. |
| Membership and grants | `RoleDetailPanel`, `SchemaDetailPanel`, `TablePrivilegesTab` | Pending operations and schema **`PrivsAction`** | Compare with server values, stage or undo a change, apply or discard. Dirty subpanels survive navigation. Applying blocks further edits. |
| Partial privilege results | [privileges.ts](../src/features/roles/privileges.ts), `commands/roles.rs`, `ApplyResultSummary` | Ordered results and remaining operations | Pair each result with the submitted operation by position. Keep failed or unanswered operations for retry. A transport failure leaves the draft intact. |

## SQL, tables and grids

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Draft ownership | [useDraftSession.ts](../src/lib/useDraftSession.ts) | Profile ID, update time and draft presence | Disconnect hides staged rows and privilege changes. Reconnecting to the same profile revision restores them. A different target or revision blocks writes until discard or confirmed close. |
| SQL document | `SqlEditor`, `QueryEditorTab` | CodeMirror state and saved SQL | Initialize CodeMirror, edit, update diagnostics, suspend and restore editor state. Dirty compares the document with the saved baseline. |
| Query target | `setQueryConnection`, `QueryEditorTab` | Profile ID, live Session and loading flag | A profile may be selected while offline. Run requires its live Session. The target stays fixed during execution. |
| Execution | [useQueryRun.ts](../src/features/query-editor/useQueryRun.ts) | **`Run`** and feedback timer | Idle → pending → complete with results or error. Button and shortcut share the per-tab guard. A new run clears prior output. Feedback expiry leaves results intact. |
| Statement sequence | `commands/data/sql_execution.rs` | Statement index and accumulated results | Split on semicolons, execute in order and stop on the first error. Earlier statements may already have taken effect. |
| Result display | `QueryEditorTab`, `ResultGrid` | Results, selection and pane height | Show pending or statement outcomes. Resize and persist pane height. A selection can open copy actions. |
| Save SQL | `QueryEditorTab` | Save dialog, submitted text and current text | Name a new query or update an existing one. The submitted SQL becomes the baseline after success. Later edits remain dirty. |
| Saved query library | `SavedQueriesSection`, `commands/saved_queries.rs` | Rename value, focus and saved query ID | Load, open, rename with commit or cancel, duplicate or remove. Mutations update the persisted collection and refresh the list. |
| Table mode | `TableViewerTab` | Selected view and dirty subpanel | Switch between data and privileges. Either draft marks the tab dirty. A disconnected target blocks database actions. |
| Page request | [useTablePage.ts](../src/features/table-viewer/useTablePage.ts), `table-viewer/api.ts` | Query key, fetch status, abort signal and snapshot | Offline → fetching → data or error. Refresh can show existing rows for the same Session. Request identity includes page size. Cancellation ignores late IPC results. |
| Total and next page | `useTablePage`, `TableViewerFooter`, `commands/data/table_query_execution.rs` | Count preference, count key and probe row | A row probe determines whether more data exists. Optional totals use a separate query keyed by Session, table and predicates, reused across pages. |
| Filter changes | `ColumnFilterPopover`, `MiniSqlEditor`, `TableViewerTab` | Draft input, applied predicates and timer | Edit an operator and value or debounce a raw WHERE draft. Applying or clearing predicates changes the page request. |
| Sorting and paging | `ColumnHeaderCell`, `TableViewerTab`, `TableViewerFooter` | Sort column, direction, page and dirty edits | Cycle sort direction or change page. Navigation that would discard staged edits asks first. |
| Grid viewport | `useVirtualColumns`, `ResultGrid`, `TableViewerTab` | Scroll offsets, measured widths and drag state | Scrolling updates visible rows and columns and aligns headers. Table column dragging saves widths. |
| Selection and copy | `TableViewerTab`, `CellContextMenu`, `GridCopyActions` | Cell, row set, anchor and feedback timer | Select a cell or rows, extend a range, open a menu, copy or dismiss. Selection drives available row actions. |
| Cell editor | `TableViewerTab`, `JsonArrayEditor` | Editor coordinates, draft and validation | Enter, edit, validate and stage, or escape. Scalar editing distinguishes NULL and empty text. Invalid structured values stay editable. |
| Staged rows | `TableViewerTab`, `useTablePage` | Page snapshot, cell edits and duplicate IDs | Editing pins the source page so row indices stay meaningful across refetches. Add or duplicate drafts, undo, discard or save. A staged row stays bound to its original primary key or PostgreSQL row identifier. |
| Applying rows | `TableViewerTab`, `commands/data/row_mutation_execution.rs` | Saving flag, transaction and per-row outcomes | Disable editing while saving. Updates use a transaction. Inserts can succeed individually. Retain unsuccessful drafts and refresh committed rows. |
| SQL preview and deletion | `TableViewerTab`, `commands/data/row_mutations.rs` | Selection, SQL preview and confirmation | Preview changes in a query tab or review a delete before confirming. A cancelled delete leaves rows untouched. |

## Licensing and updates

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Usage and banner | `UsageTypeDialog`, `LicenseBanner`, `commands/license.rs` | Elapsed days, usage choice and dismissal | First launch, elapsed time, declared use and commercial detection determine the prompt and banner. Dismissal lasts for this app run. |
| License validity | `LicenseSettings`, `commands/license/dodo.rs`, `compute_status_pure` | Tier, credential and validation timestamp | Activate, persist, revalidate or deactivate. Cached validation expires after 14 days. Tier controls messaging without gating database features. |
| Activation sheet | `LicenseActivationSheet` | **`Activation`** and request identity | Enter key → submitting → error or success with delayed close. Closing detaches the old request and timer from the next form. |
| Update discovery | `useUpdateChecker`, `useUpdateCheckAction`, `MenuUpdateCheckListener` | Cache age and manual check in flight | Check on startup, at six-hour intervals, on stale focus or manually. Background errors stay quiet. Manual checks surface the outcome. |
| Installation | `UpdateSheet`, `commands/updater.rs` | **`InstallState`** and version | Attach progress listener, download and install, then offer restart. Setup and installation failures allow retry. Reopening the same installed version preserves restart state. |

## Agent access and MCP

Rust owners below are in [mcp](../src-tauri/src/mcp). The [protocol reference](../src-tauri/src/mcp/README.md) defines client behavior and limits.

| Workflow | Owner | State | Transitions and constraints |
| --- | --- | --- | --- |
| Policy | `policy.rs` | Enabled flags, grants and revision | Missing or invalid storage denies access. Migrate older grants with local launch off. Atomic saves advance the revision. |
| MCP settings | `McpSettings` | **`Operation`** and revealed token | Idle → confirming or pending → success or failure. Block conflicting actions during confirmation. Hiding a revealed token clears it. Copy requests current configuration. |
| Listener | `lifecycle.rs` | **`ListenerState`** projected to **`McpStatus`** | Stopped → starting → running or error. Running owns a listener and token. A bind error can retain a token. Credential failure cannot. Retry, policy changes and shutdown replace or stop the listener. |
| Token rotation | `token.rs`, `lifecycle.rs` | Persisted token and listener ownership | Confirm, stop admission and cancel work, persist a new token, then restart if enabled. Failure to persist leaves HTTP stopped. |
| HTTP admission | `server.rs`, `transport.rs` | Socket permit, headers and deadlines | Bound socket → admitted connection → validated request or rejection. Enforce loopback host, origin, bearer, protocol and size constraints. Deadlines and shutdown end connections. |
| Stdio handshake | `stdio.rs` | **`Handshake`** and queue capacity | Start → awaiting initialized notification → ready. A bounded output queue, writer failure, EOF and signals govern shutdown. |
| Local authorization | `local.rs` | Policy revision and active epoch | Require MCP and local launch. A new policy revision cancels old work and releases pools. Recheck the revision before queuing a result. |
| Request ownership | `dispatch.rs` | Caller, ID and cancellation handle | Register a caller and request ID, reject a duplicate in flight, finish or cancel, then release registration. |
| Tool access | `tools.rs` | Policy, permitted IDs and Session | List permitted profiles. Authorize the requested profile before credentials or Session acquisition and recheck before database work. Unavailable IDs share one error. |
| Database admission | `mod.rs`, `tools.rs` | Permits, deadline and typed errors | Acquire one of two slots or return busy. A deadline bounds work. Rust classifies failures by type. Only busy sets the retry hint. Tool errors keep the two fields `error` and `retryable`. |
| Agent SQL | `query.rs` | Transaction and cancellation guards | Validate a read-only statement, execute under driver protections, roll back and release or discard the connection. Cancellation and timeout take separate failure paths. |
| Result bounds | `query.rs`, `inspect.rs` | Output counters and cursor store | Query output stops at 1,000 rows or 1,000,000 payload bytes. Inspection pages use target-bound cursors and a 256,000-byte budget. |
| Activity lifetime | `activity.rs` | **`ActivityStatus`**, attempt lock and generation | Running → succeeded, failed or interrupted. Ownership locks identify abandoned work. Clearing advances the generation so late results cannot restore cleared entries. |
| History storage | `activity.rs`, `McpActivitySettings` | **`StoredHistory`**, pending changes and selection | Keep 20 entries. Events and polling refresh selection. Degraded storage holds pending changes in memory for retry and preserves corrupt files. |

## Verification and limits

Run `npm run verify` for component and store transitions. Run `npm run verify:mcp` for Rust, live database and transport tests and the macOS app build. For editor lifetime changes, switch tabs during a run in the native app, return to the draft, cancel a close, then disconnect and check Run.

Hidden query tabs retain their results in memory until another run or close. Draft retention covers navigation within the running app. It provides no recovery after quitting or crashing. A pinned table page protects local row identity while editing. Other clients can still change those rows in the database.
