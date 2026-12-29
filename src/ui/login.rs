use crate::lucide_icons as lucide;
use crate::{
    icons,
    model::{HostCommand, Page, Warden, factor_id},
    ui::*,
};
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

mod forms;
mod progress;
mod server;
use crate::model::LoginState;
use forms::{PasswordAction, VerificationAction};
use server::{ServerAction, login_server_identity};

#[rustfmt::skip]
#[component]
fn login_brand(ui: &mut Ui, width: f32) {
    let tr = ui.translator();
    column().width(width.clamp(280., 560.)).height_full().shrink(0.).position(plico::Position::Relative).padding_x(48.)
        .padding_top(64.).padding_bottom(48.).justify(Justify::Center)
        .background(Color::Literal(0x090e1c)).show(ui, |ui| {
            effects::login_vault_field(ui);
            column().size(52., 52.).radius(14.).corner_smoothing(1.).background(Color::Literal(0x162447))
                .border(1., Color::Literal(0x3b82f6)).elevation(Elevation {
                contact: Some(plico::BoxShadow {
                    offset_x: 0.,
                    offset_y: 6.,
                    blur: 20.,
                    spread: -2.,
                    color: Color::Literal(0x2563eb),
                    opacity: 0.45,
                }),
                ambient: None,
            }).center().show(ui, |ui| {
                line_icon(ui, &lucide::SHIELD_CHECK, 32., Color::Literal(0x93c5fd));
            });
            column().gap(4.).padding_top(24.).show(ui, |ui| {
                TextRole::Headline.text("Plicowarden").color(Color::Literal(0x60a5fa)).show(ui);
                TextRole::LargeTitle.emphasized().text(tr("Every login,")).color(Color::Literal(0xf8fafc)).show(ui);
                TextRole::LargeTitle.emphasized().text(tr("behind one door.")).color(Color::Literal(0xf8fafc)).show(ui);
            });
            column().gap(14.).padding_top(28.).show(ui, |ui| {
                for (artwork, label) in [
                    (&lucide::LOCK, "Passwords and passkeys, filled in anywhere"),
                    (&lucide::CLOCK, "One-time codes, one click away"),
                    (
                        &lucide::TERMINAL,
                        "SSH keys that sign without leaving the vault",
                    ),
                ] {
                    ui.keyed(label, |ui| {
                        row().gap(12.).align(Align::Center).show(ui, |ui| {
                            column().size(30., 30.).shrink(0.).radius(8.).background(Color::Literal(0x131d36))
                                .border(1., Color::Literal(0x273b66)).center().show(ui, |ui| {
                                    line_icon(ui, artwork, 16., Color::Literal(0x60a5fa));
                                });
                            TextRole::Body.text(tr(label)).color(Color::Literal(0xcbd5e1)).show(ui);
                        });
                    });
                }
            });
        });
}

