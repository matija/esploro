use crate::theme;
use crate::ui::{Ui, ghost_button, primary_button};
use crate::{Confirm, ConfirmAction, Esploro, SettingsSection};
use esploro_core::license::LicenseTier;
use esploro_core::mcp::activity::ActivityStatus;
use esploro_core::mcp::lifecycle::McpStatus;
use rune::tok::type_;
use rune::{Color, Cursor, Cx, El, Tx, col, el, row, text, text_input};
use rune_kit::ScrollBar;

const SECTIONS: [(SettingsSection, &str); 7] = [
    (SettingsSection::Appearance, "Appearance"),
    (SettingsSection::Editor, "Editor"),
    (SettingsSection::DataGrid, "Data Grid"),
    (SettingsSection::Mcp, "MCP"),
    (SettingsSection::McpActivity, "MCP Activity"),
    (SettingsSection::License, "License"),
    (SettingsSection::About, "About"),
];

pub fn view(s: &Esploro, ui: &Ui, _cx: &mut Cx<Esploro>) -> El {
    let p = ui.p;
    let mut nav = col()
        .key("settings-nav")
        .w(168.0)
        .h_full()
        .padding(10.0)
        .gap(2.0)
        .fill(p.bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.separator);
    for (section, label) in SECTIONS {
        let active = s.settings_section == section;
        nav = nav.child(
            el().key(format!("settings-nav-{label}"))
                .role("button")
                .label(label)
                .focusable(true)
                .focus_selected(active)
                .focus_on_press()
                .cursor(Cursor::Pointer)
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    p.selected
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(p.hover)
                .on_press(move |s: &mut Esploro| s.settings_section = section)
                .child(text(label).font(theme::body()).color(if active {
                    p.text
                } else {
                    p.text_secondary
                })),
        );
    }

    let mut main = col()
        .key("settings-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(28.0)
        .gap(12.0)
        .scroll(rune::ScrollSpec::default());

    main = match s.settings_section {
        SettingsSection::Appearance => appearance(s, ui, main),
        SettingsSection::Editor => editor(s, ui, main),
        SettingsSection::DataGrid => data_grid(s, ui, main),
        SettingsSection::Mcp => mcp(s, ui, main),
        SettingsSection::McpActivity => mcp_activity(s, ui, main),
        SettingsSection::License => license(s, ui, main),
        SettingsSection::About => about(s, ui, main),
    };
    main = main.scroll_bar(&ui.kit);

    col().key("settings-view").w_full().h_full().child(
        row()
            .key("settings-split")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(nav)
            .child(main),
    )
}

fn heading(ui: &Ui, label: &str) -> El {
    text(label.to_string())
        .font(theme::display())
        .color(ui.p.text)
        .padding(0.0)
}

fn toggle(ui: &Ui, key: impl Into<String>, label: &str, on: bool) -> El {
    let t = &ui.t;
    el().key(key.into())
        .role("switch")
        .label(label.to_string())
        .checked(on)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .h(28.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if on { ui.accent } else { t.control_off })
        .child(
            text(format!("{}: {}", label, if on { "On" } else { "Off" }))
                .font(type_::LABEL)
                .color(if on { Color::WHITE } else { t.text }),
        )
}

fn appearance(s: &Esploro, ui: &Ui, mut main: El) -> El {
    main = main.child(heading(ui, "Appearance"));
    main = main.child(text("Theme").font(type_::LABEL).color(ui.t.text_secondary));
    let theme = s.prefs.ui.theme.clone();
    let mut choices = row().gap(8.0);
    for (label, value) in [
        ("Light", "tairiki-light"),
        ("Dark", "tairiki-dark"),
        ("System", "system"),
    ] {
        let active = theme == value;
        choices = choices.child(
            el().key(format!("theme-{value}"))
                .role("radio")
                .label(label)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .h(28.0)
                .px(12.0)
                .center()
                .radius(6.0)
                .fill(if active { ui.accent } else { ui.t.control_off })
                .on_press(move |s: &mut Esploro| {
                    s.update_settings(|p| p.ui.theme = value.to_string());
                    s.dark = value == "tairiki-dark";
                })
                .child(text(label).font(type_::LABEL).color(if active {
                    Color::WHITE
                } else {
                    ui.t.text
                })),
        );
    }
    main.child(choices)
}

fn editor(s: &Esploro, ui: &Ui, mut main: El) -> El {
    main = main.child(heading(ui, "Editor"));
    let tab_size = s.prefs.editor.tab_size;
    main = main.child(
        row()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("Tab size: {tab_size}"))
                    .font(type_::BODY)
                    .color(ui.t.text),
            )
            .child(
                ghost_button(ui, "editor-tab-dec", "−").on_press(|s: &mut Esploro| {
                    s.update_settings(|p| {
                        p.editor.tab_size = p.editor.tab_size.saturating_sub(1).max(1)
                    });
                }),
            )
            .child(
                ghost_button(ui, "editor-tab-inc", "+").on_press(|s: &mut Esploro| {
                    s.update_settings(|p| p.editor.tab_size = (p.editor.tab_size + 1).min(8));
                }),
            ),
    );
    let wrap = s.prefs.editor.word_wrap;
    main.child(
        toggle(ui, "editor-wrap", "Word wrap", wrap).on_press(|s: &mut Esploro| {
            let next = !s.prefs.editor.word_wrap;
            s.update_settings(|p| p.editor.word_wrap = next);
        }),
    )
}

