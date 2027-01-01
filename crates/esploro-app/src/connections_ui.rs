use crate::Esploro;
use crate::icons::{Icon, icon_el};
use crate::theme;
use crate::ui::{Ui, ghost_button, icon_button, primary_button};
use esploro_core::{DbDriver, SslMode};
use rune::{Align, Color, Cursor, El, TextEdit, col, el, row, text, text_input};

fn field(
    ui: &Ui,
    key: &str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    on_edit: impl for<'a> Fn(&'a mut Esploro) -> &'a mut TextEdit + 'static,
) -> El {
    let p = ui.p;
    col()
        .key(format!("field-{key}"))
        .w_full()
        .gap(4.0)
        .child(
            text(label.to_string())
                .font(theme::label())
                .color(p.text_secondary),
        )
        .child(
            text_input(edit, theme::body())
                .key(format!("input-{key}"))
                .label(label.to_string())
                .placeholder(placeholder.to_string(), p.text_tertiary)
                .align_y(Align::Center)
                .color(p.text)
                .h(32.0)
                .px(8.0)
                .radius(6.0)
                .fill(p.bg)
                .border(1.0, p.border_strong)
                .focus_border(p.accent)
                .on_edit(on_edit),
        )
}

fn segment(ui: &Ui, key: &str, label: &str, active: bool) -> El {
    let p = ui.p;
    el().key(key.to_string())
        .role("radio")
        .label(label.to_string())
        .checked(active)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(28.0)
        .px(14.0)
        .center()
        .radius(6.0)
        .fill(if active { p.bg } else { Color::TRANSPARENT })
        .border(
            1.0,
            if active {
                p.separator
            } else {
                Color::TRANSPARENT
            },
        )
        .hover_fill(if active { p.bg } else { p.hover })
        .child(
            text(label.to_string())
                .font(theme::label())
                .color(if active { p.text } else { p.text_secondary }),
        )
}

