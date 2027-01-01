use crate::icons::{Icon, icon_el};
use crate::theme;
use crate::ui::{Ui, ghost_button, icon_button, primary_button};
use crate::{Confirm, ConfirmAction, Esploro, RolesView};
use esploro_core::DbDriver;
use rune::{Align, Color, Cursor, Cx, El, col, el, row, text, text_input};
use rune_kit::ScrollBar;

fn roles_for(s: &Esploro, tab_id: u64) -> Option<&RolesView> {
    s.tabs
        .iter()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.roles())
}

fn roles_for_mut(s: &mut Esploro, tab_id: u64) -> Option<&mut RolesView> {
    s.tabs
        .iter_mut()
        .find(|t| t.id == tab_id)
        .and_then(|t| t.roles_mut())
}

fn yes_no(v: bool) -> &'static str {
    if v { "yes" } else { "no" }
}

fn property(ui: &Ui, label: &str, value: &str) -> El {
    let p = ui.p;
    row()
        .w_full()
        .py(3.0)
        .gap(8.0)
        .child(
            text(label.to_string())
                .font(theme::label())
                .color(p.text_secondary)
                .w(130.0),
        )
        .child(
            text(value.to_string())
                .font(theme::body())
                .color(p.text)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}

pub fn view(s: &Esploro, ui: &Ui, tab_id: u64, _cx: &mut Cx<Esploro>) -> El {
    let p = ui.p;
    let Some(view) = roles_for(s, tab_id) else {
        return col();
    };

    let driver_is_pg = s
        .session
        .as_ref()
        .is_some_and(|session| matches!(session.driver, DbDriver::Postgres));

    let toolbar = crate::ui::workspace_toolbar(ui, format!("roles-toolbar-{tab_id}"))
        .child(icon_el(Icon::User, 16.0, p.text_secondary))
        .child(text("Roles").font(theme::title()).color(p.text))
        .child(el().grow(1.0))
        .child(
            icon_button(
                ui,
                format!("roles-refresh-{tab_id}"),
                "Refresh roles",
                Icon::Refresh,
            )
            .on_press(move |s: &mut Esploro| s.refresh_roles(tab_id)),
        )
        .child(
            (if view.creating {
                ghost_button(ui, format!("roles-new-{tab_id}"), "Close")
            } else {
                primary_button(ui, format!("roles-new-{tab_id}"), "New Role")
            })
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
                col()
                    .w_full()
                    .grow(1.0)
                    .center()
                    .gap(6.0)
                    .child(icon_el(Icon::User, 26.0, p.text_tertiary))
                    .child(
                        text("Roles are supported for PostgreSQL connections")
                            .font(theme::title())
                            .color(p.text),
                    )
                    .child(
                        text("MySQL and MariaDB users are managed through grants in the table viewer.")
                            .font(theme::label())
                            .color(p.text_secondary),
                    ),
            );
    }

    let mut body = col()
        .key(format!("roles-body-{tab_id}"))
        .w_full()
        .grow(1.0)
        .min_h(0.0);

    if view.creating {
        let name = text_input(&view.new_name, theme::body())
            .key(format!("role-new-name-{tab_id}"))
            .label("Role name")
            .placeholder("Role name", p.text_tertiary)
            .align_y(Align::Center)
            .color(p.text)
            .h(28.0)
            .px(8.0)
            .radius(6.0)
            .fill(p.control)
            .border(1.0, Color::TRANSPARENT)
            .focus_border(p.accent)
            .grow(1.0)
            .min_w(100.0)
            .max_w(220.0)
            .on_edit(move |s: &mut Esploro| &mut roles_for_mut(s, tab_id).unwrap().new_name);
        let password = text_input(&view.new_password, theme::body())
            .key(format!("role-new-password-{tab_id}"))
            .label("Password")
            .placeholder("Password (optional)", p.text_tertiary)
            .align_y(Align::Center)
            .color(p.text)
            .h(28.0)
            .px(8.0)
            .radius(6.0)
            .fill(p.control)
            .border(1.0, Color::TRANSPARENT)
            .focus_border(p.accent)
            .grow(1.0)
            .min_w(100.0)
            .max_w(220.0)
            .on_edit(move |s: &mut Esploro| &mut roles_for_mut(s, tab_id).unwrap().new_password);
        let login_on = view.new_login;
        let track = row()
            .size(28.0, 16.0)
            .px(2.0)
            .radius(8.0)
            .center_y()
            .fill(if login_on { p.accent } else { p.selected });
        let track = if login_on { track.justify_end() } else { track };
        let login_btn = row()
            .key(format!("role-new-login-{tab_id}"))
            .role("switch")
            .label("Can login")
            .checked(login_on)
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .h(28.0)
            .px(8.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(p.control)
            .border(1.0, p.separator)
            .on_press(move |s: &mut Esploro| {
                if let Some(r) = roles_for_mut(s, tab_id) {
                    r.new_login = !r.new_login;
                }
            })
            .child(
                track.child(el().size(12.0, 12.0).radius(6.0).fill(if login_on {
                    p.inverse
                } else {
                    p.text_secondary
                })),
            )
            .child(text("Can login").font(theme::body()).color(p.text));
        body = body.child(
            row()
                .key(format!("role-create-{tab_id}"))
                .w_full()
                .px(16.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .fill(p.sidebar)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.separator)
                .child(name)
                .child(password)
                .child(login_btn)
                .child(el().grow(1.0))
                .child(
                    primary_button(ui, format!("role-create-submit-{tab_id}"), "Create")
                        .on_press(move |s: &mut Esploro| s.create_role(tab_id)),
                ),
        );
    }

    if let Some(error) = &view.error {
        body = body.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .fill(p.danger.alpha(0.08))
                .border_sides([0.0, 0.0, 1.0, 0.0], p.danger.alpha(0.3))
                .child(icon_el(Icon::X, 12.0, p.danger))
                .child(text(error.clone()).font(theme::body()).color(p.danger)),
        );
    }

    let mut list = col()
        .key(format!("roles-list-{tab_id}"))
        .w(228.0)
        .h_full()
        .gap(1.0)
        .padding(8.0)
        .fill(p.sidebar)
        .scroll(rune::ScrollSpec::default())
        .border_sides([0.0, ui.hair, 0.0, 0.0], p.separator);

    if view.loading {
        list = list.child(
            text("Loading roles…")
                .font(theme::label())
                .color(p.text_secondary)
                .padding(6.0),
        );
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
                .hover_fill(p.hover)
                .on_press(move |s: &mut Esploro| s.select_role(tab_id, name.clone()))
                .child(icon_el(
                    if role.can_login {
                        Icon::User
                    } else {
                        Icon::Layers
                    },
                    12.0,
                    if selected { p.accent } else { p.text_tertiary },
                ))
                .child(
                    text(role.name.clone())
                        .font(theme::body())
                        .color(p.text)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(meta)
                        .font(theme::label())
                        .color(p.text_secondary)
                        .px(6.0)
                        .py(4.0)
                        .radius(4.0)
                        .fill(p.bg),
                ),
        );
    }

    let mut detail = col()
        .key(format!("role-detail-{tab_id}"))
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(16.0)
        .gap(16.0)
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
                            el().size(34.0, 34.0)
                                .center()
                                .radius(8.0)
                                .fill(p.keyword.alpha(0.14))
                                .border(1.0, p.keyword.alpha(0.3))
                                .child(icon_el(Icon::User, 16.0, p.keyword)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(4.0)
                                .child(
                                    text(role.name.clone())
                                        .wrap()
                                        .font(theme::page_title())
                                        .color(p.text),
                                )
                                .child(
                                    text(format!(
                                        "{} · connection limit {}",
                                        if role.can_login {
                                            "Can login"
                                        } else {
                                            "Group role"
                                        },
                                        role.conn_limit
                                    ))
                                    .font(theme::label())
                                    .color(p.text_secondary),
                                ),
                        )
                        .child(
                            ghost_button(ui, format!("role-drop-{tab_id}"), "Drop Role").on_press(
                                {
                                    let name = role.name.clone();
                                    move |s: &mut Esploro| {
                                        s.ask(Confirm {
                                            title: "Drop role?".into(),
                                            detail: format!("This runs DROP ROLE \"{}\".", name),
                                            action: ConfirmAction::DropRole {
                                                tab_id,
                                                name: name.clone(),
                                            },
                                        });
                                    }
                                },
                            ),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .padding(12.0)
                        .radius(8.0)
                        .fill(p.bg)
                        .border(1.0, p.separator)
                        .child(
                            text("Attributes")
                                .font(theme::title())
                                .color(p.text)
                                .pb(4.0),
                        )
                        .child(property(ui, "Superuser", yes_no(role.is_superuser)))
                        .child(property(ui, "Inherit", yes_no(role.inherit)))
                        .child(property(ui, "Create role", yes_no(role.create_role)))
                        .child(property(ui, "Create database", yes_no(role.create_db)))
                        .child(property(ui, "Can login", yes_no(role.can_login)))
                        .child(property(ui, "Replication", yes_no(role.replication)))
                        .child(property(ui, "Bypass RLS", yes_no(role.bypass_rls))),
                );
        }
        if let Some(members) = &view.members {
            detail = detail.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .padding(12.0)
                    .radius(8.0)
                    .fill(p.bg)
                    .border(1.0, p.separator)
                    .child(
                        text("Memberships")
                            .font(theme::title())
                            .color(p.text)
                            .pb(4.0),
                    )
                    .child(property(
                        ui,
                        "Member of",
                        &if members.member_of.is_empty() {
                            "—".to_string()
                        } else {
                            members.member_of.join(", ")
                        },
                    ))
                    .child(property(
                        ui,
                        "Members",
                        &if members.members.is_empty() {
                            "—".to_string()
                        } else {
                            members.members.join(", ")
                        },
                    )),
            );
        }
        if let Some(privileges) = &view.privileges {
            let mut card = col()
                .w_full()
                .gap(4.0)
                .padding(12.0)
                .radius(8.0)
                .fill(p.bg)
                .border(1.0, p.separator)
                .child(
                    text("Privileges")
                        .font(theme::title())
                        .color(p.text)
                        .pb(4.0),
                );
            if privileges.table_grants.is_empty() && privileges.schema_grants.is_empty() {
                card = card.child(
                    text("No explicit grants")
                        .font(theme::label())
                        .color(p.text_secondary),
                );
            }
            for grant in &privileges.schema_grants {
                card = card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(format!("SCHEMA {}", grant.schema))
                                .shrink()
                                .wrap()
                                .font(theme::mono(12.0))
                                .color(p.type_color),
                        )
                        .child(
                            text(grant.privileges.join(", "))
                                .shrink()
                                .wrap()
                                .font(theme::label())
                                .color(p.text_secondary),
                        ),
                );
            }
            for grant in &privileges.table_grants {
                card = card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(format!("{}.{}", grant.schema, grant.table))
                                .shrink()
                                .wrap()
                                .font(theme::mono(12.0))
                                .color(p.string),
                        )
                        .child(
                            text(grant.privileges.join(", "))
                                .shrink()
                                .wrap()
                                .font(theme::label())
                                .color(p.text_secondary),
                        ),
                );
            }
            detail = detail.child(card);
        }
    } else {
        detail = detail
            .child(el().grow(1.0))
            .child(
                col()
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .child(icon_el(Icon::User, 26.0, p.text_tertiary))
                    .child(text("Select a role").font(theme::title()).color(p.text))
                    .child(
                        text("Inspect memberships and privileges.")
                            .font(theme::label())
                            .color(p.text_secondary),
                    ),
            )
            .child(el().grow(1.0));
    }

    body = body.child(
        row()
            .key(format!("roles-split-{tab_id}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(list.scroll_bar(&ui.kit))
            .child(detail.scroll_bar(&ui.kit)),
    );

    col()
        .key(format!("roles-view-{tab_id}"))
        .w_full()
        .h_full()
        .child(toolbar)
        .child(body)
}
