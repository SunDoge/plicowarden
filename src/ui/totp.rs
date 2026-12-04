use super::*;
use crate::{
    detail::{demo_totp_remaining, live_totp_remaining, totp_countdown},
    model::{Item, Warden},
};
use plico::prelude::*;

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

impl Warden {
    #[component]
    #[rustfmt::skip]
    pub(super) fn totp_ui(&mut self, ui: &mut UiContext) {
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

        surface(ui).padding_x(24).padding_y(20).gap(16) + |ui| {
            row(ui).width_percent(100.).align(Align::Center).gap(14).wrap(true) + |ui| {
                row(ui).width(0.).grow(1.).min_width(220.).align(Align::Center).gap(12) + |ui| {
                    column(ui).width(40.).height(40.).shrink(0.).radius(10.).corner_smoothing(1.)
                        .background(Color::Literal(0xe0f2fe)).border(1., Color::Literal(0xbae6fd))
                        .align(Align::Center).justify(Justify::Center) + |ui| {
                        glyph(ui, "clock", 20., Color::Literal(0x0284c7));
                    };
                    column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
                        row(ui).align(Align::Center).gap(8) + |ui| {
                            text(ui, "One-time Codes").font_size(20).weight(700).color(INK);
                            row(ui).padding_x(7.).padding_y(2.).radius(4.)
                                .background(Color::Control).border(1., EDGE) + |ui| {
                                let count = all_totp.len();
                                text!(ui, "{count} {}", if count == 1 { "code" } else { "codes" })
                                    .font_size(11).weight(600).color(MUTED);
                            };
                        };
                        text(
                            ui,
                            if self.authenticated {
                                "Live verification codes generated locally on this device."
                            } else {
                                "Demonstration verification codes · sign in to view your vault codes."
                            },
                        ).font_size(12).color(MUTED).width_percent(100.);
                    };
                };
                column(ui).width(240.).shrink(0.) + |ui| {
                    search_field(ui, "Filter one-time codes", "Filter codes…", &mut self.totp_query);
                };
            };
            let (bar_remaining, bar_fraction) = if self.authenticated {
                if let Some((code, received_at)) = self.totp_codes.values().next() {
                    live_totp_remaining(ui, code, *received_at)
                } else {
                    demo_totp_remaining(ui, 30)
                }
            } else {
                demo_totp_remaining(ui, 30)
            };
            crate::ui::effects::totp_wave_bar(ui, bar_remaining, bar_fraction);

            if filtered.is_empty() {
                column(ui).width_percent(100.).padding_y(40.).align(Align::Center).gap(10.) + |ui| {
                    column(ui).width(44.).height(44.).radius(22.)
                        .background(Color::Control).border(1., EDGE)
                        .align(Align::Center).justify(Justify::Center) + |ui| {
                        glyph(ui, "clock", 18., MUTED);
                    };
                    text(
                        ui,
                        if query.is_empty() {
                            "No one-time codes yet"
                        } else {
                            "No matching codes"
                        },
                    ).font_size(14).weight(600).color(INK);
                    text(
                        ui,
                        if query.is_empty() {
                            "Add an authenticator key to any login item to see live codes here."
                        } else {
                            "Try a different keyword or clear the search filter."
                        },
                    ).font_size(12).color(MUTED);
                    if !query.is_empty()
                        && button(ui).text("Clear filter").height(28.).radius(RADIUS)
                            .background(Color::Control).border(1., EDGE).clicked()
                    {
                        self.totp_query.clear();
                        ui.request_rebuild();
                    }
                };
            } else {
                let available = ui
                    .layout_size()
                    .map(|size| (size[0] - 48.).max(260.))
                    .unwrap_or_else(|| {
                        let viewport = ui.viewport_width();
                        let sidebar_used = if viewport < 640. || !self.sidebar {
                            0.
                        } else if viewport < 1120. {
                            220. + 8.
                        } else {
                            260. + 8.
                        };
                        (viewport - sidebar_used - 64.).max(260.)
                    });
                let cols = (((available + 12.) / (280. + 12.)).floor() as usize).clamp(1, 4);
                column(ui).width_percent(100.).gap(12) + |ui| {
                    for (row_idx, chunk) in filtered.chunks(cols).enumerate() {
                        row(ui).key(row_idx as u64).width_percent(100.).gap(12).align(Align::Stretch) + |ui| {
                            for item in chunk {
                                ui.keyed(crate::model::business_key(&item.id), |ui| {
                                    inset_card(ui).width(0.).grow(1.).min_width(0.)
                                        .padding(14.).gap(12.) + |ui| {
                                        let has_live_code = self.totp_codes.get(&item.id).map(|(c, _)| c.code.clone());
                                        if let Some(choice) = ui.context_menu(|| {
                                            let mut items = vec![
                                                plico::ContextMenuItem::Item {
                                                    id: "copy".into(),
                                                    label: "Copy verification code".into(),
                                                    enabled: !self.authenticated || has_live_code.is_some(),
                                                    checked: false,
                                                },
                                                plico::ContextMenuItem::Item {
                                                    id: "open".into(),
                                                    label: "Open item".into(),
                                                    enabled: true,
                                                    checked: false,
                                                },
                                                plico::ContextMenuItem::Item {
                                                    id: "copy-id".into(),
                                                    label: "Copy item ID".into(),
                                                    enabled: true,
                                                    checked: false,
                                                },
                                            ];
                                            if self.authenticated {
                                                items.push(plico::ContextMenuItem::Separator);
                                                items.push(plico::ContextMenuItem::Item {
                                                    id: "refresh".into(),
                                                    label: "Refresh code".into(),
                                                    enabled: true,
                                                    checked: false,
                                                });
                                            }
                                            items
                                        }) {
                                            match choice.command.as_str() {
                                                "copy" => {
                                                    if let Some(code) = has_live_code.clone() {
                                                        copy_code = Some((item.id.clone(), code));
                                                    } else if !self.authenticated {
                                                        copy_demo = Some(item.id.clone());
                                                    }
                                                }
                                                "open" => open_item = Some(item.id.clone()),
                                                "copy-id" => copy_id = Some(item.id.clone()),
                                                "refresh" => refresh_item = Some(item.id.clone()),
                                                _ => {}
                                            }
                                        }
                                        row(ui).width_percent(100.).align(Align::Center).gap(10) + |ui| {
                                            brand(ui, item, 36.);
                                            column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
                                                text(ui, &item.name).font_size(14).weight(650).color(INK)
                                                    .width_percent(100.).ellipsis(true);
                                                text(ui, &item.user).font_size(12).color(MUTED)
                                                    .width_percent(100.).ellipsis(true);
                                            };
                                            if (button_base(ui, format!("Open {}", item.name))
                                                .height(24.).padding_x(8.).radius(6.)
                                                .border(0., EDGE).background(Color::Panel).background_alpha(0.)
                                                .hover_background(Color::ControlHover)
                                                .align(Align::Center).justify(Justify::Center).shrink(0.) + |ui| {
                                                text(ui, "Open").font_size(11).weight(600).color(MUTED);
                                            }).response.clicked()
                                            {
                                                open_item = Some(item.id.clone());
                                            }
                                        };
                                        column(ui).width_percent(100.).height(1.).background(EDGE).end();
                                        row(ui).width_percent(100.).align(Align::Center).gap(10) + |ui| {
                                            if self.authenticated {
                                                if let Some((code, received_at)) = self.totp_codes.get(&item.id) {
                                                    let formatted = format_totp_code(&code.code);
                                                    let (remaining, fraction) = live_totp_remaining(ui, code, *received_at);
                                                    row(ui).grow(1.).align(Align::Center)
                                                        .font_size(22).font_weight(700)
                                                        .font_family(plico::FontFamily::Monospace) + |ui| {
                                                        plico::widgets::numeric_text(ui, &formatted, false);
                                                    };
                                                    totp_countdown(ui, remaining, fraction);
                                                    let copy_key = format!("totp:{}", item.id);
                                                    let copied = crate::ui::effects::is_copied(ui, self.copied_feedback.as_ref(), &copy_key);
                                                    if (button_base(ui, format!("Copy code for {}", item.name))
                                                        .height(28.).padding_x(10.).gap(5.).radius(RADIUS)
                                                        .border(1., if copied { Color::Literal(0x86efac) } else { EDGE })
                                                        .background(if copied { Color::Literal(0xdcfce7) } else { Color::Panel })
                                                        .hover_background(if copied { Color::Literal(0xdcfce7) } else { Color::ControlHover })
                                                        .align(Align::Center).justify(Justify::Center).shrink(0.) + |ui| {
                                                        glyph(
                                                            ui,
                                                            if copied { "check" } else { "copy" },
                                                            13.,
                                                            if copied { Color::Success } else { MUTED },
                                                        );
                                                        text(ui, if copied { "Copied" } else { "Copy" })
                                                            .font_size(12).weight(600)
                                                            .color(if copied { Color::Success } else { INK });
                                                    }).response.clicked()
                                                    {
                                                        copy_code = Some((item.id.clone(), code.code.clone()));
                                                    }
                                                } else {
                                                    text(ui, "— — — · — — —").font_size(18).weight(600)
                                                        .font_family(plico::FontFamily::Monospace)
                                                        .color(MUTED).grow(1.);
                                                    if (button_base(ui, format!("Load code for {}", item.name))
                                                        .height(28.).padding_x(10.).gap(5.).radius(RADIUS)
                                                        .border(1., EDGE).background(Color::Panel)
                                                        .hover_background(Color::ControlHover)
                                                        .align(Align::Center).justify(Justify::Center).shrink(0.) + |ui| {
                                                        glyph(ui, "sync", 13., MUTED);
                                                        text(ui, "Load").font_size(12).weight(600).color(INK);
                                                    }).response.clicked()
                                                    {
                                                        refresh_item = Some(item.id.clone());
                                                    }
                                                }
                                            } else {
                                                let raw = demo_totp_code(&item.id);
                                                let formatted = format_totp_code(raw);
                                                let (remaining, fraction) = demo_totp_remaining(ui, 30);
                                                row(ui).grow(1.).align(Align::Center)
                                                    .font_size(22).font_weight(700)
                                                    .font_family(plico::FontFamily::Monospace) + |ui| {
                                                    plico::widgets::numeric_text(ui, &formatted, false);
                                                };
                                                totp_countdown(ui, remaining, fraction);
                                                let copy_key = format!("totp:{}", item.id);
                                                let copied = crate::ui::effects::is_copied(ui, self.copied_feedback.as_ref(), &copy_key);
                                                if (button_base(ui, format!("Copy code for {}", item.name))
                                                    .height(28.).padding_x(10.).gap(5.).radius(RADIUS)
                                                    .border(1., if copied { Color::Literal(0x86efac) } else { EDGE })
                                                    .background(if copied { Color::Literal(0xdcfce7) } else { Color::Panel })
                                                    .hover_background(if copied { Color::Literal(0xdcfce7) } else { Color::ControlHover })
                                                    .align(Align::Center).justify(Justify::Center).shrink(0.) + |ui| {
                                                    glyph(
                                                        ui,
                                                        if copied { "check" } else { "copy" },
                                                        13.,
                                                        if copied { Color::Success } else { MUTED },
                                                    );
                                                    text(ui, if copied { "Copied" } else { "Copy" })
                                                        .font_size(12).weight(600)
                                                        .color(if copied { Color::Success } else { INK });
                                                }).response.clicked()
                                                {
                                                    copy_demo = Some(item.id.clone());
                                                }
                                            }
                                        };
                                    };
                                });
                            }
                            for spacer_idx in chunk.len()..cols {
                                column(ui).key(spacer_idx).width(0.).grow(1.).min_width(0.)
                                    .padding(14.).border(1., EDGE).opacity(0.).end();
                            }
                        };
                    }
                };
            }
        };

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
