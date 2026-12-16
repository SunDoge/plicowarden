use super::detail::{Countdown, demo_totp_remaining, live_totp_remaining, totp_countdown};
use super::*;
use crate::model::{Item, Warden};
use plico_tree::prelude::*;

fn format_totp_code(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.len() == 6 {
        format!("{} · {}", &digits[..3], &digits[3..])
    } else if digits.len() == 8 {
        format!("{} · {}", &digits[..4], &digits[4..])
    } else {
        digits
    }
}

fn demo_totp_code(id: &str) -> &'static str {
    match id {
        "github" => "522719",
        "amazon" => "841204",
        "airbnb" => "390618",
        "linear" => "714932",
        "figma" => "165480",
        _ => "408215",
    }
}

#[component]
fn totp_code_row(
    ui: &mut Ui,
    item_name: &str,
    formatted: &str,
    countdown: Countdown,
    copied: bool,
) -> bool {
    let mut copy_clicked = false;
    row()
        .grow(1.)
        .align(Align::Center)
        .font_size(22.)
        .show(ui, |ui| {
            numeric_text(formatted, false).show(ui);
        });
    totp_countdown(ui, countdown);
    if button_base(format!("Copy code for {item_name}"))
        .height(32.)
        .padding_x(11.)
        .gap(5.)
        .radius(RADIUS)
        .border(
            1.,
            if copied {
                Color::Literal(0x86efac)
            } else {
                EDGE
            },
        )
        .background(if copied {
            Color::Literal(0xdcfce7)
        } else {
            Color::Panel
        })
        .hover_background(if copied {
            Color::Literal(0xdcfce7)
        } else {
            Color::ControlHover
        })
        .align(Align::Center)
        .justify(Justify::Center)
        .shrink(0.)
        .show_children(ui, |ui| {
            glyph_transition(
                ui,
                if copied { "check" } else { "copy" },
                13.,
                if copied { Color::Success } else { MUTED },
            );
            text(if copied {
                ui.msg("Copied")
            } else {
                ui.msg("Copy")
            })
            .font_size(12.)
            .weight(600)
            .color(if copied { Color::Success } else { INK })
            .show(ui);
        })
        .response
        .clicked()
    {
        copy_clicked = true;
    }
    copy_clicked
}

