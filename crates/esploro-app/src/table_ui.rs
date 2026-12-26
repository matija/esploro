use crate::grid_ui;
use crate::icons::{Icon, icon_el};
use crate::theme;
use crate::ui::{Ui, ghost_button, icon_button};
use crate::{Confirm, ConfirmAction, Esploro, GridTarget, TableView};
use rune::{Color, Cx, El, Tx, col, el, row, text, text_input};

fn table_for(s: &Esploro, tab_id: u64) -> Option<&TableView> {
    s.tabs
        .iter()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.table())
}

fn table_for_mut(s: &mut Esploro, tab_id: u64) -> Option<&mut TableView> {
    s.tabs
        .iter_mut()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.table_mut())
}

pub fn view(s: &Esploro, ui: &Ui, tab_id: u64, _cx: &mut Cx<Esploro>) -> El {
    let p = ui.p;
    let Some(view) = table_for(s, tab_id) else {
        return col();
    };

    let mut toolbar = row()
        .key(format!("table-toolbar-{tab_id}"))
        .w_full()
        .h(42.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(p.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.separator)
        .child(icon_el(Icon::Table, 14.0, p.string))
        .child(
            row()
                .gap(0.0)
                .center_y()
                .child(
                    text(format!("{}.", view.schema))
                        .font(theme::body())
                        .color(p.text_secondary),
                )
                .child(text(view.table.clone()).font(theme::title()).color(p.text)),
        );

    let where_input = text_input(&view.where_input, theme::body())
        .key(format!("table-where-{tab_id}"))
        .label("Filter with WHERE")
        .placeholder("WHERE …", p.text_tertiary)
        .color(p.text)
        .h(26.0)
        .px(8.0)
        .radius(5.0)
        .fill(p.control)
        .border(1.0, Color::TRANSPARENT)
        .focus_border(p.accent.alpha(0.4))
        .w(240.0)
        .on_edit(move |s: &mut Esploro| &mut table_for_mut(s, tab_id).unwrap().where_input)
        .on_submit(move |s: &mut Esploro, _tx: &mut Tx| s.apply_table_where(tab_id));

    let run_button = el()
        .key(format!("table-apply-where-{tab_id}"))
        .role("button")
        .label("Apply WHERE and run query")
        .focusable(true)
        .press_on_return()
        .cursor(rune::Cursor::Pointer)
        .h(26.0)
        .px(10.0)
        .gap(5.0)
        .center_y()
        .radius(5.0)
        .fill(p.success.alpha(0.16))
        .border(1.0, p.success.alpha(0.4))
        .hover_fill(p.success.alpha(0.24))
        .on_press(move |s: &mut Esploro| s.apply_table_where(tab_id))
        .child(icon_el(Icon::Play, 11.0, p.success))
        .child(text("Run").font(theme::label()).color(p.success));

    toolbar = toolbar
        .child(where_input)
        .child(run_button)
        .child(el().grow(1.0));

    if view.loading {
        toolbar = toolbar.child(
            text("Loading…")
                .font(theme::label())
                .color(p.text_secondary),
        );
    }

    if let Some(session) = &s.session {
        toolbar = toolbar
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.success))
            .child(
                text(session.label.clone())
                    .font(theme::label())
                    .color(p.text_secondary),
            );
    }
    toolbar = toolbar.child(
        icon_button(
            ui,
            format!("table-refresh-{tab_id}"),
            "Refresh",
            Icon::Refresh,
        )
        .on_press(move |s: &mut Esploro| s.load_table(tab_id)),
    );

    let mut body = col()
        .key(format!("table-body-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(p.bg);

    if !view.raw_where.trim().is_empty() {
        let raw = view.raw_where.clone();
        body = body.child(
            row()
                .w_full()
                .px(12.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .fill(p.accent.alpha(0.06))
                .border_sides([0.0, 0.0, 1.0, 0.0], p.separator)
                .child(
                    row()
                        .h(22.0)
                        .px(8.0)
                        .gap(5.0)
                        .center_y()
                        .radius(11.0)
                        .fill(p.accent.alpha(0.12))
                        .child(text("WHERE").font(theme::label()).color(p.accent))
                        .child(
                            text(raw.clone())
                                .font(theme::mono(11.0))
                                .color(p.accent)
                                .truncate(),
                        )
                        .child(
                            el().size(14.0, 14.0)
                                .center()
                                .radius(7.0)
                                .hover_fill(p.accent.alpha(0.2))
                                .on_press(move |s: &mut Esploro| {
                                    if let Some(v) = table_for_mut(s, tab_id) {
                                        v.raw_where.clear();
                                        v.where_input.replace_text("");
                                        v.page = 0;
                                    }
                                    s.load_table(tab_id);
                                })
                                .child(icon_el(Icon::X, 9.0, p.accent)),
                        ),
                )
                .child(el().grow(1.0))
                .child(
                    text("Filter applied")
                        .font(theme::label())
                        .color(p.text_tertiary),
                ),
        );
    }

    if let Some(error) = &view.error {
        body = body.child(
            col()
                .key(format!("table-error-{tab_id}"))
                .w_full()
                .gap(6.0)
                .padding(16.0)
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(icon_el(Icon::X, 14.0, p.danger))
                        .child(text("Query failed").font(theme::title()).color(p.text)),
                )
                .child(
                    text(error.clone())
                        .font(theme::mono(12.0))
                        .color(p.danger)
                        .wrap(),
                ),
        );
    }

    if let Some(data) = &view.data {
        if data.columns.is_empty() {
            body = body.child(empty_state(
                ui,
                Icon::Grid,
                "No columns returned",
                "This query returned no columns.",
            ));
        } else {
            let prefix = view.key.clone();
            body = body.child(grid_ui::view(s, ui, GridTarget::Table(tab_id), &prefix));

            let start = view.page * view.page_size + 1;
            let end = view.page * view.page_size + data.rows.len() as u32;
            let total = view
                .count
                .as_ref()
                .map(|c| format!("{}{}", c.count, if c.is_estimate { " (est.)" } else { "" }))
                .unwrap_or_else(|| format!("{}+", end));
            let mut footer = row()
                .key(format!("table-footer-{tab_id}"))
                .w_full()
                .h(32.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .fill(p.bg)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.separator)
                .child(
                    text(format!(
                        "Showing {}–{} of {} rows · {} ms",
                        if data.rows.is_empty() { 0 } else { start },
                        if data.rows.is_empty() { 0 } else { end },
                        total,
                        data.execution_ms
                    ))
                    .font(theme::label())
                    .color(p.text_secondary),
                )
                .child(el().grow(1.0));

            if let Some(row_index) = view.selected_row {
                footer = footer
                    .child(
                        ghost_button(ui, format!("table-copy-json-{tab_id}"), "Copy JSON")
                            .on_press(move |s: &mut Esploro, tx: &mut Tx| {
                                if let Some(view) = table_for(s, tab_id)
                                    && let Some(text) = row_json(view, row_index)
                                {
                                    tx.copy(text);
                                    s.toast("Row copied as JSON", false);
                                }
                            }),
                    )
                    .child(
                        ghost_button(ui, format!("table-copy-csv-{tab_id}"), "Copy CSV").on_press(
                            move |s: &mut Esploro, tx: &mut Tx| {
                                if let Some(view) = table_for(s, tab_id)
                                    && let Some(text) = row_csv(view, row_index)
                                {
                                    tx.copy(text);
                                    s.toast("Row copied as CSV", false);
                                }
                            },
                        ),
                    )
                    .child(
                        ghost_button(ui, format!("table-delete-row-{tab_id}"), "Delete Row")
                            .on_press(move |s: &mut Esploro| {
                                s.confirm = Some(Confirm {
                                    title: "Delete row?".into(),
                                    detail: "This deletes the selected row from the table.".into(),
                                    action: ConfirmAction::DeleteRow {
                                        tab_id,
                                        schema: String::new(),
                                        table: String::new(),
                                        row: row_index,
                                    },
                                });
                            }),
                    );
            }

            footer = footer
                .child(
                    row()
                        .key(format!("table-prev-{tab_id}"))
                        .role("button")
                        .label("Previous page")
                        .focusable(true)
                        .press_on_return()
                        .cursor(rune::Cursor::Pointer)
                        .h(24.0)
                        .px(8.0)
                        .gap(4.0)
                        .center_y()
                        .radius(5.0)
                        .hover_fill(p.hover)
                        .on_press(move |s: &mut Esploro| s.set_table_page(tab_id, false))
                        .child(icon_el(Icon::ChevronLeft, 10.0, p.text_tertiary))
                        .child(text("Prev").font(theme::label()).color(p.text_secondary)),
                )
                .child(
                    row()
                        .key(format!("table-next-{tab_id}"))
                        .role("button")
                        .label("Next page")
                        .focusable(true)
                        .press_on_return()
                        .cursor(rune::Cursor::Pointer)
                        .h(24.0)
                        .px(8.0)
                        .gap(4.0)
                        .center_y()
                        .radius(5.0)
                        .hover_fill(p.hover)
                        .on_press(move |s: &mut Esploro| s.set_table_page(tab_id, true))
                        .child(text("Next").font(theme::label()).color(p.text_secondary))
                        .child(icon_el(Icon::ChevronRight, 10.0, p.text_tertiary)),
                );
            body = body.child(footer);
        }
    } else if view.loading {
        body = body.child(empty_state(
            ui,
            Icon::Table,
            "Loading table data…",
            "Fetching rows from the database.",
        ));
    } else {
        body = body.child(empty_state(
            ui,
            Icon::Table,
            "No data loaded",
            "Refresh to query this table.",
        ));
    }

    col()
        .key(format!("table-view-{tab_id}"))
        .w_full()
        .h_full()
        .child(toolbar)
        .child(body)
}

fn empty_state(ui: &Ui, icon: Icon, title: &str, detail: &str) -> El {
    let p = ui.p;
    col()
        .w_full()
        .h_full()
        .center()
        .gap(6.0)
        .child(icon_el(icon, 26.0, p.text_tertiary))
        .child(text(title.to_string()).font(theme::title()).color(p.text))
        .child(
            text(detail.to_string())
                .font(theme::label())
                .color(p.text_secondary),
        )
}

fn row_json(view: &TableView, row: usize) -> Option<String> {
    use esploro_core::data::CellValue;
    let data = view.data.as_ref()?;
    let cells = data.rows.get(row)?;
    let mut map = serde_json::Map::new();
    for (column, cell) in data.columns.iter().zip(cells.iter()) {
        let value = match cell {
            CellValue::Null => serde_json::Value::Null,
            CellValue::Bool(v) => serde_json::Value::Bool(*v),
            CellValue::Int(v) => serde_json::Value::from(*v),
            CellValue::Float(v) => serde_json::Number::from_f64(*v)
                .map(serde_json::Value::Number)
                .unwrap_or(serde_json::Value::Null),
            CellValue::Json(v) => v.clone(),
            CellValue::Text(v) | CellValue::Other(v) => serde_json::Value::String(v.clone()),
            CellValue::Truncated(t) => serde_json::Value::String(t.value.clone()),
        };
        map.insert(column.name.clone(), value);
    }
    serde_json::to_string_pretty(&serde_json::Value::Object(map)).ok()
}

fn row_csv(view: &TableView, row: usize) -> Option<String> {
    let data = view.data.as_ref()?;
    let cells = data.rows.get(row)?;
    let field = |cell: &esploro_core::data::CellValue| {
        if cell.is_null() {
            return String::new();
        }
        let value = cell.display();
        if value.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value
        }
    };
    Some(cells.iter().map(field).collect::<Vec<_>>().join(","))
}
