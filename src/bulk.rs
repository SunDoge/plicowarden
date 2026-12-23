use crate::{model::Warden, ui::*};
use plico_tree::prelude::*;

impl Warden {
    #[component]
    pub(crate) fn show_bulk_toolbar(&mut self, ui: &mut Ui, visible: &VisibleItems) {
        let disabled = self.busy || !self.authenticated || self.bulk_selected.is_empty();
        let all_favorite = !self.bulk_selected.is_empty()
            && visible
                .iter()
                .map(|row| &self.items[row.index])
                .filter(|item| self.bulk_selected.contains(&item.id))
                .all(|item| item.favorite);
        surface().padding_x(14.).padding_y(8.).show(ui, |ui| {
            row()
                .width_full()
                .gap(8.)
                .align(Align::Center)
                .wrap(true)
                .show(ui, |ui| {
                    column().grow(1.).show(ui, |ui| {
                        text(format!("{} selected", self.bulk_selected.len()))
                            .font_size(13.)
                            .weight(650)
                            .show(ui);
                    });
                    if button(ui.msg("All"))
                        .aria_label("Select all visible")
                        .ghost()
                        .disabled(self.busy || visible.len() > 500)
                        .show(ui)
                        .clicked()
                    {
                        self.bulk_selected
                            .extend(visible.iter().map(|row| self.items[row.index].id.clone()));
                    }
                    if tool(ui, "minus", "Clear selection", self.busy) {
                        self.bulk_selected.clear();
                    }
                    let actions: &[(&str, &str, &str)] = if self.filter == "Trash" {
                        &[
                            ("restore", "Restore selected", "restore"),
                            ("purge", "Delete selected permanently", "trash"),
                        ]
                    } else {
                        &[
                            (
                                if all_favorite {
                                    "unfavorite"
                                } else {
                                    "favorite"
                                },
                                if all_favorite {
                                    "Unfavorite selected"
                                } else {
                                    "Favorite selected"
                                },
                                "star",
                            ),
                            (
                                if self.filter == "Archive" {
                                    "unarchive"
                                } else {
                                    "archive"
                                },
                                if self.filter == "Archive" {
                                    "Unarchive selected"
                                } else {
                                    "Archive selected"
                                },
                                "archive",
                            ),
                            ("trash", "Trash selected", "trash"),
                        ]
                    };
                    for &(action, label, name) in actions {
                        ui.keyed(action, |ui| {
                            if tool(ui, name, label, disabled) {
                                if action == "trash" || action == "purge" {
                                    self.bulk_confirm = Some(action.into());
                                    self.bulk_modal_open = true;
                                } else {
                                    self.apply_bulk_action(action);
                                }
                            }
                        });
                    }
                    if self.filter != "Trash"
                        && tool(ui, "folder", "Move selected to folder", disabled)
                    {
                        self.open_move_dialog(self.bulk_selected.iter().cloned().collect());
                    }
                    if tool(ui, "close", "Done selecting", self.busy) {
                        self.bulk_mode = false;
                        self.bulk_selected.clear();
                    }
                });
            if !self.authenticated {
                text(ui.msg("Connect your account to update selected items."))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            }
        });
    }
    #[component]
    pub fn show_bulk_confirmation(&mut self, ui: &mut Ui) {
        let mut state = std::mem::take(&mut self.bulk_modal_open);
        let mut confirm = false;
        let action = self.bulk_confirm.clone().unwrap_or_default();
        if radix::dialog(
            ui,
            ui.msg("Confirm bulk action"),
            state,
            radix::Dialog::Prompt,
        )
        .show(ui, |ui| {
            TextRole::Title2
                .emphasized()
                .text(ui.msg("Confirm bulk action"))
                .show(ui);
            column().width_full().show(ui, |ui| {
                text(format!(
                    "{} {} items?",
                    if action == "purge" {
                        "Permanently delete"
                    } else {
                        "Move to trash"
                    },
                    self.bulk_selected.len()
                ))
                .font_size(22.)
                .weight(650)
                .show(ui);
            });
            column().width_full().show(ui, |ui| {
                text(if action == "purge" {
                    ui.msg("This cannot be undone.")
                } else {
                    ui.msg("You can restore these items from Trash.")
                })
                .color(MUTED)
                .show(ui);
            });
            row()
                .gap(8.)
                .wrap(true)
                .justify(Justify::End)
                .width_full()
                .show(ui, |ui| {
                    if radix::form_button(ui.msg("Cancel bulk action"))
                        .show(ui)
                        .clicked()
                    {
                        state = false;
                    }
                    if radix::form_button(ui.msg("Confirm bulk action"))
                        .primary()
                        .background(Color::Danger)
                        .disabled(self.busy || self.bulk_selected.is_empty())
                        .show(ui)
                        .clicked()
                    {
                        confirm = true;
                        state = false;
                    }
                });
        })
        .dismissed()
        {
            state = false;
        };
        self.bulk_modal_open = state;
        if confirm {
            self.apply_bulk_action(&action);
        }
        if !self.bulk_modal_open {
            self.bulk_confirm = None;
        }
    }
}
