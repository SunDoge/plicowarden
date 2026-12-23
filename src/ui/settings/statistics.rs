use super::*;

pub(super) struct Stats {
    active: usize,
    favorites: usize,
    logins: usize,
    cards: usize,
    identities: usize,
    notes: usize,
    ssh_keys: usize,
    totp: usize,
    passkeys: usize,
    unfiled: usize,
    archived: usize,
    trashed: usize,
    folders: usize,
    totp_coverage: usize,
    ssh_allowed: usize,
    ssh_blocked: usize,
    records: [usize; 3],
}
impl Stats {
    pub(super) fn new(app: &Warden) -> Self {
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

        for item in &app.items {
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
        let folders = app.folders.len();
        let totp_coverage = ((totp * 100) + logins / 2).checked_div(logins).unwrap_or(0);
        let ssh_allowed = app
            .ssh_history
            .iter()
            .filter(|record| record.outcome == Outcome::Allowed)
            .count();
        let ssh_blocked = app.ssh_history.len().saturating_sub(ssh_allowed);
        Self {
            active,
            favorites,
            logins,
            cards,
            identities,
            notes,
            ssh_keys,
            totp,
            passkeys,
            unfiled,
            archived,
            trashed,
            folders,
            totp_coverage,
            ssh_allowed,
            ssh_blocked,
            records,
        }
    }
    #[component]
    pub(super) fn overview(&self, app: &Warden, ui: &mut Ui) {
        let Self {
            active,
            favorites,
            archived,
            trashed,
            totp,
            logins,
            totp_coverage,
            folders,
            unfiled,
            ..
        } = *self;
        let zh = ui.chinese();
        text(ui.msg(if app.authenticated {
            "Computed locally from your unlocked vault metadata."
        } else {
            "Showing statistics for the demonstration vault."
        }))
        .color(MUTED)
        .show(ui);
        let cards = [
            (
                "grid",
                Color::Accent,
                "Active items",
                active,
                if zh {
                    format!("归档 {archived} · 回收站 {trashed}")
                } else {
                    format!("{archived} archived · {trashed} trash")
                },
            ),
            (
                "star",
                Color::Literal(0xd97706),
                "Favorites",
                favorites,
                ui.msg("Pinned for quick access").to_owned(),
            ),
            (
                "clock",
                Color::Literal(0x0284c7),
                "2FA codes",
                totp,
                if logins == 0 {
                    ui.msg("No login items").to_owned()
                } else if zh {
                    format!("占登录信息的 {totp_coverage}%")
                } else {
                    format!("{totp_coverage}% of logins")
                },
            ),
            (
                "folder",
                Color::Literal(0x475569),
                "Folders",
                folders,
                if zh {
                    format!("{unfiled} 个未分类")
                } else {
                    format!("{unfiled} unfiled")
                },
            ),
        ];
        row()
            .width_full()
            .gap(10.)
            .wrap(true)
            .align(Align::Stretch)
            .show(ui, |ui| {
                for pair in cards.chunks(2) {
                    row()
                        .key(pair[0].0)
                        .width(0.)
                        .grow(1.)
                        .min_width(262.)
                        .gap(10.)
                        .align(Align::Stretch)
                        .show(ui, |ui| {
                            for (icon, tint, label, value, hint) in pair {
                                column()
                                    .key(*icon)
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .padding(12.)
                                    .gap(6.)
                                    .radius(10.)
                                    .border(1., EDGE)
                                    .background(Color::Control)
                                    .show(ui, |ui| {
                                        row().width_full().align(Align::Center).gap(6.).show(
                                            ui,
                                            |ui| {
                                                glyph(ui, icon, 16., *tint);
                                                TextRole::Callout
                                                    .text(ui.msg(label))
                                                    .color(MUTED)
                                                    .weight(600)
                                                    .show(ui);
                                            },
                                        );
                                        text(value.to_string())
                                            .font_size(20.)
                                            .weight(700)
                                            .font_family("monospace")
                                            .show(ui);
                                        TextRole::Callout
                                            .text(hint.as_str())
                                            .color(MUTED)
                                            .ellipsis(true)
                                            .show(ui);
                                    });
                            }
                        });
                }
            });
    }
    #[component]
    pub(super) fn breakdown(&self, ui: &mut Ui) {
        let total = self.active;
        for (i, (label, icon, count, color)) in [
            ("Logins", "key", self.logins, 0x0284c7),
            ("Cards", "card", self.cards, 0x059669),
            ("Identities", "person", self.identities, 0x6366f1),
            ("Secure Notes", "note", self.notes, 0xea580c),
            ("SSH Keys", "terminal", self.ssh_keys, 0x0d9488),
            ("Bank accounts", "card", self.records[0], 0x24866c),
            ("Passports", "note", self.records[1], 0x4a71bc),
            ("Driver’s licenses", "person", self.records[2], 0x7d62bc),
        ]
        .into_iter()
        .enumerate()
        {
            if i >= 5 && count == 0 {
                continue;
            }
            let percent = (count * 100 + total / 2).checked_div(total).unwrap_or(0);
            column().key(label).width_full().gap(5.).show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        glyph(ui, icon, 16., Color::Literal(color));
                        TextRole::Callout
                            .text(ui.msg(label))
                            .weight(550)
                            .grow(1.)
                            .show(ui);
                        TextRole::Callout
                            .text(format!("{count} ({percent}%)"))
                            .color(MUTED)
                            .show(ui);
                    });
                column()
                    .width_full()
                    .height(6.)
                    .radius(3.)
                    .background(Color::Panel)
                    .border(1., EDGE)
                    .show(ui, |ui| {
                        if count > 0 && total > 0 {
                            column()
                                .width_percent((count as f32 * 100. / total as f32).clamp(4., 100.))
                                .height_full()
                                .radius(3.)
                                .background(Color::Literal(color))
                                .show(ui, |_| {});
                        }
                    });
            });
        }
    }
    #[component]
    pub(super) fn organization(&self, ui: &mut Ui) {
        let Self {
            ssh_allowed,
            ssh_blocked,
            ..
        } = *self;
        let history = if ssh_allowed + ssh_blocked == 0 {
            ui.msg("No requests").to_owned()
        } else if ui.chinese() {
            format!("允许 {ssh_allowed} · 未允许 {ssh_blocked}")
        } else {
            format!("{ssh_allowed} allowed · {ssh_blocked} not allowed")
        };
        for (label, value) in [
            ("Passkeys configured", self.passkeys.to_string()),
            ("Unfiled items", self.unfiled.to_string()),
            ("Archived items", self.archived.to_string()),
            ("Items in Trash", self.trashed.to_string()),
            ("SSH signing history", history),
        ] {
            row()
                .key(label)
                .width_full()
                .padding_y(3.)
                .align(Align::Center)
                .gap(10.)
                .show(ui, |ui| {
                    TextRole::Callout
                        .text(ui.msg(label))
                        .grow(1.)
                        .color(MUTED)
                        .show(ui);
                    TextRole::Callout.text(value).weight(600).show(ui);
                });
        }
    }
}
