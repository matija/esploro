use esploro_core::data::{CellValue, ResultColumn};
use rune::{
    Align, Color, Cursor, El, GrowthSpec, Mods, PointerPress, PopupItem, PopupMenu, TextStyle, Tx,
    col, el, row, text, text_input,
};
use rune_kit::ScrollBar;

use crate::icons::{Icon, icon_el};
use crate::theme::{self, Palette};
use crate::ui::Ui;
use crate::{Esploro, RowSelect};

pub const ROW_H: f32 = 26.0;
pub const HEAD_H: f32 = 32.0;
pub const GUTTER_W: f32 = 42.0;

pub fn column_width(column: &ResultColumn) -> f32 {
    let name = column.name.to_lowercase();
    if column.is_primary_key || name.ends_with("_id") {
        208.0
    } else if name.contains("email") || name.contains("contact") {
        224.0
    } else if name.contains("note") || name.contains("description") {
        220.0
    } else if name.contains("created") || name.contains("shipped") || name.contains("updated") {
        196.0
    } else if column.data_type == "boolean" {
        110.0
    } else if matches!(
        column.data_type.as_str(),
        "smallint" | "integer" | "bigint" | "int2" | "int4" | "int8" | "int"
    ) {
        112.0
    } else if matches!(
        column.data_type.as_str(),
        "numeric" | "decimal" | "real" | "double precision" | "float4" | "float8"
    ) {
        120.0
    } else {
        176.0
    }
}

fn short_type(data_type: &str) -> &str {
    match data_type {
        "character varying" => "varchar",
        "character" => "char",
        "timestamp with time zone" => "timestamptz",
        "timestamp without time zone" => "timestamp",
        "double precision" => "double",
        "boolean" => "bool",
        other => other,
    }
}

fn type_color(p: Palette, data_type: &str) -> Color {
    let dt = data_type.to_lowercase();
    if dt.contains("int")
        || dt.contains("numeric")
        || dt.contains("decimal")
        || dt.contains("float")
        || dt.contains("double")
        || dt.contains("real")
        || dt.contains("money")
    {
        p.number
    } else if dt.contains("date") || dt.contains("time") {
        p.type_color
    } else if dt.contains("bool") {
        p.special
    } else if dt == "json" || dt == "jsonb" {
        p.number
    } else if dt.contains("uuid")
        || dt.contains("char")
        || dt.contains("text")
        || dt.contains("enum")
    {
        p.keyword
    } else {
        p.text_secondary
    }
}

fn enum_color(p: Palette, value: &str) -> Color {
    let colors = [
        p.enum_color,
        p.keyword,
        p.type_color,
        p.string,
        p.number,
        p.special,
        p.accent,
        p.warning,
    ];
    let hash = value.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(b as usize)
    });
    colors[hash % colors.len()]
}

fn badge(label: &str, color: Color) -> El {
    row()
        .h(18.0)
        .px(6.0)
        .center_y()
        .radius(4.0)
        .fill(color.alpha(0.10))
        .child(text(label).font(theme::mono_medium(11.0)).color(color))
}

fn cell_content(p: Palette, column: &ResultColumn, cell: &CellValue) -> El {
    let font = theme::mono_data(12.0);
    match cell {
        CellValue::Null => text("NULL").font(font).color(p.text_tertiary).truncate(),
        CellValue::Bool(v) => text(if *v { "true" } else { "false" })
            .font(font)
            .color(if *v { p.success } else { p.text_secondary })
            .truncate(),
        CellValue::Int(v) => text(v.to_string()).font(font).color(p.number).truncate(),
        CellValue::Float(v) => text(format_float(*v)).font(font).color(p.number).truncate(),
        CellValue::Json(v) => text(v.to_string()).font(font).color(p.number).truncate(),
        CellValue::Other(v) => text(v.clone()).font(font).color(p.text).truncate(),
        CellValue::Truncated(t) => text(format!("{}  ·  {} bytes", t.value, t.original_bytes))
            .font(font)
            .color(p.text_secondary)
            .truncate(),
        CellValue::Text(v) => {
            if column.is_enum {
                let color = enum_color(p, v);
                badge(v, color)
            } else {
                text(v.clone()).font(font).color(p.text).truncate()
            }
        }
    }
}

