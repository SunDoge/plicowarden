use crate::{
    icons,
    model::{HostCommand, Warden},
    ui::*,
};
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

#[component]
fn approval_detail_row(ui: &mut Ui, label: &str, value: &str) {
    row()
        .width_full()
        .min_height(27.)
        .align(Align::Center)
        .gap(12.)
        .show(ui, |ui| {
            column().width(92.).shrink(0.).show(ui, |ui| {
                text(ui.msg(label)).font_size(11.).color(MUTED).show(ui);
            });
            column().width(0.).grow(1.).show(ui, |ui| {
                text(value)
                    .font_size(12.)
                    .weight(550)
                    .ellipsis(true)
                    .show(ui);
            });
        });
}

impl Warden {
    #[component]
    pub(crate) fn show_accounts_modal(&mut self, ui: &mut Ui) {
        let mut state = std::mem::take(&mut self.accounts_modal_open);
        if modal(ui.msg("Accounts"), state)
            .width(520.)
            .show(ui, |ui| {
                text(ui.msg("Accounts")).font_size(18.).weight(650).show(ui);
                text(ui.msg("Saved accounts stay encrypted on this device."))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
                if self.saved_accounts.is_empty() {
                    surface().padding(18.).gap(4.).show(ui, |ui| {
                        text(ui.msg("No saved accounts"))
                            .font_size(14.)
                            .weight(600)
                            .show(ui);
                        text(ui.msg("Add an account to unlock it without signing in again."))
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                    });
                }
                for account in self.saved_accounts.clone() {
                    let server = account
                        .config
                        .server_url
                        .as_deref()
                        .unwrap_or(&account.config.region);
                    let current = self.active_account_id.as_deref() == Some(account.id.as_str());
                    let initial = account_initial(&account.config.email).to_string();
                    let label = format!("Unlock account {} on {}", account.config.email, server);
                    ui.keyed(crate::model::business_key(&account.id), |ui| {
                        row()
                            .width_full()
                            .align(Align::Center)
                            .gap(8.)
                            .show(ui, |ui| {
                                if quiet_nav(label, current)
                                    .width(0.)
                                    .grow(1.)
                                    .height(64.)
                                    .disabled(self.busy)
                                    .show_children(ui, |ui| {
                                        row().width_full().align(Align::Center).gap(10.).show(
                                            ui,
                                            |ui| {
                                                avatar(&initial)
                                                    .size(32.)
                                                    .colors(Color::Control, INK)
                                                    .show(ui);
                                                column()
                                                    .width(0.)
                                                    .grow(1.)
                                                    .min_width(0.)
                                                    .gap(3.)
                                                    .show(ui, |ui| {
                                                        text(&account.config.email)
                                                            .font_size(14.)
                                                            .weight(600)
                                                            .color(INK)
                                                            .ellipsis(true)
                                                            .show(ui);
                                                        text(server)
                                                            .font_size(12.)
                                                            .color(MUTED)
                                                            .ellipsis(true)
                                                            .show(ui);
                                                    });
                                                if current {
                                                    row()
                                                        .padding_x(7.)
                                                        .padding_y(3.)
                                                        .radius(RADIUS)
                                                        .corner_smoothing(0.)
                                                        .border(1., Color::Border)
                                                        .show(ui, |ui| {
                                                            text(ui.msg("Current"))
                                                                .font_size(10.)
                                                                .weight(600)
                                                                .color(MUTED)
                                                                .show(ui);
                                                        });
                                                }
                                            },
                                        );
                                    })
                                    .response
                                    .clicked()
                                {
                                    self.choose_account(&account);
                                    state = false;
                                }
                                if button(ui.msg("Forget"))
                                    .icon(icons::get("trash"))
                                    .aria_label(format!(
                                        "Forget account {} on {}",
                                        account.config.email, server
                                    ))
                                    .ghost()
                                    .disabled(self.busy)
                                    .show(ui)
                                    .clicked()
                                {
                                    self.request(Request::ForgetAccount(account.id.clone()));
                                    state = false;
                                }
                            });
                    });
                }
                if button(ui.msg("Add account"))
                    .icon(icons::get("plus"))
                    .width_full()
                    .disabled(self.busy)
                    .show(ui)
                    .clicked()
                {
                    self.add_account();
                    state = false;
                }
            })
            .dismissed()
        {
            state = false;
        }
        self.accounts_modal_open = state;
    }

