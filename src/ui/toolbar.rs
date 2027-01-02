//! Unified titlebar, window controls and vault actions.
use super::*;
use crate::lucide_icons as lucide;

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_vault_header(
        &mut self,
        ui: &mut Ui,
        header_height: f32,
        has_items: bool,
        view: &crate::vault_schema::Workspace,
    ) {
        let [left, right] = if self.custom_titlebar { self.header_bar(ui).control_insets(ui) } else { [0., 0.] };
        let style = vault_layout::style(ui);
        let available = ui.viewport_width() - left - right;
        let inset = VAULT_EDGE_INSET + 4.;
        let gap = style.toolbar_gap as f32;
        let fixed_title = !view.narrow && available >= 900.;
        let rail = vault_layout::layout().navigation.width(ui.viewport_width());
        let title_width = (rail - left - VAULT_EDGE_INSET).max(80.);
        // Reserve room for the item actions, settings and notification bell.
        let command_width = (available - 2. * (inset + gap + 352.)).clamp(200., 300.);
        let action_space = (available - command_width) / 2. - inset - gap - title_width;
        let blocked = self.busy || self.session.editor.is_some();
        row().position(plico::Position::Relative).width_full().height(header_height).shrink(0.)
            .padding_x(inset).align(Align::Center).gap(gap).show(ui, |ui| {
                use crate::vault_schema::{HeaderAction, NavEvent, Tool};
                let (icon, label) = match view.header {
                    HeaderAction::Back => (&lucide::ARROW_LEFT, "Back"),
                    HeaderAction::Collapse => (&lucide::PANEL_LEFT_CLOSE, "Toggle sidebar"),
                    HeaderAction::Expand | HeaderAction::Open => {
                        (&lucide::PANEL_LEFT_OPEN, "Toggle sidebar")
                    }
                };
                let wing = || row().height_full().gap(gap).align(Align::Center);
                wing().width(0.).grow(1.).show(ui, |ui| {
                    let title = if fixed_title {
                        wing().width(title_width).shrink(0.).padding_right(12.)
                    } else {
                        wing().width(0.).grow(1.)
                    };
                    title.show(ui, |ui| {
                        if !cfg!(target_os = "macos") {
                            self.show_window_drag_region(ui, true);
                        }
                        if header_icon(ui, label, 0.06)
                            .tooltip(ui.translator()(label)).show_children(ui, |ui| {
                                line_icon(ui, icon, 18., INK);
                            }).response.clicked()
                        {
                            self.navigate(ui, NavEvent::Header);
                        }
                        if cfg!(target_os = "macos") {
                            self.show_window_drag_region(ui, false);
                        }
                    });
                    if let Some(item) = view.actions.iter().flatten().find(|item| item.tool == Tool::NewItem)
                        && header_action(ui, *item, blocked)
                    {
                        self.session.editor = Some(crate::model::Editor::new());
                        self.settings.open = false;
                    }
                    if fixed_title && action_space >= 2. * (shadcn::CONTROL + gap) {
                        self.show_window_drag_region(ui, false);
                    }
                });
                if command_trigger(ui, (available >= 900.).then_some(command_width)) {
                    self.session.palette.open();
                    ui.request_rebuild();
                }
                let trailing = if available >= 900. { wing().width(0.).grow(1.) } else { wing().shrink(0.) };
                trailing.show(ui, |ui| {
                    if self.session.authenticated
                        && notification_trigger(ui, self.notifications.unread())
                    {
                        self.session.sync_progress_open = false;
                        self.notifications.toggle();
                    }

                    if available >= 900. {
                        self.show_window_drag_region(ui, false);
                    }
                    if !view.compact && has_items && self.session.authenticated
                        && self.session.editor.is_none() && self.router.show(Page::Vault)
                    {
                        let id = self.session.details.as_ref().map_or(self.session.selected.as_str(), |d| d.id.as_str());
                        let editable = self.session.details.as_ref().is_some_and(|d| d.editable);
                        if let Some(item) = self.session.items.iter().find(|item| item.id == id)
                            && let Some(action) = detail::item_actions(ui, item, editable, self.busy)
                        {
                            self.apply_item_action(ui, item.id.clone(), action);
                        }
                    }
                    if view.narrow && self.session.editor.is_none() {
                        vertical_divider(ui, 16.);
                        self.show_vault_actions(ui);
                    }
                    for item in view.actions.iter().flatten().rev().filter(|item| item.tool != Tool::NewItem) {
                        if ui.keyed(item.tool, |ui| header_action(ui, *item, blocked)) {
                            if item.tool == Tool::Settings {
                                self.settings.open = true;
                            } else {
                                self.open_login();
                                self.notice.clear();
                            }
                        }
                    }
                });
            });
    }

    #[component]
    pub(super) fn show_vault_actions(&mut self, ui: &mut Ui) {
        let syncing = self.login.progress.steps.iter().any(|step| {
            matches!(
                step.state,
                crate::login_progress::StepState::Loading
                    | crate::login_progress::StepState::Waiting
            )
        });
        match vault_actions(
            ui,
            syncing,
            self.session.authenticated,
            self.busy || self.session.editor.is_some(),
        ) {
            Some(VaultAction::Sync) => {
                if syncing {
                    self.notifications.open = false;
                    self.session.sync_progress_open = !self.session.sync_progress_open;
                } else {
                    self.start_vault_sync();
                }
            }
            Some(VaultAction::Lock) => self.lock(),
            None => {}
        }
    }

    pub(super) fn header_bar(&self, ui: &Ui) -> plico_ui::HeaderBar<'static> {
        let tr = ui.translator();
        plico_ui::header_bar()
            .zoom(self.zoom.factor() as f32)
            .active(self.window_active)
            .labels(
                tr("Minimize window"),
                tr("Maximize or restore window"),
                tr("Close window"),
            )
    }

    #[rustfmt::skip]
    #[component]
    pub(super) fn show_window_drag_region(&mut self, ui: &mut Ui, title: bool) {
        let tr = ui.translator();
        if !self.custom_titlebar {
            if title { text("Plicowarden").weight(600).color(INK).show(ui); }
            column().grow(1.).show(ui, |_| {});
            return;
        }
        if let Some(command) = plico_ui::window_drag_region(ui, tr("Move window"), |ui| {
            if title {
                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                    text("Plicowarden").weight(600).color(INK).ellipsis(true).show(ui);
                });
            }
        }) {
            self.commands.push(HostCommand::Window(command));
        }
    }

    // Keep controls outside the scrolling document so they never cover a field.
    /// The sync popover follows its trigger between footer and narrow toolbar.
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_sync_progress_float(&mut self, ui: &mut Ui, header_height: f32) {
        let tr = ui.translator();
        let mut close = false;
        let trailing = if self.custom_titlebar { self.header_bar(ui).control_insets(ui)[1] } else { 0. };
        let inset = (VAULT_EDGE_INSET + trailing).min((ui.viewport_width() - 330.).max(0.));
        let popover = if self.workspace(ui).narrow {
            scroll().absolute_right(inset, header_height + 4.)
        } else {
            scroll().absolute_bottom_right(16., 46.)
        };
        popover.width(330.).max_width(Length::Percent(95.)).max_height(260.)
            .fit_content().padding(14.).gap(8.).radius(RADIUS).corner_smoothing(1.).background(Color::Panel)
            .elevation(Elevation::OVERLAY).show(ui, |ui| {
                row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                    column().width(0.).grow(1.).show(ui, |ui| {
                        TextRole::Body.text(tr("Sync progress")).weight(650).show(ui);
                    });
                    if button_base(tr("Close sync progress")).size(24., 24.).min_width(24.).min_height(24.)
                        .max_width(24.).max_height(24.).shrink(0.).padding(5.).radius(RADIUS)
                        .border(0., EDGE).show_children(ui, |ui| {
                            line_icon(ui, &lucide::X, shadcn::ICON_SIZE, MUTED);
                        }).response.clicked()
                    {
                        close = true;
                    }
                });
                self.login.show_progress_steps(ui);
            });
        if close {
            self.session.sync_progress_open = false;
        }
    }
}

