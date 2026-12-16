use crate::{model::Warden, ui::*};
use plico::TextBuffer;
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

pub(crate) struct ItemConfirmation {
    pub(crate) operation: Option<Box<Request>>,
    pub(crate) dialog: bool,
    pub(crate) revealed_item: Option<String>,
    pub(crate) locked_details: Option<String>,
    password: TextBuffer,
    message: Option<String>,
}

impl Default for ItemConfirmation {
    fn default() -> Self {
        Self {
            operation: None,
            dialog: false,
            revealed_item: None,
            locked_details: None,
            password: TextBuffer::secret(),
            message: None,
        }
    }
}

impl Warden {
    pub(crate) fn require_item_confirmation(
        &mut self,
        operation: Box<Request>,
        message: Option<String>,
    ) {
        self.item_confirmation.dialog = true;
        self.item_confirmation.operation = Some(operation);
        self.item_confirmation.message = message;
    }

    #[component]
    pub(crate) fn show_item_confirmation(&mut self, ui: &mut Ui) {
        let mut dialog = std::mem::take(&mut self.item_confirmation.dialog);
        let open = dialog;
        let response = modal(ui.msg("Confirm master password"), dialog)
            .width(420.)
            .dismiss_on_backdrop(false)
            .dismiss_on_escape(!self.busy)
            .show(ui, |ui| {
                column().width_full().gap(12.).show(ui, |ui| {
                    text(ui.msg("Confirm master password"))
                        .font_size(18.)
                        .weight(650)
                        .show(ui);
                    text(
                        ui.msg("Enter your master password to continue with this protected item."),
                    )
                    .color(MUTED)
                    .show(ui);
                    let placeholder = ui.msg("Master password");
                    let submitted = buffer_input(
                        ui,
                        "Master password",
                        &self.item_confirmation.password,
                        |input| {
                            input
                                .placeholder(placeholder)
                                .autofocus(true)
                                .width_full()
                                .disabled(self.busy)
                        },
                    )
                    .submitted();
                    if let Some(message) = &self.item_confirmation.message {
                        text(ui.msg(message)).color(Color::Danger).show(ui);
                    }
                    row()
                        .width_full()
                        .gap(8.)
                        .wrap(true)
                        .justify(Justify::End)
                        .show(ui, |ui| {
                            if button(ui.msg("Cancel"))
                                .ghost()
                                .disabled(self.busy)
                                .show(ui)
                                .clicked()
                            {
                                dialog = false;
                            }
                            let ready =
                                open && !self.busy && !self.item_confirmation.password.is_empty();
                            let confirmed = button(if self.busy {
                                ui.msg("Confirming…")
                            } else {
                                ui.msg("Confirm")
                            })
                            .primary()
                            .disabled(!ready)
                            .show(ui)
                            .clicked();
                            if ready
                                && (confirmed || submitted)
                                && let Some(operation) = self.item_confirmation.operation.take()
                            {
                                let history =
                                    matches!(operation.as_ref(), Request::PasswordHistory(_));
                                self.item_confirmation.message = None;
                                self.request(Request::ConfirmItem {
                                    operation,
                                    password: self.item_confirmation.password.take(),
                                });
                                if history {
                                    self.history_ticket = self.pending;
                                }
                            }
                        });
                });
            });
        if response.dismissed() || (open && !dialog) {
            dialog = false;
            self.item_confirmation.password.clear();
            self.item_confirmation.message = None;
            self.item_confirmation.operation = None;
            self.save_in_flight = false;
        }
        self.item_confirmation.dialog = dialog;
    }
}
