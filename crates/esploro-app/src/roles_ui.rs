use crate::ui::{ghost_button, primary_button, Ui};
use crate::{Confirm, ConfirmAction, Esploro, RolesView};
use esploro_core::DbDriver;
use rune::tok::type_;
use rune::{Color, Cursor, Cx, El, Tx, col, el, row, text, text_input};

fn roles_for<'a>(s: &'a Esploro, tab_id: u64) -> Option<&'a RolesView> {
    s.tabs.iter().find(|t| t.id == tab_id).and_then(|t| t.roles())
}

fn roles_for_mut<'a>(s: &'a mut Esploro, tab_id: u64) -> Option<&'a mut RolesView> {
    s.tabs
        .iter_mut()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.roles_mut())
}

pub fn view(s: &Esploro, ui: &Ui, tab_id: u64, _cx: &mut Cx<Esploro>) -> El {
    let t = &ui.t;
    let Some(view) = roles_for(s, tab_id) else {
        return col();
    };

    let driver_is_pg = s
        .session
        .as_ref()
        .is_some_and(|session| matches!(session.driver, DbDriver::Postgres));

    let mut toolbar = row()
        .key(format!("roles-toolbar-{tab_id}"))
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
        .child(text("Roles").font(type_::TITLE).color(t.text))
        .child(el().grow(1.0))
        .child(
            ghost_button(ui, format!("roles-refresh-{tab_id}"), "Refresh")
                .on_press(move |s: &mut Esploro| s.refresh_roles(tab_id)),
        )
        .child(
            primary_button(
                ui,
                format!("roles-new-{tab_id}"),
                if view.creating { "Close" } else { "New Role" },
            )
            .on_press(move |s: &mut Esploro| {
                if let Some(r) = roles_for_mut(s, tab_id) {
                    r.creating = !r.creating;
                    r.error = None;
                }
            }),
        );

    if !driver_is_pg {
        return col()
            .key(format!("roles-view-{tab_id}"))
            .w_full()
            .h_full()
            .child(toolbar)
            .child(
                text("Roles are supported for PostgreSQL connections.")
                    .font(type_::BODY)
                    .color(t.text_secondary)
                    .padding(16.0),
            );
    }

    let mut body = col()
        .key(format!("roles-body-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0);

    if view.creating {
        let name = text_input(&view.new_name, type_::BODY)
            .key(format!("role-new-name-{tab_id}"))
            .label("Role name")
            .placeholder("Role name", t.text_secondary)
            .color(t.text)
            .h(28.0)
            .px(8.0)
            .radius(6.0)
            .fill(t.bg)
            .border(1.0, t.card_border)
            .focus_border(ui.accent)
            .w(200.0)
            .on_edit(move |s: &mut Esploro| &mut roles_for_mut(s, tab_id).unwrap().new_name);
        let password = text_input(&view.new_password, type_::BODY)
            .key(format!("role-new-password-{tab_id}"))
            .label("Password")
            .placeholder("Password (optional)", t.text_secondary)
            .color(t.text)
            .h(28.0)
            .px(8.0)
            .radius(6.0)
            .fill(t.bg)
            .border(1.0, t.card_border)
            .focus_border(ui.accent)
            .w(200.0)
            .on_edit(move |s: &mut Esploro| {
                &mut roles_for_mut(s, tab_id).unwrap().new_password
            });
        let login_on = view.new_login;
        let login_btn = el()
            .key(format!("role-new-login-{tab_id}"))
            .role("switch")
            .label("Can login")
            .checked(login_on)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .h(28.0)
            .px(10.0)
            .center()
            .radius(6.0)
            .fill(if login_on { ui.accent } else { t.control_off })
            .on_press(move |s: &mut Esploro| {
                if let Some(r) = roles_for_mut(s, tab_id) {
                    r.new_login = !r.new_login;
                }
            })
            .child(
                text(if login_on { "Can login" } else { "No login" })
                    .font(type_::LABEL)
                    .color(if login_on { Color::WHITE } else { t.text }),
            );
        body = body.child(
            row()
                .key(format!("role-create-{tab_id}"))
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .fill(t.card)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
                .child(name)
                .child(password)
                .child(login_btn)
                .child(
                    primary_button(ui, format!("role-create-submit-{tab_id}"), "Create")
                        .on_press(move |s: &mut Esploro| s.create_role(tab_id)),
                ),
        );
    }

    if let Some(error) = &view.error {
        body = body.child(
            text(error.clone())
                .font(type_::LABEL)
                .color(rune::oklch(0.58, 0.19, 25.0))
                .padding(10.0),
        );
    }

    let mut list = col()
        .key(format!("roles-list-{tab_id}"))
        .w(240.0)
        .h_full()
        .gap(2.0)
        .padding(8.0)
        .scroll(rune::ScrollSpec::default())
        .border_sides([0.0, 1.0, 0.0, 0.0], t.separator);

    if view.loading {
        list = list.child(text("Loading roles…").font(type_::LABEL).color(t.text_secondary));
    }
    for role in &view.roles {
        let name = role.name.clone();
        let selected = view.selected.as_deref() == Some(name.as_str());
        let meta = if role.is_superuser {
            "superuser"
        } else if role.can_login {
            "login"
        } else {
            "group"
        };
        list = list.child(
            row()
                .key(format!("role-{name}"))
                .role("option")
                .label(name.clone())
                .focusable(true)
                .focus_selected(selected)
                .focus_on_press()
                .cursor(Cursor::Pointer)
                .w_full()
                .h(30.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(if selected { ui.accent.alpha(0.16) } else { Color::TRANSPARENT })
                .hover_fill(t.hover)
                .on_press(move |s: &mut Esploro| s.select_role(tab_id, name.clone()))
                .child(
                    text(role.name.clone())
                        .font(type_::LABEL)
                        .color(t.text)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(meta)
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );
    }

    let mut detail = col()
        .key(format!("role-detail-{tab_id}"))
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(16.0)
        .gap(10.0)
        .scroll(rune::ScrollSpec::default());

    if let Some(selected) = &view.selected {
        if let Some(role) = view.roles.iter().find(|r| &r.name == selected) {
            detail = detail
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(role.name.clone())
                                .font(rune::TextStyle::new(18.0, 600.0))
                                .color(t.text)
                                .grow(1.0),
                        )
                        .child(
                            ghost_button(ui, format!("role-drop-{tab_id}"), "Drop Role")
                                .on_press({
                                    let name = role.name.clone();
                                    move |s: &mut Esploro| {
                                        s.confirm = Some(Confirm {
                                            title: "Drop role?".into(),
                                            detail: format!("This runs DROP ROLE \"{}\".", name),
                                            action: ConfirmAction::DropRole {
                                                tab_id,
                                                name: name.clone(),
                                            },
                                        });
                                    }
                                }),
                        ),
                )
                .child(
                    text(format!(
                        "Superuser: {} · Inherit: {} · Create role: {} · Create DB: {} · Login: {} · Replication: {} · Bypass RLS: {} · Connection limit: {}",
                        yes_no(role.is_superuser),
                        yes_no(role.inherit),
                        yes_no(role.create_role),
                        yes_no(role.create_db),
                        yes_no(role.can_login),
                        yes_no(role.replication),
                        yes_no(role.bypass_rls),
                        role.conn_limit
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .wrap(),
                );
        }
        if let Some(members) = &view.members {
            detail = detail
                .child(text("Memberships").font(type_::TITLE).color(t.text))
                .child(
                    text(format!(
                        "Member of: {}",
                        if members.member_of.is_empty() {
                            "—".to_string()
                        } else {
                            members.member_of.join(", ")
                        }
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .wrap(),
                )
                .child(
                    text(format!(
                        "Members: {}",
                        if members.members.is_empty() {
                            "—".to_string()
                        } else {
                            members.members.join(", ")
                        }
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .wrap(),
                );
        }
        if let Some(privileges) = &view.privileges {
            detail = detail.child(text("Privileges").font(type_::TITLE).color(t.text));
            if privileges.table_grants.is_empty() && privileges.schema_grants.is_empty() {
                detail = detail.child(
                    text("No explicit grants")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                );
            }
            for grant in &privileges.schema_grants {
                detail = detail.child(
                    text(format!(
                        "SCHEMA {}: {}",
                        grant.schema,
                        grant.privileges.join(", ")
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                );
            }
            for grant in &privileges.table_grants {
                detail = detail.child(
                    text(format!(
                        "{}.{}: {}",
                        grant.schema,
                        grant.table,
                        grant.privileges.join(", ")
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                );
            }
        }
    } else {
        detail = detail.child(
            text("Select a role to inspect its memberships and privileges.")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }

    body = body.child(
        row()
            .key(format!("roles-split-{tab_id}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(list)
            .child(detail),
    );

    col()
        .key(format!("roles-view-{tab_id}"))
        .w_full()
        .h_full()
        .child(toolbar)
        .child(body)
}

fn yes_no(v: bool) -> &'static str {
    if v {
        "yes"
    } else {
        "no"
    }
}
