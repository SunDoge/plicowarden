use super::*;

impl Warden {
    #[component]
    pub(super) fn profile(&mut self, ui: &mut Ui) {
        let email = if self.account_email.is_empty() {
            "hello@example.com".to_owned()
        } else {
            self.account_email.clone()
        };
        let initial = account_initial(&email);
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
                        TextRole::Title3
                            .emphasized()
                            .text(format!("{initial}"))
                            .color(Color::Accent)
                            .show(ui);
                    });
                column()
                    .width(0.)
                    .grow(1.)
                    .min_width(0.)
                    .gap(2.)
                    .show(ui, |ui| {
                        TextRole::Body
                            .text(&email)
                            .weight(650)
                            .ellipsis(true)
                            .show(ui);
                        TextRole::Callout
                            .text(if self.authenticated {
                                ui.msg("Encrypted vault")
                            } else {
                                ui.msg("Demo vault")
                            })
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
    }

    #[component]
    pub(super) fn connection(&mut self, ui: &mut Ui) {
        let server = if self.region == "self-hosted" {
            self.server.clone()
        } else if self.region == "eu" {
            "https://bitwarden.eu".to_owned()
        } else {
            "https://bitwarden.com".to_owned()
        };
        let synced = self
            .last_sync_at
            .map(|at| synced_label(ui, at))
            .unwrap_or_else(|| ui.msg("Not yet").to_owned());
        for (label, value) in [
            ("Server", server.as_str()),
            (
                "Region",
                match self.region.as_str() {
                    "eu" => "Bitwarden EU",
                    "self-hosted" => ui.msg("Self-hosted"),
                    _ => "Bitwarden US",
                },
            ),
            (
                "Status",
                if self.authenticated {
                    ui.msg("Unlocked")
                } else {
                    ui.msg("Demo vault")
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
                        TextRole::Body.text(ui.msg(label)).color(MUTED).show(ui);
                        spacer().show(ui);
                        TextRole::Body.text(value).ellipsis(true).show(ui);
                        if label == "Server" && tool(ui, "copy", "Copy server URL", self.busy) {
                            self.copy_text(zeroize::Zeroizing::new(value.to_owned()));
                        }
                    });
            });
        }
        TextRole::Callout
            .text(ui.msg("Change the server from the lock screen."))
            .color(MUTED)
            .show(ui);
    }

    #[component]
    pub(super) fn session_actions(&mut self, ui: &mut Ui) {
        TextRole::Callout
            .text(idle_lock_label(ui, self.active_security.auto_lock_minutes))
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
    }
}
