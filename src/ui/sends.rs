use super::*;
use crate::{icons, transfer::TransferIntent};
use plico::TextBuffer;
use plicowarden_sdk::service::sends::{Action, Draft, Outcome, SendId, Summary};

#[derive(Default)]
pub(crate) struct SendPage {
    pub(crate) loaded: bool,
    rows: Vec<Summary>,
    selected: Option<SendId>,
    confirm_delete: bool,
    editor: Option<Editor>,
    filter: String,
}

struct Editor {
    draft: Box<Draft>,
    password: TextBuffer,
    file: bool,
    expiry: String,
    deletion: String,
    count: String,
}

impl Editor {
    fn new(draft: Box<Draft>, file: bool) -> Self {
        let edit = draft.id.is_some();
        Self {
            password: TextBuffer::secret(),
            file,
            expiry: if edit { "keep" } else { "0" }.into(),
            deletion: if edit { "keep" } else { "168" }.into(),
            count: draft.limit.map(|n| n.to_string()).unwrap_or_default(),
            draft,
        }
    }
    fn prepare(&self) -> Result<Box<Draft>, String> {
        let mut draft = self.draft.clone();
        draft.limit = match self.count.trim() {
            "" => None,
            value => Some(
                value
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0 && *n <= i32::MAX as u32)
                    .ok_or("Enter a positive access limit or leave it blank.")?,
            ),
        };
        draft.expire_hours = self.expiry.parse().ok();
        draft.delete_hours = self.deletion.parse().ok();
        if let (Some(expire), Some(delete)) = (draft.expire_hours, draft.delete_hours)
            && expire > delete
        {
            return Err("Expiration must be at or before deletion.".into());
        }
        draft.password = self.password.with_value(|s| s.to_owned().into());
        Ok(draft)
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.password.clear();
    }
}

impl SendPage {
    pub(crate) fn editing(&self) -> bool {
        self.editor.is_some() || self.confirm_delete
    }
    pub(crate) fn cancel(&mut self) -> bool {
        let active = self.editor.is_some() || self.confirm_delete;
        self.close_editor();
        active
    }
    pub(crate) fn close_editor(&mut self) {
        self.editor = None;
        self.confirm_delete = false;
    }
}

impl Warden {
    pub(crate) fn open_sends(&mut self) {
        if self.router.show(Page::Send) {
            return;
        }
        self.open_tool(Page::Send);
        self.error.clear();
        self.notice.clear();
        if self.session.authenticated {
            self.request(Request::Send(Action::List));
        }
    }
    pub(crate) fn apply_send(&mut self, outcome: Outcome) {
        if !self.session.authenticated {
            return;
        }
        let page = &mut self.session.sends;
        page.close_editor();
        match outcome {
            Outcome::List(rows) => {
                page.loaded = true;
                page.rows = rows;
                if !page.rows.iter().any(|r| Some(r.id) == page.selected) {
                    page.selected = page.rows.first().map(|r| r.id);
                }
            }
            Outcome::Edit(draft) => {
                if self.router.show(Page::Send) {
                    let file = draft.file_name.is_some();
                    page.editor = Some(Editor::new(draft, file));
                }
            }
            Outcome::Saved(row) => {
                page.loaded = true;
                page.rows.retain(|r| r.id != row.id);
                page.selected = Some(row.id);
                page.filter.clear();
                page.rows.insert(0, row);
                self.notice = "Send saved. Copy the link to share it.".into();
            }
            Outcome::Deleted(id) => {
                page.rows.retain(|r| r.id != id);
                page.selected = page.rows.first().map(|r| r.id);
                self.notice = "Send deleted.".into();
            }
        }
    }