pub fn display_row_json(columns: &[ResultColumn], cells: &[CellValue]) -> Option<String> {
    let mut map = serde_json::Map::new();
    for (column, cell) in columns.iter().zip(cells.iter()) {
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

pub fn display_row_csv(cells: &[CellValue]) -> Option<String> {
    let field = |cell: &CellValue| {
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

fn format_float(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.2}")
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn target_columns(s: &Esploro, target: crate::GridTarget) -> &[ResultColumn] {
    match target {
        crate::GridTarget::Table(tab_id) => s
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table())
            .and_then(|v| v.data.as_ref())
            .map(|d| d.columns.as_slice())
            .unwrap_or(&[]),
        crate::GridTarget::Result(tab_id, index) => s
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.query())
            .and_then(|q| q.results.get(index))
            .map(|r| r.result.columns.as_slice())
            .unwrap_or(&[]),
    }
}

fn target_rows(s: &Esploro, target: crate::GridTarget) -> &[Vec<CellValue>] {
    match target {
        crate::GridTarget::Table(tab_id) => s
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table())
            .and_then(|v| v.data.as_ref())
            .map(|d| d.rows.as_slice())
            .unwrap_or(&[]),
        crate::GridTarget::Result(tab_id, index) => s
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.query())
            .and_then(|q| q.results.get(index))
            .map(|r| r.result.rows.as_slice())
            .unwrap_or(&[]),
    }
}

fn target_sort(s: &Esploro, target: crate::GridTarget) -> Option<&str> {
    match target {
        crate::GridTarget::Table(tab_id) => s
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table())
            .and_then(|v| v.sort_column.as_deref()),
        _ => None,
    }
}

