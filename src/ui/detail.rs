use super::*;
use crate::lucide_icons as lucide;
use crate::model::{Item, Warden};
use plico_tree::prelude::*;
use plicowarden_sdk::{Request, service::ItemDetails};

use super::item_action::ItemAction;
use crate::model::{RevealedFields, TotpState};
pub(super) use actions::item_actions;
use plicowarden_sdk::service::VaultFolder;
use std::time::Duration;

mod actions;
mod credentials;
mod fields;
mod history;
mod metadata;
mod preview;
#[component]
fn detail_button(
    ui: &mut Ui,
    label: &str,
    artwork: &'static plico::SvgAsset,
    primary: bool,
    disabled: bool,
) -> bool {
    let button = shadcn::button(label);
    let (button, ink) = if primary {
        (button.primary(), Color::OnAccent)
    } else {
        (button.ghost(), INK)
    };
    button
        .disabled(disabled)
        .show_children(ui, |ui| {
            line_icon(ui, artwork, shadcn::ICON_SIZE, ink);
            TextRole::Label.text(label).color(ink).show(ui);
        })
        .response
        .clicked()
}

fn attachment_row() -> plico_tree::widgets::Flex {
    row()
        .width_full()
        .align(Align::Center)
        .gap(10.)
        .padding_y(6.)
}

fn detail_heading(ui: &Ui, compact: bool) -> plico_tree::widgets::Flex {
    let inset = if compact { 12. } else { 20. };
    row()
        .width_full()
        .min_height(if compact { 76. } else { 96. })
        .padding(inset)
        .radius(if compact { 16. } else { 22. })
        .background(vault_style::sheet(ui))
        .border(1., EDGE)
        .align(Align::Center)
        .gap(14.)
}

#[track_caller]
fn detail_card(ui: &Ui) -> plico_tree::widgets::Flex {
    column()
        .width_full()
        .shrink(0.)
        .padding_x(16.)
        .padding_y(12.)
        .gap(10.)
        .radius(16.)
        .background(vault_style::sheet(ui))
        .border(1., EDGE)
}

#[track_caller]
fn username_card(ui: &Ui) -> plico_tree::widgets::Flex {
    row()
        .width_full()
        .align(Align::Center)
        .gap(10.)
        .padding_x(16.)
        .padding_y(10.)
        .radius(16.)
        .background(vault_style::sheet(ui))
        .border(1., EDGE)
}

// Flex wraps the pair using the actual pane width, including sidebar animation and zoom.
#[track_caller]
fn credential_pair() -> plico_tree::widgets::Flex {
    row().width_full().wrap(true).gap(12.).align(Align::Stretch)
}

#[track_caller]
fn password_card(ui: &Ui) -> plico_tree::widgets::Flex {
    detail_card(ui)
        .width(264.)
        .grow(1.85)
        .shrink(1.)
        .min_width(0.)
        .gap(6.)
}

#[track_caller]
fn code_card(ui: &Ui) -> plico_tree::widgets::Flex {
    detail_card(ui)
        .width(210.)
        .grow(1.)
        .shrink(1.)
        .min_width(0.)
        .gap(6.)
}

#[track_caller]
fn credential_heading() -> plico_tree::widgets::Flex {
    row()
        .width_full()
        .min_height(shadcn::CONTROL)
        .align(Align::Center)
        .gap(4.)
}

#[rustfmt::skip]
#[component]
fn credential_label(ui: &mut Ui, label: &str) {
    let tr = ui.translator();
    TextRole::Subheadline.text(tr(label)).weight(550).color(MUTED).grow(1.).ellipsis(true).show(ui);
}

#[rustfmt::skip]
#[component]
fn username_field(ui: &mut Ui, username: &str) {
    let tr = ui.translator();
    column().width(0.).grow(1.).min_width(0.).gap(4.).show(ui, |ui| {
        TextRole::Subheadline.text(tr("Username")).weight(550).color(MUTED).show(ui);
        TextRole::Body.text(username).font_size(15.).wrap(true).break_all(true).weight(500).show(ui);
    });
}

