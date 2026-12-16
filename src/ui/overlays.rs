use super::*;
use crate::model::{AppNotification, Item, NotificationKind, Warden};
use plico::BoxShadow;
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

enum PaletteEntry {
    Command {
        icon: &'static str,
        label: &'static str,
    },
    Item(Box<Item>),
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
                .width(22.)
                .height(22.)
                .shrink(0.)
                .radius(RADIUS)
                .background(Color::Control)
                .align(Align::Center)
                .justify(Justify::Center)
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
                            text(&notification.title)
                                .font_size(12.)
                                .weight(650)
                                .ellipsis(true)
                                .show(ui);
                        });
                        text(relative_time(unix_seconds(), notification.at))
                            .font_size(10.)
                            .color(MUTED)
                            .show(ui);
                    });
                    text(&notification.detail)
                        .font_size(11.)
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
    pub(super) fn show_palette(&mut self, ui: &mut Ui, state: &mut bool) {
        let query = self.palette_query.trim().to_lowercase();
        let mut entries: Vec<PaletteEntry> = [
            ("plus", "New item"),
            ("clock", "One-time Codes"),
            ("sliders", "Generator"),
            ("shield", "Vault health"),
            ("mail", "Send"),
            ("settings", "Settings"),
            ("grid", "Vault statistics"),
            ("globe", "About Plicowarden"),
            (
                "terminal",
                if self.show_item_id {
                    "Hide item IDs"
                } else {
                    "Show item IDs"
                },
            ),
            ("sync", "Sync now"),
            ("lock", "Lock vault"),
            ("person", "Accounts"),
        ]
        .into_iter()
        .filter(|(_, label)| {
            query.is_empty()
                || label.to_lowercase().contains(&query)
                || ui.msg(label).contains(&query)
        })
        .map(|(icon, label)| PaletteEntry::Command { icon, label })
        .collect();
        entries.extend(
            self.items
                .iter()
                .filter(|item| !item.deleted && !item.archived)
                .filter(|item| {
                    query.is_empty()
                        || item.name.to_lowercase().contains(&query)
                        || item.user.to_lowercase().contains(&query)
                        || item.site.to_lowercase().contains(&query)
                })
                .take(8)
                .cloned()
                .map(|item| PaletteEntry::Item(Box::new(item))),
        );
        let len = entries.len();
        self.palette_index = self.palette_index.min(len.saturating_sub(1));
        let mut activate = false;
        let mut cancel = false;
        let response = modal(ui.msg("Search"), *state)
            .width(560.)
            .motion(plico::Motion::None)
            .show(ui, |ui| {
                let mut scroll_to = None;
                column().width_full().gap(10.).show(ui, |ui| {
                    let response =
                        text_input(ui.msg("Search vault or commands"), &mut self.palette_query)
                            .navigation(true)
                            .autofocus(true)
                            .width_full()
                            .placeholder(ui.msg("Search items or commands"))
                            .show(ui);
                    if response.changed() {
                        self.palette_index = 0;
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
                            // Keep the keyboard highlight visible in the scroll
                            // sheet: row heights differ between commands and items.
                            let commands = entries
                                .iter()
                                .filter(|entry| matches!(entry, PaletteEntry::Command { .. }))
                                .count();
                            let index = self.palette_index;
                            let top = if index < commands {
                                54. + index as f32 * 44.
                            } else {
                                54. + commands as f32 * 44. + 24. + (index - commands) as f32 * 54.
                            };
                            scroll_to = Some((top - 48.).max(0.));
                        }
                    }
                    if response.submitted() {
                        activate = true;
                    }
                    scroll()
                        .width_full()
                        .max_height(352.)
                        .gap(4.)
                        .show(ui, |ui| {
                            if let Some(offset) = scroll_to {
                                ui.scroll_content_to(offset);
                            }
                            let highlighted = self.palette_index;
                            let mut command_at = 0;
                            let mut item_at = 0;
                            if entries
                                .iter()
                                .any(|entry| matches!(entry, PaletteEntry::Command { .. }))
                            {
                                column()
                                    .padding_x(8.)
                                    .padding_top(4.)
                                    .padding_bottom(2.)
                                    .width_full()
                                    .show(ui, |ui| {
                                        text(ui.msg("COMMANDS"))
                                            .font_size(10.)
                                            .weight(650)
                                            .color(MUTED)
                                            .show(ui);
                                    });
                            }
                            for (index, entry) in entries.iter().enumerate() {
                                let PaletteEntry::Command { icon, label } = entry else {
                                    continue;
                                };
                                let selected = index == highlighted;
                                command_at += 1;
                                ui.keyed(
                                    crate::model::business_key(&format!("command {command_at}")),
                                    |ui| {
                                        if button_base(ui.msg(label))
                                            .width_full()
                                            .height(32.)
                                            .padding_x(8.)
                                            .gap(8.)
                                            .radius(RADIUS)
                                            .border(0., EDGE)
                                            .justify(Justify::Start)
                                            .background(ui.theme().with_alpha(
                                                Color::Selection,
                                                if selected { 1. } else { 0. },
                                            ))
                                            .hover_background(if selected {
                                                Color::Selection
                                            } else {
                                                Color::ControlHover
                                            })
                                            .show_children(ui, |ui| {
                                                glyph(
                                                    ui,
                                                    icon,
                                                    15.,
                                                    if selected { Color::Accent } else { MUTED },
                                                );
                                                column().width(0.).grow(1.).min_width(0.).show(
                                                    ui,
                                                    |ui| {
                                                        text(ui.msg(label))
                                                            .font_size(13.)
                                                            .color(if selected {
                                                                Color::Accent
                                                            } else {
                                                                INK
                                                            })
                                                            .weight(if selected {
                                                                600
                                                            } else {
                                                                400
                                                            })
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
                                    },
                                );
                            }
                            if entries
                                .iter()
                                .any(|entry| matches!(entry, PaletteEntry::Item(_)))
                            {
                                column()
                                    .padding_x(8.)
                                    .padding_top(8.)
                                    .padding_bottom(2.)
                                    .width_full()
                                    .show(ui, |ui| {
                                        text(ui.msg("ITEMS"))
                                            .font_size(10.)
                                            .weight(650)
                                            .color(MUTED)
                                            .show(ui);
                                    });
                            }
                            for (index, entry) in entries.iter().enumerate() {
                                let PaletteEntry::Item(item) = entry else {
                                    continue;
                                };
                                let selected = index == highlighted;
                                item_at += 1;
                                let label = format!("Open {}", item.name);
                                ui.keyed(
                                    crate::model::business_key(&format!("palette {item_at}")),
                                    |ui| {
                                        if button_base(&label)
                                            .width_full()
                                            .height(44.)
                                            .padding_x(8.)
                                            .gap(10.)
                                            .radius(RADIUS)
                                            .border(0., EDGE)
                                            .justify(Justify::Start)
                                            .background(ui.theme().with_alpha(
                                                Color::Selection,
                                                if selected { 1. } else { 0. },
                                            ))
                                            .hover_background(if selected {
                                                Color::Selection
                                            } else {
                                                Color::ControlHover
                                            })
                                            .show_children(ui, |ui| {
                                                brand(ui, item, 30.);
                                                column()
                                                    .width(0.)
                                                    .grow(1.)
                                                    .min_width(0.)
                                                    .gap(1.)
                                                    .show(ui, |ui| {
                                                        text(&item.name)
                                                            .font_size(13.)
                                                            .weight(600)
                                                            .ellipsis(true)
                                                            .show(ui);
                                                        text(&item.user)
                                                            .font_size(11.)
                                                            .color(MUTED)
                                                            .ellipsis(true)
                                                            .show(ui);
                                                    });
                                            })
                                            .response
                                            .clicked()
                                        {
                                            self.palette_index = index;
                                            activate = true;
                                        }
                                    },
                                );
                            }
                            if entries.is_empty() {
                                column().padding(12.).width_full().show(ui, |ui| {
                                    text(ui.msg("No matches"))
                                        .font_size(13.)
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
                PaletteEntry::Command { label, .. } => match *label {
                    "New item" => {
                        self.editor = Some(crate::model::Editor::new());
                        self.settings_open = false;
                    }
                    "One-time Codes" => self.open_totp(),
                    "Generator" => self.open_generator(),
                    "Vault health" if !self.busy && self.editor.is_none() => self.open_health(),
                    "Send" if !self.busy && self.editor.is_none() && !self.transfer_dialog => {
                        self.open_sends()
                    }
                    "Settings" => self.settings_open = true,
                    "Vault statistics" => {
                        self.settings_tab = "stats".into();
                        self.settings_open = true;
                    }
                    "About Plicowarden" => {
                        self.settings_tab = "about".into();
                        self.settings_open = true;
                    }
                    "Show item IDs" | "Hide item IDs" => self.show_item_id = !self.show_item_id,
                    "Sync now" => {
                        if self.authenticated {
                            self.request(Request::Sync);
                        }
                    }
                    "Lock vault" => self.lock(),
                    "Accounts" => self.accounts_modal_open = true,
                    _ => {}
                },
                PaletteEntry::Item(item) => {
                    let id = item.id.clone();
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
            .width(viewport_width)
            .height(viewport_height)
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
                header_height + 10.,
            )
            .width(panel_width)
            .height(panel_height)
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
                        text(ui.msg("Notifications"))
                            .font_size(15.)
                            .weight(700)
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
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .gap(6.)
                        .padding(24.)
                        .show(ui, |ui| {
                            glyph(ui, "bell", 22., MUTED);
                            text(ui.msg("No notifications"))
                                .font_size(14.)
                                .weight(600)
                                .show(ui);
                            text(ui.msg("Errors and device signing requests appear here."))
                                .font_size(12.)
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
