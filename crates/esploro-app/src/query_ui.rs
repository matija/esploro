use std::borrow::Cow;

use crate::ui::{Ui, ghost_button, primary_button};
use crate::{Esploro, QueryResultView, QueryView};
use rune::tok::type_;
use rune::{Cx, El, Tx, col, el, row, text, text_input};
use rune_kit::{Cell, CodeEditor, Table, TableColumn};

fn query_for(s: &Esploro, tab_id: u64) -> Option<&QueryView> {
    s.tabs
        .iter()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.query())
}

fn query_for_mut(s: &mut Esploro, tab_id: u64) -> Option<&mut QueryView> {
    s.tabs
        .iter_mut()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.query_mut())
}

fn result_for(s: &Esploro, tab_id: u64, index: usize) -> Option<&QueryResultView> {
    query_for(s, tab_id)?.results.get(index)
}

fn result_for_mut(s: &mut Esploro, tab_id: u64, index: usize) -> Option<&mut QueryResultView> {
    query_for_mut(s, tab_id)?.results.get_mut(index)
}

pub fn view(s: &Esploro, ui: &Ui, tab_id: u64, _cx: &mut Cx<Esploro>) -> El {
    let t = &ui.t;
    let Some(query) = query_for(s, tab_id) else {
        return col();
    };

    let mut toolbar = row()
        .key(format!("query-toolbar-{tab_id}"))
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
        .child(
            text(query.title.clone())
                .font(type_::TITLE)
                .color(t.text)
                .truncate(),
        )
        .child(el().grow(1.0));

    let save_name = text_input(&query.name_input, type_::BODY)
        .key(format!("query-name-{tab_id}"))
        .label("Saved query name")
        .placeholder("Query name", t.text_secondary)
        .color(t.text)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .focus_border(ui.accent)
        .w(180.0)
        .on_edit(move |s: &mut Esploro| &mut query_for_mut(s, tab_id).unwrap().name_input);

    toolbar = toolbar
        .child(save_name)
        .child(
            ghost_button(ui, format!("query-save-{tab_id}"), "Save").on_press(
                move |s: &mut Esploro| {
                    let name = query_for(s, tab_id)
                        .map(|q| q.name_input.text.trim().to_string())
                        .unwrap_or_default();
                    let name = if name.is_empty() {
                        "Untitled query".to_string()
                    } else {
                        name
                    };
                    s.save_query(tab_id, name);
                },
            ),
        )
        .child(
            primary_button(
                ui,
                format!("query-run-{tab_id}"),
                if query.running { "Running…" } else { "Run" },
            )
            .on_press(move |s: &mut Esploro| {
                if query_for(s, tab_id).is_some_and(|q| !q.running) {
                    s.run_query(tab_id);
                }
            }),
        );

    let editor = CodeEditor::new(&query.sql)
        .key(format!("query-editor-{tab_id}"))
        .label("SQL editor")
        .language("sql")
        .line_numbers(true)
        .highlight_active_line(true)
        .wrap(s.prefs.editor.word_wrap)
        .height(260.0)
        .on_edit(move |s: &mut Esploro| &mut query_for_mut(s, tab_id).unwrap().sql)
        .on_submit(move |s: &mut Esploro, _tx: &mut Tx| {
            if query_for(s, tab_id).is_some_and(|q| !q.running) {
                s.run_query(tab_id);
            }
        })
        .build(&ui.kit);

    let mut body = col()
        .key(format!("query-body-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.bg)
        .child(toolbar)
        .child(
            el().w_full()
                .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
                .child(editor),
        );

    let status = if query.running {
        Some(("Running query…".to_string(), false))
    } else {
        query.error.as_ref().map(|error| (error.clone(), true))
    };
    if let Some((message, is_error)) = status {
        body = body.child(
            text(message)
                .font(type_::LABEL)
                .color(if is_error {
                    rune::oklch(0.58, 0.19, 25.0)
                } else {
                    t.text_secondary
                })
                .padding(10.0),
        );
    }

    if query.results.is_empty() {
        body = body.child(
            col()
                .key(format!("query-empty-{tab_id}"))
                .grow(1.0)
                .center()
                .child(
                    text("Run a query with ⌘↩ or the Run button.")
                        .font(type_::BODY)
                        .color(t.text_secondary),
                ),
        );
        return body;
    }

    let mut results = col()
        .key(format!("query-results-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .padding(8.0)
        .scroll(rune::ScrollSpec::default());

    for (index, result_view) in query.results.iter().enumerate() {
        let result = &result_view.result;
        let mut header = row()
            .w_full()
            .h(28.0)
            .gap(8.0)
            .center_y()
            .child(
                text(format!("Result {}", index + 1))
                    .font(type_::TITLE)
                    .color(t.text),
            )
            .child(
                text(format!("{} ms", result.execution_ms))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        if let Some(affected) = result.rows_affected {
            header = header.child(
                text(format!("{affected} rows affected"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        if !result.columns.is_empty() {
            header = header.child(
                text(format!("{} rows", result.rows.len()))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        results = results.child(header);

        if let Some(error) = &result.error {
            results = results.child(
                text(error.message.to_string())
                    .font(type_::BODY)
                    .color(rune::oklch(0.58, 0.19, 25.0)),
            );
        }

        if !result.columns.is_empty() {
            let columns: Vec<TableColumn> = result
                .columns
                .iter()
                .enumerate()
                .map(|(i, c)| TableColumn::new(format!("c{i}"), c.name.clone()).width(180.0))
                .collect();
            let row_count = result.rows.len();
            let mut table = Table::new(
                move |s: &Esploro| &result_for(s, tab_id, index).unwrap().table,
                move |s: &mut Esploro| &mut result_for_mut(s, tab_id, index).unwrap().table,
                move |s: &Esploro| {
                    result_for(s, tab_id, index)
                        .map(|r| r.result.rows.len())
                        .unwrap_or(0)
                },
                move |_: &Esploro, i| Cow::Owned(format!("r{index}-{i}")),
            )
            .name(format!("Query result {}", index + 1));
            for column in columns {
                table = table.column(column);
            }
            let table = table
                .cell(move |s: &Esploro, row, col| {
                    let Some(col_index) =
                        col.strip_prefix('c').and_then(|v| v.parse::<usize>().ok())
                    else {
                        return Cell::text("");
                    };
                    let Some(result_view) = result_for(s, tab_id, index) else {
                        return Cell::text("");
                    };
                    let value = result_view
                        .result
                        .rows
                        .get(row)
                        .and_then(|r| r.get(col_index));
                    match value {
                        Some(cell) if cell.is_null() => Cell::text("NULL").mono().muted(),
                        Some(cell) => Cell::text(cell.display()).mono(),
                        None => Cell::text(""),
                    }
                })
                .zebra(true)
                .scroll_wide(true)
                .virtual_columns(true)
                .selectable_cells(true)
                .build(s, &ui.kit)
                .w_full()
                .h((row_count as f32 * 30.0 + 42.0).clamp(140.0, 360.0));

            results = results.child(
                el().key(format!("result-table-wrap-{tab_id}-{index}"))
                    .w_full()
                    .child(table),
            );
        }
    }

    body.child(results)
}
