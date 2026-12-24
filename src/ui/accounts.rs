use super::*;
use crate::{icons, vault_schema::AccountLayout};
use plicowarden_sdk::cache::SavedAccount;

fn server(account: &SavedAccount) -> &str {
    let config = &account.config;
    let custom = config.server_config.as_ref();
    config
        .server_url
        .as_deref()
        .filter(|url| !url.is_empty())
        .or_else(|| custom.and_then(|c| c.identity.as_deref()))
        .or_else(|| custom.and_then(|c| c.api.as_deref()))
        .unwrap_or(&config.region)
}

#[component]
fn identity(ui: &mut Ui, account: &SavedAccount, layout: AccountLayout, current: bool) {
    let email = &account.config.email;
    let host = match server(account) {
        "us" => "bitwarden.com",
        "eu" => "bitwarden.eu",
        value => value
            .strip_prefix("https://")
            .unwrap_or(value)
            .trim_end_matches('/'),
    };
    let colors = if current {
        (accent_soft(ui), Color::Accent)
    } else {
        (Color::Control, INK)
    };
    avatar(account_initial(email).to_string())
        .size(layout.avatar as f32)
        .colors(colors.0, colors.1)
        .show(ui);
    column()
        .width(0.)
        .grow(1.)
        .min_width(0.)
        .gap(2.)
        .show(ui, |ui| {
            TextRole::Label
                .text(email)
                .weight(600)
                .color(INK)
                .ellipsis(true)
                .show(ui);
            TextRole::Callout
                .text(host)
                .color(MUTED)
                .ellipsis(true)
                .show(ui);
        });
    if current {
        if layout.show_badge {
            row()
                .shrink(0.)
                .background(accent_soft(ui))
                .padding_x(7.)
                .padding_y(2.)
                .radius(5.)
                .show(ui, |ui| {
                    TextRole::Caption
                        .text(ui.msg("Current"))
                        .weight(550)
                        .color(Color::Accent)
                        .show(ui);
                });
        } else {
            glyph(ui, "check", 16., Color::Accent);
        }
    }
}

enum Action {
    Select(usize),
    Confirm(String),
    Forget(String),
    Add,
    Close,
    Cancel,
}

#[component]
fn account_list(ui: &mut Ui, app: &Warden, layout: AccountLayout) -> Option<Action> {
    if app.saved_accounts.is_empty() {
        column()
            .width_full()
            .padding_y(16.)
            .gap(6.)
            .align(Align::Center)
            .show(ui, |ui| {
                glyph(ui, "person", 24., MUTED);
                TextRole::Headline
                    .text(ui.msg("No saved accounts"))
                    .show(ui);
                TextRole::Callout
                    .text(ui.msg("Add an account to unlock it without signing in again."))
                    .color(MUTED)
                    .show(ui);
            });
        return None;
    }
    let mut action = None;
    let row_height = layout.row_height as f32;
    let rows = app.saved_accounts.len().min(layout.max_rows as usize);
    let available = ui.viewport_size()[1] - 2. * (layout.inset + layout.gap) as f32 - 148.;
    let height = (rows as f32 * row_height).min(available.max(row_height));
    column()
        .width_full()
        .border(1., EDGE)
        .radius(RADIUS)
        .clip(true)
        .padding(1.)
        .show(ui, |ui| {
            scroll().width_full().height(height).gap(0.).show(ui, |ui| {
                for (index, account) in app.saved_accounts.iter().enumerate() {
                    let current = app.session.active_account_id.as_deref() == Some(&account.id);
                    ui.keyed(crate::model::business_key(&account.id), |ui| {
                        if index > 0 {
                            hairline_divider(ui);
                        }
                        let height = if index == 0 {
                            row_height
                        } else {
                            row_height - 1.
                        };
                        if let Some(event) =
                            account_row(ui, account, layout, height, current, app.busy)
                        {
                            action = Some(match event {
                                RowAction::Select => Action::Select(index),
                                RowAction::Forget => Action::Confirm(account.id.clone()),
                            });
                        }
                    });
                }
            });
        });
    action
}

enum RowAction {
    Select,
    Forget,
}

