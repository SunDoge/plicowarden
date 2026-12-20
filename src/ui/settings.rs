use super::*;
use crate::{
    icons,
    logging::{Action, Status},
    model::{HostCommand, Warden},
};
use plico_tree::prelude::*;
use plicowarden_sdk::{
    Request,
    ssh_agent::{self, AccessRecord, Outcome},
};

/// One SSH history record: who asked and which key on the left, a quiet
/// outlined outcome badge on the right, and the relative time below it.
#[component]
fn ssh_history_row(ui: &mut Ui, record: &AccessRecord, now: i64) {
    let (icon_name, label, color) = match record.outcome {
        Outcome::Allowed => ("check", "Allowed", MUTED),
        Outcome::Denied => ("close", "Denied", Color::Danger),
        Outcome::TimedOut => ("clock", "Timed out", MUTED),
        Outcome::Locked => ("lock", "Vault locked", MUTED),
        Outcome::Failed => ("close", "Failed", Color::Danger),
    };
    let peer = match record.process_id {
        Some(pid) => format!("PID {pid}"),
        None => "Local process".into(),
    };
    row()
        .width_full()
        .padding_y(10.)
        .gap(16.)
        .align(Align::Start)
        .show(ui, |ui| {
            column()
                .width(0.)
                .grow(1.)
                .min_width(0.)
                .gap(2.)
                .show(ui, |ui| {
                    text(&record.name)
                        .font_size(13.)
                        .weight(600)
                        .ellipsis(true)
                        .show(ui);
                    text(format!("{} · {}", peer, record.fingerprint))
                        .font_size(11.)
                        .color(MUTED)
                        .ellipsis(true)
                        .show(ui);
                });
            column()
                .shrink(0.)
                .align(Align::End)
                .gap(5.)
                .show(ui, |ui| {
                    row()
                        .padding_x(7.)
                        .padding_y(3.)
                        .radius(RADIUS)
                        .corner_smoothing(1.)
                        .border(1., Color::Border)
                        .gap(4.)
                        .align(Align::Center)
                        .show(ui, |ui| {
                            glyph(ui, icon_name, 9., color);
                            text(ui.msg(label))
                                .font_size(10.)
                                .weight(600)
                                .color(color)
                                .show(ui);
                        });
                    text(relative_time(now, record.at))
                        .font_size(10.)
                        .color(MUTED)
                        .show(ui);
                });
        });
}

#[component]
fn settings_nav(ui: &mut Ui, icon_name: &str, label: &str, selected: bool) -> bool {
    quiet_nav(ui.msg(label), selected)
        .height(30.)
        .padding_x(10.)
        .padding_y(4.)
        .gap(8.)
        .radius(RADIUS)
        .justify(Justify::Start)
        .border(0., EDGE)
        .animate_style(plico::Animation::tween(
            std::time::Duration::from_millis(140),
            Easing::EaseOut,
        ))
        .show_children(ui, |ui| {
            glyph(
                ui,
                icon_name,
                15.,
                if selected { Color::Accent } else { MUTED },
            );
            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                text(ui.msg(label))
                    .weight(if selected { 600 } else { 400 })
                    .color(if selected { Color::Accent } else { INK })
                    .ellipsis(true)
                    .show(ui);
            });
        })
        .response
        .clicked()
}

