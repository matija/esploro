use crate::ui;
use crate::{ConfirmAction, Esploro, GridTarget, RowSelect, SettingsSection};
use rune::{Env, Runtime};
use std::path::PathBuf;

fn temp_app() -> (Runtime<Esploro>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("esploro-rune-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut rt = Runtime::new(
        Esploro::with_dir(dir.clone()),
        ui::view,
        (1200.0, 780.0),
        Env::new(false, 2.0),
    );
    rt.frame(0.0);
    (rt, dir)
}

fn click(rt: &mut Runtime<Esploro>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
}

fn type_text(rt: &mut Runtime<Esploro>, text: &str) {
    for ch in text.chars() {
        rt.key(rune::KeyEvent::from(rune::Key::Text(ch.to_string())));
        rt.frame(1.0 / 60.0);
    }
    rt.frame(1.0 / 60.0);
}

#[test]
fn opens_connection_form_and_switches_driver_defaults() {
    let (mut rt, _dir) = temp_app();
    assert!(rt.state.form.is_none());
    click(&mut rt, "new-connection");
    assert!(rt.state.form.is_some());
    click(&mut rt, "driver-mysql");
    let form = rt.state.form.as_ref().unwrap();
    assert_eq!(form.driver, esploro_core::DbDriver::Mysql);
    assert_eq!(form.port.text, "3306");
    click(&mut rt, "driver-postgres");
    assert_eq!(rt.state.form.as_ref().unwrap().port.text, "5432");
    click(&mut rt, "conn-form-cancel");
    assert!(rt.state.form.is_none());
}

#[test]
fn saving_without_a_name_shows_validation_error() {
    let (mut rt, _dir) = temp_app();
    click(&mut rt, "new-connection");
    click(&mut rt, "conn-form-save");
    let form = rt.state.form.as_ref().unwrap();
    assert_eq!(form.error.as_deref(), Some("Display name is required"));
}

#[test]
fn typing_into_form_fields_updates_state() {
    let (mut rt, _dir) = temp_app();
    click(&mut rt, "new-connection");
    let (x, y) = rt.find("input-conn-name").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "Local");
    assert_eq!(rt.state.form.as_ref().unwrap().name.text, "Local");
}

#[test]
fn settings_navigation_and_theme_toggle_update_prefs() {
    let (mut rt, _dir) = temp_app();
    click(&mut rt, "top-open-settings");
    assert_eq!(rt.state.tabs[rt.state.active].title, "Settings");
    click(&mut rt, "settings-nav-Appearance");
    assert_eq!(rt.state.settings_section, SettingsSection::Appearance);
    click(&mut rt, "theme-tairiki-dark");
    assert!(rt.state.dark);
    assert_eq!(rt.state.prefs.ui.theme, "tairiki-dark");
    click(&mut rt, "settings-nav-MCP");
    assert_eq!(rt.state.settings_section, SettingsSection::Mcp);
    assert!(rt.find("mcp-enabled").is_some());
}

#[test]
fn table_scene_renders_rows_and_edits_a_cell() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        crate::scene_table(s);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("table-scene-cell-0-1").is_some());
    assert!(rt.find("table-scene-cell-2-1").is_some());

    let (x, y) = rt.find("table-scene-cell-0-1").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(rt.find("table-scene-editor").is_some());
    let (ex, ey) = rt.find("table-scene-editor").unwrap();
    rt.pointer_move(ex, ey);
    rt.pointer_down(ex, ey);
    rt.pointer_up(ex, ey);
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent::from(rune::Key::End));
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "!");
    rt.key(rune::KeyEvent::from(rune::Key::Enter));
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    let view = rt
        .state
        .tabs
        .iter()
        .find_map(|t| t.table())
        .expect("table tab");
    let cell = &view.data.as_ref().unwrap().rows[0][1];
    assert_eq!(cell.display(), "ada@example.com!");
}

