# Measurement protocol

A perf change is only worth keeping if it moved a number. This is the protocol for producing that number: which four interactions to time, what to time them with, and where to write the result down.

It assumes the fixtures from [README.md](README.md) are loaded. Every interaction below names the fixture it runs against, and every one is chosen because it is slow enough on those fixtures to be readable without a stopwatch.

## Before you record anything

- **Run the app in release mode** for release numbers (`cargo run --release -p esploro-app`). Dev builds are only comparable to other dev builds. Use `ESPLORO_APP_DATA_DIR=/tmp/esploro-bench` to keep saved state separate.
- **Pin the settings that change the shape of the work.** Defaults are row density `compact`, page size `200`, show total count `on` (see `crates/esploro-core/src/license/ui_preferences.rs`). Note any deviation; a page size of 500 is a different measurement.
- **Warm the connection.** The first query on a fresh session pays for pool setup and server cold caches. Open the table, close the tab, then start measuring.
- **Quiet the machine.** No builds, no Docker image pulls, no Time Machine.
- **Take five runs, report the median.** Discard the first. Record the spread if runs disagree by more than ~20%.

## The two instruments

### `execution_ms` — server-side query time

Every query result carries `execution_ms`: a wall clock around the driver call, starting immediately before the client query and ending immediately after (`crates/esploro-core/src/data/table_query_execution.rs`). It includes query planning and execution on the server plus wire time for rows, and excludes:

- acquiring a pooled connection
- decoding rows into `CellValue`s
- the count query, a separate round trip with its own timing
- Rune layout and paint work

Read it off the UI:

| Surface | Where |
| --- | --- |
| Table viewer footer | `… ms` beside the row range (`crates/esploro-app/src/table_ui.rs`) |
| Status bar, right side | Last action's duration (`crates/esploro-app/src/ui.rs`) |
| Query editor | Per-result timing in each result header (`crates/esploro-app/src/query_ui.rs`) |

`execution_ms` is the denominator for every UI perf claim. If the server takes 900 ms and the interaction takes 950 ms, there is little in the UI to fix.

### Frame and wall timing — everything else

Rune prints frame timings for headless and windowed runs (`frame cpu mean/p50/p95`, layout nodes, glyphs). For repeatable static frames use the snapshot scenes:

```sh
cargo run --release -p esploro-app -- --scene table --snap /tmp/esploro.png
```

For interactive work, use macOS Instruments (Time Profiler or Animation Hitches) or record the screen and measure the interval from the input event to the last painted frame. Keep the interaction single: open the table, perform one action, stop.

```
ui_ms = wall_ms − execution_ms
```

`ui_ms` is the number a UI perf task has to move. Record all three so a regression in the wrong column is obvious.

## The four interactions

### 1. First page paint

**Fixture:** `bench.wide` (128 columns × 50,000 rows).
**Setup:** connection open, schema tree expanded to the table, no tab for it open.
**Start:** the click on `wide` in the schema tree.
**Stop:** the first frame showing rendered cells, not the loading state.

This covers column metadata fetch, the data query, row decode, column sizing, and the first virtualized render of a grid too wide to fit. With no filters the count takes the `reltuples` fast path (`crates/esploro-core/src/data/table_query_execution.rs`). If the footer's total arrives visibly later than the rows, record that separately.

### 2. Page change

**Fixture:** `bench.tall` (10,000,000 rows), sitting on page 0.
**Setup:** table open, first page painted, no sort, no filters.
**Start:** click *Next →* in the footer.
**Stop:** the frame showing the new page's rows.

Usually cheap on the server (`LIMIT 200 OFFSET 200`), so it is sensitive to UI cost. A page change spending more than tens of milliseconds in `ui_ms` is doing work it should not.

### 3. Deep-page jump

**Fixture:** `bench.tall`.
**Setup / start / stop:** as above.

The grid pages with `LIMIT … OFFSET …` (`crates/esploro-core/src/data/table_queries.rs`), and server cost grows with offset. Reach a deep page through the UI (sort descending and take a late page), and also run the equivalent SQL through the query editor to isolate database cost:

```sql
SELECT * FROM bench.tall ORDER BY id ASC LIMIT 200 OFFSET 8000000;
```

Record both numbers when they differ; this keeps anyone from "optimising" an offset scan in the UI.

### 4. Node expand

**Fixture:** `bench_many` (2,000 tables + 1,000 views + 500 sequences).
**Setup:** schema tree showing `bench_many`, collapsed.
**Start:** click the disclosure triangle.
**Stop:** the frame showing expanded children.

The tree loads lazily and caches results, so record these separately:

| Case | What it costs |
| --- | --- |
| First expand of `bench_many` | `list_objects` over 3,500 objects, plus render |
| Re-expand after collapse | Render only — cache hit |
| First expand of one table | `list_columns` for that table |

`list_objects` has no `execution_ms`; leave that column empty and record wall time.

## Results table

Copy this into the perf task before touching code, fill the *before* rows, then fill *after* rows from an otherwise identical run on the same machine and session.

**Environment**

| | |
| --- | --- |
| Date | |
| Machine / OS | |
| Build | `cargo run --release -p esploro-app` @ `<commit>` |
| Engine | PostgreSQL 16 in Docker / … |
| Fixture sizes | defaults / … |
| Page size, density, total count | 200, compact, on |

**Measurements** — median of 5, first run discarded, all values in ms.

| # | Interaction | Fixture | `execution_ms` | Wall | `ui_ms` |
| --- | --- | --- | --- | --- | --- |
| 1 | First page paint | `bench.wide` | | | |
| 2 | Page change (0 → 1) | `bench.tall` | | | |
| 3 | Deep-page jump (offset 8M) | `bench.tall` | | | |
| 3b | Same offset, query editor only | `bench.tall` | | — | — |
| 4a | Node expand, first | `bench_many` | — | | |
| 4b | Node expand, cached | `bench_many` | — | | |
| 4c | Column expand, first | `bench_many` | — | | |

Duplicate the block for *after*, and add a one-line verdict per row: what moved, what did not, and whether anything got worse.
