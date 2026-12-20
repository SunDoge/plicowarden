use crate::{
    icons,
    model::{HostCommand, Page, Warden, factor_id},
    ui::*,
};
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

#[component]
fn region_selector(ui: &mut Ui, selected: &mut usize, disabled: bool) {
    row()
        .gap(2.)
        .padding(4.)
        .radius(RADIUS)
        .background(Color::Control)
        .show(ui, |ui| {
            for (index, label) in ["Self-hosted", "Bitwarden US", "Bitwarden EU"]
                .iter()
                .enumerate()
            {
                ui.keyed(index as u64, |ui| {
                    let control = ControlSize::Large
                        .button(ui.msg(label))
                        .height(30.)
                        .padding_x(8.)
                        .radius(RADIUS)
                        .font_size(13.);
                    let control = if *selected == index {
                        control.background(Color::Panel).border(1., EDGE)
                    } else {
                        control.ghost()
                    };
                    if control.disabled(disabled).show(ui).clicked() {
                        *selected = index;
                    }
                });
            }
        });
}

fn compact_server_target(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return "Choose a server".into();
    }
    plicowarden_sdk::server::validate_url(value)
        .unwrap_or_else(|_| value.trim_end_matches('/').to_owned())
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

#[component]
fn login_server_identity(ui: &mut Ui, target: &str, description: &str, disabled: bool) -> bool {
    let mut change = false;
    inset_card()
        .width_full()
        .padding_x(12.)
        .padding_y(9.)
        .gap(10.)
        .show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(10.)
                .show(ui, |ui| {
                    column()
                        .size(30., 30.)
                        .shrink(0.)
                        .radius(RADIUS)
                        .center()
                        .background(Color::Panel)
                        .border(1., EDGE)
                        .show(ui, |ui| {
                            glyph(ui, "globe", 15., Color::Accent);
                        });
                    column()
                        .width(0.)
                        .grow(1.)
                        .min_width(0.)
                        .gap(2.)
                        .show(ui, |ui| {
                            TextRole::Body
                                .text(target)
                                .weight(650)
                                .color(INK)
                                .ellipsis(true)
                                .show(ui);
                            TextRole::Subheadline
                                .text(description)
                                .color(MUTED)
                                .ellipsis(true)
                                .show(ui);
                        });
                    if ControlSize::Large
                        .button(ui.msg("Change server"))
                        .ghost()
                        .height(28.)
                        .padding_x(8.)
                        .disabled(disabled)
                        .show(ui)
                        .clicked()
                    {
                        change = true;
                    }
                });
        });
    change
}

#[component]
fn login_brand(ui: &mut Ui, width: f32) {
    column()
        .width(width.clamp(280., 560.))
        .height_full()
        .shrink(0.)
        .position(plico::Position::Relative)
        .padding_x(48.)
        .padding_top(64.)
        .padding_bottom(48.)
        .justify(Justify::Center)
        .background(Color::Literal(0x090e1c))
        .show(ui, |ui| {
            effects::login_vault_field(ui);
            column()
                .size(52., 52.)
                .radius(14.)
                .corner_smoothing(1.)
                .background(Color::Literal(0x162447))
                .border(1., Color::Literal(0x3b82f6))
                .elevation(Elevation {
                    contact: Some(plico::BoxShadow {
                        offset_x: 0.,
                        offset_y: 6.,
                        blur: 20.,
                        spread: -2.,
                        color: Color::Literal(0x2563eb),
                        opacity: 0.45,
                    }),
                    ambient: None,
                })
                .center()
                .show(ui, |ui| {
                    glyph(ui, "shield", 24., Color::Literal(0x93c5fd));
                });
            column().gap(4.).padding_top(24.).show(ui, |ui| {
                TextRole::Headline
                    .text("Plicowarden")
                    .color(Color::Literal(0x60a5fa))
                    .show(ui);
                TextRole::LargeTitle
                    .emphasized()
                    .text(ui.msg("Every login,"))
                    .color(Color::Literal(0xf8fafc))
                    .show(ui);
                TextRole::LargeTitle
                    .emphasized()
                    .text(ui.msg("behind one door."))
                    .color(Color::Literal(0xf8fafc))
                    .show(ui);
            });
            column().gap(14.).padding_top(28.).show(ui, |ui| {
                for (icon_name, label) in [
                    ("lock", "Passwords and passkeys, filled in anywhere"),
                    ("clock", "One-time codes, one click away"),
                    ("terminal", "SSH keys that sign without leaving the vault"),
                ] {
                    ui.keyed(label, |ui| {
                        row().gap(12.).align(Align::Center).show(ui, |ui| {
                            column()
                                .size(30., 30.)
                                .shrink(0.)
                                .radius(8.)
                                .background(Color::Literal(0x131d36))
                                .border(1., Color::Literal(0x273b66))
                                .center()
                                .show(ui, |ui| {
                                    glyph(ui, icon_name, 14., Color::Literal(0x60a5fa));
                                });
                            TextRole::Body
                                .text(ui.msg(label))
                                .color(Color::Literal(0xcbd5e1))
                                .show(ui);
                        });
                    });
                }
            });
        });
}

