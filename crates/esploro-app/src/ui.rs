use crate::theme;
use crate::{Confirm, ConfirmAction, Esploro, SettingsSection, TabKind};
use rune::tok::{self, type_};
use rune::{Color, Cursor, Cx, El, Tx, col, el, row, text, text_input};
use rune_kit::Kit;

pub struct Ui {
    pub dark: bool,
    pub t: tok::Theme,
    pub accent: Color,
    pub kit: Kit,
}

impl Ui {
    pub fn new(dark: bool) -> Self {
        Self {
            dark,
            t: tok::theme(dark),
            accent: theme::accent(dark),
            kit: theme::kit(dark),
        }
    }
}

pub fn poll(_s: &mut Esploro, _now: f64, _tx: &mut Tx) -> bool {
    false
}

pub fn on_key(s: &mut Esploro, ev: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command('k') {
        s.palette = Some(rune::TextEdit::default());
        tx.instant();
        return true;
    }
    if ev.key == rune::Key::Escape && s.palette.is_some() {
        s.palette = None;
        tx.instant();
        return true;
    }
    false
}

pub fn button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    let key = key.into();
    let t = &ui.t;
    el().key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(28.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(t.control_off)
        .hover_fill(t.hover)
        .press_fill(t.press)
        .child(text(label).font(type_::LABEL).color(t.text))
}

pub fn primary_button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    let key = key.into();
    let _t = &ui.t;
    el().key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(ui.accent)
        .hover_fill(ui.accent.brightness(1.08))
        .press_fill(ui.accent.brightness(0.92))
        .child(text(label).font(type_::LABEL).color(Color::WHITE))
}

pub fn ghost_button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    let label = label.into();
    let key = key.into();
    let t = &ui.t;
    el().key(key)
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(26.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .hover_fill(t.hover)
        .press_fill(t.press)
        .child(text(label).font(type_::LABEL).color(t.text_secondary))
}

