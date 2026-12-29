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

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_item_confirmation(&mut self, ui: &mut Ui) {
        match self.session.item_confirmation.show(ui, self.busy) {
            Some(Confirmation::Cancel) => self.save_in_flight = false,
            Some(Confirmation::Submit(operation)) => {
                let history = matches!(operation.as_ref(), Request::PasswordHistory(_));
                let password = self.session.item_confirmation.password.take();
                self.request(Request::ConfirmItem {
                    operation,
                    password,
                });
                if history {
                    self.session.revealed.history.ticket = self.pending;
                }
            }
            None => {}
        }
    }
}

enum Confirmation {
    Cancel,
    Submit(Box<Request>),
}

impl ItemConfirmation {
    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui, busy: bool) -> Option<Confirmation> {
        let tr = ui.translator();
        let mut result = None;
        let mut dialog = std::mem::take(&mut self.dialog);
        let open = dialog;
        let response = vault_style::dialog(
            ui,
            tr("Confirm master password"),
            dialog,
            vault_style::Dialog::Prompt,
        ).dismiss_on_backdrop(false).dismiss_on_escape(!busy).show(ui, |ui| {
            column().width_full().gap(12.).show(ui, |ui| {
                TextRole::Title1.emphasized().text(tr("Confirm master password")).show(ui);
                text(tr("Enter your master password to continue with this protected item.")).color(MUTED).show(ui);
                let placeholder = tr("Master password");
                let submitted = buffer_input(ui, "Master password", &self.password, |input| {
                    input.placeholder(placeholder).autofocus(true).width_full().disabled(busy)
                }).submitted();
                if let Some(message) = &self.message {
                    text(tr(message)).color(Color::Danger).show(ui);
                }
                row().width_full().gap(8.).wrap(true).justify(Justify::End).show(ui, |ui| {
                    if shadcn::button(tr("Cancel")).ghost().disabled(busy).show(ui).clicked() {
                        dialog = false;
                    }
                    let ready = open && !busy && !self.password.is_empty();
                    let confirmed = shadcn::button(if busy { tr("Confirming…") } else { tr("Confirm") }).primary()
                        .disabled(!ready).show(ui).clicked();
                    if ready
                        && (confirmed || submitted)
                        && let Some(operation) = self.operation.take()
                    {
                        self.message = None;
                        result = Some(Confirmation::Submit(operation));
                    }
                });
            });
        });
        if response.dismissed() || (open && !dialog) {
            dialog = false;
            self.password.clear();
            self.message = None;
            self.operation = None;
            result = Some(Confirmation::Cancel);
        }
        self.dialog = dialog;
        result
    }
}
