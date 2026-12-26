use crate::grid_ui;
use crate::icons::{Icon, icon_el};
use crate::theme;
use crate::ui::{Ui, ghost_button, icon_button};
use crate::where_clause::{self, SuggestKind, Suggestions};
use crate::{Esploro, GridTarget, TableView};
use rune::{Align, Color, Cx, El, Key, KeyEvent, Side, TextHighlight, Tx, col, el, row, text};
use rune_kit::{CodeEditor, ScrollBar};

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

    let where_highlights: Vec<TextHighlight> =
        where_clause::operator_ranges(&view.where_input.text)
            .into_iter()
            .map(|range| {
                TextHighlight::new(range, p.operator.alpha(0.18))
                    .ring(p.operator.alpha(0.38), 1.0)
                    .color(p.operator)
                    .pad(4.0)
                    .radius(5.0)
                    .vpad(0.0)
            })
            .collect();
    let where_line_px = theme::mono_data(12.0).line_px();
    let where_pad_y = ((28.0 - where_line_px) / 2.0).max(0.0);
    let where_editor = CodeEditor::new(&view.where_input)
        .key(format!("table-where-{tab_id}"))
        .label("Filter with WHERE")
        .language("sql")
        .syntax_theme(theme::syntax(ui.dark))
        .style(theme::mono_data(12.0))
        .line_numbers(false)
        .highlight_active_line(false)
        .highlight_matching_brackets(false)
        .wrap(false)
        .handle_enter(false)
        .indent_with_tab(false)
        .auto_close_pairs(true)
        .placeholder("WHERE …")
        .padding(6.0, where_pad_y)
        .height(28.0)
        .plain()
        .text_highlights(where_highlights)
        .on_edit(move |s: &mut Esploro| &mut table_for_mut(s, tab_id).unwrap().where_input)
        .on_change(move |s: &mut Esploro, tx: &mut Tx| {
            if let Some(view) = table_for_mut(s, tab_id) {
                if view.where_input.text.contains(['\n', '\r']) {
                    let cleaned = view.where_input.text.replace(['\n', '\r'], " ");
                    view.where_input.replace_text(cleaned);
                }
                view.where_pick = 0;
                view.where_dismissed = false;
            }
            tx.instant();
        })
        .on_input_selection(move |s: &mut Esploro, tx: &mut Tx| {
            if let Some(view) = table_for_mut(s, tab_id) {
                view.where_pick = 0;
            }
            tx.instant();
        })
        .on_focus_change(move |s: &mut Esploro, focused: bool, tx: &mut Tx| {
            if let Some(view) = table_for_mut(s, tab_id) {
                view.where_focused = focused;
                view.where_pick = 0;
                if !focused {
                    view.where_dismissed = false;
                }
            }
            tx.instant();
        })
        .on_key(move |s: &mut Esploro, ev: &KeyEvent, tx: &mut Tx| where_key(s, tab_id, ev, tx))
        .on_submit(move |s: &mut Esploro, tx: &mut Tx| {
            s.apply_table_where(tab_id);
            tx.instant();
        })
        .build(&ui.kit);
    let where_input = row()
        .key(format!("table-where-shell-{tab_id}"))
        .grow(1.0)
        .min_w(180.0)
        .max_w(420.0)
        .h(28.0)
        .items_center()
        .px(3.0)
        .radius(8.0)
        .fill(p.control)
        .border(
            1.0,
            if view.where_focused {
                p.accent.alpha(0.5)
            } else {
                Color::TRANSPARENT
            },
        )
        .child(where_editor.grow(1.0).min_w(0.0));

    let run_button = el()
        .key(format!("table-apply-where-{tab_id}"))
        .role("button")
        .label("Apply WHERE and run query")
        .focusable(true)
        .press_on_return()
        .cursor(rune::Cursor::Pointer)
        .h(28.0)
        .px(10.0)
        .gap(5.0)
        .center_y()
        .radius(7.0)
        .fill(p.success.alpha(0.16))
        .hover_fill(p.success.alpha(0.24))
        .press_scale(0.97)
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
            if !view.selected_rows.is_empty() {
                body = body.child(selection_bar(ui, tab_id, view.selected_rows.len()));
            }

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

            if view.selected_rows.is_empty()
                && let Some(row_index) = view.selected_row
            {
                footer = footer
                    .child(
                        ghost_button(ui, format!("table-copy-json-{tab_id}"), "Copy JSON")
                            .on_press(move |s: &mut Esploro, tx: &mut Tx| {
                                if let Some(view) = table_for(s, tab_id)
                                    && let Some(text) = view.data.as_ref().and_then(|data| {
                                        data.rows.get(row_index).and_then(|row| {
                                            grid_ui::display_row_json(&data.columns, row)
                                        })
                                    })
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
                                    && let Some(text) = view.data.as_ref().and_then(|data| {
                                        data.rows
                                            .get(row_index)
                                            .and_then(|row| grid_ui::display_row_csv(row))
                                    })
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
                                s.ask_delete_rows(tab_id, vec![row_index]);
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

fn selection_bar(ui: &Ui, tab_id: u64, count: usize) -> El {
    let p = ui.p;
    let noun = if count == 1 { "row" } else { "rows" };
    row()
        .key(format!("table-selection-bar-{tab_id}"))
        .w_full()
        .h(36.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(p.accent.alpha(0.06))
        .border_sides([1.0, 0.0, 0.0, 0.0], p.accent.alpha(0.35))
        .child(
            text(format!("{count} {noun} selected"))
                .font(theme::label())
                .color(p.text),
        )
        .child(el().grow(1.0))
        .child(
            ghost_button(ui, format!("table-clear-selection-{tab_id}"), "Clear")
                .on_press(move |s: &mut Esploro| s.clear_row_selection(tab_id)),
        )
        .child(
            el().key(format!("table-delete-selected-{tab_id}"))
                .role("button")
                .label("Delete selected rows")
                .help("Delete selected rows")
                .focusable(true)
                .press_on_return()
                .cursor(rune::Cursor::Pointer)
                .h(28.0)
                .px(10.0)
                .center()
                .radius(7.0)
                .fill(p.danger)
                .hover_fill(p.danger.mix(p.bg, 0.12))
                .press_fill(p.danger.mix(p.bg, 0.2))
                .press_scale(0.97)
                .on_press(move |s: &mut Esploro| {
                    let rows = table_for(s, tab_id)
                        .map(|view| view.selected_rows.iter().copied().collect())
                        .unwrap_or_default();
                    s.ask_delete_rows(tab_id, rows);
                })
                .child(
                    text("Delete selected")
                        .font(theme::label())
                        .color(p.inverse),
                ),
        )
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

fn where_suggestions_for(s: &Esploro, tab_id: u64) -> Option<Suggestions> {
    let view = table_for(s, tab_id)?;
    if !view.where_focused || view.where_dismissed {
        return None;
    }
    let columns = view
        .data
        .as_ref()
        .map(|data| data.columns.as_slice())
        .unwrap_or(&[]);
    let driver = s.sql_driver();
    where_clause::suggestions(
        &view.where_input.text,
        view.where_input.focus,
        columns,
        &driver,
    )
}

fn apply_where_suggestion(
    s: &mut Esploro,
    tab_id: u64,
    suggestions: &Suggestions,
    index: Option<usize>,
    tx: &mut Tx,
) {
    let driver = s.sql_driver();
    let Some(view) = table_for_mut(s, tab_id) else {
        return;
    };
    if suggestions.items.is_empty() {
        return;
    }
    let pick = index
        .unwrap_or(view.where_pick)
        .min(suggestions.items.len() - 1);
    let item = suggestions.items[pick].clone();
    where_clause::apply_completion(&mut view.where_input, suggestions, &item, &driver);
    view.where_pick = 0;
    view.where_dismissed = false;
    tx.instant();
}

fn where_key(s: &mut Esploro, tab_id: u64, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let suggestions = where_suggestions_for(s, tab_id);
    match ev.key {
        Key::Down => {
            let Some(suggestions) = suggestions else {
                return false;
            };
            let len = suggestions.items.len();
            if len == 0 {
                return false;
            }
            if let Some(view) = table_for_mut(s, tab_id) {
                view.where_pick = (view.where_pick + 1) % len;
            }
            tx.instant();
            true
        }
        Key::Up => {
            let Some(suggestions) = suggestions else {
                return false;
            };
            let len = suggestions.items.len();
            if len == 0 {
                return false;
            }
            if let Some(view) = table_for_mut(s, tab_id) {
                view.where_pick = (view.where_pick + len - 1) % len;
            }
            tx.instant();
            true
        }
        Key::Tab | Key::Enter => {
            let Some(suggestions) = suggestions else {
                return false;
            };
            if suggestions.items.is_empty() {
                return false;
            }
            apply_where_suggestion(s, tab_id, &suggestions, None, tx);
            true
        }
        Key::Escape => {
            if suggestions.is_some() {
                if let Some(view) = table_for_mut(s, tab_id) {
                    view.where_dismissed = true;
                }
                tx.instant();
                return true;
            }
            let has_text =
                table_for(s, tab_id).is_some_and(|view| !view.where_input.text.trim().is_empty());
            if !has_text {
                return false;
            }
            if let Some(view) = table_for_mut(s, tab_id) {
                view.where_input.replace_text("");
                view.raw_where.clear();
                view.where_pick = 0;
                view.where_dismissed = true;
                view.page = 0;
            }
            s.load_table(tab_id);
            tx.instant();
            true
        }
        _ => false,
    }
}

pub fn where_assist(s: &Esploro, ui: &Ui) -> Option<El> {
    let tab = s.tabs.get(s.active)?;
    let view = tab.table()?;
    if !view.where_focused || view.where_dismissed {
        return None;
    }
    let columns = view
        .data
        .as_ref()
        .map(|data| data.columns.as_slice())
        .unwrap_or(&[]);
    let driver = s.sql_driver();
    let suggestions = where_clause::suggestions(
        &view.where_input.text,
        view.where_input.focus,
        columns,
        &driver,
    )?;
    if suggestions.items.is_empty() {
        return None;
    }
    let tab_id = tab.id;
    let pick = view.where_pick.min(suggestions.items.len() - 1);
    let p = ui.p;
    let rows: Vec<El> = suggestions
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let selected = index == pick;
            let (ink, sub) = if selected {
                (p.inverse, p.inverse.alpha(0.75))
            } else {
                (p.text, p.text_tertiary)
            };
            let glyph = match item.kind {
                SuggestKind::Column => Icon::Column,
                SuggestKind::Operator => Icon::Filter,
                SuggestKind::Keyword => Icon::Terminal,
            };
            row()
                .key(format!("where-suggest-{tab_id}-{index}"))
                .role("option")
                .label(format!("{} {}", item.label, item.detail))
                .checked(selected)
                .w_full()
                .h(26.0)
                .px(8.0)
                .gap(7.0)
                .center_y()
                .radius(6.0)
                .fill(if selected {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if selected { p.accent } else { p.hover })
                .cursor(rune::Cursor::Pointer)
                .press_on_down()
                .on_press(move |s: &mut Esploro, tx: &mut Tx| {
                    let driver = s.sql_driver();
                    let Some(view) = table_for_mut(s, tab_id) else {
                        return;
                    };
                    let columns = view
                        .data
                        .as_ref()
                        .map(|data| data.columns.clone())
                        .unwrap_or_default();
                    let Some(current) = where_clause::suggestions(
                        &view.where_input.text,
                        view.where_input.focus,
                        &columns,
                        &driver,
                    ) else {
                        return;
                    };
                    if current.items.is_empty() {
                        return;
                    }
                    let pick = index.min(current.items.len() - 1);
                    let item = current.items[pick].clone();
                    where_clause::apply_completion(&mut view.where_input, &current, &item, &driver);
                    view.where_pick = 0;
                    view.where_dismissed = false;
                    view.where_focused = true;
                    tx.focus(format!("table-where-{tab_id}"), false);
                    tx.instant();
                })
                .child(icon_el(
                    glyph,
                    11.0,
                    if selected {
                        p.inverse
                    } else {
                        p.text_secondary
                    },
                ))
                .child(
                    text(item.label.clone())
                        .font(theme::mono_medium(12.0))
                        .color(ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(text(item.detail.clone()).font(theme::label()).color(sub))
        })
        .collect();
    Some(
        col()
            .key("where-suggestions")
            .role("listbox")
            .label("WHERE suggestions")
            .anchored(
                format!("table-where-shell-{tab_id}"),
                Side::Bottom,
                Align::Start,
                6.0,
            )
            .w(320.0)
            .padding(4.0)
            .radius(10.0)
            .fill(p.bg)
            .border(1.0, p.separator)
            .shadow(10.0, 28.0, Color::BLACK.alpha(0.18))
            .child(
                col()
                    .w_full()
                    .gap(1.0)
                    .scroll(rune::ScrollSpec {
                        stick_bottom: false,
                    })
                    .max_h(280.0)
                    .clip_soft(0.0)
                    .children(rows)
                    .scroll_bar(&ui.kit),
            ),
    )
}
