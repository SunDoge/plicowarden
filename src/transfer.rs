use crate::{
    model::{HostCommand, Warden},
    ui::*,
};
use plico::TextBuffer;
use plico_tree::prelude::*;
use plicowarden_sdk::{
    Request,
    service::{ExportAuthorization, PlaintextExportPermit},
};
use zeroize::Zeroizing;

pub struct TransferForm {
    pub format: String,
    pub import: bool,
    pub import_format: String,
    pub export_password: TextBuffer,
    pub confirmation: TextBuffer,
    pub import_password: TextBuffer,
    pub key_file: String,
    pub plaintext_ack: bool,
    confirm_plaintext: bool,
    master_password: TextBuffer,
    pub import_ack: bool,
}

impl Default for TransferForm {
    fn default() -> Self {
        Self {
            format: "encrypted".into(),
            import: false,
            import_format: "backup".into(),
            export_password: TextBuffer::secret(),
            confirmation: TextBuffer::secret(),
            import_password: TextBuffer::secret(),
            key_file: String::new(),
            plaintext_ack: false,
            confirm_plaintext: false,
            master_password: TextBuffer::secret(),
            import_ack: false,
        }
    }
}

impl TransferForm {
    pub fn clear_secrets(&mut self) {
        self.export_password.clear();
        self.confirmation.clear();
        self.import_password.clear();
        self.plaintext_ack = false;
        self.confirm_plaintext = false;
        self.master_password.clear();
        self.import_ack = false;
    }
    pub fn export_ready(&self) -> bool {
        if self.format == "json" {
            return self.plaintext_ack;
        }
        self.export_password.with_value(|password| {
            password.chars().count() >= 8
                && self
                    .confirmation
                    .with_value(|confirmation| password == confirmation)
        })
    }
}

pub enum TransferIntent {
    SendFile(Box<plicowarden_sdk::service::sends::Draft>),
    Export(ExportAuthorization),
    ImportKdbx {
        password: Zeroizing<String>,
        key_file: Option<std::path::PathBuf>,
    },
    ImportBackup {
        password: Zeroizing<String>,
    },
    DownloadAttachment {
        id: String,
        attachment: String,
        filename: String,
    },
    UploadAttachment {
        id: String,
    },
}

impl TransferIntent {
    /// Host-only file selection. No UI state is captured by the dialog worker.
    pub(crate) fn choose_file(self) -> Option<Request> {
        match self {
            Self::SendFile(draft) => {
                let path = rfd::FileDialog::new()
                    .set_title("Choose a file to encrypt and share")
                    .pick_file()?;
                Some(Request::Send(
                    plicowarden_sdk::service::sends::Action::Save(draft, Some(path)),
                ))
            }
            Self::Export(authorization) => {
                let path = rfd::FileDialog::new()
                    .set_title("Export personal vault")
                    .add_filter("Bitwarden JSON", &["json"])
                    .set_file_name("plicowarden-export.json")
                    .save_file()?;
                Some(Request::ExportVault {
                    path,
                    authorization,
                })
            }
            Self::ImportKdbx { password, key_file } => {
                let path = rfd::FileDialog::new()
                    .set_title("Import KeePass database")
                    .add_filter("KeePass database", &["kdbx"])
                    .pick_file()?;
                Some(Request::ImportKdbx {
                    path,
                    password,
                    key_file,
                })
            }
            Self::ImportBackup { password } => {
                let path = rfd::FileDialog::new()
                    .set_title("Restore Bitwarden backup")
                    .add_filter("Bitwarden JSON backup", &["json"])
                    .pick_file()?;
                Some(Request::ImportBackup { path, password })
            }
            Self::DownloadAttachment {
                id,
                attachment,
                filename,
            } => {
                let suggested = filename
                    .rsplit(['/', '\\'])
                    .next()
                    .filter(|segment| !segment.is_empty() && !matches!(*segment, "." | ".."))
                    .unwrap_or("attachment");
                let path = rfd::FileDialog::new()
                    .set_title("Save attachment")
                    .set_file_name(suggested)
                    .save_file()?;
                Some(Request::DownloadAttachment {
                    id,
                    attachment,
                    path,
                })
            }
            Self::UploadAttachment { id } => {
                let path = rfd::FileDialog::new()
                    .set_title("Choose an attachment")
                    .pick_file()?;
                Some(Request::UploadAttachment { id, path })
            }
        }
    }
}

