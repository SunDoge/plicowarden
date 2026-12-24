use super::*;
use crate::model::Warden;
use crate::vault_schema::PaletteCommand;
use plicowarden_sdk::Request;
impl Warden {
    pub(super) fn apply_palette(&mut self, entry: palette::Selection, narrow: bool) {
        match entry {
            palette::Selection::Command(command) => match command {
                PaletteCommand::NewItem => {
                    self.session.editor = Some(crate::model::Editor::new());
                    self.settings.open = false;
                }
                PaletteCommand::Codes => self.open_totp(),
                PaletteCommand::Generator => self.open_generator(),
                PaletteCommand::Health if !self.busy && self.session.editor.is_none() => {
                    self.open_health()
                }
                PaletteCommand::Send
                    if !self.busy
                        && self.session.editor.is_none()
                        && !self.session.transfer_dialog =>
                {
                    self.open_sends()
                }
                PaletteCommand::Settings => self.settings.open = true,
                PaletteCommand::Statistics => {
                    self.settings.tab = "stats".into();
                    self.settings.open = true;
                }
                PaletteCommand::About => {
                    self.settings.tab = "about".into();
                    self.settings.open = true;
                }
                PaletteCommand::ToggleIds => self.session.show_item_id = !self.session.show_item_id,
                PaletteCommand::Sync => {
                    if self.session.authenticated {
                        self.request(Request::Sync);
                    }
                }
                PaletteCommand::Lock => self.lock(),
                PaletteCommand::Accounts => self.accounts_modal_open = true,
                PaletteCommand::Health | PaletteCommand::Send => {}
            },
            palette::Selection::Item(id) => {
                self.set_filter("All Items");
                self.select(&id);
                self.session.reveal_list_selection = true;
                if narrow {
                    self.session.compact_detail = true;
                }
            }
        }
    }

    pub(super) fn apply_notification(&mut self, action: notifications::Action) {
        match action {
            notifications::Action::Review(id) => {
                if self
                    .session
                    .ssh
                    .approvals
                    .iter()
                    .any(|approval| approval.id == id)
                {
                    self.session.ssh.modal_open = true;
                }
            }
            notifications::Action::Copy(detail) => self.copy_text(zeroize::Zeroizing::new(detail)),
            notifications::Action::SignIn => self.expire_session(),
        }
    }
}
