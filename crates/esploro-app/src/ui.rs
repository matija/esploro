use crate::icons::{Icon, icon_el};
use crate::theme::{self, Palette};
use crate::{Confirm, ConfirmAction, Esploro, GridTarget, SettingsSection, TabKind};
use rune::tok;
use rune::{Color, Cursor, Cx, El, Key, KeyEvent, Tx, col, el, row, text, text_input};
use rune_kit::Kit;

pub struct Ui {
    pub dark: bool,
    pub t: tok::Theme,
    pub p: Palette,
    pub accent: Color,
    pub kit: Kit,
}

impl Ui {
    pub fn new(dark: bool) -> Self {
        let p = theme::palette(dark);
        Self {
            dark,
            t: theme::tok_theme(dark),
            p,
            accent: p.accent,
            kit: theme::kit(dark),
        }
    }
}

pub fn poll(_s: &mut Esploro, _now: f64, _tx: &mut Tx) -> bool {
    false
}

pub fn on_key(s: &mut Esploro, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command('k') {
        s.palette = Some(rune::TextEdit::default());
        tx.instant();
        return true;
    }
    if ev.key == Key::Escape {
        if s.palette.is_some() {
            s.palette = None;
            tx.instant();
            return true;
        }
        if s.form.is_none()
            && s.confirm.is_none()
            && let Some(target) = s.active_grid_target()
            && s.grid_editing(target).is_some()
        {
            s.grid_cancel_edit(target);
            tx.instant();
            return true;
        }
        return false;
    }
    if s.form.is_some() || s.confirm.is_some() || s.palette.is_some() {
        return false;
    }
    let Some(target) = s.active_grid_target() else {
        return false;
    };
    if s.grid_editing(target).is_some() {
        return false;
    }
    if ev.is_command('c')
        && let Some(value) = crate::grid_ui::selected_text(s, target)
    {
        tx.copy(value);
        return true;
    }
    let (rows, cols) = s.grid_dimensions(target);
    if rows == 0 || cols == 0 {
        return false;
    }
    let current = s.grid_selected(target).unwrap_or((0, 0));
    let (mut r, mut c) = current;
    match ev.key {
        Key::Up => r = r.saturating_sub(1),
        Key::Down => r = (r + 1).min(rows - 1),
        Key::Left => c = c.saturating_sub(1),
        Key::Right => c = (c + 1).min(cols - 1),
        Key::Enter => {
            if matches!(target, GridTarget::Table(_)) {
                s.grid_begin_edit(target, r, c);
                tx.instant();
                return true;
            }
            return false;
        }
        _ => return false,
    }
    s.grid_select(target, r, c);
    tx.instant();
    true
}

pub fn button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    let key = key.into();
    let p = ui.p;
    el().key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(26.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(p.control)
        .border(1.0, p.separator)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .child(text(label).font(theme::label()).color(p.text))
}

pub fn primary_button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    let key = key.into();
    let p = ui.p;
    el().key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(26.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(p.accent)
        .hover_fill(p.accent_hover)
        .press_fill(p.accent_hover)
        .child(text(label).font(theme::label()).color(p.inverse))
}

pub fn ghost_button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    let key = key.into();
    let p = ui.p;
    el().key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(24.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .child(text(label).font(theme::label()).color(p.text_secondary))
}

pub fn icon_button(ui: &Ui, key: impl Into<String>, label: &str, icon: Icon) -> El {
    let p = ui.p;
    el().key(key.into())
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(26.0, 26.0)
        .center()
        .radius(6.0)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .child(icon_el(icon, 14.0, p.text_secondary))
}