    #[component]
    pub(crate) fn show_move_dialog(&mut self, ui: &mut Ui) {
        let mut state = std::mem::take(&mut self.move_modal_open);
        let mut confirmed = false;
        if modal(ui.msg("Move to folder"), state)
            .width(440.)
            .show(ui, |ui| {
                text(ui.msg("Move to folder"))
                    .font_size(18.)
                    .weight(650)
                    .show(ui);
                text(format!(
                    "Choose a destination for {} item{}.",
                    self.move_ids.len(),
                    if self.move_ids.len() == 1 { "" } else { "s" }
                ))
                .font_size(13.)
                .color(MUTED)
                .show(ui);
                text(ui.msg("Destination folder"))
                    .font_size(14.)
                    .weight(600)
                    .show(ui);
                let mut folders = vec![(String::new(), "No folder".to_owned())];
                folders.extend(
                    self.folders
                        .iter()
                        .map(|folder| (folder.id.clone(), folder.name.clone())),
                );
                column().width_full().disabled(self.busy).show(ui, |ui| {
                    picker(ui, "Destination folder", &mut self.move_folder, &folders);
                });
                if copyable_error(ui, &self.error) {
                    self.commands
                        .push(HostCommand::CopyError(self.error.clone()));
                }
                row()
                    .width_full()
                    .gap(10.)
                    .justify(Justify::End)
                    .show(ui, |ui| {
                        if button(ui.msg("Cancel"))
                            .aria_label("Cancel move")
                            .ghost()
                            .radius(RADIUS)
                            .show(ui)
                            .clicked()
                        {
                            state = false;
                        }
                        if button(ui.msg("Move"))
                            .aria_label("Move selected items")
                            .icon(icons::get("folder"))
                            .primary()
                            .radius(RADIUS)
                            .disabled(self.busy || self.move_ids.is_empty())
                            .show(ui)
                            .clicked()
                        {
                            confirmed = true;
                        }
                    });
            })
            .dismissed()
        {
            state = false;
        }
        self.move_modal_open = state;
        if confirmed {
            self.move_items();
        }
    }

    #[component]
    pub(crate) fn show_folder_manager(&mut self, ui: &mut Ui) {
        let mut state = std::mem::take(&mut self.folders_modal_open);
        if modal(ui.msg("Folders"), state)
            .width(560.)
            .show(ui, |ui| {
                text(ui.msg("Folders")).font_size(24.).weight(700).show(ui);
                text(ui.msg("Organize your personal vault. Folder names are encrypted."))
                    .color(MUTED)
                    .show(ui);
                let list_height = (self.folders.len() as f32 * 42.).clamp(42., 360.);
                scroll()
                    .width_full()
                    .height(list_height)
                    .gap(10.)
                    .show(ui, |ui| {
                        for folder in self.folders.clone() {
                            ui.keyed(crate::model::business_key(&folder.id), |ui| {
                                row()
                                    .width_full()
                                    .gap(8.)
                                    .align(Align::Center)
                                    .show(ui, |ui| {
                                        let value = self
                                            .folder_names
                                            .entry(folder.id.clone())
                                            .or_insert_with(|| folder.name.clone());
                                        text_input(ui.msg("Folder name"), value)
                                            .width(0.)
                                            .grow(1.)
                                            .disabled(self.busy)
                                            .show(ui);
                                        let name = value.clone();
                                        if button(ui.msg("Rename"))
                                            .icon(icons::get("edit"))
                                            .ghost()
                                            .disabled(
                                                self.busy
                                                    || name.trim().is_empty()
                                                    || name.trim() == folder.name,
                                            )
                                            .show(ui)
                                            .clicked()
                                        {
                                            self.request(Request::Folder {
                                                id: Some(folder.id.clone()),
                                                name,
                                                delete: false,
                                            });
                                        }
                                        if button(ui.msg("Delete folder"))
                                            .icon(icons::get("trash"))
                                            .ghost()
                                            .disabled(self.busy)
                                            .show(ui)
                                            .clicked()
                                        {
                                            self.ask(&folder.id, "deleteFolder");
                                            state = false;
                                        }
                                    });
                            });
                        }
                    });
                row().width_full().gap(8.).show(ui, |ui| {
                    text_input(ui.msg("New folder name"), &mut self.folder_name)
                        .placeholder(ui.msg("New folder"))
                        .width(0.)
                        .grow(1.)
                        .disabled(self.busy)
                        .show(ui);
                    if button(ui.msg("Create folder"))
                        .icon(icons::get("plus"))
                        .primary()
                        .disabled(self.busy || self.folder_name.trim().is_empty())
                        .show(ui)
                        .clicked()
                    {
                        let name = std::mem::take(&mut self.folder_name);
                        self.request(Request::Folder {
                            id: None,
                            name,
                            delete: false,
                        });
                    }
                });
                if copyable_error(ui, &self.error) {
                    self.commands
                        .push(HostCommand::CopyError(self.error.clone()));
                }
                if button(ui.msg("Done"))
                    .icon(icons::get("check"))
                    .ghost()
                    .disabled(self.busy)
                    .show(ui)
                    .clicked()
                {
                    state = false;
                }
            })
            .dismissed()
        {
            state = false;
        }
        self.folders_modal_open = state;
    }

