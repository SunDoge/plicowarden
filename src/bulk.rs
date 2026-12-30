use crate::{model::Warden, ui::*};
use plico_tree::prelude::*;

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_bulk_toolbar(&mut self, ui: &mut Ui, visible: &VisibleItems) {
        let session = &mut self.session;
        match session.bulk.toolbar(ui, visible, &session.items, &session.filter, session.authenticated, self.busy) {
            Some(BulkIntent::Apply(action)) => self.apply_bulk_action(action),
            Some(BulkIntent::Move) => {
                self.open_move_dialog(self.session.bulk.selected.iter().cloned().collect())
            }
            None => {}
        }
    }

    #[rustfmt::skip]
    #[component]
    pub fn show_bulk_confirmation(&mut self, ui: &mut Ui) {
        if let Some(action) = self.session.bulk.confirmation(ui, self.busy) {
            self.apply_bulk_action(&action);
        }
    }
}

enum BulkIntent {
    Apply(&'static str),
    Move,
}

impl crate::model::BulkState {
    #[rustfmt::skip]
    #[component]
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        visible: &VisibleItems,
        items: &[crate::model::Item],
        filter: &str,
        authenticated: bool,
        busy: bool,
    ) -> Option<BulkIntent> {
        let tr = ui.translator();
        let mut intent = None;
        let disabled = busy || !authenticated || self.selected.is_empty();
        let all_favorite = !self.selected.is_empty()
            && visible.iter().map(|row| &items[row.index]).filter(|item| self.selected.contains(&item.id))
                .all(|item| item.favorite);
        surface().padding_x(14.).padding_y(8.).show(ui, |ui| {
            row().width_full().gap(8.).align(Align::Center).wrap(true).show(ui, |ui| {
                column().grow(1.).show(ui, |ui| {
                    text(format!("{} selected", self.selected.len())).font_size(13.).weight(650).show(ui);
                });
                if button(tr("All")).aria_label("Select all visible").ghost().disabled(busy || visible.len() > 500)
                    .show(ui).clicked()
                {
                    self.selected.extend(visible.iter().map(|row| items[row.index].id.clone()));
                }
                if tool(ui, "minus", "Clear selection", busy) {
                    self.selected.clear();
                }
                let actions: &[(&str, &str, &str)] = if filter == "Trash" {
                    &[
                        ("restore", "Restore selected", "restore"),
                        ("purge", "Delete selected permanently", "trash"),
                    ]
                } else {
                    &[
                        (
                            if all_favorite { "unfavorite" } else { "favorite" },
                            if all_favorite { "Unfavorite selected" } else { "Favorite selected" },
                            "star",
                        ),
                        (
                            if filter == "Archive" { "unarchive" } else { "archive" },
                            if filter == "Archive" { "Unarchive selected" } else { "Archive selected" },
                            "archive",
                        ),
                        ("trash", "Trash selected", "trash"),
                    ]
                };
                for &(action, label, name) in actions {
                    ui.keyed(action, |ui| {
                        if tool(ui, name, label, disabled) {
                            if action == "trash" || action == "purge" {
                                self.confirm = Some(action.into());
                                self.modal_open = true;
                            } else {
                                intent = Some(BulkIntent::Apply(action));
                            }
                        }
                    });
                }
                if filter != "Trash" && tool(ui, "folder", "Move selected to folder", disabled) {
                    intent = Some(BulkIntent::Move);
                }
                if tool(ui, "close", "Done selecting", busy) {
                    self.mode = false;
                    self.selected.clear();
                }
            });
            if !authenticated {
                text(tr("Connect your account to update selected items.")).font_size(12.).color(MUTED).show(ui);
            }
        });
        intent
    }

    #[rustfmt::skip]
    #[component]
    fn confirmation(&mut self, ui: &mut Ui, busy: bool) -> Option<String> {
        let tr = ui.translator();
        let mut state = std::mem::take(&mut self.modal_open);
        let mut confirm = false;
        let action = self.confirm.clone().unwrap_or_default();
        if vault_style::dialog(ui, tr("Confirm bulk action"), state, vault_style::Dialog::Prompt).show(ui, |ui| {
            TextRole::Title2.emphasized().text(tr("Confirm bulk action")).show(ui);
            column().width_full().show(ui, |ui| {
                text(format!(
                    "{} {} items?",
                    if action == "purge" {
                        "Permanently delete"
                    } else {
                        "Move to trash"
                    },
                    self.selected.len()
                )).font_size(22.).weight(650).show(ui);
            });
            column().width_full().show(ui, |ui| {
                text(if action == "purge" {
                    tr("This cannot be undone.")
                } else {
                    tr("You can restore these items from Trash.")
                }).color(MUTED).show(ui);
            });
            row().gap(8.).wrap(true).justify(Justify::End).width_full().show(ui, |ui| {
                if shadcn::button(tr("Cancel bulk action")).show(ui).clicked() {
                    state = false;
                }
                if shadcn::button(tr("Confirm bulk action")).primary().background(Color::Danger)
                    .disabled(busy || self.selected.is_empty()).show(ui).clicked()
                {
                    confirm = true;
                    state = false;
                }
            });
        }).dismissed()
        {
            state = false;
        };
        self.modal_open = state;
        if !self.modal_open {
            self.confirm = None;
        }
        confirm.then_some(action)
    }
}
