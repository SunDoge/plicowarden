use super::*;

impl Warden {
    #[component]
    pub(super) fn ssh_tabs(&mut self, ui: &mut Ui) {
        row()
            .width_full()
            .wrap(true)
            .align(Align::Center)
            .justify(Justify::End)
            .gap(12.)
            .show(ui, |ui| {
                if segmented(
                    &mut self.ssh_view,
                    &[ui.msg("Permissions"), ui.msg("History")],
                )
                .show(ui)
                {
                    ui.request_rebuild();
                }
            });
    }

    #[component]
    pub(super) fn ssh_agent_controls(&mut self, ui: &mut Ui) {
        let enabled = self.ssh_socket.is_some();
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
                        TextRole::Label.text(if enabled { ui.msg("Agent enabled") } else { ui.msg("Agent off") })
                            .show(ui);
                        TextRole::Callout.text(if enabled {
                            ui.msg("Local tools can ask this vault to sign. Each request waits for your decision for 30 seconds.")
                        } else {
                            ui.msg("Enable the agent to let local tools ask this vault to sign.")
                        })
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
                    TextRole::Callout
                        .text(ui.msg(if cfg!(windows) {
                            "Windows OpenSSH named pipe"
                        } else {
                            "Socket · set SSH_AUTH_SOCK to this path"
                        }))
                        .color(MUTED)
                        .show(ui);
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(8.)
                        .show(ui, |ui| {
                            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                TextRole::Callout.text(&socket).ellipsis(true).show(ui);
                            });
                            let copy_label = if cfg!(windows) {
                                "Copy pipe path"
                            } else {
                                "Copy socket path"
                            };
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
        TextRole::Callout.text(ui.msg("Private keys stay in the unlocked vault. Locking or disabling the agent denies any request still waiting."))
            .color(MUTED)
            .show(ui);
        if cfg!(windows) {
            let hint = if enabled {
                "Use Windows OpenSSH. Run ssh-add -L in PowerShell to list public keys."
            } else {
                "Windows OpenSSH shares one pipe. Stop any other SSH agent before enabling this one."
            };
            TextRole::Callout.text(ui.msg(hint)).color(MUTED).show(ui);
        }
        if !self.error.is_empty() {
            TextRole::Callout
                .text(ui.msg(&self.error))
                .color(Color::Danger)
                .show(ui);
        }
        if !ssh_agent::SUPPORTED {
            TextRole::Callout
                .text(ui.msg("SSH agent is unavailable on this platform."))
                .color(MUTED)
                .show(ui);
        } else if !self.authenticated {
            TextRole::Callout
                .text(ui.msg("Connect your account to enable SSH agent."))
                .color(MUTED)
                .show(ui);
        }
    }
    #[component]
    pub(super) fn show_ssh_history(&mut self, ui: &mut Ui) {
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
                TextRole::Title3.emphasized().text(if self.ssh_history.is_empty() {
                    ui.msg("No SSH requests yet")
                } else {
                    ui.msg("No matching requests")
                })
                .show(ui);
                TextRole::Body.text(if self.ssh_history.is_empty() {
                    "Each time an app asks to sign with an SSH key, the request and its outcome appear here."
                } else {
                    ui.msg("Try another result filter.")
                })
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
        TextRole::Callout
            .text(
                ui.msg("Last 200 signing requests. Key listings and signatures are not recorded."),
            )
            .color(MUTED)
            .show(ui);
    }
}