pub fn form_modal(s: &Esploro, ui: &Ui) -> El {
    let Some(form) = &s.form else {
        return el();
    };
    let p = ui.p;
    let title = if form.editing_id.is_some() {
        "Edit Connection"
    } else {
        "New Connection"
    };

    let scrim = el()
        .key("form-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.4))
        .on_press(|s: &mut Esploro| {
            if s.form.as_ref().is_some_and(|f| !f.saving) {
                s.form = None;
            }
        });

    let name = field(
        ui,
        "conn-name",
        "Display name",
        &form.name,
        "Production",
        |s| &mut s.form.as_mut().unwrap().name,
    );
    let host = field(ui, "conn-host", "Host", &form.host, "localhost", |s| {
        &mut s.form.as_mut().unwrap().host
    });
    let port = field(ui, "conn-port", "Port", &form.port, "5432", |s| {
        &mut s.form.as_mut().unwrap().port
    });
    let socket = field(
        ui,
        "conn-socket",
        "Unix socket (optional)",
        &form.socket,
        "/var/run/postgresql",
        |s| &mut s.form.as_mut().unwrap().socket,
    );
    let database = field(
        ui,
        "conn-database",
        "Database",
        &form.database,
        "postgres",
        |s| &mut s.form.as_mut().unwrap().database,
    );
    let username = field(
        ui,
        "conn-username",
        "Username",
        &form.username,
        "postgres",
        |s| &mut s.form.as_mut().unwrap().username,
    );
    let password = field(
        ui,
        "conn-password",
        "Password",
        &form.password,
        "Saved in Keychain",
        |s| &mut s.form.as_mut().unwrap().password,
    );
    let folder = field(
        ui,
        "conn-folder",
        "Folder (optional)",
        &form.folder,
        "Work",
        |s| &mut s.form.as_mut().unwrap().folder,
    );

    let driver_postgres = form.driver == DbDriver::Postgres;
    let driver_mysql = form.driver == DbDriver::Mysql;
    let driver_row = row()
        .padding(2.0)
        .radius(8.0)
        .fill(p.control)
        .child(
            segment(ui, "driver-postgres", "PostgreSQL", driver_postgres).on_press(
                |s: &mut Esploro| {
                    if let Some(f) = s.form.as_mut() {
                        f.driver = DbDriver::Postgres;
                        f.port.replace_text("5432");
                    }
                },
            ),
        )
        .child(
            segment(ui, "driver-mysql", "MySQL / MariaDB", driver_mysql).on_press(
                |s: &mut Esploro| {
                    if let Some(f) = s.form.as_mut() {
                        f.driver = DbDriver::Mysql;
                        f.port.replace_text("3306");
                    }
                },
            ),
        );

    let ssl_label = match form.ssl_mode {
        SslMode::Disable => "Disable",
        SslMode::Prefer => "Prefer",
        SslMode::Require => "Require",
        SslMode::VerifyFull => "Verify full",
    };

    let mut body = col()
        .key("conn-form-body")
        .w_full()
        .gap(12.0)
        .min_h(0.0)
        .shrink()
        .scroll(rune::ScrollSpec::default())
        .padding(20.0)
        .child(name)
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Database type")
                        .font(theme::label())
                        .color(p.text_secondary),
                )
                .child(row().child(driver_row)),
        )
        .child(
            row()
                .gap(12.0)
                .w_full()
                .child(col().grow(2.0).shrink().child(host))
                .child(col().w(96.0).shrink().child(port)),
        )
        .child(socket)
        .child(
            row()
                .gap(12.0)
                .w_full()
                .child(col().grow(1.0).shrink().child(database))
                .child(col().grow(1.0).shrink().child(username)),
        )
        .child(password)
        .child(
            row()
                .gap(12.0)
                .w_full()
                .child(
                    col()
                        .w(150.0)
                        .gap(4.0)
                        .child(
                            text("SSL mode")
                                .font(theme::label())
                                .color(p.text_secondary),
                        )
                        .child(
                            el().key("ssl-cycle")
                                .role("button")
                                .label(format!("SSL mode: {ssl_label}"))
                                .focusable(true)
                                .press_on_return()
                                .cursor(Cursor::Pointer)
                                .w_full()
                                .h(32.0)
                                .px(10.0)
                                .center_y()
                                .justify_between()
                                .radius(6.0)
                                .fill(p.control)
                                .hover_fill(p.hover)
                                .on_press(|s: &mut Esploro| {
                                    if let Some(f) = s.form.as_mut() {
                                        f.ssl_mode = match f.ssl_mode {
                                            SslMode::Prefer => SslMode::Disable,
                                            SslMode::Disable => SslMode::Require,
                                            SslMode::Require => SslMode::VerifyFull,
                                            SslMode::VerifyFull => SslMode::Prefer,
                                        };
                                    }
                                })
                                .child(text(ssl_label).font(theme::body()).color(p.text))
                                .child(icon_el(Icon::ChevronDown, 10.0, p.text_tertiary)),
                        ),
                )
                .child(col().grow(1.0).shrink().child(folder)),
        );

    if let Some(result) = &form.result {
        body = body.child(
            row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(p.success.alpha(0.12))
                .border(1.0, p.success.alpha(0.3))
                .child(icon_el(Icon::Check, 12.0, p.success))
                .child(text(result.clone()).font(theme::body()).color(p.success)),
        );
    }
    if let Some(error) = &form.error {
        body = body.child(
            row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(p.danger.alpha(0.1))
                .border(1.0, p.danger.alpha(0.3))
                .child(icon_el(Icon::X, 12.0, p.danger))
                .child(
                    text(error.clone())
                        .font(theme::body())
                        .color(p.danger)
                        .wrap()
                        .grow(1.0),
                ),
        );
    }

    let footer = row()
        .key("conn-form-footer")
        .w_full()
        .gap(8.0)
        .center_y()
        .px(20.0)
        .py(12.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.separator)
        .child(
            ghost_button(
                ui,
                "conn-form-test",
                if form.testing {
                    "Testing…"
                } else {
                    "Test connection"
                },
            )
            .on_press(|s: &mut Esploro| {
                if s.form.as_ref().is_some_and(|f| !f.testing && !f.saving) {
                    s.test_form();
                }
            }),
        )
        .child(el().grow(1.0))
        .child(
            ghost_button(ui, "conn-form-cancel", "Cancel").on_press(|s: &mut Esploro| {
                if s.form.as_ref().is_some_and(|f| !f.saving) {
                    s.form = None;
                }
            }),
        )
        .child(
            primary_button(
                ui,
                "conn-form-save",
                if form.saving { "Saving…" } else { "Save" },
            )
            .on_press(|s: &mut Esploro| {
                if s.form.as_ref().is_some_and(|f| !f.saving) {
                    s.save_form();
                }
            }),
        );

    let card = col()
        .key("conn-form-card")
        .role("dialog")
        .label(title)
        .w(496.0)
        .max_h_frac(0.96)
        .radius(12.0)
        .fill(p.bg)
        .border(1.0, p.separator)
        .shadow(12.0, 36.0, Color::BLACK.alpha(0.18))
        .child(
            row()
                .w_full()
                .h(48.0)
                .px(20.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.separator)
                .child(text(title).font(theme::title()).color(p.text).grow(1.0))
                .child(
                    icon_button(ui, "conn-form-close", "Close", Icon::X).on_press(
                        |s: &mut Esploro| {
                            if s.form.as_ref().is_some_and(|f| !f.saving) {
                                s.form = None;
                            }
                        },
                    ),
                ),
        )
        .child(body)
        .child(footer);

    col()
        .key("conn-form-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(card)
}
