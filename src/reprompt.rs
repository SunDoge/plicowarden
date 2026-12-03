use crate::{model::Warden, ui::*};
use plico::prelude::*;
use plicowarden_sdk::Request;

pub(crate) struct ItemConfirmation {
    pub(crate) operation: Option<Box<Request>>,
    pub(crate) dialog: ModalState,
    pub(crate) revealed_item: Option<String>,
    pub(crate) locked_details: Option<String>,
    password: TextBuffer,
    message: Option<String>,
}

impl Default for ItemConfirmation {
    fn default() -> Self {
        Self {
            operation: None,
            dialog: ModalState::default(),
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
        self.item_confirmation.dialog.open();
        self.item_confirmation.operation = Some(operation);
        self.item_confirmation.message = message;
    }

    #[component]
    #[rustfmt::skip]
    pub(crate) fn item_confirmation_ui(&mut self, ui: &mut UiContext) {
        let mut dialog = std::mem::take(&mut self.item_confirmation.dialog);
        let open = dialog.is_open();
        let response = modal(ui, &mut dialog)
            .title("Confirm master password").width(420.)
            .header(false).dismiss_on_backdrop(false).dismiss_on_escape(!self.busy)
            .children(|ui| {
                column(ui).width_percent(100.).gap(12.) + |ui| {
                    text(ui, "Confirm master password").font_size(18).weight(650);
                    text(ui, "Enter your master password to continue with this protected item.")
                        .color(MUTED).width_percent(100.);
                    let submitted = text_input(ui, "Master password", &self.item_confirmation.password)
                        .placeholder("Master password").autofocus(true).ime_enabled(false)
                        .width_percent(100.).disabled(self.busy).response().submitted();
                    if let Some(message) = &self.item_confirmation.message {
                        text(ui, message).color(Color::Danger).width_percent(100.);
                    }
                    row(ui).width_percent(100.).gap(8.).wrap(true).justify(Justify::End) + |ui| {
                        if button(ui).text("Cancel").ghost().disabled(self.busy).clicked() {
                            ui.close_modal();
                        }
                        let ready = open && !self.busy && !self.item_confirmation.password.is_empty();
                        let confirmed = button(ui).text(if self.busy { "Confirming…" } else { "Confirm" })
                            .primary().disabled(!ready).clicked();
                        if ready && (confirmed || submitted)
                            && let Some(operation) = self.item_confirmation.operation.take()
                        {
                            let history = matches!(operation.as_ref(), Request::PasswordHistory(_));
                            self.item_confirmation.message = None;
                            self.request(Request::ConfirmItem {
                                operation,
                                password: self.item_confirmation.password.take(),
                            });
                            if history {
                                self.history_ticket = self.pending;
                            }
                        }
                    };
                };
            });
        if response.dismissed() {
            self.item_confirmation.password.clear();
            self.item_confirmation.message = None;
            self.item_confirmation.operation = None;
            self.save_in_flight = false;
        }
        self.item_confirmation.dialog = dialog;
    }
}