pub fn view(s: &Esploro, cx: &mut Cx<Esploro>) -> El {
    let ui = Ui::new(s.dark);
    let t = &ui.t;

    let main = col()
        .key("main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(t.bg)
        .child(topbar(s, &ui))
        .child(tab_bar(s, &ui))
        .child(content(s, &ui, cx));

    let mut root = row()
        .key("root")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(sidebar(s, &ui))
        .child(main);

    root = root.child(overlays(s, &ui));
    root
}

fn topbar(s: &Esploro, ui: &Ui) -> El {
    let t = &ui.t;
    let session_label = match &s.session {
        Some(session) => format!("{} · {}", session.label, session.database),
        None => "Not connected".to_string(),
    };
    let mut bar = row()
        .key("topbar")
        .w_full()
        .h(42.0)
        .px(14.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
        .child(text("Esploro").font(type_::TITLE).color(t.text))
        .child(
            text(session_label)
                .font(type_::LABEL)
                .color(t.text_secondary)
                .grow(1.0)
                .truncate(),
        );

    if s.session.is_some() {
        bar = bar.child(
            ghost_button(ui, "top-roles", "Roles").on_press(|s: &mut Esploro| s.open_roles()),
        );
        bar = bar.child(
            ghost_button(ui, "top-new-query", "New Query")
                .on_press(|s: &mut Esploro| s.open_query_tab("Query", None, None)),
        );
        bar = bar.child(
            ghost_button(ui, "top-disconnect", "Disconnect")
                .on_press(|s: &mut Esploro| s.disconnect()),
        );
    } else if s.connecting {
        bar = bar.child(
            text("Connecting…")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    bar.child(
        ghost_button(ui, "top-settings", if s.dark { "Light" } else { "Dark" }).on_press(
            |s: &mut Esploro| {
                let next = if s.dark {
                    "tairiki-light"
                } else {
                    "tairiki-dark"
                };
                s.update_settings(|p| p.ui.theme = next.to_string());
                s.dark = !s.dark;
            },
        ),
    )
    .child(
        ghost_button(ui, "top-open-settings", "Settings")
            .on_press(|s: &mut Esploro| s.open_settings()),
    )
}

fn tab_bar(s: &Esploro, ui: &Ui) -> El {
    let t = &ui.t;
    let mut bar = row()
        .key("tabbar")
        .w_full()
        .h(36.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .fill(t.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.separator);
    for (index, tab) in s.tabs.iter().enumerate() {
        let active = index == s.active;
        let id = tab.id;
        let title = tab.title.clone();
        let kind = match &tab.kind {
            TabKind::Welcome => "welcome",
            TabKind::Table(_) => "table",
            TabKind::Query(_) => "query",
            TabKind::Roles(_) => "roles",
            TabKind::Settings => "settings",
        };
        let fill = if active { t.card } else { Color::TRANSPARENT };
        bar = bar.child(
            row()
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
                .fill(fill)
                .hover_fill(t.hover)
                .on_press(move |s: &mut Esploro, _tx: &mut Tx| {
                    if let Some(pos) = s.tabs.iter().position(|t| t.id == id) {
                        s.active = pos;
                    }
                })
                .child(text(title).font(type_::LABEL).color(t.text))
                .child(
                    el().key(format!("tab-close-{id}"))
                        .role("button")
                        .label("Close tab".to_string())
                        .focusable(true)
                        .press_on_return()
                        .cursor(Cursor::Pointer)
                        .size(18.0, 18.0)
                        .center()
                        .radius(9.0)
                        .hover_fill(t.hover)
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
                        .child(text("×").font(type_::LABEL).color(t.text_secondary)),
                ),
        );
        let _ = kind;
    }
    bar = bar.child(el().grow(1.0));
    bar = bar.child(
        ghost_button(ui, "tabbar-new-query", "+ Query")
            .on_press(|s: &mut Esploro| s.open_query_tab("Query", None, None)),
    );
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

fn sidebar(s: &Esploro, ui: &Ui) -> El {
    let t = &ui.t;
    if !s.sidebar {
        return el().key("sidebar-hidden").w(0.0).h_full();
    }
    let mut panel = col()
        .key("sidebar")
        .w(264.0)
        .h_full()
        .fill(t.card)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.separator);

    panel = panel.child(
        row()
            .w_full()
            .h(42.0)
            .px(12.0)
            .center_y()
            .gap(6.0)
            .child(
                text("Connections")
                    .font(type_::SECTION)
                    .color(t.text_secondary)
                    .grow(1.0),
            )
            .child(
                ghost_button(ui, "sidebar-toggle", "‹")
                    .on_press(|s: &mut Esploro| s.sidebar = !s.sidebar),
            ),
    );

    panel = panel.child(
        row().w_full().px(10.0).pb(8.0).child(
            ghost_button(ui, "new-connection", "+ New Connection")
                .grow(1.0)
                .on_press(|s: &mut Esploro| s.open_connection_form(None)),
        ),
    );

    let list = col()
        .key("connection-list")
        .w_full()
        .gap(2.0)
        .px(8.0)
        .scroll(rune::ScrollSpec::default())
        .grow(1.0)
        .min_h(0.0);

    let mut connections = list;
    if s.connections.is_empty() {
        connections = connections.child(
            text("No saved connections yet.")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .px(6.0)
                .py(8.0),
        );
    }
    for profile in &s.connections {
        let id = profile.id.clone();
        let connected = s
            .session
            .as_ref()
            .is_some_and(|sess| sess.connection_id == profile.id);
        let name = profile.display_name.clone();
        let meta = format!(
            "{} · {}:{}",
            match profile.driver {
                esploro_core::DbDriver::Postgres => "PostgreSQL",
                esploro_core::DbDriver::Mysql => "MySQL",
            },
            profile
                .host
                .clone()
                .or(profile.socket_path.clone())
                .unwrap_or_default(),
            profile.port
        );
        let edit_id = profile.id.clone();
        let delete_id = profile.id.clone();
        let row_fill = if connected {
            ui.accent.alpha(0.14)
        } else {
            Color::TRANSPARENT
        };
        connections = connections.child(
            row()
                .key(format!("conn-{}", profile.id))
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(row_fill)
                .hover_fill(t.hover)
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .gap(1.0)
                        .child(text(name).font(type_::LABEL).color(t.text).truncate())
                        .child(
                            text(meta)
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .truncate(),
                        ),
                )
                .child(
                    ghost_button(
                        ui,
                        format!("conn-connect-{}", profile.id),
                        if connected { "Open" } else { "Connect" },
                    )
                    .on_press(move |s: &mut Esploro| s.connect_profile(id.clone())),
                )
                .child(
                    ghost_button(ui, format!("conn-edit-{}", profile.id), "Edit").on_press(
                        move |s: &mut Esploro| {
                            let profile = s.connections.iter().find(|p| p.id == edit_id).cloned();
                            s.open_connection_form(profile.as_ref());
                        },
                    ),
                )
                .child(
                    ghost_button(ui, format!("conn-delete-{}", profile.id), "Delete").on_press(
                        move |s: &mut Esploro| {
                            s.confirm = Some(Confirm {
                                title: "Delete connection?".into(),
                                detail:
                                    "This removes the saved connection and its Keychain password."
                                        .into(),
                                action: ConfirmAction::DeleteConnection(
                                    delete_id.clone(),
                                    String::new(),
                                ),
                            });
                        },
                    ),
                ),
        );
    }
    panel = panel.child(connections);

    if let Some(session) = &s.session {
        let mut tree = col()
            .key("schema-tree")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(rune::ScrollSpec::default())
            .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
            .px(8.0)
            .py(8.0)
            .gap(2.0);
        tree = tree.child(
            row()
                .w_full()
                .px(4.0)
                .pb(4.0)
                .gap(4.0)
                .center_y()
                .child(
                    text("Schema")
                        .font(type_::SECTION)
                        .color(t.text_secondary)
                        .grow(1.0),
                )
                .child(ghost_button(ui, "tree-refresh", "Refresh").on_press(
                    move |s: &mut Esploro| {
                        let schemas = s.tree.schemas.clone();
                        s.tree.objects.clear();
                        s.tree.columns.clear();
                        for schema in schemas {
                            s.tree.expanded.remove(&format!("s:{schema}"));
                        }
                        let list = s.tree.schemas.clone();
                        for schema in list {
                            s.toggle_schema(schema);
                        }
                    },
                ))
                .child(
                    ghost_button(ui, "tree-roles", "Roles")
                        .on_press(|s: &mut Esploro| s.open_roles()),
                ),
        );
        if let Some(err) = &s.tree.error {
            tree = tree.child(
                text(err.clone())
                    .font(type_::LABEL)
                    .color(ui.accent)
                    .px(4.0),
            );
        }
        for schema in &s.tree.schemas {
            let schema_key = schema.clone();
            let expanded = s.tree.expanded.contains(&format!("s:{schema}"));
            let loading = s.tree.loading.contains(&format!("s:{schema}"));
            tree = tree.child(
                el().key(format!("tree-schema-{schema}"))
                    .role("button")
                    .label(format!("Schema {schema}"))
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .h(26.0)
                    .px(6.0)
                    .center_y()
                    .radius(5.0)
                    .hover_fill(t.hover)
                    .on_press(move |s: &mut Esploro| s.toggle_schema(schema_key.clone()))
                    .child(
                        text(format!(
                            "{} {}{}",
                            if expanded { "▾" } else { "▸" },
                            schema,
                            if loading { " …" } else { "" }
                        ))
                        .font(type_::LABEL)
                        .color(t.text),
                    ),
            );
            if expanded {
                if let Some(objects) = s.tree.objects.get(schema.as_str()).cloned() {
                    if !objects.tables.is_empty() {
                        tree = tree.child(
                            text(format!("Tables ({})", objects.tables.len()))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .px(14.0)
                                .py(3.0),
                        );
                    }
                    for table in objects.tables {
                        let schema2 = schema.clone();
                        let table_name = table.name.clone();
                        let col_key = format!("t:{}.{}", schema, table_name);
                        let cols_open = s.tree.expanded.contains(&col_key);
                        let cols_loading = s.tree.loading.contains(&col_key);
                        let mut table_row = row()
                            .key(format!("tree-table-{schema}-{}", table.name))
                            .w_full()
                            .min_h(24.0)
                            .px(12.0)
                            .gap(4.0)
                            .center_y()
                            .radius(5.0)
                            .hover_fill(t.hover);
                        table_row = table_row.child(
                            ghost_button(
                                ui,
                                format!("tree-cols-{schema}-{}", table.name),
                                if cols_loading {
                                    "…"
                                } else if cols_open {
                                    "▾"
                                } else {
                                    "▸"
                                },
                            )
                            .on_press(move |s: &mut Esploro| {
                                s.toggle_table_columns(schema2.clone(), s_table_name(&table_name))
                            }),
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
                                .px(4.0)
                                .grow(1.0)
                                .center_y()
                                .radius(4.0)
                                .on_press(move |s: &mut Esploro| {
                                    s.open_table(schema3.clone(), tname.clone())
                                })
                                .child(
                                    text(table.name.clone())
                                        .font(type_::BODY)
                                        .color(t.text)
                                        .truncate(),
                                ),
                        );
                        tree = tree.child(table_row);
                        if cols_open
                            && let Some(columns) =
                                s.tree.columns.get(&(schema.clone(), table.name.clone()))
                        {
                            for column in columns {
                                tree = tree.child(
                                    text(format!("{}: {}", column.name, column.data_type))
                                        .font(type_::LABEL)
                                        .color(t.text_secondary)
                                        .px(30.0)
                                        .py(2.0),
                                );
                            }
                        }
                    }
                    if !objects.views.is_empty() {
                        tree = tree.child(
                            text(format!("Views ({})", objects.views.len()))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .px(14.0)
                                .py(3.0),
                        );
                    }
                    for view in objects.views {
                        let schema2 = schema.clone();
                        let name = view.clone();
                        tree = tree.child(
                            el().key(format!("tree-view-{schema}-{view}"))
                                .role("button")
                                .label(format!("Open view {schema}.{view}"))
                                .focusable(true)
                                .press_on_return()
                                .cursor(Cursor::Pointer)
                                .w_full()
                                .h(24.0)
                                .px(18.0)
                                .center_y()
                                .radius(5.0)
                                .hover_fill(t.hover)
                                .on_press(move |s: &mut Esploro| {
                                    s.open_table(schema2.clone(), name.clone())
                                })
                                .child(text(view).font(type_::BODY).color(t.text)),
                        );
                    }
                    if !objects.sequences.is_empty() {
                        tree = tree.child(
                            text(format!("Sequences ({})", objects.sequences.len()))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .px(14.0)
                                .py(3.0),
                        );
                    }
                    if !objects.functions.is_empty() {
                        tree = tree.child(
                            text(format!("Functions ({})", objects.functions.len()))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .px(14.0)
                                .py(3.0),
                        );
                    }
                } else if loading {
                    tree = tree.child(
                        text("Loading…")
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .px(14.0),
                    );
                }
            }
        }
        let _ = session;
        panel = panel.child(tree);
    }

    if !s.saved_queries.is_empty() {
        let mut saved = col()
            .key("saved-queries")
            .w_full()
            .max_h(180.0)
            .scroll(rune::ScrollSpec::default())
            .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
            .px(8.0)
            .py(6.0)
            .gap(2.0);
        saved = saved.child(
            text("Saved queries")
                .font(type_::SECTION)
                .color(t.text_secondary)
                .px(6.0)
                .py(3.0),
        );
        for q in &s.saved_queries {
            let id = q.id.clone();
            let name = q.name.clone();
            let open_name = q.name.clone();
            let sql = q.sql.clone();
            let mut row_el = row()
                .key(format!("saved-{}", q.id))
                .w_full()
                .h(24.0)
                .px(4.0)
                .center_y()
                .gap(4.0)
                .radius(4.0)
                .hover_fill(t.hover);
            row_el = row_el.child(
                el().key(format!("saved-open-{}", q.id))
                    .role("button")
                    .label(format!("Open saved query {name}"))
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .grow(1.0)
                    .h(24.0)
                    .px(4.0)
                    .center_y()
                    .on_press(move |s: &mut Esploro| {
                        s.open_query_tab(open_name.clone(), Some(&sql), Some(id.clone()));
                    })
                    .child(
                        text(name.clone())
                            .font(type_::LABEL)
                            .color(t.text)
                            .truncate(),
                    ),
            );
            let del_id = q.id.clone();
            row_el = row_el.child(
                ghost_button(ui, format!("saved-del-{}", q.id), "×").on_press(
                    move |s: &mut Esploro| {
                        let id = del_id.clone();
                        s.confirm = Some(Confirm {
                            title: "Delete saved query?".into(),
                            detail: "This removes the saved query.".into(),
                            action: ConfirmAction::DeleteSavedQuery(id),
                        });
                    },
                ),
            );
            saved = saved.child(row_el);
        }
        panel = panel.child(saved);
    }

    panel
}

fn s_table_name(name: &str) -> String {
    name.to_string()
}

fn welcome(s: &Esploro, ui: &Ui) -> El {
    let t = &ui.t;
    let mut page = col()
        .key("welcome")
        .w_full()
        .h_full()
        .center()
        .gap(12.0)
        .px(40.0);
    page = page.child(
        text("Esploro")
            .font(rune::TextStyle::new(28.0, 700.0))
            .color(t.text),
    );
    page = page.child(
        text("A native database client for PostgreSQL, MySQL and MariaDB.")
            .font(type_::BODY)
            .color(t.text_secondary),
    );
    if s.connections.is_empty() {
        page = page.child(
            primary_button(ui, "welcome-new-connection", "New Connection")
                .on_press(|s: &mut Esploro| s.open_connection_form(None)),
        );
    } else {
        let mut list = col().gap(6.0).w(420.0);
        for profile in &s.connections {
            let id = profile.id.clone();
            list = list.child(
                row()
                    .key(format!("welcome-conn-{}", profile.id))
                    .w_full()
                    .h(40.0)
                    .px(12.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(t.card)
                    .border(1.0, t.card_border)
                    .child(
                        text(profile.display_name.clone())
                            .font(type_::BODY)
                            .color(t.text)
                            .grow(1.0),
                    )
                    .child(
                        primary_button(ui, format!("welcome-connect-{}", profile.id), "Connect")
                            .on_press(move |s: &mut Esploro| s.connect_profile(id.clone())),
                    ),
            );
        }
        page = page.child(list);
    }
    page = page.child(ghost_button(ui, "welcome-settings", "Settings").on_press(
        |s: &mut Esploro| {
            s.settings_section = SettingsSection::Mcp;
            s.open_settings();
        },
    ));
    el().key("welcome-wrap")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .child(page)
}

fn overlays(s: &Esploro, ui: &Ui) -> El {
    let mut layer = col().key("overlays").absolute(0.0, 0.0).w_full().h_full();
    if let Some(toast) = &s.toast {
        let fill = if toast.error {
            rune::oklch(0.55, 0.18, 25.0)
        } else {
            ui.t.card
        };
        let ink = if toast.error { Color::WHITE } else { ui.t.text };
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
                        .px(14.0)
                        .py(8.0)
                        .radius(8.0)
                        .fill(fill)
                        .border(1.0, ui.t.card_border)
                        .on_press(|s: &mut Esploro| s.toast = None)
                        .child(text(message).font(type_::LABEL).color(ink)),
                ),
        );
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
    let t = &ui.t;
    let needle = query.text.trim().to_lowercase();
    let scrim = el()
        .key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.25))
        .on_press(|s: &mut Esploro| s.palette = None);
    let mut list = col().w_full().gap(2.0);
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
                .hover_fill(t.hover)
                .on_press(move |s: &mut Esploro, _tx: &mut Tx| {
                    s.palette = None;
                    run(s);
                })
                .child(text(*label).font(type_::BODY).color(t.text)),
        );
    }
    if shown == 0 {
        list = list.child(
            text("No matching commands")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .padding(8.0),
        );
    }
    let card = col()
        .key("palette-card")
        .role("dialog")
        .label("Command palette")
        .w(440.0)
        .max_h(420.0)
        .gap(8.0)
        .padding(12.0)
        .radius(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            text_input(query, type_::BODY)
                .key("palette-input")
                .label("Command")
                .placeholder("Type a command…", t.text_secondary)
                .color(t.text)
                .h(30.0)
                .px(8.0)
                .radius(6.0)
                .fill(t.bg)
                .border(1.0, t.card_border)
                .focus_border(ui.accent)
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
        .pt(80.0)
        .child(scrim)
        .child(card)
}

fn confirm_modal(s: &Esploro, ui: &Ui) -> El {
    let Some(confirm) = &s.confirm else {
        return el();
    };
    let t = &ui.t;
    let scrim = el()
        .key("confirm-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.35))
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
                .w(420.0)
                .gap(12.0)
                .padding(20.0)
                .radius(10.0)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(text(confirm.title.clone()).font(type_::TITLE).color(t.text))
                .child(
                    text(confirm.detail.clone())
                        .font(type_::BODY)
                        .color(t.text_secondary),
                )
                .child(
                    row()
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
