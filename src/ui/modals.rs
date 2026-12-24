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
                TextRole::Subheadline
                    .text(ui.msg(label))
                    .color(MUTED)
                    .show(ui);
            });
            column().width(0.).grow(1.).show(ui, |ui| {
                TextRole::Callout
                    .text(value)
                    .weight(550)
                    .ellipsis(true)
                    .show(ui);
            });
        });
}

impl Warden {
    #[component]
    pub(crate) fn show_move_dialog(&mut self, ui: &mut Ui) {
        let mut state = std::mem::take(&mut self.session.move_modal_open);
        let mut confirmed = false;
        if radix::dialog(ui, ui.msg("Move to folder"), state, radix::Dialog::Prompt)
            .show(ui, |ui| {
                TextRole::Title1
                    .emphasized()
                    .text(ui.msg("Move to folder"))
                    .show(ui);
                let count = self.session.move_ids.len();
                let description = if ui.chinese() {
                    format!("为 {count} 个条目选择目标文件夹。")
                } else {
                    format!(
                        "Choose a destination for {count} item{}.",
                        if count == 1 { "" } else { "s" }
                    )
                };
                TextRole::Body.text(description).color(MUTED).show(ui);
                TextRole::Label.text(ui.msg("Destination folder")).show(ui);
                let mut folders = vec![(String::new(), ui.msg("No folder").to_owned())];
                folders.extend(
                    self.session
                        .folders
                        .iter()
                        .map(|folder| (folder.id.clone(), folder.name.clone())),
                );
                column().width_full().disabled(self.busy).show(ui, |ui| {
                    picker(
                        ui,
                        "Destination folder",
                        &mut self.session.move_folder,
                        &folders,
                    );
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
                        if radix::form_button(ui.msg("Cancel"))
                            .aria_label("Cancel move")
                            .ghost()
                            .radius(RADIUS)
                            .show(ui)
                            .clicked()
                        {
                            state = false;
                        }
                        if radix::form_button(ui.msg("Move"))
                            .aria_label("Move selected items")
                            .icon(icons::get("folder"))
                            .primary()
                            .radius(RADIUS)
                            .disabled(self.busy || self.session.move_ids.is_empty())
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
        self.session.move_modal_open = state;
        if confirmed {
            self.move_items();
        }
    }

    #[component]
    pub(crate) fn show_folder_manager(&mut self, ui: &mut Ui) {
        let mut state = std::mem::take(&mut self.session.folders_modal_open);
        let style = radix::dialog_style(ui);
        if radix::dialog(ui, ui.msg("Folders"), state, radix::Dialog::Panel)
            .show(ui, |ui| {
                column().width_full().gap(2.).show(ui, |ui| {
                    row()
                        .width_full()
                        .justify(Justify::SpaceBetween)
                        .align(Align::Center)
                        .show(ui, |ui| {
                            TextRole::Title1
                                .emphasized()
                                .text(ui.msg("Folders"))
                                .show(ui);
                            if radix::regular_icon(plico_ui::icon_button(
                                ui.msg("Done"),
                                ControlSize::Large,
                            ))
                            .focus_ring_offset(-2.)
                            .disabled(self.busy)
                            .show_children(ui, |ui| glyph(ui, "close", 16., MUTED))
                            .response
                            .clicked()
                            {
                                state = false;
                            }
                        });
                    TextRole::Body
                        .text(ui.msg("Organize your personal vault. Folder names are encrypted."))
                        .color(MUTED)
                        .show(ui);
                });
                let row_height = style.folder_row as f32;
                if !self.session.folders.is_empty() {
                    // Keep the title and create action visible even with a long list.
                    let available =
                        ui.viewport_size()[1] - 2. * (style.inset + style.gap) as f32 - 156.;
                    let visible_rows = (available.min(style.list_height as f32) / row_height)
                        .floor()
                        .max(1.)
                        .min(self.session.folders.len() as f32);
                    let height = visible_rows * row_height;
                    scroll().width_full().height(height).gap(0.).show(ui, |ui| {
                        for index in 0..self.session.folders.len() {
                            let folder = &self.session.folders[index];
                            let id = folder.id.clone();
                            let value = self
                                .session
                                .folder_names
                                .entry(id.clone())
                                .or_insert_with(|| folder.name.clone());
                            let mut rename = false;
                            let mut delete = false;
                            ui.keyed(crate::model::business_key(&id), |ui| {
                                row()
                                    .width_full()
                                    .height(row_height)
                                    .shrink(0.)
                                    .align(Align::Center)
                                    .padding_x(4.)
                                    .gap(8.)
                                    .show(ui, |ui| {
                                        glyph(ui, "folder", 16., MUTED);
                                        radix::form_field(text_input(ui.msg("Folder name"), value))
                                            .width(0.)
                                            .grow(1.)
                                            .min_width(0.)
                                            .disabled(self.busy)
                                            .show(ui);
                                        let disabled = self.busy
                                            || value.trim().is_empty()
                                            || value.trim() == folder.name;
                                        rename = if style.label_rename {
                                            radix::form_button(ui.msg("Rename"))
                                                .ghost()
                                                .disabled(disabled)
                                                .show(ui)
                                                .clicked()
                                        } else {
                                            tool(ui, "edit", "Rename", disabled)
                                        };
                                        delete = tool(ui, "trash", "Delete folder", self.busy);
                                    });
                            });
                            if rename {
                                let name = value.clone();
                                self.request(Request::Folder {
                                    id: Some(id),
                                    name,
                                    delete: false,
                                });
                            } else if delete {
                                self.ask(&id, "deleteFolder");
                                state = false;
                            }
                        }
                    });
                    hairline_divider(ui);
                }
                row()
                    .width_full()
                    .gap(8.)
                    .align(Align::Center)
                    .show(ui, |ui| {
                        radix::form_field(text_input(
                            ui.msg("New folder name"),
                            &mut self.session.folder_name,
                        ))
                        .placeholder(ui.msg("New folder"))
                        .width(0.)
                        .grow(1.)
                        .min_width(0.)
                        .disabled(self.busy)
                        .show(ui);
                        if radix::form_button(ui.msg("Create folder"))
                            .icon(icons::get("plus"))
                            .primary()
                            .disabled(self.busy || self.session.folder_name.trim().is_empty())
                            .show(ui)
                            .clicked()
                        {
                            let name = std::mem::take(&mut self.session.folder_name);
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
            })
            .dismissed()
        {
            state = false;
        }
        self.session.folders_modal_open = state;
    }

    #[component]
    pub(crate) fn show_confirm_modal(&mut self, ui: &mut Ui) {
        let (id, action) = self.session.confirm_action.clone().unwrap_or_default();
        let attachment = self.session.attachment_delete.clone();
        let mut state = std::mem::take(&mut self.session.confirm_modal_open);
        if self.session.confirm_action.is_none() && attachment.is_none() {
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
        if radix::dialog(ui, ui.msg(title), state, radix::Dialog::Prompt)
            .show(ui, |ui| {
                TextRole::Title2.emphasized().text(ui.msg(title)).show(ui);
                TextRole::Body
                    .text(if attachment.is_some() {
                        message
                    } else {
                        ui.msg(message)
                    })
                    .color(MUTED)
                    .show(ui);
                row()
                    .width_full()
                    .justify(Justify::End)
                    .wrap(true)
                    .gap(8.)
                    .show(ui, |ui| {
                        if radix::form_button(ui.msg("Cancel"))
                            .icon(icons::get("close"))
                            .ghost()
                            .show(ui)
                            .clicked()
                        {
                            state = false;
                        }
                        if radix::form_button(ui.msg(label))
                            .icon(icons::get("trash"))
                            .primary()
                            .background(Color::Danger)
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
            self.session.attachment_delete = None;
        }
        self.session.confirm_modal_open = state;
    }

    #[component]
    pub(crate) fn show_ssh_approval(&mut self, ui: &mut Ui) {
        let approval = self.session.ssh.approvals.front().cloned();
        let mut state = std::mem::take(&mut self.session.ssh.modal_open);
        if approval.is_none() {
            state = false;
        }
        let mut decision = None;
        if radix::dialog(ui, ui.msg("SSH signing request"), state, radix::Dialog::Panel)
            .show(ui, |ui| {
                TextRole::Title2.emphasized().text(ui.msg("SSH signing request"))
                    .show(ui);
                let Some(approval) = approval.as_ref() else {
                    return;
                };
                column().gap(radix::dialog_style(ui).gap as f32).width_full().show(ui, |ui| {
                    TextRole::Title1.emphasized().text(ui.msg("Allow one SSH signature?"))
                        .show(ui);
                    column().width_full().padding(12.).radius(RADIUS).background(Color::Control).gap(6.).show(ui, |ui| {
                        TextRole::Headline.text(&approval.name).show(ui);
                        TextRole::Body.text(&approval.fingerprint).font_family("monospace").show(ui);
                        if let Some(pid) = approval.process_id {
                            TextRole::Callout.text(format!("{} {pid}", ui.msg("Local client PID")))
                                .color(MUTED).show(ui);
                        }
                    });
                    text(ui.msg("The destination and purpose are not verified. Only allow a request you just initiated. This request expires after 30 seconds."))
                        .color(MUTED)
                        .show(ui);
                    row()
                        .gap(8.).wrap(true)
                        .justify(Justify::End)
                        .width_full()
                        .show(ui, |ui| {
                            if radix::form_button(ui.msg("Deny SSH signature"))
                                .icon(icons::get("close"))
                                .show(ui)
                                .clicked()
                            {
                                decision = Some(false);
                            }
                            if radix::form_button(ui.msg("Allow SSH signature once"))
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
        self.session.ssh.modal_open = state;
        if let (Some(allow), Some(approval)) = (decision, approval) {
            self.decide_ssh(approval.id, allow);
            ui.request_rebuild();
        }
    }

    #[component]
    pub(crate) fn show_auth_request(&mut self, ui: &mut Ui) {
        let request = self.session.auth_requests.front().cloned();
        let mut state = std::mem::take(&mut self.session.auth_request_modal_open);
        if request.is_none() {
            state = false;
        }
        let mut decision = None;
        if radix::dialog(ui, ui.msg("Sign-in request"), state, radix::Dialog::Panel)
            .show(ui, |ui| {
                TextRole::Title2
                    .emphasized()
                    .text(ui.msg("Sign-in request"))
                    .show(ui);
                let Some(request) = request.as_ref() else {
                    return;
                };
                column()
                    .gap(radix::dialog_style(ui).gap as f32)
                    .width_full()
                    .show(ui, |ui| {
                        row()
                            .gap(12.)
                            .align(Align::Center)
                            .width_full()
                            .show(ui, |ui| {
                                column()
                                    .size(38., 38.)
                                    .shrink(0.)
                                    .radius(RADIUS)
                                    .background(Color::Control)
                                    .center()
                                    .show(ui, |ui| {
                                        glyph(ui, "shield", 19., Color::Accent);
                                    });
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(3.)
                                    .show(ui, |ui| {
                                        TextRole::Title1
                                            .emphasized()
                                            .text(ui.msg("Are you trying to sign in?"))
                                            .show(ui);
                                        TextRole::Callout.text(format!(
                                        "A device wants to open {} without the master password.",
                                        self.session.account_email
                                    ))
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
                                approval_detail_row(
                                    ui,
                                    "Server",
                                    &self.login.login_server_target(),
                                );
                            });
                        column().width_full().gap(6.).show(ui, |ui| {
                            TextRole::Subheadline
                                .text(ui.msg("Fingerprint phrase"))
                                .weight(650)
                                .color(MUTED)
                                .show(ui);
                            column().width_full().selectable(true).show(ui, |ui| {
                                TextRole::Body
                                    .text(&request.fingerprint)
                                    .weight(650)
                                    .show(ui);
                            });
                            TextRole::Subheadline
                            .text(ui.msg(
                                "Approve only if this phrase matches the one on the other device.",
                            ))
                            .color(MUTED)
                            .show(ui);
                        });
                        row()
                            .gap(10.)
                            .justify(Justify::End)
                            .width_full()
                            .show(ui, |ui| {
                                if radix::form_button(ui.msg("Deny"))
                                    .icon(icons::get("close"))
                                    .disabled(self.busy)
                                    .show(ui)
                                    .clicked()
                                {
                                    decision = Some(false);
                                }
                                if radix::form_button(if self.busy {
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
        self.session.auth_request_modal_open = state;
        if let (Some(approve), Some(request)) = (decision, request) {
            self.session.auth_request_modal_open = true;
            self.request(Request::AnswerAuthRequest {
                id: request.id,
                approve,
            });
            ui.request_rebuild();
        }
    }
}