#[component]
fn account_row(
    ui: &mut Ui,
    account: &SavedAccount,
    layout: AccountLayout,
    height: f32,
    current: bool,
    busy: bool,
) -> Option<RowAction> {
    let email = &account.config.email;
    let host = server(account);
    let mut action = None;
    row()
        .width_full()
        .height(height)
        .shrink(0.)
        .padding_x(6.)
        .gap(4.)
        .align(Align::Center)
        .show(ui, |ui| {
            if quiet_nav(format!("Unlock account {email} on {host}"), false)
                .width(0.)
                .grow(1.)
                .min_width(0.)
                .height(layout.row_height as f32 - 8.)
                .padding_x(6.)
                .padding_y(0.)
                .gap(10.)
                .tooltip(format!("{email} · {host}"))
                .disabled(busy)
                .show_children(ui, |ui| identity(ui, account, layout, current))
                .response
                .clicked()
            {
                action = Some(RowAction::Select);
            }
            if radix::regular_icon(plico_ui::icon_button(ui.msg("Forget"), ControlSize::Large))
                .aria_label(format!("Forget account {email} on {host}"))
                .tooltip(ui.msg("Forget"))
                .focus_ring_offset(-2.)
                .disabled(busy)
                .show_children(ui, |ui| glyph(ui, "trash", 16., MUTED))
                .response
                .clicked()
            {
                action = Some(RowAction::Forget);
            }
        });
    action
}

#[component]
fn header(ui: &mut Ui, confirming: bool) -> bool {
    let (title, description) = if confirming {
        (
            "Forget this account?",
            "This removes the saved vault from this device. Your server data stays intact.",
        )
    } else {
        ("Accounts", "Saved accounts stay encrypted on this device.")
    };
    let mut close = false;
    column().width_full().gap(2.).show(ui, |ui| {
        row()
            .width_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .show(ui, |ui| {
                TextRole::Title1.emphasized().text(ui.msg(title)).show(ui);
                close = radix::regular_icon(plico_ui::icon_button(
                    ui.msg("Close accounts"),
                    ControlSize::Large,
                ))
                .focus_ring_offset(-2.)
                .show_children(ui, |ui| glyph(ui, "close", 16., MUTED))
                .response
                .clicked();
            });
        TextRole::Body
            .text(ui.msg(description))
            .color(MUTED)
            .show(ui);
    });
    close
}

#[component]
fn confirm_forget(ui: &mut Ui, account: &SavedAccount, busy: bool) -> Option<Action> {
    let mut action = None;
    column().width_full().gap(2.).show(ui, |ui| {
        TextRole::Headline.text(&account.config.email).show(ui);
        TextRole::Callout
            .text(server(account))
            .color(MUTED)
            .show(ui);
    });
    row()
        .width_full()
        .justify(Justify::End)
        .gap(8.)
        .show(ui, |ui| {
            if button(ui.msg("Cancel")).show(ui).clicked() {
                action = Some(Action::Cancel);
            }
            if button(ui.msg("Forget"))
                .primary()
                .background(Color::Danger)
                .disabled(busy)
                .show(ui)
                .clicked()
            {
                action = Some(Action::Forget(account.id.clone()));
            }
        });
    action
}

impl Warden {
    #[component]
    pub(super) fn show_accounts_modal(&mut self, ui: &mut Ui) {
        let open = self.accounts_modal_open;
        ui.local(
            || None::<String>,
            |pending, ui| {
                if !open {
                    *pending = None;
                }
                let layout = open.then(|| vault_layout::account_picker(ui.viewport_size()));
                let mut dialog = modal(ui.msg("Accounts"), open).motion(plico::Motion::None);
                if let Some(style) = layout {
                    dialog = dialog
                        .width((style.width as f32).min((ui.viewport_width() - 24.).max(1.)))
                        .padding(style.inset as f32)
                        .gap(style.gap as f32);
                }
                let response = dialog.show(ui, |ui| {
                    let layout = layout?;
                    let selected = pending
                        .as_ref()
                        .and_then(|id| self.saved_accounts.iter().find(|a| a.id == *id));
                    if header(ui, selected.is_some()) {
                        return Some(Action::Close);
                    }
                    if let Some(account) = selected {
                        return confirm_forget(ui, account, self.busy);
                    }
                    let event = account_list(ui, self, layout);
                    if radix::form_button(ui.msg("Add account"))
                        .primary()
                        .icon(icons::get("plus"))
                        .width_full()
                        .disabled(self.busy)
                        .show(ui)
                        .clicked()
                    {
                        return Some(Action::Add);
                    }
                    event
                });
                let action = if response.dismissed() {
                    Action::Close
                } else if let Some(action) = response.inner.flatten() {
                    action
                } else {
                    return;
                };
                self.accounts_modal_open = matches!(action, Action::Confirm(_) | Action::Cancel);
                *pending = None;
                match action {
                    Action::Select(index) => {
                        self.choose_account(&self.saved_accounts[index].clone())
                    }
                    Action::Confirm(id) => *pending = Some(id),
                    Action::Forget(id) => self.request(Request::ForgetAccount(id)),
                    Action::Add => self.add_account(),
                    Action::Close | Action::Cancel => {}
                }
                ui.request_rebuild();
            },
        );
    }
}