pub fn view(s: &Esploro, cx: &mut Cx<Esploro>) -> El {
    let ui = Ui::new(s.dark);
    let p = ui.p;
    let lights = cx.titlebar_inset();

    let tab_bar = tab_bar(s, &ui);
    let main = col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(p.bg)
        .child(tab_bar)
        .child(content(s, &ui, cx))
        .child(status_bar(s, &ui));

    let body = row()
        .key("body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(sidebar(s, &ui))
        .child(main);

    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(topbar(s, &ui, lights))
        .child(body);
    root = root.child(overlays(s, &ui));
    root
}

fn topbar(s: &Esploro, ui: &Ui, lights: f32) -> El {
    let p = ui.p;
    let sidebar_w = if s.sidebar { 260.0 } else { 0.0 };
    let mut left = row()
        .key("topbar-left")
        .w(sidebar_w)
        .h_full()
        .window_drag()
        .items_center()
        .px(if lights > 0.0 { lights + 8.0 } else { 10.0 });
    if lights <= 0.0 {
        left = left.child(
            icon_button(ui, "top-sidebar", "Toggle sidebar", Icon::Layers)
                .on_press(|s: &mut Esploro| s.sidebar = !s.sidebar),
        );
    }

    let search = row()
        .key("top-search")
        .role("button")
        .label("Open command palette")
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w(200.0)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(p.control)
        .border(1.0, p.separator)
        .hover_fill(p.hover)
        .on_press(|s: &mut Esploro, _tx: &mut Tx| {
            s.palette = Some(rune::TextEdit::default());
        })
        .child(icon_el(Icon::Search, 12.0, p.text_tertiary))
        .child(
            text("Search…")
                .font(theme::body())
                .color(p.text_tertiary)
                .grow(1.0),
        )
        .child(
            text("⌘K")
                .font(theme::mono(11.0))
                .color(p.text_tertiary.alpha(0.7)),
        );

    let session_pill = if let Some(session) = &s.session {
        row()
            .key("top-session")
            .h(24.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(12.0)
            .border(1.0, p.separator)
            .fill(p.control)
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.success))
            .child(
                text(format!("{}  Connected", session.label))
                    .font(theme::label())
                    .color(p.text_secondary),
            )
    } else {
        row()
            .key("top-session")
            .h(24.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(12.0)
            .border(1.0, p.separator)
            .fill(p.control)
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.text_tertiary))
            .child(
                text("No connection")
                    .font(theme::label())
                    .color(p.text_secondary),
            )
    };

    let right = row()
        .key("topbar-right")
        .grow(1.0)
        .h_full()
        .px(10.0)
        .gap(4.0)
        .center_y()
        .justify_end()
        .window_drag()
        .child(search)
        .child(el().size(1.0, 16.0).fill(p.separator))
        .child(
            icon_button(ui, "top-new-query", "New query", Icon::Terminal)
                .on_press(|s: &mut Esploro| s.open_query_tab("Query", None, None)),
        )
        .child(
            icon_button(
                ui,
                "top-settings",
                if s.dark {
                    "Switch to light theme"
                } else {
                    "Switch to dark theme"
                },
                Icon::Settings,
            )
            .on_press(|s: &mut Esploro| {
                let next = if s.dark {
                    "tairiki-light"
                } else {
                    "tairiki-dark"
                };
                s.update_settings(|p| p.ui.theme = next.to_string());
                s.dark = !s.dark;
            }),
        )
        .child(
            icon_button(ui, "top-open-settings", "Settings", Icon::Grid).on_press(
                |s: &mut Esploro| {
                    s.settings_section = SettingsSection::Appearance;
                    s.open_settings();
                },
            ),
        )
        .child(session_pill);

    row()
        .key("topbar")
        .w_full()
        .h(38.0)
        .fill(p.sidebar)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.separator)
        .window_drag()
        .child(left)
        .child(right)
}