fn kind_label(kind: &str) -> &str {
    match kind {
        "ssh-key" => "SSH key",
        "note" => "Secure note",
        "identity" => "Identity",
        "card" => "Card",
        "login" => "Login",
        "passport" => "Passport",
        "bank-account" => "Bank account",
        "drivers-license" => "Driver’s license",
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

#[rustfmt::skip]
#[component]
fn copyable_field(
    ui: &mut Ui,
    index: usize,
    label: &str,
    value: &str,
    action: &'static str,
    disabled: bool,
) -> bool {
    let mut copied = false;
    row().key((action, index)).width_full().shrink(0.).align(Align::Center).gap(10.).show(ui, |ui| {
        column().width(0.).grow(1.).min_width(0.).gap(4.).show(ui, |ui| {
            TextRole::Section.text(label).color(MUTED).wrap(true).show(ui);
            TextRole::Body.text(value).wrap(true).break_all(true).show(ui);
        });
        copied = tool(ui, "copy", action, disabled);
    });
    copied
}

#[rustfmt::skip]
#[component]
fn meta(ui: &mut Ui, artwork: &'static plico::SvgAsset, label: &str, value: &str) {
    let tr = ui.translator();
    row().width_full().align(Align::Center).gap(10.).padding_y(4.).show(ui, |ui| {
        line_icon(ui, artwork, shadcn::ICON_SIZE, MUTED);
        column().grow(1.).show(ui, |ui| {
            TextRole::Body.text(tr(label)).color(INK).show(ui);
        });
        TextRole::Body.text(value).color(MUTED).show(ui);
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

#[rustfmt::skip]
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

#[rustfmt::skip]
#[component]
fn skeleton_bone(ui: &mut Ui, shade: f32) {
    row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
        column().width(0.).grow(1.).gap(8.).show(ui, |ui| {
            column().height(15.).width_percent(72.).radius(RADIUS)
                .background(ui.theme().with_alpha(Color::ControlPressed, shade)).show(ui, |_| {});
            column().height(13.).width_percent(45.).radius(RADIUS)
                .background(ui.theme().with_alpha(Color::ControlHover, shade)).show(ui, |_| {});
        });
    });
}

#[rustfmt::skip]
#[component]
fn detail_identity(ui: &mut Ui, item: &Item, subtitle: &str, ellipsis: bool) {
    let style = vault_layout::style(ui).detail;
    brand(ui, item, style.icon as f32);
    column().width(0.).grow(1.).min_width(0.).gap(3.).show(ui, |ui| {
        TextRole::Title1.emphasized().text(&item.name).font_size(style.title as f32)
            .line_height(style.title as f32 + 8.).wrap(true).break_all(true).show(ui);

        TextRole::Body.text(subtitle).ellipsis(ellipsis).color(MUTED).show(ui);
    });
}

#[rustfmt::skip]
#[component]
fn loading_details(ui: &mut Ui) {
    let tr = ui.translator();
    // While details round-trip, keep the pane's shape: same-sized
    // placeholder cards pulse in place of the real fields, so switching items never
    // collapses and re-expands the layout. Screen readers get one Loading status.
    hairline_divider(ui);
    let pulse = loop_progress(ui, "detail-pulse", std::time::Duration::from_millis(1200), plico::Easing::EaseInOut);
    let shade = 0.55 + 0.45 * pulse;
    plico_ui::group().padding_x(14.).padding_y(12.).gap(8.).show(ui, |ui| {
        TextRole::Callout.text(tr("Loading details")).color(MUTED).show(ui);
        skeleton_bone(ui, shade);
    });
    plico_ui::group().padding_x(14.).padding_y(12.).gap(8.).show(ui, |ui| {
        TextRole::Callout.text(tr("Loading fields")).color(MUTED).show(ui);
        skeleton_bone(ui, shade);
        skeleton_bone(ui, shade);
    });
}

type Feedback<'a> = Option<&'a (String, Duration)>;

struct DetailPane<'a> {
    busy: bool,
    feedback: Feedback<'a>,
    visible: &'a mut bool,
    revealed: &'a mut RevealedFields,
    health: &'a health::HealthPage,
}

enum Action {
    Copy(zeroize::Zeroizing<String>),
    CopyField(&'static str),
    CopyCard(Option<zeroize::Zeroizing<String>>),
    CopyId,
    Reveal,
    RevealCardNumber,
    RevealCustomField(String, usize),
    CheckExposure,
    Totp,
    History(history::Intent),
    Upload,
    Download(String, String),
    DeleteAttachment(String, String),
    PreviewUsername,
    PreviewAttachment,
    Confirm,
    Item(ItemAction),
}

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_detail(&mut self, ui: &mut Ui, item: &Item, compact: bool) {
        let session = &mut self.session;
        let mut pane = DetailPane {
            busy: self.busy,
            feedback: session.copied_feedback.as_ref(),
            visible: &mut session.show_item_id,
            revealed: &mut session.revealed,
            health: &session.health,
        };
        let action = if session.authenticated {
            let loading = session.detail_ticket.is_some();
            let data = LiveDetail {
                details: session.details.as_ref(),
                totp: &session.totp,
                selected: &session.selected,
                account_email: &session.account_email,
                folders: &session.folders,
                locked: session.item_confirmation.locked_details.as_deref()
                    == Some(item.id.as_str()),
                loading,
                switch_started: if loading && session.selected != item.id {
                    session.detail_loading_started_at
                } else {
                    None
                },
                transfer_dialog: session.transfer_dialog,
                auto_lock_minutes: self.settings.active_security.auto_lock_minutes,
            };
            pane.live(ui, item, compact, data)
        } else {
            pane.preview(ui, item, compact)
        };
        if let Some(action) = action {
            self.apply_detail(ui, &item.id, action);
        }
    }

    fn apply_detail(&mut self, ui: &mut Ui, id: &str, action: Action) {
        use crate::transfer::TransferIntent;
        match action {
            Action::Copy(value) => self.copy_text(value),
            Action::CopyField(field) => self.request(Request::CopyField {
                id: id.to_owned(),
                field: field.into(),
            }),
            Action::CopyCard(number) => {
                self.mark_copied("card-number");
                if let Some(number) = number {
                    self.copy_text(number);
                } else {
                    self.request(Request::CopyField {
                        id: id.to_owned(),
                        field: "cardNumber".into(),
                    });
                }
            }
            Action::CopyId => {
                self.mark_copied("item-id");
                self.copy_item_id(id);
            }
            Action::Reveal => self.request(Request::Reveal(id.to_owned())),
            Action::RevealCardNumber => self.request(Request::RevealCardNumber(id.to_owned())),
            Action::RevealCustomField(id, index) => {
                self.request(Request::RevealCustomField { id, index })
            }
            Action::CheckExposure => self.request(Request::CheckExposure(id.to_owned())),
            Action::Totp => self.request(Request::Totp(id.to_owned())),
            Action::History(history::Intent::Copy(index)) => {
                let history = &self.session.revealed.history;
                if history.visible
                    && let Some((_, password)) = history.entries.get(index)
                {
                    self.copy_text(password.clone());
                }
            }
            Action::History(history::Intent::Load) => {
                self.request(Request::PasswordHistory(id.to_owned()));
                self.session.revealed.history.ticket = self.pending;
            }
            Action::Upload => {
                self.choose_transfer_file(TransferIntent::UploadAttachment { id: id.to_owned() })
            }
            Action::Download(attachment, filename) => {
                self.choose_transfer_file(TransferIntent::DownloadAttachment {
                    id: id.to_owned(),
                    attachment,
                    filename,
                })
            }
            Action::DeleteAttachment(attachment, name) => {
                self.session.confirm_action = None;
                self.session.attachment_delete = Some((id.to_owned(), attachment, name));
                self.session.confirm_modal_open = true;
            }
            Action::PreviewUsername | Action::PreviewAttachment => {
                if matches!(action, Action::PreviewUsername) {
                    self.mark_copied("demo-username");
                }
                self.notice =
                    "Visual preview only · these are sample values and attachments.".into();
            }
            Action::Confirm => {
                self.require_item_confirmation(Box::new(Request::Details(id.to_owned())), None)
            }
            Action::Item(command) => self.apply_item_action(ui, id.to_owned(), command),
        }
    }
    pub fn action(&mut self, id: &str, action: &str) {
        self.request(Request::Action {
            id: id.into(),
            action: action.into(),
        });
    }

    pub fn ask(&mut self, id: &str, action: &str) {
        self.session.confirm_action = Some((id.into(), action.into()));
        self.session.confirm_modal_open = true;
    }
}

struct LiveDetail<'a> {
    details: Option<&'a ItemDetails>,
    totp: &'a TotpState,
    selected: &'a str,
    account_email: &'a str,
    folders: &'a [VaultFolder],
    locked: bool,
    loading: bool,
    switch_started: Option<Duration>,
    auto_lock_minutes: u32,
    transfer_dialog: bool,
}

impl DetailPane<'_> {
    #[rustfmt::skip]
    #[component]
    fn live(
        &mut self,
        ui: &mut Ui,
        item: &Item,
        compact: bool,
        data: LiveDetail<'_>,
    ) -> Option<Action> {
        let tr = ui.translator();
        let mut action = None;
        vault_style::page(ui, compact).clip(true).show(ui, |ui| {
            action = live_heading(ui, item, compact, &data, self.busy);
            if let Some(detail) = data.details {
                action = self.sections(ui, item, detail, &data).or(action.take());
            } else {
                if data.locked {
                    plico_ui::group().padding(16.).gap(8.).show(ui, |ui| {
                        text(tr("This item is protected by your master password.")).color(MUTED).show(ui);
                        if shadcn::button(tr("Confirm master password")).disabled(self.busy).show(ui).clicked() {
                            action = Some(Action::Confirm);
                        }
                    });
                }
                if data.loading {
                    loading_details(ui);
                }
            }
            TextRole::Callout.text(idle_lock_label(ui, data.auto_lock_minutes)).color(MUTED).show(ui);
        });
        action
    }

    #[rustfmt::skip]
    #[component]
    fn sections(
        &mut self,
        ui: &mut Ui,
        item: &Item,
        detail: &ItemDetails,
        data: &LiveDetail<'_>,
    ) -> Option<Action> {
        let mut action = None;
        if let Some(org) = &item.organization {
            let tr = ui.translator();
            let status = if org.editable && !detail.deleted { "Shared · editable" } else { "Shared · read-only" };
            TextRole::Callout.text(format!("{} · {}", tr(status), org.name)).color(MUTED).ellipsis(true).show(ui);
        }
        if detail.kind == "card" {
            action = credentials::card(ui, detail, self.revealed, self.feedback, self.busy);
        }
        action = credentials::login(
            ui,
            item,
            detail,
            self.revealed,
            data.totp,
            item.id == data.selected,
            self.busy,
        ).or(action.take());
        self.health.show_findings(ui, &item.id);
        credentials::passkeys(ui, detail);
        action = metadata::show(
            ui,
            detail,
            data.account_email,
            data.folders,
            &mut self.revealed.history,
            self.busy,
        ).or(action.take());
        if !detail.fields.is_empty() {
            action = fields::custom(ui, detail, data.selected, self.revealed, self.busy).or(action.take());
        }
        let can_change = item.organization.is_none() && detail.editable && !detail.deleted;
        if !detail.attachments.is_empty() || can_change {
            action = fields::attachments(ui, detail, can_change, self.busy, data.transfer_dialog).or(action.take());
        }
        if fields::item_id(ui, &item.id, self.visible, self.feedback, self.busy) {
            action = Some(Action::CopyId);
        }
        action
    }
}