impl Warden {
    #[component]
    pub(super) fn show_totp(&mut self, ui: &mut Ui) {
        let query = self.totp_query.trim().to_lowercase();
        let mut all_totp: Vec<Item> = self
            .items
            .iter()
            .filter(|item| !item.deleted && !item.archived && item.has_totp)
            .cloned()
            .collect();
        all_totp.sort_by_key(|a| a.name.to_lowercase());
        let filtered: Vec<Item> = all_totp
            .iter()
            .filter(|item| {
                query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || item.user.to_lowercase().contains(&query)
                    || item.site.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        let mut copy_code: Option<(String, String)> = None;
        let mut copy_demo: Option<String> = None;
        let mut open_item: Option<String> = None;
        let mut copy_id: Option<String> = None;
        let mut refresh_item: Option<String> = None;

        surface()
            .padding_x(24.)
            .padding_y(20.)
            .gap(16.)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(14.)
                    .wrap(true)
                    .show(ui, |ui| {
                        row()
                            .width(0.)
                            .grow(1.)
                            .min_width(220.)
                            .align(Align::Center)
                            .gap(12.)
                            .show(ui, |ui| {
                                column()
                                    .width(40.)
                                    .height(40.)
                                    .shrink(0.)
                                    .radius(10.)
                                    .corner_smoothing(1.)
                                    .background(Color::Literal(0xe0f2fe))
                                    .border(1., Color::Literal(0xbae6fd))
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .show(ui, |ui| {
                                        glyph(ui, "clock", 20., Color::Literal(0x0284c7));
                                    });
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(2.)
                                    .show(ui, |ui| {
                                        row().align(Align::Center).gap(8.).show(ui, |ui| {
                                            text(ui.msg("One-time Codes"))
                                                .font_size(20.)
                                                .weight(700)
                                                .color(INK)
                                                .show(ui);
                                            row()
                                                .padding_x(7.)
                                                .padding_y(2.)
                                                .radius(4.)
                                                .background(Color::Control)
                                                .border(1., EDGE)
                                                .show(ui, |ui| {
                                                    let count = all_totp.len();
                                                    text(format!(
                                                        "{count} {}",
                                                        if count == 1 { "code" } else { "codes" }
                                                    ))
                                                    .font_size(11.)
                                                    .weight(600)
                                                    .color(MUTED)
                                                    .show(ui);
                                                });
                                        });
                                        text(if self.authenticated {
                                            ui.msg("Live verification codes generated locally on this device.")
                                        } else {
                                            "Demonstration verification codes · sign in to view your vault codes."
                                        })
                                        .font_size(12.)
                                        .color(MUTED)
                                        .show(ui);
                                    });
                            });
                        column().width(240.).shrink(0.).show(ui, |ui| {
                            search_field(ui.msg("Filter one-time codes"), &mut self.totp_query)
                                .placeholder(ui.msg("Filter codes…"))
                                .show(ui);
                        });
                    });
                let bar_countdown = if self.authenticated {
                    if let Some((code, received_at)) = self.totp_codes.values().next() {
                        live_totp_remaining(ui, code, *received_at)
                    } else {
                        demo_totp_remaining(ui, 30)
                    }
                } else {
                    demo_totp_remaining(ui, 30)
                };
                effects::totp_wave_bar(ui, bar_countdown);

                if filtered.is_empty() {
                    column()
                        .width_full()
                        .padding_y(40.)
                        .align(Align::Center)
                        .gap(10.)
                        .show(ui, |ui| {
                            column()
                                .width(44.)
                                .height(44.)
                                .radius(22.)
                                .background(Color::Control)
                                .border(1., EDGE)
                                .align(Align::Center)
                                .justify(Justify::Center)
                                .show(ui, |ui| {
                                    glyph(ui, "clock", 18., MUTED);
                                });
                            text(if query.is_empty() {
                                ui.msg("No one-time codes yet")
                            } else {
                                ui.msg("No matching codes")
                            })
                            .font_size(14.)
                            .weight(600)
                            .color(INK)
                            .show(ui);
                            text(if query.is_empty() {
                                "Add an authenticator key to any login item to see live codes here."
                            } else {
                                ui.msg("Try a different keyword or clear the search filter.")
                            })
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                            if !query.is_empty()
                                && button(ui.msg("Clear filter"))
                                    .height(28.)
                                    .radius(RADIUS)
                                    .background(Color::Control)
                                    .border(1., EDGE)
                                    .show(ui)
                                    .clicked()
                            {
                                self.totp_query.clear();
                                ui.request_rebuild();
                            }
                        });
                } else {
                    let viewport = ui.viewport_width();
                    let sidebar_used = if viewport < 640. || !self.sidebar {
                        0.
                    } else if viewport < 1120. {
                        220. + 8.
                    } else {
                        260. + 8.
                    };
                    let available = (viewport - sidebar_used - 64.).max(260.);
                    let cols = (((available + 12.) / (280. + 12.)).floor() as usize).clamp(1, 4);
                    column().width_full().gap(12.).show(ui, |ui| {
                        for (row_idx, chunk) in filtered.chunks(cols).enumerate() {
                            row()
                                .key(row_idx as u64)
                                .width_full()
                                .gap(12.)
                                .align(Align::Stretch)
                                .show(ui, |ui| {
                                    for item in chunk {
                                        ui.keyed(crate::model::business_key(&item.id), |ui| {
                                            let has_live_code = self
                                                .totp_codes
                                                .get(&item.id)
                                                .map(|(c, _)| c.code.clone());
                                            let mut items = vec![
                                                MenuItem::new("copy", "Copy verification code")
                                                    .disabled(
                                                        self.authenticated
                                                            && has_live_code.is_none(),
                                                    ),
                                                MenuItem::new("open", "Open item"),
                                                MenuItem::new("copy-id", "Copy item ID"),
                                            ];
                                            if self.authenticated {
                                                items.push(MenuItem::separator());
                                                items.push(MenuItem::new(
                                                    "refresh",
                                                    "Refresh code",
                                                ));
                                            }
                                            let (_, choice) = context_menu(&item.name)
                                                .focusable(false)
                                                .show(
                                                    ui,
                                                    inset_card()
                                                        .width(0.)
                                                        .grow(1.)
                                                        .min_width(0.)
                                                        .padding(14.)
                                                        .gap(12.),
                                                    &items,
                                                    |ui| {
                                                        row()
                                                            .width_full()
                                                            .align(Align::Center)
                                                            .gap(10.)
                                                            .show(ui, |ui| {
                                                                brand(ui, item, 36.);
                                                                column()
                                                                    .width(0.)
                                                                    .grow(1.)
                                                                    .min_width(0.)
                                                                    .gap(2.)
                                                                    .show(ui, |ui| {
                                                                        text(&item.name)
                                                                            .font_size(14.)
                                                                            .weight(650)
                                                                            .color(INK)
                                                                            .ellipsis(true)
                                                                            .show(ui);
                                                                        text(&item.user)
                                                                            .font_size(12.)
                                                                            .color(MUTED)
                                                                            .ellipsis(true)
                                                                            .show(ui);
                                                                    });
                                                                if button_base(format!(
                                                                    "Open {}",
                                                                    item.name
                                                                ))
                                                                .height(24.)
                                                                .padding_x(8.)
                                                                .radius(6.)
                                                                .border(0., EDGE)
                                                                .background(Color::Rgba(0))
                                                                .hover_background(
                                                                    Color::ControlHover,
                                                                )
                                                                .align(Align::Center)
                                                                .justify(Justify::Center)
                                                                .shrink(0.)
                                                                .show_children(ui, |ui| {
                                                                    text(ui.msg("Open"))
                                                                        .font_size(11.)
                                                                        .weight(600)
                                                                        .color(MUTED)
                                                                        .show(ui);
                                                                })
                                                                .response
                                                                .clicked()
                                                                {
                                                                    open_item =
                                                                        Some(item.id.clone());
                                                                }
                                                            });
                                                        hairline_divider(ui);
                                                        row()
                                                            .width_full()
                                                            .align(Align::Center)
                                                            .gap(10.)
                                                            .show(ui, |ui| {
                                                                let copy_key =
                                                                    format!("totp:{}", item.id);
                                                                if self.authenticated {
                                                                    if let Some((
                                                                        code,
                                                                        received_at,
                                                                    )) = self
                                                                        .totp_codes
                                                                        .get(&item.id)
                                                                    {
                                                                        let formatted =
                                                                            format_totp_code(
                                                                                &code.code,
                                                                            );
                                                                        let countdown =
                                                                            live_totp_remaining(
                                                                                ui,
                                                                                code,
                                                                                *received_at,
                                                                            );
                                                                        let copied =
                                                                            effects::is_copied(
                                                                                ui,
                                                                                self.copied_feedback
                                                                                    .as_ref(),
                                                                                &copy_key,
                                                                            );
                                                                        if totp_code_row(
                                                                            ui,
                                                                            &item.name,
                                                                            &formatted,
                                                                            countdown,
                                                                            copied,
                                                                        ) {
                                                                            copy_code = Some((
                                                                                item.id.clone(),
                                                                                code.code.clone(),
                                                                            ));
                                                                        }
                                                                    } else {
                                                                        column()
                                                                            .grow(1.)
                                                                            .show(ui, |ui| {
                                                                                text("— — — · — — —")
                                                                                    .font_size(18.)
                                                                                    .weight(600)
                                                                                    .font_family(
                                                                                        "monospace",
                                                                                    )
                                                                                    .color(MUTED)
                                                                                    .show(ui);
                                                                            });
                                                                        if button_base(format!(
                                                                            "Load code for {}",
                                                                            item.name
                                                                        ))
                                                                        .height(28.)
                                                                        .padding_x(10.)
                                                                        .gap(5.)
                                                                        .radius(RADIUS)
                                                                        .border(1., EDGE)
                                                                        .background(Color::Panel)
                                                                        .hover_background(
                                                                            Color::ControlHover,
                                                                        )
                                                                        .align(Align::Center)
                                                                        .justify(Justify::Center)
                                                                        .shrink(0.)
                                                                        .show_children(ui, |ui| {
                                                                            glyph(
                                                                                ui, "sync", 13.,
                                                                                MUTED,
                                                                            );
                                                                            text(ui.msg("Load"))
                                                                                .font_size(12.)
                                                                                .weight(600)
                                                                                .color(INK)
                                                                                .show(ui);
                                                                        })
                                                                        .response
                                                                        .clicked()
                                                                        {
                                                                            refresh_item = Some(
                                                                                item.id.clone(),
                                                                            );
                                                                        }
                                                                    }
                                                                } else {
                                                                    let raw =
                                                                        demo_totp_code(&item.id);
                                                                    let formatted =
                                                                        format_totp_code(raw);
                                                                    let countdown =
                                                                        demo_totp_remaining(ui, 30);
                                                                    let copied = effects::is_copied(
                                                                        ui,
                                                                        self.copied_feedback
                                                                            .as_ref(),
                                                                        &copy_key,
                                                                    );
                                                                    if totp_code_row(
                                                                        ui,
                                                                        &item.name,
                                                                        &formatted,
                                                                        countdown,
                                                                        copied,
                                                                    ) {
                                                                        copy_demo =
                                                                            Some(item.id.clone());
                                                                    }
                                                                }
                                                            });
                                                    },
                                                );
                                            if let Some(choice) = choice {
                                                match choice {
                                                    "copy" => {
                                                        if let Some(code) = has_live_code.clone() {
                                                            copy_code =
                                                                Some((item.id.clone(), code));
                                                        } else if !self.authenticated {
                                                            copy_demo = Some(item.id.clone());
                                                        }
                                                    }
                                                    "open" => open_item = Some(item.id.clone()),
                                                    "copy-id" => copy_id = Some(item.id.clone()),
                                                    "refresh" => {
                                                        refresh_item = Some(item.id.clone())
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        });
                                    }
                                    for spacer_idx in chunk.len()..cols {
                                        column()
                                            .key(spacer_idx)
                                            .width(0.)
                                            .grow(1.)
                                            .min_width(0.)
                                            .padding(14.)
                                            .border(1., EDGE)
                                            .opacity(0.)
                                            .show(ui, |_| {});
                                    }
                                });
                        }
                    });
                }
            });

        if let Some((id, code)) = copy_code {
            self.mark_copied(format!("totp:{id}"));
            self.copy_text(zeroize::Zeroizing::new(code));
        }
        if let Some(id) = copy_demo {
            self.mark_copied(format!("totp:{id}"));
            self.notice = "Visual preview only · sign in to copy live verification codes.".into();
        }
        if let Some(id) = copy_id {
            self.copy_item_id(&id);
        }
        if let Some(id) = refresh_item {
            self.request_totp_for(id);
        }
        if let Some(id) = open_item {
            self.set_filter("All Items");
            self.select(&id);
            self.reveal_list_selection = true;
            if ui.viewport_width() < 640. {
                self.compact_detail = true;
            }
            ui.request_rebuild();
        }
    }
}