#[test]
fn query_scene_renders_result_and_run_without_session_warns() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        crate::scene_query(s);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("query-run-2").is_some());
    assert!(rt.find("result-table-wrap-2-0").is_some());
    click(&mut rt, "query-run-2");
    let toast = rt.state.toast.as_ref().expect("toast");
    assert!(toast.error);
    assert!(toast.message.contains("Connect to a database first"));
}

#[test]
fn query_results_start_below_the_editor_in_the_scroll_view() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        crate::scene_query(s);
        tx.instant();
    });
    for size in [(900.0, 600.0), (1440.0, 900.0)] {
        rt.set_viewport(size, 2.0);
        rt.frame(0.0);
        let elements = rt.elements();
        let find = |key: &str| {
            elements
                .iter()
                .find(|el| el.key.as_deref() == Some(key))
                .unwrap()
        };
        let editor = find("query-editor-2");
        let results = find("query-results-2");
        let table = find("result-table-wrap-2-0");
        assert!(table.path.starts_with(&results.path));
        assert_eq!(editor.rect[1] + editor.rect[3], results.rect[1]);
        assert!(table.rect[1] + table.rect[3] <= results.rect[1] + results.rect[3]);
    }
}

#[test]
fn connection_feedback_leaves_the_table_actions_accessible() {
    let (mut rt, _dir) = temp_app();
    rt.set_viewport((900.0, 600.0), 2.0);
    rt.update(|s, tx| {
        crate::scene_demo_table(s);
        tx.instant();
    });
    rt.frame(0.0);
    let id = rt.state.active_table_id().unwrap();
    let (_, toast_y) = rt.find("toast").unwrap();
    let (x, y) = rt.find(&format!("table-copy-json-{id}")).unwrap();
    assert!(x < 900.0 && y < toast_y);
    click(&mut rt, &format!("table-copy-json-{id}"));
    assert_eq!(
        rt.state.toast.as_ref().unwrap().message,
        "Row copied as JSON"
    );
}

#[test]
fn delete_connection_asks_for_confirmation() {
    let (mut rt, _dir) = temp_app();
    let mut profile = esploro_core::ConnectionProfile {
        id: "conn-1".into(),
        display_name: "Local".into(),
        color: None,
        folder: None,
        driver: esploro_core::DbDriver::Postgres,
        host: Some("localhost".into()),
        port: 5432,
        socket_path: None,
        database: "postgres".into(),
        username: "postgres".into(),
        ssl_mode: esploro_core::SslMode::Prefer,
        pool_max_connections: 0,
        created_at: String::new(),
        updated_at: String::new(),
    };
    profile.id = "conn-1".into();
    rt.update(|s, tx| {
        s.connections = vec![profile];
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    click(&mut rt, "conn-delete-conn-1");
    let confirm = rt.state.confirm.as_ref().expect("confirm dialog");
    assert!(matches!(
        confirm.action,
        ConfirmAction::DeleteConnection(_, _)
    ));
    click(&mut rt, "confirm-cancel");
    assert!(rt.state.confirm.is_none());
}

#[test]
fn command_palette_opens_with_keyboard_and_runs_a_command() {
    let (mut rt, _dir) = temp_app();
    let mut ev = rune::KeyEvent::from(rune::Key::Command('k'));
    ev.mods = rune::Mods::CMD;
    rt.update(|s, tx| {
        assert!(ui::on_key(s, &ev, tx));
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.palette.is_some());
    assert!(rt.find("palette-input").is_some());
    let (x, y) = rt.find("palette-input").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "licen");
    assert!(rt.find("palette-cmd-9").is_some());
    click(&mut rt, "palette-cmd-9");
    assert!(rt.state.palette.is_none());
    assert_eq!(rt.state.settings_section, SettingsSection::License);
}

#[test]
fn toast_renders_and_dismisses_on_press() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.toast("Saved", false);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("toast").is_some());
    click(&mut rt, "toast");
    assert!(rt.state.toast.is_none());
}

