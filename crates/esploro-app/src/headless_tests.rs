use crate::ui;
use crate::{ConfirmAction, Esploro, SettingsSection};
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