impl Warden {
    fn edit_login_server(&mut self) {
        if self.busy {
            return;
        }
        if self.login.password_step || !self.login.factors.is_empty() {
            self.back_to_email();
        }
        self.login.environment_error.clear();
        self.login.environment_open = true;
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_account(&mut self, ui: &mut Ui) {
        let auth = vault_layout::style(ui).auth;
        let width = (ui.viewport_width() - 48.).clamp(240., auth.card_width as f32);
        let focus = std::mem::take(&mut self.login.focus);
        self.login.sync_persisted_login_identity(ui, self.session.authenticated);
        let locked = self.login.lock_screen && self.login.factors.is_empty();
        let split = !locked && ui.viewport_width() >= 900.;
        row().size_full().show(ui, |ui| {
            if locked {
                effects::unlock_field(ui);
            } else if split {
                login_brand(ui, ui.viewport_width() * 0.44);
                column().width(1.).height_full().shrink(0.).background(EDGE).show(ui, |_| {});
            }
            let height = (ui.viewport_size()[1] - 48.).max(0.);
            scroll().width(0.).grow(1.).height_full()
                .background(if split { Color::Surface } else { Color::Rgba(0) }).show(ui, |ui| {
                    column().width_full().min_height(height).center().padding(24.).padding_top(40.)
                        .gap(20.).show(ui, |ui| {
                            column().width(width).gap(8.).padding_bottom(24.).show(ui, |ui| {
                                self.show_sign_in(ui, locked, focus);
                            });
                        });
                });
        });
    }

    #[rustfmt::skip]
    #[component]
    fn show_sign_in(&mut self, ui: &mut Ui, locked: bool, focus: bool) {
        if !locked
            && !self.login.password_step
            && self.login.factors.is_empty()
            && self.login.environment_open
        {
            match self.login.server_config(ui, self.busy) {
                Some(ServerAction::CopyError) => self.commands
                    .push(HostCommand::CopyError(self.login.environment_error.clone())),
                Some(ServerAction::Done) if self.validate_login_server() => {
                    self.login.persist_login_settings = true;
                    self.login.environment_open = false;
                }
                _ => {}
            }
        } else {
            self.show_login_card(ui, locked, focus);
        }

        let options = LoginOptions {
            switch_account: !self.saved_accounts.is_empty(),
            demo: !locked,
            recorder: self.settings.flight_status != crate::logging::Status::Unavailable,
        };
        match options.show(ui, self.busy) {
            Some(LoginAction::SwitchAccount) => self.accounts_modal_open = true,
            Some(LoginAction::BrowseDemo) => {
                self.lock();
                self.session.items = crate::model::demo_items();
                self.session.selected = "github".into();
                self.session.filter = "All Items".into();
                self.show_vault();
                self.notice.clear();
            }
            Some(LoginAction::Recorder) => {
                self.settings.flight_recorder_open = true;
                ui.request_rebuild();
            }
            None => {}
        }
    }

    #[rustfmt::skip]
    #[component]
    fn show_login_card(&mut self, ui: &mut Ui, locked: bool, focus: bool) {
        let tr = ui.translator();
        let auth = vault_layout::style(ui).auth;
        let (inset, gap) = if ui.viewport_size()[1] < 720. || ui.viewport_width() < 900. {
            (auth.compact_inset, auth.compact_gap)
        } else {
            (auth.inset, auth.gap)
        };
        surface().width_full().radius(14.).padding(inset as f32).gap(gap as f32).show(ui, |ui| {
            self.login.show_login_header(ui, locked);
            hairline_divider(ui);
            if !locked
                && login_server_identity(ui, &self.login.login_server_target(),
                    self.login.login_server_description(), self.busy)
            {
                self.edit_login_server();
            }
            if let Some(phrase) = self.login.device_login_phrase.as_deref() {
                device_approval(ui, phrase);
            } else if self.login.factors.is_empty() {
                if locked && !self.login.password_step {
                    if shadcn::button(tr("Sign in")).primary().width_full().show(ui).clicked() {
                        self.back_to_email();
                    }
                } else if !self.login.password_step {
                    if forms::email(ui, &mut self.login.email, self.busy, focus) {
                        self.continue_login();
                    }
                } else {
                    self.show_unlock(ui, locked, focus);
                }
            } else {
                match self.login.verification(ui, self.busy, focus) {
                    Some(VerificationAction::Changed) => {
                        self.error.clear();
                        self.notice.clear();
                    }
                    Some(VerificationAction::Submit) => self.submit_verification(),
                    Some(VerificationAction::SendEmail) => self.request(Request::SendEmail),
                    None => {}
                }
            }
            if self.busy || self.login.factors.is_empty() {
                self.login.show_login_progress(ui, !self.router.show(Page::Login));
            }
            if self.busy
                && shadcn::button(tr("Cancel sign-in")).icon(icons::get("close")).ghost().show(ui).clicked()
            {
                self.lock();
                self.notice = "Sign-in cancelled.".into();
            }
            if copyable_error(ui, &self.error) {
                self.commands.push(HostCommand::CopyError(self.error.clone()));
            }
            if !self.notice.is_empty() && !(locked && self.notice == "Vault locked.") {
                text(tr(&self.notice)).color(MUTED).show(ui);
            }
            if !locked
                && (self.login.password_step || !self.login.factors.is_empty())
                && !self.busy
                && shadcn::button(tr("Back")).ghost().icon(icons::get("arrow-left")).width_full().show(ui).clicked()
            {
                self.back_to_email();
            }
        });
    }

    #[rustfmt::skip]
    #[component]
    fn show_unlock(&mut self, ui: &mut Ui, locked: bool, focus: bool) {
        let tr = ui.translator();
        let available = locked
            && self.selected_cached_account().is_some_and(|account| self.pins.enabled(&account.id));
        let use_pin = available && !self.login.use_master_password;
        if use_pin {
            if self.login.pin_unlock(ui, self.busy, focus) {
                self.commands.push(HostCommand::Disconnect);
                self.request(Request::UnlockPin {
                    config: self.account_configuration(),
                    pin: self.login.unlock_pin.take(),
                });
            }
        } else {
            match self.login.password_login(ui, locked, focus, self.busy, self.has_cached_account(),
                !self.error.is_empty()) {
                Some(PasswordAction::Submit) => self.login(),
                Some(PasswordAction::Device) => self.login_with_device(),
                Some(PasswordAction::Reconnect) => self.reconnect(),
                None => {}
            }
        }
        if available
            && shadcn::button(if use_pin { tr("Use master password") } else { tr("Use PIN") }).ghost().width_full()
                .disabled(self.busy).show(ui).clicked()
        {
            self.login.use_master_password = use_pin;
            self.login.focus = true;
            self.login.password.clear();
            self.login.show_password = false;
            self.login.unlock_pin.clear();
            self.login.progress = Default::default();
            self.error.clear();
        }
        if plicowarden_sdk::biometric::SUPPORTED
            && self.selected_cached_account().is_some_and(|account| account.biometric_unlock)
            && shadcn::button(format!("Unlock with {}", plicowarden_sdk::biometric::NAME)).width_full()
                .disabled(self.busy).show(ui).clicked()
        {
            self.unlock_biometric();
        }
        if self.login.awaiting_biometric {
            TextRole::Body.text(crate::security::BIOMETRIC_PROMPT_HINT).color(MUTED).show(ui);
        }
    }
}

enum LoginAction {
    SwitchAccount,
    BrowseDemo,
    Recorder,
}

struct LoginOptions {
    switch_account: bool,
    demo: bool,
    recorder: bool,
}

impl LoginOptions {
    #[rustfmt::skip]
    #[component]
    fn show(self, ui: &mut Ui, busy: bool) -> Option<LoginAction> {
        let tr = ui.translator();
        let mut action = None;
        if self.switch_account
            && shadcn::button(tr("Switch account")).ghost().width_full().disabled(busy).show(ui).clicked()
        {
            action = Some(LoginAction::SwitchAccount);
        }
        if self.demo
            && shadcn::button(tr("Browse demo vault")).icon(icons::get("grid")).ghost().width_full().disabled(busy)
                .show(ui).clicked()
        {
            action = Some(LoginAction::BrowseDemo);
        }
        if self.recorder
            && shadcn::button(tr("Flight Recorder")).ghost().width_full().show(ui).clicked()
        {
            action = Some(LoginAction::Recorder);
        }
        action
    }
}

#[rustfmt::skip]
#[component]
fn device_approval(ui: &mut Ui, phrase: &str) {
    let tr = ui.translator();
    if phrase.is_empty() {
        text(tr("Sending sign-in request…")).show(ui);
    } else {
        text(tr(
            "Check the fingerprint phrase on your other device, then approve the request there.",
        )).color(MUTED).show(ui);
        text(tr("Fingerprint phrase")).weight(600).show(ui);
        column().width_full().selectable(true).show(ui, |ui| {
            TextRole::Title3.text(phrase).show(ui);
        });
        text(tr("Waiting for approval…")).color(MUTED).show(ui);
    }
}
