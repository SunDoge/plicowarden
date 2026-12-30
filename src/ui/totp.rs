use super::detail::{Countdown, demo_totp_remaining, live_totp_remaining, totp_countdown};
use super::*;
use crate::model::{Item, TotpState, Warden};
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

enum Action {
    Copy,
    Open,
    CopyId,
    Refresh,
}

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_totp(&mut self, ui: &mut Ui) {
        let live = self.session.authenticated;
        let state = &mut self.session.totp;
        let query = state.query.trim().to_lowercase();
        let mut total = 0;
        let mut filtered = Vec::new();
        for item in &self.session.items {
            if !item.deleted && !item.archived && item.has_totp {
                total += 1;
                if item.matches_summary(&query) {
                    filtered.push(item);
                }
            }
        }
        filtered.sort_by_key(|item| item.name.to_lowercase());
        let mut selected = None;
        vault_style::card(ui).gap(16.).show(ui, |ui| {
            header(ui, &mut state.query, total, live);
            let countdown = match state.codes.values().next() {
                Some((code, at)) if live => live_totp_remaining(ui, code, *at),
                _ => demo_totp_remaining(ui, 30),
            };
            effects::totp_wave_bar(ui, countdown);
            if filtered.is_empty() {
                empty_state(ui, &mut state.query, query.is_empty());
            } else {
                let grid = CodeGrid {
                    state,
                    live,
                    feedback: self.session.copied_feedback.as_ref(),
                };
                selected = grid.show(ui, &filtered, self.sidebar);
            }
        });
        if let Some((id, action)) = selected {
            self.apply_code_action(ui, id, action);
        }
    }

    fn apply_code_action(&mut self, ui: &mut Ui, id: String, action: Action) {
        match action {
            Action::Copy if !self.session.authenticated => {
                self.mark_copied(format!("totp:{id}"));
                self.notice =
                    "Visual preview only · sign in to copy live verification codes.".into();
            }
            Action::Copy => {
                if let Some((code, _)) = self.session.totp.codes.get(&id) {
                    let value = zeroize::Zeroizing::new(code.code.clone());
                    self.mark_copied(format!("totp:{id}"));
                    self.copy_text(value);
                }
            }
            Action::CopyId => self.copy_item_id(&id),
            Action::Refresh => self.request_totp_for(id),
            Action::Open => {
                self.set_filter("All Items");
                self.select(&id);
                self.session.reveal_list_selection = true;
                if ui.viewport_width() < 640. {
                    self.session.compact_detail = true;
                }
                ui.request_rebuild();
            }
        }
    }
}

#[rustfmt::skip]
#[component]
fn header(ui: &mut Ui, query: &mut String, count: usize, live: bool) {
    let tr = ui.translator();
    row().width_full().align(Align::Center).gap(14.).wrap(true).show(ui, |ui| {
        row().width(0.).grow(1.).min_width(220.).align(Align::Center).gap(12.).show(ui, |ui| {
            heading(ui, count, live);
        });
        column().width(240.).shrink(0.).show(ui, |ui| {
            search_field(tr("Filter one-time codes"), query).placeholder(tr("Filter codes…")).show(ui);
        });
    });
}

#[rustfmt::skip]
#[component]
fn heading(ui: &mut Ui, count: usize, live: bool) {
    let tr = ui.translator();
    column().size(40., 40.).shrink(0.).radius(10.).corner_smoothing(1.).background(Color::Literal(0xe0f2fe))
        .border(1., Color::Literal(0xbae6fd)).center().show(ui, |ui| {
            glyph(ui, "clock", 20., Color::Literal(0x0284c7));
        });
    column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
        row().align(Align::Center).gap(8.).show(ui, |ui| {
            TextRole::Title1.emphasized().text(tr("One-time Codes")).color(INK).show(ui);
            row().padding_x(7.).padding_y(2.).radius(4.).background(Color::Control).border(1., EDGE).show(ui, |ui| {
                TextRole::Subheadline.text(format!(
                    "{count} {}",
                    if count == 1 { "code" } else { "codes" }
                )).weight(600).color(MUTED).show(ui);
            });
        });
        TextRole::Callout.text(if live {
            tr("Live verification codes generated locally on this device.")
        } else {
            "Demonstration verification codes · sign in to view your vault codes."
        }).color(MUTED).show(ui);
    });
}

#[rustfmt::skip]
#[component]
fn empty_state(ui: &mut Ui, query: &mut String, unfiltered: bool) {
    let tr = ui.translator();
    column().width_full().padding_y(40.).align(Align::Center).gap(10.).show(ui, |ui| {
        column().size(44., 44.).radius(22.).background(Color::Control).border(1., EDGE).center().show(ui, |ui| {
            glyph(ui, "clock", 18., MUTED);
        });
        TextRole::Label.text(if unfiltered { tr("No one-time codes yet") } else { tr("No matching codes") })
            .color(INK).show(ui);
        TextRole::Callout.text(if unfiltered {
            "Add an authenticator key to any login item to see live codes here."
        } else {
            tr("Try a different keyword or clear the search filter.")
        }).color(MUTED).show(ui);
        if !unfiltered
            && shadcn::button(tr("Clear filter")).height(28.).radius(RADIUS).background(Color::Control)
                .border(1., EDGE).show(ui).clicked()
        {
            query.clear();
            ui.request_rebuild();
        }
    });
}

