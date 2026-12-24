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
        self.session.item_confirmation.dialog = true;
        self.session.item_confirmation.operation = Some(operation);
        self.session.item_confirmation.message = message;
    }

    #[component]
    pub(crate) fn show_item_confirmation(&mut self, ui: &mut Ui) {
        let mut dialog = std::mem::take(&mut self.session.item_confirmation.dialog);
        let open = dialog;
        let response = radix::dialog(
            ui,
            ui.msg("Confirm master password"),
            dialog,
            radix::Dialog::Prompt,
        )
        .dismiss_on_backdrop(false)
        .dismiss_on_escape(!self.busy)
        .show(ui, |ui| {
            column().width_full().gap(12.).show(ui, |ui| {
                TextRole::Title1
                    .emphasized()
                    .text(ui.msg("Confirm master password"))
                    .show(ui);
                text(ui.msg("Enter your master password to continue with this protected item."))
                    .color(MUTED)
                    .show(ui);
                let placeholder = ui.msg("Master password");
                let submitted = buffer_input(
                    ui,
                    "Master password",
                    &self.session.item_confirmation.password,
                    |input| {
                        input
                            .placeholder(placeholder)
                            .autofocus(true)
                            .width_full()
                            .disabled(self.busy)
                    },
                )
                .submitted();
                if let Some(message) = &self.session.item_confirmation.message {
                    text(ui.msg(message)).color(Color::Danger).show(ui);
                }
                row()
                    .width_full()
                    .gap(8.)
                    .wrap(true)
                    .justify(Justify::End)
                    .show(ui, |ui| {
                        if radix::form_button(ui.msg("Cancel"))
                            .ghost()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                        {
                            dialog = false;
                        }
                        let ready = open
                            && !self.busy
                            && !self.session.item_confirmation.password.is_empty();
                        let confirmed = radix::form_button(if self.busy {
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
                            && let Some(operation) = self.session.item_confirmation.operation.take()
                        {
                            let history = matches!(operation.as_ref(), Request::PasswordHistory(_));
                            self.session.item_confirmation.message = None;
                            self.request(Request::ConfirmItem {
                                operation,
                                password: self.session.item_confirmation.password.take(),
                            });
                            if history {
                                self.session.revealed.history.ticket = self.pending;
                            }
                        }
                    });
            });
        });
        if response.dismissed() || (open && !dialog) {
            dialog = false;
            self.session.item_confirmation.password.clear();
            self.session.item_confirmation.message = None;
            self.session.item_confirmation.operation = None;
            self.save_in_flight = false;
        }
        self.session.item_confirmation.dialog = dialog;
    }
}