    #[component]
    pub(crate) fn show_confirm_modal(&mut self, ui: &mut Ui) {
        let (id, action) = self.confirm_action.clone().unwrap_or_default();
        let attachment = self.attachment_delete.clone();
        let mut state = std::mem::take(&mut self.confirm_modal_open);
        if self.confirm_action.is_none() && attachment.is_none() {
            state = false;
        }
        let attachment_message = attachment
            .as_ref()
            .map(|(_, _, name)| format!("Remove {name} from this item? This cannot be undone."));
        let (title, message, label) = match action.as_str() {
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
        if modal(title, state)
            .width(480.)
            .show(ui, |ui| {
                text(ui.msg(title)).font_size(18.).weight(650).show(ui);
                text(message).color(MUTED).show(ui);
                row()
                    .width_full()
                    .justify(Justify::End)
                    .gap(10.)
                    .show(ui, |ui| {
                        if button(ui.msg("Cancel"))
                            .icon(icons::get("close"))
                            .ghost()
                            .show(ui)
                            .clicked()
                        {
                            state = false;
                        }
                        if button(ui.msg(label))
                            .icon(icons::get("trash"))
                            .primary()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                        {
                            state = false;
                            if let Some((id, attachment, _)) = &attachment {
                                self.request(Request::DeleteAttachment {
                                    id: id.clone(),
                                    attachment: attachment.clone(),
                                });
                            } else if action == "deleteFolder" {
                                self.request(Request::Folder {
                                    id: Some(id.clone()),
                                    name: String::new(),
                                    delete: true,
                                });
                            } else {
                                self.action(&id, &action);
                            }
                        }
                    });
            })
            .dismissed()
        {
            state = false;
        }
        if !state {
            self.attachment_delete = None;
        }
        self.confirm_modal_open = state;
    }

    #[component]
    pub(crate) fn show_ssh_approval(&mut self, ui: &mut Ui) {
        let approval = self.ssh_approvals.front().cloned();
        let mut state = std::mem::take(&mut self.ssh_modal_open);
        if approval.is_none() {
            state = false;
        }
        let mut decision = None;
        if modal(ui.msg("SSH signing request"), state)
            .width(560.)
            .show(ui, |ui| {
                text(ui.msg("SSH signing request"))
                    .font_size(18.)
                    .weight(650)
                    .show(ui);
                let Some(approval) = approval.as_ref() else {
                    return;
                };
                column().gap(16.).width_full().show(ui, |ui| {
                    text(ui.msg("Allow one SSH signature?"))
                        .font_size(24.)
                        .weight(700)
                        .show(ui);
                    text(&approval.name).font_size(18.).weight(600).show(ui);
                    text(&approval.fingerprint).font_size(13.).show(ui);
                    if let Some(pid) = approval.process_id {
                        text(format!("Local socket peer PID: {pid}"))
                            .color(MUTED)
                            .show(ui);
                    }
                    text(ui.msg("The destination and purpose are not verified. Only allow a request you just initiated. This request expires after 30 seconds."))
                        .color(MUTED)
                        .show(ui);
                    row()
                        .gap(12.)
                        .justify(Justify::End)
                        .width_full()
                        .show(ui, |ui| {
                            if button(ui.msg("Deny SSH signature"))
                                .icon(icons::get("close"))
                                .show(ui)
                                .clicked()
                            {
                                decision = Some(false);
                            }
                            if button(ui.msg("Allow SSH signature once"))
                                .icon(icons::get("check"))
                                .primary()
                                .disabled(self.busy)
                                .show(ui)
                                .clicked()
                            {
                                decision = Some(true);
                            }
                        });
                });
            })
            .dismissed()
        {
            state = false;
        }
        if !state && decision.is_none() {
            decision = Some(false);
        }
        self.ssh_modal_open = state;
        if let (Some(allow), Some(approval)) = (decision, approval) {
            self.decide_ssh(approval.id, allow);
            ui.request_rebuild();
        }
    }

    #[component]
    pub(crate) fn show_auth_request(&mut self, ui: &mut Ui) {
        let request = self.auth_requests.front().cloned();
        let mut state = std::mem::take(&mut self.auth_request_modal_open);
        if request.is_none() {
            state = false;
        }
        let mut decision = None;
        if modal(ui.msg("Sign-in request"), state)
            .width(520.)
            .show(ui, |ui| {
                text(ui.msg("Sign-in request"))
                    .font_size(18.)
                    .weight(650)
                    .show(ui);
                let Some(request) = request.as_ref() else {
                    return;
                };
                column().gap(16.).width_full().show(ui, |ui| {
                    row()
                        .gap(12.)
                        .align(Align::Center)
                        .width_full()
                        .show(ui, |ui| {
                            column()
                                .width(38.)
                                .height(38.)
                                .shrink(0.)
                                .radius(RADIUS)
                                .background(Color::Control)
                                .align(Align::Center)
                                .justify(Justify::Center)
                                .show(ui, |ui| {
                                    glyph(ui, "shield", 19., Color::Accent);
                                });
                            column()
                                .width(0.)
                                .grow(1.)
                                .min_width(0.)
                                .gap(3.)
                                .show(ui, |ui| {
                                    text(ui.msg("Are you trying to sign in?"))
                                        .font_size(20.)
                                        .weight(700)
                                        .show(ui);
                                    text(format!(
                                        "A device wants to open {} without the master password.",
                                        self.account_email
                                    ))
                                    .font_size(12.)
                                    .color(MUTED)
                                    .show(ui);
                                });
                        });
                    column()
                        .width_full()
                        .gap(0.)
                        .padding(12.)
                        .radius(RADIUS)
                        .background(Color::Control)
                        .show(ui, |ui| {
                            approval_detail_row(ui, "Device", &request.device_type);
                            approval_detail_row(ui, "IP address", &request.ip_address);
                            if let Some(country) = &request.country {
                                approval_detail_row(ui, "Location", country);
                            }
                            if let Some(created) = &request.created {
                                approval_detail_row(ui, "Asked", created);
                            }
                            approval_detail_row(ui, "Server", &self.login_server_target());
                        });
                    column().width_full().gap(6.).show(ui, |ui| {
                        text(ui.msg("Fingerprint phrase"))
                            .font_size(11.)
                            .weight(650)
                            .color(MUTED)
                            .show(ui);
                        column().width_full().selectable(true).show(ui, |ui| {
                            text(&request.fingerprint)
                                .font_size(14.)
                                .weight(650)
                                .show(ui);
                        });
                        text(ui.msg(
                            "Approve only if this phrase matches the one on the other device.",
                        ))
                        .font_size(11.)
                        .color(MUTED)
                        .show(ui);
                    });
                    row()
                        .gap(10.)
                        .justify(Justify::End)
                        .width_full()
                        .show(ui, |ui| {
                            if button(ui.msg("Deny"))
                                .icon(icons::get("close"))
                                .disabled(self.busy)
                                .show(ui)
                                .clicked()
                            {
                                decision = Some(false);
                            }
                            if button(if self.busy {
                                ui.msg("Answering…")
                            } else {
                                ui.msg("Approve")
                            })
                            .icon(icons::get("check"))
                            .primary()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                            {
                                decision = Some(true);
                            }
                        });
                });
            })
            .dismissed()
        {
            state = false;
        }
        if !state && decision.is_none() && !self.busy {
            decision = Some(false);
        }
        self.auth_request_modal_open = state;
        if let (Some(approve), Some(request)) = (decision, request) {
            self.auth_request_modal_open = true;
            self.request(Request::AnswerAuthRequest {
                id: request.id,
                approve,
            });
            ui.request_rebuild();
        }
    }
}
