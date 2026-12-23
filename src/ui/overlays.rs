use super::*;
use crate::model::{AppNotification, NotificationKind, Warden};
use crate::vault_schema::PaletteCommand;
use plico::BoxShadow;
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

enum PaletteEntry {
    Command(PaletteCommand),
    Item(usize),
}

#[track_caller]
fn palette_row(label: &str, selected: bool, height: u32) -> plico_tree::widgets::Button<'_> {
    quiet_nav(label, selected)
        .height(height as f32)
        .shrink(0.)
        .padding_x(8.)
        .padding_y(0.)
        .gap(8.)
        .radius(RADIUS)
        .border(0., EDGE)
        .justify(Justify::Start)
}

#[component]
fn notification_row(
    ui: &mut Ui,
    notification: &AppNotification,
    review: &mut Option<u64>,
    sign_in: &mut bool,
    copy: &mut Option<String>,
) {
    let (icon, color) = match notification.kind {
        NotificationKind::Error => ("alert", Color::Danger),
        NotificationKind::SessionExpired => ("lock", Color::Warning),
        NotificationKind::LoginRequest => ("shield", Color::Accent),
    };
    row()
        .width_full()
        .padding(10.)
        .gap(10.)
        .align(Align::Start)
        .radius(RADIUS)
        .background(Color::Panel)
        .show(ui, |ui| {
            column()
                .size(22., 22.)
                .shrink(0.)
                .radius(RADIUS)
                .background(Color::Control)
                .center()
                .show(ui, |ui| {
                    glyph(ui, icon, 13., color);
                });
            column()
                .width(0.)
                .grow(1.)
                .min_width(0.)
                .gap(3.)
                .show(ui, |ui| {
                    row().width_full().gap(6.).show(ui, |ui| {
                        column().width(0.).grow(1.).show(ui, |ui| {
                            TextRole::Callout
                                .text(&notification.title)
                                .weight(650)
                                .ellipsis(true)
                                .show(ui);
                        });
                        TextRole::Caption
                            .text(relative_time(ui, unix_seconds(), notification.at))
                            .color(MUTED)
                            .show(ui);
                    });
                    TextRole::Subheadline
                        .text(&notification.detail)
                        .color(MUTED)
                        .ellipsis(true)
                        .show(ui);
                    row().gap(6.).padding_top(3.).show(ui, |ui| {
                        if notification.kind == NotificationKind::LoginRequest
                            && let Some(id) = notification.approval_id
                            && button(ui.msg("Review"))
                                .ghost()
                                .height(24.)
                                .show(ui)
                                .clicked()
                        {
                            *review = Some(id);
                        }
                        if notification.kind == NotificationKind::SessionExpired
                            && button(ui.msg("Sign in"))
                                .ghost()
                                .height(24.)
                                .show(ui)
                                .clicked()
                        {
                            *sign_in = true;
                        }
                        if notification.kind == NotificationKind::Error
                            && button(ui.msg("Copy"))
                                .icon(crate::icons::get("copy"))
                                .ghost()
                                .height(24.)
                                .show(ui)
                                .clicked()
                        {
                            *copy = Some(notification.detail.clone());
                        }
                    });
                });
        });
}