pub fn view(s: &Esploro, ui: &Ui, target: crate::GridTarget, prefix: &str) -> El {
    let p = ui.p;
    let prefix = prefix.to_string();
    let columns = target_columns(s, target);
    let rows = target_rows(s, target);
    if columns.is_empty() {
        return col();
    }
    let widths: Vec<f32> = columns.iter().map(column_width).collect();
    let total: f32 = GUTTER_W + widths.iter().sum::<f32>();
    let sort_col = target_sort(s, target).map(str::to_owned);

    let mut header = row()
        .key(format!("{prefix}-header"))
        .w(total)
        .h(HEAD_H)
        .fill(p.inset)
        .border_sides([0.0, 0.0, ui.hair, 0.0], p.separator)
        .sticky_top(0.0)
        .child(
            row()
                .w(GUTTER_W)
                .h(HEAD_H)
                .sticky_left(0.0)
                .fill(p.inset)
                .border_sides([0.0, ui.hair, 0.0, 0.0], p.separator),
        );

    for (index, column) in columns.iter().enumerate() {
        let theme_color = type_color(p, &column.data_type);
        let mut head = row()
            .key(format!("{prefix}-head-{index}"))
            .w(widths[index])
            .h(HEAD_H)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .border_sides([0.0, ui.hair, 0.0, 0.0], p.separator)
            .clip_soft(0.0);
        if column.is_primary_key {
            head = head.child(icon_el(Icon::Key, 14.0, p.warning));
        }
        if sort_col.as_deref() == Some(column.name.as_str()) {
            head = head.child(icon_el(Icon::ChevronDown, 10.0, p.accent));
        }
        head = head
            .child(
                text(column.name.clone())
                    .shrink()
                    .help(column.name.clone())
                    .font(theme::label())
                    .color(p.text)
                    .truncate(),
            )
            .child(el().grow(1.0))
            .child(badge(short_type(&column.data_type), theme_color));
        if matches!(target, crate::GridTarget::Table(_)) {
            let name = column.name.clone();
            head = head.cursor(Cursor::Pointer).hover_fill(p.hover).on_press(
                move |s: &mut Esploro, _tx: &mut Tx| {
                    s.grid_sort(target, &name);
                },
            );
        }
        header = header.child(head);
    }

    let row_count = rows.len();
    let columns_owned: Vec<ResultColumn> = columns.to_vec();
    let widths_owned = widths.clone();
    let key_prefix = prefix.clone();
    let row_prefix = prefix.clone();
    let hair = ui.hair;
    let rows_el = col()
        .key(format!("{prefix}-rows"))
        .w(total)
        .growth(GrowthSpec::default())
        .virtual_rows(
            row_count,
            ROW_H,
            move |_: &Esploro, i| format!("{key_prefix}-row-{i}").into(),
            move |s: &Esploro, i| {
                row_view(
                    s,
                    p,
                    target,
                    &row_prefix,
                    i,
                    &columns_owned,
                    &widths_owned,
                    total,
                    hair,
                )
            },
        );

    let content = col()
        .key(format!("{prefix}-content"))
        .w(total)
        .child(header)
        .child(rows_el);

    col()
        .key(format!("{prefix}-scroll"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_xy()
        .child(content)
        .scroll_bars_xy(&ui.kit)
}

fn cell_menu(target: crate::GridTarget) -> PopupMenu {
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("copy", "Copy Value").symbol("doc.on.doc"))
        .item(PopupItem::new("copy-json", "Copy Row as JSON"))
        .item(PopupItem::new("copy-csv", "Copy Row as CSV"));
    if matches!(target, crate::GridTarget::Table(_)) {
        menu = menu.separator().item(
            PopupItem::new("delete-row", "Delete Row")
                .destructive(true)
                .symbol("trash"),
        );
    }
    menu
}

#[allow(clippy::too_many_arguments)]
fn row_view(
    s: &Esploro,
    p: Palette,
    target: crate::GridTarget,
    prefix: &str,
    row_index: usize,
    columns: &[ResultColumn],
    widths: &[f32],
    total: f32,
    hair: f32,
) -> El {
    let p = &p;
    let rows = target_rows(s, target);
    let Some(row_cells) = rows.get(row_index) else {
        return row();
    };
    let selected = s.grid_selected(target);
    let editing = s.grid_editing(target);
    let row_selected = s.grid_row_selected(target, row_index);
    let mut line = row()
        .key(format!("{prefix}-row-{row_index}"))
        .w(total)
        .h(ROW_H)
        .border_sides([0.0, 0.0, hair, 0.0], p.border_subtle)
        .fill(if row_selected {
            p.accent.alpha(if p.dark { 0.16 } else { 0.10 })
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.hover);

    let mut gutter = row()
        .key(format!("{prefix}-row-select-{row_index}"))
        .w(GUTTER_W)
        .h(ROW_H)
        .pr(8.0)
        .justify_end()
        .center_y()
        .sticky_left(0.0)
        .fill(if row_selected {
            p.accent_subtle
        } else {
            p.inset
        })
        .border_sides([0.0, hair, hair, 0.0], p.separator);
    if matches!(target, crate::GridTarget::Table(_)) {
        gutter = gutter
            .role("button")
            .label(format!("Select row {}", row_index + 1))
            .help("Click to select row (⇧ range, ⌘ toggle)")
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut Esploro, tx: &mut Tx| {
                if let crate::GridTarget::Table(tab_id) = target {
                    s.select_rows(tab_id, row_index, RowSelect::Only);
                    tx.instant();
                }
            })
            .on_press_with(Mods::SHIFT, move |s: &mut Esploro, tx: &mut Tx| {
                if let crate::GridTarget::Table(tab_id) = target {
                    s.select_rows(tab_id, row_index, RowSelect::Range);
                    tx.instant();
                }
            })
            .on_press_with(Mods::CMD, move |s: &mut Esploro, tx: &mut Tx| {
                if let crate::GridTarget::Table(tab_id) = target {
                    s.select_rows(tab_id, row_index, RowSelect::Toggle);
                    tx.instant();
                }
            });
    }
    line = line.child(
        gutter.child(
            text((row_index + 1).to_string())
                .font(if row_selected {
                    theme::mono_medium(11.0)
                } else {
                    theme::mono_data(11.0)
                })
                .color(if row_selected {
                    p.accent
                } else {
                    p.text_tertiary
                }),
        ),
    );

    for (col_index, column) in columns.iter().enumerate() {
        let cell = row_cells.get(col_index);
        let is_selected = selected == Some((row_index, col_index));
        let is_editing = editing == Some((row_index, col_index));
        let mut cell_el = row()
            .key(format!("{prefix}-cell-{row_index}-{col_index}"))
            .role("gridcell")
            .w(widths[col_index])
            .h(ROW_H)
            .px(10.0)
            .center_y()
            .clip_soft(0.0)
            .fill(if is_selected {
                p.accent.alpha(0.16)
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if is_selected {
                    p.accent
                } else {
                    Color::TRANSPARENT
                },
            );

        if is_editing {
            if let Some(editor) = s.grid_editor(target) {
                cell_el = cell_el.px(2.0).child(
                    text_input(editor, theme::mono(12.0))
                        .single_line()
                        .key(format!("{prefix}-editor"))
                        .label(format!("Edit {}", column.name))
                        .align_y(Align::Center)
                        .color(p.text)
                        .h(ROW_H - 4.0)
                        .px(8.0)
                        .radius(5.0)
                        .fill(p.bg)
                        .border(1.0, p.accent)
                        .focus_border(p.accent)
                        .grow(1.0)
                        .autofocus()
                        .on_edit(move |s: &mut Esploro| s.grid_editor_mut(target).unwrap())
                        .on_submit(move |s: &mut Esploro, tx: &mut Tx| {
                            if let Some((r, c)) = s.grid_editing(target) {
                                let value = s
                                    .grid_editor(target)
                                    .map(|e| e.text.clone())
                                    .unwrap_or_default();
                                s.grid_commit(target, r, c, value);
                            }
                            tx.instant();
                        }),
                );
            }
        } else {
            if let Some(cell) = cell {
                if matches!(cell, CellValue::Int(_) | CellValue::Float(_)) {
                    cell_el = cell_el.justify_end();
                }
                cell_el = cell_el.child(cell_content(*p, column, cell));
            }
            cell_el = cell_el
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut Esploro, tx: &mut Tx| {
                    if let crate::GridTarget::Table(tab_id) = target {
                        s.clear_row_selection(tab_id);
                    }
                    if tx.press_clicks() == 2 && matches!(target, crate::GridTarget::Table(_)) {
                        s.grid_select(target, row_index, col_index);
                        s.grid_begin_edit(target, row_index, col_index);
                    } else {
                        s.grid_select(target, row_index, col_index);
                    }
                    tx.instant();
                })
                .on_press_with(Mods::SHIFT, move |s: &mut Esploro, tx: &mut Tx| {
                    if let crate::GridTarget::Table(tab_id) = target {
                        s.select_rows(tab_id, row_index, RowSelect::Range);
                        tx.instant();
                    }
                })
                .on_press_with(Mods::CMD, move |s: &mut Esploro, tx: &mut Tx| {
                    if let crate::GridTarget::Table(tab_id) = target {
                        s.select_rows(tab_id, row_index, RowSelect::Toggle);
                        tx.instant();
                    }
                })
                .on_secondary_press(move |_s: &mut Esploro, at: PointerPress, tx: &mut Tx| {
                    tx.popup_menu(cell_menu(target), at, move |s: &mut Esploro, picked, tx| {
                        match picked {
                            Some("copy") => {
                                if let Some(value) = s.grid_cell_value(target, row_index, col_index)
                                {
                                    tx.copy(value);
                                }
                            }
                            Some("copy-json") => {
                                let columns = target_columns(s, target);
                                let row = target_rows(s, target).get(row_index);
                                if let Some(text) =
                                    row.and_then(|cells| display_row_json(columns, cells))
                                {
                                    tx.copy(text);
                                    s.toast("Row copied as JSON", false);
                                }
                            }
                            Some("copy-csv") => {
                                if let Some(text) = target_rows(s, target)
                                    .get(row_index)
                                    .and_then(|cells| display_row_csv(cells))
                                {
                                    tx.copy(text);
                                    s.toast("Row copied as CSV", false);
                                }
                            }
                            Some("delete-row") => {
                                if let crate::GridTarget::Table(tab_id) = target {
                                    let rows = s.table_delete_rows_at(tab_id, row_index);
                                    s.ask_delete_rows(tab_id, rows);
                                }
                            }
                            _ => {}
                        }
                    });
                });
        }
        line = line.child(cell_el);
    }
    line
}

pub fn selected_text(s: &Esploro, target: crate::GridTarget) -> Option<String> {
    let (row, col) = s.grid_selected(target)?;
    s.grid_cell_value(target, row, col)
}

#[allow(dead_code)]
fn _unused(_: TextStyle, _: &dyn Fn(&CellValue) -> bool) {}
