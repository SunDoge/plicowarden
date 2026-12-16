use crate::{
    icons,
    model::{Editor, Warden, multiline_field, secret_field},
    ui::*,
};
use plico_tree::prelude::*;
use zeroize::Zeroizing;

pub fn kind_fields(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "login" => &[
            ("username", "Username"),
            ("password", "Password"),
            ("uris", "Websites (one per line)"),
            ("totp", "Authenticator key"),
        ],
        "card" => &[
            ("cardholderName", "Cardholder"),
            ("brand", "Card brand"),
            ("number", "Card number"),
            ("expMonth", "Expiry month"),
            ("expYear", "Expiry year"),
            ("code", "Security code"),
        ],
        "identity" => &[
            ("title", "Title"),
            ("firstName", "First name"),
            ("middleName", "Middle name"),
            ("lastName", "Last name"),
            ("username", "Username"),
            ("email", "Email"),
            ("phone", "Phone"),
            ("company", "Company"),
            ("address1", "Address"),
            ("address2", "Address line 2"),
            ("address3", "Address line 3"),
            ("city", "City"),
            ("state", "State / province"),
            ("postalCode", "Postal code"),
            ("country", "Country"),
            ("ssn", "Social security number"),
            ("passportNumber", "Passport number"),
            ("licenseNumber", "License number"),
        ],
        "ssh-key" => &[
            ("privateKey", "OpenSSH private key"),
            ("publicKey", "Public key"),
            ("fingerprint", "Fingerprint"),
        ],
        _ => &[],
    }
}

#[component]
fn edit_field(ui: &mut Ui, draft: &mut Editor, key: &str, label: &str) {
    edit_field_with_action(ui, draft, key, label, false);
}

#[component]
fn edit_field_with_action(
    ui: &mut Ui,
    draft: &mut Editor,
    key: &str,
    label: &str,
    show_generate: bool,
) -> bool {
    let secret = secret_field(key);
    let multiline = multiline_field(key);
    let buffer = draft.buffer(key, secret, multiline);
    let mut generate_clicked = false;
    column().width_full().gap(6.).show(ui, |ui| {
        if !label.is_empty() || show_generate {
            row()
                .width_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    if !label.is_empty() {
                        text(ui.msg(label))
                            .font_size(12.)
                            .weight(600)
                            .color(MUTED)
                            .show(ui);
                    }
                    if show_generate
                        && button(ui.msg("Generate a strong password"))
                            .icon(icons::get("sync"))
                            .ghost()
                            .height(24.)
                            .show(ui)
                            .clicked()
                    {
                        generate_clicked = true;
                    }
                });
        }
        let hint = match key {
            "name" => "e.g. GitHub",
            "username" => "name@example.com",
            "password" => "Enter a password",
            "uris" => "https://example.com",
            "totp" => "Setup key or otpauth:// URI",
            "notes" => "Add a note",
            _ => "",
        };
        let hint = ui.msg(hint);
        let aria = if label.is_empty() { key } else { label };
        if key == "password" {
            reveal_password_input(
                ui,
                aria,
                &buffer,
                &mut draft.password_visible,
                ("Show password", "Hide password"),
                false,
                |input| input.placeholder(hint).height(36.),
            );
        } else {
            buffer_input(ui, aria, &buffer, |input| {
                input.placeholder(hint).width_full().height(if multiline {
                    if key == "notes" || key == "privateKey" {
                        112.
                    } else {
                        80.
                    }
                } else {
                    36.
                })
            });
        }
    });
    generate_clicked
}

