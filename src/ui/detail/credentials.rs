use super::*;
use crate::i18n::interpolate;

#[rustfmt::skip]
#[component]
pub(super) fn card(
    ui: &mut Ui,
    detail: &ItemDetails,
    revealed: &mut RevealedFields,
    feedback: Feedback,
    busy: bool,
) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    let display_num = detail.card_number.as_deref().map(|number| {
        if revealed.reveal_card_number {
            revealed.shown_card_number.as_deref().map_or_else(
                || mask_card_number(number, detail.card_brand.as_deref()), |s| s.to_owned())
        } else {
            mask_card_number(number, detail.card_brand.as_deref())
        }
    }).unwrap_or_else(|| "•••• •••• •••• ••••".into());
    let expiry = match (
        detail.card_exp_month.as_deref(),
        detail.card_exp_year.as_deref(),
    ) {
        (Some(m), Some(y)) => format!("{m}/{y}"),
        _ => String::new(),
    };
    row().width_full().gap(18.).wrap(true).align(Align::Stretch).show(ui, |ui| {
        effects::payment_card_visual(ui, detail.card_brand.as_deref().unwrap_or(&detail.name), &display_num,
            detail.cardholder_name.as_deref().unwrap_or(""), &expiry);
        plico_ui::group().width(0.).grow(1.).min_width(240.).min_height(216.).padding(14.).gap(6.)
            .justify(Justify::Center).show(ui, |ui| {
                if let Some(number) = detail.card_number.as_deref() {
                    let masked = mask_card_number(number, detail.card_brand.as_deref());
                    let full_number_is_local =
                        number.chars().filter(char::is_ascii_digit).count() > 4;
                    row().width_full().align(Align::Center).gap(6.).show(ui, |ui| {
                        column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                            TextRole::Section.text(tr("Card number")).color(MUTED).show(ui);
                            TextRole::Label.text(if revealed.reveal_card_number {
                                revealed.shown_card_number.as_deref()
                                    .map_or(masked.as_str(), |n| n.as_str())
                            } else {
                                masked.as_str()
                            }).font_family("monospace").ellipsis(true).show(ui);
                        });
                        let copied_card = effects::is_copied(ui, feedback, "card-number");
                        if effects::copy_tool(ui, "Copy card number", copied_card, busy) {
                            if full_number_is_local {
                                action = Some(Action::CopyCard(Some(
                                    zeroize::Zeroizing::new(number.to_owned()),
                                )));
                            } else {
                                action = Some(Action::CopyCard(None));
                            }
                        }
                        let (icon_name, label) = if revealed.reveal_card_number {
                            ("eye-off", "Hide card number")
                        } else {
                            ("eye", "Show card number")
                        };
                        if tool(ui, icon_name, label, busy) {
                            if revealed.reveal_card_number {
                                revealed.reveal_card_number = false;
                                revealed.shown_card_number = None;
                                ui.request_rebuild();
                            } else if full_number_is_local {
                                revealed.shown_card_number =
                                    Some(zeroize::Zeroizing::new(number.to_owned()));
                                revealed.reveal_card_number = true;
                                ui.request_rebuild();
                            } else {
                                action = Some(Action::RevealCardNumber);
                            }
                        }
                    });
                    hairline_divider(ui);
                }
                if let Some(holder) = detail.cardholder_name.as_deref() {
                    meta(ui, "person", "Cardholder", holder);
                }
                if let Some(brand_name) = detail.card_brand.as_deref() {
                    meta(ui, "card", "Card brand", brand_name);
                }
                if !expiry.is_empty() {
                    meta(ui, "clock", "Expires", &expiry);
                }
            });
    });
    action
}