    #[component]
    pub(super) fn show_sends(&mut self, ui: &mut Ui) {
        if !self.session.authenticated {
            radix::card(ui).show(ui, |ui| {
                TextRole::Title1.emphasized().text(ui.msg("Send")).show(ui);
                text(ui.msg("Sign in to share encrypted text and files with a link."))
                    .color(MUTED)
                    .show(ui);
                if radix::form_button(ui.msg("Sign in"))
                    .primary()
                    .show(ui)
                    .clicked()
                {
                    self.open_login();
                }
            });
            return;
        }
        let busy = self.busy || self.session.transfer_dialog;
        if self.session.sends.editor.is_some() {
            self.show_send_editor(ui, busy);
            return;
        }
        radix::actions().show(ui, |ui| {
            TextRole::Title1.emphasized().text(ui.msg("Send")).show(ui);
            column().grow(1.).show(ui, |_| {});
            if tool(ui, "sync", "Refresh Sends", busy) {
                self.notice.clear();
                self.request(Request::Send(Action::List));
            }
            for (label, file) in [("New text", false), ("New file", true)] {
                ui.keyed(label, |ui| {
                    if radix::form_button(ui.msg(label))
                        .icon(icons::get("plus"))
                        .disabled(busy)
                        .show(ui)
                        .clicked()
                    {
                        let mut draft = Box::<Draft>::default();
                        draft.hidden = true;
                        self.session.sends.editor = Some(Editor::new(draft, file));
                        self.session.sends.confirm_delete = false;
                        self.notice.clear();
                        self.error.clear();
                    }
                });
            }
        });
        if self.session.sends.rows.is_empty() {
            radix::card(ui).show(ui, |ui| {
                text(if self.busy {
                    ui.msg("Loading Sends…")
                } else if self.error.is_empty() {
                    ui.msg("No Sends yet")
                } else {
                    ui.msg("Sends unavailable")
                })
                .weight(600)
                .show(ui);
                text(ui.msg("Share encrypted text or a file. You control when the link expires."))
                    .color(MUTED)
                    .show(ui);
            });
            return;
        }
        let mut action = None;
        let narrow = ui.viewport_width() < 960.;
        let page = &mut self.session.sends;
        let layout = if narrow { column() } else { row() };
        layout
            .width_full()
            .gap(12.)
            .align(Align::Start)
            .show(ui, |ui| {
                let list = if narrow {
                    column().width_full()
                } else {
                    column().width(272.).shrink(0.)
                };
                list.gap(8.).show(ui, |ui| {
                    if radix::form_field(text_input(ui.msg("Search Sends"), &mut page.filter))
                        .search(true)
                        .placeholder(ui.msg("Search Sends"))
                        .width_full()
                        .show(ui)
                        .changed()
                    {
                        page.confirm_delete = false;
                    }
                    let filter = page.filter.trim().to_lowercase();
                    let matches = |r: &&Summary| r.name.to_lowercase().contains(&filter);
                    if !page
                        .rows
                        .iter()
                        .filter(matches)
                        .any(|r| Some(r.id) == page.selected)
                    {
                        page.selected = page.rows.iter().find(matches).map(|r| r.id);
                        page.confirm_delete = false;
                    }
                    scroll()
                        .width_full()
                        .height(if narrow { 188. } else { 444. })
                        .gap(4.)
                        .show(ui, |ui| {
                            for item in page.rows.iter().filter(matches) {
                                ui.keyed(item.id, |ui| {
                                    if send_row(ui, item, Some(item.id) == page.selected, busy) {
                                        page.selected = Some(item.id);
                                        page.confirm_delete = false;
                                        self.notice.clear();
                                        self.error.clear();
                                    }
                                });
                            }
                        });
                });
                let detail = if narrow {
                    column().width_full()
                } else {
                    column().width(0.).grow(1.)
                };
                detail.show(ui, |ui| {
                    if let Some(item) = page.rows.iter().find(|r| Some(r.id) == page.selected) {
                        action = send_detail(ui, item, &mut page.confirm_delete, busy);
                    } else {
                        text(ui.msg("No matching Sends")).color(MUTED).show(ui);
                    }
                });
            });
        if let Some(action) = action {
            self.notice.clear();
            self.request(Request::Send(action));
        }
    }

