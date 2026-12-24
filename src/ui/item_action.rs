use super::*;
use crate::model::Warden;
use plicowarden_sdk::Request;

/// Commands shared by an item's context menu and its detail toolbar.
pub(super) enum ItemAction {
    Open,
    CopyId,
    CopyField(&'static str),
    Edit,
    Favorite(bool),
    Archive(bool),
    Move,
    Duplicate,
    Restore,
    Trash,
    Purge,
}

impl ItemAction {
    pub(super) fn from_menu(command: &str) -> Option<Self> {
        Some(match command {
            "open" => Self::Open,
            "copy-id" => Self::CopyId,
            "copy-username" => Self::CopyField("username"),
            "copy-password" => Self::CopyField("password"),
            "copy-totp" => Self::CopyField("totp"),
            "edit" => Self::Edit,
            "favorite" => Self::Favorite(true),
            "unfavorite" => Self::Favorite(false),
            "archive" => Self::Archive(true),
            "unarchive" => Self::Archive(false),
            "move" => Self::Move,
            "clone" => Self::Duplicate,
            "restore" => Self::Restore,
            "trash" => Self::Trash,
            "purge" => Self::Purge,
            _ => return None,
        })
    }
}

impl Warden {
    pub(super) fn apply_item_action(&mut self, ui: &mut Ui, id: String, action: ItemAction) {
        match action {
            ItemAction::Open => {
                self.select(&id);
                if ui.viewport_width() < 640. {
                    self.session.compact_detail = true;
                }
                // The previous and current rows may already have been declared.
                ui.request_rebuild();
            }
            ItemAction::CopyId => self.copy_item_id(&id),
            ItemAction::CopyField(field) => self.request(Request::CopyField {
                id,
                field: field.into(),
            }),
            ItemAction::Edit => self.request(Request::Edit(id)),
            ItemAction::Favorite(on) => {
                self.action(&id, if on { "favorite" } else { "unfavorite" })
            }
            ItemAction::Archive(on) => self.action(&id, if on { "archive" } else { "unarchive" }),
            ItemAction::Move => self.open_move_dialog(vec![id]),
            ItemAction::Duplicate => self.action(&id, "clone"),
            ItemAction::Restore => self.action(&id, "restore"),
            ItemAction::Trash => self.ask(&id, "trash"),
            ItemAction::Purge => self.ask(&id, "purge"),
        }
    }
}
