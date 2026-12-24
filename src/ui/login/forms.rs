use super::*;

pub(super) enum PasswordAction {
    Submit,
    Device,
    Reconnect,
}
pub(super) enum VerificationAction {
    Submit,
    SendEmail,
    Changed,
}

#[rustfmt::skip]
#[component]
pub(super) fn email(ui: &mut Ui, email: &mut String, busy: bool, focus: bool) -> bool {
    let submitted = column().width_full().gap(8.).show(ui, |ui| {
        TextRole::Label.text(ui.msg("Email address")).color(INK).show(ui);
        radix::form_field(text_input(ui.msg("Email address"), email)).autofocus(true).request_focus(focus)
            .placeholder("you@example.com").width_full().disabled(busy).show(ui).submitted()
    }).inner;
    radix::form_button(ui.msg("Continue")).primary().radius(RADIUS).corner_smoothing(1.).elevation(Elevation::CONTROL)
        .width_full().disabled(busy || email.trim().is_empty()).show(ui).clicked()
        || submitted
}

impl LoginState {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_login_header(&self, ui: &mut Ui, locked: bool) {
        let verifying = !self.factors.is_empty();
        let (icon, title) = if verifying {
            ("shield", "Verify your identity")
        } else if locked {
            ("lock", "Vault locked")
        } else {
            (
                if self.password_step { "key" } else { "shield" },
                "Welcome back",
            )
        };
        row().width_full().align(Align::Center).gap(14.).show(ui, |ui| {
            column().size(44., 44.).shrink(0.).radius(12.).background(accent_soft(ui)).center()
                .show(ui, |ui| glyph(ui, icon, 22., Color::Accent));
            column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                TextRole::LargeTitle.emphasized().text(ui.msg(title)).color(INK).show(ui);
                if self.password_step {
                    TextRole::Body.text(&self.email).color(if locked { INK } else { MUTED }).ellipsis(true)
                        .show(ui);
                    if locked {
                        TextRole::Callout.text(self.login_server_target()).color(MUTED).ellipsis(true).show(ui);
                    }
                } else if !verifying {
                    TextRole::Body.text(ui.msg(if locked {
                        "Sign in to open your vault."
                    } else {
                        "Sign in to your Plicowarden vault."
                    })).color(MUTED).show(ui);
                }
            });
        });
    }

    #[rustfmt::skip]
    #[component]
    pub(super) fn pin_unlock(&self, ui: &mut Ui, busy: bool, focus: bool) -> bool {
        let submitted = column().width_full().gap(8.).show(ui, |ui| {
            TextRole::Label.text("PIN").color(INK).show(ui);
            let placeholder = ui.msg("Enter PIN");
            buffer_input(ui, "PIN", &self.unlock_pin, |input| {
                radix::form_field(input).autofocus(true).request_focus(focus).placeholder(placeholder).width_full()
                    .disabled(busy)
            }).submitted()
        }).inner;
        let ready = !busy && !self.unlock_pin.is_empty();
        let clicked = radix::form_button(if busy { ui.msg("Unlocking…") } else { ui.msg("Unlock") }).primary()
            .width_full().disabled(!ready).show(ui).clicked();

        ready && (submitted || clicked)
    }

    #[rustfmt::skip]
    #[component]
    pub(super) fn password_login(
        &mut self,
        ui: &mut Ui,
        locked: bool,
        focus: bool,
        busy: bool,
        cached: bool,
        has_error: bool,
    ) -> Option<PasswordAction> {
        let mut action = None;
        column().width_full().gap(8.).show(ui, |ui| {
            TextRole::Label.text(ui.msg("Master password")).color(INK).show(ui);
            let submitted = reveal_password_input(ui, "Master password", &self.password, &mut self.show_password,
                ("Show master password", "Hide master password"), busy,
                |input| input.autofocus(true).request_focus(focus)).submitted();
            if submitted {
                action = Some(PasswordAction::Submit);
            }
        });
        if radix::form_button(if busy {
            if locked { ui.msg("Unlocking…") } else { ui.msg("Logging in…") }
        } else if cached { ui.msg("Unlock") } else { ui.msg("Sign in") }).primary().radius(RADIUS).corner_smoothing(1.)
            .elevation(Elevation::CONTROL).width_full().disabled(busy || self.password.is_empty()).show(ui).clicked()
        {
            action = Some(PasswordAction::Submit);
        }
        column().width_full().gap(4.).show(ui, |ui| {
            if radix::form_button(ui.msg("Log in with another device")).width_full().disabled(busy).show(ui).clicked() {
                action = Some(PasswordAction::Device);
            }
            if (cached || has_error)
                && radix::form_button(ui.msg("Connect to server instead")).ghost().width_full()
                    .disabled(busy || self.password.is_empty()).show(ui).clicked()
            {
                action = Some(PasswordAction::Reconnect);
            }
        });

        action
    }

    #[rustfmt::skip]
    #[component]
    pub(super) fn verification(
        &mut self,
        ui: &mut Ui,
        busy: bool,
        focus: bool,
    ) -> Option<VerificationAction> {
        let mut action = None;
        let previous = self.factor.clone();
        let choices: Vec<_> = self.factors.iter().map(|p| (factor_id(p.id).to_owned(), p.label.to_owned())).collect();
        column().width_full().disabled(busy).show(ui, |ui| {
            picker(ui, "Verification method", &mut self.factor, &choices);
        });
        if previous != self.factor {
            self.otp.clear();

            action = Some(VerificationAction::Changed);
            self.focus = true;
        }
        let choice = self.factors.iter().find(|p| factor_id(p.id) == self.factor);
        let supported = choice.is_some_and(|p| p.supported);
        if let Some(hint) = choice.and_then(|p| p.hint.as_deref()) {
            TextRole::Body.text(hint).color(MUTED).show(ui);
        }
        if supported {
            let submitted = column().width_full().gap(8.).show(ui, |ui| {
                TextRole::Label.text(ui.msg("Verification code")).color(INK).show(ui);
                buffer_input(ui, "Verification code", &self.otp, |input| {
                    radix::form_field(input).autofocus(true).request_focus(focus).width_full().disabled(busy)
                }).submitted()
            }).inner;
            if radix::form_button(if busy { ui.msg("Verifying…") } else { ui.msg("Verify") }).primary().radius(RADIUS)
                .corner_smoothing(1.).elevation(Elevation::CONTROL).width_full().disabled(busy || self.otp.is_empty())
                .show(ui).clicked()
                || submitted
            {
                action = Some(VerificationAction::Submit);
            }
        } else {
            text(ui.msg("This method is not available in Plicowarden. Choose another verification method or go back."))
                .color(Color::Warning).show(ui);
        }
        if self.factor == "email"
            && radix::form_button(ui.msg("Send email code")).icon(icons::get("mail")).ghost().disabled(busy).show(ui)
                .clicked()
        {
            action = Some(VerificationAction::SendEmail);
        }

        action
    }
}