impl Warden {
    pub(crate) fn choose_transfer_file(&mut self, intent: TransferIntent) {
        if self.session.authenticated && !self.busy && !self.session.transfer_dialog {
            self.session.transfer_dialog = true;
            self.error.clear();
            self.notice.clear();
            self.commands.push(HostCommand::Transfer(intent));
        }
    }

    pub fn begin_export(&mut self) {
        if !self.session.authenticated
            || self.busy
            || self.session.transfer_dialog
            || !self.session.transfer.export_ready()
        {
            return;
        }
        self.error.clear();
        self.notice.clear();
        if self.session.transfer.format == "json" {
            self.session.transfer.confirm_plaintext = true;
            return;
        }
        let password = self.session.transfer.export_password.take();
        self.session.transfer.confirmation.clear();
        self.choose_transfer_file(TransferIntent::Export(ExportAuthorization::Encrypted(
            password,
        )));
    }

    pub(crate) fn plaintext_export_authorized(&mut self, permit: PlaintextExportPermit) {
        if self.session.transfer.confirm_plaintext {
            self.session.transfer.confirm_plaintext = false;
            self.session.transfer.plaintext_ack = false;
            self.choose_transfer_file(TransferIntent::Export(ExportAuthorization::Plaintext(
                permit,
            )));
        }
    }

    pub fn begin_import(&mut self) {
        if !self.session.authenticated
            || self.busy
            || self.session.transfer_dialog
            || !self.session.transfer.import_ack
            || (self.session.transfer.import_format == "backup"
                && self.session.transfer.import_password.is_empty())
        {
            return;
        }
        let password = self.session.transfer.import_password.take();
        let key_file = (!self.session.transfer.key_file.trim().is_empty())
            .then(|| self.session.transfer.key_file.trim().into());
        self.session.transfer_dialog = true;
        self.error.clear();
        self.notice.clear();
        let intent = if self.session.transfer.import_format == "backup" {
            TransferIntent::ImportBackup { password }
        } else {
            TransferIntent::ImportKdbx { password, key_file }
        };
        self.commands.push(HostCommand::Transfer(intent));
    }

    #[rustfmt::skip]
    #[component]
    pub fn show_transfer_modal(&mut self, ui: &mut Ui) {
        let tr = ui.translator();
        if self.session.transfer.confirm_plaintext {
            match self.session.transfer.confirm_export(ui, self.busy, &self.error)
            {
                Some(ExportDecision::Confirm) => {
                    self.error.clear();
                    self.request(Request::ConfirmPlaintextExport(self.session.transfer.master_password.take()));
                }
                Some(ExportDecision::Cancel) => self.error.clear(),
                None => {}
            }
            return;
        }
        let session = &mut self.session;
        let mut intent = None;
        if modal(tr("Import / Export"), session.transfer_modal_open).width(600.).show(ui, |ui| {
            intent = session.transfer.body(ui, session.authenticated, self.busy, session.transfer_dialog);
        }).dismissed()
        {
            intent = Some(TransferAction::Close);
        }
        match intent {
            Some(TransferAction::Close) => self.session.transfer_modal_open = false,
            Some(TransferAction::Export) => self.begin_export(),
            Some(TransferAction::Import) => self.begin_import(),
            None => {}
        }
        if !self.session.transfer_modal_open {
            self.session.transfer.clear_secrets();
        }
    }
}

enum ExportDecision {
    Confirm,
    Cancel,
}

enum TransferAction {
    Close,
    Export,
    Import,
}

