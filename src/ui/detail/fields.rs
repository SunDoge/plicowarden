use super::*;

#[rustfmt::skip]
#[component]
pub(super) fn custom(
    ui: &mut Ui,
    detail: &ItemDetails,
    selected: &str,
    revealed: &mut RevealedFields,
    busy: bool,
) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    hairline_divider(ui);
    column().width_full().gap(10.).show(ui, |ui| {
        TextRole::Section.text(tr("Custom fields")).color(MUTED).show(ui);
        for (index, field) in detail.fields.iter().enumerate() {
            ui.keyed(index as u64, |ui| {
                row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                    let shown = revealed.shown_custom_field.as_ref()
                        .filter(|(i, _)| *i == index && detail.id == selected).map(|(_, value)| value.as_str());
                    column().width(0.).grow(1.).min_width(0.).gap(3.).show(ui, |ui| {
                        TextRole::Callout.text(field.name.as_deref().unwrap_or("Custom field")).color(MUTED)
                            .ellipsis(true).show(ui);
                        let value = if field.hidden {
                            shown.unwrap_or("••••••••••••")
                        } else if field.boolean {
                            field.value.as_deref().map(|v| if v == "true" { "Yes" } else { "No" })
                                .unwrap_or("No")
                        } else {
                            field.value.as_deref().unwrap_or_default()
                        };
                        TextRole::Body.text(value).ellipsis(shown.is_none()).show(ui);
                    });
                    if field.hidden {
                        let visible = shown.is_some();
                        let (icon, label) = if visible {
                            ("eye-off", "Hide field value")
                        } else {
                            ("eye", "Show field value")
                        };
                        if tool(ui, icon, label, busy || detail.id != selected) {
                            revealed.shown_custom_field = None;
                            if !visible {
                                action =
                                    Some(Action::RevealCustomField(detail.id.clone(), index));
                            }
                            ui.request_rebuild();
                        }
                    } else if !field.boolean
                        && let Some(value) = field.value.as_deref()
                        && tool(
                            ui,
                            "copy",
                            &format!(
                                "Copy {}",
                                field.name.as_deref().unwrap_or("custom field")
                            ),
                            busy,
                        )
                    {
                        action = Some(Action::Copy(zeroize::Zeroizing::new(value.to_owned())));
                    }
                });
            });
        }
    });
    action
}

#[rustfmt::skip]
#[component]
pub(super) fn attachments(
    ui: &mut Ui,
    detail: &ItemDetails,
    can_change: bool,
    busy: bool,
    transfer_dialog: bool,
) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    hairline_divider(ui);
    column().width_full().gap(8.).show(ui, |ui| {
        row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
            column().grow(1.).show(ui, |ui| {
                TextRole::Section.text(tr("Attachments")).color(MUTED).show(ui);
            });
            if can_change
                && radix::form_button(tr("Add file…")).ghost().disabled(busy || transfer_dialog).show(ui).clicked()
            {
                action = Some(Action::Upload);
            }
        });
        for attachment in &detail.attachments {
            ui.keyed(crate::model::business_key(&attachment.id), |ui| {
                attachment_row().show(ui, |ui| {
                    glyph(ui, "file", 16., MUTED);
                    column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                        text(&attachment.name).ellipsis(true).show(ui);
                        if let Some(size) = &attachment.size {
                            TextRole::Callout.text(size).color(MUTED).show(ui);
                        }
                    });
                    if radix::form_button(tr("Download…")).aria_label(format!("Download {}", attachment.name)).ghost()
                        .disabled(busy || transfer_dialog).show(ui).clicked()
                    {
                        action = Some(Action::Download(attachment.id.clone(), attachment.name.clone()));
                    }
                    if can_change && tool(ui, "trash", "Delete attachment", busy) {
                        action = Some(Action::DeleteAttachment(attachment.id.clone(), attachment.name.clone()));
                    }
                });
            });
        }
    });
    action
}

#[rustfmt::skip]
#[component]
pub(super) fn item_id(
    ui: &mut Ui,
    id: &str,
    visible: &mut bool,
    feedback: Feedback,
    busy: bool,
) -> bool {
    let tr = ui.translator();
    let mut copy = false;

    hairline_divider(ui);
    column().width_full().gap(8.).show(ui, |ui| {
        row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            TextRole::Section.text(tr("Item ID")).color(MUTED).show(ui);
            let label = if *visible { "Hide" } else { "Show" };
            let aria = if *visible { "Hide item ID" } else { "Show item ID" };
            if button_base(aria).height(22.).padding_x(8.).radius(6.).border(0., EDGE).background(Color::Rgba(0))
                .hover_background(Color::ControlHover).center().shrink(0.).show_children(ui, |ui| {
                    TextRole::Section.text(tr(label)).color(MUTED).show(ui);
                }).response.clicked()
            {
                *visible = !*visible;
                ui.request_rebuild();
            }
        });
        if *visible {
            row().width_full().align(Align::Center).gap(8.).padding_x(10.).padding_y(7.).radius(RADIUS)
                .background(Color::Control).border(1., EDGE).show(ui, |ui| {
                    column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                        TextRole::Callout.text(id).font_family("monospace").color(INK).ellipsis(true).show(ui);
                    });
                    let copied_id = effects::is_copied(ui, feedback, "item-id");
                    if effects::copy_tool(ui, "Copy item ID", copied_id, busy) {
                        copy = true;
                    }
                });
        }
    });
    copy
}
