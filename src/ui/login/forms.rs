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
    let tr = ui.translator();
    let submitted = column().width_full().gap(8.).show(ui, |ui| {
        TextRole::Label.text(tr("Email address")).color(INK).show(ui);
        shadcn::field(text_input(tr("Email address"), email)).autofocus(true).request_focus(focus)
            .placeholder("you@example.com").width_full().disabled(busy).show(ui).submitted()
    }).inner;
    shadcn::button(tr("Continue")).primary().radius(RADIUS).corner_smoothing(1.).elevation(Elevation::CONTROL)
        .width_full().disabled(busy || email.trim().is_empty()).show(ui).clicked()
        || submitted
}

impl LoginState {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_login_header(&self, ui: &mut Ui, locked: bool) {
        let tr = ui.translator();
        let verifying = !self.factors.is_empty();
        let (icon, title) = if verifying {
            (&lucide::SHIELD_CHECK, "Verify your identity")
        } else if locked {
            (&lucide::LOCK, "Vault locked")
        } else {
            (
                if self.password_step { &lucide::KEY_ROUND } else { &lucide::SHIELD },
                "Welcome back",
            )
        };
        row().width_full().align(Align::Center).gap(14.).show(ui, |ui| {
            column().size(44., 44.).shrink(0.).radius(12.).background(accent_soft(ui)).center().show(ui, |ui| {
                line_icon(ui, icon, 26., Color::Accent);
            });
            column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                TextRole::LargeTitle.emphasized().text(tr(title)).color(INK).show(ui);
                if self.password_step {
                    TextRole::Body.text(&self.email).color(if locked { INK } else { MUTED }).ellipsis(true)
                        .show(ui);
                    if locked {
                        TextRole::Callout.text(self.login_server_target()).color(MUTED).ellipsis(true).show(ui);
                    }
                } else if !verifying {
                    TextRole::Body.text(tr(if locked {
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
        let tr = ui.translator();
        let submitted = column().width_full().gap(8.).show(ui, |ui| {
            TextRole::Label.text("PIN").color(INK).show(ui);
            let placeholder = tr("Enter PIN");
            buffer_input(ui, "PIN", &self.unlock_pin, |input| {
                shadcn::field(input).autofocus(true).request_focus(focus).placeholder(placeholder).width_full()
                    .disabled(busy)
            }).submitted()
        }).inner;
        let ready = !busy && !self.unlock_pin.is_empty();
        let clicked = shadcn::button(if busy { tr("Unlocking…") } else { tr("Unlock") }).primary().width_full()
            .disabled(!ready).show(ui).clicked();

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
        let tr = ui.translator();
        let mut action = None;
        column().width_full().gap(8.).show(ui, |ui| {
            TextRole::Label.text(tr("Master password")).color(INK).show(ui);
            let submitted = reveal_password_input(ui, "Master password", &self.password, &mut self.show_password,
                ("Show master password", "Hide master password"), busy,
                |input| input.autofocus(true).request_focus(focus)).submitted();
            if submitted {
                action = Some(PasswordAction::Submit);
            }
        });
        if shadcn::button(if busy {
            if locked { tr("Unlocking…") } else { tr("Logging in…") }
        } else if cached { tr("Unlock") } else { tr("Sign in") }).primary().radius(RADIUS).corner_smoothing(1.)
            .elevation(Elevation::CONTROL).width_full().disabled(busy || self.password.is_empty()).show(ui).clicked()
        {
            action = Some(PasswordAction::Submit);
        }
        column().width_full().gap(4.).show(ui, |ui| {
            if shadcn::button(tr("Log in with another device")).width_full().disabled(busy).show(ui).clicked() {
                action = Some(PasswordAction::Device);
            }
            if (cached || has_error)
                && shadcn::button(tr("Connect to server instead")).ghost().width_full()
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
        let tr = ui.translator();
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
                TextRole::Label.text(tr("Verification code")).color(INK).show(ui);
                buffer_input(ui, "Verification code", &self.otp, |input| {
                    shadcn::field(input).autofocus(true).request_focus(focus).width_full().disabled(busy)
                }).submitted()
            }).inner;
            if shadcn::button(if busy { tr("Verifying…") } else { tr("Verify") }).primary().radius(RADIUS)
                .corner_smoothing(1.).elevation(Elevation::CONTROL).width_full().disabled(busy || self.otp.is_empty())
                .show(ui).clicked()
                || submitted
            {
                action = Some(VerificationAction::Submit);
            }
        } else {
            text(tr("This method is not available in Plicowarden. Choose another verification method or go back."))
                .color(Color::Warning).show(ui);
        }
        if self.factor == "email"
            && shadcn::button(tr("Send email code")).icon(icons::get("mail")).ghost().disabled(busy).show(ui).clicked()
        {
            action = Some(VerificationAction::SendEmail);
        }

        action
    }
}