#[rustfmt::skip]
#[component]
fn live_heading(
    ui: &mut Ui,
    item: &Item,
    compact: bool,
    data: &LiveDetail<'_>,
    busy: bool,
) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;
    let details = data.details;
    let editable = details.as_ref().is_some_and(|d| d.editable);
    detail_heading(ui, compact).wrap(true).show(ui, |ui| {
        row().width(0.).grow(1.).min_width(200.).align(Align::Center).gap(16.).show(ui, |ui| {
            let subtitle = details.and_then(|d| d.uris.first()).map_or(tr(kind_label(&item.kind)), String::as_str);
            detail_identity(ui, item, subtitle, true);
        });
        let loading_visible = data.switch_started.is_some_and(|started| {
            let reveal_at = started.saturating_add(std::time::Duration::from_millis(180));
            if ui.now() < reveal_at {
                ui.request_rebuild_at(reveal_at);
                false
            } else {
                true
            }
        });
        if loading_visible {
            let progress = loop_progress(ui, "detail-switch-progress", std::time::Duration::from_millis(900),
                plico::Easing::Linear);
            row().shrink(0.).align(Align::Center).gap(8.).show(ui, |ui| {
                progress_ring(progress.max(0.08), 20.).stroke(2.).colors(Color::Accent, EDGE).show(ui);
                TextRole::Callout.text(tr("Opening…")).color(MUTED).show(ui);
            });
        } else if compact {
            row().shrink(0.).align(Align::Center).gap(4.).show(ui, |ui| {
                action = item_actions(ui, item, editable, busy).map(Action::Item);
            });
        }
    });
    action
}