impl Warden {
    #[component]
    pub(crate) fn show_editor(&mut self, ui: &mut Ui) {
        let Some(mut draft) = self.editor.take() else {
            return;
        };
        let mut cancel = false;
        let mut save = false;
        surface()
            .width_full()
            .height_full()
            .gap(0.)
            .clip(true)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .padding_x(24.)
                    .padding_y(16.)
                    .justify(Justify::SpaceBetween)
                    .align(Align::Center)
                    .gap(12.)
                    .shrink(0.)
                    .show(ui, |ui| {
                        column().gap(3.).width(0.).grow(1.).show(ui, |ui| {
                            text(if draft.id.is_none() {
                                ui.msg("New item")
                            } else {
                                ui.msg("Edit item")
                            })
                            .font_size(20.)
                            .weight(700)
                            .show(ui);
                            text(ui.msg("Changes are encrypted before they leave this device."))
                                .font_size(12.)
                                .color(MUTED)
                                .show(ui);
                        });
                        if button(ui.msg("Cancel editing"))
                            .icon(icons::get("close"))
                            .ghost()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                        {
                            cancel = true;
                        }
                    });
                hairline_divider(ui);
                scroll()
                    .width_full()
                    .height(0.)
                    .grow(1.)
                    .min_height(0.)
                    .padding_x(24.)
                    .padding_y(20.)
                    .gap(16.)
                    .show(ui, |ui| {
                        inset_card().padding(16.).gap(12.).show(ui, |ui| {
                            text(ui.msg("Item"))
                                .font_size(12.)
                                .weight(650)
                                .color(INK)
                                .show(ui);
                            if draft.id.is_none() {
                                let before = draft.kind.clone();
                                column().width_full().gap(6.).show(ui, |ui| {
                                    text(ui.msg("Item type"))
                                        .font_size(12.)
                                        .weight(600)
                                        .color(MUTED)
                                        .show(ui);
                                    let entries = labeled_entries(
                                        ui,
                                        &[
                                            ("login", "Login"),
                                            ("note", "Secure note"),
                                            ("card", "Card"),
                                            ("identity", "Identity"),
                                            ("ssh-key", "SSH key"),
                                        ],
                                    );
                                    picker(ui, "Item type", &mut draft.kind, &entries);
                                });
                                if before != draft.kind {
                                    draft.fields.retain(|k, _| k == "name" || k == "notes");
                                    draft.password_visible = false;
                                }
                            }
                            ui.keyed("name", |ui| {
                                edit_field(ui, &mut draft, "name", "Item name");
                            });
                            column().width_full().gap(6.).show(ui, |ui| {
                                text(ui.msg("Folder"))
                                    .font_size(12.)
                                    .weight(600)
                                    .color(MUTED)
                                    .show(ui);
                                let mut folders = vec![(String::new(), ui.msg("No folder").into())];
                                folders.extend(
                                    self.folders.iter().map(|f| (f.id.clone(), f.name.clone())),
                                );
                                picker(ui, "Folder", &mut draft.folder, &folders);
                            });
                            row()
                                .gap(18.)
                                .width_full()
                                .wrap(true)
                                .align(Align::Center)
                                .padding_top(2.)
                                .show(ui, |ui| {
                                    checkbox(ui.msg("Favorite"), &mut draft.favorite).show(ui);
                                    checkbox(
                                        ui.msg(
                                            "Require master password to open or change this item",
                                        ),
                                        &mut draft.reprompt,
                                    )
                                    .disabled(self.busy)
                                    .show(ui);
                                });
                        });
                        inset_card().padding(16.).gap(12.).show(ui, |ui| {
                            text(ui.msg("Fields"))
                                .font_size(12.)
                                .weight(650)
                                .color(INK)
                                .show(ui);
                            for &(key, label) in kind_fields(&draft.kind) {
                                let show_generate =
                                    draft.kind == "login" && key == "password" && !self.busy;
                                let generate = ui.keyed(key, |ui| {
                                    edit_field_with_action(
                                        ui,
                                        &mut draft,
                                        key,
                                        label,
                                        show_generate,
                                    )
                                });
                                if generate {
                                    match crate::generator::generate(24, true) {
                                        Ok(value) => {
                                            draft.buffer("password", true, false).set(value);
                                        }
                                        Err(error) => self.error = error.to_string(),
                                    }
                                }
                            }
                        });
                        inset_card().padding(16.).gap(8.).show(ui, |ui| {
                            text(ui.msg("Notes"))
                                .font_size(12.)
                                .weight(650)
                                .color(INK)
                                .show(ui);
                            ui.keyed("notes", |ui| {
                                edit_field(ui, &mut draft, "notes", "");
                            });
                        });
                        show_custom_fields_card(ui, &mut draft);
                    });
                hairline_divider(ui);
                row()
                    .width_full()
                    .padding_x(24.)
                    .padding_y(12.)
                    .shrink(0.)
                    .background(Color::Panel)
                    .justify(Justify::SpaceBetween)
                    .align(Align::Center)
                    .gap(10.)
                    .show(ui, |ui| {
                        let empty = draft
                            .fields
                            .get("name")
                            .is_none_or(|b| b.with_value(|s| s.trim().is_empty()));
                        text(if self.busy { ui.msg("Saving…") } else { "" })
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                        if button(ui.msg("Save item"))
                            .icon(icons::get("save"))
                            .primary()
                            .disabled(self.busy || empty || !self.authenticated)
                            .show(ui)
                            .clicked()
                        {
                            save = true;
                        }
                    });
            });
        if !cancel {
            self.editor = Some(draft);
        }
        if save {
            self.save_editor();
        }
    }
}

