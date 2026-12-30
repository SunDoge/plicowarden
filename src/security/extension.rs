use super::*;

pub(super) enum Action {
    Connect(Browser),
    Disconnect,
}

#[rustfmt::skip]
#[component]
pub(super) fn settings(ui: &mut Ui, current: Option<Browser>, busy: bool) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;
    surface().padding(18.).gap(10.).show(ui, |ui| {
        text(tr("Bitwarden extension")).font_size(14.).weight(600).show(ui);
        let hint = "Connect one browser until the vault locks. Each request requires confirmation here.";
        text(tr(hint)).color(MUTED).font_size(13.).show(ui);
        if let Some(browser) = current {
            let setup = "In the official extension, enable Unlock with biometrics under Settings → Account security.";
            text(tr(setup)).font_size(13.).show(ui);
            row().gap(10.).show(ui, |ui| {
                text(browser.name()).show(ui);
                if button(tr("Disconnect browser")).disabled(busy).show(ui).clicked() {
                    action = Some(Action::Disconnect);
                }
            });
        } else {
            row().width_full().wrap(true).gap(6.).show(ui, |ui| {
                for kind in [Browser::Chrome, Browser::Chromium, Browser::Brave, Browser::Edge] {
                    ui.keyed(kind.name(), |ui| {
                        if button(kind.name()).disabled(busy).show(ui).clicked() {
                            action = Some(Action::Connect(kind));
                        }
                    });
                }
            });
        }
    });
    action
}

#[rustfmt::skip]
#[component]
pub(super) fn approval(
    ui: &mut Ui,
    approval: &browser::Approval,
    email: &str,
    password: &plico::TextBuffer,
    can_use_biometrics: bool,
    busy: bool,
) -> Option<Decision> {
    let tr = ui.translator();
    let mut decision = None;
    let title = tr("Bitwarden extension");
    let response = vault_style::dialog(ui, title, true, vault_style::Dialog::Prompt)
        .dismiss_on_backdrop(false).show(ui, |ui| {
            column().width_full().gap(12.).show(ui, |ui| {
                text(tr(if approval.unlock { "Unlock browser extension?" } else { "Confirm browser sign-in?" }))
                    .font_size(18.).weight(650).show(ui);
                text(format!("{} · {}", approval.browser.name(), email)).weight(600).show(ui);
                text(&approval.server).font_size(13.).color(MUTED).show(ui);
                text(tr(if approval.unlock {
                    "Approval shares this account’s vault key with the extension."
                } else {
                    "This request only verifies your identity."
                })).show(ui);
                text(tr("Only approve requests you started. Expires after 45 seconds.")).color(MUTED).show(ui);
                let placeholder = tr("Master password");
                buffer_input(ui, "Master password", password, |input| {
                    input.placeholder(placeholder).width_full().disabled(busy)
                });
                row().gap(8.).width_full().wrap(true).justify(Justify::End).show(ui, |ui| {
                    if button(tr("Deny")).ghost().show(ui).clicked() {
                        decision = Some(Decision::Deny);
                    }
                    if can_use_biometrics
                        && button(tr("Approve with Touch ID")).disabled(busy).show(ui).clicked()
                    {
                        decision = Some(Decision::Biometric);
                    }
                    if button(tr("Approve once")).primary().disabled(busy || password.is_empty()).show(ui).clicked() {
                        decision = Some(Decision::Password(password.take()));
                    }
                });
            });
        });
    if response.dismissed() {
        decision = Some(Decision::Deny);
    }
    decision
}
