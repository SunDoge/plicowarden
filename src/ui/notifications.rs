use super::*;
use crate::model::{AppNotification, NotificationCenter, NotificationKind};
use plico::BoxShadow;

pub(super) enum Action {
    Review(u64),
    SignIn,
    Copy(String),
}
#[component]
fn notification_row(ui: &mut Ui, notification: &AppNotification, action: &mut Option<Action>) {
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
                            *action = Some(Action::Review(id));
                        }
                        if notification.kind == NotificationKind::SessionExpired
                            && button(ui.msg("Sign in"))
                                .ghost()
                                .height(24.)
                                .show(ui)
                                .clicked()
                        {
                            *action = Some(Action::SignIn);
                        }
                        if notification.kind == NotificationKind::Error
                            && button(ui.msg("Copy"))
                                .icon(crate::icons::get("copy"))
                                .ghost()
                                .height(24.)
                                .show(ui)
                                .clicked()
                        {
                            *action = Some(Action::Copy(notification.detail.clone()));
                        }
                    });
                });
        });
}

impl NotificationCenter {
    #[component]
    pub(super) fn show(&mut self, ui: &mut Ui, header_height: f32) -> Option<Action> {
        if !self.open {
            return None;
        }
        let [viewport_width, viewport_height] = ui.viewport_size();
        let panel_width = 364.;
        let panel_height = (viewport_height - header_height - 28.).clamp(220., 460.);
        let mut action = None;

        let mut close = false;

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
            self.open = false;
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
                        if !self.entries.is_empty()
                            && button(ui.msg("Clear read"))
                                .ghost()
                                .height(26.)
                                .show(ui)
                                .clicked()
                        {
                            self.clear_read();
                        }
                        if tool(ui, "close", "Close notifications", false) {
                            close = true;
                        }
                    });
                divider().show(ui);
                if self.entries.is_empty() {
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
                            let notifications = &self.entries;
                            for (index, notification) in notifications.iter().enumerate() {
                                ui.keyed(notification.id, |ui| {
                                    notification_row(ui, notification, &mut action);
                                });
                                if index + 1 < notifications.len() {
                                    ui.keyed(index as u64 + 1_000_000, |ui| divider().show(ui));
                                }
                            }
                        });
                }
            });
        if close {
            self.open = false;
        }

        if matches!(action, Some(Action::Review(_) | Action::SignIn)) {
            self.open = false;
            ui.request_rebuild();
        }
        action
    }
}