fn sidebar(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    if !s.sidebar {
        return el().key("sidebar-hidden").w(0.0).h_full();
    }
    let mut panel = col()
        .key("sidebar")
        .w(260.0)
        .h_full()
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.separator);

    let mut scroll = col()
        .key("sidebar-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .py(4.0);

    // Connections section
    scroll = scroll.child(
        row()
            .key("section-connections")
            .w_full()
            .h(28.0)
            .px(10.0)
            .gap(4.0)
            .center_y()
            .child(icon_el(Icon::ChevronDown, 10.0, p.text_secondary))
            .child(
                text("Connections")
                    .font(theme::label())
                    .color(p.text_secondary)
                    .grow(1.0),
            )
            .child(
                icon_button(ui, "new-connection", "New Connection", Icon::Plus)
                    .on_press(|s: &mut Esploro| s.open_connection_form(None)),
            ),
    );

    let demo_profile = crate::demo::DemoDb::profile();
    let demo_active = s
        .session
        .as_ref()
        .is_some_and(|session| session.connection_id == "demo");
    let demo_meta = "Demo · mock data";
    scroll = scroll.child(connection_row(
        ui,
        &demo_profile,
        demo_meta,
        demo_active,
        true,
    ));

    if s.connections.is_empty() {
        scroll = scroll.child(
            text("No saved connections yet.")
                .font(theme::label())
                .color(p.text_tertiary)
                .px(14.0)
                .py(6.0),
        );
    }
    for profile in &s.connections {
        let connected = s
            .session
            .as_ref()
            .is_some_and(|session| session.connection_id == profile.id);
        let host = profile.socket_path.clone().unwrap_or_else(|| {
            format!(
                "{}:{}",
                profile.host.clone().unwrap_or_default(),
                profile.port
            )
        });
        let meta = format!(
            "{} · {host}",
            match profile.driver {
                esploro_core::DbDriver::Postgres => "PostgreSQL",
                esploro_core::DbDriver::Mysql => "MySQL",
            }
        );
        scroll = scroll.child(connection_row(ui, profile, &meta, connected, false));
    }

    // Schema tree
    if let Some(session) = &s.session {
        scroll = scroll.child(el().w_full().h(1.0).my(6.0).fill(p.separator));
        scroll = scroll.child(
            row()
                .key("section-schema")
                .w_full()
                .h(28.0)
                .px(10.0)
                .gap(4.0)
                .center_y()
                .child(icon_el(Icon::ChevronDown, 10.0, p.text_secondary))
                .child(
                    text(session.database.clone())
                        .font(theme::label())
                        .color(p.text_secondary)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    icon_button(ui, "tree-refresh", "Refresh schema", Icon::Refresh).on_press(
                        move |s: &mut Esploro| {
                            if s.session.as_ref().is_some_and(|sess| sess.demo) {
                                let schemas = s.tree.schemas.clone();
                                s.tree.objects.clear();
                                s.tree.columns.clear();
                                s.tree.expanded.clear();
                                for schema in schemas {
                                    s.toggle_schema(schema);
                                }
                            } else {
                                let list = s.tree.schemas.clone();
                                s.tree.objects.clear();
                                s.tree.columns.clear();
                                for schema in list {
                                    s.tree.expanded.remove(&format!("s:{schema}"));
                                }
                                let list = s.tree.schemas.clone();
                                for schema in list {
                                    s.toggle_schema(schema);
                                }
                            }
                        },
                    ),
                )
                .child(
                    icon_button(ui, "tree-roles", "Roles", Icon::User)
                        .on_press(|s: &mut Esploro| s.open_roles()),
                ),
        );
        if let Some(err) = &s.tree.error {
            scroll = scroll.child(
                text(err.clone())
                    .font(theme::label())
                    .color(p.danger)
                    .px(12.0)
                    .py(2.0)
                    .wrap(),
            );
        }
        for schema in &s.tree.schemas {
            let schema_key = schema.clone();
            let expanded = s.tree.expanded.contains(&format!("s:{schema}"));
            let loading = s.tree.loading.contains(&format!("s:{schema}"));
            let mut schema_row = row()
                .key(format!("tree-schema-{schema}"))
                .role("button")
                .label(format!("Schema {schema}"))
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .w_full()
                .h(24.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(5.0)
                .hover_fill(p.hover)
                .on_press(move |s: &mut Esploro| s.toggle_schema(schema_key.clone()))
                .child(icon_el(
                    if expanded {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    10.0,
                    p.text_tertiary,
                ))
                .child(icon_el(Icon::Layers, 12.0, p.keyword))
                .child(
                    text(schema.clone())
                        .font(theme::body())
                        .color(p.text)
                        .grow(1.0)
                        .truncate(),
                );
            if loading {
                schema_row =
                    schema_row.child(text("…").font(theme::label()).color(p.text_tertiary));
            }
            scroll = scroll.child(schema_row);
            if expanded {
                if let Some(objects) = s.tree.objects.get(schema.as_str()).cloned() {
                    if !objects.tables.is_empty() {
                        scroll = scroll.child(group_row(ui, "Tables", objects.tables.len()));
                    }
                    for table in objects.tables {
                        let schema2 = schema.clone();
                        let table_name = table.name.clone();
                        let col_key = format!("t:{}.{}", schema, table_name);
                        let cols_open = s.tree.expanded.contains(&col_key);
                        let cols_loading = s.tree.loading.contains(&col_key);
                        let row_fill = if s
                            .tabs
                            .get(s.active)
                            .and_then(|t| t.table())
                            .is_some_and(|v| v.schema == *schema && v.table == table_name)
                        {
                            p.selected
                        } else {
                            Color::TRANSPARENT
                        };
                        let mut table_row = row()
                            .key(format!("tree-table-{schema}-{}", table.name))
                            .w_full()
                            .h(24.0)
                            .px(8.0)
                            .gap(4.0)
                            .center_y()
                            .radius(5.0)
                            .fill(row_fill)
                            .hover_fill(p.hover);
                        table_row = table_row.child(
                            el().key(format!("tree-cols-{schema}-{}", table.name))
                                .role("button")
                                .label(format!("Toggle columns for {}", table.name))
                                .focusable(true)
                                .press_on_return()
                                .cursor(Cursor::Pointer)
                                .size(16.0, 20.0)
                                .center()
                                .on_press(move |s: &mut Esploro| {
                                    s.toggle_table_columns(schema2.clone(), table_name.clone())
                                })
                                .child(icon_el(
                                    if cols_loading || cols_open {
                                        Icon::ChevronDown
                                    } else {
                                        Icon::ChevronRight
                                    },
                                    9.0,
                                    p.text_tertiary,
                                )),
                        );
                        let schema3 = schema.clone();
                        let tname = table.name.clone();
                        table_row = table_row.child(
                            el().key(format!("tree-open-{schema}-{}", table.name))
                                .role("button")
                                .label(format!("Open table {schema}.{}", table.name))
                                .focusable(true)
                                .press_on_return()
                                .cursor(Cursor::Pointer)
                                .h(24.0)
                                .grow(1.0)
                                .gap(5.0)
                                .center_y()
                                .on_press(move |s: &mut Esploro| {
                                    s.open_table(schema3.clone(), tname.clone())
                                })
                                .child(icon_el(Icon::Table, 12.0, p.string))
                                .child(
                                    text(table.name.clone())
                                        .font(theme::body())
                                        .color(p.text)
                                        .grow(1.0)
                                        .truncate(),
                                )
                                .child(
                                    text(
                                        table
                                            .estimated_row_count
                                            .map(|n| n.to_string())
                                            .unwrap_or_default(),
                                    )
                                    .font(theme::mono(10.0))
                                    .color(p.text_tertiary),
                                ),
                        );
                        scroll = scroll.child(table_row);
                        if cols_open
                            && let Some(columns) =
                                s.tree.columns.get(&(schema.clone(), table.name.clone()))
                        {
                            for column in columns {
                                let color = if column.is_primary_key {
                                    p.warning
                                } else {
                                    p.text_tertiary
                                };
                                scroll = scroll.child(
                                    row()
                                        .key(format!(
                                            "tree-col-{schema}-{}-{}",
                                            table.name, column.name
                                        ))
                                        .w_full()
                                        .h(22.0)
                                        .px(36.0)
                                        .gap(5.0)
                                        .center_y()
                                        .child(icon_el(
                                            if column.is_primary_key {
                                                Icon::Key
                                            } else {
                                                Icon::Column
                                            },
                                            10.0,
                                            color,
                                        ))
                                        .child(
                                            text(column.name.clone())
                                                .font(theme::mono(11.0))
                                                .color(p.text_secondary)
                                                .grow(1.0)
                                                .truncate(),
                                        )
                                        .child(
                                            text(column.data_type.clone())
                                                .font(theme::mono(9.5))
                                                .color(p.text_tertiary),
                                        ),
                                );
                            }
                        }
                    }
                    if !objects.views.is_empty() {
                        scroll = scroll.child(group_row(ui, "Views", objects.views.len()));
                    }
                    for view in objects.views {
                        let schema2 = schema.clone();
                        let name = view.clone();
                        let view_row = row()
                            .key(format!("tree-view-{schema}-{view}"))
                            .role("button")
                            .label(format!("Open view {schema}.{view}"))
                            .focusable(true)
                            .press_on_return()
                            .cursor(Cursor::Pointer)
                            .w_full()
                            .h(24.0)
                            .px(22.0)
                            .gap(5.0)
                            .center_y()
                            .radius(5.0)
                            .hover_fill(p.hover)
                            .on_press(move |s: &mut Esploro| {
                                s.open_table(schema2.clone(), name.clone())
                            })
                            .child(icon_el(Icon::View, 12.0, p.number))
                            .child(
                                text(view.clone())
                                    .font(theme::body())
                                    .color(p.text)
                                    .grow(1.0)
                                    .truncate(),
                            );
                        scroll = scroll.child(view_row);
                    }
                    if !objects.sequences.is_empty() {
                        scroll = scroll.child(group_row(ui, "Sequences", objects.sequences.len()));
                        for seq in &objects.sequences {
                            scroll = scroll.child(
                                row()
                                    .w_full()
                                    .h(24.0)
                                    .px(22.0)
                                    .gap(5.0)
                                    .center_y()
                                    .child(icon_el(Icon::Sequence, 12.0, p.enum_color))
                                    .child(text(seq.clone()).font(theme::body()).color(p.text)),
                            );
                        }
                    }
                    if !objects.functions.is_empty() {
                        scroll = scroll.child(group_row(ui, "Functions", objects.functions.len()));
                        for fun in &objects.functions {
                            scroll = scroll.child(
                                row()
                                    .w_full()
                                    .h(24.0)
                                    .px(22.0)
                                    .gap(5.0)
                                    .center_y()
                                    .child(icon_el(Icon::Function, 12.0, p.type_color))
                                    .child(
                                        text(fun.name.clone())
                                            .font(theme::mono(12.0))
                                            .color(p.text),
                                    )
                                    .child(
                                        text(fun.result_type.clone())
                                            .font(theme::mono(10.0))
                                            .color(p.text_tertiary),
                                    ),
                            );
                        }
                    }
                } else if loading {
                    scroll = scroll.child(
                        text("Loading…")
                            .font(theme::label())
                            .color(p.text_tertiary)
                            .px(24.0),
                    );
                }
            }
        }
    }

    // Saved queries
    if !s.saved_queries.is_empty() {
        scroll = scroll.child(el().w_full().h(1.0).my(6.0).fill(p.separator));
        scroll = scroll.child(
            row()
                .w_full()
                .h(28.0)
                .px(10.0)
                .gap(4.0)
                .center_y()
                .child(icon_el(Icon::ChevronDown, 10.0, p.text_secondary))
                .child(
                    text("Saved queries")
                        .font(theme::label())
                        .color(p.text_secondary)
                        .grow(1.0),
                ),
        );
        for q in &s.saved_queries {
            let id = q.id.clone();
            let name = q.name.clone();
            let open_name = q.name.clone();
            let sql = q.sql.clone();
            let del_id = q.id.clone();
            scroll = scroll.child(
                row()
                    .key(format!("saved-{}", q.id))
                    .w_full()
                    .h(24.0)
                    .px(8.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .hover_fill(p.hover)
                    .child(
                        el().key(format!("saved-open-{}", q.id))
                            .role("button")
                            .label(format!("Open saved query {name}"))
                            .focusable(true)
                            .press_on_return()
                            .cursor(Cursor::Pointer)
                            .grow(1.0)
                            .h(24.0)
                            .gap(5.0)
                            .center_y()
                            .on_press(move |s: &mut Esploro| {
                                s.open_query_tab(open_name.clone(), Some(&sql), Some(id.clone()));
                            })
                            .child(icon_el(Icon::Terminal, 11.0, p.text_tertiary))
                            .child(
                                text(name.clone())
                                    .font(theme::body())
                                    .color(p.text)
                                    .grow(1.0)
                                    .truncate(),
                            ),
                    )
                    .child(
                        el().key(format!("saved-del-{}", q.id))
                            .role("button")
                            .label(format!("Delete saved query {name}"))
                            .focusable(true)
                            .press_on_return()
                            .cursor(Cursor::Pointer)
                            .size(20.0, 20.0)
                            .center()
                            .radius(4.0)
                            .hover_fill(p.selected)
                            .on_press(move |s: &mut Esploro| {
                                s.confirm = Some(Confirm {
                                    title: "Delete saved query?".into(),
                                    detail: "This removes the saved query.".into(),
                                    action: ConfirmAction::DeleteSavedQuery(del_id.clone()),
                                });
                            })
                            .child(icon_el(Icon::X, 10.0, p.text_tertiary)),
                    ),
            );
        }
    }

    panel = panel.child(scroll);
    panel
}

fn group_row(ui: &Ui, label: &str, count: usize) -> El {
    let p = ui.p;
    row()
        .w_full()
        .h(24.0)
        .px(22.0)
        .gap(5.0)
        .center_y()
        .child(
            text(label.to_string())
                .font(theme::label())
                .color(p.text_tertiary)
                .grow(1.0),
        )
        .child(
            text(count.to_string())
                .font(theme::mono(10.0))
                .color(p.text_tertiary),
        )
}

fn connection_row(
    ui: &Ui,
    profile: &esploro_core::ConnectionProfile,
    meta: &str,
    connected: bool,
    is_demo: bool,
) -> El {
    let p = ui.p;
    let edit_id = profile.id.clone();
    let delete_id = profile.id.clone();
    let connect_id = profile.id.clone();
    let connect_label = if connected { "Open" } else { "Connect" };

    let mut actions = row().gap(2.0).center_y();
    actions = actions.child(
        el().key(format!("conn-connect-{}", profile.id))
            .role("button")
            .label(format!("Connect to {}", profile.display_name))
            .help(connect_label)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .size(22.0, 22.0)
            .center()
            .radius(5.0)
            .hover_fill(p.selected)
            .on_press(move |s: &mut Esploro| s.connect_profile(connect_id.clone()))
            .child(icon_el(
                Icon::Plug,
                12.0,
                if connected {
                    p.success
                } else {
                    p.text_secondary
                },
            )),
    );
    if !is_demo {
        actions = actions
            .child(
                el().key(format!("conn-edit-{}", profile.id))
                    .role("button")
                    .label(format!("Edit {}", profile.display_name))
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .size(22.0, 22.0)
                    .center()
                    .radius(5.0)
                    .hover_fill(p.selected)
                    .on_press(move |s: &mut Esploro| {
                        let profile = s.connections.iter().find(|p| p.id == edit_id).cloned();
                        s.open_connection_form(profile.as_ref());
                    })
                    .child(icon_el(Icon::Pencil, 11.0, p.text_secondary)),
            )
            .child(
                el().key(format!("conn-delete-{}", profile.id))
                    .role("button")
                    .label(format!("Delete {}", profile.display_name))
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .size(22.0, 22.0)
                    .center()
                    .radius(5.0)
                    .hover_fill(p.selected)
                    .on_press(move |s: &mut Esploro| {
                        s.confirm = Some(Confirm {
                            title: "Delete connection?".into(),
                            detail: "This removes the saved connection and its Keychain password."
                                .into(),
                            action: ConfirmAction::DeleteConnection(
                                delete_id.clone(),
                                String::new(),
                            ),
                        });
                    })
                    .child(icon_el(Icon::Trash, 11.0, p.text_secondary)),
            );
    }

    row()
        .key(format!("conn-{}", profile.id))
        .w_full()
        .px(8.0)
        .py(4.0)
        .gap(6.0)
        .center_y()
        .border_sides(
            [2.0, 0.0, 0.0, 0.0],
            if connected {
                p.accent
            } else {
                Color::TRANSPARENT
            },
        )
        .fill(if connected {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.hover)
        .child(
            el().size(8.0, 8.0)
                .radius(4.0)
                .fill(if connected {
                    p.success
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.5,
                    if connected {
                        p.success
                    } else {
                        p.border_strong
                    },
                ),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(0.0)
                .child(
                    text(profile.display_name.clone())
                        .font(theme::body())
                        .color(p.text)
                        .truncate(),
                )
                .child(
                    text(meta.to_string())
                        .font(theme::label())
                        .color(p.text_tertiary)
                        .truncate(),
                ),
        )
        .child(actions)
}

fn tab_bar(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let mut bar = row()
        .key("tabbar")
        .w_full()
        .h(36.0)
        .px(8.0)
        .pt(4.0)
        .gap(2.0)
        .items_end()
        .fill(p.sidebar)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.separator);
    for (index, tab) in s.tabs.iter().enumerate() {
        let active = index == s.active;
        let id = tab.id;
        let title = tab.title.clone();
        let icon = match &tab.kind {
            TabKind::Welcome => None,
            TabKind::Table(_) => Some(Icon::Table),
            TabKind::Query(_) => Some(Icon::Terminal),
            TabKind::Roles(_) => Some(Icon::User),
            TabKind::Settings => Some(Icon::Settings),
        };
        let mut item = row()
            .key(format!("tab-{id}"))
            .role("tab")
            .label(title.clone())
            .focusable(true)
            .focus_on_press()
            .cursor(Cursor::Pointer)
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if active { p.bg } else { Color::TRANSPARENT })
            .hover_fill(if active { p.bg } else { p.control })
            .on_press(move |s: &mut Esploro, _tx: &mut Tx| {
                if let Some(pos) = s.tabs.iter().position(|t| t.id == id) {
                    s.active = pos;
                }
            });
        if let Some(icon) = icon {
            item = item.child(icon_el(
                icon,
                11.0,
                if active {
                    p.text_secondary
                } else {
                    p.text_tertiary
                },
            ));
        }
        item = item
            .child(
                text(title)
                    .font(theme::body())
                    .color(if active { p.text } else { p.text_secondary })
                    .truncate(),
            )
            .child(
                el().key(format!("tab-close-{id}"))
                    .role("button")
                    .label("Close tab")
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .size(16.0, 16.0)
                    .center()
                    .radius(4.0)
                    .hover_fill(p.selected)
                    .on_press(move |s: &mut Esploro, _tx: &mut Tx| {
                        if let Some(pos) = s.tabs.iter().position(|t| t.id == id) {
                            s.tabs.remove(pos);
                            if s.tabs.is_empty() {
                                s.open_welcome();
                            } else if s.active >= s.tabs.len() {
                                s.active = s.tabs.len() - 1;
                            } else if pos < s.active {
                                s.active -= 1;
                            }
                        }
                    })
                    .child(icon_el(Icon::X, 9.0, p.text_tertiary)),
            );
        bar = bar.child(item);
    }
    bar = bar.child(el().grow(1.0));
    bar
}

fn content(s: &Esploro, ui: &Ui, cx: &mut Cx<Esploro>) -> El {
    let base = col().key("content").w_full().grow(1.0).min_h(0.0);
    let Some(tab) = s.tabs.get(s.active) else {
        return base.child(welcome(s, ui));
    };
    match &tab.kind {
        TabKind::Welcome => base.child(welcome(s, ui)),
        TabKind::Table(_) => base.child(crate::table_ui::view(s, ui, tab.id, cx)),
        TabKind::Query(_) => base.child(crate::query_ui::view(s, ui, tab.id, cx)),
        TabKind::Roles(_) => base.child(crate::roles_ui::view(s, ui, tab.id, cx)),
        TabKind::Settings => base.child(crate::settings_ui::view(s, ui, cx)),
    }
}

fn status_bar(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let mut bar = row()
        .key("statusbar")
        .w_full()
        .h(22.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .fill(p.sidebar)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.separator);
    if let Some(session) = &s.session {
        bar = bar
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.success))
            .child(
                text(session.label.clone())
                    .font(theme::label())
                    .color(p.text_secondary),
            )
            .child(text("/").font(theme::label()).color(p.text_tertiary))
            .child(
                text(session.database.clone())
                    .font(theme::label())
                    .color(p.text_tertiary),
            );
    } else {
        bar = bar.child(
            text("No connection")
                .font(theme::label())
                .color(p.text_tertiary),
        );
    }
    bar = bar.child(el().grow(1.0));
    if let Some(tab) = s.tabs.get(s.active)
        && let Some(view) = tab.table()
        && let Some(data) = &view.data
    {
        let count = view
            .count
            .as_ref()
            .map(|c| c.count.to_string())
            .unwrap_or_else(|| data.rows.len().to_string());
        bar = bar
            .child(
                text(format!("{count} rows"))
                    .font(theme::label())
                    .color(p.text_secondary),
            )
            .child(
                text(format!("{} ms", data.execution_ms))
                    .font(theme::label())
                    .color(p.text_tertiary),
            );
    }
    bar
}

fn welcome(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let mut list = col().w_full().gap(4.0);

    let demo = crate::demo::DemoDb::profile();
    list = list.child(welcome_connection(
        ui,
        &demo,
        "Local demo database with mock storefront data",
        true,
    ));

    for profile in &s.connections {
        list = list.child(welcome_connection(
            ui,
            profile,
            &format!(
                "{} · {}:{}",
                match profile.driver {
                    esploro_core::DbDriver::Postgres => "PostgreSQL",
                    esploro_core::DbDriver::Mysql => "MySQL",
                },
                profile.host.clone().unwrap_or_else(|| "localhost".into()),
                profile.port
            ),
            false,
        ));
    }

    let page = col()
        .key("welcome")
        .w(360.0)
        .gap(0.0)
        .child(icon_el(Icon::Database, 30.0, p.text_tertiary))
        .child(el().h(14.0))
        .child(text("Esploro").font(theme::display()).color(p.text))
        .child(el().h(6.0))
        .child(
            text("A fast SQL client for PostgreSQL, MySQL and MariaDB.")
                .font(theme::body())
                .color(p.text_secondary)
                .wrap(),
        )
        .child(el().h(22.0))
        .child(list)
        .child(el().h(20.0))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .justify_between()
                .child(
                    ghost_button(ui, "welcome-new-connection", "New Connection")
                        .on_press(|s: &mut Esploro| s.open_connection_form(None)),
                )
                .child(ghost_button(ui, "welcome-settings", "Settings").on_press(
                    |s: &mut Esploro| {
                        s.settings_section = SettingsSection::Mcp;
                        s.open_settings();
                    },
                )),
        );

    col()
        .key("welcome-wrap")
        .w_full()
        .h_full()
        .scroll(rune::ScrollSpec::default())
        .items_center()
        .pt(96.0)
        .child(page)
}

