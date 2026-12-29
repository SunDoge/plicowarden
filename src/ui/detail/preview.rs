use super::*;

impl DetailPane<'_> {
    #[rustfmt::skip]
    #[component]
    pub(super) fn preview(&mut self, ui: &mut Ui, item: &Item, compact: bool) -> Option<Action> {
        let tr = ui.translator();
        let mut action = None;

        vault_style::page(ui, compact).clip(true).show(ui, |ui| {
            detail_heading(ui, compact).show(ui, |ui| {
                let subtitle = if item.site.is_empty() { tr("Personal vault") } else { &item.site };
                detail_identity(ui, item, subtitle, false);
                if item.favorite {
                    favorite_badge(ui);
                }
            });
            hairline_divider(ui);
            if item.kind == "card" {
                effects::payment_card_visual(ui, &item.name, "•••• •••••• •1004", "DEMO USER", "08/29");
            }

            if preview_credentials(ui, item, &mut self.revealed.reveal, self.feedback) {
                action = Some(Action::PreviewUsername);
            }
            website(ui, item);
            preview_metadata(ui, item, self.health);
            column().width_full().gap(6.).show(ui, |ui| {
                TextRole::Section.text(tr("Notes")).color(MUTED).show(ui);
                TextRole::Body.text(tr("Recovery codes are in the “Account recovery” note.")).show(ui);
            });
            hairline_divider(ui);
            if preview_attachments(ui) {
                action = Some(Action::PreviewAttachment);
            }
            if fields::item_id(ui, &item.id, self.visible, self.feedback, self.busy) {
                action = Some(Action::CopyId);
            }
            TextRole::Callout.text(tr("Sample data · no connection to Bitwarden or Vaultwarden")).color(MUTED).show(ui);
        });
        action
    }
}

#[rustfmt::skip]
#[component]
fn preview_credentials(ui: &mut Ui, item: &Item, reveal: &mut bool, feedback: Feedback) -> bool {
    let mut copy = false;

    credentials_card(ui).show(ui, |ui| {
        row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
            username_field(ui, &item.user);
            let copied_user = effects::is_copied(ui, feedback, "demo-username");
            if effects::copy_tool(ui, "Copy username", copied_user, false) {
                copy = true;
            }
        });
        hairline_divider(ui);

        preview_password(ui, reveal);
        hairline_divider(ui);
        preview_code(ui);
    });
    copy
}

#[rustfmt::skip]
#[component]
fn preview_metadata(ui: &mut Ui, item: &Item, health: &health::HealthPage) {
    let tr = ui.translator();
    plico_ui::group().padding_x(14.).padding_y(8.).gap(2.).show(ui, |ui| {
        meta(ui, "person", "Vault", tr("My vault"));
        row().width_full().align(Align::Center).gap(10.).padding_y(4.).show(ui, |ui| {
            glyph(ui, "key", 16., Color::Literal(0x6366f1));
            column().grow(1.).show(ui, |ui| {
                TextRole::Body.text(tr("Passkey")).color(INK).show(ui);
            });
            if item.has_passkey {
                row().padding_x(7.).padding_y(2.).radius(4.).background(ui.theme().subtle(Color::Accent))
                    .border(1., ui.theme().subtle_border(Color::Accent)).show(ui, |ui| {
                        TextRole::Section.text(tr("1 passkey")).color(Color::Accent).show(ui);
                    });
            } else {
                TextRole::Body.text(tr("Not configured")).color(MUTED).show(ui);
            }
        });
        health.show_findings(ui, &item.id);
    });
}

#[rustfmt::skip]
#[component]
fn preview_attachments(ui: &mut Ui) -> bool {
    let tr = ui.translator();
    let mut preview = false;

    column().width_full().gap(8.).show(ui, |ui| {
        row().width_full().justify(Justify::SpaceBetween).align(Align::Center).show(ui, |ui| {
            TextRole::Section.text(tr("Attachments")).color(MUTED).show(ui);
            TextRole::Callout.text(tr("2 files")).color(MUTED).show(ui);
        });
        for (name, size) in [
            ("recovery-codes.txt", "912 bytes"),
            ("backup-2fa.pdf", "48 KB"),
        ] {
            ui.keyed(name, |ui| {
                attachment_row().show(ui, |ui| {
                    glyph(ui, "note", 18., MUTED);
                    column().grow(1.).gap(2.).show(ui, |ui| {
                        TextRole::Body.text(name).weight(500).show(ui);
                        TextRole::Callout.text(size).color(MUTED).show(ui);
                    });
                    if tool(ui, "eye", &format!("Preview {name}"), false) {
                        preview = true;
                    }
                });
            });
        }
    });
    preview
}

#[rustfmt::skip]
#[component]
fn favorite_badge(ui: &mut Ui) {
    let tr = ui.translator();
    let amber = if ui.theme().is_dark() { Color::Literal(0xffcb74) } else { Color::Literal(0xb45309) };
    row().padding_x(8.).padding_y(4.).radius(RADIUS).background(ui.theme().subtle(amber))
        .border(1., ui.theme().subtle_border(amber)).align(Align::Center).gap(5.).show(ui, |ui| {
            glyph(ui, "star", 13., amber);
            TextRole::Section.text(tr("Favorite")).color(amber).show(ui);
        });
}

#[rustfmt::skip]
#[component]
fn website(ui: &mut Ui, item: &Item) {
    let tr = ui.translator();
    column().width_full().gap(8.).show(ui, |ui| {
        TextRole::Section.text(tr("Website")).color(MUTED).show(ui);
        row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
            glyph(ui, "external", 16., Color::Accent);
            let site = if item.site.is_empty() {
                tr("No website").into()
            } else {
                format!("https://{}", item.site)
            };
            column().width_full().grow(1.).show(ui, |ui| {
                TextRole::Body.text(&site).color(INK).show(ui);
            });
        });
    });
}

#[rustfmt::skip]
#[component]
fn preview_password(ui: &mut Ui, reveal: &mut bool) {
    let tr = ui.translator();
    column().width_full().shrink(0.).gap(8.).show(ui, |ui| {
        row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            TextRole::Section.text(tr("Password")).color(MUTED).show(ui);
            if tool(ui, if *reveal { "eye-off" } else { "eye" },
                if *reveal { "Hide password" } else { "Show password" }, false) {
                *reveal = !*reveal;
            }
        });
        let displayed_password = if *reveal {
            effects::cipher_scramble(ui, "sample-only-7X!", true)
        } else {
            effects::cipher_scramble(ui, "", false);
            "••••••••••••••••".to_owned()
        };
        TextRole::Title2.emphasized().text(&displayed_password).font_family("monospace").show(ui);
        effects::strength_meter(ui, 98., "Strong · unique");
    });
}

#[rustfmt::skip]
#[component]
fn preview_code(ui: &mut Ui) {
    let tr = ui.translator();
    column().width_full().shrink(0.).gap(8.).show(ui, |ui| {
        TextRole::Section.text(tr("One-time code")).color(MUTED).show(ui);
        row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
            column().grow(1.).show(ui, |ui| {
                TextRole::Title1.text("522 · 719").color(Color::Accent).weight(700).font_family("monospace")
                    .show(ui);
            });
            let countdown = demo_totp_remaining(ui, 30);
            totp_countdown(ui, countdown);
        });
        TextRole::Callout.text(tr("Demonstration code")).color(MUTED).show(ui);
    });
}
