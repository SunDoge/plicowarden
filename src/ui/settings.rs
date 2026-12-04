use super::*;
use crate::model::{HostCommand, Warden};
use plico::prelude::*;
use plicowarden_sdk::{
    Request,
    ssh_agent::{AccessRecord, Outcome},
};

/// One SSH history record: who asked and which key on the left, a quiet
/// outlined outcome badge on the right, and the relative time below it.
#[component]
#[rustfmt::skip]
fn ssh_history_row(ui: &mut UiContext, record: &AccessRecord, now: i64) {
    let (icon, label, color) = match record.outcome {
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
    row(ui).width_percent(100.).padding_y(10).gap(16).align(Align::Start) + |ui| {
        column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
            text(ui, &record.name).font_size(13).weight(600).width_percent(100.).ellipsis(true);
            text!(ui, "{} · {}", peer, record.fingerprint).font_size(11).color(MUTED)
                .width_percent(100.).ellipsis(true);
        };
        column(ui).shrink(0.).align(Align::End).gap(5) + |ui| {
            row(ui).padding_x(7).padding_y(3).radius(RADIUS).corner_smoothing(1.)
                .border(1., Color::Border).gap(4).align(Align::Center) + |ui|
            {
                glyph(ui, icon, 9., color);
                text(ui, label).font_size(10).weight(600).color(color);
            };
            text(ui, relative_time(now, record.at)).font_size(10).color(MUTED);
        };
    };
}

#[component]
#[rustfmt::skip]
fn settings_nav(ui: &mut UiContext, icon: &str, label: &str, selected: bool) -> bool {
    (quiet_nav(ui, label, selected).height(30.).padding_x(10.).padding_y(4.)
        .gap(8.).radius(RADIUS).justify(Justify::Start).border(0., EDGE)
        .transition(140) + |ui|
    {
        glyph(ui, icon, 15., if selected { Color::Accent } else { MUTED });
        text(ui, label).weight(if selected { 600 } else { 400 })
            .color(if selected { Color::Accent } else { INK })
            .width(0.).grow(1.).min_width(0.).ellipsis(true);
    }).response.clicked()
}