impl TransferForm {
    #[rustfmt::skip]
    #[component]
    fn confirm_export(&mut self, ui: &mut Ui, busy: bool, error: &str) -> Option<ExportDecision> {
        let tr = ui.translator();
        let mut decision = None;
        let mut cancel = false;
        let dismissed = modal(tr("Confirm plaintext export"), true).width(420.).dismiss_on_backdrop(false)
            .dismiss_on_escape(!busy).show(ui, |ui| {
                column().width_full().gap(12.).show(ui, |ui| {
                    text(tr("Confirm plaintext export")).font_size(18.).weight(650).show(ui);
                    text(tr("Enter your master password to save an unencrypted copy of your personal vault."))
                        .color(MUTED).show(ui);
                    let placeholder = tr("Master password");
                    let submitted = buffer_input(ui, "Master password", &self.master_password, |input| {
                        input.placeholder(placeholder).autofocus(true).width_full().disabled(busy)
                    }).submitted();
                    if !error.is_empty() {
                        text(error).color(Color::Danger).show(ui);
                    }
                    row().gap(8.).width_full().justify(Justify::End).show(ui, |ui| {
                        cancel = button(tr("Cancel")).ghost().disabled(busy).show(ui).clicked();
                        let ready = !busy && !self.master_password.is_empty();
                        let clicked = button(if busy { tr("Confirming…") } else { tr("Confirm") }).primary()
                            .disabled(!ready).show(ui).clicked();
                        if ready && (clicked || submitted) {
                            decision = Some(ExportDecision::Confirm);
                        }
                    });
                });
            }).dismissed();
        if cancel || dismissed {
            self.confirm_plaintext = false;
            self.master_password.clear();
            decision = Some(ExportDecision::Cancel);
        }
        decision
    }

    #[rustfmt::skip]
    #[component]
    fn body(
        &mut self,
        ui: &mut Ui,
        authenticated: bool,
        busy: bool,
        choosing: bool,
    ) -> Option<TransferAction> {
        let tr = ui.translator();
        let mut action = None;
        let disabled = !authenticated || busy || choosing;
        column().width_full().gap(12.).show(ui, |ui| {
            row().width_full().align(Align::Center).gap(12.).show(ui, |ui| {
                column().grow(1.).show(ui, |ui| {
                    text(tr("Import / Export")).font_size(22.).weight(700).show(ui);
                });
                if tool(ui, "close", "Close import / export", false) {
                    action = Some(TransferAction::Close);
                }
            });
            row().gap(8.).show(ui, |ui| {
                choice("Export", &mut self.import, false).show(ui);
                choice("Import", &mut self.import, true).show(ui);
            });
            if !authenticated {
                column().width_full().show(ui, |ui| {
                    text(tr("Connect your account before importing or exporting your vault.")).color(MUTED).show(ui);
                });
            }

            let requested = if self.import {
                self.import_controls(ui, disabled).then_some(TransferAction::Import)
            } else {
                self.export_controls(ui, disabled).then_some(TransferAction::Export)
            };
            if action.is_none() {
                action = requested;
            }
            if choosing {
                column().width_full().show(ui, |ui| {
                    text(tr("Choose a file in the system dialog.")).color(MUTED).show(ui);
                });
            }
        });
        action
    }