#[test]
fn demo_connects_loads_mock_schema_and_table() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        tx.instant();
    });
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.session.as_ref().is_some_and(|s| s.demo));
    assert_eq!(
        rt.state.tree.schemas,
        vec!["shop".to_string(), "public".to_string()]
    );
    assert!(rt.state.tree.objects.contains_key("shop"));
    let objects = rt.state.tree.objects.get("shop").unwrap();
    assert!(objects.tables.iter().any(|t| t.name == "orders"));
    assert!(rt.find("tree-open-shop-orders").is_some());
    rt.update(|s, tx| {
        s.open_table("shop".into(), "orders".into());
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let view = rt
        .state
        .tabs
        .iter()
        .find_map(|t| t.table())
        .expect("orders table tab");
    let data = view.data.as_ref().expect("table data");
    assert_eq!(data.rows.len(), 120);
    assert_eq!(data.columns.len(), 8);
    assert_eq!(data.columns[3].name, "order_status");
    assert!(data.columns[3].is_enum);
    let prefix = view.key.clone();
    assert!(rt.find(&format!("{prefix}-cell-0-3")).is_some());
}

#[test]
fn demo_edits_and_queries_mock_data() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        s.tabs.clear();
        s.active = 0;
        s.open_table("shop".into(), "orders".into());
        tx.instant();
    });
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    let table_tab = rt
        .state
        .tabs
        .iter()
        .find(|t| t.table().is_some())
        .unwrap()
        .id;
    rt.update(|s, tx| {
        s.grid_commit(GridTarget::Table(table_tab), 0, 4, "Edited note".into());
        s.open_query_tab("Query", None, None);
        tx.instant();
    });
    let query_tab = rt.state.tabs.last().unwrap().id;
    rt.update(|s, tx| {
        let q = s.tabs.iter_mut().find(|t| t.id == query_tab).and_then(|t| t.query_mut()).unwrap();
        q.sql.replace_text("select order_id, order_status from shop.orders where order_status = 'PENDING' order by order_id limit 5");
        s.run_query(query_tab);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let query = rt
        .state
        .tabs
        .iter()
        .find(|t| t.id == query_tab)
        .and_then(|t| t.query())
        .unwrap();
    assert_eq!(query.results.len(), 1);
    assert_eq!(query.results[0].result.rows.len(), 5);
    assert_eq!(query.results[0].result.columns.len(), 2);
    for row in &query.results[0].result.rows {
        assert_eq!(row[1].display(), "PENDING");
    }
    let table = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(
        table.data.as_ref().unwrap().rows[0][4].display(),
        "Edited note"
    );
}

#[test]
fn demo_roles_list_and_select() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        s.open_roles();
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let roles_tab = rt
        .state
        .tabs
        .iter()
        .find(|t| t.roles().is_some())
        .unwrap()
        .id;
    assert_eq!(
        rt.state
            .tabs
            .iter()
            .find(|t| t.id == roles_tab)
            .and_then(|t| t.roles())
            .unwrap()
            .roles
            .len(),
        3
    );
    rt.update(|s, tx| {
        s.select_role(roles_tab, "app_owner".into());
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let elements = rt.elements();
    let list = elements
        .iter()
        .find(|e| e.key.as_deref() == Some(&format!("roles-list-{roles_tab}")))
        .unwrap();
    let owner = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("role-app_owner"))
        .unwrap();
    assert!(owner.path.starts_with(&list.path));
    let roles = rt
        .state
        .tabs
        .iter()
        .find(|t| t.id == roles_tab)
        .and_then(|t| t.roles())
        .unwrap();
    assert!(
        roles
            .members
            .as_ref()
            .unwrap()
            .member_of
            .contains(&"app_readonly".to_string())
    );
    assert!(
        roles
            .privileges
            .as_ref()
            .unwrap()
            .table_grants
            .iter()
            .any(|g| g.table == "orders")
    );
}

#[test]
fn demo_query_reports_unsupported_sql() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        tx.instant();
    });
    let tab_id = rt.state.tabs.last().unwrap().id;
    rt.update(|s, tx| {
        let q = s
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.query_mut())
            .unwrap();
        q.sql.replace_text("delete from shop.orders");
        s.run_query(tab_id);
        tx.instant();
    });
    let query = rt
        .state
        .tabs
        .iter()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.query())
        .unwrap();
    assert!(query.results[0].result.error.is_some());
}

