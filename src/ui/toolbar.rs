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
        row()
            .position(plico::Position::Relative)
            .width_full()
            .height(header_height)
            .shrink(0.)
            .padding_x(4.)
            .align(Align::Center)
            .gap(10.)
            .show(ui, |ui| {
                if self.custom_titlebar {
                    column()
                        .width((72. / self.zoom.factor()) as f32)
                        .shrink(0.)
                        .show(ui, |_| {});
                }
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
                if viewport_width >= 1120. {
                    let pill = 300.;
                    let x = (viewport_width * 0.5 - pill * 0.5 - 8.).max(120.);
                    let y = (header_height - 28.) * 0.5;
                    if toolbar_button(ui, "Search or run a command", 28.)
                        .absolute(x, y)
                        .width(pill)
                        .padding_left(10.)
                        .padding_right(6.)
                        .gap(8.)
                        .radius(14.)
                        .border(1., EDGE)
                        .background(Color::Panel)
                        .hover_background(Color::Control)
                        .justify(Justify::Start)
                        .align(Align::Center)
                        .show_children(ui, |ui| {
                            glyph(ui, "search", 15., MUTED);
                            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                text(ui.msg("Search or run a command"))
                                    .font_size(type_size::BODY)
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
                                    text(if cfg!(target_os = "macos") {
                                        "⌘K"
                                    } else {
                                        "Ctrl K"
                                    })
                                    .font_size(10.)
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
                    if toolbar_button(ui, "Notifications", 28.)
                        .width(32.)
                        .border(0., EDGE)
                        .center()
                        .gap(3.)
                        .background(Color::Rgba(0))
                        .hover_background(Color::ControlHover)
                        .tooltip(description)
                        .show_children(ui, |ui| {
                            glyph(ui, "bell", 15., if unread > 0 { INK } else { MUTED });
                            if unread > 0 {
                                text(format!("{unread}"))
                                    .font_size(10.)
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
                    if !narrow {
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
                    }
                }
                if !self.settings_open && self.editor.is_none() {
                    vertical_divider(ui, 16.);
                    self.show_vault_tools(ui);
                }
            });
    }

    #[component]
    pub(super) fn show_window_controls(&mut self, ui: &mut Ui) {
        use plico_renderer::WindowCommand;
        // Window chrome stays at OS point size regardless of content zoom.
        let unit = (1. / self.zoom.factor()) as f32;
        let fade = plico::Animation::tween(
            std::time::Duration::from_millis(140),
            plico::Easing::EaseOut,
        );
        ui.local(
            || false,
            |show_symbols, ui| {
                let mut hovered = false;
                row()
                    .absolute(16. * unit, 10. * unit)
                    .gap(0.)
                    .height(24. * unit)
                    .show(ui, |ui| {
                        for (label, name, color, ink, command) in [
                            (
                                "Close window",
                                "close",
                                0xff5f57,
                                0x78211c,
                                WindowCommand::Close,
                            ),
                            (
                                "Minimize window",
                                "minus",
                                0xfebc2e,
                                0x795600,
                                WindowCommand::Minimize,
                            ),
                            (
                                "Maximize or restore window",
                                "expand",
                                0x28c840,
                                0x075e16,
                                WindowCommand::ToggleMaximized,
                            ),
                        ] {
                            ui.keyed(crate::model::business_key(label), |ui| {
                                let response = button_base(ui.msg(label))
                                    .track_hover()
                                    .width(20. * unit)
                                    .min_width(20. * unit)
                                    .height(24. * unit)
                                    .padding(0.)
                                    .border(0., EDGE)
                                    .center()
                                    .show_children(ui, |ui| {
                                        let tint = if self.window_active || *show_symbols {
                                            Color::Literal(color)
                                        } else {
                                            EDGE
                                        };
                                        column()
                                            .size(12. * unit, 12. * unit)
                                            .radius(6. * unit)
                                            .corner_smoothing(0.)
                                            .background(tint)
                                            .center()
                                            .show_animated(ui, fade, |ui| {
                                                if *show_symbols {
                                                    glyph(ui, name, 8. * unit, Color::Literal(ink));
                                                }
                                            });
                                    })
                                    .response;
                                hovered |= response.hovered();
                                if response.clicked() {
                                    self.commands.push(HostCommand::Window(command));
                                }
                            });
                        }
                    });
                if *show_symbols != hovered {
                    *show_symbols = hovered;
                    ui.request_rebuild();
                }
            },
        );
    }

    #[component]
    pub(super) fn show_window_drag_region(&mut self, ui: &mut Ui, title: bool) {
        if !self.custom_titlebar {
            text("Plicowarden").weight(600).color(INK).show(ui);
            column().grow(1.).show(ui, |_| {});
            return;
        }
        button_base(ui.msg("Move window"))
            .keep_pointer_focus()
            .track_press()
            .width(0.)
            .grow(1.)
            .min_width(32.)
            .height_full()
            .border(0., EDGE)
            .justify(Justify::Start)
            .align(Align::Center)
            .padding(0.)
            .show_children(ui, |ui| {
                let pressed = ui.current_pressed();
                if pressed && !self.titlebar_pressed {
                    self.commands.push(HostCommand::Window(
                        plico_renderer::WindowCommand::StartDragging,
                    ));
                }
                self.titlebar_pressed = pressed;
                if title {
                    column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                        text("Plicowarden")
                            .weight(600)
                            .color(INK)
                            .ellipsis(true)
                            .show(ui);
                    });
                }
            });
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
                let sync_clicked = toolbar_button(ui, "Sync", 26.)
                    .tooltip(ui.msg("Sync"))
                    .width(26.)
                    .min_width(26.)
                    .min_height(26.)
                    .max_width(26.)
                    .max_height(26.)
                    .shrink(0.)
                    .padding(5.)
                    .radius(13.)
                    .corner_smoothing(1.)
                    .border(0., EDGE)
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
        scroll()
            .absolute_right(VAULT_EDGE_INSET, header_height + 10.)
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
                            text(ui.msg("Sync progress"))
                                .font_size(13.)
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