    #[rustfmt::skip]
    #[component]
    fn export_controls(&mut self, ui: &mut Ui, disabled: bool) -> bool {
        let tr = ui.translator();
        text(tr("Export personal vault")).font_size(18.).weight(650).show(ui);
        column().width_full().show(ui, |ui| {
            text(tr("JSON preserves supported item types and folders. Organization items, trash and attachment files are excluded."))
                .font_size(13.).color(MUTED).show(ui);
        });
        let options = [
            ("encrypted".into(), "Password-protected JSON".into()),
            ("json".into(), "JSON (unencrypted)".into()),
        ];
        column().width_full().disabled(disabled).show(ui, |ui| {
            picker(ui, "Export format", &mut self.format, &options);
        });
        if self.format == "encrypted" {
            text(tr("Export password")).font_size(13.).weight(600).show(ui);
            buffer_input(ui, "Export password", &self.export_password, |input| {
                input.width_full().disabled(disabled)
            });
            text(tr("Confirm export password")).font_size(13.).weight(600).show(ui);
            buffer_input(ui, "Confirm export password", &self.confirmation, |input| {
                input.width_full().disabled(disabled)
            });
            column().width_full().show(ui, |ui| {
                text(tr(
                    "Use at least 8 characters. You will need this password to restore the export.",
                )).font_size(12.).color(MUTED).show(ui);
            });
        } else {
            column().width_full().show(ui, |ui| {
                text(tr("This file will contain your passwords in plain text.")).color(Color::Warning).show(ui);
            });
            checkbox(tr("Export without encryption"), &mut self.plaintext_ack).disabled(disabled).show(ui);
        }
        column().width_full().show(ui, |ui| {
            text(tr(
                "Choose a new filename; existing files will not be overwritten.",
            )).font_size(12.).color(MUTED).show(ui);
        });
        button(tr("Export vault to file")).icon(crate::icons::get("save")).primary().radius(RADIUS)
            .elevation(Elevation::CONTROL).disabled(disabled || !self.export_ready()).show(ui).clicked()
    }

    #[rustfmt::skip]
    #[component]
    fn import_controls(&mut self, ui: &mut Ui, disabled: bool) -> bool {
        let tr = ui.translator();
        text(tr("Import into personal vault")).font_size(18.).weight(650).show(ui);
        column().width_full().show(ui, |ui| {
            text(tr(
                "Choose a file up to 10 MiB. Importing the same file twice creates duplicates.",
            )).font_size(13.).color(MUTED).show(ui);
        });
        let options = [
            ("backup".into(), "Bitwarden password-protected JSON".into()),
            ("kdbx".into(), "KeePass database".into()),
        ];
        column().width_full().disabled(disabled).show(ui, |ui| {
            let format = self.import_format.clone();
            picker(ui, "Import format", &mut self.import_format, &options);
            if self.import_format != format {
                self.import_password.clear();
            }
        });
        let backup = self.import_format == "backup";
        let password_label = if backup { "Backup password" } else { "Database password" };
        text(password_label).font_size(13.).weight(600).show(ui);
        buffer_input(ui, password_label, &self.import_password, |input| {
            input.width_full().disabled(disabled)
        });
        if !backup {
            text(tr("Key file path (optional)")).font_size(13.).weight(600).show(ui);
            text_input(tr("Key file path"), &mut self.key_file).width_full().disabled(disabled).show(ui);
        }
        checkbox(tr("Import into my personal vault"), &mut self.import_ack).disabled(disabled).show(ui);
        button(tr("Choose file and import")).icon(crate::icons::get("plus")).primary().radius(RADIUS)
            .elevation(Elevation::CONTROL)
            .disabled(disabled || !self.import_ack || (backup && self.import_password.is_empty())).show(ui).clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Harness {
        form: TransferForm,
        actions: Vec<TransferAction>,
    }

    impl TreeView for Harness {
        fn show(&mut self, ui: &mut Ui) {
            if let Some(action) = self.form.body(ui, true, false, false) {
                self.actions.push(action);
            }
        }
    }

    #[test]
    fn switching_transfer_tabs_stays_local_and_close_reaches_the_host() {
        let mut t = plico_tree::TreeTester::new(Harness::default());
        t.click("Import");
        assert!(t.view().form.import);
        t.click("Import into my personal vault");
        assert!(t.view().form.import_ack);
        t.click("Export");
        assert!(!t.view().form.import);
        assert!(t.view().actions.is_empty());
        t.click("Close import / export");
        assert!(matches!(
            t.view().actions.as_slice(),
            [TransferAction::Close]
        ));
    }
}
