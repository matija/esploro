use std::borrow::Cow;

use crate::ui::{Ui, ghost_button};
use crate::{Confirm, ConfirmAction, Esploro, TableView};
use esploro_core::data::SortDirection;
use rune::tok::type_;
use rune::{Align, Cx, El, Tx, col, el, row, text, text_input};
use rune_kit::{CellCoord, EditableGrid, GridColumn, SortDir};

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
    let t = &ui.t;
    let Some(view) = table_for(s, tab_id) else {
        return col();
    };

    let mut toolbar = row()
        .key(format!("table-toolbar-{tab_id}"))
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.separator);

    toolbar = toolbar.child(
        text(format!("{}.{}", view.schema, view.table))
            .font(type_::TITLE)
            .color(t.text)
            .truncate(),
    );

    let where_input = text_input(&view.where_input, type_::BODY)
        .key(format!("table-where-{tab_id}"))
        .label("Filter with WHERE")
        .placeholder("WHERE condition…", t.text_secondary)
        .color(t.text)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .focus_border(ui.accent)
        .w(260.0)
        .on_edit(move |s: &mut Esploro| &mut table_for_mut(s, tab_id).unwrap().where_input)
        .on_submit(move |s: &mut Esploro, _tx: &mut Tx| s.apply_table_where(tab_id));

    toolbar = toolbar
        .child(where_input)
        .child(
            ghost_button(ui, format!("table-apply-where-{tab_id}"), "Apply")
                .on_press(move |s: &mut Esploro| s.apply_table_where(tab_id)),
        )
        .child(el().grow(1.0));

    if view.loading {
        toolbar = toolbar.child(text("Loading…").font(type_::LABEL).color(t.text_secondary));
    }

    if let Some(data) = &view.data {
        let mut info = format!(
            "Page {} · {} rows · {} ms",
            view.page + 1,
            data.rows.len(),
            data.execution_ms
        );
        if let Some(count) = &view.count {
            info = format!(
                "Total {}{} · {}",
                count.count,
                if count.is_estimate { " (est.)" } else { "" },
                info
            );
        }
        toolbar = toolbar.child(text(info).font(type_::LABEL).color(t.text_secondary));
    }

    if let Some(row_index) = view.selected_row {
        toolbar = toolbar.child(
            ghost_button(ui, format!("table-delete-row-{tab_id}"), "Delete Row").on_press(
                move |s: &mut Esploro| {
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
                },
            ),
        );
    }

    toolbar = toolbar
        .child(
            ghost_button(ui, format!("table-prev-{tab_id}"), "Prev")
                .on_press(move |s: &mut Esploro| s.set_table_page(tab_id, false)),
        )
        .child(
            ghost_button(ui, format!("table-next-{tab_id}"), "Next")
                .on_press(move |s: &mut Esploro| s.set_table_page(tab_id, true)),
        )
        .child(
            ghost_button(ui, format!("table-refresh-{tab_id}"), "Refresh")
                .on_press(move |s: &mut Esploro| s.load_table(tab_id)),
        );

    let mut body = col()
        .key(format!("table-body-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0);

    if let Some(error) = &view.error {
        body = body.child(
            text(error.clone())
                .font(type_::LABEL)
                .color(rune::oklch(0.58, 0.19, 25.0))
                .padding(10.0),
        );
    }

    if let Some(data) = &view.data {
        if data.columns.is_empty() {
            body = body.child(
                text("No columns returned.")
                    .font(type_::BODY)
                    .color(t.text_secondary)
                    .padding(16.0),
            );
        } else {
            let columns: Vec<GridColumn> = data
                .columns
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    let mut c = GridColumn::new(format!("c{index}"), column.name.clone())
                        .width(180.0)
                        .sortable();
                    c = c.align(match column.data_type.as_str() {
                        "smallint" | "integer" | "bigint" | "int2" | "int4" | "int8"
                        | "numeric" | "decimal" | "real" | "double precision" | "float4"
                        | "float8" | "int" | "tinyint" | "mediumint" | "bigint unsigned"
                        | "int unsigned" => Align::End,
                        _ => Align::Start,
                    });
                    c
                })
                .collect();
            let total_width = 180.0 * data.columns.len() as f32;

            let grid = EditableGrid::new(
                move |s: &Esploro| &table_for(s, tab_id).unwrap().grid,
                move |s: &mut Esploro| &mut table_for_mut(s, tab_id).unwrap().grid,
                move |s: &Esploro| {
                    table_for(s, tab_id)
                        .and_then(|v| v.data.as_ref())
                        .map(|d| d.rows.len())
                        .unwrap_or(0)
                },
                move |s: &Esploro, index| {
                    let page = table_for(s, tab_id).map(|v| v.page).unwrap_or(0);
                    Cow::Owned(format!("row-{}-{index}", page))
                },
            )
            .name(format!("{} rows", view.table))
            .columns(columns)
            .cell_text(move |s: &Esploro, row, col| {
                let Some(view) = table_for(s, tab_id) else {
                    return String::new();
                };
                let Some(data) = &view.data else {
                    return String::new();
                };
                let Some(index) = col.strip_prefix('c').and_then(|v| v.parse::<usize>().ok())
                else {
                    return String::new();
                };
                data.rows
                    .get(row)
                    .and_then(|r| r.get(index))
                    .map(|cell| cell.display())
                    .unwrap_or_default()
            })
            .on_commit_cell(move |s: &mut Esploro, edit, _kind, _tx| {
                s.table_commit_cell(tab_id, edit.coord.row, edit.coord.col, edit.value);
            })
            .on_select(move |s: &mut Esploro, coord: CellCoord, _tx: &mut Tx| {
                if let Some(view) = table_for_mut(s, tab_id) {
                    view.selected_row = Some(coord.row);
                }
            })
            .on_sort(
                move |s: &mut Esploro, col, dir: Option<SortDir>, _tx: &mut Tx| {
                    let name = {
                        let Some(view) = table_for(s, tab_id) else {
                            return;
                        };
                        let Some(data) = &view.data else { return };
                        let index = col.strip_prefix('c').and_then(|v| v.parse::<usize>().ok());
                        match index.and_then(|i| data.columns.get(i)) {
                            Some(column) => column.name.clone(),
                            None => return,
                        }
                    };
                    let direction = match dir {
                        Some(SortDir::Descending) => SortDirection::Desc,
                        _ => SortDirection::Asc,
                    };
                    s.set_table_sort(tab_id, &name, direction);
                },
            )
            .zebra(true)
            .page_rows(10)
            .build(s, &ui.kit);

            let hscroll = el()
                .key(format!("table-hscroll-{tab_id}"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll_x()
                .child(
                    col()
                        .key(format!("table-width-{tab_id}"))
                        .w((total_width + 16.0).max(256.0))
                        .h_full()
                        .min_h(0.0)
                        .padding(8.0)
                        .child(grid.h_full().grow(1.0).min_h(0.0)),
                );
            body = body.child(hscroll);

            let footer = row()
                .key(format!("table-footer-{tab_id}"))
                .w_full()
                .h(30.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
                .child(
                    text(format!(
                        "{} · {} columns · double-click a cell to edit",
                        if view.page == 0 {
                            "First page"
                        } else {
                            "Paged"
                        },
                        data.columns.len()
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                );
            body = body.child(footer);
        }
    } else if view.loading {
        body = body.child(
            text("Loading table data…")
                .font(type_::BODY)
                .color(t.text_secondary)
                .padding(16.0),
        );
    } else {
        body = body.child(
            text("No data loaded.")
                .font(type_::BODY)
                .color(t.text_secondary)
                .padding(16.0),
        );
    }

    col()
        .key(format!("table-view-{tab_id}"))
        .w_full()
        .h_full()
        .child(toolbar)
        .child(body)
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
