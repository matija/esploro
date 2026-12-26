use crate::Esploro;
use crate::ui::{Ui, ghost_button, primary_button};
use esploro_core::{DbDriver, SslMode};
use rune::tok::type_;
use rune::{Color, Cursor, El, TextEdit, col, el, row, text, text_input};

fn field(
    ui: &Ui,
    key: &str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    on_edit: impl for<'a> Fn(&'a mut Esploro) -> &'a mut TextEdit + 'static,
) -> El {
    let t = &ui.t;
    col()
        .key(format!("field-{key}"))
        .w_full()
        .gap(4.0)
        .child(
            text(label.to_string())
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(
            text_input(edit, type_::BODY)
                .key(format!("input-{key}"))
                .label(label.to_string())
                .placeholder(placeholder.to_string(), t.text_secondary)
                .color(t.text)
                .h(30.0)
                .px(8.0)
                .radius(6.0)
                .fill(t.bg)
                .border(1.0, t.card_border)
                .focus_border(ui.accent)
                .on_edit(on_edit),
        )
}

pub fn form_modal(s: &Esploro, ui: &Ui) -> El {
    let Some(form) = &s.form else {
        return el();
    };
    let t = &ui.t;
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
        .fill(Color::BLACK.alpha(0.35))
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
        .gap(6.0)
        .child(
            el().key("driver-postgres")
                .role("button")
                .label("PostgreSQL")
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .h(26.0)
                .px(10.0)
                .center()
                .radius(6.0)
                .fill(if driver_postgres {
                    ui.accent
                } else {
                    t.control_off
                })
                .on_press(|s: &mut Esploro| {
                    if let Some(f) = s.form.as_mut() {
                        f.driver = DbDriver::Postgres;
                        f.port.replace_text("5432");
                    }
                })
                .child(
                    text("PostgreSQL")
                        .font(type_::LABEL)
                        .color(if driver_postgres {
                            Color::WHITE
                        } else {
                            t.text
                        }),
                ),
        )
        .child(
            el().key("driver-mysql")
                .role("button")
                .label("MySQL / MariaDB")
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .h(26.0)
                .px(10.0)
                .center()
                .radius(6.0)
                .fill(if driver_mysql {
                    ui.accent
                } else {
                    t.control_off
                })
                .on_press(|s: &mut Esploro| {
                    if let Some(f) = s.form.as_mut() {
                        f.driver = DbDriver::Mysql;
                        f.port.replace_text("3306");
                    }
                })
                .child(
                    text("MySQL / MariaDB")
                        .font(type_::LABEL)
                        .color(if driver_mysql { Color::WHITE } else { t.text }),
                ),
        );

    let ssl_label = match form.ssl_mode {
        SslMode::Disable => "SSL: Disable",
        SslMode::Prefer => "SSL: Prefer",
        SslMode::Require => "SSL: Require",
        SslMode::VerifyFull => "SSL: Verify full",
    };
    let ssl_row = row()
        .gap(6.0)
        .child(
            ghost_button(ui, "ssl-cycle", ssl_label).on_press(|s: &mut Esploro| {
                if let Some(f) = s.form.as_mut() {
                    f.ssl_mode = match f.ssl_mode {
                        SslMode::Prefer => SslMode::Disable,
                        SslMode::Disable => SslMode::Require,
                        SslMode::Require => SslMode::VerifyFull,
                        SslMode::VerifyFull => SslMode::Prefer,
                    };
                }
            }),
        );

    let mut body = col()
        .key("conn-form-body")
        .w_full()
        .gap(10.0)
        .scroll(rune::ScrollSpec::default())
        .child(name)
        .child(driver_row)
        .child(
            row()
                .gap(8.0)
                .w_full()
                .child(col().grow(2.0).shrink().child(host))
                .child(col().w(100.0).shrink().child(port)),
        )
        .child(socket)
        .child(
            row()
                .gap(8.0)
                .w_full()
                .child(col().grow(1.0).shrink().child(database))
                .child(col().grow(1.0).shrink().child(username)),
        )
        .child(password)
        .child(row().gap(8.0).w_full().child(ssl_row))
        .child(folder);

    if let Some(result) = &form.result {
        body = body.child(text(result.clone()).font(type_::LABEL).color(ui.accent));
    }
    if let Some(error) = &form.error {
        body = body.child(
            text(error.clone())
                .font(type_::LABEL)
                .color(rune::oklch(0.58, 0.19, 25.0)),
        );
    }

    let mut actions = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(
            ghost_button(ui, "conn-form-cancel", "Cancel").on_press(|s: &mut Esploro| {
                if s.form.as_ref().is_some_and(|f| !f.saving) {
                    s.form = None;
                }
            }),
        )
        .child(
            ghost_button(
                ui,
                "conn-form-test",
                if form.testing { "Testing…" } else { "Test" },
            )
            .on_press(|s: &mut Esploro| {
                if s.form.as_ref().is_some_and(|f| !f.testing && !f.saving) {
                    s.test_form();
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
    let _ = &mut actions;

    let card = col()
        .key("conn-form-card")
        .role("dialog")
        .label(title)
        .w(520.0)
        .max_h(620.0)
        .gap(12.0)
        .padding(20.0)
        .radius(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(text(title).font(type_::TITLE).color(t.text))
        .child(body)
        .child(actions);

    col()
        .key("conn-form-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(card)
}