#[rustfmt::skip]
#[component]
fn command_trigger(ui: &mut Ui, width: Option<f32>) -> bool {
    let tr = ui.translator();
    let label = "Search or run a command";
    let Some(width) = width else {
        return toolbar_tool(ui, &lucide::COMMAND, label, false);
    };
    let mac = cfg!(target_os = "macos");
    toolbar_button(ui, label).width(width).radius(if mac { 8. } else { 16. }).padding_x(if mac { 9. } else { 12. })
        .background(ui.theme().with_alpha(INK, 0.08)).tooltip(tr(label)).gap(8.).show_children(ui, |ui| {
        line_icon(ui, &lucide::SEARCH, shadcn::ICON_SIZE, MUTED);
        TextRole::Body.text(tr(if width < 290. { "Commands" } else { label })).grow(1.).ellipsis(true).color(MUTED).show(ui);
        if mac {
            TextRole::Body.text("⌘K").color(MUTED).show(ui);
        } else {
            row().shrink(0.).height(20.).padding_x(5.).radius(4.).background(Color::Panel).border(1., EDGE)
            .center().show(ui, |ui| {
                TextRole::Caption.text("Ctrl K").weight(600)
                    .color(MUTED).show(ui);
            });
        }
    }).response.clicked()
}

#[rustfmt::skip]
#[component]
fn notification_trigger(ui: &mut Ui, unread: usize) -> bool {
    let label = ui.translator()("Notifications");
    let description = if unread > 0 { format!("{label} ({unread})") } else { label.to_owned() };
    let button = toolbar_button(ui, "Notifications").padding_x(0.).width(if unread > 0 { 44. } else { 32. });
    let button = if cfg!(target_os = "macos") {
        button.radius(8.)
    } else {
        button.radius(16.).background(ui.theme().with_alpha(INK, 0.07))
    };
    button.border(0., EDGE).center().gap(3.)
        .tooltip(description).show_children(ui, |ui| {
            line_icon(ui, &lucide::BELL, shadcn::ICON_SIZE, if unread > 0 { INK } else { MUTED });
            if unread > 0 {
                TextRole::Caption.text(unread.to_string()).weight(700).color(Color::Danger).show(ui);
            }
        }).response.clicked()
}