#[component]
fn show_custom_fields_card(ui: &mut Ui, draft: &mut Editor) {
    inset_card().padding(16.).gap(12.).show(ui, |ui| {
        row()
            .width_full()
            .justify(Justify::SpaceBetween)
            .align(Align::Center)
            .show(ui, |ui| {
                text(ui.msg("Custom fields"))
                    .font_size(12.)
                    .weight(650)
                    .color(INK)
                    .show(ui);
                if button(ui.msg("Add custom field"))
                    .icon(icons::get("plus"))
                    .ghost()
                    .show(ui)
                    .clicked()
                {
                    draft.custom.push(plicowarden_sdk::FieldView {
                        name: Some(String::new()),
                        value: Some(String::new()),
                        r#type: plicowarden_sdk::FieldType::Text,
                        linked_id: None,
                    });
                    draft.custom_keys.push(draft.next_custom_key);
                    draft.next_custom_key += 1;
                }
            });
        let mut remove = None;
        for (index, field) in draft.custom.iter_mut().enumerate() {
            let key = draft.custom_keys[index];
            ui.keyed(key, |ui| {
                // Linked fields must survive untouched; they are not free-form text.
                let kind = serde_json::to_value(field.r#type)
                    .ok()
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                if kind == 3 {
                    text(field.name.as_deref().unwrap_or("Linked field"))
                        .color(MUTED)
                        .show(ui);
                    return;
                }
                row()
                    .width_full()
                    .gap(8.)
                    .wrap(true)
                    .align(Align::Center)
                    .show(ui, |ui| {
                        let name = field.name.get_or_insert_with(String::new);
                        text_input(ui.msg("Field name"), name)
                            .width(160.)
                            .grow(1.)
                            .show(ui);
                        let value = field.value.get_or_insert_with(String::new);
                        if kind == 1 {
                            let buffer = draft.custom_buffers.entry(key).or_insert_with(|| {
                                let buffer = plico::TextBuffer::secret();
                                buffer.set(Zeroizing::new(value.clone()));
                                buffer
                            });
                            buffer_input(ui, "Field value", buffer, |input| {
                                input.width(180.).grow(1.)
                            });
                            *value = buffer.with_value(str::to_owned);
                        } else {
                            text_input(ui.msg("Field value"), value)
                                .width(180.)
                                .grow(1.)
                                .show(ui);
                        }
                        let mut selected = kind.to_string();
                        let entries = labeled_entries(
                            ui,
                            &[("0", "Text"), ("1", "Hidden"), ("2", "Boolean")],
                        );
                        picker(ui, "Field type", &mut selected, &entries);
                        if let Some(kind) = selected
                            .parse::<u8>()
                            .ok()
                            .and_then(|n| plicowarden_sdk::FieldType::try_from(n).ok())
                        {
                            if field.r#type != kind {
                                draft.custom_buffers.remove(&key);
                            }
                            field.r#type = kind;
                        }
                        if button(ui.msg("Remove field"))
                            .icon(icons::get("close"))
                            .ghost()
                            .show(ui)
                            .clicked()
                        {
                            remove = Some(index);
                        }
                    });
            });
        }
        if let Some(index) = remove {
            draft.custom.remove(index);
            let key = draft.custom_keys.remove(index);
            if let Some(buffer) = draft.custom_buffers.remove(&key) {
                buffer.clear();
            }
        }
    });
}
