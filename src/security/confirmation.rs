use super::*;

#[rustfmt::skip]
#[component]
pub(super) fn pin(
    ui: &mut Ui,
    form: &mut PinSetup,
    busy: bool,
    error: &str,
) -> Option<Confirmation> {
    let tr = ui.translator();
    let mut cancel = false;
    let mut submit = false;
    let response = vault_style::dialog(ui, tr("Set PIN"), true, vault_style::Dialog::Prompt).dismiss_on_escape(!busy)
        .dismiss_on_backdrop(false).show(ui, |ui| {
        column().width_full().gap(12.).show(ui, |ui| {
            text(tr("Set PIN")).font_size(18.).weight(650).show(ui);
            let (ready, enter, label) = match form {
                PinSetup::Verify(password) => {
                    text(tr("Verify your master password to continue.")).color(MUTED).show(ui);
                    let placeholder = tr("Master password");
                    let enter = buffer_input(ui, "Master password", password, |input| input.placeholder(placeholder)
                        .autofocus(true).width_full().disabled(busy)).submitted();
                    (!password.is_empty(), enter, if busy { "Verifying…" } else { "Continue" })
                }
                PinSetup::Choose { pin, confirm, require_password, .. } => {
                    text(tr("Use 6–32 digits for your PIN.")).color(MUTED).show(ui);
                    let placeholder = tr("New PIN");
                    buffer_input(ui, "New PIN", pin, |input| input.placeholder(placeholder).autofocus(true).width_full()
                        .disabled(busy));
                    let placeholder = tr("Confirm PIN");
                    let enter = buffer_input(ui, "Confirm PIN", confirm, |input| input.placeholder(placeholder)
                        .width_full().disabled(busy)).submitted();
                    checkbox(tr("Require master password on restart"), &mut *require_password).disabled(busy).show(ui);
                    let hint = if *require_password {
                        "Set up a new PIN each time you quit and reopen the app."
                    } else {
                        "Anyone with a copy of the local database can guess a short PIN offline, without the five-attempt limit."
                    };
                    text(tr(hint)).font_size(13.).color(if *require_password { MUTED } else { Color::Danger }).show(ui);
                    let (valid, matches, incomplete) = pin.with_value(|pin| {
                        let valid = plicowarden_sdk::PinSessions::valid_format(pin);
                        confirm.with_value(|other| (valid, pin == other, other.len() < pin.len()))
                    });
                    if !confirm.is_empty() && !valid {
                        text(tr("Use 6–32 digits for your PIN.")).color(Color::Danger).show(ui);
                    } else if valid && !incomplete && !matches {
                        text(tr("PINs do not match.")).color(Color::Danger).show(ui);
                    }
                    (valid && matches, enter, if busy { "Saving…" } else { "Save PIN" })
                }
            };
            if !error.is_empty() {
                text(error).color(Color::Danger).show(ui);
            }
            row().width_full().gap(8.).justify(Justify::End).show(ui, |ui| {
                cancel = button(tr("Cancel")).ghost().disabled(busy).show(ui).clicked();
                let clicked = button(tr(label)).primary().disabled(busy || !ready).show(ui).clicked();
                submit = !busy && ready && (clicked || enter);
            });
        });
    });
    if cancel || response.dismissed() { Some(Confirmation::Cancel) } else { submit.then_some(Confirmation::Submit) }
}

#[rustfmt::skip]
#[component]
pub(super) fn biometric(
    ui: &mut Ui,
    open: bool,
    password: &plico::TextBuffer,
    awaiting: bool,
    busy: bool,
    error: &str,
) -> Option<Confirmation> {
    let tr = ui.translator();
    let mut cancel = false;
    let mut submit = false;
    let title = format!("Enable {}", biometric::NAME);
    let response = vault_style::dialog(ui, &title, open, vault_style::Dialog::Prompt).dismiss_on_escape(!busy)
        .dismiss_on_backdrop(false).show(ui, |ui| {
        column().width_full().gap(12.).show(ui, |ui| {
            text(&title).font_size(18.).weight(650).show(ui);
            #[cfg(target_os = "macos")]
            column().width_full().show(ui, |ui| {
                text(tr("Before enabling Touch ID, sign Plicowarden.app yourself with an Apple signing identity and a matching macOS provisioning profile that authorizes Keychain access."))
                    .color(MUTED).show(ui);
            });
            text(tr("Confirm the master password for this account.")).color(MUTED).show(ui);
            let placeholder = tr("Master password");
            let submitted = buffer_input(ui, "Master password", password, |input| input.placeholder(placeholder)
                .autofocus(true).width_full().disabled(busy)).submitted();
            if awaiting {
                text(BIOMETRIC_PROMPT_HINT).font_size(13.).color(MUTED).show(ui);
            }
            if !error.is_empty() {
                text(error).color(Color::Danger).show(ui);
            }
            row().width_full().gap(8.).wrap(true).justify(Justify::End).show(ui, |ui| {
                if button(tr("Cancel")).ghost().disabled(busy).show(ui).clicked() {
                    cancel = true;
                }
                let ready = open && !busy && !password.is_empty();
                let confirmed = button(if busy { tr("Enabling…") } else { &title }).primary().disabled(!ready).show(ui)
                    .clicked();
                submit = ready && (confirmed || submitted);
            });
        });
    });
    if response.dismissed() || cancel { Some(Confirmation::Cancel) } else { submit.then_some(Confirmation::Submit) }
}