#[track_caller]
fn header_icon<'a>(ui: &Ui, label: &'a str, opacity: f32) -> plico_tree::widgets::Button<'a> {
    let icon = toolbar_icon(ui, label);
    if cfg!(target_os = "macos") {
        icon
    } else {
        icon.radius(16.)
            .background(ui.theme().with_alpha(INK, opacity))
    }
}

#[rustfmt::skip]
#[component]
fn header_action(ui: &mut Ui, item: crate::vault_schema::ToolbarItem, blocked: bool) -> bool {
    use crate::vault_schema::Tool;
    match item.tool {
        Tool::Settings => toolbar_tool(ui, &lucide::SETTINGS, "Settings", blocked),
        Tool::Connect if item.labelled => toolbar_action(ui, &lucide::LOG_IN, "Sign in", "Connect account", true, false),
        Tool::Connect => toolbar_tool(ui, &lucide::LOG_IN, "Connect account", false),
        Tool::NewItem if item.labelled => {
            let tr = ui.translator();
            header_icon(ui, "New item", 0.09)
                .tooltip(tr("New item")).disabled(blocked).show_children(ui, |ui| {
                    line_icon(ui, &lucide::PLUS, 18., INK);
                }).response.clicked()
        }
        Tool::NewItem => toolbar_tool(ui, &lucide::PLUS, "New item", blocked),
    }
}

enum VaultAction {
    Sync,
    Lock,
}

#[rustfmt::skip]
#[component]
fn vault_actions(
    ui: &mut Ui,
    syncing: bool,
    authenticated: bool,
    busy: bool,
) -> Option<VaultAction> {
    let tr = ui.translator();
    let mut action = None;
    row().gap(2.).padding_x(4.).radius(16.).background(vault_style::sheet(ui)).border(1., EDGE).shrink(0.).align(Align::Center).show(ui, |ui| {
        let sync_clicked = toolbar_icon(ui, "Sync").tooltip(tr("Sync"))
            .disabled(!authenticated || (busy && !syncing)).show_children(ui, |ui| {
                if syncing {
                    spinner(16.).show(ui);
                } else {
                    line_icon(ui, &lucide::REFRESH_CW, shadcn::ICON_SIZE, ICON);
                }
            }).response.clicked();
        if sync_clicked {
            action = Some(VaultAction::Sync);
        }
        if toolbar_tool(ui, &lucide::LOCK, "Lock vault", false) {
            action = Some(VaultAction::Lock);
        }
    });
    action
}