    #[component]
    fn show_send_editor(&mut self, ui: &mut Ui, busy: bool) {
        let Some(form) = self.session.sends.editor.as_mut() else {
            return;
        };
        let editing = form.draft.id.is_some();
        let mut save = false;
        let mut cancel = false;
        radix::card(ui).gap(12.).disabled(busy).show(ui, |ui| {
            TextRole::Title2
                .emphasized()
                .text(if editing {
                    ui.msg("Edit Send")
                } else if form.file {
                    ui.msg("New file Send")
                } else {
                    ui.msg("New text Send")
                })
                .show(ui);
            radix::form_field(text_input(ui.msg("Send name"), &mut form.draft.name))
                .placeholder(ui.msg("Name"))
                .autofocus(true)
                .width_full()
                .show(ui);
            if let Some(name) = &form.draft.file_name {
                text(name).ellipsis(true).show(ui);
            } else if form.file {
                text(ui.msg("Choose a file when you create the Send. Maximum size 64 MiB."))
                    .color(MUTED)
                    .show(ui);
            } else {
                text_area(ui.msg("Send text"), &mut form.draft.text)
                    .placeholder(ui.msg("Text to share"))
                    .width_full()
                    .height(100.)
                    .show(ui);
                switch(ui.msg("Hide text by default"), &mut form.draft.hidden).show(ui);
            }
            let placeholder = ui.msg(if editing {
                "New password (leave blank to keep access settings)"
            } else {
                "Optional password"
            });
            buffer_input(ui, "Send password", &form.password, |i| {
                radix::form_field(i).width_full().placeholder(placeholder)
            });
            radix::form_field(text_input(ui.msg("Maximum views"), &mut form.count))
                .placeholder(ui.msg("Maximum views (blank for unlimited)"))
                .width_full()
                .show(ui);
            row().width_full().gap(12.).wrap(true).show(ui, |ui| {
                send_time(ui, "Delete after", &mut form.deletion, editing, false);
                send_time(ui, "Expire after", &mut form.expiry, editing, true);
            });
            switch(ui.msg("Hide my email address"), &mut form.draft.hide_email).show(ui);
            switch(ui.msg("Disable this Send"), &mut form.draft.disabled).show(ui);
            radix::actions().justify(Justify::End).show(ui, |ui| {
                cancel = radix::form_button(ui.msg("Cancel"))
                    .ghost()
                    .show(ui)
                    .clicked();
                let ready = !form.draft.name.trim().is_empty()
                    && (form.file || !form.draft.text.is_empty());
                save = radix::form_button(if editing {
                    ui.msg("Save changes")
                } else if form.file {
                    ui.msg("Choose file and create…")
                } else {
                    ui.msg("Create Send")
                })
                .primary()
                .disabled(!ready)
                .show(ui)
                .clicked();
            });
        });
        if cancel {
            self.session.sends.close_editor();
            self.error.clear();
        } else if save && !busy {
            match form.prepare() {
                Err(message) => self.error = message,
                Ok(draft) if form.file && !editing => {
                    self.choose_transfer_file(TransferIntent::SendFile(draft))
                }
                Ok(draft) => self.request(Request::Send(Action::Save(draft, None))),
            }
        }
    }
}

#[component]
fn send_time(ui: &mut Ui, label: &str, value: &mut String, editing: bool, expiry: bool) {
    column().gap(6.).show(ui, |ui| {
        TextRole::Label.text(ui.msg(label)).show(ui);
        let mut options = Vec::new();
        if editing {
            options.push(("keep".into(), "Keep current date".into()));
        }
        if expiry {
            options.push(("0".into(), "No expiration".into()));
        }
        for (hours, title) in [
            (1, "1 hour"),
            (24, "1 day"),
            (72, "3 days"),
            (168, "7 days"),
            (336, "14 days"),
            (720, "30 days"),
        ] {
            options.push((hours.to_string(), title.into()));
        }
        picker(ui, label, value, &options);
    });
}

