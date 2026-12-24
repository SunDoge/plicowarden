use super::*;
pub(super) enum ProfileAction {
    CopyEmail(String),
    Sync,
    Accounts,
}

#[rustfmt::skip]
#[component]
pub(super) fn profile(
    ui: &mut Ui,
    email: &str,
    authenticated: bool,
    busy: bool,
) -> Option<ProfileAction> {
    let mut action = None;

    let email = if email.is_empty() { "hello@example.com" } else { email };
    let initial = account_initial(email);
    row().width_full().align(Align::Center).gap(12.).show(ui, |ui| {
        column().size(40., 40.).radius(20.).shrink(0.).background(Color::Selection).center().show(ui, |ui| {
            TextRole::Title3.emphasized().text(format!("{initial}")).color(Color::Accent).show(ui);
        });
        column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
            TextRole::Body.text(email).weight(650).ellipsis(true).show(ui);
            TextRole::Callout.text(if authenticated { ui.msg("Encrypted vault") } else { ui.msg("Demo vault") })
                .color(MUTED).show(ui);
        });
        if tool(ui, "copy", "Copy email", busy) {
            action = Some(ProfileAction::CopyEmail(email.to_owned()));
        }
    });
    divider().show(ui);
    row().width_full().gap(10.).wrap(true).show(ui, |ui| {
        if button(ui.msg("Sync now")).icon(icons::get("sync")).ghost().disabled(!authenticated || busy).show(ui)
            .clicked()
        {
            action = Some(ProfileAction::Sync);
        }
        if button(ui.msg("Manage accounts")).icon(icons::get("person")).ghost().disabled(busy).show(ui).clicked() {
            action = Some(ProfileAction::Accounts);
        }
    });
    action
}

#[rustfmt::skip]
#[component]
pub(super) fn connection(
    ui: &mut Ui,
    region: &str,
    custom: &str,
    last_sync: Option<i64>,
    authenticated: bool,
    busy: bool,
) -> Option<String> {
    let mut copy = None;

    let server = if region == "self-hosted" {
        custom
    } else if region == "eu" { "https://bitwarden.eu" } else { "https://bitwarden.com" };
    let synced = last_sync.map(|at| synced_label(ui, at)).unwrap_or_else(|| ui.msg("Not yet").to_owned());
    for (label, value) in [
        ("Server", server),
        (
            "Region",
            match region {
                "eu" => "Bitwarden EU",
                "self-hosted" => ui.msg("Self-hosted"),
                _ => "Bitwarden US",
            },
        ),
        (
            "Status",
            if authenticated { ui.msg("Unlocked") } else { ui.msg("Demo vault") },
        ),
        ("Last sync", synced.as_str()),
    ] {
        ui.keyed(label, |ui| {
            row().width_full().padding_y(4.).align(Align::Center).gap(10.).show(ui, |ui| {
                TextRole::Body.text(ui.msg(label)).color(MUTED).show(ui);
                spacer().show(ui);
                TextRole::Body.text(value).ellipsis(true).show(ui);
                if label == "Server" && tool(ui, "copy", "Copy server URL", busy) {
                    copy = Some(value.to_owned());
                }
            });
        });
    }
    TextRole::Callout.text(ui.msg("Change the server from the lock screen.")).color(MUTED).show(ui);
    copy
}

#[rustfmt::skip]
#[component]
pub(super) fn session_actions(ui: &mut Ui, minutes: u32, authenticated: bool, busy: bool) -> bool {
    let mut lock = false;

    TextRole::Callout.text(idle_lock_label(ui, minutes)).color(MUTED).show(ui);
    row().width_full().gap(10.).wrap(true).show(ui, |ui| {
        if button(ui.msg("Lock vault")).icon(icons::get("lock")).ghost().disabled(!authenticated || busy).show(ui)
            .clicked()
        {
            lock = true;
        }
    });
    lock
}
