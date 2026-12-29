//! Unified titlebar, window controls and vault actions.
use super::*;

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_vault_header(
        &mut self,
        ui: &mut Ui,
        header_height: f32,
        viewport_width: f32,
        view: &crate::vault_schema::Workspace,
    ) {
        let [left, right] = if self.custom_titlebar { self.header_bar(ui).control_insets(ui) } else { [0., 0.] };
        let style = vault_layout::style(ui);
        let available = viewport_width - left - right;
        row().position(plico::Position::Relative).width_full().height(header_height).shrink(0.)
            .padding_x(VAULT_EDGE_INSET + 4.).align(Align::Center).gap(style.toolbar_gap as f32).show(ui, |ui| {
                use crate::vault_schema::{HeaderAction, NavEvent, Tool};
                let (icon, label) = match view.header {
                    HeaderAction::Back => ("back", "Back"),
                    HeaderAction::Collapse => ("sidebar-close", "Toggle sidebar"),
                    HeaderAction::Expand | HeaderAction::Open => ("sidebar-open", "Toggle sidebar"),
                };
                if toolbar_tool(ui, icon, label, false) {
                    self.navigate(ui, NavEvent::Header);
                }
                self.show_window_drag_region(ui, true);

                if search_trigger(ui, viewport_width, available, header_height, left) {
                    self.session.palette.open();
                    ui.request_rebuild();
                }
                if self.session.authenticated
                    && notification_trigger(ui, self.notifications.unread())
                {
                    self.session.sync_progress_open = false;
                    self.notifications.toggle();
                }

                if let Some(tool) =
                    header_actions(ui, view, self.busy || self.session.editor.is_some())
                {
                    match tool {
                        Tool::Settings => self.settings.open = true,
                        Tool::NewItem if self.session.authenticated => {
                            self.session.editor = Some(crate::model::Editor::new());
                            self.settings.open = false;
                        }
                        Tool::Connect if !self.session.authenticated => {
                            self.open_login();
                            self.notice.clear();
                        }
                        _ => {}
                    }
                }
                // The settings modal owns input while open. Keep the controls
                // mounted so the toolbar does not reflow behind the sheet.
                if self.session.editor.is_none() {
                    vertical_divider(ui, 16.);
                    let syncing = self.login.progress.steps.iter().any(|step| {
                        matches!(
                        step.state,
                        crate::login_progress::StepState::Loading
                            | crate::login_progress::StepState::Waiting
                    )
                    });

                    match vault_actions(ui, syncing, self.session.authenticated, self.busy) {
                        Some(VaultAction::Sync) => {
                            self.notifications.open = false;
                            self.session.sync_progress_open = !self.session.sync_progress_open;
                            if !syncing {
                                self.request(Request::Sync);
                            }
                        }

                        Some(VaultAction::Lock) => self.lock(),
                        None => {}
                    }
                }
            });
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
            text("Plicowarden").weight(600).color(INK).show(ui);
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
    /// The sync popover follows the top toolbar across content zoom levels.
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_sync_progress_float(&mut self, ui: &mut Ui, header_height: f32) {
        let tr = ui.translator();
        let mut close = false;
        let trailing = if self.custom_titlebar { self.header_bar(ui).control_insets(ui)[1] } else { 0. };
        let inset = (VAULT_EDGE_INSET + trailing).min((ui.viewport_width() - 330.).max(0.));
        scroll().absolute_right(inset, header_height + 4.).width(330.).max_width(Length::Percent(95.)).max_height(260.)
            .fit_content().padding(14.).gap(8.).radius(RADIUS).corner_smoothing(1.).background(Color::Panel)
            .elevation(Elevation::OVERLAY).show(ui, |ui| {
                row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                    column().width(0.).grow(1.).show(ui, |ui| {
                        TextRole::Body.text(tr("Sync progress")).weight(650).show(ui);
                    });
                    if button_base(tr("Close sync progress")).size(24., 24.).min_width(24.).min_height(24.)
                        .max_width(24.).max_height(24.).shrink(0.).padding(5.).radius(RADIUS)
                        .border(0., EDGE).show_children(ui, |ui| {
                            glyph(ui, "close", 12., MUTED);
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
fn search_trigger(
    ui: &mut Ui,
    viewport_width: f32,
    available: f32,
    header_height: f32,
    left: f32,
) -> bool {
    let tr = ui.translator();
    if viewport_width >= 1120. && available >= 960. {
        let pill = vault_layout::style(ui).search_width as f32;
        // Keep the search pill centered until the trailing tools need the space.
        let x = (viewport_width * 0.5 - pill * 0.5 - left).clamp(120., available - pill - 340.);
        let y = (header_height - shadcn::CONTROL) * 0.5;
        toolbar_button(ui, "Search or run a command").absolute(x, y).width(pill).padding_left(10.).padding_right(6.)
            .gap(8.).radius(6.).border(1., EDGE).background(Color::Panel).hover_background(Color::Control)
            .justify(Justify::Start).align(Align::Center).show_children(ui, |ui| {
                glyph(ui, "search", 15., MUTED);
                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                    TextRole::Body.text(tr("Search or run a command")).color(MUTED).ellipsis(true).show(ui);
                });
                row().height(20.).padding_x(5.).radius(4.).background(Color::Control).border(1., EDGE)
                    .center().show(ui, |ui| {
                        TextRole::Caption.text(if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" }).weight(600)
                            .color(MUTED).show(ui);
                    });
            }).response.clicked()
    } else {
        toolbar_tool(ui, "search", "Search or run a command", false)
    }
}

#[rustfmt::skip]
#[component]
fn notification_trigger(ui: &mut Ui, unread: usize) -> bool {
    let description = if unread > 0 { format!("Notifications, {unread} unread") } else { "Notifications".to_owned() };
    toolbar_button(ui, "Notifications").padding_x(0.).width(32.).border(0., EDGE).center().gap(3.)
        .tooltip(description).show_children(ui, |ui| {
            glyph(ui, "bell", 15., if unread > 0 { INK } else { MUTED });
            if unread > 0 {
                TextRole::Caption.text(format!("{unread}")).weight(700).color(Color::Danger).show(ui);
            }
        }).response.clicked()
}

#[rustfmt::skip]
#[component]
fn header_actions(
    ui: &mut Ui,
    view: &crate::vault_schema::Workspace,
    blocked: bool,
) -> Option<crate::vault_schema::Tool> {
    use crate::vault_schema::Tool;
    let mut action = None;
    for item in view.actions.iter().flatten() {
        ui.keyed(item.tool, |ui| {
            let (icon, title, label) = match item.tool {
                Tool::Settings => ("settings", "Settings", "Settings"),
                Tool::NewItem => ("plus", "New item", "New item"),
                Tool::Connect => ("login", "Sign in", "Connect account"),
            };
            let disabled = item.tool != Tool::Connect && blocked;
            let clicked = if item.labelled {
                toolbar_action(ui, icon, title, label, item.tool != Tool::Settings, disabled)
            } else {
                toolbar_tool(ui, icon, label, disabled)
            };
            if clicked {
                action = Some(item.tool);
            }
        });
    }
    action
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
    row().gap(4.).shrink(0.).align(Align::Center).show(ui, |ui| {
        let sync_clicked = toolbar_icon(ui, "Sync").tooltip(tr("Sync"))
            .disabled(!authenticated || (busy && !syncing)).show_children(ui, |ui| {
                if syncing {
                    spinner(16.).show(ui);
                } else {
                    glyph(ui, "sync", 14., ICON);
                }
            }).response.clicked();
        if sync_clicked {
            action = Some(VaultAction::Sync);
        }
        if vault_tool(ui, "lock", "Lock vault", false) {
            action = Some(VaultAction::Lock);
        }
    });
    action
}
