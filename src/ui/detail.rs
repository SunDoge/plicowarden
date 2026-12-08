use super::*;
use crate::{
    icons,
    model::{Item, Warden},
};
use plico_tree::prelude::*;
use plicowarden_sdk::{Request, service::ItemDetails};

fn kind_label(kind: &str) -> &str {
    match kind {
        "ssh-key" => "SSH key",
        "note" => "Secure note",
        "identity" => "Identity",
        "card" => "Card",
        "login" => "Login",
        other => other,
    }
}

fn mask_card_number(number: &str, brand: Option<&str>) -> String {
    let suffix = number
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    let inferred_len = match brand {
        Some("Amex" | "American Express") => 15,
        Some("Diners Club") => 14,
        _ => 16,
    };
    let len = if suffix.len() <= 4 {
        inferred_len
    } else {
        suffix.len()
    };
    let visible = suffix.chars().rev().take(4).collect::<Vec<_>>();
    let mut masked = vec!['•'; len];
    for (index, digit) in visible.into_iter().enumerate() {
        masked[len - 1 - index] = digit;
    }
    let blocks: &[usize] = match len {
        13 => &[4, 4, 5],
        14 => &[4, 6, 4],
        15 => &[4, 6, 5],
        19 => &[4, 4, 4, 4, 3],
        _ => &[4, 4, 4, 4],
    };
    let mut offset = 0;
    blocks
        .iter()
        .filter_map(|size| {
            let end = (offset + size).min(masked.len());
            let chunk = (offset < end).then(|| masked[offset..end].iter().collect::<String>());
            offset = end;
            chunk
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[component]
fn meta(ui: &mut Ui, icon_name: &str, label: &str, value: &str) {
    row()
        .width_full()
        .align(Align::Center)
        .gap(10.)
        .padding_y(4.)
        .show(ui, |ui| {
            glyph(ui, icon_name, 16., MUTED);
            column().grow(1.).show(ui, |ui| {
                text(label).font_size(13.).color(INK).show(ui);
            });
            text(value).font_size(13.).color(MUTED).show(ui);
        });
}

/// A continuous OTP ring that drains over the code's period, with the whole
/// remaining seconds in the middle. Plico paints the arc as one analytic WGSL
/// surface, so fractional DPI does not turn it into a jagged dotted wheel.
#[derive(Clone, Copy)]
pub(crate) struct Countdown {
    pub(crate) seconds: u32,
    pub(crate) fraction: f32,
    pub(crate) period: u32,
}

#[component]
pub(crate) fn totp_countdown(ui: &mut Ui, countdown: Countdown) {
    effects::totp_ring(ui, countdown);
}

fn countdown(ui: &mut Ui, remaining: f32, period: u32) -> Countdown {
    let period = period.max(1);
    if remaining > 0. {
        // Only the integer label needs a declaration. The shaders interpolate
        // the arc and bar on their own paint clock between these ticks.
        let fractional = remaining.fract();
        let wait = if fractional > 0. {
            fractional.max(0.001)
        } else {
            1.
        };
        ui.request_rebuild_at(
            ui.now()
                .saturating_add(std::time::Duration::from_secs_f32(wait)),
        );
    }
    Countdown {
        seconds: remaining.ceil() as u32,
        fraction: remaining / period as f32,
        period,
    }
}

pub(crate) fn demo_totp_remaining(ui: &mut Ui, period: u32) -> Countdown {
    let period = period.max(1);
    let elapsed = ui.now().as_secs_f64() % f64::from(period);
    countdown(ui, (f64::from(period) - elapsed) as f32, period)
}

pub(crate) fn live_totp_remaining(
    ui: &mut Ui,
    code: &plicowarden_sdk::service::TotpCode,
    received_at: std::time::Duration,
) -> Countdown {
    let elapsed = ui.now().saturating_sub(received_at).as_secs_f32();
    countdown(ui, (code.valid_for as f32 - elapsed).max(0.), code.period)
}

#[component]
fn skeleton_bone(ui: &mut Ui, shade: f32) {
    row()
        .width_full()
        .align(Align::Center)
        .gap(10.)
        .show(ui, |ui| {
            column().width(0.).grow(1.).gap(8.).show(ui, |ui| {
                column()
                    .height(15.)
                    .width_percent(72.)
                    .radius(RADIUS)
                    .background(ui.theme().with_alpha(Color::ControlPressed, shade))
                    .show(ui, |_| {});
                column()
                    .height(13.)
                    .width_percent(45.)
                    .radius(RADIUS)
                    .background(ui.theme().with_alpha(Color::ControlHover, shade))
                    .show(ui, |_| {});
            });
        });
}

impl Warden {
    #[component]
    pub(crate) fn show_detail(&mut self, ui: &mut Ui, item: &Item, compact: bool) {
        if self.authenticated {
            self.show_live_detail(ui, item);
            return;
        }
        surface()
            .position(plico::Position::Relative)
            .clip(true)
            .padding_x(24.)
            .padding_y(20.)
            .gap(16.)
            .show(ui, |ui| {
                effects::detail_brand_aura(ui, item.color);
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(16.)
                    .show(ui, |ui| {
                        brand(ui, item, 48.);
                        column()
                            .width(0.)
                            .grow(1.)
                            .min_width(0.)
                            .gap(3.)
                            .show(ui, |ui| {
                                text(&item.name).font_size(22.).weight(700).show(ui);
                                text(if item.site.is_empty() {
                                    "Personal vault"
                                } else {
                                    &item.site
                                })
                                .font_size(13.)
                                .color(MUTED)
                                .show(ui);
                            });
                        if item.favorite {
                            row()
                                .padding_x(8.)
                                .padding_y(4.)
                                .radius(RADIUS)
                                .background(Color::Literal(0xfef3c7))
                                .border(1., Color::Literal(0xfde68a))
                                .align(Align::Center)
                                .gap(5.)
                                .show(ui, |ui| {
                                    glyph(ui, "star", 13., Color::Literal(0xb45309));
                                    text("Favorite")
                                        .font_size(11.)
                                        .weight(600)
                                        .color(Color::Literal(0x92400e))
                                        .show(ui);
                                });
                        }
                    });
                hairline_divider(ui);
                if item.kind == "card" {
                    effects::payment_card_visual(
                        ui,
                        &item.name,
                        "•••• •••••• •1004",
                        "DEMO USER",
                        "08/29",
                    );
                }
                inset_card()
                    .padding_x(14.)
                    .padding_y(10.)
                    .gap(4.)
                    .show(ui, |ui| {
                        text("Username")
                            .font_size(11.)
                            .weight(600)
                            .color(MUTED)
                            .show(ui);
                        row()
                            .width_full()
                            .align(Align::Center)
                            .justify(Justify::SpaceBetween)
                            .show(ui, |ui| {
                                text(&item.user).font_size(14.).weight(500).show(ui);
                                let copied_user = effects::is_copied(
                                    ui,
                                    self.copied_feedback.as_ref(),
                                    "demo-username",
                                );
                                if effects::copy_tool(ui, "Copy username", copied_user, false) {
                                    self.mark_copied("demo-username");
                                    self.preview_notice();
                                }
                            });
                    });
                row()
                    .width_full()
                    .gap(12.)
                    .align(Align::Stretch)
                    .wrap(compact)
                    .shrink(0.)
                    .show(ui, |ui| {
                        inset_card()
                            .width(0.)
                            .grow(1.5)
                            .min_width(if compact { 220. } else { 0. })
                            .padding_x(14.)
                            .padding_y(12.)
                            .gap(8.)
                            .show(ui, |ui| {
                                row()
                                    .width_full()
                                    .align(Align::Center)
                                    .justify(Justify::SpaceBetween)
                                    .show(ui, |ui| {
                                        text("Password")
                                            .font_size(11.)
                                            .weight(600)
                                            .color(MUTED)
                                            .show(ui);
                                        if tool(
                                            ui,
                                            if self.reveal { "eye-off" } else { "eye" },
                                            if self.reveal {
                                                "Hide password"
                                            } else {
                                                "Show password"
                                            },
                                            false,
                                        ) {
                                            self.reveal = !self.reveal;
                                        }
                                    });
                                let displayed_password = if self.reveal {
                                    effects::cipher_scramble(ui, "sample-only-7X!", true)
                                } else {
                                    effects::cipher_scramble(ui, "", false);
                                    "••••••••••••••••".to_owned()
                                };
                                text(&displayed_password)
                                    .font_size(15.)
                                    .weight(600)
                                    .font_family("monospace")
                                    .show(ui);
                                effects::strength_meter(ui, 98., "Strong · unique");
                            });
                        inset_card()
                            .width(0.)
                            .grow(1.)
                            .min_width(if compact { 220. } else { 0. })
                            .padding_x(14.)
                            .padding_y(12.)
                            .gap(8.)
                            .show(ui, |ui| {
                                text("One-time code")
                                    .font_size(11.)
                                    .weight(600)
                                    .color(MUTED)
                                    .show(ui);
                                row()
                                    .width_full()
                                    .align(Align::Center)
                                    .gap(10.)
                                    .show(ui, |ui| {
                                        column().grow(1.).show(ui, |ui| {
                                            text("522 · 719")
                                                .font_size(20.)
                                                .weight(700)
                                                .font_family("monospace")
                                                .show(ui);
                                        });
                                        let countdown = demo_totp_remaining(ui, 30);
                                        totp_countdown(ui, countdown);
                                    });
                                text("Demonstration code")
                                    .font_size(11.)
                                    .color(MUTED)
                                    .show(ui);
                            });
                    });
                hairline_divider(ui);
                column().width_full().gap(8.).show(ui, |ui| {
                    text("Website")
                        .font_size(11.)
                        .weight(600)
                        .color(MUTED)
                        .show(ui);
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(10.)
                        .show(ui, |ui| {
                            glyph(ui, "external", 16., Color::Accent);
                            let site = if item.site.is_empty() {
                                "No website".into()
                            } else {
                                format!("https://{}", item.site)
                            };
                            column().width_full().grow(1.).show(ui, |ui| {
                                text(&site).font_size(13.).color(INK).show(ui);
                            });
                        });
                });
                hairline_divider(ui);
                inset_card()
                    .padding_x(14.)
                    .padding_y(8.)
                    .gap(2.)
                    .show(ui, |ui| {
                        meta(ui, "person", "Vault", "My vault");
                        row()
                            .width_full()
                            .align(Align::Center)
                            .gap(10.)
                            .padding_y(4.)
                            .show(ui, |ui| {
                                glyph(ui, "key", 16., Color::Literal(0x6366f1));
                                column().grow(1.).show(ui, |ui| {
                                    text("Passkey").font_size(13.).color(INK).show(ui);
                                });
                                if item.has_passkey {
                                    row()
                                        .padding_x(7.)
                                        .padding_y(2.)
                                        .radius(4.)
                                        .background(Color::Literal(0xeef2ff))
                                        .border(1., Color::Literal(0xc7d2fe))
                                        .show(ui, |ui| {
                                            text("1 passkey")
                                                .font_size(11.)
                                                .weight(600)
                                                .color(Color::Literal(0x4338ca))
                                                .show(ui);
                                        });
                                } else {
                                    text("Not configured").font_size(13.).color(MUTED).show(ui);
                                }
                            });
                        meta(ui, "shield", "Watchtower", "Not checked");
                    });
                hairline_divider(ui);
                column().width_full().gap(6.).show(ui, |ui| {
                    text("Notes")
                        .font_size(11.)
                        .weight(600)
                        .color(MUTED)
                        .show(ui);
                    text("Recovery codes are in the “Account recovery” note.")
                        .font_size(13.)
                        .show(ui);
                });
                hairline_divider(ui);
                column().width_full().gap(8.).show(ui, |ui| {
                    row()
                        .width_full()
                        .justify(Justify::SpaceBetween)
                        .align(Align::Center)
                        .show(ui, |ui| {
                            text("Attachments")
                                .font_size(11.)
                                .weight(600)
                                .color(MUTED)
                                .show(ui);
                            text("2 files").font_size(11.).color(MUTED).show(ui);
                        });
                    for (name, size) in [
                        ("recovery-codes.txt", "912 bytes"),
                        ("backup-2fa.pdf", "48 KB"),
                    ] {
                        ui.keyed(name, |ui| {
                            row()
                                .width_full()
                                .align(Align::Center)
                                .gap(12.)
                                .padding_x(10.)
                                .padding_y(8.)
                                .radius(RADIUS)
                                .background(Color::Control)
                                .border(1., EDGE)
                                .show(ui, |ui| {
                                    glyph(ui, "note", 18., MUTED);
                                    column().grow(1.).gap(2.).show(ui, |ui| {
                                        text(name).font_size(13.).weight(500).show(ui);
                                        text(size).font_size(11.).color(MUTED).show(ui);
                                    });
                                    if tool(ui, "eye", &format!("Preview {name}"), false) {
                                        self.preview_notice();
                                    }
                                });
                        });
                    }
                });
                self.show_item_id_section(ui, &item.id);
            });
        column().padding_x(4.).show(ui, |ui| {
            text("Sample data · no connection to Bitwarden or Vaultwarden")
                .font_size(11.)
                .color(MUTED)
                .show(ui);
        });
    }

    fn preview_notice(&mut self) {
        self.notice = "Visual preview only · these are sample values and attachments.".into();
    }

    /// Item actions live in the window header, as in Triwarden, instead of
    /// taking a row above the detail cards.
    #[component]
    pub(crate) fn show_item_actions(&mut self, ui: &mut Ui, item: &Item, editable: bool) {
        if item.deleted {
            column().max_width(90.).show(ui, |ui| {
                text("In Trash").color(MUTED).ellipsis(true).show(ui);
            });
            if button("Restore item")
                .icon(icons::get("restore"))
                .primary()
                .disabled(self.busy)
                .show(ui)
                .clicked()
            {
                self.action(&item.id, "restore");
            }
            if toolbar_tool(ui, "trash", "Delete permanently", self.busy) {
                self.ask(&item.id, "purge");
            }
            return;
        }
        if button_base("Edit item")
            .height(32.)
            .padding_x(12.)
            .gap(6.)
            .radius(RADIUS)
            .border(1., EDGE)
            .background(Color::Panel)
            .hover_background(Color::ControlHover)
            .align(Align::Center)
            .justify(Justify::Center)
            .shrink(0.)
            .disabled(self.busy || !editable)
            .show_children(ui, |ui| {
                glyph(ui, "edit", 14., INK);
                text("Edit").font_size(12.).weight(600).color(INK).show(ui);
            })
            .response
            .clicked()
        {
            self.request(Request::Edit(item.id.clone()));
        }
        row()
            .height(32.)
            .align(Align::Center)
            .gap(1.)
            .padding_x(2.)
            .radius(RADIUS)
            .background(Color::Control)
            .border(1., EDGE)
            .show(ui, |ui| {
                for (icon_name, label, active, action) in [
                    (
                        "star",
                        if item.favorite {
                            "Unfavorite"
                        } else {
                            "Favorite"
                        },
                        item.favorite,
                        "fav",
                    ),
                    ("copy", "Duplicate item", false, "clone"),
                    (
                        "archive",
                        if item.archived {
                            "Unarchive"
                        } else {
                            "Archive item"
                        },
                        item.archived,
                        "archive",
                    ),
                    ("folder", "Move to folder", false, "move"),
                    ("trash", "Move to trash", false, "trash"),
                ] {
                    if ui.keyed(action, |ui| {
                        button_base(label)
                            .width(26.)
                            .height(26.)
                            .padding(0.)
                            .radius(5.)
                            .border(0., EDGE)
                            .justify(Justify::Center)
                            .align(Align::Center)
                            .background(Color::Rgba(0))
                            .hover_background(Color::ControlHover)
                            .disabled(self.busy || !editable)
                            .tooltip(label)
                            .show_children(ui, |ui| {
                                glyph(
                                    ui,
                                    icon_name,
                                    14.,
                                    if active {
                                        Color::Literal(0xc39831)
                                    } else {
                                        MUTED
                                    },
                                );
                            })
                            .response
                            .clicked()
                    }) {
                        match action {
                            "fav" => self.action(
                                &item.id,
                                if item.favorite {
                                    "unfavorite"
                                } else {
                                    "favorite"
                                },
                            ),
                            "clone" => self.action(&item.id, "clone"),
                            "archive" => self.action(
                                &item.id,
                                if item.archived {
                                    "unarchive"
                                } else {
                                    "archive"
                                },
                            ),
                            "move" => self.open_move_dialog(vec![item.id.clone()]),
                            "trash" => self.ask(&item.id, "trash"),
                            _ => {}
                        }
                    }
                }
            });
    }

    #[component]
    fn show_live_detail(&mut self, ui: &mut Ui, item: &Item) {
        let details = self.details.take();
        let editable = details.as_ref().is_some_and(|d| d.editable);
        surface()
            .position(plico::Position::Relative)
            .clip(true)
            .padding_x(24.)
            .padding_y(20.)
            .gap(16.)
            .show(ui, |ui| {
                effects::detail_brand_aura(ui, item.color);
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(16.)
                    .wrap(true)
                    .show(ui, |ui| {
                        row()
                            .width(0.)
                            .grow(1.)
                            .min_width(200.)
                            .align(Align::Center)
                            .gap(16.)
                            .show(ui, |ui| {
                                brand(ui, item, 48.);
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(3.)
                                    .show(ui, |ui| {
                                        text(&item.name).font_size(22.).weight(700).show(ui);
                                        text(
                                            details
                                                .as_ref()
                                                .and_then(|d| d.uris.first())
                                                .map_or(kind_label(&item.kind), String::as_str),
                                        )
                                        .font_size(13.)
                                        .color(MUTED)
                                        .show(ui);
                                    });
                            });
                        let loading_visible = self.detail_ticket.is_some()
                            && self.selected != item.id
                            && self.detail_loading_started_at.is_some_and(|started| {
                                let reveal_at =
                                    started.saturating_add(std::time::Duration::from_millis(180));
                                if ui.now() < reveal_at {
                                    ui.request_rebuild_at(reveal_at);
                                    false
                                } else {
                                    true
                                }
                            });
                        if loading_visible {
                            let progress = loop_progress(
                                ui,
                                "detail-switch-progress",
                                std::time::Duration::from_millis(900),
                                plico::Easing::Linear,
                            );
                            row()
                                .shrink(0.)
                                .align(Align::Center)
                                .gap(8.)
                                .show(ui, |ui| {
                                    progress_ring_sized(
                                        ui,
                                        progress.max(0.08),
                                        20.,
                                        2.,
                                        Color::Accent,
                                        EDGE,
                                    );
                                    text("Opening…").font_size(12.).color(MUTED).show(ui);
                                });
                        } else {
                            row()
                                .shrink(0.)
                                .align(Align::Center)
                                .gap(4.)
                                .show(ui, |ui| {
                                    self.show_item_actions(ui, item, editable);
                                });
                        }
                    });
                // While details round-trip, keep the pane's shape: same-sized
                // placeholder cards pulse in place of the real fields, so switching items never
                // collapses and re-expands the layout. Screen readers get one Loading status.
                if details.is_none()
                    && self.item_confirmation.locked_details.as_deref() == Some(item.id.as_str())
                {
                    hairline_divider(ui);
                    inset_card().padding(16.).gap(8.).show(ui, |ui| {
                        text("This item is protected by your master password.")
                            .color(MUTED)
                            .show(ui);
                        if button("Confirm master password")
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                        {
                            self.require_item_confirmation(
                                Box::new(Request::Details(item.id.clone())),
                                None,
                            );
                        }
                    });
                }
                if details.is_none() && self.detail_ticket.is_some() {
                    hairline_divider(ui);
                    let pulse = loop_progress(
                        ui,
                        "detail-pulse",
                        std::time::Duration::from_millis(1200),
                        plico::Easing::EaseInOut,
                    );
                    let shade = 0.55 + 0.45 * pulse;
                    inset_card()
                        .padding_x(14.)
                        .padding_y(12.)
                        .gap(8.)
                        .show(ui, |ui| {
                            text("Loading details").font_size(12.).color(MUTED).show(ui);
                            skeleton_bone(ui, shade);
                        });
                    inset_card()
                        .padding_x(14.)
                        .padding_y(12.)
                        .gap(8.)
                        .show(ui, |ui| {
                            text("Loading fields").font_size(12.).color(MUTED).show(ui);
                            skeleton_bone(ui, shade);
                            skeleton_bone(ui, shade);
                        });
                }
                if let Some(detail) = &details {
                    hairline_divider(ui);
                    if detail.kind == "card" {
                        self.show_live_card_section(ui, item, detail);
                    }
                    self.show_live_credentials_section(ui, item, detail);
                    self.show_live_passkeys_section(ui, detail);
                    self.show_live_metadata_section(ui, item, detail);
                    if !detail.fields.is_empty() {
                        self.show_live_custom_fields(ui, detail);
                    }
                    let can_change_attachments = detail.editable && !detail.deleted;
                    if !detail.attachments.is_empty() || can_change_attachments {
                        self.show_live_attachments(ui, item, detail, can_change_attachments);
                    }
                    self.show_item_id_section(ui, &item.id);
                }
            });
        self.details = details;
        column().padding_x(4.).width_full().show(ui, |ui| {
            text(format!(
                "Auto-lock: {} minutes · no offline vault stored on this device",
                self.active_security.auto_lock_minutes
            ))
            .font_size(11.)
            .color(MUTED)
            .show(ui);
        });
    }

    #[component]
    fn show_live_card_section(&mut self, ui: &mut Ui, item: &Item, detail: &ItemDetails) {
        let display_num = detail
            .card_number
            .as_deref()
            .map(|number| {
                if self.reveal_card_number {
                    self.shown_card_number.as_deref().map_or_else(
                        || mask_card_number(number, detail.card_brand.as_deref()),
                        |s| s.to_owned(),
                    )
                } else {
                    mask_card_number(number, detail.card_brand.as_deref())
                }
            })
            .unwrap_or_else(|| "•••• •••• •••• ••••".into());
        let expiry = match (
            detail.card_exp_month.as_deref(),
            detail.card_exp_year.as_deref(),
        ) {
            (Some(m), Some(y)) => format!("{m}/{y}"),
            _ => String::new(),
        };
        row()
            .width_full()
            .gap(18.)
            .wrap(true)
            .align(Align::Stretch)
            .show(ui, |ui| {
                effects::payment_card_visual(
                    ui,
                    detail.card_brand.as_deref().unwrap_or(&detail.name),
                    &display_num,
                    detail.cardholder_name.as_deref().unwrap_or(""),
                    &expiry,
                );
                inset_card()
                    .width(0.)
                    .grow(1.)
                    .min_width(240.)
                    .min_height(216.)
                    .padding(14.)
                    .gap(6.)
                    .justify(Justify::Center)
                    .show(ui, |ui| {
                        if let Some(number) = detail.card_number.as_deref() {
                            let masked = mask_card_number(number, detail.card_brand.as_deref());
                            let full_number_is_local =
                                number.chars().filter(char::is_ascii_digit).count() > 4;
                            row()
                                .width_full()
                                .align(Align::Center)
                                .gap(6.)
                                .show(ui, |ui| {
                                    column().width(0.).grow(1.).min_width(0.).gap(2.).show(
                                        ui,
                                        |ui| {
                                            text("Card number")
                                                .font_size(11.)
                                                .weight(600)
                                                .color(MUTED)
                                                .show(ui);
                                            text(if self.reveal_card_number {
                                                self.shown_card_number
                                                    .as_deref()
                                                    .map_or(masked.as_str(), |n| n.as_str())
                                            } else {
                                                masked.as_str()
                                            })
                                            .font_size(14.)
                                            .weight(600)
                                            .font_family("monospace")
                                            .ellipsis(true)
                                            .show(ui);
                                        },
                                    );
                                    let copied_card = effects::is_copied(
                                        ui,
                                        self.copied_feedback.as_ref(),
                                        "card-number",
                                    );
                                    if effects::copy_tool(
                                        ui,
                                        "Copy card number",
                                        copied_card,
                                        self.busy,
                                    ) {
                                        self.mark_copied("card-number");
                                        if full_number_is_local {
                                            self.copy_text(zeroize::Zeroizing::new(
                                                number.to_owned(),
                                            ));
                                        } else {
                                            self.request(Request::CopyField {
                                                id: item.id.clone(),
                                                field: "cardNumber".into(),
                                            });
                                        }
                                    }
                                    let (icon_name, label) = if self.reveal_card_number {
                                        ("eye-off", "Hide card number")
                                    } else {
                                        ("eye", "Show card number")
                                    };
                                    if tool(ui, icon_name, label, self.busy) {
                                        if self.reveal_card_number {
                                            self.reveal_card_number = false;
                                            self.shown_card_number = None;
                                            ui.request_rebuild();
                                        } else if full_number_is_local {
                                            self.shown_card_number =
                                                Some(zeroize::Zeroizing::new(number.to_owned()));
                                            self.reveal_card_number = true;
                                            ui.request_rebuild();
                                        } else {
                                            self.request(Request::RevealCardNumber(
                                                item.id.clone(),
                                            ));
                                        }
                                    }
                                });
                            hairline_divider(ui);
                        }
                        if let Some(holder) = detail.cardholder_name.as_deref() {
                            meta(ui, "person", "Cardholder", holder);
                        }
                        if let Some(brand_name) = detail.card_brand.as_deref() {
                            meta(ui, "card", "Card brand", brand_name);
                        }
                        if !expiry.is_empty() {
                            meta(ui, "clock", "Expires", &expiry);
                        }
                        if detail.has_card_code {
                            meta(ui, "lock", "Security code", "Available");
                        }
                    });
            });
    }

    #[component]
    fn show_live_credentials_section(&mut self, ui: &mut Ui, item: &Item, detail: &ItemDetails) {
        if let Some(username) = detail.username.as_deref().filter(|s| !s.is_empty()) {
            inset_card()
                .padding_x(14.)
                .padding_y(10.)
                .gap(6.)
                .show(ui, |ui| {
                    text("Username")
                        .font_size(11.)
                        .weight(600)
                        .color(MUTED)
                        .show(ui);
                    text(username).font_size(14.).weight(500).show(ui);
                    if button("Copy username")
                        .icon(icons::get("copy"))
                        .ghost()
                        .disabled(self.busy)
                        .show(ui)
                        .clicked()
                    {
                        self.request(Request::CopyField {
                            id: item.id.clone(),
                            field: "username".into(),
                        });
                    }
                });
        }
        if !detail.has_password && !detail.has_totp {
            return;
        }
        row()
            .width_full()
            .gap(12.)
            .wrap(true)
            .align(Align::Stretch)
            .shrink(0.)
            .show(ui, |ui| {
                if detail.has_password {
                    inset_card()
                        .width(0.)
                        .grow(1.)
                        .min_width(230.)
                        .padding_x(14.)
                        .padding_y(12.)
                        .gap(8.)
                        .show(ui, |ui| {
                            row()
                                .width_full()
                                .justify(Justify::SpaceBetween)
                                .align(Align::Center)
                                .show(ui, |ui| {
                                    text("Password")
                                        .font_size(11.)
                                        .weight(600)
                                        .color(MUTED)
                                        .show(ui);
                                    if button(if self.reveal {
                                        "Hide password"
                                    } else {
                                        "Show password"
                                    })
                                    .icon(icons::get(if self.reveal { "eye-off" } else { "eye" }))
                                    .ghost()
                                    .disabled(self.busy)
                                    .show(ui)
                                    .clicked()
                                    {
                                        if self.reveal {
                                            self.reveal = false;
                                            self.shown_password = None;
                                        } else {
                                            self.request(Request::Reveal(item.id.clone()));
                                        }
                                    }
                                });
                            let displayed_password = if self.reveal {
                                let secret =
                                    self.shown_password.as_deref().map_or("", String::as_str);
                                effects::cipher_scramble(ui, secret, true)
                            } else {
                                effects::cipher_scramble(ui, "", false);
                                "••••••••••••".to_owned()
                            };
                            text(&displayed_password)
                                .font_size(15.)
                                .weight(600)
                                .font_family("monospace")
                                .show(ui);
                            if self.reveal
                                && let Some(secret) = self.shown_password.as_deref()
                                && !secret.is_empty()
                            {
                                let bits = effects::password_entropy_bits(secret);
                                let (label, _) = effects::strength_meta(bits);
                                effects::strength_meter(ui, bits, label);
                            }
                            if button("Copy password")
                                .icon(icons::get("copy"))
                                .ghost()
                                .disabled(self.busy)
                                .show(ui)
                                .clicked()
                            {
                                self.request(Request::CopyField {
                                    id: item.id.clone(),
                                    field: "password".into(),
                                });
                            }
                        });
                }
                if detail.has_totp {
                    inset_card()
                        .width(0.)
                        .grow(1.)
                        .min_width(230.)
                        .padding_x(14.)
                        .padding_y(12.)
                        .gap(8.)
                        .show(ui, |ui| {
                            text("One-time code")
                                .font_size(11.)
                                .weight(600)
                                .color(MUTED)
                                .show(ui);
                            row()
                                .width_full()
                                .align(Align::Center)
                                .gap(10.)
                                .show(ui, |ui| {
                                    column().grow(1.).show(ui, |ui| {
                                        text(
                                            self.code
                                                .as_ref()
                                                .map_or("— — — — — —", |c| {
                                                    c.code.as_str()
                                                }),
                                        )
                                        .font_size(20.)
                                        .weight(700)
                                        .font_family("monospace")
                                        .show(ui);
                                    });
                                    if let (Some(code), Some(received_at)) =
                                        (&self.code, self.code_received_at)
                                    {
                                        let countdown = live_totp_remaining(ui, code, received_at);
                                        totp_countdown(ui, countdown);
                                    }
                                });
                            row().width_full().gap(8.).wrap(true).show(ui, |ui| {
                                if button("Generate current code")
                                    .icon(icons::get("clock"))
                                    .ghost()
                                    .disabled(self.busy)
                                    .show(ui)
                                    .clicked()
                                {
                                    self.request(Request::Totp(item.id.clone()));
                                }
                                let current = self.code.as_ref().map(|code| code.code.clone());
                                if button("Copy code")
                                    .icon(icons::get("copy"))
                                    .ghost()
                                    .disabled(self.busy || current.is_none())
                                    .show(ui)
                                    .clicked()
                                    && let Some(code) = current
                                {
                                    self.copy_text(zeroize::Zeroizing::new(code));
                                }
                            });
                        });
                }
            });
    }

    #[component]
    fn show_live_passkeys_section(&self, ui: &mut Ui, detail: &ItemDetails) {
        if detail.passkeys.is_empty() {
            return;
        }
        hairline_divider(ui);
        column().width_full().gap(10.).show(ui, |ui| {
            text(format!("Passkeys · {}", detail.passkeys.len()))
                .font_size(11.)
                .weight(600)
                .color(MUTED)
                .show(ui);
            for (index, passkey) in detail.passkeys.iter().enumerate() {
                ui.keyed(index as u64, |ui| {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(10.)
                        .padding_x(10.)
                        .padding_y(8.)
                        .radius(RADIUS)
                        .background(Color::Control)
                        .border(1., EDGE)
                        .show(ui, |ui| {
                            glyph(ui, "key", 16., Color::Accent);
                            column()
                                .width(0.)
                                .grow(1.)
                                .min_width(0.)
                                .gap(2.)
                                .show(ui, |ui| {
                                    text(passkey.rp_name.as_deref().unwrap_or(&passkey.rp_id))
                                        .font_size(13.)
                                        .weight(600)
                                        .ellipsis(true)
                                        .show(ui);
                                    let account = passkey
                                        .user_display_name
                                        .as_deref()
                                        .or(passkey.user_name.as_deref())
                                        .unwrap_or("Account name unavailable");
                                    text(account)
                                        .font_size(12.)
                                        .color(MUTED)
                                        .ellipsis(true)
                                        .show(ui);
                                });
                            text(relative_time(unix_seconds(), passkey.created_at))
                                .font_size(11.)
                                .color(MUTED)
                                .show(ui);
                        });
                });
            }
        });
    }

    #[component]
    fn show_live_metadata_section(&mut self, ui: &mut Ui, item: &Item, detail: &ItemDetails) {
        hairline_divider(ui);
        column().width_full().gap(8.).show(ui, |ui| {
            for (index, uri) in detail.uris.iter().enumerate() {
                ui.keyed(index as u64, |ui| {
                    text("Website").font_size(12.).color(MUTED).show(ui);
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(8.)
                        .show(ui, |ui| {
                            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                text(uri).ellipsis(true).show(ui);
                            });
                            if tool(ui, "copy", "Copy website", self.busy) {
                                self.copy_text(zeroize::Zeroizing::new(uri.clone()));
                            }
                        });
                });
            }
            meta(ui, "person", "Vault", &self.account_email);
            if let Some(folder) = detail
                .folder_id
                .as_deref()
                .and_then(|id| self.folders.iter().find(|folder| folder.id == id))
            {
                let path = folder
                    .name
                    .split('/')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" › ");
                meta(ui, "folder", "Folder", &path);
            }
            for (label, value) in [
                ("Title", detail.identity_title.as_deref()),
                ("First name", detail.first_name.as_deref()),
                ("Middle name", detail.middle_name.as_deref()),
                ("Last name", detail.last_name.as_deref()),
                ("Email", detail.email.as_deref()),
                ("Phone", detail.phone.as_deref()),
            ] {
                if let Some(value) = value {
                    ui.keyed(label, |ui| meta(ui, "person", label, value));
                }
            }
            if detail.kind == "ssh-key" {
                if let Some(public_key) = detail.ssh_public_key.as_deref() {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(8.)
                        .show(ui, |ui| {
                            column().grow(1.).show(ui, |ui| {
                                text("Public key").font_size(12.).color(MUTED).show(ui);
                            });
                            if tool(ui, "copy", "Copy public key", self.busy) {
                                self.copy_text(zeroize::Zeroizing::new(public_key.to_owned()));
                            }
                        });
                    text(public_key)
                        .font_size(12.)
                        .font_family("monospace")
                        .show(ui);
                }
                if let Some(fingerprint) = detail.ssh_fingerprint.as_deref() {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(10.)
                        .padding_y(4.)
                        .show(ui, |ui| {
                            glyph(ui, "key", 16., MUTED);
                            column().grow(1.).show(ui, |ui| {
                                text("Fingerprint").show(ui);
                            });
                            text(fingerprint)
                                .font_size(12.)
                                .font_family("monospace")
                                .color(MUTED)
                                .show(ui);
                            if tool(ui, "copy", "Copy fingerprint", self.busy) {
                                self.copy_text(zeroize::Zeroizing::new(fingerprint.to_owned()));
                            }
                        });
                }
                if detail.has_private_key {
                    meta(ui, "lock", "Private key", "Available");
                }
            }
            if detail.kind == "identity" {
                let address = [
                    detail.address1.as_deref(),
                    detail.address2.as_deref(),
                    detail.address3.as_deref(),
                ]
                .into_iter()
                .flatten()
                .filter(|line| !line.trim().is_empty())
                .collect::<Vec<_>>()
                .join(", ");
                for (label, value) in [
                    ("Company", detail.company.as_deref()),
                    (
                        "Address",
                        Some(address.as_str()).filter(|value| !value.is_empty()),
                    ),
                    ("City", detail.city.as_deref()),
                    ("State", detail.state.as_deref()),
                    ("Postal code", detail.postal_code.as_deref()),
                    ("Country", detail.country.as_deref()),
                ] {
                    if let Some(value) = value {
                        ui.keyed(label, |ui| meta(ui, "person", label, value));
                    }
                }
                for (label, present) in [
                    ("SSN", detail.has_ssn),
                    ("Passport number", detail.has_passport_number),
                    ("License number", detail.has_license_number),
                ] {
                    if present {
                        ui.keyed(label, |ui| meta(ui, "lock", label, "Available"));
                    }
                }
            }
            if !detail.password_history.is_empty() {
                text(format!(
                    "{} previous passwords retained",
                    detail.password_history.len()
                ))
                .color(MUTED)
                .show(ui);
                if button(if self.reveal_history {
                    "Hide password history"
                } else {
                    "Show password history"
                })
                .icon(icons::get("clock"))
                .ghost()
                .disabled(self.busy)
                .show(ui)
                .clicked()
                {
                    if self.reveal_history {
                        self.reveal_history = false;
                        self.history_ticket = None;
                        ui.request_rebuild();
                        self.previous_passwords.clear();
                    } else {
                        self.request(Request::PasswordHistory(item.id.clone()));
                        self.history_ticket = self.pending;
                    }
                }
                if self.reveal_history {
                    for index in 0..self.previous_passwords.len() {
                        ui.keyed(index as u64, |ui| {
                            text(format!(
                                "Previous password {} · last used {}",
                                index + 1,
                                relative_time(unix_seconds(), self.previous_passwords[index].0)
                            ))
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                            text(self.previous_passwords[index].1.as_str()).show(ui);
                            let value = self.previous_passwords[index].1.clone();
                            if button("Copy previous password")
                                .icon(icons::get("copy"))
                                .ghost()
                                .disabled(self.busy)
                                .show(ui)
                                .clicked()
                            {
                                self.copy_text(value);
                            }
                        });
                    }
                }
            }
            if let Some(notes) = detail.notes.as_deref().filter(|s| !s.is_empty()) {
                hairline_divider(ui);
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        column().grow(1.).show(ui, |ui| {
                            text("Notes")
                                .font_size(11.)
                                .weight(600)
                                .color(MUTED)
                                .show(ui);
                        });
                        if tool(ui, "copy", "Copy notes", self.busy) {
                            self.copy_text(zeroize::Zeroizing::new(notes.to_owned()));
                        }
                    });
                text(notes).font_size(13.).show(ui);
            }
        });
    }

    #[component]
    fn show_live_custom_fields(&mut self, ui: &mut Ui, detail: &ItemDetails) {
        hairline_divider(ui);
        column().width_full().gap(10.).show(ui, |ui| {
            text("Custom fields")
                .font_size(11.)
                .weight(600)
                .color(MUTED)
                .show(ui);
            for (index, field) in detail.fields.iter().cloned().enumerate() {
                ui.keyed(index as u64, |ui| {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(8.)
                        .show(ui, |ui| {
                            column()
                                .width(0.)
                                .grow(1.)
                                .min_width(0.)
                                .gap(3.)
                                .show(ui, |ui| {
                                    text(field.name.as_deref().unwrap_or("Custom field"))
                                        .font_size(12.)
                                        .color(MUTED)
                                        .ellipsis(true)
                                        .show(ui);
                                    let value = if field.hidden {
                                        "••••••••••••".to_owned()
                                    } else if field.boolean {
                                        field
                                            .value
                                            .as_deref()
                                            .map(|v| if v == "true" { "Yes" } else { "No" })
                                            .unwrap_or("No")
                                            .to_owned()
                                    } else {
                                        field.value.clone().unwrap_or_default()
                                    };
                                    text(&value).font_size(14.).ellipsis(true).show(ui);
                                });
                            if !field.hidden
                                && !field.boolean
                                && let Some(value) = field.value.as_deref()
                                && tool(
                                    ui,
                                    "copy",
                                    &format!(
                                        "Copy {}",
                                        field.name.as_deref().unwrap_or("custom field")
                                    ),
                                    self.busy,
                                )
                            {
                                self.copy_text(zeroize::Zeroizing::new(value.to_owned()));
                            }
                        });
                });
            }
        });
    }

    #[component]
    fn show_live_attachments(
        &mut self,
        ui: &mut Ui,
        item: &Item,
        detail: &ItemDetails,
        can_change: bool,
    ) {
        hairline_divider(ui);
        column().width_full().gap(8.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(8.)
                .show(ui, |ui| {
                    column().grow(1.).show(ui, |ui| {
                        text("Attachments")
                            .font_size(11.)
                            .weight(600)
                            .color(MUTED)
                            .show(ui);
                    });
                    if can_change
                        && button("Add file…")
                            .ghost()
                            .disabled(self.busy || self.transfer_dialog)
                            .show(ui)
                            .clicked()
                    {
                        self.begin_attachment_transfer(
                            crate::transfer::TransferIntent::UploadAttachment {
                                id: item.id.clone(),
                            },
                        );
                    }
                });
            for attachment in &detail.attachments {
                ui.keyed(crate::model::business_key(&attachment.id), |ui| {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(8.)
                        .padding_x(10.)
                        .padding_y(8.)
                        .radius(RADIUS)
                        .background(Color::Control)
                        .border(1., EDGE)
                        .show(ui, |ui| {
                            glyph(ui, "file", 16., MUTED);
                            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                text(&attachment.name).ellipsis(true).show(ui);
                                if let Some(size) = &attachment.size {
                                    text(size).font_size(11.).color(MUTED).show(ui);
                                }
                            });
                            if button("Download…")
                                .aria_label(format!("Download {}", attachment.name))
                                .ghost()
                                .disabled(self.busy || self.transfer_dialog)
                                .show(ui)
                                .clicked()
                            {
                                self.begin_attachment_transfer(
                                    crate::transfer::TransferIntent::DownloadAttachment {
                                        id: item.id.clone(),
                                        attachment: attachment.id.clone(),
                                        filename: attachment.name.clone(),
                                    },
                                );
                            }
                            if can_change && tool(ui, "trash", "Delete attachment", self.busy) {
                                self.confirm_action = None;
                                self.attachment_delete = Some((
                                    item.id.clone(),
                                    attachment.id.clone(),
                                    attachment.name.clone(),
                                ));
                                self.confirm_modal_open = true;
                            }
                        });
                });
            }
        });
    }

    #[component]
    fn show_item_id_section(&mut self, ui: &mut Ui, id: &str) {
        hairline_divider(ui);
        column().width_full().gap(8.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    text("Item ID")
                        .font_size(11.)
                        .weight(600)
                        .color(MUTED)
                        .show(ui);
                    let label = if self.show_item_id { "Hide" } else { "Show" };
                    let aria = if self.show_item_id {
                        "Hide item ID"
                    } else {
                        "Show item ID"
                    };
                    if button_base(aria)
                        .height(22.)
                        .padding_x(8.)
                        .radius(6.)
                        .border(0., EDGE)
                        .background(Color::Rgba(0))
                        .hover_background(Color::ControlHover)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .shrink(0.)
                        .show_children(ui, |ui| {
                            text(label).font_size(11.).weight(600).color(MUTED).show(ui);
                        })
                        .response
                        .clicked()
                    {
                        self.show_item_id = !self.show_item_id;
                        ui.request_rebuild();
                    }
                });
            if self.show_item_id {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(8.)
                    .padding_x(10.)
                    .padding_y(7.)
                    .radius(RADIUS)
                    .background(Color::Control)
                    .border(1., EDGE)
                    .show(ui, |ui| {
                        column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                            text(id)
                                .font_size(12.)
                                .font_family("monospace")
                                .color(INK)
                                .ellipsis(true)
                                .show(ui);
                        });
                        let copied_id =
                            effects::is_copied(ui, self.copied_feedback.as_ref(), "item-id");
                        if effects::copy_tool(ui, "Copy item ID", copied_id, self.busy) {
                            self.mark_copied("item-id");
                            self.copy_item_id(id);
                        }
                    });
            }
        });
    }

    pub fn action(&mut self, id: &str, action: &str) {
        self.request(Request::Action {
            id: id.into(),
            action: action.into(),
        });
    }

    pub fn ask(&mut self, id: &str, action: &str) {
        self.confirm_action = Some((id.into(), action.into()));
        self.confirm_modal_open = true;
    }
}