#[test]
fn sidebar_search_filters_schema_and_connections() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        tx.instant();
    });
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.find("tree-table-shop-orders").is_some());
    let (x, y) = rt.find("sidebar-search").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "recent");
    rt.frame(1.0 / 60.0);
    assert!(rt.find("tree-view-shop-recent_orders").is_some());
    assert!(rt.find("tree-table-shop-orders").is_none());
    assert!(rt.find("tree-schema-public").is_none());
    assert!(rt.find("conn-demo").is_none());
    assert!(rt.find("sidebar-search-clear").is_some());
    click(&mut rt, "sidebar-search-clear");
    assert!(rt.find("tree-table-shop-orders").is_some());
}

#[test]
fn sidebar_table_context_menu_opens_table() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        tx.instant();
    });
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find("tree-table-shop-orders").unwrap();
    rt.pointer_move(x, y);
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.resolve_popup(Some("open")).unwrap();
    rt.frame(1.0 / 60.0);
    assert!(
        rt.state
            .tabs
            .iter()
            .any(|t| t.table().is_some_and(|v| v.table == "orders"))
    );
}

#[test]
fn cell_context_menu_asks_before_deleting_row() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        crate::scene_table(s);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find("table-scene-cell-0-1").unwrap();
    rt.pointer_move(x, y);
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.resolve_popup(Some("delete-row")).unwrap();
    rt.frame(1.0 / 60.0);
    let confirm = rt.state.confirm.as_ref().expect("confirm dialog");
    assert!(matches!(confirm.action, ConfirmAction::DeleteRow { .. }));
}

#[test]
fn table_where_autocompletes_columns_and_operators() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        crate::scene_table(s);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let tab_id = rt
        .state
        .tabs
        .iter()
        .find(|t| t.table().is_some())
        .unwrap()
        .id;
    let key = format!("table-where-{tab_id}");
    let (x, y) = rt.find(&key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "em");
    rt.frame(1.0 / 60.0);
    assert!(rt.find(&format!("where-suggest-{tab_id}-0")).is_some());
    rt.key(rune::KeyEvent::from(rune::Key::Enter));
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.where_input.text, "email ");
    assert!(rt.find(&format!("where-suggest-{tab_id}-0")).is_some());
    type_text(&mut rt, "li");
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent::from(rune::Key::Enter));
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.where_input.text, "email LIKE ''");
    assert_eq!(view.where_input.focus, 12);
    type_text(&mut rt, "ada%");
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.where_input.text, "email LIKE 'ada%'");
    rt.key(rune::KeyEvent::from(rune::Key::Enter));
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.raw_where, "email LIKE 'ada%'");
}

#[test]
fn table_where_suggestion_click_and_escape() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        crate::scene_table(s);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let tab_id = rt
        .state
        .tabs
        .iter()
        .find(|t| t.table().is_some())
        .unwrap()
        .id;
    let key = format!("table-where-{tab_id}");
    let (x, y) = rt.find(&key).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "em");
    rt.frame(1.0 / 60.0);
    let (sx, sy) = rt.find(&format!("where-suggest-{tab_id}-0")).unwrap();
    rt.pointer_move(sx, sy);
    rt.pointer_down(sx, sy);
    rt.frame(1.0 / 120.0);
    rt.pointer_up(sx, sy);
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.where_input.text, "email ");
    assert!(
        view.where_focused,
        "where editor should keep focus after suggestion click"
    );
    assert_eq!(view.where_input.focus, 6);
    let (sx, sy) = rt.find(&format!("where-suggest-{tab_id}-6")).unwrap();
    rt.pointer_move(sx, sy);
    rt.pointer_down(sx, sy);
    rt.frame(1.0 / 120.0);
    rt.pointer_up(sx, sy);
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.where_input.text, "email LIKE ''");
    rt.key(rune::KeyEvent::from(rune::Key::Escape));
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.where_input.text, "");
    assert_eq!(view.raw_where, "");
}

