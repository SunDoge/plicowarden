use super::*;
use crate::i18n::interpolate;

#[rustfmt::skip]
#[component]
pub(super) fn show(
    ui: &mut Ui,
    detail: &ItemDetails,
    account_email: &str,
    folders: &[VaultFolder],
    history: &mut crate::model::PasswordHistory,
    busy: bool,
) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    detail_card(ui).gap(8.).show(ui, |ui| {
        for (index, uri) in detail.uris.iter().enumerate() {
            if copyable_field(ui, index, tr("Website"), uri, "Copy website", busy) {
                action = Some(Action::Copy(zeroize::Zeroizing::new(uri.clone())));
            }
        }
        meta(ui, &lucide::USER, "Vault", account_email);
        if let Some(folder) = detail.folder_id.as_deref().and_then(|id| folders.iter().find(|folder| folder.id == id)) {
            let path = folder.name.split('/').map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>()
                .join(" › ");
            meta(ui, &lucide::FOLDER, "Folder", &path);
        }
        for (label, value) in [
            ("Title", detail.identity_title.as_deref()),
            ("First name", detail.first_name.as_deref()),
            ("Middle name", detail.middle_name.as_deref()),
            ("Last name", detail.last_name.as_deref()),
            ("Email", detail.email.as_deref()),
            ("Phone", detail.phone.as_deref()),
        ] {
            if let Some(value) = value {
                ui.keyed(label, |ui| meta(ui, &lucide::USER, label, value));
            }
        }

        match detail.kind {
            "ssh-key" => action = ssh_metadata(ui, detail, busy).or(action.take()),
            "identity" => identity_metadata(ui, detail),
            _ => {}
        }
        action = record_fields(ui, detail, busy).or(action.take());
        if !detail.password_history.is_empty() {
            action = history.show(ui, detail.password_history.len(), busy).map(Action::History).or(action.take());
        }
        if let Some(notes) = detail.notes.as_deref().filter(|s| !s.is_empty()) {
            hairline_divider(ui);
            row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                column().grow(1.).show(ui, |ui| {
                    TextRole::Section.text(tr("Notes")).color(MUTED).show(ui);
                });
                if tool(ui, "copy", "Copy notes", busy) {
                    action = Some(Action::Copy(zeroize::Zeroizing::new(notes.to_owned())));
                }
            });
            TextRole::Body.text(notes).show(ui);
        }
    });
    action
}

#[rustfmt::skip]
#[component]
fn ssh_metadata(ui: &mut Ui, detail: &ItemDetails, busy: bool) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    if let Some(public_key) = detail.ssh_public_key.as_deref() {
        row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
            column().grow(1.).show(ui, |ui| {
                TextRole::Callout.text(tr("Public key")).color(MUTED).show(ui);
            });
            if tool(ui, "copy", "Copy public key", busy) {
                action = Some(Action::Copy(zeroize::Zeroizing::new(public_key.to_owned())));
            }
        });
        TextRole::Callout.text(public_key).font_family("monospace").show(ui);
    }
    if let Some(fingerprint) = detail.ssh_fingerprint.as_deref() {
        row().width_full().align(Align::Center).gap(10.).padding_y(4.).show(ui, |ui| {
            line_icon(ui, &lucide::KEY_ROUND, shadcn::ICON_SIZE, MUTED);
            column().grow(1.).show(ui, |ui| {
                text(tr("Fingerprint")).show(ui);
            });
            TextRole::Callout.text(fingerprint).font_family("monospace").color(MUTED).show(ui);
            if tool(ui, "copy", "Copy fingerprint", busy) {
                action = Some(Action::Copy(zeroize::Zeroizing::new(fingerprint.to_owned())));
            }
        });
    }
    if detail.has_private_key {
        meta(ui, &lucide::LOCK, "Private key", "Available");
    }
    action
}

#[rustfmt::skip]
#[component]
fn record_fields(ui: &mut Ui, detail: &ItemDetails, busy: bool) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    for field in &detail.record_fields {
        ui.keyed(field.label, |ui| {
            row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
                line_icon(ui, if field.value.is_some() { &lucide::STICKY_NOTE } else { &lucide::LOCK },
                    shadcn::ICON_SIZE, MUTED);
                column().width(0.).grow(1.).min_width(0.).gap(3.).show(ui, |ui| {
                    TextRole::Callout.text(tr(field.label)).color(MUTED).show(ui);
                    TextRole::Body.text(field.value.as_deref().unwrap_or("••••••••")).show(ui);
                });
                let label = interpolate(tr("Copy {field}"), &[("field", &tr(field.label))]);
                if tool(ui, "copy", &label, busy) {
                    if let Some(value) = &field.value {
                        action = Some(Action::Copy(zeroize::Zeroizing::new(value.clone())));
                    } else {
                        action = Some(Action::CopyField(field.label));
                    }
                }
            });
        });
    }
    action
}

#[rustfmt::skip]
#[component]
fn identity_metadata(ui: &mut Ui, detail: &ItemDetails) {
    let address = [
        detail.address1.as_deref(),
        detail.address2.as_deref(),
        detail.address3.as_deref(),
    ].into_iter().flatten().filter(|line| !line.trim().is_empty()).collect::<Vec<_>>().join(", ");
    for (label, value) in [
        ("Company", detail.company.as_deref()),
        (
            "Address",
            Some(address.as_str()).filter(|value| !value.is_empty()),
        ),
        ("City", detail.city.as_deref()),
        ("State", detail.state.as_deref()),
        ("Postal code", detail.postal_code.as_deref()),
        ("Country", detail.country.as_deref()),
    ] {
        if let Some(value) = value {
            ui.keyed(label, |ui| meta(ui, &lucide::USER, label, value));
        }
    }
}