fn welcome_connection(
    ui: &Ui,
    profile: &esploro_core::ConnectionProfile,
    meta: &str,
    is_demo: bool,
) -> El {
    let p = ui.p;
    let id = profile.id.clone();
    row()
        .key(format!("welcome-conn-{}", profile.id))
        .role("button")
        .label(format!("Connect to {}", profile.display_name))
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w_full()
        .min_h(44.0)
        .px(10.0)
        .py(7.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .hover_fill(p.hover)
        .on_press(move |s: &mut Esploro| s.connect_profile(id.clone()))
        .child(
            el().size(28.0, 28.0)
                .center()
                .radius(6.0)
                .fill(p.inset)
                .border(1.0, p.separator)
                .child(icon_el(
                    Icon::Database,
                    15.0,
                    if is_demo { p.success } else { p.text_secondary },
                )),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(1.0)
                .child(
                    text(profile.display_name.clone())
                        .font(theme::body())
                        .color(p.text)
                        .truncate(),
                )
                .child(
                    text(meta.to_string())
                        .font(theme::label())
                        .color(p.text_tertiary)
                        .truncate(),
                ),
        )
        .child(icon_el(Icon::ChevronRight, 12.0, p.text_tertiary))
}

fn overlays(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let mut layer = col().key("overlays").absolute(0.0, 0.0).w_full().h_full();
    if let Some(form) = &s.form {
        let _ = form;
    }
    if s.form.is_some() {
        layer = layer.child(crate::connections_ui::form_modal(s, ui));
    }
    if s.confirm.is_some() {
        layer = layer.child(confirm_modal(s, ui));
    }
    if s.palette.is_some() {
        layer = layer.child(palette_modal(s, ui));
    }
    if let Some(toast) = &s.toast {
        let fill = if toast.error { p.danger } else { p.bg };
        let ink = if toast.error { Color::WHITE } else { p.text };
        let message = toast.message.clone();
        layer = layer.child(
            col()
                .key("toast-layer")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .padding(24.0)
                .justify_end()
                .items_center()
                .hover_passes_below()
                .child(
                    row()
                        .key("toast")
                        .role("status")
                        .px(12.0)
                        .py(8.0)
                        .radius(8.0)
                        .fill(fill)
                        .border(1.0, p.separator)
                        .on_press(|s: &mut Esploro| s.toast = None)
                        .child(text(message).font(theme::body()).color(ink)),
                ),
        );
    }
    layer
}

type Command = (&'static str, fn(&mut Esploro));

const COMMANDS: [Command; 13] = [
    ("New Connection", |s| s.open_connection_form(None)),
    ("New Query", |s| s.open_query_tab("Query", None, None)),
    ("Roles", |s| s.open_roles()),
    ("Settings", |s| s.open_settings()),
    ("Appearance", |s| {
        s.settings_section = SettingsSection::Appearance;
        s.open_settings();
    }),
    ("Editor", |s| {
        s.settings_section = SettingsSection::Editor;
        s.open_settings();
    }),
    ("Data Grid", |s| {
        s.settings_section = SettingsSection::DataGrid;
        s.open_settings();
    }),
    ("MCP", |s| {
        s.settings_section = SettingsSection::Mcp;
        s.open_settings();
    }),
    ("MCP Activity", |s| {
        s.settings_section = SettingsSection::McpActivity;
        s.open_settings();
    }),
    ("License", |s| {
        s.settings_section = SettingsSection::License;
        s.open_settings();
    }),
    ("About", |s| {
        s.settings_section = SettingsSection::About;
        s.open_settings();
    }),
    ("Toggle Theme", |s| {
        let next = if s.dark {
            "tairiki-light"
        } else {
            "tairiki-dark"
        };
        s.update_settings(|p| p.ui.theme = next.to_string());
        s.dark = !s.dark;
    }),
    ("Disconnect", |s| s.disconnect()),
];

fn palette_modal(s: &Esploro, ui: &Ui) -> El {
    let Some(query) = &s.palette else {
        return el();
    };
    let p = ui.p;
    let needle = query.text.trim().to_lowercase();
    let scrim = el()
        .key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.3))
        .hover_passes_below()
        .on_press(|s: &mut Esploro| s.palette = None);
    let mut list = col().w_full().gap(1.0);
    let mut shown = 0;
    for (index, (label, run)) in COMMANDS.iter().enumerate() {
        if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
            continue;
        }
        shown += 1;
        list = list.child(
            el().key(format!("palette-cmd-{index}"))
                .role("button")
                .label(*label)
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .w_full()
                .h(30.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .hover_fill(p.hover)
                .on_press(move |s: &mut Esploro, _tx: &mut Tx| {
                    s.palette = None;
                    run(s);
                })
                .child(text(*label).font(theme::body()).color(p.text)),
        );
    }
    if shown == 0 {
        list = list.child(
            text("No matching commands")
                .font(theme::label())
                .color(p.text_secondary)
                .padding(8.0),
        );
    }
    let card = col()
        .key("palette-card")
        .role("dialog")
        .label("Command palette")
        .w(460.0)
        .max_h(420.0)
        .gap(6.0)
        .padding(8.0)
        .radius(10.0)
        .fill(p.bg)
        .border(1.0, p.separator)
        .child(
            text_input(query, theme::body())
                .key("palette-input")
                .label("Command")
                .placeholder("Search commands…", p.text_tertiary)
                .color(p.text)
                .h(32.0)
                .px(8.0)
                .radius(6.0)
                .fill(p.control)
                .border(1.0, Color::TRANSPARENT)
                .focus_border(p.accent.alpha(0.4))
                .autofocus()
                .on_edit(|s: &mut Esploro| s.palette.as_mut().unwrap()),
        )
        .child(list.scroll(rune::ScrollSpec::default()).max_h(320.0));
    col()
        .key("palette-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .pt(86.0)
        .child(scrim)
        .child(card)
}

fn confirm_modal(s: &Esploro, ui: &Ui) -> El {
    let Some(confirm) = &s.confirm else {
        return el();
    };
    let p = ui.p;
    let scrim = el()
        .key("confirm-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.4))
        .on_press(|s: &mut Esploro| s.confirm = None);
    let dialog = col()
        .key("confirm-dialog")
        .role("dialog")
        .label(confirm.title.clone())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(
            col()
                .key("confirm-card")
                .w(400.0)
                .gap(0.0)
                .radius(10.0)
                .fill(p.bg)
                .border(1.0, p.separator)
                .padding(20.0)
                .child(
                    text(confirm.title.clone())
                        .font(theme::title())
                        .color(p.text),
                )
                .child(el().h(8.0))
                .child(
                    text(confirm.detail.clone())
                        .font(theme::body())
                        .color(p.text_secondary)
                        .wrap(),
                )
                .child(el().h(18.0))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .justify_end()
                        .child(
                            ghost_button(ui, "confirm-cancel", "Cancel")
                                .on_press(|s: &mut Esploro| s.confirm = None),
                        )
                        .child(
                            primary_button(ui, "confirm-ok", "Confirm")
                                .on_press(|s: &mut Esploro| s.run_confirm()),
                        ),
                ),
        );
    col().child(scrim).child(dialog)
}

impl Esploro {
    pub fn run_confirm(&mut self) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        match confirm.action {
            ConfirmAction::DeleteConnection(id, _name) => {
                let dir = self.dir.clone();
                let core = self.core.clone();
                let deleted_id = id.clone();
                self.spawn(async move {
                    let result =
                        esploro_core::connections::delete_connection(&dir, id, &core).await;
                    let connections = esploro_core::connections::list_connections(&dir).await.ok();
                    move |s: &mut Esploro| match result {
                        Ok(()) => {
                            if let Some(connections) = connections {
                                s.connections = connections;
                            }
                            if s.session
                                .as_ref()
                                .is_some_and(|sess| sess.connection_id == deleted_id)
                            {
                                s.session = None;
                                s.tree = crate::TreeState::default();
                            }
                            s.toast("Connection deleted", false);
                        }
                        Err(e) => s.toast(format!("Could not delete connection: {e}"), true),
                    }
                });
            }
            ConfirmAction::DeleteRow {
                tab_id,
                schema: _,
                table: _,
                row,
            } => {
                self.delete_table_row(tab_id, row);
            }
            ConfirmAction::DropRole { tab_id, name } => {
                self.drop_role(tab_id, name);
            }
            ConfirmAction::ReplaceMcpToken => {
                self.replace_mcp_token();
            }
            ConfirmAction::DeleteSavedQuery(id) => {
                let dir = self.dir.clone();
                self.spawn(async move {
                    let result = esploro_core::saved_queries::delete_saved_query(&dir, id).await;
                    let queries = esploro_core::saved_queries::list_saved_queries(&dir)
                        .await
                        .ok();
                    move |s: &mut Esploro| match result {
                        Ok(()) => {
                            if let Some(queries) = queries {
                                s.saved_queries = queries;
                            }
                            s.toast("Saved query deleted", false);
                        }
                        Err(e) => s.toast(format!("Could not delete saved query: {e}"), true),
                    }
                });
            }
        }
    }
}