#[test]
fn demo_multi_select_rows_and_delete_selected() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        s.tabs.clear();
        s.active = 0;
        s.open_table("shop".into(), "orders".into());
        tx.instant();
    });
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    let tab_id = rt
        .state
        .tabs
        .iter()
        .find(|t| t.table().is_some())
        .unwrap()
        .id;
    let prefix = rt
        .state
        .tabs
        .iter()
        .find_map(|t| t.table())
        .unwrap()
        .key
        .clone();
    click(&mut rt, &format!("{prefix}-row-select-1"));
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(
        view.selected_rows.iter().copied().collect::<Vec<_>>(),
        vec![1]
    );
    assert!(rt.find(&format!("table-selection-bar-{tab_id}")).is_some());
    rt.update(|s, tx| {
        s.select_rows(tab_id, 3, RowSelect::Range);
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(
        view.selected_rows.iter().copied().collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    click(&mut rt, &format!("table-delete-selected-{tab_id}"));
    let confirm = rt.state.confirm.as_ref().expect("confirm dialog");
    match &confirm.action {
        ConfirmAction::DeleteRow { rows, .. } => assert_eq!(rows, &vec![1, 2, 3]),
        _ => panic!("expected delete rows confirmation"),
    }
    click(&mut rt, "confirm-ok");
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert_eq!(view.data.as_ref().unwrap().rows.len(), 117);
    assert!(view.selected_rows.is_empty());
    assert!(rt.find(&format!("table-selection-bar-{tab_id}")).is_none());
}

#[test]
fn plain_cell_click_clears_row_selection() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.connect_demo();
        s.tabs.clear();
        s.active = 0;
        s.open_table("shop".into(), "orders".into());
        tx.instant();
    });
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    let tab_id = rt
        .state
        .tabs
        .iter()
        .find(|t| t.table().is_some())
        .unwrap()
        .id;
    let prefix = rt
        .state
        .tabs
        .iter()
        .find_map(|t| t.table())
        .unwrap()
        .key
        .clone();
    click(&mut rt, &format!("{prefix}-row-select-2"));
    assert!(
        !rt.state
            .tabs
            .iter()
            .find_map(|t| t.table())
            .unwrap()
            .selected_rows
            .is_empty()
    );
    click(&mut rt, &format!("{prefix}-cell-0-1"));
    let view = rt.state.tabs.iter().find_map(|t| t.table()).unwrap();
    assert!(view.selected_rows.is_empty());
    assert_eq!(view.selected_cell, Some((0, 1)));
    let _ = tab_id;
}

#[test]
fn command_palette_keyboard_selects_and_runs() {
    let (mut rt, _dir) = temp_app();
    let mut ev = rune::KeyEvent::from(rune::Key::Command('k'));
    ev.mods = rune::Mods::CMD;
    rt.update(|s, tx| {
        assert!(ui::on_key(s, &ev, tx));
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find("palette-input").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    type_text(&mut rt, "new");
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent::from(rune::Key::Down));
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent::from(rune::Key::Enter));
    rt.frame(1.0 / 60.0);
    assert!(rt.state.palette.is_none());
    assert_eq!(rt.state.tabs[rt.state.active].title, "Query");
}

#[test]
fn available_update_shows_sidebar_and_about_controls() {
    let (mut rt, _dir) = temp_app();
    rt.update(|s, tx| {
        s.updates.available = Some("9.9.9".into());
        s.settings_section = SettingsSection::About;
        s.open_settings();
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("about-check-updates").is_some());
    let label = rt.find("update").map(|_| ());
    assert!(label.is_some());
}
