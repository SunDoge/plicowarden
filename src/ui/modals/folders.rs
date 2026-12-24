use super::*;
use crate::i18n::interpolate;

pub(super) enum MoveAction {
    Confirm,
    CopyError,
}

pub(super) enum FolderAction {
    Save(Option<String>, String),
    Delete(String),
    CopyError,
}

#[rustfmt::skip]
#[component]
pub(super) fn move_dialog(
    ui: &mut Ui,
    open: &mut bool,
    count: usize,
    available: &[VaultFolder],
    target: &mut String,
    busy: bool,
    error: &str,
) -> Option<MoveAction> {
    let tr = ui.translator();
    let mut state = *open;
    let mut copy = false;
    let mut confirmed = false;
    if radix::dialog(ui, tr("Move to folder"), state, radix::Dialog::Prompt).show(ui, |ui| {
        TextRole::Title1.emphasized().text(tr("Move to folder")).show(ui);
        let template = if count == 1 {
            tr("Choose a destination for {count} item.")
        } else {
            tr("Choose a destination for {count} items.")
        };
        let description = interpolate(template, &[("count", &count)]);
        TextRole::Body.text(description).color(MUTED).show(ui);
        TextRole::Label.text(tr("Destination folder")).show(ui);
        let mut folders = vec![(String::new(), tr("No folder").to_owned())];
        folders.extend(available.iter().map(|folder| (folder.id.clone(), folder.name.clone())));
        column().width_full().disabled(busy).show(ui, |ui| {
            picker(ui, "Destination folder", target, &folders);
        });
        if copyable_error(ui, error) {
            copy = true;
        }
        row().width_full().gap(10.).justify(Justify::End).show(ui, |ui| {
            if radix::form_button(tr("Cancel")).aria_label("Cancel move").ghost().radius(RADIUS).show(ui)
                .clicked()
            {
                state = false;
            }
            if radix::form_button(tr("Move")).aria_label("Move selected items").icon(icons::get("folder"))
                .primary().radius(RADIUS).disabled(busy || count == 0).show(ui).clicked()
            {
                confirmed = true;
            }
        });
    }).dismissed()
    {
        state = false;
    }
    *open = state;
    if confirmed { Some(MoveAction::Confirm) } else { copy.then_some(MoveAction::CopyError) }
}

#[rustfmt::skip]
#[component]
pub(super) fn manager(
    ui: &mut Ui,
    open: &mut bool,
    folders: &[VaultFolder],
    names: &mut std::collections::BTreeMap<String, String>,
    new_name: &mut String,
    busy: bool,
    error: &str,
) -> Option<FolderAction> {
    let tr = ui.translator();
    let mut state = *open;
    let mut action = None;
    let style = radix::dialog_style(ui);
    if radix::dialog(ui, tr("Folders"), state, radix::Dialog::Panel).show(ui, |ui| {
        column().width_full().gap(2.).show(ui, |ui| {
            row().width_full().justify(Justify::SpaceBetween).align(Align::Center).show(ui, |ui| {
                TextRole::Title1.emphasized().text(tr("Folders")).show(ui);
                if radix::regular_icon(plico_ui::icon_button(
                    tr("Done"),
                    ControlSize::Large,
                )).focus_ring_offset(-2.).disabled(busy).show_children(ui, |ui| glyph(ui, "close", 16., MUTED))
                    .response.clicked()
                {
                    state = false;
                }
            });
            TextRole::Body.text(tr(
                "Organize your personal vault. Folder names are encrypted.",
            )).color(MUTED).show(ui);
        });
        let row_height = style.folder_row as f32;
        if !folders.is_empty() {
            // Keep the title and create action visible even with a long list.
            let available =
                ui.viewport_size()[1] - 2. * (style.inset + style.gap) as f32 - 156.;
            let visible_rows = (available.min(style.list_height as f32) / row_height).floor().max(1.)
                .min(folders.len() as f32);
            let height = visible_rows * row_height;
            scroll().width_full().height(height).gap(0.).show(ui, |ui| {
                for folder in folders {
                    let id = folder.id.clone();
                    let value = names.entry(id.clone()).or_insert_with(|| folder.name.clone());
                    let mut rename = false;
                    let mut delete = false;
                    ui.keyed(crate::model::business_key(&id), |ui| {
                        row().width_full().height(row_height).shrink(0.).align(Align::Center).padding_x(4.)
                            .gap(8.).show(ui, |ui| {
                                glyph(ui, "folder", 16., MUTED);
                                radix::form_field(text_input(tr("Folder name"), value)).width(0.).grow(1.)
                                    .min_width(0.).disabled(busy).show(ui);
                                let disabled = busy
                                    || value.trim().is_empty()
                                    || value.trim() == folder.name;
                                rename = if style.label_rename {
                                    radix::form_button(tr("Rename")).ghost().disabled(disabled).show(ui).clicked()
                                } else {
                                    tool(ui, "edit", "Rename", disabled)
                                };
                                delete = tool(ui, "trash", "Delete folder", busy);
                            });
                    });
                    if rename {
                        let name = value.clone();
                        action = Some(FolderAction::Save(Some(id), name));
                    } else if delete {
                        action = Some(FolderAction::Delete(id));
                        state = false;
                    }
                }
            });
            hairline_divider(ui);
        }
        row().width_full().gap(8.).align(Align::Center).show(ui, |ui| {
            radix::form_field(text_input(tr("New folder name"), new_name)).placeholder(tr("New folder"))
                .width(0.).grow(1.).min_width(0.).disabled(busy).show(ui);
            if radix::form_button(tr("Create folder")).icon(icons::get("plus")).primary()
                .disabled(busy || new_name.trim().is_empty()).show(ui).clicked()
            {
                let name = std::mem::take(new_name);
                action = Some(FolderAction::Save(None, name));
            }
        });
        if copyable_error(ui, error) {
            action = Some(FolderAction::CopyError);
        }
    }).dismissed()
    {
        state = false;
    }
    *open = state;
    action
}
