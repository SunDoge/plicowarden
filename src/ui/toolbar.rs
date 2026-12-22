//! Unified titlebar, window controls and vault actions.
use super::*;

impl Warden {
    #[component]
    pub(super) fn show_vault_header(
        &mut self,
        ui: &mut Ui,
        header_height: f32,
        viewport_width: f32,
        narrow: bool,
        single: bool,
    ) {
        let [left, right] = if self.custom_titlebar {
            self.header_bar(ui).control_insets(ui)
        } else {
            [0., 0.]
        };
        let available = viewport_width - left - right;
        row()
            .position(plico::Position::Relative)
            .width_full()
            .height(header_height)
            .shrink(0.)
            .padding_x(VAULT_EDGE_INSET + 4.)
            .align(Align::Center)
            .gap(10.)
            .show(ui, |ui| {
                if narrow {
                    if self.compact_sidebar {
                        if toolbar_tool(ui, "back", "Back", false) {
                            self.compact_sidebar = false;
                        }
                    } else if single && self.compact_detail {
                        if toolbar_tool(ui, "back", "Back", false) {
                            self.compact_detail = false;
                        }
                    } else if toolbar_tool(ui, "sidebar-open", "Toggle sidebar", false) {
                        self.compact_sidebar = true;
                    }
                } else if toolbar_tool(
                    ui,
                    if self.sidebar {
                        "sidebar-close"
                    } else {
                        "sidebar-open"
                    },
                    "Toggle sidebar",
                    false,
                ) {
                    self.sidebar = !self.sidebar;
                }
                self.show_window_drag_region(ui, true);
                if viewport_width >= 1120. && available >= 960. {
                    let pill = 300.;
                    // Keep the search pill centered until the trailing tools need the space.
                    let x = (viewport_width * 0.5 - pill * 0.5 - left)
                        .clamp(120., available - pill - 340.);
                    let y = (header_height - ControlSize::Regular.height()) * 0.5;
                    if toolbar_button(ui, "Search or run a command")
                        .absolute(x, y)
                        .width(pill)
                        .padding_left(10.)
                        .padding_right(6.)
                        .gap(8.)
                        .radius(ControlSize::Regular.height() * 0.5)
                        .border(1., EDGE)
                        .background(Color::Panel)
                        .hover_background(Color::Control)
                        .justify(Justify::Start)
                        .align(Align::Center)
                        .show_children(ui, |ui| {
                            glyph(ui, "search", 15., MUTED);
                            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                TextRole::Body
                                    .text(ui.msg("Search or run a command"))
                                    .color(MUTED)
                                    .ellipsis(true)
                                    .show(ui);
                            });
                            row()
                                .height(18.)
                                .padding_x(5.)
                                .radius(4.)
                                .background(Color::Control)
                                .border(1., EDGE)
                                .center()
                                .show(ui, |ui| {
                                    TextRole::Caption
                                        .text(if cfg!(target_os = "macos") {
                                            "⌘K"
                                        } else {
                                            "Ctrl K"
                                        })
                                        .weight(600)
                                        .color(MUTED)
                                        .show(ui);
                                });
                        })
                        .response
                        .clicked()
                    {
                        self.palette_query.clear();
                        self.palette_index = 0;
                        self.palette_modal_open = true;
                        ui.request_rebuild();
                    }
                } else if toolbar_tool(ui, "search", "Search or run a command", false) {
                    self.palette_query.clear();
                    self.palette_index = 0;
                    self.palette_modal_open = true;
                    ui.request_rebuild();
                }
                if self.authenticated {
                    let unread = self.unread_notifications();
                    let description = if unread > 0 {
                        format!("Notifications, {unread} unread")
                    } else {
                        "Notifications".to_owned()
                    };
                    if toolbar_button(ui, "Notifications")
                        .padding_x(0.)
                        .width(32.)
                        .border(0., EDGE)
                        .center()
                        .gap(3.)
                        .tooltip(description)
                        .show_children(ui, |ui| {
                            glyph(ui, "bell", 15., if unread > 0 { INK } else { MUTED });
                            if unread > 0 {
                                TextRole::Caption
                                    .text(format!("{unread}"))
                                    .weight(700)
                                    .color(Color::Danger)
                                    .show(ui);
                            }
                        })
                        .response
                        .clicked()
                    {
                        self.sync_progress_open = false;
                        self.toggle_notifications();
                    }
                }
                let show_global_actions = !(single && self.compact_detail && !self.compact_sidebar);
                if show_global_actions {
                    let actions_disabled = self.busy || self.editor.is_some();
                    if !narrow && available >= 800. {
                        if toolbar_action(
                            ui,
                            "settings",
                            "Settings",
                            "Settings",
                            false,
                            actions_disabled,
                        ) {
                            self.settings_open = true;
                        }
                        if self.authenticated {
                            if toolbar_action(
                                ui,
                                "plus",
                                "New item",
                                "New item",
                                true,
                                actions_disabled,
                            ) {
                                self.editor = Some(crate::model::Editor::new());
                                self.settings_open = false;
                            }
                        } else if toolbar_action(
                            ui,
                            "login",
                            "Sign in",
                            "Connect account",
                            true,
                            false,
                        ) {
                            self.open_login();
                            self.notice.clear();
                        }
                    } else {
                        if toolbar_tool(ui, "settings", "Settings", actions_disabled) {
                            self.settings_open = true;
                        }
                        if self.authenticated {
                            if toolbar_tool(ui, "plus", "New item", actions_disabled) {
                                self.editor = Some(crate::model::Editor::new());
                                self.settings_open = false;
                            }
                        } else {
                            let connect = if available < 360. {
                                toolbar_tool(ui, "login", "Connect account", false)
                            } else {
                                toolbar_action(
                                    ui,
                                    "login",
                                    "Sign in",
                                    "Connect account",
                                    true,
                                    false,
                                )
                            };
                            if connect {
                                self.open_login();
                                self.notice.clear();
                            }
                        }
                    }
                }
                // The settings modal owns input while open. Keep the controls
                // mounted so the toolbar does not reflow behind the sheet.
                if self.editor.is_none() {
                    vertical_divider(ui, 16.);
                    self.show_vault_tools(ui);
                }
            });
    }

    pub(super) fn header_bar(&self, ui: &Ui) -> plico_ui::HeaderBar<'static> {
        plico_ui::header_bar()
            .zoom(self.zoom.factor() as f32)
            .active(self.window_active)
            .labels(
                ui.msg("Minimize window"),
                ui.msg("Maximize or restore window"),
                ui.msg("Close window"),
            )
    }

    #[component]
    pub(super) fn show_window_drag_region(&mut self, ui: &mut Ui, title: bool) {
        if !self.custom_titlebar {
            text("Plicowarden").weight(600).color(INK).show(ui);
            column().grow(1.).show(ui, |_| {});
            return;
        }
        if let Some(command) = plico_ui::window_drag_region(ui, ui.msg("Move window"), |ui| {
            if title {
                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                    text("Plicowarden")
                        .weight(600)
                        .color(INK)
                        .ellipsis(true)
                        .show(ui);
                });
            }
        }) {
            self.commands.push(HostCommand::Window(command));
        }
    }

    // Keep controls outside the scrolling document so they never cover a field.
    #[component]
    fn show_vault_tools(&mut self, ui: &mut Ui) {
        row()
            .gap(4.)
            .shrink(0.)
            .align(Align::Center)
            .show(ui, |ui| {
                let syncing = self.login_progress.steps.iter().any(|step| {
                    matches!(
                        step.state,
                        crate::login_progress::StepState::Loading
                            | crate::login_progress::StepState::Waiting
                    )
                });
                let sync_clicked = toolbar_icon(ui, "Sync")
                    .tooltip(ui.msg("Sync"))
                    .disabled(!self.authenticated || (self.busy && !syncing))
                    .show_children(ui, |ui| {
                        if syncing {
                            spinner(ui, 16.);
                        } else {
                            glyph(ui, "sync", 14., ICON);
                        }
                    })
                    .response
                    .clicked();
                if sync_clicked {
                    self.notification_open = false;
                    self.sync_progress_open = !self.sync_progress_open;
                    if !syncing {
                        self.request(Request::Sync);
                    }
                }
                if vault_tool(ui, "lock", "Lock vault", false) {
                    self.lock();
                }
            });
    }

    /// The sync popover follows the top toolbar across content zoom levels.
    #[component]
    pub(super) fn show_sync_progress_float(&mut self, ui: &mut Ui, header_height: f32) {
        let mut close = false;
        let trailing = if self.custom_titlebar {
            self.header_bar(ui).control_insets(ui)[1]
        } else {
            0.
        };
        let inset = (VAULT_EDGE_INSET + trailing).min((ui.viewport_width() - 330.).max(0.));
        scroll()
            .absolute_right(inset, header_height + 4.)
            .width(330.)
            .max_width(Length::Percent(95.))
            .max_height(260.)
            .fit_content()
            .padding(14.)
            .gap(8.)
            .radius(RADIUS)
            .corner_smoothing(1.)
            .background(Color::Panel)
            .elevation(Elevation::OVERLAY)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(8.)
                    .show(ui, |ui| {
                        column().width(0.).grow(1.).show(ui, |ui| {
                            TextRole::Body
                                .text(ui.msg("Sync progress"))
                                .weight(650)
                                .show(ui);
                        });
                        if button_base(ui.msg("Close sync progress"))
                            .size(24., 24.)
                            .min_width(24.)
                            .min_height(24.)
                            .max_width(24.)
                            .max_height(24.)
                            .shrink(0.)
                            .padding(5.)
                            .radius(RADIUS)
                            .border(0., EDGE)
                            .show_children(ui, |ui| {
                                glyph(ui, "close", 12., MUTED);
                            })
                            .response
                            .clicked()
                        {
                            close = true;
                        }
                    });
                self.show_progress_steps(ui);
            });
        if close {
            self.sync_progress_open = false;
        }
    }
}