impl Warden {
    /// Settings opens over the vault as a compact sheet with its own section
    /// sidebar, like Triwarden's System Settings layout, instead of replacing
    /// the detail column.
    #[component]
    pub(super) fn show_settings_modal(&mut self, ui: &mut Ui) -> bool {
        let [viewport_width, viewport_height] = ui.viewport_size();
        let width = (viewport_width - 48.).clamp(560., 840.);
        // The sheet belongs to the window, not to the selected tab. Keep its
        // frame stable and let the right pane scroll so switching sections
        // never moves the dialog or the controls under the pointer.
        let height = (viewport_height - 160.).clamp(420., 520.);
        // Settings is a full sheet of controls; an enter animation over that
        // much content reads as a stutter. It opens and closes in one step,
        // like a system settings window.
        let response = modal(ui.msg("Settings"), self.settings_open)
            .width(width)
            .motion(plico::Motion::None)
            .show(ui, |ui| {
                column().width_full().height(height).gap(0.).show(ui, |ui| {
                    row()
                        .width_full()
                        .height(44.)
                        .shrink(0.)
                        .padding_x(8.)
                        .align(Align::Center)
                        .gap(12.)
                        .show(ui, |ui| {
                            text(ui.msg("Settings"))
                                .font_size(15.)
                                .weight(650)
                                .color(INK)
                                .show(ui);
                            spacer().show(ui);
                            if button(ui.msg("Close settings"))
                                .icon(icons::get("close"))
                                .ghost()
                                .show(ui)
                                .clicked()
                            {
                                self.settings_open = false;
                            }
                        });
                    hairline_divider(ui);
                    row()
                        .width_full()
                        .height(0.)
                        .grow(1.)
                        .gap(0.)
                        .show(ui, |ui| {
                            column()
                                .width(178.)
                                .shrink(0.)
                                .height_full()
                                .padding_x(8.)
                                .padding_y(12.)
                                .gap(2.)
                                .background(Color::Surface)
                                .show(ui, |ui| {
                                    for (icon_name, label, tab) in [
                                        ("sliders", "Appearance", "appearance"),
                                        ("shield", "Security", "security"),
                                        ("terminal", "SSH agent", "ssh"),
                                        ("person", "Account", "account"),
                                        ("grid", "Statistics", "stats"),
                                        ("globe", "About", "about"),
                                    ] {
                                        ui.keyed(tab, |ui| {
                                            if settings_nav(
                                                ui,
                                                icon_name,
                                                label,
                                                self.settings_tab == tab,
                                            ) {
                                                self.settings_tab = tab.into();
                                                ui.request_rebuild();
                                            }
                                        });
                                    }
                                });
                            column()
                                .width(1.)
                                .height_full()
                                .shrink(0.)
                                .background(EDGE)
                                .show(ui, |_| {});
                            scroll()
                                .width(0.)
                                .grow(1.)
                                .min_width(0.)
                                .height_full()
                                .padding(20.)
                                .gap(14.)
                                .show(ui, |ui| {
                                    let title = match self.settings_tab.as_str() {
                                        "security" => "Security",
                                        "ssh" => "SSH agent",
                                        "account" => "Account",
                                        "stats" => "Statistics",
                                        "about" => "About",
                                        _ => "Appearance",
                                    };
                                    text(ui.msg(title)).font_size(18.).weight(700).show(ui);
                                    match self.settings_tab.as_str() {
                                        "account" => self.show_account_settings(ui),
                                        "security" => self.show_security_settings(ui),
                                        "ssh" => {
                                            text(ui.msg(
                                                "Sign with vault SSH keys from OpenSSH and Git.",
                                            ))
                                            .font_size(13.)
                                            .color(MUTED)
                                            .show(ui);
                                            self.show_ssh_settings(ui);
                                        }
                                        "stats" => self.show_stats_settings(ui),
                                        "about" => self.show_about_settings(ui),
                                        _ => self.show_appearance_settings(ui),
                                    }
                                });
                        });
                });
            });
        response.dismissed()
    }

