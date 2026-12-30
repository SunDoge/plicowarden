use crate::{
    icons,
    model::{HostCommand, Warden},
    ui::*,
};
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

use plicowarden_sdk::service::VaultFolder;
mod approvals;
mod folders;
use folders::{FolderAction, MoveAction};

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_move_dialog(&mut self, ui: &mut Ui) {
        let session = &mut self.session;
        match folders::move_dialog(ui, &mut session.move_modal_open, session.move_ids.len(), &session.folders,
            &mut session.move_folder, self.busy, &self.error) {
            Some(MoveAction::Confirm) => self.move_items(),
            Some(MoveAction::CopyError) => self.commands.push(HostCommand::CopyError(self.error.clone())),
            None => {}
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_folder_manager(&mut self, ui: &mut Ui) {
        let session = &mut self.session;
        match folders::manager(ui, &mut session.folders_modal_open, &session.folders, &mut session.folder_names,
            &mut session.folder_name, self.busy, &self.error) {
            Some(FolderAction::Save(id, name)) => self.request(Request::Folder {
                id,
                name,
                delete: false,
            }),
            Some(FolderAction::Delete(id)) => self.ask(&id, "deleteFolder"),
            Some(FolderAction::CopyError) => self.commands.push(HostCommand::CopyError(self.error.clone())),
            None => {}
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_confirm_modal(&mut self, ui: &mut Ui) {
        let session = &mut self.session;
        let attachment = session.attachment_delete.as_ref();
        let confirm = session.confirm_action.as_ref();
        if confirmation(ui, &mut session.confirm_modal_open, confirm.map(|(_, a)| a.as_str()),
            attachment.map(|(_, _, name)| name.as_str()), self.busy) {
            if let Some((id, attachment, _)) = session.attachment_delete.take() {
                self.request(Request::DeleteAttachment { id, attachment });
            } else if let Some((id, action)) = session.confirm_action.clone() {
                if action == "deleteFolder" {
                    self.request(Request::Folder {
                        id: Some(id),
                        name: String::new(),
                        delete: true,
                    });
                } else {
                    self.action(&id, &action);
                }
            }
        }
        if !self.session.confirm_modal_open {
            self.session.attachment_delete = None;
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_ssh_approval(&mut self, ui: &mut Ui) {
        let ssh = &mut self.session.ssh;
        if let Some(allow) =
            approvals::ssh(ui, &mut ssh.modal_open, ssh.approvals.front(), self.busy)
            && let Some(approval) = ssh.approvals.front()
        {
            let id = approval.id;
            self.decide_ssh(id, allow);
            ui.request_rebuild();
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_auth_request(&mut self, ui: &mut Ui) {
        let session = &mut self.session;
        if let Some(approve) = approvals::sign_in(
            ui,
            &mut session.auth_request_modal_open,
            session.auth_requests.front(),
            &session.account_email,
            &self.login,
            self.busy,
        ) && let Some(request) = session.auth_requests.front()
        {
            let id = request.id.clone();
            session.auth_request_modal_open = true;
            self.request(Request::AnswerAuthRequest { id, approve });
            ui.request_rebuild();
        }
    }
}

#[rustfmt::skip]
#[component]
fn confirmation(
    ui: &mut Ui,
    open: &mut bool,
    command: Option<&str>,
    attachment: Option<&str>,
    busy: bool,
) -> bool {
    let tr = ui.translator();
    let mut state = *open && (command.is_some() || attachment.is_some());
    let mut confirmed = false;
    let attachment_message =
        attachment.map(|name| format!("Remove {name} from this item? This cannot be undone."));
    let (title, message, label) = match command.unwrap_or_default() {
        _ if attachment.is_some() => (
            "Delete attachment?",
            attachment_message.as_deref().unwrap_or_default(),
            "Delete attachment permanently",
        ),
        "purge" => (
            "Delete permanently?",
            "This removes the encrypted item from your server. This cannot be undone.",
            "Delete permanently",
        ),
        "deleteFolder" => (
            "Delete folder?",
            "Items will remain in your vault without this folder.",
            "Delete folder",
        ),
        _ => (
            "Move item to trash?",
            "You can restore it from Trash later.",
            "Move to trash",
        ),
    };
    if vault_style::dialog(ui, tr(title), state, vault_style::Dialog::Prompt).show(ui, |ui| {
        TextRole::Title2.emphasized().text(tr(title)).show(ui);
        TextRole::Body.text(if attachment.is_some() { message } else { tr(message) }).color(MUTED).show(ui);
        row().width_full().justify(Justify::End).wrap(true).gap(8.).show(ui, |ui| {
            if shadcn::button(tr("Cancel")).icon(icons::get("close")).ghost().show(ui).clicked() {
                state = false;
            }
            if shadcn::button(tr(label)).icon(icons::get("trash")).primary().background(Color::Danger)
                .disabled(busy).show(ui).clicked()
            {
                state = false;
                confirmed = true;
            }
        });
    }).dismissed()
    {
        state = false;
    }
    *open = state;
    confirmed
}
