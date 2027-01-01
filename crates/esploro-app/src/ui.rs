use crate::icons::{Icon, icon_el};
use crate::theme::{self, Palette};
use crate::{Confirm, ConfirmAction, Esploro, GridTarget, SettingsSection, TabKind};
use rune::tok;
use rune::{
    Align, Color, Cursor, Cx, El, Key, KeyEvent, PointerPress, PopupItem, PopupMenu, Tx, col, el,
    row, text, text_input,
};
use rune_kit::{Kit, Menu, ScrollBar};

pub const BAR_H: f32 = 48.0;
const SIDEBAR_W: f32 = 260.0;

pub struct Ui {
    pub dark: bool,
    pub hair: f32,
    pub t: tok::Theme,
    pub p: Palette,
    pub accent: Color,
    pub kit: Kit,
}

impl Ui {
    pub fn new(dark: bool, hair: f32) -> Self {
        let p = theme::palette(dark);
        Self {
            dark,
            hair,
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
        s.palette_pick = 0;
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
        .h(28.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(p.control)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .press_scale(0.97)
        .child(text(label).font(theme::label()).color(p.text))
}

pub fn primary_button(ui: &Ui, key: impl Into<String>, label: impl Into<String>) -> El {
    primary_action(ui, key, label.into(), None)
}

pub fn run_button(ui: &Ui, key: String, running: bool) -> El {
    let label = if running { "Running…" } else { "Run" };
    primary_action(ui, key, label.into(), Some(Icon::Play))
        .h(32.0)
        .disabled(running)
        .opacity(if running { 0.65 } else { 1.0 })
}

fn primary_action(ui: &Ui, key: impl Into<String>, label: String, icon: Option<Icon>) -> El {
    let key = key.into();
    let p = ui.p;
    let mut button = row()
        .key(key)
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
        .fill(p.accent)
        .hover_fill(p.accent_hover)
        .press_fill(p.accent_hover)
        .press_scale(0.96);
    if let Some(icon) = icon {
        button = button.gap(6.0).child(icon_el(icon, 14.0, p.inverse));
    }
    button.child(text(label).font(theme::label()).color(p.inverse))
}

pub fn workspace_toolbar(ui: &Ui, key: String) -> El {
    row()
        .key(key)
        .w_full()
        .h(48.0)
        .px(16.0)
        .gap(8.0)
        .center_y()
        .fill(ui.p.bg)
        .border_sides([0.0, 0.0, ui.hair, 0.0], ui.p.separator)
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
        .h(28.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .press_scale(0.97)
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
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .press_scale(0.94)
        .child(icon_el(icon, 17.0, p.text_secondary))
}

pub fn view(s: &Esploro, cx: &mut Cx<Esploro>) -> El {
    cx.keyboard_focus_only();
    let hair = if cx.env().scale >= 1.5 { 0.5 } else { 1.0 };
    let dark = if s.prefs.ui.theme == "system" {
        cx.system_dark()
    } else {
        s.dark
    };
    let ui = Ui::new(dark, hair);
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
        .child(body)
        .child(overlays(s, &ui));
    if let Some(assist) = crate::table_ui::where_assist(s, &ui) {
        root = root.child(assist);
    }
    if let Some(request) = &s.menu {
        let mut layer = Vec::new();
        Menu::from_popup_menu(
            "menu",
            request,
            |s: &mut Esploro, picked: Option<&str>, tx: &mut Tx| {
                s.menu = None;
                tx.resolve_popup_menu(picked);
            },
        )
        .build(&ui.kit, &mut layer);
        root = root.children(layer);
    }
    root.time_scale(theme::PACE)
}

fn topbar(s: &Esploro, ui: &Ui, lights: f32) -> El {
    let p = ui.p;
    let mut bar = row()
        .key("topbar")
        .w_full()
        .h(BAR_H)
        .fill(p.bg)
        .border_sides([0.0, 0.0, ui.hair, 0.0], p.separator);
    if s.sidebar {
        bar = bar.child(sidebar_titlebar(s, ui, lights));
    }
    bar.child(toolbar(s, ui, lights))
}

fn sidebar_titlebar(_s: &Esploro, ui: &Ui, lights: f32) -> El {
    let p = ui.p;
    row()
        .key("topbar-left")
        .w(SIDEBAR_W)
        .h_full()
        .fill(p.sidebar)
        .border_sides([0.0, ui.hair, 0.0, 0.0], p.separator)
        .window_drag()
        .items_center()
        .pl(if lights > 0.0 { lights + 8.0 } else { 16.0 })
        .pr(12.0)
        .gap(4.0)
        .child(
            text("Esploro")
                .font(theme::bar_title())
                .color(p.text)
                .grow(1.0),
        )
        .child(
            icon_button(ui, "top-sidebar", "Hide sidebar", Icon::Sidebar)
                .on_press(|s: &mut Esploro| s.sidebar = false),
        )
        .child(
            icon_button(ui, "sidebar-new-connection", "New connection", Icon::Plus)
                .on_press(|s: &mut Esploro| s.open_connection_form(None)),
        )
}

fn toolbar(s: &Esploro, ui: &Ui, lights: f32) -> El {
    let p = ui.p;
    let dark_now = ui.dark;
    let search = row()
        .key("top-search")
        .role("button")
        .label("Open command palette")
        .help("Search or run a command")
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w(264.0)
        .h(32.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(8.0)
        .fill(p.control)
        .hover_fill(p.hover)
        .press_fill(p.selected)
        .press_scale(0.99)
        .on_press(|s: &mut Esploro, _tx: &mut Tx| {
            s.palette_pick = 0;
            s.palette = Some(rune::TextEdit::default());
        })
        .child(icon_el(Icon::Search, 15.0, p.text_tertiary))
        .child(
            text("Search or run a command…")
                .font(theme::body())
                .color(p.text_tertiary)
                .grow(1.0)
                .truncate(),
        )
        .child(
            el().px(6.0)
                .h(20.0)
                .center()
                .radius(4.0)
                .fill(p.bg)
                .child(text("⌘K").font(theme::label()).color(p.text_secondary)),
        );

    let (label, color) = s
        .session
        .as_ref()
        .map_or(("No connection", p.text_secondary), |session| {
            (session.label.as_str(), p.success)
        });
    let session = row()
        .key("top-session")
        .min_w(0.0)
        .shrink()
        .gap(8.0)
        .center_y()
        .help(label.to_owned())
        .child(icon_el(Icon::Database, 17.0, color))
        .child(
            text(label.to_owned())
                .font(theme::body_medium())
                .color(p.text)
                .shrink()
                .truncate(),
        );

    let mut row_el = row()
        .key("topbar-right")
        .role("toolbar")
        .label("Main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(16.0)
        .gap(8.0)
        .center_y()
        .window_drag();
    if lights > 0.0 && !s.sidebar {
        row_el = row_el.pl(lights + 8.0);
    }
    if !s.sidebar {
        row_el = row_el.child(
            icon_button(ui, "top-sidebar", "Show sidebar", Icon::Sidebar)
                .on_press(|s: &mut Esploro| s.sidebar = true),
        );
    }
    row_el
        .child(session)
        .child(el().grow(1.0))
        .child(search)
        .child(el().size(ui.hair, 18.0).fill(p.separator))
        .child(
            icon_button(ui, "top-new-query", "New query", Icon::Terminal)
                .on_press(|s: &mut Esploro| s.open_query_tab("Query", None, None)),
        )
        .child(
            icon_button(
                ui,
                "top-settings",
                if dark_now {
                    "Switch to light theme"
                } else {
                    "Switch to dark theme"
                },
                if dark_now { Icon::Sun } else { Icon::Moon },
            )
            .on_press(move |s: &mut Esploro| {
                let next = if dark_now {
                    "tairiki-light"
                } else {
                    "tairiki-dark"
                };
                s.update_settings(|p| p.ui.theme = next.to_string());
                s.dark = !dark_now;
            }),
        )
        .child(
            icon_button(ui, "top-open-settings", "Settings", Icon::Settings).on_press(
                |s: &mut Esploro| {
                    s.settings_section = SettingsSection::Appearance;
                    s.open_settings();
                },
            ),
        )
}

fn matches(needle: &str, text: &str) -> bool {
    needle.is_empty() || text.to_lowercase().contains(needle)
}

fn sidebar_search(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let query = &s.sidebar_search;
    let mut field = row()
        .key("sidebar-search-field")
        .mx(12.0)
        .my(8.0)
        .h(32.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.separator)
        .focus_within_ring(2.0, 0.0, p.accent)
        .child(icon_el(Icon::Search, 15.0, p.text_secondary))
        .child(
            text_input(query, theme::body())
                .key("sidebar-search")
                .label("Filter connections and objects")
                .placeholder("Search", p.text_tertiary)
                .single_line()
                .color(p.text)
                .caret(p.accent, p.accent.alpha(0.25))
                .align_y(Align::Center)
                .no_focus_ring()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .on_edit(|s: &mut Esploro| &mut s.sidebar_search),
        );
    if !query.text.is_empty() {
        field = field.child(
            el().key("sidebar-search-clear")
                .role("button")
                .label("Clear search")
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .size(18.0, 18.0)
                .center()
                .radius(9.0)
                .hover_fill(p.hover)
                .on_press(|s: &mut Esploro| s.sidebar_search.replace_text(""))
                .child(icon_el(Icon::X, 10.0, p.text_secondary)),
        );
    }
    field
}

fn sidebar(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    if !s.sidebar {
        return el().key("sidebar-hidden").w(0.0).h_full();
    }
    let needle = s.sidebar_search.text.trim().to_lowercase();
    let mut any_match = false;
    let mut panel = col()
        .key("sidebar")
        .w(SIDEBAR_W)
        .h_full()
        .fill(p.sidebar)
        .border_sides([0.0, ui.hair, 0.0, 0.0], p.separator);

    let mut scroll = col()
        .key("sidebar-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .px(8.0)
        .py(4.0);

    let demo_profile = crate::demo::DemoDb::profile();
    let demo_visible = needle.is_empty()
        || matches(&needle, "atelier demo")
        || matches(&needle, "demo")
        || matches(&needle, demo_profile.host.as_deref().unwrap_or(""));
    let demo_active = s
        .session
        .as_ref()
        .is_some_and(|session| session.connection_id == "demo");
    let shown_profiles: Vec<&esploro_core::ConnectionProfile> = s
        .connections
        .iter()
        .filter(|profile| {
            matches(&needle, &profile.display_name)
                || matches(&needle, profile.host.as_deref().unwrap_or(""))
                || matches(&needle, profile.socket_path.as_deref().unwrap_or(""))
                || matches(&needle, &profile.database)
                || matches(
                    &needle,
                    match profile.driver {
                        esploro_core::DbDriver::Postgres => "postgresql",
                        esploro_core::DbDriver::Mysql => "mysql",
                    },
                )
        })
        .collect();
    if needle.is_empty() || demo_visible || !shown_profiles.is_empty() {
        scroll = scroll.child(
            row()
                .key("section-connections")
                .w_full()
                .h(32.0)
                .px(8.0)
                .gap(4.0)
                .center_y()
                .child(icon_el(Icon::ChevronDown, 10.0, p.text_secondary))
                .child(
                    text("Connections")
                        .font(theme::row_title())
                        .color(p.text)
                        .grow(1.0),
                )
                .child(
                    icon_button(ui, "new-connection", "New Connection", Icon::Plus)
                        .on_press(|s: &mut Esploro| s.open_connection_form(None)),
                ),
        );
        let demo_meta = "Demo · mock data";
        if demo_visible {
            any_match = true;
            scroll = scroll.child(connection_row(
                ui,
                &demo_profile,
                demo_meta,
                demo_active,
                true,
            ));
        }
        if s.connections.is_empty() && needle.is_empty() {
            scroll = scroll.child(
                text("No saved connections yet.")
                    .font(theme::label())
                    .color(p.text_tertiary)
                    .px(10.0)
                    .py(6.0),
            );
        }
        for profile in shown_profiles {
            any_match = true;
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
    }

    if let Some(session) = &s.session {
        let tree_visible = needle.is_empty()
            || matches(&needle, &session.database)
            || s.tree.schemas.iter().any(|schema| {
                matches(&needle, schema)
                    || s.tree.objects.get(schema).is_some_and(|objects| {
                        objects.tables.iter().any(|t| matches(&needle, &t.name))
                            || objects.views.iter().any(|v| matches(&needle, v))
                            || objects.sequences.iter().any(|q| matches(&needle, q))
                            || objects.functions.iter().any(|f| matches(&needle, &f.name))
                    })
            });
        if tree_visible {
            scroll = scroll.child(el().w_full().h(ui.hair).my(8.0).fill(p.separator));
            scroll = scroll.child(
                row()
                    .key("section-schema")
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .gap(4.0)
                    .center_y()
                    .child(icon_el(Icon::ChevronDown, 10.0, p.text_secondary))
                    .child(
                        text(session.database.clone())
                            .font(theme::row_title())
                            .color(p.text)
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
                let schema_match = matches(&needle, schema);
                let match_obj = |name: &str| schema_match || matches(&needle, name);
                let objects_here = s.tree.objects.get(schema.as_str());
                let has_obj_match = objects_here.is_some_and(|objects| {
                    objects.tables.iter().any(|t| matches(&needle, &t.name))
                        || objects.views.iter().any(|v| matches(&needle, v))
                        || objects.sequences.iter().any(|q| matches(&needle, q))
                        || objects.functions.iter().any(|f| matches(&needle, &f.name))
                });
                let loading = s.tree.loading.contains(&format!("s:{schema}"));
                if !needle.is_empty() && !schema_match && !has_obj_match && !loading {
                    continue;
                }
                any_match = true;
                let expanded = s.tree.expanded.contains(&format!("s:{schema}"))
                    || (!needle.is_empty() && objects_here.is_some());
                let mut schema_row = row()
                    .key(format!("tree-schema-{schema}"))
                    .role("button")
                    .label(format!("Schema {schema}"))
                    .focusable(true)
                    .press_on_return()
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .h(26.0)
                    .px(8.0)
                    .gap(6.0)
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
                    .child(icon_el(Icon::Layers, 14.0, p.keyword))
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
                        let tables: Vec<_> = objects
                            .tables
                            .into_iter()
                            .filter(|table| match_obj(&table.name))
                            .collect();
                        if !tables.is_empty() {
                            scroll = scroll.child(group_row(ui, "Tables", tables.len()));
                        }
                        for table in tables {
                            let schema2 = schema.clone();
                            let table_name = table.name.clone();
                            let col_key = format!("t:{}.{}", schema, table_name);
                            let cols_open = s.tree.expanded.contains(&col_key);
                            let cols_loading = s.tree.loading.contains(&col_key);
                            let table_matched = matches(&needle, &table_name);
                            let active = s
                                .tabs
                                .get(s.active)
                                .and_then(|t| t.table())
                                .is_some_and(|v| v.schema == *schema && v.table == table_name);
                            let row_fill = if active {
                                p.accent_subtle
                            } else {
                                Color::TRANSPARENT
                            };
                            let menu_schema = schema.clone();
                            let menu_table = table_name.clone();
                            let mut table_row = row()
                                .key(format!("tree-table-{schema}-{}", table.name))
                                .w_full()
                                .h(26.0)
                                .px(8.0)
                                .gap(4.0)
                                .center_y()
                                .radius(6.0)
                                .fill(row_fill)
                                .hover_fill(if active { row_fill } else { p.hover })
                                .on_secondary_press(
                                    move |_s: &mut Esploro, at: PointerPress, tx: &mut Tx| {
                                        let schema = menu_schema.clone();
                                        let table = menu_table.clone();
                                        tx.popup_menu(
                                            table_menu(),
                                            at,
                                            move |s: &mut Esploro, picked, tx| match picked {
                                                Some("open") => {
                                                    s.open_table(schema.clone(), table.clone())
                                                }
                                                Some("columns") => s.toggle_table_columns(
                                                    schema.clone(),
                                                    table.clone(),
                                                ),
                                                Some("copy") => {
                                                    tx.copy(format!("{schema}.{table}"));
                                                    s.toast("Qualified name copied", false);
                                                }
                                                _ => {}
                                            },
                                        );
                                    },
                                );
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
                                    .h(26.0)
                                    .grow(1.0)
                                    .gap(6.0)
                                    .center_y()
                                    .on_press(move |s: &mut Esploro| {
                                        s.open_table(schema3.clone(), tname.clone())
                                    })
                                    .child(icon_el(
                                        Icon::Table,
                                        14.0,
                                        if active { p.accent } else { p.text_secondary },
                                    ))
                                    .child(
                                        text(table.name.clone())
                                            .font(if active {
                                                theme::body_medium()
                                            } else {
                                                theme::body()
                                            })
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
                                        .font(theme::mono_data(11.0))
                                        .color(p.text_tertiary),
                                    ),
                            );
                            scroll = scroll.child(table_row);
                            if cols_open
                                && let Some(columns) =
                                    s.tree.columns.get(&(schema.clone(), table.name.clone()))
                            {
                                for column in columns {
                                    if !schema_match
                                        && !table_matched
                                        && !matches(&needle, &column.name)
                                    {
                                        continue;
                                    }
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
                                            .gap(6.0)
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
                                                    .font(theme::mono(10.0))
                                                    .color(p.text_tertiary),
                                            ),
                                    );
                                }
                            }
                        }
                        let views: Vec<_> = objects
                            .views
                            .into_iter()
                            .filter(|view| match_obj(view))
                            .collect();
                        if !views.is_empty() {
                            scroll = scroll.child(group_row(ui, "Views", views.len()));
                        }
                        for view in views {
                            let schema2 = schema.clone();
                            let name = view.clone();
                            let menu_schema = schema.clone();
                            let menu_view = view.clone();
                            let view_row = row()
                                .key(format!("tree-view-{schema}-{view}"))
                                .role("button")
                                .label(format!("Open view {schema}.{view}"))
                                .focusable(true)
                                .press_on_return()
                                .cursor(Cursor::Pointer)
                                .w_full()
                                .h(26.0)
                                .pl(28.0)
                                .pr(8.0)
                                .gap(6.0)
                                .center_y()
                                .radius(6.0)
                                .hover_fill(p.hover)
                                .on_press(move |s: &mut Esploro| {
                                    s.open_table(schema2.clone(), name.clone())
                                })
                                .on_secondary_press(
                                    move |_s: &mut Esploro, at: PointerPress, tx: &mut Tx| {
                                        let schema = menu_schema.clone();
                                        let view = menu_view.clone();
                                        tx.popup_menu(
                                            view_menu(),
                                            at,
                                            move |s: &mut Esploro, picked, tx| match picked {
                                                Some("open") => {
                                                    s.open_table(schema.clone(), view.clone())
                                                }
                                                Some("copy") => {
                                                    tx.copy(format!("{schema}.{view}"));
                                                    s.toast("Qualified name copied", false);
                                                }
                                                _ => {}
                                            },
                                        );
                                    },
                                )
                                .child(icon_el(Icon::View, 14.0, p.number))
                                .child(
                                    text(view.clone())
                                        .font(theme::body())
                                        .color(p.text)
                                        .grow(1.0)
                                        .truncate(),
                                );
                            scroll = scroll.child(view_row);
                        }
                        let sequences: Vec<_> = objects
                            .sequences
                            .into_iter()
                            .filter(|seq| match_obj(seq))
                            .collect();
                        if !sequences.is_empty() {
                            scroll = scroll.child(group_row(ui, "Sequences", sequences.len()));
                            for seq in &sequences {
                                scroll = scroll.child(
                                    row()
                                        .w_full()
                                        .h(26.0)
                                        .pl(28.0)
                                        .pr(8.0)
                                        .gap(6.0)
                                        .center_y()
                                        .child(icon_el(Icon::Sequence, 12.0, p.enum_color))
                                        .child(text(seq.clone()).font(theme::body()).color(p.text)),
                                );
                            }
                        }
                        let functions: Vec<_> = objects
                            .functions
                            .into_iter()
                            .filter(|fun| match_obj(&fun.name))
                            .collect();
                        if !functions.is_empty() {
                            scroll = scroll.child(group_row(ui, "Functions", functions.len()));
                            for fun in &functions {
                                scroll = scroll.child(
                                    row()
                                        .w_full()
                                        .h(26.0)
                                        .pl(28.0)
                                        .pr(8.0)
                                        .gap(6.0)
                                        .center_y()
                                        .child(icon_el(Icon::Function, 12.0, p.type_color))
                                        .child(
                                            text(fun.name.clone())
                                                .font(theme::mono(12.0))
                                                .color(p.text),
                                        )
                                        .child(
                                            text(fun.result_type.clone())
                                                .font(theme::mono_data(11.0))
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
                                .px(18.0),
                        );
                    }
                }
            }
        }
    }

    // Saved queries
    let saved: Vec<&crate::SavedQuery> = s
        .saved_queries
        .iter()
        .filter(|q| matches(&needle, &q.name))
        .collect();
    if !saved.is_empty() {
        any_match = true;
        scroll = scroll.child(el().w_full().h(ui.hair).my(8.0).fill(p.separator));
        scroll = scroll.child(
            row()
                .w_full()
                .h(32.0)
                .px(8.0)
                .gap(4.0)
                .center_y()
                .child(icon_el(Icon::ChevronDown, 10.0, p.text_secondary))
                .child(
                    text("Saved queries")
                        .font(theme::row_title())
                        .color(p.text)
                        .grow(1.0),
                ),
        );
        for q in saved {
            let id = q.id.clone();
            let name = q.name.clone();
            let open_name = q.name.clone();
            let sql = q.sql.clone();
            let del_id = q.id.clone();
            scroll = scroll.child(
                row()
                    .key(format!("saved-{}", q.id))
                    .w_full()
                    .h(26.0)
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
                            .h(26.0)
                            .gap(6.0)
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
                                s.ask(Confirm {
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

    if !needle.is_empty() && !any_match {
        scroll = scroll.child(
            text("No matches")
                .font(theme::body())
                .color(p.text_secondary)
                .align(Align::Center)
                .w_full()
                .mt(18.0),
        );
    }

    panel = panel
        .child(sidebar_search(s, ui))
        .child(scroll.scroll_bar(&ui.kit));
    if let Some(version) = &s.updates.available {
        let label = if s.updates.installing {
            "Updating…".to_string()
        } else {
            format!("Update to {version}")
        };
        panel = panel.child(
            row()
                .key("update")
                .role("button")
                .label(label.clone())
                .help(label.clone())
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .mx(10.0)
                .mb(10.0)
                .h(32.0)
                .px(10.0)
                .gap(7.0)
                .center_y()
                .radius(8.0)
                .fill(p.accent.alpha(0.10))
                .hover_fill(p.accent.alpha(0.16))
                .press_fill(p.accent.alpha(0.22))
                .press_scale(0.99)
                .on_press(|s: &mut Esploro| s.updates.install())
                .child(icon_el(Icon::Download, 14.0, p.accent))
                .child(text(label).font(theme::label()).color(p.accent)),
        );
    }
    panel
}

fn group_row(ui: &Ui, label: &str, count: usize) -> El {
    let p = ui.p;
    row()
        .w_full()
        .h(26.0)
        .pl(28.0)
        .pr(8.0)
        .gap(6.0)
        .center_y()
        .child(
            text(label.to_string())
                .font(theme::label())
                .color(p.text_tertiary)
                .grow(1.0),
        )
        .child(
            text(count.to_string())
                .font(theme::mono_data(11.0))
                .color(p.text_tertiary),
        )
}

fn table_menu() -> PopupMenu {
    PopupMenu::new()
        .item(PopupItem::new("open", "Open Table"))
        .item(PopupItem::new("columns", "Toggle Columns"))
        .separator()
        .item(PopupItem::new("copy", "Copy Qualified Name").symbol("doc.on.doc"))
}

fn view_menu() -> PopupMenu {
    PopupMenu::new()
        .item(PopupItem::new("open", "Open View"))
        .separator()
        .item(PopupItem::new("copy", "Copy Qualified Name").symbol("doc.on.doc"))
}

fn connection_menu(connected: bool, is_demo: bool) -> PopupMenu {
    let mut menu = PopupMenu::new().item(PopupItem::new(
        "connect",
        if connected { "Open" } else { "Connect" },
    ));
    if !is_demo {
        menu = menu
            .separator()
            .item(PopupItem::new("edit", "Edit Connection…").symbol("pencil"))
            .item(
                PopupItem::new("delete", "Delete Connection…")
                    .destructive(true)
                    .symbol("trash"),
            );
    }
    menu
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
    let delete_name = profile.display_name.clone();
    let connect_id = profile.id.clone();
    let connect_label = if connected { "Open" } else { "Connect" };
    let menu_id = profile.id.clone();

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
            .radius(6.0)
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
                    .radius(6.0)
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
                    .radius(6.0)
                    .hover_fill(p.selected)
                    .on_press(move |s: &mut Esploro| {
                        s.ask(Confirm {
                            title: format!("Delete {delete_name}?"),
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
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(if connected { p.bg } else { Color::TRANSPARENT })
        .border(
            1.0,
            if connected {
                p.separator
            } else {
                Color::TRANSPARENT
            },
        )
        .hover_fill(p.hover)
        .on_secondary_press(move |_s: &mut Esploro, at: PointerPress, tx: &mut Tx| {
            let id = menu_id.clone();
            tx.popup_menu(
                connection_menu(connected, is_demo),
                at,
                move |s: &mut Esploro, picked, _tx| match picked {
                    Some("connect") => s.connect_profile(id.clone()),
                    Some("edit") => {
                        let profile = s.connections.iter().find(|p| p.id == id).cloned();
                        s.open_connection_form(profile.as_ref());
                    }
                    Some("delete") => s.ask(Confirm {
                        title: "Delete connection?".into(),
                        detail: "This removes the saved connection and its Keychain password."
                            .into(),
                        action: ConfirmAction::DeleteConnection(id.clone(), String::new()),
                    }),
                    _ => {}
                },
            );
        })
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
                .gap(2.0)
                .child(
                    text(profile.display_name.clone())
                        .font(theme::row_title())
                        .color(p.text)
                        .truncate(),
                )
                .child(
                    text(meta.to_string())
                        .font(theme::body_small())
                        .color(p.text_secondary)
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
        .h(40.0)
        .px(12.0)
        .gap(4.0)
        .scroll_x()
        .center_y()
        .fill(p.bg)
        .border_sides([0.0, 0.0, ui.hair, 0.0], p.separator);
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
            .help(title.clone())
            .focusable(true)
            .focus_on_press()
            .cursor(Cursor::Pointer)
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                p.control
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if active { p.control } else { p.hover })
            .on_press(move |s: &mut Esploro, _tx: &mut Tx| {
                if let Some(pos) = s.tabs.iter().position(|t| t.id == id) {
                    s.active = pos;
                }
            })
            .on_secondary_press(move |_s: &mut Esploro, at: PointerPress, tx: &mut Tx| {
                let close_id = id;
                tx.popup_menu(
                    PopupMenu::new()
                        .item(PopupItem::new("close", "Close Tab").symbol("xmark"))
                        .item(PopupItem::new("close-others", "Close Other Tabs")),
                    at,
                    move |s: &mut Esploro, picked, _tx| match picked {
                        Some("close") => s.close_tab(close_id),
                        Some("close-others") => s.close_other_tabs(close_id),
                        _ => {}
                    },
                );
            });
        if let Some(icon) = icon {
            item = item.child(icon_el(
                icon,
                14.0,
                if active { p.text } else { p.text_tertiary },
            ));
        }
        item = item
            .child(
                text(title)
                    .font(if active {
                        theme::body_medium()
                    } else {
                        theme::body()
                    })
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
                    .on_press(move |s: &mut Esploro, _tx: &mut Tx| s.close_tab(id))
                    .child(icon_el(Icon::X, 10.0, p.text_tertiary)),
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
        .h(24.0)
        .px(16.0)
        .gap(8.0)
        .center_y()
        .fill(p.sidebar)
        .border_sides([ui.hair, 0.0, 0.0, 0.0], p.separator);
    if let Some(session) = &s.session {
        bar = bar
            .child(el().size(6.0, 6.0).radius(3.0).fill(p.success))
            .child(
                text(session.label.clone())
                    .help(session.label.clone())
                    .shrink()
                    .truncate()
                    .font(theme::label())
                    .color(p.text_secondary),
            )
            .child(text("/").font(theme::label()).color(p.text_tertiary))
            .child(
                text(session.database.clone())
                    .help(session.database.clone())
                    .shrink()
                    .truncate()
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
    if let Some(toast) = &s.toast
        && !toast.error
    {
        bar = bar.child(
            row()
                .key("toast-layer")
                .grow(1.0)
                .min_w(0.0)
                .center()
                .child(
                    row()
                        .key("toast")
                        .role("status")
                        .center_y()
                        .gap(4.0)
                        .shrink()
                        .min_w(0.0)
                        .help(toast.message.clone())
                        .on_press(|s: &mut Esploro| s.toast = None)
                        .child(icon_el(Icon::Check, 14.0, p.success))
                        .child(
                            text(toast.message.clone())
                                .font(theme::label())
                                .color(p.success)
                                .shrink()
                                .truncate(),
                        ),
                ),
        );
    } else {
        bar = bar.child(el().grow(1.0));
    }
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
                    .color(p.text),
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
    let mut list = col().w_full().gap(8.0);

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
        .w(440.0)
        .gap(20.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(
                    el().size(44.0, 44.0)
                        .center()
                        .radius(10.0)
                        .fill(p.text)
                        .child(icon_el(Icon::Database, 26.0, p.bg)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(4.0)
                        .child(text("Esploro").font(theme::display()).color(p.text))
                        .child(
                            text("A fast SQL client for PostgreSQL, MySQL and MariaDB.")
                                .font(theme::body())
                                .color(p.text_secondary)
                                .wrap(),
                        ),
                ),
        )
        .child(list)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    primary_button(ui, "welcome-new-connection", "New Connection")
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
        .pb(24.0)
        .child(page)
        .scroll_bar(&ui.kit)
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
        .padding(12.0)
        .gap(12.0)
        .center_y()
        .radius(10.0)
        .border(1.0, p.separator)
        .hover_fill(p.hover)
        .on_press(move |s: &mut Esploro| s.connect_profile(id.clone()))
        .child(
            el().size(32.0, 32.0)
                .center()
                .radius(6.0)
                .fill(if is_demo {
                    p.success.alpha(0.10)
                } else {
                    p.inset
                })
                .child(icon_el(
                    Icon::Database,
                    18.0,
                    if is_demo { p.success } else { p.text_secondary },
                )),
        )
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(4.0)
                .child(
                    text(profile.display_name.clone())
                        .font(theme::row_title())
                        .color(p.text)
                        .truncate(),
                )
                .child(
                    text(meta.to_string())
                        .font(theme::body_small())
                        .color(p.text_tertiary)
                        .truncate(),
                ),
        )
        .child(icon_el(Icon::ChevronRight, 16.0, p.text_tertiary))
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
    if let Some(toast) = &s.toast
        && toast.error
    {
        let message = toast.message.clone();
        layer = layer.child(
            col()
                .key("toast-layer")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .pb(80.0)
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
                        .gap(8.0)
                        .center_y()
                        .max_w(480.0)
                        .fill(p.bg)
                        .border(1.0, p.separator)
                        .shadow(4.0, 12.0, Color::BLACK.alpha(0.12))
                        .on_press(|s: &mut Esploro| s.toast = None)
                        .child(icon_el(Icon::X, 16.0, p.danger))
                        .child(
                            text(message)
                                .font(theme::body())
                                .color(p.text)
                                .shrink()
                                .wrap(),
                        ),
                ),
        );
    }
    layer
}

struct Command {
    label: &'static str,
    detail: &'static str,
    shortcut: &'static str,
    icon: Icon,
    run: fn(&mut Esploro),
}

const COMMANDS: [Command; 13] = [
    Command {
        label: "New Connection",
        detail: "Connection",
        shortcut: "⌘N",
        icon: Icon::Plus,
        run: |s| s.open_connection_form(None),
    },
    Command {
        label: "New Query",
        detail: "Query",
        shortcut: "⌘T",
        icon: Icon::Terminal,
        run: |s| s.open_query_tab("Query", None, None),
    },
    Command {
        label: "Roles",
        detail: "Database",
        shortcut: "",
        icon: Icon::User,
        run: |s| s.open_roles(),
    },
    Command {
        label: "Settings",
        detail: "Preferences",
        shortcut: "⌘,",
        icon: Icon::Settings,
        run: |s| s.open_settings(),
    },
    Command {
        label: "Appearance",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Sun,
        run: |s| {
            s.settings_section = SettingsSection::Appearance;
            s.open_settings();
        },
    },
    Command {
        label: "Editor",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Terminal,
        run: |s| {
            s.settings_section = SettingsSection::Editor;
            s.open_settings();
        },
    },
    Command {
        label: "Data Grid",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Grid,
        run: |s| {
            s.settings_section = SettingsSection::DataGrid;
            s.open_settings();
        },
    },
    Command {
        label: "MCP",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Plug,
        run: |s| {
            s.settings_section = SettingsSection::Mcp;
            s.open_settings();
        },
    },
    Command {
        label: "MCP Activity",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Layers,
        run: |s| {
            s.settings_section = SettingsSection::McpActivity;
            s.open_settings();
        },
    },
    Command {
        label: "License",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Key,
        run: |s| {
            s.settings_section = SettingsSection::License;
            s.open_settings();
        },
    },
    Command {
        label: "About",
        detail: "Settings",
        shortcut: "",
        icon: Icon::Database,
        run: |s| {
            s.settings_section = SettingsSection::About;
            s.open_settings();
        },
    },
    Command {
        label: "Toggle Theme",
        detail: "Appearance",
        shortcut: "",
        icon: Icon::Moon,
        run: |s| {
            let next = if s.dark {
                "tairiki-light"
            } else {
                "tairiki-dark"
            };
            s.update_settings(|p| p.ui.theme = next.to_string());
            s.dark = !s.dark;
        },
    },
    Command {
        label: "Disconnect",
        detail: "Connection",
        shortcut: "",
        icon: Icon::Plug,
        run: |s| s.disconnect(),
    },
];

fn palette_indices(needle: &str) -> Vec<usize> {
    let needle = needle.trim().to_lowercase();
    COMMANDS
        .iter()
        .enumerate()
        .filter(|(_, command)| {
            needle.is_empty()
                || command.label.to_lowercase().contains(&needle)
                || command.detail.to_lowercase().contains(&needle)
        })
        .map(|(index, _)| index)
        .collect()
}

fn palette_step(s: &mut Esploro, delta: i32) {
    let count = s
        .palette
        .as_ref()
        .map(|query| palette_indices(&query.text).len())
        .unwrap_or(0);
    if count == 0 {
        return;
    }
    let current = s.palette_pick.min(count - 1) as i32;
    s.palette_pick = (current + delta).rem_euclid(count as i32) as usize;
}

fn palette_run_pick(s: &mut Esploro, tx: &mut Tx) {
    let Some(query) = s.palette.as_ref() else {
        return;
    };
    let indices = palette_indices(&query.text);
    if indices.is_empty() {
        return;
    }
    let pick = s.palette_pick.min(indices.len() - 1);
    let command = indices[pick];
    s.palette = None;
    (COMMANDS[command].run)(s);
    tx.instant();
}

fn palette_modal(s: &Esploro, ui: &Ui) -> El {
    let Some(query) = &s.palette else {
        return el();
    };
    let p = ui.p;
    let indices = palette_indices(&query.text);
    let pick = if indices.is_empty() {
        0
    } else {
        s.palette_pick.min(indices.len() - 1)
    };
    let scrim = el()
        .key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(if ui.dark { 0.42 } else { 0.24 }))
        .hover_passes_below()
        .on_press(|s: &mut Esploro| s.palette = None);
    let mut list = col().key("palette-list").w_full().gap(1.0).padding(6.0);
    for (position, index) in indices.iter().copied().enumerate() {
        let command = &COMMANDS[index];
        let selected = position == pick;
        let sub = p.text_secondary;
        let mut item = row()
            .key(format!("palette-cmd-{index}"))
            .role("button")
            .label(command.label)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .w_full()
            .h(32.0)
            .px(8.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if selected {
                p.accent_subtle
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if selected { p.accent_subtle } else { p.hover })
            .on_press(move |s: &mut Esploro, tx: &mut Tx| {
                s.palette = None;
                (COMMANDS[index].run)(s);
                tx.instant();
            })
            .child(icon_el(
                command.icon,
                14.0,
                if selected { p.accent } else { p.text_secondary },
            ))
            .child(
                text(command.label)
                    .font(theme::body())
                    .color(p.text)
                    .grow(1.0)
                    .truncate(),
            )
            .child(text(command.detail).font(theme::label()).color(sub));
        if !command.shortcut.is_empty() {
            item = item.child(
                el().h(20.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .fill(if selected { p.bg } else { p.control })
                    .child(text(command.shortcut).font(theme::label()).color(sub)),
            );
        }
        list = list.child(item);
    }
    if indices.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(26.0)
                .center()
                .gap(4.0)
                .child(icon_el(Icon::Search, 18.0, p.text_tertiary))
                .child(
                    text("No matching commands")
                        .font(theme::body())
                        .color(p.text_secondary),
                ),
        );
    }
    let count = indices.len();
    let footer = row()
        .key("palette-footer")
        .w_full()
        .h(32.0)
        .px(14.0)
        .gap(14.0)
        .center_y()
        .border_sides([ui.hair, 0.0, 0.0, 0.0], p.separator)
        .child(
            text(format!(
                "{count} command{}",
                if count == 1 { "" } else { "s" }
            ))
            .font(theme::label())
            .color(p.text_tertiary),
        )
        .child(el().grow(1.0))
        .child(
            text("↑↓ Navigate")
                .font(theme::label())
                .color(p.text_tertiary),
        )
        .child(text("↵ Run").font(theme::label()).color(p.text_tertiary))
        .child(
            text("esc Close")
                .font(theme::label())
                .color(p.text_tertiary),
        );
    let search = row()
        .key("palette-search")
        .w_full()
        .h(50.0)
        .px(14.0)
        .gap(10.0)
        .center_y()
        .child(icon_el(Icon::Search, 16.0, p.text_secondary))
        .child(
            text_input(query, rune::TextStyle::new(15.0, 400.0))
                .key("palette-input")
                .label("Command")
                .placeholder("Search commands…", p.text_tertiary)
                .single_line()
                .color(p.text)
                .caret(p.accent, p.accent.alpha(0.25))
                .align_y(Align::Center)
                .no_focus_ring()
                .grow(1.0)
                .min_w(0.0)
                .h(50.0)
                .on_edit(|s: &mut Esploro| s.palette.as_mut().unwrap())
                .on_key_preview(|s: &mut Esploro, ev: &KeyEvent, tx: &mut Tx| match ev.key {
                    Key::Down => {
                        palette_step(s, 1);
                        tx.instant();
                        true
                    }
                    Key::Up => {
                        palette_step(s, -1);
                        tx.instant();
                        true
                    }
                    Key::Enter => {
                        palette_run_pick(s, tx);
                        true
                    }
                    Key::Escape => {
                        s.palette = None;
                        tx.instant();
                        true
                    }
                    _ => {
                        s.palette_pick = 0;
                        false
                    }
                })
                .on_submit(|s: &mut Esploro, tx: &mut Tx| palette_run_pick(s, tx)),
        )
        .child(
            row()
                .h(20.0)
                .px(6.0)
                .center()
                .radius(5.0)
                .fill(p.control)
                .child(
                    text("esc")
                        .font(theme::mono_medium(10.0))
                        .color(p.text_tertiary),
                ),
        );
    let card = col()
        .key("palette-card")
        .role("dialog")
        .label("Command palette")
        .w(560.0)
        .max_h(440.0)
        .gap(0.0)
        .radius(12.0)
        .fill(p.bg)
        .border(1.0, p.separator)
        .shadow(
            20.0,
            52.0,
            Color::BLACK.alpha(if ui.dark { 0.45 } else { 0.22 }),
        )
        .clip_soft(12.0)
        .child(search)
        .child(el().w_full().h(ui.hair).fill(p.separator))
        .child(
            list.scroll(rune::ScrollSpec {
                stick_bottom: false,
            })
            .max_h(340.0)
            .scroll_bar(&ui.kit),
        )
        .child(el().w_full().h(ui.hair).fill(p.separator))
        .child(footer);
    col()
        .key("palette-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .pt(96.0)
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
                .radius(12.0)
                .fill(p.bg)
                .border(1.0, p.separator)
                .shadow(12.0, 36.0, Color::BLACK.alpha(0.18))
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
                            primary_button(ui, "confirm-ok", confirm.action_label())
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
            ConfirmAction::DeleteRow { tab_id, rows } => {
                self.delete_table_rows(tab_id, &rows);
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