#[rustfmt::skip]
#[component]
pub(super) fn login(
    ui: &mut Ui,
    item: &Item,
    detail: &ItemDetails,
    revealed: &mut RevealedFields,
    totp: &TotpState,
    selected: bool,
    busy: bool,
) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    let username = detail.username.as_deref().filter(|s| !s.is_empty());
    if username.is_none() && !detail.has_password && !detail.has_totp {
        return None;
    }
    credentials_card(ui).show(ui, |ui| {
        if let Some(username) = username {
            row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
                username_field(ui, username);
                if tool(ui, "copy", "Copy username", busy) {
                    action = Some(Action::CopyField("username"));
                }
            });
            if detail.has_password || detail.has_totp {
                hairline_divider(ui);
            }
        }
        if detail.has_password {
            column().width_full().shrink(0.).gap(8.).show(ui, |ui| {
                row().width_full().justify(Justify::SpaceBetween).align(Align::Center).show(ui, |ui| {
                    TextRole::Section.text(tr("Password")).color(MUTED).show(ui);
                    row().gap(4.).show(ui, |ui| {
                        if tool(ui, if revealed.reveal { "eye-off" } else { "eye" },
                            if revealed.reveal { "Hide password" } else { "Show password" }, busy) {
                            if revealed.reveal {
                                revealed.reveal = false;
                                revealed.shown_password = None;
                            } else {
                                action = Some(Action::Reveal);
                            }
                        }
                        if tool(ui, "copy", "Copy password", busy) {
                            action = Some(Action::CopyField("password"));
                        }
                    });
                });
                let displayed_password = if revealed.reveal {
                    let secret = revealed.shown_password.as_deref().map_or("", String::as_str);
                    effects::cipher_scramble(ui, secret, true)
                } else {
                    effects::cipher_scramble(ui, "", false);
                    "••••••••••••".to_owned()
                };
                TextRole::Title2.emphasized().text(&displayed_password).font_family("monospace").show(ui);
                if revealed.reveal
                    && let Some(secret) = revealed.shown_password.as_deref()
                    && !secret.is_empty()
                {
                    let bits = effects::password_entropy_bits(secret);
                    let (label, _) = effects::strength_meta(bits);
                    effects::strength_meter(ui, bits, label);
                }
                if !item.deleted
                    && !item.archived
                    && selected
                    && exposure(ui, &item.id, revealed, busy)
                {
                    action = Some(Action::CheckExposure);
                }
            });
        }
        if detail.has_totp {
            if detail.has_password {
                hairline_divider(ui);
            }
            column().width_full().shrink(0.).gap(8.).show(ui, |ui| {
                TextRole::Section.text(tr("One-time code")).color(MUTED).show(ui);
                row().width_full().align(Align::Center).gap(10.).show(ui, |ui| {
                    column().grow(1.).show(ui, |ui| {
                        TextRole::Title1.text(
                            totp.code.as_ref().map_or("— — — — — —", |c| c.code.as_str()),
                        ).color(Color::Accent).weight(700).font_family("monospace").show(ui);
                    });
                    if let (Some(code), Some(received_at)) = (&totp.code, totp.code_received_at) {
                        let countdown = live_totp_remaining(ui, code, received_at);
                        totp_countdown(ui, countdown);
                    }
                });
                row().width_full().gap(8.).wrap(true).show(ui, |ui| {
                    if radix::form_button(tr("Generate current code")).icon(icons::get("clock")).ghost().disabled(busy)
                        .show(ui).clicked()
                    {
                        action = Some(Action::Totp);
                    }
                    let current = totp.code.as_ref();
                    if radix::form_button(tr("Copy code")).icon(icons::get("copy")).ghost()
                        .disabled(busy || current.is_none()).show(ui).clicked()
                        && let Some(code) = current
                    {
                        action = Some(Action::Copy(zeroize::Zeroizing::new(code.code.clone())));
                    }
                });
            });
        }
    });
    action
}

#[rustfmt::skip]
#[component]
fn exposure(ui: &mut Ui, id: &str, revealed: &mut RevealedFields, busy: bool) -> bool {
    let tr = ui.translator();
    let mut check = false;

    if let Some((_, count)) = revealed.exposure.as_ref().filter(|(checked, _)| checked == id) {
        if *count == 0 {
            text(tr("No match in Pwned Passwords.")).color(MUTED).show(ui);
        } else {
            text(interpolate(
                tr("Seen {count} times in breaches. Change this password."),
                &[("count", count)],
            )).color(Color::Danger).show(ui);
        }
    }
    if revealed.confirm_exposure.as_deref() == Some(id) {
        TextRole::Callout.text(tr(
            "Have I Been Pwned will receive your IP address and the first five characters of this password’s SHA-1 hash. Matching happens locally.",
        )).color(MUTED).show(ui);
        row().width_full().gap(6.).wrap(true).show(ui, |ui| {
            if radix::form_button(tr("Cancel")).ghost().show(ui).clicked() {
                revealed.confirm_exposure = None;
            }
            if radix::form_button(tr("Check online")).disabled(busy).show(ui).clicked() {
                revealed.confirm_exposure = None;
                revealed.exposure = None;
                check = true;
            }
        });
    } else if radix::form_button(tr("Check for breaches")).ghost().icon(icons::get("shield")).disabled(busy).show(ui)
        .clicked()
    {
        revealed.confirm_exposure = Some(id.to_owned());
    }
    check
}
#[rustfmt::skip]
#[component]
pub(super) fn passkeys(ui: &mut Ui, detail: &ItemDetails) {
    if detail.passkeys.is_empty() {
        return;
    }
    hairline_divider(ui);
    column().width_full().gap(10.).show(ui, |ui| {
        TextRole::Section.text(format!("Passkeys · {}", detail.passkeys.len())).color(MUTED).show(ui);
        for (index, passkey) in detail.passkeys.iter().enumerate() {
            ui.keyed(index as u64, |ui| {
                row().width_full().align(Align::Center).gap(10.).padding_x(10.).padding_y(8.).radius(RADIUS)
                    .background(Color::Control).border(1., EDGE).show(ui, |ui| {
                        glyph(ui, "key", 16., Color::Accent);
                        column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                            TextRole::Label.text(passkey.rp_name.as_deref().unwrap_or(&passkey.rp_id))
                                .ellipsis(true).show(ui);
                            let account = passkey.user_display_name.as_deref().or(passkey.user_name.as_deref())
                                .unwrap_or("Account name unavailable");
                            TextRole::Callout.text(account).color(MUTED).ellipsis(true).show(ui);
                        });
                        TextRole::Callout.text(relative_time(ui, unix_seconds(), passkey.created_at)).color(MUTED)
                            .show(ui);
                    });
            });
        }
    });
}