struct CodeGrid<'a> {
    state: &'a TotpState,
    live: bool,
    feedback: Option<&'a (String, std::time::Duration)>,
}
impl CodeGrid<'_> {
    #[rustfmt::skip]
    #[component]
    fn show(&self, ui: &mut Ui, filtered: &[&Item], sidebar: bool) -> Option<(String, Action)> {
        let mut selected = None;
        let viewport = ui.viewport_width();
        let sidebar_used = if viewport < 640. || !sidebar {
            0.
        } else if viewport < 1120. { 220. + 8. } else { 260. + 8. };
        let available = (viewport - sidebar_used - 64.).max(260.);
        let cols = (((available + 12.) / (280. + 12.)).floor() as usize).clamp(1, 4);
        column().width_full().gap(12.).show(ui, |ui| {
            for (row_idx, chunk) in filtered.chunks(cols).enumerate() {
                row().key(row_idx as u64).width_full().gap(12.).align(Align::Stretch).show(ui, |ui| {
                    for item in chunk {
                        if let Some(action) = ui.keyed(crate::model::business_key(&item.id), |ui| {
                            self.card(ui, item)
                        })
                        {
                            selected = Some((item.id.clone(), action));
                        }
                    }
                    for spacer_idx in chunk.len()..cols {
                        column().key(spacer_idx).width(0.).grow(1.).min_width(0.).padding(14.).border(1., EDGE)
                            .opacity(0.).show(ui, |_| {});
                    }
                });
            }
        });

        selected
    }

    #[rustfmt::skip]
    #[component]
    fn card(&self, ui: &mut Ui, item: &Item) -> Option<Action> {
        let mut action = None;
        let available = !self.live || self.state.codes.contains_key(&item.id);
        let mut items = vec![
            MenuItem::new("copy", "Copy verification code").disabled(!available),
            MenuItem::new("open", "Open item"),
            MenuItem::new("copy-id", "Copy item ID"),
        ];
        if self.live {
            items.push(MenuItem::separator());
            items.push(MenuItem::new("refresh", "Refresh code"));
        }
        let (_, choice) = context_menu(&item.name).focusable(false).show(
            ui,
            inset_card().width(0.).grow(1.).min_width(0.).padding(14.).gap(12.),
            &items,
            |ui| {
                if card_header(ui, item) {
                    action = Some(Action::Open);
                }
                hairline_divider(ui);
                row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
                    if let Some(choice) = self.code(ui, item) {
                        action = Some(choice);
                    }
                });
            },
        );
        match choice {
            Some("copy") if available => Some(Action::Copy),
            Some("open") => Some(Action::Open),
            Some("copy-id") => Some(Action::CopyId),
            Some("refresh") => Some(Action::Refresh),
            _ => action,
        }
    }

    #[rustfmt::skip]
    #[component]
    fn code(&self, ui: &mut Ui, item: &Item) -> Option<Action> {
        let (raw, countdown) = if self.live {
            let Some((code, at)) = self.state.codes.get(&item.id) else {
                return load_code(ui, item).then_some(Action::Refresh);
            };
            (code.code.as_str(), live_totp_remaining(ui, code, *at))
        } else {
            (demo_totp_code(&item.id), demo_totp_remaining(ui, 30))
        };
        let copied = effects::is_copied(ui, self.feedback, &format!("totp:{}", item.id));
        totp_code_row(ui, &item.name, &format_totp_code(raw), countdown, copied).then_some(Action::Copy)
    }
}

#[rustfmt::skip]
#[component]
fn card_header(ui: &mut Ui, item: &Item) -> bool {
    let tr = ui.translator();
    let mut open = false;
    row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
        item_identity(ui, item, IdentityStyle::Card);
        open = button_base(format!("Open {}", item.name)).height(24.).padding_x(8.).radius(6.).border(0., EDGE)
            .background(Color::Rgba(0)).hover_background(Color::ControlHover).center()
            .shrink(0.).show_children(ui, |ui| {
                TextRole::Subheadline.text(tr("Open")).weight(600).color(MUTED).show(ui);
            }).response.clicked();
    });
    open
}

#[rustfmt::skip]
#[component]
fn load_code(ui: &mut Ui, item: &Item) -> bool {
    let tr = ui.translator();
    column().grow(1.).show(ui, |ui| {
        TextRole::Title2.emphasized().text("— — — · — — —").font_family("monospace").color(MUTED).show(ui);
    });
    button_base(format!("Load code for {}", item.name)).height(28.).padding_x(10.).gap(5.).radius(RADIUS)
        .border(1., EDGE).background(Color::Panel).hover_background(Color::ControlHover).center()
        .shrink(0.).show_children(ui, |ui| {
            glyph(ui, "sync", 13., MUTED);
            TextRole::Section.text(tr("Load")).color(INK).show(ui);
        }).response.clicked()
}

#[rustfmt::skip]
#[component]
fn totp_code_row(
    ui: &mut Ui,
    item_name: &str,
    formatted: &str,
    countdown: Countdown,
    copied: bool,
) -> bool {
    let tr = ui.translator();
    row().grow(1.).align(Align::Center).font_size(22.).show(ui, |ui| {
        numeric_text(formatted, false).show(ui);
    });
    totp_countdown(ui, countdown);
    button_base(format!("Copy code for {item_name}")).height(32.).padding_x(11.).gap(5.).radius(RADIUS).border(
        1.,
        if copied { Color::Literal(0x86efac) } else { EDGE },
    ).background(if copied { Color::Literal(0xdcfce7) } else { Color::Panel })
        .hover_background(if copied { Color::Literal(0xdcfce7) } else { Color::ControlHover }).center()
        .shrink(0.).show_children(ui, |ui| {
            glyph_transition(ui, if copied { "check" } else { "copy" }, 13.,
                if copied { Color::Success } else { MUTED });
            TextRole::Section.text(if copied { tr("Copied") } else { tr("Copy") })
                .color(if copied { Color::Success } else { INK }).show(ui);
        }).response.clicked()
}