fn data_grid(s: &Esploro, ui: &Ui, mut main: El) -> El {
    main = main.child(heading(ui, "Data Grid"));
    let size = s.prefs.grid.page_size;
    main = main.child(
        row()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("Page size: {size}"))
                    .font(type_::BODY)
                    .color(ui.t.text),
            )
            .child(
                ghost_button(ui, "grid-page-dec", "−").on_press(|s: &mut Esploro| {
                    s.update_settings(|p| {
                        p.grid.page_size = p.grid.page_size.saturating_sub(50).max(50)
                    });
                }),
            )
            .child(
                ghost_button(ui, "grid-page-inc", "+").on_press(|s: &mut Esploro| {
                    s.update_settings(|p| p.grid.page_size = (p.grid.page_size + 50).min(1000));
                }),
            ),
    );
    let show_count = s.prefs.grid.show_total_count;
    main.child(
        toggle(ui, "grid-total-count", "Show total count", show_count).on_press(
            |s: &mut Esploro| {
                let next = !s.prefs.grid.show_total_count;
                s.update_settings(|p| p.grid.show_total_count = next);
            },
        ),
    )
}

fn mcp(s: &Esploro, ui: &Ui, mut main: El) -> El {
    let t = &ui.t;
    let policy = &s.mcp_policy;
    main = main.child(heading(ui, "MCP"));
    main = main.child(
        text("Local MCP clients can inspect granted connections and run read-only SQL.")
            .font(type_::BODY)
            .color(t.text_secondary)
            .wrap(),
    );

    let (status_text, status_color) = match &s.mcp_status {
        McpStatus::Starting => ("Starting…".to_string(), t.text_secondary),
        McpStatus::Running => ("Listener running".to_string(), ui.accent),
        McpStatus::Stopped => ("Listener stopped".to_string(), t.text_secondary),
        McpStatus::Error { message } => (
            format!("Listener error: {message}"),
            rune::oklch(0.58, 0.19, 25.0),
        ),
    };
    main = main.child(
        text(status_text)
            .font(type_::LABEL)
            .color(status_color)
            .wrap(),
    );

    let enabled = policy.enabled;
    main = main.child(
        row()
            .gap(8.0)
            .child(
                toggle(ui, "mcp-enabled", "Enable MCP", enabled).on_press(|s: &mut Esploro| {
                    let next = !s.mcp_policy.enabled;
                    s.set_mcp_enabled(next);
                }),
            )
            .child(
                toggle(
                    ui,
                    "mcp-local-launch",
                    "Allow local MCP launch",
                    policy.local_launch_enabled,
                )
                .on_press(|s: &mut Esploro| {
                    let next = !s.mcp_policy.local_launch_enabled;
                    s.set_mcp_local_launch(next);
                }),
            )
            .child(
                ghost_button(ui, "mcp-retry", "Retry listener")
                    .on_press(|s: &mut Esploro| s.retry_mcp()),
            ),
    );

    main = main.child(text("Granted connections").font(type_::TITLE).color(t.text));
    if s.connections.is_empty() {
        main = main.child(
            text("Save a connection first. Grants appear here once a profile exists.")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    for profile in &s.connections {
        let granted = policy.permitted_connection_ids.contains(&profile.id);
        let id = profile.id.clone();
        main = main.child(
            row()
                .key(format!("mcp-grant-{}", profile.id))
                .gap(8.0)
                .center_y()
                .child(
                    el().key(format!("mcp-grant-toggle-{}", profile.id))
                        .role("checkbox")
                        .label(profile.display_name.clone())
                        .checked(granted)
                        .focusable(true)
                        .press_on_return()
                        .cursor(Cursor::Pointer)
                        .size(18.0, 18.0)
                        .center()
                        .radius(4.0)
                        .fill(if granted { ui.accent } else { t.control_off })
                        .on_press(move |s: &mut Esploro| {
                            let mut grants = s.mcp_policy.permitted_connection_ids.clone();
                            if grants.contains(&id) {
                                grants.retain(|v| v != &id);
                            } else {
                                grants.push(id.clone());
                            }
                            s.set_mcp_grants(grants);
                        })
                        .child(
                            text(if granted { "✓" } else { "" })
                                .font(type_::LABEL)
                                .color(Color::WHITE),
                        ),
                )
                .child(
                    text(profile.display_name.clone())
                        .font(type_::BODY)
                        .color(t.text),
                ),
        );
    }

    main = main.child(
        row()
            .gap(8.0)
            .child(
                ghost_button(ui, "mcp-copy-http", "Copy HTTP configuration").on_press(
                    |s: &mut Esploro, tx: &mut Tx| {
                        let token = s.mcp_token.clone().unwrap_or_default();
                        let config = format!(
                            "{{\"mcpServers\":{{\"esploro\":{{\"type\":\"http\",\"url\":\"{}\",\"headers\":{{\"Authorization\":\"Bearer {}\"}}}}}}}}",
                            esploro_core::mcp::lifecycle::endpoint(),
                            token,
                        );
                        tx.copy(config);
                        s.toast("HTTP configuration copied", false);
                    },
                ),
            )
            .child(
                ghost_button(ui, "mcp-copy-local", "Copy local configuration").on_press(
                    |s: &mut Esploro, tx: &mut Tx| match esploro_core::mcp::lifecycle::executable_path() {
                        Ok(path) => {
                            let config = format!(
                                "{{\"mcpServers\":{{\"esploro\":{{\"command\":\"{}\",\"args\":[\"mcp\",\"--stdio\"]}}}}}}",
                                path.replace('\\', "\\\\")
                            );
                            tx.copy(config);
                            s.toast("Local configuration copied", false);
                        }
                        Err(e) => s.toast(e, true),
                    },
                ),
            )
            .child(
                ghost_button(ui, "mcp-replace-token", "Replace token").on_press(|s: &mut Esploro| {
                    s.ask(Confirm {
                        title: "Replace MCP token?".into(),
                        detail: "The old token stops working on new and existing HTTP connections."
                            .into(),
                        action: ConfirmAction::ReplaceMcpToken,
                    });
                }),
            ),
    );

    main = main.child(
        text(format!(
            "HTTP endpoint: {} · Token: {}",
            esploro_core::mcp::lifecycle::endpoint(),
            if s.mcp_token.is_some() {
                "stored in Keychain"
            } else {
                "not created yet"
            }
        ))
        .font(type_::LABEL)
        .color(t.text_secondary)
        .wrap(),
    );

    if let Ok(exe) = esploro_core::mcp::lifecycle::executable_path() {
        main = main.child(
            text(format!("Executable: {exe}"))
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    main
}

fn mcp_activity(s: &Esploro, ui: &Ui, mut main: El) -> El {
    let t = &ui.t;
    main = main.child(heading(ui, "MCP Activity"));
    main = main.child(
        text("The latest 20 query attempts. Result rows and bearer tokens are not stored.")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .wrap(),
    );
    if s.mcp_history_degraded {
        main = main.child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text("History storage is degraded; keeping attempts in memory.")
                        .font(type_::LABEL)
                        .color(rune::oklch(0.58, 0.19, 25.0))
                        .grow(1.0),
                )
                .child(
                    ghost_button(ui, "mcp-history-retry", "Retry storage")
                        .on_press(|s: &mut Esploro| s.retry_mcp_history()),
                ),
        );
    }
    main = main.child(
        row()
            .gap(8.0)
            .child(
                primary_button(ui, "mcp-history-clear", "Clear History")
                    .on_press(|s: &mut Esploro| s.clear_mcp_activity()),
            )
            .child(
                ghost_button(ui, "mcp-history-refresh", "Refresh")
                    .on_press(|s: &mut Esploro| s.refresh_mcp_activity()),
            ),
    );
    if s.mcp_activity.is_empty() {
        main = main.child(
            text("No MCP query attempts recorded.")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
        return main;
    }
    for attempt in &s.mcp_activity {
        let status_color = match attempt.status {
            ActivityStatus::Succeeded => ui.accent,
            ActivityStatus::Failed | ActivityStatus::Interrupted => rune::oklch(0.58, 0.19, 25.0),
            ActivityStatus::Running => t.text_secondary,
        };
        let status_label = match attempt.status {
            ActivityStatus::Running => "running",
            ActivityStatus::Succeeded => "succeeded",
            ActivityStatus::Failed => "failed",
            ActivityStatus::Interrupted => "interrupted",
        };
        let duration = attempt
            .duration_ms
            .map(|ms| format!(" · {ms} ms"))
            .unwrap_or_default();
        let rows = attempt
            .returned_row_count
            .map(|n| format!(" · {n} rows"))
            .unwrap_or_default();
        let mut card = col()
            .key(format!("mcp-attempt-{}", attempt.id))
            .w_full()
            .gap(4.0)
            .padding(10.0)
            .radius(8.0)
            .fill(t.card)
            .border(1.0, t.card_border)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(text(status_label).font(type_::LABEL).color(status_color))
                    .child(
                        text(format!(
                            "{}{}{}",
                            attempt
                                .profile_label
                                .clone()
                                .unwrap_or_else(|| attempt.profile_id.clone()),
                            duration,
                            rows
                        ))
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .grow(1.0),
                    )
                    .child(
                        text(attempt.started_at.clone())
                            .font(type_::LABEL)
                            .color(t.text_secondary),
                    ),
            )
            .child(
                text(attempt.sql.clone())
                    .font(type_::MONO_CAPTION)
                    .color(t.text)
                    .wrap(),
            );
        if let Some(error) = &attempt.error {
            card = card.child(
                text(format!("{}: {}", error.kind, error.message))
                    .font(type_::LABEL)
                    .color(rune::oklch(0.58, 0.19, 25.0))
                    .wrap(),
            );
        }
        main = main.child(card);
    }
    main
}

fn license(s: &Esploro, ui: &Ui, mut main: El) -> El {
    let t = &ui.t;
    main = main.child(heading(ui, "License"));
    if let Some(status) = &s.license {
        let tier = match status.tier {
            LicenseTier::Personal => "Personal",
            LicenseTier::Commercial => "Commercial",
            LicenseTier::Unlicensed => "Unlicensed",
        };
        main = main.child(
            row().gap(8.0).center_y().child(
                text(format!("License status: {tier}"))
                    .font(type_::TITLE)
                    .color(t.text)
                    .grow(1.0),
            ),
        );
        if status.revalidation_required {
            main = main.child(
                text("Reconnect online to refresh your commercial license.")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        if status.show_usage_dialog {
            main = main.child(
                row()
                    .gap(8.0)
                    .child(
                        primary_button(ui, "license-personal", "Personal use")
                            .on_press(|s: &mut Esploro| s.answer_usage_dialog("personal")),
                    )
                    .child(
                        ghost_button(ui, "license-commercial", "Commercial use")
                            .on_press(|s: &mut Esploro| s.answer_usage_dialog("commercial")),
                    ),
            );
        }
        if status.banner_visible {
            main = main.child(
                row()
                    .gap(8.0)
                    .child(
                        text("This install is used commercially without a license.")
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .grow(1.0),
                    )
                    .child(
                        ghost_button(ui, "license-dismiss", "Dismiss")
                            .on_press(|s: &mut Esploro| s.dismiss_license_banner()),
                    ),
            );
        }
    } else {
        main = main.child(
            text("Loading license status…")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }

    let key_input = text_input(&s.license_key, type_::BODY)
        .key("license-key")
        .label("License key")
        .placeholder("Enter license key", t.text_secondary)
        .color(t.text)
        .h(30.0)
        .px(8.0)
        .radius(6.0)
        .fill(t.bg)
        .border(1.0, t.card_border)
        .focus_border(ui.accent)
        .w(320.0)
        .on_edit(|s: &mut Esploro| &mut s.license_key);

    main = main.child(
        row()
            .gap(8.0)
            .center_y()
            .child(key_input)
            .child(
                primary_button(ui, "license-activate", "Activate")
                    .on_press(|s: &mut Esploro| s.activate_license()),
            )
            .child(
                ghost_button(ui, "license-deactivate", "Deactivate")
                    .on_press(|s: &mut Esploro| s.deactivate_license()),
            )
            .child(
                ghost_button(ui, "license-portal", "Customer portal").on_press(
                    |_s: &mut Esploro| {
                        let _ = esploro_core::license::open_customer_portal();
                    },
                ),
            ),
    );
    main
}

fn about(s: &Esploro, ui: &Ui, mut main: El) -> El {
    let t = &ui.t;
    main = main
        .child(heading(ui, "About Esploro"))
        .child(
            text(format!("Version {}", env!("CARGO_PKG_VERSION")))
                .font(type_::BODY)
                .color(t.text),
        )
        .child(
            text(format!("App data: {}", s.dir.display()))
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    ghost_button(ui, "about-repo", "GitHub").on_press(|_s: &mut Esploro| {
                        let _ = esploro_core::license::open_url(
                            "https://github.com/matija/esploro".into(),
                        );
                    }),
                )
                .child(
                    ghost_button(ui, "about-pricing", "Pricing").on_press(|_s: &mut Esploro| {
                        let _ =
                            esploro_core::license::open_url("https://esploro.app/pricing".into());
                    }),
                )
                .child(
                    ghost_button(ui, "about-site", "Website").on_press(|_s: &mut Esploro| {
                        let _ = esploro_core::license::open_url("https://matija.eu".into());
                    }),
                ),
        );
    main
}
