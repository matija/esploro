use crate::icons::{Icon, icon_el};
use crate::theme;
use crate::ui::{Ui, button, ghost_button, primary_button};
use crate::{Confirm, ConfirmAction, Esploro, SettingsSection};
use esploro_core::license::LicenseTier;
use esploro_core::mcp::activity::ActivityStatus;
use esploro_core::mcp::lifecycle::McpStatus;
use rune::{Align, Color, Cursor, Cx, El, TextStyle, Tx, col, el, row, text, text_input};
use rune_kit::ScrollBar;

type NavItem = (SettingsSection, &'static str, Icon);
type NavGroup = (&'static str, &'static [NavItem]);

const NAV_GROUPS: [NavGroup; 3] = [
    (
        "General",
        &[
            (SettingsSection::Appearance, "Appearance", Icon::Sun),
            (SettingsSection::Editor, "Editor", Icon::Terminal),
            (SettingsSection::DataGrid, "Data Grid", Icon::Grid),
        ],
    ),
    (
        "MCP",
        &[
            (SettingsSection::Mcp, "MCP", Icon::Plug),
            (SettingsSection::McpActivity, "MCP Activity", Icon::Layers),
        ],
    ),
    (
        "Application",
        &[
            (SettingsSection::License, "License", Icon::Key),
            (SettingsSection::About, "About", Icon::Database),
        ],
    ),
];

pub fn view(s: &Esploro, ui: &Ui, _cx: &mut Cx<Esploro>) -> El {
    let p = ui.p;
    let mut nav = col()
        .key("settings-nav")
        .w(184.0)
        .h_full()
        .padding(12.0)
        .gap(2.0)
        .fill(p.sidebar)
        .border_sides([0.0, ui.hair, 0.0, 0.0], p.separator)
        .child(
            text("Settings")
                .font(theme::row_title())
                .color(p.text)
                .px(8.0)
                .pt(4.0)
                .pb(10.0),
        );
    for (group_index, (group, items)) in NAV_GROUPS.into_iter().enumerate() {
        if group_index > 0 {
            nav = nav.child(el().h(12.0));
        }
        nav = nav.child(
            text(group)
                .font(theme::label())
                .color(p.text_tertiary)
                .px(8.0)
                .pb(4.0),
        );
        for (section, label, icon) in items.iter().copied() {
            let active = s.settings_section == section;
            nav = nav.child(
                row()
                    .key(format!("settings-nav-{label}"))
                    .role("button")
                    .label(label)
                    .focusable(true)
                    .focus_selected(active)
                    .focus_on_press()
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(7.0)
                    .fill(if active {
                        p.selected
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(p.hover)
                    .on_press(move |s: &mut Esploro| s.settings_section = section)
                    .child(icon_el(
                        icon,
                        16.0,
                        if active { p.text } else { p.text_secondary },
                    ))
                    .child(
                        text(label)
                            .font(if active {
                                theme::body_medium()
                            } else {
                                theme::body()
                            })
                            .color(if active { p.text } else { p.text_secondary }),
                    ),
            );
        }
    }

    let content = match s.settings_section {
        SettingsSection::Appearance => appearance(s, ui),
        SettingsSection::Editor => editor(s, ui),
        SettingsSection::DataGrid => data_grid(s, ui),
        SettingsSection::Mcp => mcp(s, ui),
        SettingsSection::McpActivity => mcp_activity(s, ui),
        SettingsSection::License => license(s, ui),
        SettingsSection::About => about(s, ui),
    };
    let main = col()
        .key("settings-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .padding(24.0)
        .fill(p.bg)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .child(content)
        .scroll_bar(&ui.kit);

    col()
        .key("settings-view")
        .w_full()
        .h_full()
        .fill(p.sidebar)
        .child(
            row()
                .key("settings-split")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(p.sidebar)
                .child(nav)
                .child(main),
        )
}

fn content_col() -> El {
    col()
        .key("settings-content")
        .w_full()
        .max_w(660.0)
        .gap(16.0)
}

fn header(ui: &Ui, title: &str, detail: &str) -> El {
    let p = ui.p;
    col()
        .w_full()
        .gap(4.0)
        .child(text(title).font(theme::page_title()).color(p.text))
        .child(
            text(detail)
                .font(theme::body_small())
                .color(p.text_secondary)
                .wrap(),
        )
}

fn section_label(ui: &Ui, label: &str) -> El {
    text(label)
        .font(theme::row_title())
        .color(ui.p.text_secondary)
        .px(2.0)
}

fn card(ui: &Ui, rows: Vec<El>) -> El {
    let p = ui.p;
    let mut body = col().w_full();
    for (index, item) in rows.into_iter().enumerate() {
        if index > 0 {
            body = body.child(
                row()
                    .w_full()
                    .px(16.0)
                    .child(el().w_full().h(ui.hair).fill(p.separator)),
            );
        }
        body = body.child(item);
    }
    col()
        .w_full()
        .radius(10.0)
        .fill(p.bg)
        .border(1.0, p.separator)
        .clip_soft(10.0)
        .child(body)
}

fn setting_row(ui: &Ui, title: &str, detail: &str, control: El) -> El {
    let p = ui.p;
    let mut labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(text(title).font(theme::body_medium()).color(p.text).wrap());
    if !detail.is_empty() {
        labels = labels.child(
            text(detail)
                .font(theme::body_small())
                .color(p.text_secondary)
                .wrap(),
        );
    }
    row()
        .w_full()
        .min_h(46.0)
        .px(16.0)
        .py(12.0)
        .gap(12.0)
        .center_y()
        .child(labels)
        .child(control)
}

fn info_row(ui: &Ui, label: &str, value: &str, mono: bool) -> El {
    let p = ui.p;
    let value_style = if mono {
        theme::mono(11.0)
    } else {
        theme::body_small()
    };
    row()
        .w_full()
        .min_h(38.0)
        .px(16.0)
        .py(8.0)
        .gap(12.0)
        .items_center()
        .child(
            text(label)
                .font(theme::body_small())
                .color(p.text_secondary)
                .w(120.0),
        )
        .child(
            text(value)
                .font(value_style)
                .color(p.text)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

fn switch(ui: &Ui, key: impl Into<String>, label: &str, on: bool) -> El {
    let p = ui.p;
    let knob = row().w_full().h_full().px(1.0).center_y();
    let knob = if on { knob.justify_end() } else { knob };
    el().key(key.into())
        .role("switch")
        .label(label.to_string())
        .checked(on)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .w(36.0)
        .h(20.0)
        .radius(10.0)
        .fill(if on { p.accent } else { p.selected })
        .border(1.0, if on { p.accent } else { p.separator })
        .hover_fill(if on { p.accent_hover } else { p.hover })
        .press_scale(0.97)
        .child(
            knob.child(el().size(16.0, 16.0).radius(8.0).fill(Color::WHITE).shadow(
                1.0,
                2.0,
                Color::BLACK.alpha(0.18),
            )),
        )
}

fn stepper(
    ui: &Ui,
    value: &str,
    dec_key: &str,
    inc_key: &str,
    dec: fn(&mut Esploro),
    inc: fn(&mut Esploro),
) -> El {
    let p = ui.p;
    let step = |key: &str, label: &str, glyph: &'static str, action: fn(&mut Esploro)| {
        el().key(key.to_string())
            .role("button")
            .label(label.to_string())
            .help(label.to_string())
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .size(28.0, 26.0)
            .center()
            .hover_fill(p.hover)
            .press_fill(p.selected)
            .on_press(move |s: &mut Esploro| action(s))
            .child(
                text(glyph)
                    .font(theme::body_medium())
                    .color(p.text_secondary),
            )
    };
    row()
        .gap(0.0)
        .radius(7.0)
        .fill(p.control)
        .border(1.0, p.separator)
        .clip_soft(7.0)
        .child(step(dec_key, "Decrease", "−", dec))
        .child(el().w(ui.hair).h(22.0).fill(p.separator))
        .child(
            row()
                .w(42.0)
                .h(26.0)
                .center()
                .child(text(value).font(theme::mono_medium(12.0)).color(p.text)),
        )
        .child(el().w(ui.hair).h(22.0).fill(p.separator))
        .child(step(inc_key, "Increase", "+", inc))
}

fn checkbox(ui: &Ui, key: impl Into<String>, label: &str, checked: bool) -> El {
    let p = ui.p;
    el().key(key.into())
        .role("checkbox")
        .label(label.to_string())
        .checked(checked)
        .focusable(true)
        .press_on_return()
        .cursor(Cursor::Pointer)
        .size(16.0, 16.0)
        .center()
        .radius(4.0)
        .fill(if checked { p.accent } else { p.bg })
        .border(1.5, if checked { p.accent } else { p.border_strong })
        .hover_fill(if checked { p.accent_hover } else { p.hover })
        .press_scale(0.94)
        .child(if checked {
            icon_el(Icon::Check, 10.0, p.inverse)
        } else {
            el()
        })
}

fn appearance(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let theme_value = s.prefs.ui.theme.clone();
    let mut segments = row()
        .gap(2.0)
        .padding(2.0)
        .radius(8.0)
        .fill(p.control)
        .border(1.0, p.separator);
    for (label, value) in [
        ("Light", "tairiki-light"),
        ("Dark", "tairiki-dark"),
        ("System", "system"),
    ] {
        let active = theme_value == value;
        segments = segments.child(
            el().key(format!("theme-{value}"))
                .role("radio")
                .label(label)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .h(26.0)
                .px(12.0)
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
                .on_press(move |s: &mut Esploro| {
                    s.update_settings(|p| p.ui.theme = value.to_string());
                    s.dark = value == "tairiki-dark";
                })
                .child(
                    text(label)
                        .font(TextStyle::new(13.0, if active { 500.0 } else { 400.0 }))
                        .color(if active { p.text } else { p.text_secondary }),
                ),
        );
    }
    content_col()
        .child(header(
            ui,
            "Appearance",
            "Choose how Esploro looks. System follows your Mac appearance.",
        ))
        .child(card(
            ui,
            vec![setting_row(
                ui,
                "Theme",
                "Light, dark, or system appearance",
                segments,
            )],
        ))
}

fn editor(s: &Esploro, ui: &Ui) -> El {
    let tab_size = s.prefs.editor.tab_size;
    let wrap = s.prefs.editor.word_wrap;
    content_col()
        .child(header(
            ui,
            "Editor",
            "Control how SQL queries are edited and displayed.",
        ))
        .child(card(
            ui,
            vec![
                setting_row(
                    ui,
                    "Tab size",
                    "Spaces inserted for each indentation level",
                    stepper(
                        ui,
                        &tab_size.to_string(),
                        "editor-tab-dec",
                        "editor-tab-inc",
                        |s: &mut Esploro| {
                            s.update_settings(|p| {
                                p.editor.tab_size = p.editor.tab_size.saturating_sub(1).max(1)
                            });
                        },
                        |s: &mut Esploro| {
                            s.update_settings(|p| {
                                p.editor.tab_size = (p.editor.tab_size + 1).min(8)
                            });
                        },
                    ),
                ),
                setting_row(
                    ui,
                    "Word wrap",
                    "Wrap long lines in the SQL editor",
                    switch(ui, "editor-wrap", "Word wrap", wrap).on_press(|s: &mut Esploro| {
                        let next = !s.prefs.editor.word_wrap;
                        s.update_settings(|p| p.editor.word_wrap = next);
                    }),
                ),
            ],
        ))
}

fn data_grid(s: &Esploro, ui: &Ui) -> El {
    let size = s.prefs.grid.page_size;
    let show_count = s.prefs.grid.show_total_count;
    content_col()
        .child(header(
            ui,
            "Data Grid",
            "Defaults for table data pages and row counts.",
        ))
        .child(card(
            ui,
            vec![
                setting_row(
                    ui,
                    "Page size",
                    "Rows fetched per table page",
                    stepper(
                        ui,
                        &size.to_string(),
                        "grid-page-dec",
                        "grid-page-inc",
                        |s: &mut Esploro| {
                            s.update_settings(|p| {
                                p.grid.page_size = p.grid.page_size.saturating_sub(50).max(50)
                            });
                        },
                        |s: &mut Esploro| {
                            s.update_settings(|p| {
                                p.grid.page_size = (p.grid.page_size + 50).min(1000)
                            });
                        },
                    ),
                ),
                setting_row(
                    ui,
                    "Show total count",
                    "Show the total row count in the table footer",
                    switch(ui, "grid-total-count", "Show total count", show_count).on_press(
                        |s: &mut Esploro| {
                            let next = !s.prefs.grid.show_total_count;
                            s.update_settings(|p| p.grid.show_total_count = next);
                        },
                    ),
                ),
            ],
        ))
}

fn mcp(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let policy = &s.mcp_policy;
    let (status_text, status_color) = match &s.mcp_status {
        McpStatus::Starting => ("Starting…".to_string(), p.warning),
        McpStatus::Running => ("Listener running".to_string(), p.success),
        McpStatus::Stopped => ("Listener stopped".to_string(), p.text_secondary),
        McpStatus::Error { message } => (format!("Listener error: {message}"), p.danger),
    };
    let listener_status = row()
        .gap(8.0)
        .center_y()
        .child(el().size(7.0, 7.0).radius(3.5).fill(status_color))
        .child(
            text(status_text)
                .font(theme::body_small())
                .color(status_color)
                .wrap(),
        )
        .child(button(ui, "mcp-retry", "Retry listener").on_press(|s: &mut Esploro| s.retry_mcp()));
    let mut sections = vec![
        header(
            ui,
            "MCP",
            "Let local MCP clients inspect granted connections and run read-only SQL.",
        ),
        section_label(ui, "Server"),
        card(
            ui,
            vec![
                setting_row(
                    ui,
                    "Enable MCP",
                    "Allow configured clients to access granted connections",
                    switch(ui, "mcp-enabled", "Enable MCP", policy.enabled).on_press(
                        |s: &mut Esploro| {
                            let next = !s.mcp_policy.enabled;
                            s.set_mcp_enabled(next);
                        },
                    ),
                ),
                setting_row(
                    ui,
                    "Allow local MCP launch",
                    "Let clients start Esploro in stdio mode",
                    switch(
                        ui,
                        "mcp-local-launch",
                        "Allow local MCP launch",
                        policy.local_launch_enabled,
                    )
                    .on_press(|s: &mut Esploro| {
                        let next = !s.mcp_policy.local_launch_enabled;
                        s.set_mcp_local_launch(next);
                    }),
                ),
                setting_row(
                    ui,
                    "Listener",
                    "Loopback HTTP endpoint on port 19482",
                    listener_status,
                ),
            ],
        ),
        section_label(ui, "Granted connections"),
    ];
    if s.connections.is_empty() {
        sections.push(card(
            ui,
            vec![
                row().w_full().px(16.0).py(16.0).child(
                    text("Save a connection first. Grants appear here once a profile exists.")
                        .grow(1.0)
                        .min_w(0.0)
                        .font(theme::body_small())
                        .color(p.text_secondary)
                        .wrap(),
                ),
            ],
        ));
    } else {
        let rows: Vec<El> = s
            .connections
            .iter()
            .map(|profile| {
                let granted = policy.permitted_connection_ids.contains(&profile.id);
                let id = profile.id.clone();
                row()
                    .key(format!("mcp-grant-{}", profile.id))
                    .w_full()
                    .min_h(42.0)
                    .px(16.0)
                    .py(8.0)
                    .gap(10.0)
                    .center_y()
                    .child(
                        checkbox(
                            ui,
                            format!("mcp-grant-toggle-{}", profile.id),
                            &profile.display_name,
                            granted,
                        )
                        .on_press(move |s: &mut Esploro| {
                            let mut grants = s.mcp_policy.permitted_connection_ids.clone();
                            if grants.contains(&id) {
                                grants.retain(|v| v != &id);
                            } else {
                                grants.push(id.clone());
                            }
                            s.set_mcp_grants(grants);
                        }),
                    )
                    .child(
                        text(profile.display_name.clone())
                            .font(theme::body())
                            .color(p.text)
                            .grow(1.0)
                            .truncate(),
                    )
            })
            .collect();
        sections.push(card(ui, rows));
    }
    let actions = row()
        .w_full().flex_wrap()
        .px(16.0)
        .py(10.0)
        .gap(8.0)
        .center_y()
        .child(
            button(ui, "mcp-copy-http", "Copy HTTP configuration").on_press(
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
            button(ui, "mcp-copy-local", "Copy local configuration").on_press(
                |s: &mut Esploro, tx: &mut Tx| {
                    match esploro_core::mcp::lifecycle::executable_path() {
                        Ok(path) => {
                            let config = format!(
                                "{{\"mcpServers\":{{\"esploro\":{{\"command\":\"{}\",\"args\":[\"mcp\",\"--stdio\"]}}}}}}",
                                path.replace('\\', "\\\\")
                            );
                            tx.copy(config);
                            s.toast("Local configuration copied", false);
                        }
                        Err(e) => s.toast(e, true),
                    }
                },
            ),
        )
        .child(
            button(ui, "mcp-replace-token", "Replace token").on_press(|s: &mut Esploro| {
                s.ask(Confirm {
                    title: "Replace MCP token?".into(),
                    detail: "The old token stops working on new and existing HTTP connections."
                        .into(),
                    action: ConfirmAction::ReplaceMcpToken,
                });
            }),
        );
    sections.push(section_label(ui, "Configuration"));
    sections.push(card(ui, vec![actions]));
    let mut details = vec![
        info_row(
            ui,
            "HTTP endpoint",
            &esploro_core::mcp::lifecycle::endpoint(),
            true,
        ),
        info_row(
            ui,
            "Token",
            if s.mcp_token.is_some() {
                "Stored in Keychain"
            } else {
                "Not created yet"
            },
            false,
        ),
    ];
    if let Ok(exe) = esploro_core::mcp::lifecycle::executable_path() {
        details.push(info_row(ui, "Executable", &exe.to_string(), true));
    }
    sections.push(section_label(ui, "Details"));
    sections.push(card(ui, details));
    content_col().children(sections)
}

fn mcp_activity(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let mut content = content_col().child(header(
        ui,
        "MCP Activity",
        "The latest 20 query attempts. Result rows and bearer tokens are not stored.",
    ));
    if s.mcp_history_degraded {
        content = content.child(card(
            ui,
            vec![setting_row(
                ui,
                "Storage degraded",
                "Keeping the latest query attempts in memory.",
                button(ui, "mcp-history-retry", "Retry storage")
                    .on_press(|s: &mut Esploro| s.retry_mcp_history()),
            )],
        ));
    }
    content = content.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                button(ui, "mcp-history-refresh", "Refresh")
                    .on_press(|s: &mut Esploro| s.refresh_mcp_activity()),
            )
            .child(
                button(ui, "mcp-history-clear", "Clear History")
                    .on_press(|s: &mut Esploro| s.clear_mcp_activity()),
            ),
    );
    if s.mcp_activity.is_empty() {
        return content.child(card(
            ui,
            vec![
                row().w_full().py(28.0).center().child(
                    text("No MCP query attempts recorded.")
                        .font(theme::body())
                        .color(p.text_secondary),
                ),
            ],
        ));
    }
    for attempt in &s.mcp_activity {
        let status_color = match attempt.status {
            ActivityStatus::Succeeded => p.success,
            ActivityStatus::Failed | ActivityStatus::Interrupted => p.danger,
            ActivityStatus::Running => p.text_secondary,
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
        let mut item = col()
            .key(format!("mcp-attempt-{}", attempt.id))
            .w_full()
            .gap(6.0)
            .padding(12.0)
            .radius(10.0)
            .fill(p.bg)
            .border(1.0, p.separator)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(status_label)
                            .font(theme::label())
                            .color(status_color)
                            .px(6.0)
                            .py(4.0)
                            .radius(4.0)
                            .fill(status_color.alpha(0.10)),
                    )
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
                        .font(theme::body_small())
                        .color(p.text_secondary)
                        .grow(1.0)
                        .truncate(),
                    )
                    .child(
                        text(attempt.started_at.clone())
                            .font(theme::body_small())
                            .color(p.text_tertiary),
                    ),
            )
            .child(
                text(attempt.sql.clone())
                    .font(theme::mono(12.0))
                    .color(p.text)
                    .wrap(),
            );
        if let Some(error) = &attempt.error {
            item = item.child(
                text(format!("{}: {}", error.kind, error.message))
                    .font(theme::body_small())
                    .color(p.danger)
                    .wrap(),
            );
        }
        content = content.child(item);
    }
    content
}

fn license(s: &Esploro, ui: &Ui) -> El {
    let p = ui.p;
    let mut content = content_col().child(header(
        ui,
        "License",
        "Manage your commercial license for distributed builds.",
    ));
    if let Some(status) = &s.license {
        let (tier, tier_color) = match status.tier {
            LicenseTier::Personal => ("Personal", p.text),
            LicenseTier::Commercial => ("Commercial", p.success),
            LicenseTier::Unlicensed => ("Unlicensed", p.text_secondary),
        };
        let mut rows = vec![setting_row(
            ui,
            "License status",
            "Current license tier for this Mac",
            text(tier).font(theme::body_medium()).color(tier_color),
        )];
        if status.revalidation_required {
            rows.push(
                row().w_full().px(16.0).py(10.0).child(
                    text("Reconnect online to refresh your commercial license.")
                        .font(theme::body_small())
                        .color(p.warning)
                        .wrap(),
                ),
            );
        }
        if status.show_usage_dialog {
            rows.push(setting_row(
                ui,
                "How do you use Esploro?",
                "Choose the option that applies to this Mac",
                row()
                    .gap(8.0)
                    .child(
                        button(ui, "license-personal", "Personal use")
                            .on_press(|s: &mut Esploro| s.answer_usage_dialog("personal")),
                    )
                    .child(
                        button(ui, "license-commercial", "Commercial use")
                            .on_press(|s: &mut Esploro| s.answer_usage_dialog("commercial")),
                    ),
            ));
        }
        if status.banner_visible {
            rows.push(setting_row(
                ui,
                "Commercial use detected",
                "This install is used commercially without a license",
                button(ui, "license-dismiss", "Dismiss")
                    .on_press(|s: &mut Esploro| s.dismiss_license_banner()),
            ));
        }
        content = content.child(card(ui, rows));
    } else {
        content = content.child(card(
            ui,
            vec![
                row().w_full().px(16.0).py(16.0).child(
                    text("Loading license status…")
                        .font(theme::body_small())
                        .color(p.text_secondary),
                ),
            ],
        ));
    }
    let key_input = text_input(&s.license_key, theme::body())
        .key("license-key")
        .label("License key")
        .placeholder("Enter license key", p.text_tertiary)
        .single_line()
        .align_y(Align::Center)
        .color(p.text)
        .h(28.0)
        .px(9.0)
        .radius(8.0)
        .fill(p.control)
        .border(1.0, Color::TRANSPARENT)
        .focus_border(p.accent.alpha(0.5))
        .grow(1.0)
        .min_w(0.0)
        .on_edit(|s: &mut Esploro| &mut s.license_key);
    content = content.child(section_label(ui, "Activate"));
    content = content.child(card(
        ui,
        vec![
            row()
                .w_full()
                .px(16.0)
                .py(10.0)
                .gap(8.0)
                .center_y()
                .child(key_input)
                .child(
                    primary_button(ui, "license-activate", "Activate")
                        .on_press(|s: &mut Esploro| s.activate_license()),
                ),
            row()
                .w_full()
                .px(16.0)
                .py(10.0)
                .gap(8.0)
                .center_y()
                .child(
                    button(ui, "license-deactivate", "Deactivate")
                        .on_press(|s: &mut Esploro| s.deactivate_license()),
                )
                .child(
                    ghost_button(ui, "license-portal", "Customer portal").on_press(
                        |_s: &mut Esploro| {
                            let _ = esploro_core::license::open_customer_portal();
                        },
                    ),
                ),
        ],
    ));
    content
}

fn about(s: &Esploro, ui: &Ui) -> El {
    content_col()
        .child(header(
            ui,
            "About Esploro",
            "A fast native SQL client for PostgreSQL, MySQL, and MariaDB.",
        ))
        .child(card(
            ui,
            vec![
                info_row(ui, "Version", env!("CARGO_PKG_VERSION"), false),
                info_row(ui, "App data", &s.dir.display().to_string(), false),
                setting_row(
                    ui,
                    "Updates",
                    "Check GitHub for a newer release",
                    button(
                        ui,
                        "about-check-updates",
                        if s.updates.installing {
                            "Updating…"
                        } else if s.updates.available.is_some() {
                            "Install Update"
                        } else {
                            "Check for Updates"
                        },
                    )
                    .on_press(|s: &mut Esploro| {
                        if s.updates.available.is_some() {
                            s.updates.install();
                        } else {
                            s.updates.check();
                        }
                    }),
                ),
            ],
        ))
        .child(card(
            ui,
            vec![
                row()
                    .w_full()
                    .px(16.0)
                    .py(10.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        button(ui, "about-repo", "GitHub").on_press(|_s: &mut Esploro| {
                            let _ = esploro_core::license::open_url(
                                "https://github.com/matija/esploro".into(),
                            );
                        }),
                    )
                    .child(
                        button(ui, "about-pricing", "Pricing").on_press(|_s: &mut Esploro| {
                            let _ = esploro_core::license::open_url(
                                "https://esploro.app/pricing".into(),
                            );
                        }),
                    )
                    .child(
                        button(ui, "about-site", "Website").on_press(|_s: &mut Esploro| {
                            let _ = esploro_core::license::open_url("https://matija.eu".into());
                        }),
                    ),
            ],
        ))
}
