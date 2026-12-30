use super::*;

#[rustfmt::skip]
#[component]
fn approval_detail_row(ui: &mut Ui, label: &str, value: &str) {
    let tr = ui.translator();
    row().width_full().min_height(27.).align(Align::Center).gap(12.).show(ui, |ui| {
        column().width(92.).shrink(0.).show(ui, |ui| {
            TextRole::Subheadline.text(tr(label)).color(MUTED).show(ui);
        });
        column().width(0.).grow(1.).show(ui, |ui| {
            TextRole::Callout.text(value).weight(550).ellipsis(true).show(ui);
        });
    });
}

#[rustfmt::skip]
#[component]
pub(super) fn ssh(
    ui: &mut Ui,
    open: &mut bool,
    approval: Option<&plicowarden_sdk::ssh_agent::Approval>,
    busy: bool,
) -> Option<bool> {
    let tr = ui.translator();
    let mut state = *open;
    if approval.is_none() {
        state = false;
    }
    let mut decision = None;
    if vault_style::dialog(ui, tr("SSH signing request"), state, vault_style::Dialog::Panel).show(ui, |ui| {
        TextRole::Title2.emphasized().text(tr("SSH signing request")).show(ui);
        let Some(approval) = approval.as_ref() else {
            return;
        };
        column().gap(vault_style::dialog_style(ui).gap as f32).width_full().show(ui, |ui| {
            TextRole::Title1.emphasized().text(tr("Allow one SSH signature?")).show(ui);
            column().width_full().padding(12.).radius(RADIUS).background(Color::Control).gap(6.).show(ui, |ui| {
                TextRole::Headline.text(&approval.name).show(ui);
                TextRole::Body.text(&approval.fingerprint).font_family("monospace").show(ui);
                if let Some(pid) = approval.process_id {
                    TextRole::Callout.text(format!("{} {pid}", tr("Local client PID"))).color(MUTED).show(ui);
                }
            });
            text(tr("The destination and purpose are not verified. Only allow a request you just initiated. This request expires after 30 seconds."))
                .color(MUTED).show(ui);
            row().gap(8.).wrap(true).justify(Justify::End).width_full().show(ui, |ui| {
                if shadcn::button(tr("Deny SSH signature")).icon(icons::get("close")).show(ui).clicked() {
                    decision = Some(false);
                }
                if shadcn::button(tr("Allow SSH signature once")).icon(icons::get("check")).primary().disabled(busy)
                    .show(ui).clicked()
                {
                    decision = Some(true);
                }
            });
        });
    }).dismissed()
    {
        state = false;
    }
    if !state && decision.is_none() {
        decision = Some(false);
    }
    *open = state;
    decision
}

#[rustfmt::skip]
#[component]
pub(super) fn sign_in(
    ui: &mut Ui,
    open: &mut bool,
    request: Option<&plicowarden_sdk::service::AuthRequest>,
    email: &str,
    login: &crate::model::LoginState,
    busy: bool,
) -> Option<bool> {
    let tr = ui.translator();
    let mut state = *open;
    if request.is_none() {
        state = false;
    }
    let mut decision = None;
    if vault_style::dialog(ui, tr("Sign-in request"), state, vault_style::Dialog::Panel).show(ui, |ui| {
        TextRole::Title2.emphasized().text(tr("Sign-in request")).show(ui);
        let Some(request) = request.as_ref() else {
            return;
        };
        column().gap(vault_style::dialog_style(ui).gap as f32).width_full().show(ui, |ui| {
            row().gap(12.).align(Align::Center).width_full().show(ui, |ui| {
                column().size(38., 38.).shrink(0.).radius(RADIUS).background(Color::Control).center().show(ui, |ui| {
                    glyph(ui, "shield", 19., Color::Accent);
                });
                column().width(0.).grow(1.).min_width(0.).gap(3.).show(ui, |ui| {
                    TextRole::Title1.emphasized().text(tr("Are you trying to sign in?")).show(ui);
                    TextRole::Callout.text(format!("A device wants to open {} without the master password.", email))
                        .color(MUTED).show(ui);
                });
            });
            column().width_full().gap(0.).padding(12.).radius(RADIUS).background(Color::Control).show(ui, |ui| {
                approval_detail_row(ui, "Device", &request.device_type);
                approval_detail_row(ui, "IP address", &request.ip_address);
                if let Some(country) = &request.country {
                    approval_detail_row(ui, "Location", country);
                }
                if let Some(created) = &request.created {
                    approval_detail_row(ui, "Asked", created);
                }
                approval_detail_row(ui, "Server", &login.login_server_target());
            });
            column().width_full().gap(6.).show(ui, |ui| {
                TextRole::Subheadline.text(tr("Fingerprint phrase")).weight(650).color(MUTED).show(ui);
                column().width_full().selectable(true).show(ui, |ui| {
                    TextRole::Body.text(&request.fingerprint).weight(650).show(ui);
                });
                TextRole::Subheadline.text(tr("Approve only if this phrase matches the one on the other device."))
                    .color(MUTED).show(ui);
            });
            row().gap(10.).justify(Justify::End).width_full().show(ui, |ui| {
                if shadcn::button(tr("Deny")).icon(icons::get("close")).disabled(busy).show(ui).clicked() {
                    decision = Some(false);
                }
                if shadcn::button(if busy { tr("Answering…") } else { tr("Approve") }).icon(icons::get("check"))
                    .primary().disabled(busy).show(ui).clicked()
                {
                    decision = Some(true);
                }
            });
        });
    }).dismissed()
    {
        state = false;
    }
    if !state && decision.is_none() && !busy {
        decision = Some(false);
    }
    *open = state;
    decision
}