#[component]
fn send_row(ui: &mut Ui, item: &Summary, selected: bool, busy: bool) -> bool {
    quiet_nav(&item.name, selected)
        .width_full()
        .radius(plico_ui::CONTROL_RADIUS)
        .padding_x(10.)
        .padding_y(8.)
        .gap(10.)
        .disabled(busy)
        .justify(Justify::Start)
        .show_children(ui, |ui| {
            let color = if selected { Color::Accent } else { INK };
            glyph(
                ui,
                if item.kind == "File" {
                    "folder"
                } else {
                    "note"
                },
                16.,
                color,
            );
            column().width(0.).grow(1.).gap(3.).show(ui, |ui| {
                TextRole::Label
                    .text(&item.name)
                    .ellipsis(true)
                    .color(color)
                    .show(ui);
                TextRole::Callout
                    .text(format!(
                        "{}  ·  {}",
                        ui.msg(item.kind),
                        ui.msg(item.status())
                    ))
                    .color(MUTED)
                    .show(ui);
            });
        })
        .response
        .clicked()
}

#[component]
fn send_detail(ui: &mut Ui, item: &Summary, confirm: &mut bool, busy: bool) -> Option<Action> {
    let mut action = None;
    radix::card(ui).show(ui, |ui| {
        TextRole::Title2
            .emphasized()
            .text(&item.name)
            .ellipsis(true)
            .show(ui);
        text(format!(
            "{}  ·  {}",
            ui.msg(item.kind),
            ui.msg(item.status())
        ))
        .color(MUTED)
        .show(ui);
        hairline_divider(ui);
        let views = match (item.limit, ui.chinese()) {
            (Some(n), true) => format!("{} / {n}", item.count),
            (Some(n), false) => format!("{} of {n}", item.count),
            (None, true) => format!("{}（不限）", item.count),
            (None, false) => format!("{} (unlimited)", item.count),
        };
        let expiry = item
            .expiration
            .map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string())
            .unwrap_or_else(|| ui.msg("No expiration").into());
        let deletion = item.deletion.format("%Y-%m-%d %H:%M UTC").to_string();
        for (label, value) in [
            ("Access", ui.msg(item.auth)),
            ("Views", views.as_str()),
            ("Expires", expiry.as_str()),
            ("Deletes", deletion.as_str()),
        ] {
            ui.keyed(label, |ui| {
                row().width_full().gap(12.).wrap(true).show(ui, |ui| {
                    column().width(76.).show(ui, |ui| {
                        TextRole::Body.text(ui.msg(label)).color(MUTED).show(ui);
                    });
                    TextRole::Body.text(value).color(INK).show(ui);
                });
            });
        }
        hairline_divider(ui);
        if *confirm {
            text(ui.msg("Delete this Send permanently? Anyone with the link will lose access."))
                .color(Color::Danger)
                .show(ui);
            radix::actions().show(ui, |ui| {
                if radix::form_button(ui.msg("Cancel"))
                    .ghost()
                    .disabled(busy)
                    .show(ui)
                    .clicked()
                {
                    *confirm = false;
                }
                if radix::form_button(ui.msg("Delete permanently"))
                    .text_color(Color::Danger)
                    .disabled(busy)
                    .show(ui)
                    .clicked()
                {
                    action = Some(Action::Delete(item.id));
                }
            });
        } else {
            radix::actions().show(ui, |ui| {
                if radix::form_button(ui.msg("Copy link"))
                    .primary()
                    .icon(icons::get("copy"))
                    .disabled(busy)
                    .show(ui)
                    .clicked()
                {
                    action = Some(Action::CopyLink(item.id));
                }
                if item.editable
                    && radix::form_button(ui.msg("Edit Send"))
                        .disabled(busy)
                        .show(ui)
                        .clicked()
                {
                    action = Some(Action::Edit(item.id));
                }
                if radix::form_button(ui.msg("Delete Send"))
                    .ghost()
                    .disabled(busy)
                    .show(ui)
                    .clicked()
                {
                    *confirm = true;
                }
            });
        }
    });
    action
}
