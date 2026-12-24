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
    #[component]
    pub fn show_transfer_modal(&mut self, ui: &mut Ui) {
        if self.session.transfer.confirm_plaintext {
            self.show_plaintext_export_confirmation(ui);
            return;
        }
        if modal(ui.msg("Import / Export"), self.session.transfer_modal_open)
            .width(600.)
            .show(ui, |ui| {
                self.show_transfer_body(ui);
            })
            .dismissed()
        {
            self.session.transfer_modal_open = false;
        }
        if !self.session.transfer_modal_open {
            self.session.transfer.clear_secrets();
        }
    }
    #[component]
    fn show_plaintext_export_confirmation(&mut self, ui: &mut Ui) {
        let mut cancel = false;
        let dismissed = modal(ui.msg("Confirm plaintext export"), true)
            .width(420.)
            .dismiss_on_backdrop(false)
            .dismiss_on_escape(!self.busy)
            .show(ui, |ui| {
                column().width_full().gap(12.).show(ui, |ui| {
                    text(ui.msg("Confirm plaintext export")).font_size(18.).weight(650).show(ui);
                    text(ui.msg("Enter your master password to save an unencrypted copy of your personal vault."))
                        .color(MUTED).show(ui);
                    let placeholder=ui.msg("Master password");
                    let submitted = buffer_input(
                        ui,
                        "Master password",
                        &self.session.transfer.master_password,
                        |input| input.placeholder(placeholder).autofocus(true).width_full().disabled(self.busy),
                    ).submitted();
                    if !self.error.is_empty() {
                        text(&self.error).color(Color::Danger).show(ui);
                    }
                    row().gap(8.).width_full().justify(Justify::End).show(ui, |ui| {
                        cancel = button(ui.msg("Cancel")).ghost().disabled(self.busy).show(ui).clicked();
                        let ready = !self.busy && !self.session.transfer.master_password.is_empty();
                        let clicked = button(if self.busy { ui.msg("Confirming…") } else { ui.msg("Confirm") })
                            .primary().disabled(!ready).show(ui).clicked();
                        if ready && (clicked || submitted) {
                            let password = self.session.transfer.master_password.take();
                            self.error.clear();
                            self.request(Request::ConfirmPlaintextExport(password));
                        }
                    });
                });
            })
            .dismissed();
        if cancel || dismissed {
            self.session.transfer.confirm_plaintext = false;
            self.session.transfer.master_password.clear();
            self.error.clear();
        }
    }

    #[component]
    fn show_transfer_body(&mut self, ui: &mut Ui) {
        let disabled = !self.session.authenticated || self.busy || self.session.transfer_dialog;
        column().width_full().gap(12.).show(ui, |ui| {
            row().width_full().align(Align::Center).gap(12.).show(ui, |ui| {
                column().grow(1.).show(ui, |ui| { text(ui.msg("Import / Export")).font_size(22.).weight(700).show(ui); });
                if tool(ui, "close", "Close import / export", false) {
                    self.session.transfer_modal_open = false;
                }
            });
            row().gap(8.).show(ui, |ui| {
                choice("Export", &mut self.session.transfer.import, false).show(ui);
                choice("Import", &mut self.session.transfer.import, true).show(ui);
            });
            if !self.session.authenticated {
                column().width_full().show(ui, |ui| { text(ui.msg("Connect your account before importing or exporting your vault.")).color(MUTED).show(ui); });
            }
            if !self.session.transfer.import {
                text(ui.msg("Export personal vault")).font_size(18.).weight(650).show(ui);
                column().width_full().show(ui, |ui| { text(ui.msg("JSON preserves supported item types and folders. Organization items, trash and attachment files are excluded.")).font_size(13.).color(MUTED).show(ui); });
                let options = [
                    ("encrypted".into(), "Password-protected JSON".into()),
                    ("json".into(), "JSON (unencrypted)".into()),
                ];
                column().width_full().disabled(disabled).show(ui, |ui| {
                    picker(ui, "Export format", &mut self.session.transfer.format, &options);
                });
                if self.session.transfer.format == "encrypted" {
                    text(ui.msg("Export password")).font_size(13.).weight(600).show(ui);
                    buffer_input(ui, "Export password", &self.session.transfer.export_password, |input| input.width_full().disabled(disabled));
                    text(ui.msg("Confirm export password")).font_size(13.).weight(600).show(ui);
                    buffer_input(ui, "Confirm export password", &self.session.transfer.confirmation, |input| input.width_full().disabled(disabled));
                    column().width_full().show(ui, |ui| { text(ui.msg("Use at least 8 characters. You will need this password to restore the export.")).font_size(12.).color(MUTED).show(ui); });
                } else {
                    column().width_full().show(ui, |ui| { text(ui.msg("This file will contain your passwords in plain text.")).color(Color::Warning).show(ui); });
                    checkbox(ui.msg("Export without encryption"), &mut self.session.transfer.plaintext_ack).disabled(disabled).show(ui);
                }
                column().width_full().show(ui, |ui| { text(ui.msg("Choose a new filename; existing files will not be overwritten.")).font_size(12.).color(MUTED).show(ui); });
                if button(ui.msg("Export vault to file")).icon(crate::icons::get("save")).primary().radius(RADIUS).elevation(Elevation::CONTROL).disabled(disabled || !self.session.transfer.export_ready()).show(ui).clicked()
                {
                    self.begin_export();
                }
            } else {
                text(ui.msg("Import into personal vault")).font_size(18.).weight(650).show(ui);
                column().width_full().show(ui, |ui| { text(ui.msg("Choose a file up to 10 MiB. Importing the same file twice creates duplicates.")).font_size(13.).color(MUTED).show(ui); });
                let options = [
                    ("backup".into(), "Bitwarden password-protected JSON".into()),
                    ("kdbx".into(), "KeePass database".into()),
                ];
                column().width_full().disabled(disabled).show(ui, |ui| {
                    let format = self.session.transfer.import_format.clone();
                    picker(ui, "Import format", &mut self.session.transfer.import_format, &options);
                    if self.session.transfer.import_format != format {
                        self.session.transfer.import_password.clear();
                    }
                });
                let backup = self.session.transfer.import_format == "backup";
                let password_label = if backup { "Backup password" } else { "Database password" };
                text(password_label).font_size(13.).weight(600).show(ui);
                buffer_input(ui, password_label, &self.session.transfer.import_password, |input| input.width_full().disabled(disabled));
                if !backup {
                    text(ui.msg("Key file path (optional)")).font_size(13.).weight(600).show(ui);
                    text_input(ui.msg("Key file path"), &mut self.session.transfer.key_file).width_full().disabled(disabled).show(ui);
                }
                checkbox(ui.msg("Import into my personal vault"), &mut self.session.transfer.import_ack).disabled(disabled).show(ui);
                if button(ui.msg("Choose file and import")).icon(crate::icons::get("plus")).primary().radius(RADIUS).elevation(Elevation::CONTROL).disabled(disabled || !self.session.transfer.import_ack || (backup && self.session.transfer.import_password.is_empty())).show(ui).clicked()
                {
                    self.begin_import();
                }
            }
            if self.session.transfer_dialog {
                column().width_full().show(ui, |ui| { text(ui.msg("Choose a file in the system dialog.")).color(MUTED).show(ui); });
            }
        });
    }
}