    #[component]
    fn show_account_settings(&mut self, ui: &mut Ui) {
        let email = if self.account_email.is_empty() {
            "hello@example.com".to_owned()
        } else {
            self.account_email.clone()
        };
        let initial = account_initial(&email);
        inset_card().padding(16.).gap(14.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(12.)
                .show(ui, |ui| {
                    column()
                        .size(40., 40.)
                        .radius(20.)
                        .shrink(0.)
                        .background(Color::Selection)
                        .center()
                        .show(ui, |ui| {
                            text(format!("{initial}"))
                                .font_size(16.)
                                .weight(700)
                                .color(Color::Accent)
                                .show(ui);
                        });
                    column()
                        .width(0.)
                        .grow(1.)
                        .min_width(0.)
                        .gap(2.)
                        .show(ui, |ui| {
                            text(&email)
                                .font_size(14.)
                                .weight(650)
                                .ellipsis(true)
                                .show(ui);
                            text(if self.authenticated {
                                ui.msg("Encrypted vault")
                            } else {
                                ui.msg("Demo vault")
                            })
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                        });
                    if tool(ui, "copy", "Copy email", self.busy) {
                        self.copy_text(zeroize::Zeroizing::new(email.clone()));
                    }
                });
            divider().show(ui);
            row().width_full().gap(10.).wrap(true).show(ui, |ui| {
                if button(ui.msg("Sync now"))
                    .icon(icons::get("sync"))
                    .ghost()
                    .disabled(!self.authenticated || self.busy)
                    .show(ui)
                    .clicked()
                {
                    self.request(Request::Sync);
                }
                if button(ui.msg("Manage accounts"))
                    .icon(icons::get("person"))
                    .ghost()
                    .disabled(self.busy)
                    .show(ui)
                    .clicked()
                {
                    self.accounts_modal_open = true;
                }
            });
        });
        inset_card().padding(16.).gap(10.).show(ui, |ui| {
            text(ui.msg("Connection"))
                .font_size(13.)
                .weight(650)
                .show(ui);
            let server = if self.region == "self-hosted" {
                self.server.clone()
            } else if self.region == "eu" {
                "https://bitwarden.eu".to_owned()
            } else {
                "https://bitwarden.com".to_owned()
            };
            let synced = self
                .last_sync_at
                .map(|at| format!("Synced {}", relative_time(unix_seconds(), at)))
                .unwrap_or_else(|| "Not yet".to_owned());
            for (label, value) in [
                ("Server", server.as_str()),
                (
                    "Region",
                    match self.region.as_str() {
                        "eu" => "Bitwarden EU",
                        "self-hosted" => "Self-hosted",
                        _ => "Bitwarden US",
                    },
                ),
                (
                    "Status",
                    if self.authenticated {
                        "Unlocked"
                    } else {
                        "Demo vault"
                    },
                ),
                ("Last sync", synced.as_str()),
            ] {
                ui.keyed(label, |ui| {
                    row()
                        .width_full()
                        .padding_y(4.)
                        .align(Align::Center)
                        .gap(10.)
                        .show(ui, |ui| {
                            text(ui.msg(label)).font_size(13.).color(MUTED).show(ui);
                            spacer().show(ui);
                            text(value).font_size(13.).ellipsis(true).show(ui);
                            if label == "Server" && tool(ui, "copy", "Copy server URL", self.busy) {
                                self.copy_text(zeroize::Zeroizing::new(value.to_owned()));
                            }
                        });
                });
            }
            text(ui.msg("Change the server from the lock screen."))
                .font_size(12.)
                .color(MUTED)
                .show(ui);
        });
        inset_card().padding(16.).gap(10.).show(ui, |ui| {
            text(ui.msg("Session")).font_size(13.).weight(650).show(ui);
            text(format!(
                "Auto-lock after {} minutes while the app is idle.",
                self.active_security.auto_lock_minutes
            ))
            .font_size(12.)
            .color(MUTED)
            .show(ui);
            row().width_full().gap(10.).wrap(true).show(ui, |ui| {
                if button(ui.msg("Lock vault"))
                    .icon(icons::get("lock"))
                    .ghost()
                    .disabled(!self.authenticated || self.busy)
                    .show(ui)
                    .clicked()
                {
                    self.lock();
                }
            });
        });
    }

    #[component]
    fn show_appearance_settings(&mut self, ui: &mut Ui) {
        use crate::appearance::ThemeMode;
        inset_card().padding(16.).gap(12.).show(ui, |ui| {
            row().width_full().wrap(true).align(Align::Center).gap(6.).show(ui, |ui| {
                text(ui.msg("Theme")).weight(600).show(ui);
                spacer().show(ui);
                for (mode, label) in [(ThemeMode::System, "System"), (ThemeMode::Light, "Light"), (ThemeMode::Dark, "Dark")] {
                    ui.keyed(label, |ui| {
                        let active = self.appearance.theme == mode;
                        let option = button(ui.msg(label)).height(28.).radius(RADIUS);
                        let option = if active { option.background(Color::Selection).text_color(Color::Accent).border(1., Color::Accent) } else { option.ghost() };
                        if option.show(ui).clicked() && !active {
                            self.appearance.theme = mode;
                            ui.request_rebuild();
                        }
                    });
                }
            });
            hairline_divider(ui);
            checkbox(ui.msg("Show website icons"), &mut self.appearance.site_icons).show(ui);
            text(ui.msg("Fetches site icons from your server’s icon service. Turn off to show initials instead."))
                .font_size(12.).color(MUTED).show(ui);
        });
        inset_card().padding(16.).gap(10.).show(ui, |ui| {
            row()
                .width_full()
                .wrap(true)
                .align(Align::Center)
                .gap(6.)
                .show(ui, |ui| {
                    use crate::i18n::Language;
                    text(ui.msg("Language")).weight(600).show(ui);
                    spacer().show(ui);
                    for (label, mode) in [
                        ("System language", Language::System),
                        ("English", Language::English),
                        ("简体中文", Language::Chinese),
                    ] {
                        ui.keyed(label, |ui| {
                            if choice(ui.msg(label), &mut self.appearance.language, mode).show(ui) {
                                ui.request_rebuild();
                            }
                        });
                    }
                });
            hairline_divider(ui);
            checkbox(
                ui.msg("Global shortcuts"),
                &mut self.appearance.global_shortcuts,
            )
            .show(ui);
            if let Some([search, lock]) = &self.shortcut_triggers {
                text(if ui.chinese() {
                    format!("{search}  搜索 · {lock}  锁定")
                } else {
                    format!("{search}  Search · {lock}  Lock")
                })
                .font_size(12.)
                .color(MUTED)
                .show(ui);
            } else {
                text(if cfg!(target_os = "macos") {
                    ui.msg("⌘⇧K  Search · ⌘⇧L  Lock")
                } else {
                    ui.msg("Ctrl+Shift+K  Search · Ctrl+Shift+L  Lock")
                })
                .font_size(12.)
                .color(MUTED)
                .show(ui);
            }
            if self.appearance.global_shortcuts && !self.shortcut_status.is_empty() {
                text(ui.msg(&self.shortcut_status))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            }
        });
        let current_percent = (self.zoom.factor() * 100.).round().clamp(50., 300.) as i32;
        let mut next_percent = current_percent;
        inset_card().padding(16.).gap(12.).show(ui, |ui| {
            column().width_full().gap(10.).show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        text(ui.msg("Interface zoom"))
                            .font_size(13.)
                            .weight(650)
                            .color(INK)
                            .show(ui);
                        spacer().show(ui);
                        if tool(ui, "minus", "Zoom out", current_percent <= 50) {
                            next_percent = (current_percent - 5).max(50);
                        }
                        row()
                            .padding_x(8.)
                            .padding_y(3.)
                            .radius(4.)
                            .background(Color::Panel)
                            .border(1., EDGE)
                            .show(ui, |ui| {
                                text(format!("{current_percent}%"))
                                    .font_size(12.)
                                    .weight(650)
                                    .font_family("monospace")
                                    .color(Color::Accent)
                                    .show(ui);
                            });
                        if tool(ui, "plus", "Zoom in", current_percent >= 200) {
                            next_percent = (current_percent + 5).min(200);
                        }
                    });
                let mut slider_percent = f64::from(current_percent).clamp(50., 200.);
                let slider_before = slider_percent;
                slider("Interface zoom", &mut slider_percent, 50.0..=200.0)
                    .step(5.)
                    .width_full()
                    .show(ui);
                if (slider_percent - slider_before).abs() >= 0.5 {
                    next_percent = slider_percent.round() as i32;
                }
                row().width_full().gap(6.).wrap(true).show(ui, |ui| {
                    for preset in [75, 90, 100, 110, 125, 150] {
                        let label = format!("{preset}%");
                        let active = current_percent == preset;
                        ui.keyed(preset as u64, |ui| {
                            let control = button(&label)
                                .height(26.)
                                .padding_x(9.)
                                .radius(RADIUS)
                                .font_size(12.);
                            let control = if active {
                                control
                                    .background(Color::Selection)
                                    .border(1., Color::Accent)
                                    .text_color(Color::Accent)
                            } else {
                                control.background(Color::Panel).border(1., EDGE)
                            };
                            if control.show(ui).clicked() {
                                next_percent = preset;
                            }
                        });
                    }
                });
                text(ui.msg("Scales text, panels and controls immediately. Save to keep your choice."))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            });
            if next_percent != current_percent {
                let factor = f64::from(next_percent) / 100.;
                self.appearance.ui_scale = factor;
                self.zoom.set(factor);
                ui.request_rebuild();
            }
            if cfg!(target_os = "linux") {
                hairline_divider(ui);
                let before = self.appearance.custom_titlebar;
                checkbox(ui.msg("Use custom title bar"), &mut self.appearance.custom_titlebar).show(ui);
                text(ui.msg("Replace the desktop's native frame with Plicowarden's compact header. The window updates immediately; save to keep it."))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
                if self.appearance.custom_titlebar != before {
                    self.custom_titlebar = self.appearance.custom_titlebar;
                    self.commands.push(HostCommand::Window(
                        plico_renderer::WindowCommand::SetDecorations(!self.custom_titlebar),
                    ));
                    ui.request_rebuild();
                }
            }
            row()
                .width_full()
                .gap(10.)
                .wrap(true)
                .padding_top(4.)
                .show(ui, |ui| {
                    if button(ui.msg("Save appearance"))
                        .icon(icons::get("save"))
                        .primary()
                        .disabled(self.settings_saving)
                        .show(ui)
                        .clicked()
                    {
                        self.settings_saving = true;
                        self.commands
                            .push(HostCommand::SaveAppearance(self.appearance.clone()));
                    }
                    if button(ui.msg("Reset appearance"))
                        .icon(icons::get("restore"))
                        .ghost()
                        .show(ui)
                        .clicked()
                    {
                        let previous_titlebar = self.custom_titlebar;
                        self.appearance = Default::default();
                        self.zoom.set(self.appearance.ui_scale);
                        self.custom_titlebar = self.appearance.custom_titlebar;
                        if self.custom_titlebar != previous_titlebar {
                            self.commands.push(HostCommand::Window(
                                plico_renderer::WindowCommand::SetDecorations(
                                    !self.custom_titlebar,
                                ),
                            ));
                        }
                        ui.request_rebuild();
                        self.notice = "Defaults restored. Save to keep them.".into();
                    }
                });
        });
        text(ui.msg("Panels, rows and controls keep one compact scale across the vault, forms and settings."))
            .font_size(13.)
            .color(MUTED)
            .show(ui);
    }

    #[component]
    fn show_ssh_settings(&mut self, ui: &mut Ui) {
        row()
            .width_full()
            .wrap(true)
            .align(Align::Center)
            .justify(Justify::End)
            .gap(12.)
            .show(ui, |ui| {
                if segmented(&mut self.ssh_view, &["Permissions", "History"]).show(ui) {
                    ui.request_rebuild();
                }
            });
        if self.ssh_view == crate::model::SSH_HISTORY {
            self.show_ssh_history(ui);
            return;
        }
        let enabled = self.ssh_socket.is_some();
        surface().padding(16.).gap(12.).show(ui, |ui| {
            row()
                .width_full()
                .gap(12.)
                .align(Align::Center)
                .show(ui, |ui| {
                    column()
                        .size(34., 34.)
                        .shrink(0.)
                        .radius(RADIUS)
                        .background(Color::Control)
                        .center()
                        .show(ui, |ui| {
                            glyph(ui, "key", 16., if enabled { INK } else { MUTED });
                        });
                    column()
                        .width(0.)
                        .grow(1.)
                        .min_width(0.)
                        .gap(2.)
                        .show(ui, |ui| {
                            text(if enabled { ui.msg("Agent enabled") } else { ui.msg("Agent off") })
                                .font_size(13.)
                                .weight(600)
                                .show(ui);
                            text(if enabled {
                                ui.msg("Local tools can ask this vault to sign. Each request waits for your decision for 30 seconds.")
                            } else {
                                ui.msg("Enable the agent to let local tools ask this vault to sign.")
                            })
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                        });
                });
            if let Some(socket) = self.ssh_socket.clone() {
                column()
                    .width_full()
                    .gap(4.)
                    .padding(10.)
                    .radius(RADIUS)
                    .background(Color::Control)
                    .show(ui, |ui| {
                        text(ui.msg(if cfg!(windows) {
                            "Windows OpenSSH named pipe"
                        } else {
                            "Socket · set SSH_AUTH_SOCK to this path"
                        }))
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                        row()
                            .width_full()
                            .align(Align::Center)
                            .gap(8.)
                            .show(ui, |ui| {
                                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                    text(&socket).font_size(12.).ellipsis(true).show(ui);
                                });
                                let copy_label = if cfg!(windows) { "Copy pipe path" } else { "Copy socket path" };
                                if tool(ui, "copy", copy_label, self.busy) {
                                    self.copy_text(zeroize::Zeroizing::new(socket.clone()));
                                }
                            });
                    });
            }
            if button(if enabled {
                ui.msg("Disable SSH agent")
            } else {
                ui.msg("Enable SSH agent")
            })
            .icon(icons::get(if enabled { "power" } else { "terminal" }))
            .disabled(self.busy || (!self.authenticated && !enabled) || !ssh_agent::SUPPORTED)
            .show(ui)
            .clicked()
            {
                self.request(Request::SshAgent(!enabled));
            }
            text(ui.msg("Private keys stay in the unlocked vault. Locking or disabling the agent denies any request still waiting."))
                .font_size(12.)
                .color(MUTED)
                .show(ui);
            if cfg!(windows) {
                let hint = if enabled {
                    "Use Windows OpenSSH. Run ssh-add -L in PowerShell to list public keys."
                } else {
                    "Windows OpenSSH shares one pipe. Stop any other SSH agent before enabling this one."
                };
                text(ui.msg(hint)).font_size(12.).color(MUTED).show(ui);
            }
            if !self.error.is_empty() {
                text(ui.msg(&self.error)).font_size(12.).color(Color::Danger).show(ui);
            }
            if !ssh_agent::SUPPORTED {
                text(ui.msg("SSH agent is unavailable on this platform."))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            } else if !self.authenticated {
                text(ui.msg("Connect your account to enable SSH agent."))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            }
        });
        surface().padding(20.).gap(6.).show(ui, |ui| {
            text(ui.msg("Nothing has lasting access"))
                .font_size(14.)
                .weight(650)
                .show(ui);
            text(ui.msg("Every signature is approved once. No app receives standing access, so there are no grants to end here."))
                .font_size(12.)
                .color(MUTED)
                .show(ui);
            text(ui.msg("Finished requests appear under History with the key, the requesting process and the outcome."))
                .font_size(12.)
                .color(MUTED)
                .show(ui);
        });
    }

    #[component]
    fn show_ssh_history(&mut self, ui: &mut Ui) {
        let now = unix_seconds();
        row()
            .width_full()
            .gap(8.)
            .wrap(true)
            .align(Align::Center)
            .show(ui, |ui| {
                for (label, filter) in [
                    ("All results", crate::model::SshHistoryFilter::All),
                    ("Allowed", crate::model::SshHistoryFilter::Allowed),
                    ("Not allowed", crate::model::SshHistoryFilter::NotAllowed),
                ] {
                    ui.keyed(label, |ui| {
                        if choice(ui.msg(label), &mut self.ssh_history_filter, filter).show(ui) {
                            ui.request_rebuild();
                        }
                    });
                }
                spacer().show(ui);
                if !self.ssh_history.is_empty()
                    && button(ui.msg("Clear history"))
                        .icon(icons::get("trash"))
                        .ghost()
                        .show(ui)
                        .clicked()
                {
                    self.clear_ssh_history();
                }
            });
        let records: Vec<_> = self
            .ssh_history
            .iter()
            .filter(|record| self.ssh_history_filter.includes(record.outcome))
            .cloned()
            .collect();
        if records.is_empty() {
            surface().padding(28.).gap(8.).show(ui, |ui| {
                text(if self.ssh_history.is_empty() {
                    ui.msg("No SSH requests yet")
                } else {
                    ui.msg("No matching requests")
                })
                .font_size(15.)
                .weight(650)
                .show(ui);
                text(if self.ssh_history.is_empty() {
                    "Each time an app asks to sign with an SSH key, the request and its outcome appear here."
                } else {
                    ui.msg("Try another result filter.")
                })
                .font_size(13.)
                .color(MUTED)
                .show(ui);
            });
            return;
        }
        surface().padding_x(14.).padding_y(4.).show(ui, |ui| {
            for (index, record) in records.iter().enumerate() {
                ui.keyed(record.id, |ui| {
                    ssh_history_row(ui, record, now);
                    if index + 1 < records.len() {
                        divider().show(ui);
                    }
                });
            }
        });
        text(ui.msg("Last 200 signing requests. Key listings and signatures are not recorded."))
            .font_size(12.)
            .color(MUTED)
            .show(ui);
    }

    #[component]
    fn show_stats_settings(&self, ui: &mut Ui) {
        let mut active = 0usize;
        let mut favorites = 0usize;
        let mut logins = 0usize;
        let mut cards = 0usize;
        let mut identities = 0usize;
        let mut notes = 0usize;
        let mut ssh_keys = 0usize;
        let mut records = [0usize; 3];
        let mut totp = 0usize;
        let mut passkeys = 0usize;
        let mut unfiled = 0usize;
        let mut archived = 0usize;
        let mut trashed = 0usize;

        for item in &self.items {
            if item.deleted {
                trashed += 1;
                continue;
            }
            if item.archived {
                archived += 1;
                continue;
            }
            active += 1;
            if item.favorite {
                favorites += 1;
            }
            if item.has_totp {
                totp += 1;
            }
            if item.has_passkey {
                passkeys += 1;
            }
            if item.folder.is_none() {
                unfiled += 1;
            }
            match item.kind.as_str() {
                "login" => logins += 1,
                "card" => cards += 1,
                "identity" => identities += 1,
                "note" => notes += 1,
                "ssh-key" => ssh_keys += 1,
                "bank-account" => records[0] += 1,
                "passport" => records[1] += 1,
                "drivers-license" => records[2] += 1,

                _ => {}
            }
        }
        let folders = self.folders.len();
        let totp_coverage = ((totp * 100) + logins / 2).checked_div(logins).unwrap_or(0);
        let ssh_allowed = self
            .ssh_history
            .iter()
            .filter(|record| record.outcome == Outcome::Allowed)
            .count();
        let ssh_blocked = self.ssh_history.len().saturating_sub(ssh_allowed);

        text(if self.authenticated {
            ui.msg("Computed locally from your unlocked vault metadata.")
        } else {
            ui.msg("Showing statistics for the demonstration vault.")
        })
        .font_size(13.)
        .color(MUTED)
        .show(ui);

        row()
            .width_full()
            .gap(10.)
            .wrap(true)
            .align(Align::Stretch)
            .show(ui, |ui| {
                for (icon_name, label, value, hint, tint) in [
                    (
                        "grid",
                        "Active items",
                        active.to_string(),
                        format!("{archived} archived · {trashed} trash"),
                        Color::Accent,
                    ),
                    (
                        "star",
                        "Favorites",
                        favorites.to_string(),
                        "Pinned for quick access".to_owned(),
                        Color::Literal(0xd97706),
                    ),
                    (
                        "clock",
                        "2FA codes",
                        totp.to_string(),
                        if logins > 0 {
                            format!("{totp_coverage}% of logins")
                        } else {
                            "No login items".to_owned()
                        },
                        Color::Literal(0x0284c7),
                    ),
                    (
                        "folder",
                        "Folders",
                        folders.to_string(),
                        format!("{unfiled} unfiled"),
                        Color::Literal(0x475569),
                    ),
                ] {
                    ui.keyed(label, |ui| {
                        inset_card()
                            .width(0.)
                            .grow(1.)
                            .min_width(126.)
                            .padding(12.)
                            .gap(6.)
                            .show(ui, |ui| {
                                row()
                                    .width_full()
                                    .align(Align::Center)
                                    .gap(6.)
                                    .show(ui, |ui| {
                                        glyph(ui, icon_name, 14., tint);
                                        text(ui.msg(label))
                                            .font_size(11.)
                                            .weight(600)
                                            .color(MUTED)
                                            .show(ui);
                                    });
                                text(&value)
                                    .font_size(22.)
                                    .weight(700)
                                    .font_family("monospace")
                                    .color(INK)
                                    .show(ui);
                                text(&hint)
                                    .font_size(11.)
                                    .color(MUTED)
                                    .ellipsis(true)
                                    .show(ui);
                            });
                    });
                }
            });

        inset_card().padding(16.).gap(10.).show(ui, |ui| {
            text(ui.msg("Item breakdown"))
                .font_size(13.)
                .weight(650)
                .color(INK)
                .show(ui);
            let denom = active.max(1) as f32;
            for (icon_name, label, count, tint) in [
                ("key", "Logins", logins, Color::Literal(0x0284c7)),
                ("card", "Cards", cards, Color::Literal(0x059669)),
                ("person", "Identities", identities, Color::Literal(0x6366f1)),
                ("note", "Secure Notes", notes, Color::Literal(0xea580c)),
                ("terminal", "SSH Keys", ssh_keys, Color::Literal(0x0d9488)),
            ]
            .into_iter()
            .chain(
                [
                    (
                        "card",
                        "Bank accounts",
                        records[0],
                        Color::Literal(0x24866c),
                    ),
                    ("note", "Passports", records[1], Color::Literal(0x4a71bc)),
                    (
                        "person",
                        "Driver’s licenses",
                        records[2],
                        Color::Literal(0x7d62bc),
                    ),
                ]
                .into_iter()
                .filter(|r| r.2 > 0),
            ) {
                let pct = if active > 0 {
                    (count as f32 / denom * 100.).round() as usize
                } else {
                    0
                };
                let bar_pct = if count > 0 {
                    (count as f32 / denom * 100.).clamp(4., 100.)
                } else {
                    0.
                };
                ui.keyed(label, |ui| {
                    column().width_full().gap(5.).show(ui, |ui| {
                        row()
                            .width_full()
                            .align(Align::Center)
                            .gap(8.)
                            .show(ui, |ui| {
                                glyph(ui, icon_name, 14., tint);
                                text(ui.msg(label))
                                    .font_size(12.)
                                    .weight(550)
                                    .color(INK)
                                    .show(ui);
                                spacer().show(ui);
                                text(format!("{count} ({pct}%)"))
                                    .font_size(12.)
                                    .font_family("monospace")
                                    .color(MUTED)
                                    .show(ui);
                            });
                        column()
                            .width_full()
                            .height(6.)
                            .radius(3.)
                            .background(Color::Panel)
                            .border(1., EDGE)
                            .clip(true)
                            .show(ui, |ui| {
                                if bar_pct > 0. {
                                    column()
                                        .width_percent(bar_pct)
                                        .height_full()
                                        .radius(3.)
                                        .background(tint)
                                        .show(ui, |_| {});
                                }
                            });
                    });
                });
            }
        });

        inset_card().padding(16.).gap(8.).show(ui, |ui| {
            text(ui.msg("Security & organization"))
                .font_size(13.)
                .weight(650)
                .color(INK)
                .show(ui);
            let ssh_summary = if self.ssh_history.is_empty() {
                "No requests".to_owned()
            } else {
                format!("{ssh_allowed} allowed · {ssh_blocked} not allowed")
            };
            for (label, value) in [
                ("Passkeys configured", passkeys.to_string()),
                ("Unfiled items", unfiled.to_string()),
                ("Archived items", archived.to_string()),
                ("Items in Trash", trashed.to_string()),
                ("SSH signing history", ssh_summary),
            ] {
                ui.keyed(label, |ui| {
                    row()
                        .width_full()
                        .padding_y(3.)
                        .align(Align::Center)
                        .gap(10.)
                        .show(ui, |ui| {
                            text(ui.msg(label)).font_size(12.).color(MUTED).show(ui);
                            spacer().show(ui);
                            text(&value)
                                .font_size(12.)
                                .weight(600)
                                .font_family("monospace")
                                .color(INK)
                                .show(ui);
                        });
                });
            }
        });
    }

    #[component]
    fn show_about_settings(&mut self, ui: &mut Ui) {
        let version = env!("CARGO_PKG_VERSION");
        let repository = env!("CARGO_PKG_REPOSITORY");
        let platform = format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH);

        inset_card().padding(16.).gap(12.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(12.)
                .show(ui, |ui| {
                    column()
                        .size(44., 44.)
                        .shrink(0.)
                        .radius(12.)
                        .corner_smoothing(1.)
                        .background(Color::Literal(0x0f172a))
                        .border(1., Color::Literal(0x3b82f6))
                        .center()
                        .show(ui, |ui| {
                            glyph(ui, "shield", 22., Color::Literal(0x93c5fd));
                        });
                    column()
                        .width(0.)
                        .grow(1.)
                        .min_width(0.)
                        .gap(3.)
                        .show(ui, |ui| {
                            row().align(Align::Center).gap(8.).show(ui, |ui| {
                                text("Plicowarden")
                                    .font_size(16.)
                                    .weight(700)
                                    .color(INK)
                                    .show(ui);
                                row()
                                    .padding_x(7.)
                                    .padding_y(2.)
                                    .radius(4.)
                                    .background(Color::Selection)
                                    .border(1., ui.theme().subtle_border(Color::Accent))
                                    .show(ui, |ui| {
                                        text(format!("v{version}"))
                                            .font_size(11.)
                                            .weight(600)
                                            .font_family("monospace")
                                            .color(Color::Accent)
                                            .show(ui);
                                    });
                            });
                            text(env!("CARGO_PKG_DESCRIPTION"))
                                .font_size(12.)
                                .color(MUTED)
                                .show(ui);
                        });
                });
        });

        inset_card().padding(16.).gap(8.).show(ui, |ui| {
            text(ui.msg("Build & runtime"))
                .font_size(13.)
                .weight(650)
                .color(INK)
                .show(ui);
            for (label, value) in [
                ("Version", version),
                ("License", "GPL-3.0-only"),
                ("UI framework", "Plico (Apache-2.0)"),
                ("Platform", platform.as_str()),
                ("Repository", repository),
            ] {
                ui.keyed(label, |ui| {
                    row()
                        .width_full()
                        .padding_y(4.)
                        .align(Align::Center)
                        .gap(10.)
                        .show(ui, |ui| {
                            text(ui.msg(label)).font_size(12.).color(MUTED).show(ui);
                            spacer().show(ui);
                            text(value)
                                .font_size(12.)
                                .color(INK)
                                .ellipsis(true)
                                .show(ui);
                            if label == "Repository"
                                && tool(ui, "copy", "Copy repository URL", self.busy)
                            {
                                self.copy_text(zeroize::Zeroizing::new(repository.to_owned()));
                            }
                        });
                });
            }
        });

        if self.flight_status != Status::Unavailable {
            inset_card().padding(16.).gap(8.).show(ui, |ui| {
                self.show_flight_recorder(ui);
            });
        }
        inset_card().padding(16.).gap(6.).show(ui, |ui| {
            text(ui.msg("Privacy & architecture"))
                .font_size(13.)
                .weight(650)
                .color(INK)
                .show(ui);
            text(ui.msg("Vault decryption, local encrypted caching, and SSH private key signing stay isolated inside the background SDK worker. The UI only displays public metadata and explicit approval prompts."))
                .font_size(12.)
                .color(MUTED)
                .show(ui);
        });
    }

    #[component]
    pub(super) fn show_flight_recorder_modal(&mut self, ui: &mut Ui) {
        if modal(ui.msg("Flight Recorder"), self.flight_recorder_open)
            .width((ui.viewport_width() - 48.).clamp(240., 440.))
            .show(ui, |ui| {
                self.show_flight_recorder(ui);
                if button(ui.msg("Close Flight Recorder"))
                    .ghost()
                    .show(ui)
                    .clicked()
                {
                    self.flight_recorder_open = false;
                }
            })
            .dismissed()
        {
            self.flight_recorder_open = false;
        }
    }

    #[component]
    fn show_flight_recorder(&mut self, ui: &mut Ui) {
        text(ui.msg("Flight Recorder"))
            .font_size(14.)
            .weight(650)
            .show(ui);
        text(ui.msg("Record up to 10 minutes of app and connection diagnostics. Save a copy to share it, or discard it here. Passwords and vault contents are excluded."))
            .font_size(12.)
            .color(MUTED)
            .show(ui);

        let action = match self.flight_status {
            Status::Unavailable => return,
            Status::Idle => button(ui.msg("Start recording"))
                .primary()
                .show(ui)
                .clicked()
                .then_some(Action::Start),
            Status::Recording(deadline) => {
                let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                let seconds = remaining.as_millis().div_ceil(1_000);
                text(format!(
                    "Recording · {}:{:02} remaining",
                    seconds / 60,
                    seconds % 60
                ))
                .font_size(13.)
                .weight(600)
                .show(ui);
                ui.request_rebuild_at(ui.now() + remaining.min(std::time::Duration::from_secs(1)));
                button(ui.msg("Stop recording"))
                    .show(ui)
                    .clicked()
                    .then_some(Action::Stop)
            }
            Status::Ready => {
                let label = if self.flight_exporting {
                    "Saving recording…"
                } else {
                    "Save recording…"
                };
                let export = button(ui.msg(label))
                    .primary()
                    .disabled(self.flight_exporting)
                    .show(ui)
                    .clicked();
                let discard = button(ui.msg("Discard recording"))
                    .ghost()
                    .disabled(self.flight_exporting)
                    .show(ui)
                    .clicked();
                export
                    .then_some(Action::Export)
                    .or(discard.then_some(Action::Discard))
            }
        };
        if let Some(action) = action {
            self.commands.push(HostCommand::FlightRecorder(action));
            ui.request_rebuild();
        }
        if let Some(feedback) = self.flight_feedback {
            text(feedback).font_size(12.).color(MUTED).show(ui);
        }
    }
}
