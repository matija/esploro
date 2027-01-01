use crate::grid_ui;
use crate::icons::{Icon, icon_el};
use crate::theme;
use crate::ui::{Ui, ghost_button, run_button};
use crate::{Esploro, GridTarget, QueryView};
use rune::{Align, Color, Cx, El, Tx, col, el, row, text, text_input};
use rune_kit::{CodeEditor, ScrollBar};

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

pub fn view(s: &Esploro, ui: &Ui, tab_id: u64, cx: &mut Cx<Esploro>) -> El {
    let p = ui.p;
    let Some(query) = query_for(s, tab_id) else {
        return col();
    };

    let save_name = text_input(&query.name_input, theme::body())
        .key(format!("query-name-{tab_id}"))
        .label("Saved query name")
        .placeholder("Query name", p.text_tertiary)
        .align_y(Align::Center)
        .color(p.text)
        .h(32.0)
        .px(12.0)
        .radius(8.0)
        .fill(p.control)
        .border(1.0, Color::TRANSPARENT)
        .focus_border(p.accent)
        .w(180.0)
        .on_edit(move |s: &mut Esploro| &mut query_for_mut(s, tab_id).unwrap().name_input);

    let toolbar = crate::ui::workspace_toolbar(ui, format!("query-toolbar-{tab_id}"))
        .child(icon_el(Icon::Terminal, 16.0, p.text_secondary))
        .child(
            text(query.title.clone())
                .shrink()
                .help(query.title.clone())
                .font(theme::title())
                .color(p.text)
                .truncate(),
        )
        .child(el().grow(1.0))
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
            run_button(ui, format!("query-run-{tab_id}"), query.running).on_press(
                move |s: &mut Esploro| {
                    if query_for(s, tab_id).is_some_and(|q| !q.running) {
                        s.run_query(tab_id);
                    }
                },
            ),
        );

    let editor = CodeEditor::new(&query.sql)
        .key(format!("query-editor-{tab_id}"))
        .label("SQL editor")
        .language("sql")
        .syntax_theme(theme::syntax(ui.dark))
        .line_numbers(true)
        .highlight_active_line(true)
        .wrap(s.prefs.editor.word_wrap)
        .height((cx.window_size().1 * 0.32).clamp(160.0, 240.0))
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
        .fill(p.bg)
        .child(toolbar)
        .child(
            col()
                .key(format!("query-editor-wrap-{tab_id}"))
                .w_full()
                .fill(p.bg)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.separator)
                .child(editor),
        );

    if query.running {
        body = body.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(6.0)
                .center_y()
                .child(icon_el(Icon::Refresh, 12.0, p.accent))
                .child(
                    text("Running query…")
                        .font(theme::label())
                        .color(p.text_secondary),
                ),
        );
    } else if let Some(error) = &query.error {
        body = body.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .child(icon_el(Icon::X, 13.0, p.danger))
                .child(
                    text(error.clone())
                        .font(theme::mono(12.0))
                        .color(p.danger)
                        .wrap()
                        .grow(1.0),
                ),
        );
    }

    if query.results.is_empty() {
        if !query.running && query.error.is_none() {
            body = body.child(
                col()
                    .key(format!("query-empty-{tab_id}"))
                    .w_full()
                    .grow(1.0)
                    .center()
                    .gap(6.0)
                    .child(icon_el(Icon::Terminal, 26.0, p.text_tertiary))
                    .child(
                        text("Run a query with ⌘↩ or the Run button")
                            .font(theme::body())
                            .color(p.text_secondary),
                    ),
            );
        }
        return body;
    }

    let mut results = col()
        .key(format!("query-results-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default());

    for (index, result_view) in query.results.iter().enumerate() {
        let result = &result_view.result;
        let mut header = row()
            .w_full()
            .h(40.0)
            .px(16.0)
            .gap(8.0)
            .border_sides([0.0, 0.0, ui.hair, 0.0], p.separator)
            .center_y()
            .child(
                text(format!("Result {}", index + 1))
                    .font(theme::title())
                    .color(p.text),
            )
            .child(
                text(format!("{} ms", result.execution_ms))
                    .font(theme::label())
                    .color(p.text_tertiary),
            );
        if let Some(affected) = result.rows_affected {
            header = header.child(
                text(format!("{affected} rows affected"))
                    .font(theme::label())
                    .color(p.text_secondary),
            );
        }
        if !result.columns.is_empty() {
            header = header.child(
                text(format!("{} rows", result.rows.len()))
                    .font(theme::label())
                    .color(p.text)
                    .px(6.0)
                    .py(4.0)
                    .radius(4.0)
                    .fill(p.control),
            );
        }
        results = results.child(header);

        if let Some(error) = &result.error {
            results = results.child(
                row()
                    .w_full()
                    .padding(12.0)
                    .gap(8.0)
                    .radius(8.0)
                    .fill(p.danger.alpha(0.08))
                    .border(1.0, p.danger.alpha(0.3))
                    .child(icon_el(Icon::X, 14.0, p.danger))
                    .child(
                        text(error.message.clone())
                            .font(theme::mono(12.0))
                            .color(p.danger)
                            .wrap()
                            .grow(1.0),
                    ),
            );
        }

        if !result.columns.is_empty() {
            let height =
                (result.rows.len() as f32 * grid_ui::ROW_H + grid_ui::HEAD_H).clamp(120.0, 380.0);
            let prefix = format!("result-{tab_id}-{index}");
            results = results.child(
                col()
                    .key(format!("result-table-wrap-{tab_id}-{index}"))
                    .w_full()
                    .h(height)
                    .clip_soft(0.0)
                    .child(grid_ui::view(
                        s,
                        ui,
                        GridTarget::Result(tab_id, index),
                        &prefix,
                    )),
            );
        }
    }

    body.child(results.scroll_bar(&ui.kit))
}