impl Warden {
    /// Triwarden's command palette: a floating search sheet for vault items
    /// and the few global actions that do not need a trip to Settings. Arrow
    /// keys move the highlight, Enter runs the highlighted entry.
    #[component]
    pub(super) fn show_palette(
        &mut self,
        ui: &mut Ui,
        state: &mut bool,
        commands: &[PaletteCommand],
    ) {
        let dialog = radix::dialog(ui, ui.msg("Search"), *state, radix::Dialog::Panel)
            .motion(plico::Motion::None);
        if !*state {
            dialog.show(ui, |_| {});
            return;
        }
        let style = radix::dialog_style(ui);
        let query = self.palette_query.trim().to_lowercase();
        let mut entries: Vec<_> = commands
            .iter()
            .copied()
            .filter(|command| {
                let (_, label) = command.presentation(self.show_item_id);
                query.is_empty()
                    || label.to_lowercase().contains(&query)
                    || ui.msg(label).contains(&query)
            })
            .map(PaletteEntry::Command)
            .collect();
        let command_count = entries.len();
        entries.extend(
            self.items
                .iter()
                .enumerate()
                .filter(|(_, item)| !item.deleted && !item.archived)
                .filter(|(_, item)| {
                    query.is_empty()
                        || item.name.to_lowercase().contains(&query)
                        || item.user.to_lowercase().contains(&query)
                        || item.site.to_lowercase().contains(&query)
                })
                .take(style.result_limit as usize)
                .map(|(index, _)| PaletteEntry::Item(index)),
        );
        let len = entries.len();
        self.palette_index = self.palette_index.min(len.saturating_sub(1));
        let mut activate = false;
        let mut cancel = false;
        let response = dialog.show(ui, |ui| {
            let mut scroll_to = None;
            column().width_full().gap(10.).show(ui, |ui| {
                let response = radix::form_field(text_input(
                    ui.msg("Search vault or commands"),
                    &mut self.palette_query,
                ))
                .navigation(true)
                .autofocus(true)
                .width_full()
                .placeholder(ui.msg("Search items or commands"))
                .show(ui);
                if response.changed() {
                    self.palette_index = 0;
                    scroll_to = Some(0.);
                }
                if let Some(navigation) = response.navigation() {
                    let step = match navigation {
                        InputNavigation::Previous => -1,
                        InputNavigation::Next => 1,
                        InputNavigation::PageUp => -5,
                        InputNavigation::PageDown => 5,
                        InputNavigation::Cancel | InputNavigation::EmptyBackspace => 0,
                    };
                    if matches!(navigation, InputNavigation::Cancel) {
                        cancel = true;
                    } else if step != 0 {
                        self.palette_index = (self.palette_index as i32 + step)
                            .clamp(0, len.saturating_sub(1) as i32)
                            as usize;
                        // Match the actual row and section pitches, including filtered lists.
                        let section = (style.section_row + style.row_gap) as f32;
                        let command = (style.command_row + style.row_gap) as f32;
                        let item = (style.item_row + style.row_gap) as f32;
                        let index = self.palette_index;
                        let mut top = section + command * index.min(command_count) as f32;
                        if index >= command_count {
                            if command_count > 0 {
                                top += section;
                            }
                            top += item * (index - command_count) as f32;
                        }
                        scroll_to = Some((top - section).max(0.));
                    }
                }
                if response.submitted() {
                    activate = true;
                }
                scroll()
                    .width_full()
                    .max_height(
                        (style.list_height as f32).min((ui.viewport_size()[1] - 132.).max(80.)),
                    )
                    .gap(style.row_gap as f32)
                    .show(ui, |ui| {
                        if let Some(offset) = scroll_to {
                            ui.scroll_content_to(offset);
                        }
                        let highlighted = self.palette_index;

                        if command_count > 0 {
                            column()
                                .padding_x(8.)
                                .height(style.section_row as f32)
                                .shrink(0.)
                                .justify(Justify::Center)
                                .width_full()
                                .show(ui, |ui| {
                                    TextRole::Caption
                                        .text(ui.msg("COMMANDS"))
                                        .weight(650)
                                        .color(MUTED)
                                        .show(ui);
                                });
                        }
                        for (index, entry) in entries.iter().enumerate() {
                            let PaletteEntry::Command(command) = entry else {
                                continue;
                            };
                            let selected = index == highlighted;
                            let (icon, label) = command.presentation(self.show_item_id);

                            ui.keyed(("command", *command), |ui| {
                                if palette_row(ui.msg(label), selected, style.command_row)
                                    .show_children(ui, |ui| {
                                        glyph(
                                            ui,
                                            icon,
                                            15.,
                                            if selected { Color::Accent } else { MUTED },
                                        );
                                        column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                            TextRole::Body
                                                .text(ui.msg(label))
                                                .color(if selected { Color::Accent } else { INK })
                                                .weight(if selected { 600 } else { 400 })
                                                .show(ui);
                                        });
                                    })
                                    .response
                                    .clicked()
                                {
                                    self.palette_index = index;
                                    activate = true;
                                }
                            });
                        }
                        if entries.len() > command_count {
                            column()
                                .padding_x(8.)
                                .height(style.section_row as f32)
                                .shrink(0.)
                                .justify(Justify::Center)
                                .width_full()
                                .show(ui, |ui| {
                                    TextRole::Caption
                                        .text(ui.msg("ITEMS"))
                                        .weight(650)
                                        .color(MUTED)
                                        .show(ui);
                                });
                        }
                        for (index, entry) in entries.iter().enumerate() {
                            let PaletteEntry::Item(item_index) = entry else {
                                continue;
                            };
                            let selected = index == highlighted;
                            let item = &self.items[*item_index];

                            let label = format!("Open {}", item.name);
                            ui.keyed(("palette-item", &item.id), |ui| {
                                if palette_row(&label, selected, style.item_row)
                                    .show_children(ui, |ui| {
                                        brand(ui, item, 30.);
                                        column().width(0.).grow(1.).min_width(0.).gap(1.).show(
                                            ui,
                                            |ui| {
                                                TextRole::Label
                                                    .text(&item.name)
                                                    .ellipsis(true)
                                                    .show(ui);
                                                TextRole::Subheadline
                                                    .text(&item.user)
                                                    .color(MUTED)
                                                    .ellipsis(true)
                                                    .show(ui);
                                            },
                                        );
                                    })
                                    .response
                                    .clicked()
                                {
                                    self.palette_index = index;
                                    activate = true;
                                }
                            });
                        }
                        if entries.is_empty() {
                            column().padding(12.).width_full().show(ui, |ui| {
                                TextRole::Body
                                    .text(ui.msg("No matches"))
                                    .color(MUTED)
                                    .show(ui);
                            });
                        }
                    });
            });
        });
        if response.dismissed() || cancel {
            *state = false;
        }
        if activate && let Some(entry) = entries.get(self.palette_index) {
            match entry {
                PaletteEntry::Command(command) => match command {
                    PaletteCommand::NewItem => {
                        self.editor = Some(crate::model::Editor::new());
                        self.settings_open = false;
                    }
                    PaletteCommand::Codes => self.open_totp(),
                    PaletteCommand::Generator => self.open_generator(),
                    PaletteCommand::Health if !self.busy && self.editor.is_none() => {
                        self.open_health()
                    }
                    PaletteCommand::Send
                        if !self.busy && self.editor.is_none() && !self.transfer_dialog =>
                    {
                        self.open_sends()
                    }
                    PaletteCommand::Settings => self.settings_open = true,
                    PaletteCommand::Statistics => {
                        self.settings_tab = "stats".into();
                        self.settings_open = true;
                    }
                    PaletteCommand::About => {
                        self.settings_tab = "about".into();
                        self.settings_open = true;
                    }
                    PaletteCommand::ToggleIds => self.show_item_id = !self.show_item_id,
                    PaletteCommand::Sync => {
                        if self.authenticated {
                            self.request(Request::Sync);
                        }
                    }
                    PaletteCommand::Lock => self.lock(),
                    PaletteCommand::Accounts => self.accounts_modal_open = true,
                    PaletteCommand::Health | PaletteCommand::Send => {}
                },
                PaletteEntry::Item(index) => {
                    let id = self.items[*index].id.clone();
                    self.set_filter("All Items");
                    self.select(&id);
                    self.reveal_list_selection = true;
                    if ui.viewport_width() < 640. {
                        self.compact_detail = true;
                    }
                }
            }
            *state = false;
            ui.request_rebuild();
        }
    }
    #[component]
    pub(super) fn show_notifications_panel(&mut self, ui: &mut Ui, header_height: f32) {
        if !self.notification_open {
            return;
        }
        let [viewport_width, viewport_height] = ui.viewport_size();
        let panel_width = 364.;
        let panel_height = (viewport_height - header_height - 28.).clamp(220., 460.);
        let mut review = None;
        let mut sign_in = false;
        let mut close = false;
        let mut copy = None;
        let scrim = ui.theme().with_alpha(Color::Literal(0x000000), 0.12);
        if button(ui.msg("Dismiss notifications"))
            .absolute(0., 0.)
            .size(viewport_width, viewport_height)
            .radius(0.)
            .border(0., EDGE)
            .background(scrim)
            .hover_background(scrim)
            .pressed_background(scrim)
            .keep_pointer_focus()
            .show_children(ui, |_ui| {})
            .response
            .clicked()
        {
            self.notification_open = false;
        }
        column()
            .absolute(
                (viewport_width - panel_width - 8.).max(8.),
                header_height + 4.,
            )
            .size(panel_width, panel_height)
            .background(Color::Panel)
            .border(1., EDGE)
            .radius(RADIUS)
            .elevation(Elevation {
                contact: Some(BoxShadow {
                    offset_x: 0.,
                    offset_y: 10.,
                    blur: 28.,
                    spread: 0.,
                    color: Color::Literal(0x0f172a),
                    opacity: 0.12,
                }),
                ambient: None,
            })
            .show(ui, |ui| {
                row()
                    .width_full()
                    .height(44.)
                    .shrink(0.)
                    .padding_x(14.)
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        TextRole::Title3
                            .emphasized()
                            .text(ui.msg("Notifications"))
                            .show(ui);
                        spacer().show(ui);
                        if !self.notifications.is_empty()
                            && button(ui.msg("Clear read"))
                                .ghost()
                                .height(26.)
                                .show(ui)
                                .clicked()
                        {
                            self.clear_read_notifications();
                        }
                        if tool(ui, "close", "Close notifications", false) {
                            close = true;
                        }
                    });
                divider().show(ui);
                if self.notifications.is_empty() {
                    column()
                        .width_full()
                        .height(0.)
                        .grow(1.)
                        .center()
                        .gap(6.)
                        .padding(24.)
                        .show(ui, |ui| {
                            glyph(ui, "bell", 22., MUTED);
                            TextRole::Label.text(ui.msg("No notifications")).show(ui);
                            TextRole::Callout
                                .text(ui.msg("Errors and device signing requests appear here."))
                                .color(MUTED)
                                .show(ui);
                        });
                } else {
                    scroll()
                        .width_full()
                        .height(0.)
                        .grow(1.)
                        .padding(8.)
                        .gap(2.)
                        .show(ui, |ui| {
                            let notifications = self.notifications.clone();
                            for (index, notification) in notifications.iter().enumerate() {
                                ui.keyed(notification.id, |ui| {
                                    notification_row(
                                        ui,
                                        notification,
                                        &mut review,
                                        &mut sign_in,
                                        &mut copy,
                                    );
                                });
                                if index + 1 < notifications.len() {
                                    ui.keyed(index as u64 + 1_000_000, |ui| divider().show(ui));
                                }
                            }
                        });
                }
            });
        if close {
            self.notification_open = false;
        }
        if let Some(id) = review {
            self.notification_open = false;
            if self.ssh_approvals.iter().any(|approval| approval.id == id) {
                self.ssh_modal_open = true;
            }
            ui.request_rebuild();
        }
        if let Some(detail) = copy {
            self.copy_text(zeroize::Zeroizing::new(detail));
        }
        if sign_in {
            self.notification_open = false;
            self.expire_session();
            ui.request_rebuild();
        }
    }
}