impl Warden {
    pub(crate) fn login_server_target(&self) -> String {
        match self.region.as_str() {
            "us" => "bitwarden.com".into(),
            "eu" => "bitwarden.eu".into(),
            _ => compact_server_target(if !self.server.trim().is_empty() {
                &self.server
            } else if !self.identity_url.trim().is_empty() {
                &self.identity_url
            } else {
                &self.api_url
            }),
        }
    }

    fn login_server_description(&self) -> &'static str {
        match self.region.as_str() {
            "us" => "Bitwarden · United States",
            "eu" => "Bitwarden · Europe",
            _ if self.server.trim().is_empty() => "Self-hosted · custom endpoints",
            _ => "Self-hosted server",
        }
    }

    fn edit_login_server(&mut self) {
        if self.busy {
            return;
        }
        if self.login_password_step || !self.factors.is_empty() {
            self.back_to_email();
        }
        self.environment_error.clear();
        self.environment_open = true;
    }

    fn sync_persisted_login_identity(&mut self, ui: &mut Ui) {
        // Login identity persists across launches (the host's persisted
        // state file): the remembered email, the chosen region and the
        // self-hosted server URL with its endpoint overrides. The secret
        // never persists - only what the user would retype anyway.
        if self.lock_screen || self.authenticated || self.login_password_step || self.adding_account
        {
            return;
        }
        let remembered_email = ui.persisted_state("login.email", String::new);
        if self.email.is_empty() {
            self.email = remembered_email.read().clone();
        }
        let region = ui.persisted_state("login.region", || "us".to_owned());
        if self.region == "us" {
            self.region = region.read().clone();
        }
        let server = ui.persisted_state("login.server", String::new);
        if self.server.is_empty() {
            self.server = server.read().clone();
        }
        let advanced_urls = ui.persisted_state("login.endpoints", || {
            (String::new(), String::new(), String::new())
        });
        if self.api_url.is_empty() && self.identity_url.is_empty() && self.icons_url.is_empty() {
            (self.api_url, self.identity_url, self.icons_url) = advanced_urls.read().clone();
        }
        // Persist only real changes. Writing the same value every frame
        // rebuilds the login view and drops an input selection (Ctrl+A)
        // between a focus and the following edit key.
        if self.persist_login_email {
            remembered_email.set(self.email.clone());
            self.persist_login_email = false;
        }
        if self.persist_login_settings {
            region.set(self.region.clone());
            server.set(self.server.clone());
            advanced_urls.set((
                self.api_url.clone(),
                self.identity_url.clone(),
                self.icons_url.clone(),
            ));
            self.persist_login_settings = false;
        }
    }

    #[component]
    pub(crate) fn show_account(&mut self, ui: &mut Ui) {
        let width = (ui.viewport_width() - 48.).clamp(240., 432.);
        let top = if ui.viewport_size()[1] < 760. { 24 } else { 48 };
        let focus = std::mem::take(&mut self.login_focus);
        self.sync_persisted_login_identity(ui);
        let locked = self.lock_screen && self.factors.is_empty();
        let split = !locked && ui.viewport_width() >= 900.;
        row().size_full().show(ui, |ui| {
            if locked {
                effects::unlock_field(ui);
            } else if split {
                login_brand(ui, ui.viewport_width() * 0.44);
                column()
                    .width(1.)
                    .height_full()
                    .shrink(0.)
                    .background(EDGE)
                    .show(ui, |_| {});
            }
            let height = (ui.viewport_size()[1] - 48.).max(0.);
            scroll()
                .width(0.)
                .grow(1.)
                .height_full()
                .background(if split {
                    Color::Surface
                } else {
                    Color::Rgba(0)
                })
                .show(ui, |ui| {
                    column()
                        .width_full()
                        .min_height(height)
                        .center()
                        .padding(24.)
                        .padding_top(if split { 40. } else { top as f32 })
                        .gap(20.)
                        .show(ui, |ui| {
                            if !split && !locked {
                                row().gap(10.).align(Align::Center).show(ui, |ui| {
                                    glyph(ui, "shield", 24., Color::Accent);
                                    TextRole::Title1
                                        .emphasized()
                                        .text("Plicowarden")
                                        .color(INK)
                                        .show(ui);
                                });
                            }
                            column()
                                .width(width)
                                .gap(16.)
                                .padding_bottom(24.)
                                .show(ui, |ui| {
                                    self.show_login_header(ui, locked, split);
                                    self.show_login_card(ui, locked, focus);
                                    if !locked
                                        && !self.login_password_step
                                        && self.factors.is_empty()
                                        && self.environment_open
                                    {
                                        self.show_server_config_card(ui);
                                    }
                                    if !self.saved_accounts.is_empty()
                                        && ControlSize::Large
                                            .button(ui.msg("Switch account"))
                                            .ghost()
                                            .width_full()
                                            .disabled(self.busy)
                                            .show(ui)
                                            .clicked()
                                    {
                                        self.accounts_modal_open = true;
                                    }
                                    if !locked
                                        && ControlSize::Large
                                            .button(ui.msg("Browse demo vault"))
                                            .icon(icons::get("grid"))
                                            .ghost()
                                            .width_full()
                                            .disabled(self.busy)
                                            .show(ui)
                                            .clicked()
                                    {
                                        self.lock();
                                        self.items = crate::model::demo_items();
                                        self.selected = "github".into();
                                        self.filter = "All Items".into();
                                        self.show_vault();
                                        self.notice.clear();
                                    }
                                    if self.flight_status != crate::logging::Status::Unavailable
                                        && ControlSize::Large
                                            .button(ui.msg("Flight Recorder"))
                                            .ghost()
                                            .width_full()
                                            .show(ui)
                                            .clicked()
                                    {
                                        self.flight_recorder_open = true;
                                        ui.request_rebuild();
                                    }
                                });
                        });
                });
        });
    }

    #[component]
    fn show_login_header(&self, ui: &mut Ui, locked: bool, split: bool) {
        column()
            .width_full()
            .align(Align::Center)
            .gap(6.)
            .show(ui, |ui| {
                if locked {
                    column()
                        .size(52., 52.)
                        .radius(12.)
                        .background(Color::Control)
                        .border(1., EDGE)
                        .center()
                        .show(ui, |ui| {
                            glyph(ui, "lock", 24., INK);
                        });
                } else if self.login_password_step || !split {
                    column()
                        .size(44., 44.)
                        .radius(12.)
                        .background(Color::Selection)
                        .border(1., ui.theme().subtle_border(Color::Accent))
                        .center()
                        .show(ui, |ui| {
                            glyph(
                                ui,
                                if self.login_password_step {
                                    "key"
                                } else {
                                    "shield"
                                },
                                22.,
                                Color::Accent,
                            );
                        });
                }
                TextRole::Title1
                    .emphasized()
                    .text(if !self.factors.is_empty() {
                        ui.msg("Verify your identity")
                    } else if locked {
                        ui.msg("Vault locked")
                    } else {
                        ui.msg("Welcome back")
                    })
                    .color(INK)
                    .show(ui);
                if locked && self.login_password_step {
                    TextRole::Title3
                        .emphasized()
                        .text(&self.email)
                        .color(INK)
                        .show(ui);
                    TextRole::Callout
                        .text(self.login_server_target())
                        .color(MUTED)
                        .show(ui);
                } else if locked {
                    TextRole::Body
                        .text(ui.msg("Sign in to open your vault."))
                        .color(MUTED)
                        .show(ui);
                } else if self.login_password_step {
                    TextRole::Body.text(&self.email).color(MUTED).show(ui);
                } else if self.factors.is_empty() {
                    TextRole::Body
                        .text(ui.msg("Sign in to your Plicowarden vault."))
                        .color(MUTED)
                        .show(ui);
                }
            });
    }

    #[component]
    fn show_pin_unlock(&mut self, ui: &mut Ui, focus: bool) {
        column().width_full().gap(8.).show(ui, |ui| {
            TextRole::Label.text("PIN").color(INK).show(ui);
            let placeholder = ui.msg("Enter PIN");
            let submitted = buffer_input(ui, "PIN", &self.unlock_pin, |input| {
                ControlSize::Large
                    .field(input)
                    .autofocus(true)
                    .request_focus(focus)
                    .placeholder(placeholder)
                    .width_full()
                    .disabled(self.busy)
            })
            .submitted();
            let ready = !self.busy && !self.unlock_pin.is_empty();
            let clicked = ControlSize::Large
                .button(if self.busy {
                    ui.msg("Unlocking…")
                } else {
                    ui.msg("Unlock")
                })
                .primary()
                .width_full()
                .disabled(!ready)
                .show(ui)
                .clicked();
            if ready && (submitted || clicked) {
                self.commands.push(HostCommand::Disconnect);
                self.request(Request::UnlockPin {
                    config: self.account_configuration(),
                    pin: self.unlock_pin.take(),
                });
            }
        });
    }

    #[component]
    fn show_password_login(&mut self, ui: &mut Ui, locked: bool, focus: bool) {
        column().width_full().gap(8.).show(ui, |ui| {
            TextRole::Label
                .text(ui.msg("Master password"))
                .color(INK)
                .show(ui);
            let submitted = reveal_password_input(
                ui,
                "Master password",
                &self.password,
                &mut self.login_show_password,
                ("Show master password", "Hide master password"),
                self.busy,
                |input| input.autofocus(true).request_focus(focus),
            )
            .submitted();
            if submitted {
                self.login();
            }
        });
        if ControlSize::Large
            .button(if self.busy {
                if locked {
                    ui.msg("Unlocking…")
                } else {
                    ui.msg("Logging in…")
                }
            } else if self.has_cached_account() {
                ui.msg("Unlock")
            } else {
                ui.msg("Sign in")
            })
            .primary()
            .radius(RADIUS)
            .corner_smoothing(1.)
            .elevation(Elevation::CONTROL)
            .width_full()
            .disabled(self.busy || self.password.is_empty())
            .show(ui)
            .clicked()
        {
            self.login();
        }
        if ControlSize::Large
            .button(ui.msg("Log in with another device"))
            .ghost()
            .width_full()
            .disabled(self.busy)
            .show(ui)
            .clicked()
        {
            self.login_with_device();
        }
        if (self.has_cached_account() || !self.error.is_empty())
            && ControlSize::Large
                .button(ui.msg("Connect to server instead"))
                .ghost()
                .width_full()
                .disabled(self.busy || self.password.is_empty())
                .show(ui)
                .clicked()
        {
            self.reconnect();
        }
    }

    #[component]
    fn show_login_card(&mut self, ui: &mut Ui, locked: bool, focus: bool) {
        surface().width_full().padding(24.).gap(16.).show(ui, |ui| {
            let server_target = self.login_server_target();
            let server_description = self.login_server_description();
            if !locked && login_server_identity(ui, &server_target, server_description, self.busy) {
                self.edit_login_server();
            }
            if let Some(phrase) = self.device_login_phrase.clone() {
                if phrase.is_empty() {
                    text(ui.msg("Sending sign-in request…")).show(ui);
                } else {
                    text(
                        ui.msg("Check the fingerprint phrase on your other device, then approve the request there."),
                    )
                    .color(MUTED)
                    .show(ui);
                    text(ui.msg("Fingerprint phrase")).weight(600).show(ui);
                    column().width_full().selectable(true).show(ui, |ui| {
                        TextRole::Title3.text(&phrase).show(ui);
                    });
                    text(ui.msg("Waiting for approval…")).color(MUTED).show(ui);
                }
            } else if self.factors.is_empty() {
                if locked && !self.login_password_step {
                    if ControlSize::Large.button(ui.msg("Sign in")).primary().width_full().show(ui).clicked() {
                        self.back_to_email();
                    }
                } else if !self.login_password_step {
                    column().width_full().gap(8.).show(ui, |ui| {
                        TextRole::Label.text(ui.msg("Email address"))
                            .color(INK)
                            .show(ui);
                        let submitted = text_input(ui.msg("Email address"), &mut self.email)
                            .autofocus(true)
                            .request_focus(focus)
                            .placeholder("you@example.com")
                            .width_full()
                            .disabled(self.busy)
                            .show(ui)
                            .submitted();
                        if submitted {
                            self.continue_login();
                        }
                    });
                    if ControlSize::Large.button(ui.msg("Continue"))
                        .primary()
                        .radius(RADIUS)
                        .corner_smoothing(1.)
                        .elevation(Elevation::CONTROL)
                        .width_full()
                        .disabled(self.busy || self.email.trim().is_empty())
                        .show(ui)
                        .clicked()
                    {
                        self.continue_login();
                    }
                } else {
                    let available = locked && self.selected_cached_account()
                        .is_some_and(|account| self.pins.enabled(&account.id));
                    let use_pin = available && !self.use_master_password;
                    if use_pin {
                        self.show_pin_unlock(ui, focus);
                    } else {
                        self.show_password_login(ui, locked, focus);
                    }
                    if available
                        && ControlSize::Large.button(if use_pin { ui.msg("Use master password") } else { ui.msg("Use PIN") })
                            .ghost()
                            .width_full()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                    {
                        self.use_master_password = use_pin;
                        self.login_focus = true;
                        self.password.clear();
                        self.login_show_password = false;
                        self.unlock_pin.clear();
                        self.login_progress = Default::default();
                        self.error.clear();
                    }
                    if plicowarden_sdk::biometric::SUPPORTED
                        && self
                            .selected_cached_account()
                            .is_some_and(|account| account.biometric_unlock)
                        && ControlSize::Large.button(format!("Unlock with {}", plicowarden_sdk::biometric::NAME))
                            .width_full()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                    {
                        self.unlock_biometric();
                    }
                    if self.awaiting_biometric {
                        TextRole::Body.text(crate::security::BIOMETRIC_PROMPT_HINT)
                            .color(MUTED)
                            .show(ui);
                    }
                }
            } else {
                let previous = self.factor.clone();
                let choices: Vec<_> = self
                    .factors
                    .iter()
                    .map(|p| (factor_id(p.id).to_owned(), p.label.to_owned()))
                    .collect();
                column().width_full().disabled(self.busy).show(ui, |ui| {
                    picker(ui, "Verification method", &mut self.factor, &choices);
                });
                if previous != self.factor {
                    self.otp.clear();
                    self.error.clear();
                    self.notice.clear();
                    self.login_focus = true;
                }
                let choice = self.factors.iter().find(|p| factor_id(p.id) == self.factor);
                let supported = choice.is_some_and(|p| p.supported);
                if let Some(hint) = choice.and_then(|p| p.hint.as_deref()) {
                    TextRole::Body.text(hint).color(MUTED).show(ui);
                }
                if supported {
                    TextRole::Label.text(ui.msg("Verification code"))
                        .color(INK)
                        .show(ui);
                    let submitted = buffer_input(ui, "Verification code", &self.otp, |input| {
                        input
                            .autofocus(true)
                            .request_focus(focus)
                            .width_full()
                            .disabled(self.busy)
                    })
                    .submitted();
                    if ControlSize::Large.button(if self.busy { ui.msg("Verifying…") } else { ui.msg("Verify") })
                        .primary()
                        .radius(RADIUS)
                        .corner_smoothing(1.)
                        .elevation(Elevation::CONTROL)
                        .width_full()
                        .disabled(self.busy || self.otp.is_empty())
                        .show(ui)
                        .clicked()
                        || submitted
                    {
                        self.submit_verification();
                    }
                } else {
                    text(ui.msg("This method is not available in Plicowarden. Choose another verification method or go back."))
                        .color(Color::Warning)
                        .show(ui);
                }
                if self.factor == "email"
                    && ControlSize::Large.button(ui.msg("Send email code"))
                        .icon(icons::get("mail"))
                        .ghost()
                        .disabled(self.busy)
                        .show(ui)
                        .clicked()
                {
                    self.request(Request::SendEmail);
                }
            }
            self.show_login_progress(ui);
            if self.busy
                && ControlSize::Large.button(ui.msg("Cancel sign-in"))
                    .icon(icons::get("close"))
                    .ghost()
                    .show(ui)
                    .clicked()
            {
                self.lock();
                self.notice = "Sign-in cancelled.".into();
            }
            if copyable_error(ui, &self.error) {
                self.commands
                    .push(HostCommand::CopyError(self.error.clone()));
            }
            if !self.notice.is_empty() && !(locked && self.notice == "Vault locked.") {
                text(ui.msg(&self.notice)).color(MUTED).show(ui);
            }
            if !locked
                && (self.login_password_step || !self.factors.is_empty())
                && !self.busy
                && ControlSize::Large.button(ui.msg("Back")).width_full().height(32.).show(ui).clicked()
            {
                self.back_to_email();
            }
        });
    }

    #[component]
    fn show_server_config_card(&mut self, ui: &mut Ui) {
        surface().padding(20.).gap(12.).show(ui, |ui| {
            TextRole::Title3
                .emphasized()
                .text(ui.msg("Server"))
                .show(ui);
            let mut region = match self.region.as_str() {
                "us" => 1,
                "eu" => 2,
                _ => 0,
            };
            region_selector(ui, &mut region, self.busy);
            let next_region = ["self-hosted", "us", "eu"][region.min(2)];
            if self.region != next_region {
                self.environment_error.clear();
            }
            self.region = next_region.into();
            if self.region == "self-hosted" {
                TextRole::Label.text(ui.msg("Server URL")).show(ui);
                text_input(ui.msg("Server URL"), &mut self.server)
                    .placeholder("https://vault.example.com")
                    .width_full()
                    .disabled(self.busy)
                    .show(ui);
                checkbox(ui.msg("Custom service endpoints"), &mut self.advanced).show(ui);
                if self.advanced {
                    for (label, value) in [
                        ("API URL", &mut self.api_url),
                        ("Identity URL", &mut self.identity_url),
                        ("Icons URL", &mut self.icons_url),
                    ] {
                        TextRole::Body.text(ui.msg(label)).color(MUTED).show(ui);
                        text_input(ui.msg(label), value)
                            .placeholder(ui.msg("Optional override"))
                            .width_full()
                            .disabled(self.busy)
                            .show(ui);
                    }
                }
            }
            if copyable_error(ui, &self.environment_error) {
                self.commands
                    .push(HostCommand::CopyError(self.environment_error.clone()));
            }
            if ControlSize::Large
                .button(ui.msg("Done"))
                .radius(RADIUS)
                .icon(icons::get("check"))
                .width_full()
                .show(ui)
                .clicked()
                && self.validate_login_server()
            {
                self.persist_login_settings = true;
                self.environment_open = false;
            }
        });
    }

    #[component]
    pub(crate) fn show_login_progress(&mut self, ui: &mut Ui) {
        if !self.login_progress.visible || self.login_progress.steps.is_empty() {
            return;
        }
        let mut hide = false;
        column()
            .width_full()
            .gap(10.)
            .padding(12.)
            .radius(RADIUS)
            .background(Color::Control)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        column()
                            .width(0.)
                            .grow(1.)
                            .min_width(0.)
                            .gap(2.)
                            .show(ui, |ui| {
                                TextRole::Label.text(ui.msg("Connection progress")).show(ui);
                                TextRole::Subheadline
                                    .text(format!("Target · {}", self.login_server_target()))
                                    .color(MUTED)
                                    .ellipsis(true)
                                    .show(ui);
                            });
                        if !self.router.show(Page::Login)
                            && ControlSize::Large
                                .button(ui.msg("Hide progress"))
                                .ghost()
                                .height(28.)
                                .show(ui)
                                .clicked()
                        {
                            hide = true;
                        }
                    });
                self.show_progress_steps(ui);
            });
        if hide {
            self.login_progress.visible = false;
        }
    }

    /// The stage rows shared by the login block and the floating sync card.
    #[component]
    pub(crate) fn show_progress_steps(&self, ui: &mut Ui) {
        use crate::login_progress::StepState;
        for (index, step) in self.login_progress.steps.iter().cloned().enumerate() {
            ui.keyed(index as u64, |ui| {
                let color = match step.state {
                    StepState::Complete => Color::Success,
                    StepState::Failed => Color::Danger,
                    _ => MUTED,
                };
                row()
                    .width_full()
                    .gap(10.)
                    .align(Align::Center)
                    .show(ui, |ui| {
                        if step.state == StepState::Loading {
                            spinner(ui, 16.);
                        } else {
                            glyph(
                                ui,
                                if step.state == StepState::Complete {
                                    "check"
                                } else if step.state == StepState::Failed {
                                    "close"
                                } else {
                                    "clock"
                                },
                                16.,
                                color,
                            );
                        }
                        column().width(0.).grow(1.).show(ui, |ui| {
                            TextRole::Body
                                .text(if step.state == StepState::Loading {
                                    ui.msg(step.stage.label())
                                } else {
                                    step.stage.title()
                                })
                                .color(color)
                                .show(ui);
                        });
                        TextRole::Callout
                            .text(match step.state {
                                StepState::Pending => "Pending",
                                StepState::Loading => "In progress",
                                StepState::Complete => "Done",
                                StepState::Failed => "Failed",
                                StepState::Waiting => "Verification required",
                                StepState::Paused => "Paused",
                            })
                            .color(color)
                            .show(ui);
                    });
            });
        }
    }
}