impl Warden {
    /// Settings opens over the vault as a compact sheet with its own section
    /// sidebar, like Triwarden's System Settings layout, instead of replacing
    /// the detail column.
    #[component]
    #[rustfmt::skip]
    pub(super) fn settings_modal_ui(&mut self, ui: &mut UiContext, state: &mut plico::ModalState) -> bool {
        let [viewport_width, viewport_height] = ui.viewport_size();
        let width = (viewport_width - 48.).clamp(560., 840.);
        // The sheet belongs to the window, not to the selected tab. Keep its
        // frame stable and let the right pane scroll so switching sections
        // never moves the dialog or the controls under the pointer.
        let height = (viewport_height - 160.).clamp(420., 520.);
        // Settings is a full sheet of controls; an enter animation over that
        // much content reads as a stutter. It opens and closes in one step,
        // like a system settings window.
        let response = modal(ui, state)
            .header(false)
            .title("Settings")
            .width(width)
            .motion(plico::Motion::None)
            .children(|ui| {
            column(ui).width_percent(100.).height(height).gap(0) + |ui| {
                row(ui).width_percent(100.).height(44.).shrink(0.).padding_x(8.).align(Align::Center).gap(12) + |ui| {
                    text(ui, "Settings").font_size(15).weight(650).color(INK);
                    column(ui).width(0.).grow(1.).end();
                    if button(ui).icon(crate::icons::get("close")).text("Close settings").ghost()
                        .clicked()
                    {
                        self.settings_open = false;
                    }
                };
                column(ui).width_percent(100.).height(1.).shrink(0.)
                    .background(EDGE);
                row(ui).width_percent(100.).height(0.).grow(1.).gap(0) + |ui| {
                    column(ui).width(178.).shrink(0.).height_percent(100.).padding_x(8.).padding_y(12.).gap(2)
                        .background(Color::Surface) + |ui| {
                        if settings_nav(ui, "sliders", "Appearance", self.settings_tab == "appearance") {
                            self.settings_tab = "appearance".into();
                            ui.request_rebuild();
                        }
                        if settings_nav(ui, "shield", "Security", self.settings_tab == "security") {
                            self.settings_tab = "security".into();
                            ui.request_rebuild();
                        }
                        if settings_nav(ui, "terminal", "SSH agent", self.settings_tab == "ssh") {
                            self.settings_tab = "ssh".into();
                            ui.request_rebuild();
                        }
                        if settings_nav(ui, "person", "Account", self.settings_tab == "account") {
                            self.settings_tab = "account".into();
                            ui.request_rebuild();
                        }
                    };
                    column(ui).width(1.).height_percent(100.).shrink(0.)
                        .background(EDGE);
                    column(ui).width(0.).grow(1.).min_width(0.).height_percent(100.)
                        .scroll_y(true).padding(20.).gap(14) + |ui| {
                        let title = match self.settings_tab.as_str() {
                            "security" => "Security",
                            "ssh" => "SSH agent",
                            "account" => "Account",
                            _ => "Appearance",
                        };
                        text(ui, title).font_size(18).weight(700).width_percent(100.);
                        match self.settings_tab.as_str() {
                            "account" => self.account_settings(ui),
                            "security" => self.security_ui(ui),
                            "ssh" => {
                                text(ui, "Sign with vault SSH keys from OpenSSH and Git.")
                                    .font_size(13).color(MUTED).width_percent(100.);
                                self.ssh_settings_ui(ui);
                            }
                            _ => self.appearance_settings(ui),
                        }
                    };
                };
            };
        });
        response.dismissed()
    }
    #[component]
    #[rustfmt::skip]
    fn account_settings(&mut self, ui: &mut UiContext) {
        let email = if self.account_email.is_empty() {
            "hello@example.com".to_owned()
        } else {
            self.account_email.clone()
        };
        let initial = account_initial(&email);
        inset_card(ui).padding(16.).gap(14.) + |ui| {
            row(ui).width_percent(100.).align(Align::Center).gap(12.) + |ui| {
                column(ui).width(40.).height(40.).radius(20.).shrink(0.)
                    .background(Color::Selection).align(Align::Center).justify(Justify::Center) + |ui| {
                    text!(ui, "{initial}").font_size(16).weight(700).color(Color::Accent);
                };
                column(ui).width(0.).grow(1.).min_width(0.).gap(2.) + |ui| {
                    text(ui, &email).font_size(14).weight(650).width_percent(100.).ellipsis(true);
                    text(ui, if self.authenticated { "Encrypted vault" } else { "Demo vault" })
                        .font_size(12).color(MUTED);
                };
                if tool(ui, "copy", "Copy email", self.busy) {
                    self.copy_text(zeroize::Zeroizing::new(email.clone()));
                }
            };
            separator(ui);
            row(ui).width_percent(100.).gap(10.).wrap(true) + |ui| {
                if button(ui).icon(crate::icons::get("sync")).text("Sync now").ghost()
                    .disabled(!self.authenticated || self.busy).clicked()
                {
                    self.request(Request::Sync);
                }
                if button(ui).icon(crate::icons::get("person")).text("Manage accounts").ghost()
                    .disabled(self.busy).clicked()
                {
                    self.accounts_modal.open();
                }
            };
        };
        inset_card(ui).padding(16.).gap(10.) + |ui| {
            text(ui, "Connection").font_size(13).weight(650);
            let server = if self.region == "self-hosted" {
                self.server.clone()
            } else if self.region == "eu" {
                "https://bitwarden.eu".to_owned()
            } else {
                "https://bitwarden.com".to_owned()
            };
            let synced = self.last_sync_at
                .map(|at| format!("Synced {}", relative_time(unix_seconds(), at)))
                .unwrap_or_else(|| "Not yet".to_owned());
            for (label, value) in [
                ("Server", server.as_str()),
                ("Region", match self.region.as_str() {
                    "eu" => "Bitwarden EU",
                    "self-hosted" => "Self-hosted",
                    _ => "Bitwarden US",
                }),
                ("Status", if self.authenticated { "Unlocked" } else { "Demo vault" }),
                ("Last sync", synced.as_str()),
            ] {
                ui.keyed(label, |ui| {
                    row(ui).width_percent(100.).padding_y(4.).align(Align::Center).gap(10.) + |ui| {
                        text(ui, label).font_size(13).color(MUTED);
                        column(ui).width(0.).grow(1.);
                        text(ui, value).font_size(13).ellipsis(true);
                        if label == "Server" && tool(ui, "copy", "Copy server URL", self.busy) {
                            self.copy_text(zeroize::Zeroizing::new(value.to_owned()));
                        }
                    };
                });
            }
            text(ui, "Change the server from the lock screen.").font_size(12).color(MUTED)
                .width_percent(100.);
        };
        inset_card(ui).padding(16.).gap(10.) + |ui| {
            text(ui, "Session").font_size(13).weight(650);
            text!(ui, "Auto-lock after {} minutes while the app is idle.",
                self.active_security.auto_lock_minutes).font_size(12).color(MUTED)
                .width_percent(100.);
            row(ui).width_percent(100.).gap(10.).wrap(true) + |ui| {
                if button(ui).icon(crate::icons::get("lock")).text("Lock vault").ghost()
                    .disabled(!self.authenticated || self.busy).clicked()
                {
                    self.lock();
                }
            };
        };
    }
    #[component]
    #[rustfmt::skip]
    fn appearance_settings(&mut self, ui: &mut UiContext) {
        inset_card(ui).padding(16.).gap(12.) + |ui| {
            row(ui).width_percent(100.).align(Align::Center).justify(Justify::SpaceBetween) + |ui| {
                text(ui, "Interface scale").font_size(13).weight(600);
                row(ui).padding_x(7.).padding_y(2.).radius(4.).background(Color::Panel).border(1., EDGE) + |ui| {
                    text!(ui, "{:.0}%", self.appearance.ui_scale * 100.)
                        .font_size(11).weight(600).color(Color::Accent);
                };
            };
            let before = self.appearance.ui_scale;
            slider(ui, "Interface scale", &mut self.appearance.ui_scale, 0.5..=3.0).step(0.05).width_percent(100.);
            if self.appearance.ui_scale != before {
                self.zoom.set(self.appearance.ui_scale);
                ui.request_rebuild();
            }
            text(
                ui,
                if cfg!(target_os = "macos") {
                    "⌘ + / − to zoom · ⌘ 0 for 100% · Save appearance to keep your scale"
                } else {
                    "Ctrl + / − to zoom · Ctrl 0 for 100% · Save appearance to keep your scale"
                },
            ).font_size(12).color(MUTED).width_percent(100.);
            if cfg!(target_os = "linux") {
                column(ui).width_percent(100.).height(1.).background(EDGE).end();
                let before = self.appearance.custom_titlebar;
                checkbox(
                    ui,
                    "Use custom title bar",
                    &mut self.appearance.custom_titlebar,
                );
                text(ui, "Replace the desktop's native frame with Plicowarden's compact header. The window updates immediately; save to keep it.")
                    .font_size(12).color(MUTED).width_percent(100.);
                if self.appearance.custom_titlebar != before {
                    self.custom_titlebar = self.appearance.custom_titlebar;
                    self.commands.push(HostCommand::Window(
                        plico_renderer::WindowCommand::SetDecorations(!self.custom_titlebar),
                    ));
                    ui.request_rebuild();
                }
            }
            row(ui).width_percent(100.).gap(10.).wrap(true).padding_top(4.) + |ui| {
                if button(ui).icon(crate::icons::get("save")).text("Save appearance").primary()
                    .disabled(self.settings_saving).clicked()
                {
                    self.settings_saving = true;
                    self.commands.push(HostCommand::SaveAppearance(self.appearance.clone()));
                }
                if button(ui).icon(crate::icons::get("restore")).text("Reset appearance").ghost().clicked() {
                    let previous_titlebar = self.custom_titlebar;
                    self.appearance = Default::default();
                    self.zoom.set(self.appearance.ui_scale);
                    self.custom_titlebar = self.appearance.custom_titlebar;
                    if self.custom_titlebar != previous_titlebar {
                        self.commands.push(HostCommand::Window(
                            plico_renderer::WindowCommand::SetDecorations(!self.custom_titlebar),
                        ));
                    }
                    ui.request_rebuild();
                    self.notice = "Defaults restored. Save to keep them.".into();
                }
            };
        };
        text(ui, "Panels, rows and controls keep one compact scale across the vault, forms and settings.")
            .font_size(13).color(MUTED).width_percent(100.);
    }
    #[component]
    #[rustfmt::skip]
    fn ssh_settings_ui(&mut self, ui: &mut UiContext) {
        row(ui).width_percent(100.).wrap(true).align(Align::Center)
            .justify(Justify::End).gap(12) + |ui|
        {
            if segmented(ui, &mut self.ssh_view, &["Permissions", "History"]) {
                ui.request_rebuild();
            }
        };
        if self.ssh_view == crate::model::SSH_HISTORY {
            self.ssh_history_ui(ui);
            return;
        }
        let enabled = self.ssh_socket.is_some();
        surface(ui).padding(16).gap(12) + |ui| {
            row(ui).width_percent(100.).gap(12).align(Align::Center) + |ui| {
                column(ui).width(34.).height(34.).shrink(0.).radius(RADIUS).background(Color::Control)
                    .align(Align::Center).justify(Justify::Center) + |ui|
                {
                    glyph(ui, "key", 16., if enabled { INK } else { MUTED });
                };
                column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
                    text(ui, if enabled { "Agent enabled" } else { "Agent off" })
                        .font_size(13).weight(600).width_percent(100.);
                    text(ui, if enabled {
                        "Local tools can ask this vault to sign. Each request waits for your decision for 30 seconds."
                    } else {
                        "Enable the agent to let local tools ask this vault to sign."
                    }).font_size(12).color(MUTED).width_percent(100.);
                };
            };
            if let Some(socket) = self.ssh_socket.clone() {
                column(ui).width_percent(100.).gap(4).padding(10).radius(RADIUS)
                    .background(Color::Control) + |ui|
                {
                    text(ui, "Socket · set SSH_AUTH_SOCK to this path").font_size(12)
                        .color(MUTED).width_percent(100.);
                    row(ui).width_percent(100.).align(Align::Center).gap(8.) + |ui| {
                        text(ui, &socket).font_size(12).width(0.).grow(1.).min_width(0.).ellipsis(true);
                        if tool(ui, "copy", "Copy socket path", self.busy) {
                            self.copy_text(zeroize::Zeroizing::new(socket.clone()));
                        }
                    };
                };
            }
            if button(ui).icon(crate::icons::get(if enabled { "power" } else { "terminal" }))
                .text(if enabled { "Disable SSH agent" } else { "Enable SSH agent" })
                .disabled(self.busy || (!self.authenticated && !enabled) || !cfg!(unix))
                .clicked()
            {
                self.request(Request::SshAgent(!enabled));
            }
            text(ui, "Private keys stay in the unlocked vault. Locking or disabling the agent denies any request still waiting.")
                .font_size(12).color(MUTED).width_percent(100.);
            if !cfg!(unix) {
                text(ui, "SSH agent currently requires a Unix socket; Windows support is pending.")
                    .font_size(12).color(MUTED).width_percent(100.);
            } else if !self.authenticated {
                text(ui, "Connect your account to enable SSH agent.").font_size(12)
                    .color(MUTED).width_percent(100.);
            }
        };
        surface(ui).padding(20).gap(6) + |ui| {
            text(ui, "Nothing has lasting access").font_size(14).weight(650)
                .width_percent(100.);
            text(ui, "Every signature is approved once. No app receives standing access, so there are no grants to end here.")
                .font_size(12).color(MUTED).width_percent(100.);
            text(ui, "Finished requests appear under History with the key, the requesting process and the outcome.")
                .font_size(12).color(MUTED).width_percent(100.);
        };
    }
    #[component]
    #[rustfmt::skip]
    fn ssh_history_ui(&mut self, ui: &mut UiContext) {
        let now = unix_seconds();
        row(ui).width_percent(100.).gap(8).wrap(true).align(Align::Center) + |ui| {
            for (label, filter) in [
                ("All results", crate::model::SshHistoryFilter::All),
                ("Allowed", crate::model::SshHistoryFilter::Allowed),
                ("Not allowed", crate::model::SshHistoryFilter::NotAllowed),
            ] {
                ui.keyed(label, |ui| {
                    if choice(ui, label, &mut self.ssh_history_filter, filter).clicked() {
                        ui.request_rebuild();
                    }
                });
            }
            column(ui).grow(1.);
            if !self.ssh_history.is_empty()
                && button(ui).icon(crate::icons::get("trash")).text("Clear history").ghost().clicked()
            {
                self.clear_ssh_history();
            }
        };
        let records: Vec<_> = self.ssh_history.iter()
            .filter(|record| self.ssh_history_filter.includes(record.outcome))
            .cloned().collect();
        if records.is_empty() {
            surface(ui).padding(28).gap(8) + |ui| {
                text(ui, if self.ssh_history.is_empty() {
                    "No SSH requests yet"
                } else {
                    "No matching requests"
                }).font_size(15).weight(650);
                text(ui, if self.ssh_history.is_empty() {
                    "Each time an app asks to sign with an SSH key, the request and its outcome appear here."
                } else {
                    "Try another result filter."
                }).font_size(13).color(MUTED).width_percent(100.);
            };
            return;
        }
        surface(ui).padding_x(14).padding_y(4) + |ui| {
            for (index, record) in records.iter().enumerate() {
                ui.keyed(record.id, |ui| {
                    ssh_history_row(ui, record, now);
                    if index + 1 < records.len() {
                        separator(ui);
                    }
                });
            }
        };
        text(ui, "Last 200 signing requests. Key listings and signatures are not recorded.")
            .font_size(12).color(MUTED).width_percent(100.);
    }
    #[component]
    #[rustfmt::skip]
    pub(super) fn generator_ui(&mut self, ui: &mut UiContext) {
        if self.generated.is_empty() {
            self.generate();
            ui.request_rebuild();
        }
        let (generate_label, copy_label, value_label) = match self.generator_mode {
            crate::generator::Mode::Password => ("Generate password", "Copy generated password", "Generated password"),
            crate::generator::Mode::Passphrase => ("Generate passphrase", "Copy generated value", "Generated passphrase"),
            crate::generator::Mode::Username => ("Generate username", "Copy generated value", "Generated username"),
        };
        surface(ui).padding_x(24).padding_y(20).gap(18) + |ui| {
            row(ui).width_percent(100.).align(Align::Center).gap(14).wrap(true) + |ui| {
                row(ui).width(0.).grow(1.).min_width(220.).align(Align::Center).gap(12) + |ui| {
                    column(ui).width(40.).height(40.).shrink(0.).radius(10.).corner_smoothing(1.)
                        .background(Color::Literal(0xf3e8ff)).border(1., Color::Literal(0xe9d5ff))
                        .align(Align::Center).justify(Justify::Center) + |ui| {
                        glyph(ui, "sliders", 20., Color::Literal(0x7c3aed));
                    };
                    column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
                        text(ui, "Generator").font_size(20).weight(700).color(INK);
                        text(ui, "Generated on this device using the operating system’s cryptographic random source.")
                            .font_size(12).color(MUTED).width_percent(100.);
                    };
                };
                row(ui).gap(2).padding(3.).radius(RADIUS)
                    .background(Color::Control).border(1., EDGE).wrap(true) + |ui| {
                    for (label, mode) in [
                        ("Password", crate::generator::Mode::Password),
                        ("Passphrase", crate::generator::Mode::Passphrase),
                        ("Username", crate::generator::Mode::Username),
                    ] {
                        ui.keyed(label, |ui| {
                            if choice(ui, label, &mut self.generator_mode, mode).clicked() {
                                ui.request_rebuild();
                                self.generated.clear();
                            }
                        });
                    }
                };
            };
            column(ui).width_percent(100.).height(1.).background(EDGE).end();
            inset_card(ui).padding(18.).gap(12.) + |ui| {
                text(ui, value_label).font_size(11).weight(600).color(MUTED);
                if self.generated.is_empty() {
                    text(ui, "Generate a value to see it here.").font_size(16).color(MUTED)
                        .width_percent(100.);
                } else {
                    text(ui, self.generated.as_str()).font_size(22).weight(650)
                        .font_family(plico::FontFamily::Monospace)
                        .color(INK).width_percent(100.);
                    let bits = match self.generator_mode {
                        crate::generator::Mode::Password => {
                            crate::ui::effects::password_entropy_bits(self.generated.as_str())
                        }
                        crate::generator::Mode::Passphrase => {
                            (self.word_count.round() as f32) * 12.92
                        }
                        crate::generator::Mode::Username => 38.,
                    };
                    let (strength_label, _) = crate::ui::effects::strength_meta(bits);
                    crate::ui::effects::strength_meter(ui, bits, strength_label);
                }
                row(ui).width_percent(100.).gap(10.).align(Align::Center).wrap(true).padding_top(2.) + |ui| {
                    if button(ui).icon(crate::icons::get("sync")).text(generate_label)
                        .height(34.).primary().clicked()
                    {
                        self.generate();
                        ui.request_rebuild();
                    }
                    let copied_gen = crate::ui::effects::is_copied(ui, self.copied_feedback.as_ref(), "generator");
                    if button(ui)
                        .icon(crate::icons::get(if copied_gen { "check" } else { "copy" }))
                        .text(if copied_gen { "Copied" } else { copy_label })
                        .aria_label(copy_label)
                        .height(34.).radius(RADIUS)
                        .background(if copied_gen { Color::Literal(0xdcfce7) } else { Color::Panel })
                        .border(1., if copied_gen { Color::Literal(0x86efac) } else { EDGE })
                        .disabled(self.generated.is_empty() || self.busy).clicked()
                    {
                        self.mark_copied("generator");
                        self.copy_text(self.generated.clone());
                    }
                };
            };
            row(ui).width_percent(100.).gap(14.).align(Align::Stretch).wrap(true) + |ui| {
                inset_card(ui).width(0.).grow(1.).min_width(260.).padding(16.).gap(12.) + |ui| {
                    text(ui, "Options").font_size(12).weight(650).color(INK);
                    match self.generator_mode {
                        crate::generator::Mode::Password => {
                            row(ui).width_percent(100.).align(Align::Center).justify(Justify::SpaceBetween) + |ui| {
                                text(ui, "Password length").font_size(12).color(MUTED);
                                row(ui).padding_x(7.).padding_y(2.).radius(4.)
                                    .background(Color::Panel).border(1., EDGE) + |ui| {
                                    text!(ui, "{} chars", self.length.round() as usize)
                                        .font_size(11).weight(600).color(Color::Accent);
                                };
                            };
                            slider(ui, "Password length", &mut self.length, 8.0..=128.0)
                                .step(1.).width_percent(100.);
                            switch(ui, "Include symbols", &mut self.symbols);
                        }
                        crate::generator::Mode::Passphrase => {
                            row(ui).width_percent(100.).align(Align::Center).justify(Justify::SpaceBetween) + |ui| {
                                text(ui, "Word count").font_size(12).color(MUTED);
                                row(ui).padding_x(7.).padding_y(2.).radius(4.)
                                    .background(Color::Panel).border(1., EDGE) + |ui| {
                                    text!(ui, "{} words", self.word_count.round() as usize)
                                        .font_size(11).weight(600).color(Color::Accent);
                                };
                            };
                            slider(ui, "Word count", &mut self.word_count, 6.0..=12.0)
                                .step(1.).width_percent(100.);
                            text(ui, "Independently selected EFF diceware words")
                                .font_size(12).color(MUTED);
                        }
                        crate::generator::Mode::Username => {
                            text(ui, "Random username · availability is not checked · not a password")
                                .font_size(12).color(MUTED).width_percent(100.);
                        }
                    }
                };
                if !self.history.is_empty() {
                    inset_card(ui).width(320.).shrink(0.).max_height(260.).scroll_y(true)
                        .padding(16.).gap(8.) + |ui| {
                        text(ui, "History").font_size(12).weight(650).color(INK);
                        let history: Vec<_> = self.history.iter().cloned().collect();
                        for (index, value) in history.iter().enumerate() {
                            ui.keyed(index as u64, |ui| {
                                row(ui).width_percent(100.).align(Align::Center).gap(6.)
                                    .padding_x(8).padding_y(4).radius(6.)
                                    .background(Color::Panel).border(1., EDGE) + |ui| {
                                    text(ui, value.as_str()).font_size(12)
                                        .font_family(plico::FontFamily::Monospace)
                                        .width(0.).grow(1.).min_width(0.).ellipsis(true);
                                    if tool(ui, "copy", "Copy history value", self.busy) {
                                        self.copy_text(value.clone());
                                    }
                                };
                            });
                        }
                    };
                }
            };
            text(ui, "Recent generated values stay in memory until you lock or close the app.")
                .font_size(11).color(MUTED).width_percent(100.);
        };
    }
}
