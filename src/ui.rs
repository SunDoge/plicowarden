pub(crate) mod effects;
mod list;
mod overlays;
mod settings;
mod sidebar;
mod totp;

use crate::{
    icons,
    model::{HostCommand, Item, Page, Warden},
};
use plico::prelude::*;
use plico::{BoxShadow, Layout};
use plicowarden_sdk::Request;

pub(crate) const RADIUS: f32 = crate::display::CORNER_RADIUS as f32;
const VAULT_EDGE_INSET: f32 = 8.;

pub(crate) fn account_initial(email: &str) -> char {
    email
        .trim()
        .chars()
        .next()
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('A')
}

pub const INK: Color = Color::Foreground;
pub const MUTED: Color = Color::Muted;
pub const EDGE: Color = Color::Border;
pub const ICON: Color = Color::Muted;
#[track_caller]
pub(crate) fn quiet_nav<'u, 'e, 't>(
    ui: &'u mut UiContext<'e>,
    label: impl Into<std::borrow::Cow<'t, str>>,
    selected: bool,
) -> plico::ButtonBase<'u, 'e, 't> {
    plico::widgets::nav_entry_with_appearance(
        ui,
        label,
        selected,
        plico::widgets::NavEntryAppearance::Quiet,
    )
    .background(if selected {
        Color::Selection
    } else {
        Color::Panel
    })
    .background_alpha(if selected { 1. } else { 0. })
    .hover_background(if selected {
        Color::Selection
    } else {
        Color::ControlHover
    })
    .color(if selected { Color::Accent } else { INK })
}

/// Primary content surfaces use a soft shadow and hairline border.
#[track_caller]
pub fn surface<'u, 'e>(ui: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    column(ui)
        .width_percent(100.)
        .shrink(0.)
        .radius(RADIUS)
        .border(1., EDGE)
        .background(Color::Panel)
        .shadow(BoxShadow {
            offset_x: 0.,
            offset_y: 4.,
            blur: 14.,
            spread: -2.,
            color: Color::Literal(0x0f172a),
            opacity: 0.08,
        })
}

/// Secondary pane shadow for the middle item list: distinct from the quiet
/// sidebar, slightly calmer than the primary detail canvas.
#[track_caller]
pub(crate) fn list_surface<'u, 'e>(ui: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    column(ui)
        .radius(RADIUS)
        .corner_smoothing(1.)
        .border(1., EDGE)
        .background(Color::Panel)
        .shadow(BoxShadow {
            offset_x: 0.,
            offset_y: 2.,
            blur: 8.,
            spread: -1.,
            color: Color::Literal(0x0f172a),
            opacity: 0.05,
        })
}

/// Inset grouping surface used inside an already-white sheet or modal,
/// preventing white-on-white double-card noise.
#[track_caller]
pub fn inset_card<'u, 'e>(ui: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    column(ui)
        .width_percent(100.)
        .shrink(0.)
        .radius(RADIUS)
        .border(1., EDGE)
        .background(Color::Control)
}

/// Ordinary diagnostics use the native host clipboard, independently of the
/// account worker, so copying never clears an error or starts an SDK session.
#[component]
#[rustfmt::skip]
pub fn copyable_error(ui: &mut UiContext, message: &str) -> bool {
    if message.is_empty() {
        return false;
    }
    let mut copied = false;
    column(ui).width_percent(100.).gap(6) + |ui| {
        column(ui).width_percent(100.).selectable(true) + |ui| {
            text(ui, message).color(Color::Danger).width_percent(100.);
        };
        copied = button(ui).text("Copy error").icon(crate::icons::get("copy")).radius(RADIUS).font_size(13).clicked();
    };
    copied
}
#[component]
pub fn glyph(ui: &mut UiContext, name: &str, size: f32, color: Color) {
    icon(ui, icons::get(name)).size(size, size).color(color);
}
#[component]
#[rustfmt::skip]
pub fn tool(ui: &mut UiContext, name: &str, label: &str, disabled: bool) -> bool {
    tooltip(ui, label).children(|ui| {
        (button_base(ui, label).width(32.).min_width(32.).max_width(32.).height(32.).min_height(32.).max_height(32.)
            .shrink(0.).padding(7.).radius(RADIUS).corner_smoothing(1.)
            .disabled(disabled) + |ui|
        {
            glyph(ui, name, 16., ICON);
        }).response.clicked()
    }).inner
}
/// A labeled action with the same height as icon-only toolbar controls.
#[component]
#[rustfmt::skip]
pub fn toolbar_action(
    ui: &mut UiContext,
    icon_name: &str,
    text_label: &str,
    aria: &str,
    primary: bool,
    disabled: bool,
) -> bool {
    let bg = if primary { Color::Accent } else { Color::Panel };
    let hover = if primary { Color::AccentHover } else { Color::ControlHover };
    let fg = if primary { Color::OnAccent } else { INK };
    let icon_color = if primary { Color::OnAccent } else { MUTED };
    let border_w = if primary { 0. } else { 1. };
    (button_base(ui, aria).height(28.).min_height(28.).max_height(28.)
        .padding_x(10.).gap(6.).radius(RADIUS).corner_smoothing(1.)
        .border(border_w, EDGE).background(bg).hover_background(hover)
        .shadow(BoxShadow {
            offset_x: 0.,
            offset_y: 1.,
            blur: 2.,
            spread: 0.,
            color: Color::Literal(0x0f172a),
            opacity: if primary { 0.14 } else { 0.05 },
        })
        .align(Align::Center).justify(Justify::Center).shrink(0.)
        .disabled(disabled) + |ui| {
        glyph(ui, icon_name, 14., icon_color);
        text(ui, text_label).font_size(12).weight(600).color(fg);
    }).response.clicked()
}
#[component]
#[rustfmt::skip]
pub fn toolbar_tool(ui: &mut UiContext, name: &str, label: &str, disabled: bool) -> bool {
    tooltip(ui, label).children(|ui| {
        (button_base(ui, label).width(32.).min_width(32.).max_width(32.).height(28.).min_height(28.).max_height(28.)
            .shrink(0.).padding(6.).radius(RADIUS).corner_smoothing(1.)
            .disabled(disabled) + |ui|
        {
            glyph(ui, name, 16., ICON);
        }).response.clicked()
    }).inner
}
#[component]
#[rustfmt::skip]
fn footer_tool(ui: &mut UiContext, name: &str, label: &str, disabled: bool) -> bool {
    tooltip(ui, label).children(|ui| {
        (button_base(ui, label).width(26.).height(26.).min_width(26.).min_height(26.).max_width(26.).max_height(26.)
            .shrink(0.).padding(6.).radius(RADIUS).corner_smoothing(1.).border(0., EDGE).disabled(disabled) + |ui|
        {
            glyph(ui, name, 14., ICON);
        }).response.clicked()
    }).inner
}
pub(crate) fn unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

pub(crate) fn relative_time(now: i64, at: i64) -> String {
    let seconds = (now - at).max(0);
    match seconds {
        0..=59 => "Just now".into(),
        60..=3599 => format!("{} min", seconds / 60),
        3600..=86399 => format!("{} hr", seconds / 3600),
        _ => format!("{} d", seconds / 86400),
    }
}

#[component]
#[rustfmt::skip]
pub fn brand(ui: &mut UiContext, item: &Item, size: f32) {
    let tint = Color::Literal(item.color);
    let initial = item
        .name
        .trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_uppercase().next());
    column(ui).width(size).height(size).shrink(0.).radius(RADIUS).corner_smoothing(1.)
        .background(if item.icon.is_some() { Color::Control } else { tint })
        .background_alpha(if item.icon.is_some() { 1. } else { 0.12 })
        .border(1., EDGE)
        .align(Align::Center).justify(Justify::Center) + |ui|
    {
        if let Some(icon) = &item.icon {
            image(ui, icon).size(size * 0.68, size * 0.68);
        } else if item.kind == "login"
            && let Some(letter) = initial
        {
            text!(ui, "{letter}")
                .font_size((size * 0.44).round() as u16)
                .weight(700)
                .color(tint);
        } else {
            let fallback = match item.kind.as_str() {
                "login" => "globe",
                "card" => "card",
                "identity" => "person",
                "note" => "note",
                "ssh-key" => "terminal",
                _ => "key",
            };
            glyph(ui, fallback, size * 0.46, tint);
        }
    };
}
#[component]
#[rustfmt::skip]
pub fn section(ui: &mut UiContext, name: &str) {
    let label_size = ui.theme().metrics.label_size;
    text(ui, name).padding_x(10).padding_y(8).font_size(label_size).weight(600).color(MUTED);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActivePane {
    Editor,
    Totp,
    Generator,
    Vault,
}

#[derive(Clone, Copy)]
struct VaultContentLayout {
    hide_list: bool,
    hide_detail: bool,
    single: bool,
    narrow: bool,
    viewport_width: f32,
    list_width: f32,
    compact: bool,
    content_route: u64,
}

impl Warden {
    #[component]
    #[rustfmt::skip]
    pub fn show_ui(&mut self, ui: &mut UiContext) {
        self.apply_deferred_snapshot();
        self.update_local_search();
        let visible = self.visible();
        self.bulk_selected.retain(|id| visible.iter().any(|item| &item.id == id));
        if self.editor.is_none()
            && !self.busy
            && !visible.is_empty()
            && !visible.iter().any(|i| i.id == self.selected)
        {
            self.select(&visible[0].id);
        }
        let content_route = crate::model::business_key(if self.editor.is_some() {
            "editor"
        } else if self.router.show(Page::Totp) {
            "codes"
        } else if self.router.show(Page::Generator) {
            "generator"
        } else {
            self.filter.as_str()
        });
        let compact = ui.viewport_width() < 1120.;
        // Triwarden gives the navigation and list different widths: a narrow
        // sidebar and a wider item list, both compact enough to leave the
        // detail pane the room it needs at the supported minimum size.
        let (navigation_width, list_width) = if compact { (220., 300.) } else { (260., 320.) };
        let viewport_width = ui.viewport_width();
        // Below Triwarden's pair breakpoint the panes switch in place rather
        // than squeezing a third column; at 640 the detail replaces the list.
        let narrow = viewport_width < 900.;
        let single = viewport_width < 640.;
        let utility_page = self.router.show(Page::Totp) || self.router.show(Page::Generator);
        let hide_list = utility_page || (single && self.compact_detail && !self.compact_sidebar);
        let hide_detail = !utility_page && single && !self.compact_detail && !self.compact_sidebar;
        column(ui).position(plico::Position::Relative).width_percent(100.).height_percent(100.)
            .background(Color::Surface) + |ui|
        {
            if self.router.show(Page::Login) {
                self.account(ui);
                self.accounts_ui(ui);
                if self.custom_titlebar {
                    self.window_controls(ui);
                    let inset = (76. / self.zoom.factor()) as f32;
                    let width = (ui.viewport_width() - inset).max(1.);
                    row(ui).absolute(inset, 0.).width(width).height((44. / self.zoom.factor()) as f32) + |ui| {
                        self.window_drag_region(ui, false);
                    };
                }
                return;
            }
            // The custom window controls keep OS point size, so at UI zoom
            // levels below 100% the header must grow in logical units to keep
            // the panes clear of them.
            let header_height = if self.custom_titlebar {
                36_f32.max(36. / self.zoom.factor() as f32)
            } else {
                34.
            };
            column(ui).width_percent(100.).height_percent(100.)
                .padding_left(VAULT_EDGE_INSET).padding_right(VAULT_EDGE_INSET)
                .padding_bottom(VAULT_EDGE_INSET).padding_top(4.).gap(4) + |ui| {
                row(ui).position(plico::Position::Relative).width_percent(100.).height(header_height)
                    .shrink(0.).padding_x(4).align(Align::Center).gap(10) + |ui|
                {
                    if self.custom_titlebar {
                        column(ui).width((72. / self.zoom.factor()) as f32).shrink(0.).end();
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
                        if self.sidebar { "sidebar-close" } else { "sidebar-open" },
                        "Toggle sidebar",
                        false,
                    ) {
                        self.sidebar = !self.sidebar;
                    }
                    self.window_drag_region(ui, true);
                    if viewport_width >= 1000. {
                        let pill = 340.;
                        let x = (viewport_width * 0.5 - pill * 0.5 - 8.).max(120.);
                        let y = (header_height - 28.) * 0.5;
                        if (button_base(ui, "Search or run a command").absolute(x, y)
                            .width(pill).height(28.).padding_left(10.).padding_right(6.).gap(8.).radius(RADIUS)
                            .border(1., EDGE).background(Color::Panel).hover_background(Color::Control)
                            .justify(Justify::Start).align(Align::Center) + |ui| {
                            glyph(ui, "search", 13., MUTED);
                            text(ui, "Search or run a command").font_size(12).color(MUTED)
                                .width(0.).grow(1.).min_width(0.).ellipsis(true);
                            row(ui).height(18.).padding_x(5.).radius(4.).background(Color::Control)
                                .border(1., EDGE).align(Align::Center).justify(Justify::Center) + |ui| {
                                text(ui, if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" })
                                    .font_size(10).weight(600).color(MUTED);
                            };
                        }).response.clicked()
                        {
                            self.palette_query.clear();
                            self.palette_index = 0;
                            self.palette_modal.open();
                            ui.request_rebuild();
                        }
                    } else if toolbar_tool(ui, "search", "Search or run a command", false) {
                        self.palette_query.clear();
                        self.palette_index = 0;
                        self.palette_modal.open();
                        ui.request_rebuild();
                    }
                    if self.authenticated {
                        let unread = self.unread_notifications();
                        let description = if unread > 0 {
                            format!("Notifications, {unread} unread")
                        } else {
                            "Notifications".to_owned()
                        };
                        if tooltip(ui, description).children(|ui| {
                            (button_base(ui, "Notifications").width(32.).height(28.).radius(RADIUS)
                                .border(0., EDGE).justify(Justify::Center).gap(3.)
                                .background(Color::Panel).background_alpha(0.)
                                .hover_background(Color::ControlHover) + |ui| {
                                glyph(ui, "bell", 15., if unread > 0 { INK } else { MUTED });
                                if unread > 0 {
                                    text!(ui, "{unread}").font_size(10).weight(700).color(Color::Danger);
                                }
                            }).response.clicked()
                        }).inner {
                            self.toggle_notifications();
                        }
                    }
                    let show_global_actions = !(single && self.compact_detail && !self.compact_sidebar);
                    if show_global_actions {
                        if !narrow {
                            if toolbar_action(
                                ui,
                                "settings",
                                "Settings",
                                "Settings",
                                false,
                                self.busy || self.editor.is_some(),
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
                                    self.busy || self.editor.is_some(),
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
                            if toolbar_tool(ui, "settings", "Settings", self.busy || self.editor.is_some()) {
                                self.settings_open = true;
                            }
                            if self.authenticated {
                                if toolbar_tool(ui, "plus", "New item", self.busy || self.editor.is_some()) {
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
                };
                row(ui).position(plico::Position::Relative).width_percent(100.).height(0.).grow(1.) + |ui| {
                    if narrow && self.compact_sidebar {
                        self.sidebar_ui(ui, (viewport_width - 16.).max(1.), true, false, false, 1.);
                    } else {
                        if !narrow {
                            let target = if self.sidebar { 1. } else { 0. };
                            let visibility = ui.animate(
                                "vault.sidebar.visibility",
                                target,
                                // Match MyGO's sidebar cadence. With the same cubic
                                // ease-out curve, 180 ms front-loads about 70% of the
                                // travel into the first 60 ms and looks like a jump.
                                std::time::Duration::from_millis(250),
                            );
                            if visibility > f32::EPSILON {
                                // Animate the participating width and slide a fixed-width panel
                                // through its clipped viewport. Plico owns retargeting, frame
                                // scheduling and the reduced-motion policy.
                                let full_extent = navigation_width + 8.;
                                let extent = full_extent * visibility;
                                column(ui).key("vault-sidebar-slot").position(plico::Position::Relative)
                                    .width(extent).height_percent(100.).shrink(0.).clip(true) + |ui| {
                                    column(ui).position(plico::Position::Relative)
                                        .width(full_extent).height_percent(100.).shrink(0.)
                                        .translate(extent - full_extent, 0.) + |ui| {
                                        self.sidebar_ui(ui, navigation_width, self.sidebar, false, false, 1.);
                                    };
                                };
                            }
                            self.vault_content(ui, &visible, VaultContentLayout {
                                hide_list, hide_detail, single, narrow, viewport_width, list_width,
                                compact, content_route,
                            });
                        } else {
                            self.vault_content(ui, &visible, VaultContentLayout {
                                hide_list, hide_detail, single, narrow, viewport_width, list_width,
                                compact, content_route,
                            });
                        }
                    }
                };
            };
            if !self.settings_open && self.editor.is_none() {
                self.vault_footer(ui);
                if self.sync_progress_open && !self.login_progress.steps.is_empty() {
                    self.sync_progress_float(ui);
                }
            }
            self.notifications_panel(ui, header_height);
            if self.settings_open {
                self.settings_modal.open();
            } else {
                self.settings_modal.close();
            }
            let mut settings_state = std::mem::take(&mut self.settings_modal);
            let settings_dismissed = self.settings_modal_ui(ui, &mut settings_state);
            self.settings_modal = settings_state;
            if settings_dismissed {
                self.settings_open = false;
            }
            self.biometric_confirmation(ui);
            self.item_confirmation_ui(ui);
            let mut palette_state = std::mem::take(&mut self.palette_modal);
            self.palette_ui(ui, &mut palette_state);
            self.palette_modal = palette_state;
            self.accounts_ui(ui);
            self.transfer_modal_ui(ui);
            self.move_dialog(ui);
            self.folder_manager(ui);
            self.confirm_ui(ui);
            self.bulk_confirmation(ui);
            self.ssh_approval_ui(ui);
            self.auth_request_ui(ui);
            if self.custom_titlebar {
                self.window_controls(ui);
            }
        };
    }
    #[component]
    #[rustfmt::skip]
    fn vault_content(&mut self, ui: &mut UiContext, visible: &[Item], layout: VaultContentLayout) {
        let VaultContentLayout { hide_list, hide_detail, single, narrow, viewport_width, list_width,
            compact, content_route } = layout;
        let presented_id = self.details.as_ref()
            .map(|details| details.id.as_str())
            .filter(|id| self.items.iter().any(|item| item.id == *id))
            .unwrap_or(self.selected.as_str())
            .to_owned();
        let active_pane = if self.editor.is_some() {
            ActivePane::Editor
        } else if self.router.show(Page::Totp) {
            ActivePane::Totp
        } else if self.router.show(Page::Generator) {
            ActivePane::Generator
        } else {
            ActivePane::Vault
        };
        let detail_mode = active_pane == ActivePane::Vault && !visible.is_empty();
        let detail_key = crate::model::business_key(&presented_id);
        let pane_key = if detail_mode {
            content_route ^ detail_key.rotate_left(17)
        } else {
            content_route
        };
        let detail_progress = if detail_mode && !ui.display_preferences().reduce_motion {
            self.detail_transition_started_at.map_or(1., |started| {
                let raw = ui.now().saturating_sub(started).as_secs_f64() / 0.16;
                if raw < 1. {
                    ui.request_animation_frame();
                }
                plico::Easing::EaseOut.sample(raw) as f32
            })
        } else {
            1.
        };
        let page_motion = ui.state(|| std::cell::RefCell::new(plico::ContentTransition::<ActivePane>::default()));
        let page_frame = {
            let binding = page_motion.read();
            let mut motion = binding.borrow_mut();
            motion.sample(ui, active_pane, std::time::Duration::from_millis(180))
        };
        column(ui).key("vault-content-slot").width(0.).grow(1.).min_width(0.).height_percent(100.)
            .gap(0) + |ui| {
            if self.bulk_mode && !self.settings_open {
                self.bulk_toolbar(ui, visible);
            }
            row(ui).width_percent(100.).height(0.).grow(1.).gap(0) + |ui| {
                let list_target = if hide_list { 0. } else { 1. };
                let list_visibility = if single {
                    list_target
                } else {
                    ui.animate(
                        "vault.list.visibility",
                        list_target,
                        std::time::Duration::from_millis(220),
                    )
                };
                if list_visibility > f32::EPSILON {
                    let width = if single { (viewport_width - 16.).max(1.) }
                        else if narrow { 300. } else { list_width };
                    let gap = if hide_detail { 0. } else { 8. };
                    let full_extent = width + gap;
                    let extent = full_extent * list_visibility;
                    column(ui).key("vault-list-slot").position(plico::Position::Relative)
                        .width(extent).height_percent(100.).shrink(0.).clip(true)
                        .disabled(hide_list) + |ui| {
                        row(ui).position(plico::Position::Relative)
                            .width(full_extent).height_percent(100.).shrink(0.)
                            .padding_right(gap)
                            .translate(extent - full_extent, 0.) + |ui| {
                            self.item_list(ui, visible, width, hide_detail);
                        };
                    };
                }
                if hide_detail {
                    column(ui).key("vault-detail-spacer").width(0.).grow(1.).end();
                } else {
                    let crossfading = page_frame.from != page_frame.to
                        && page_frame.progress < 1.
                        && !(page_frame.from == ActivePane::Editor && self.editor.is_none());
                    column(ui).key("vault-pane-stage").position(plico::Position::Relative)
                        .width(0.).grow(1.).min_width(0.).height_percent(100.).clip(true) + |ui| {
                        if crossfading {
                            let eased = plico::Easing::EaseOut.sample(page_frame.progress) as f32;
                            column(ui).key("pane-outgoing")
                                .absolute(0., 0.).width_percent(100.).height_percent(100.)
                                .opacity(1. - eased)
                                .disabled(true) + |ui| {
                                self.render_active_pane(
                                    ui, page_frame.from, visible, &presented_id,
                                    pane_key ^ 0x9e37_79b9, detail_key, detail_progress, compact, false,
                                );
                            };
                            column(ui).key("pane-incoming")
                                .width_percent(100.).height_percent(100.)
                                .opacity(0.2 + 0.8 * eased)
                                .translate(0., (1. - eased) * 5.) + |ui| {
                                self.render_active_pane(
                                    ui, page_frame.to, visible, &presented_id,
                                    pane_key, detail_key, detail_progress, compact, true,
                                );
                            };
                        } else {
                            self.render_active_pane(
                                ui, active_pane, visible, &presented_id,
                                pane_key, detail_key, detail_progress, compact, true,
                            );
                        }
                    };
                }
            };
        };
    }
    #[component]
    #[rustfmt::skip]
    #[allow(clippy::too_many_arguments)]
    fn render_active_pane(
        &mut self,
        ui: &mut UiContext,
        pane: ActivePane,
        visible: &[Item],
        presented_id: &str,
        pane_key: u64,
        detail_key: u64,
        detail_progress: f32,
        compact: bool,
        show_feedback: bool,
    ) {
        let is_editor = pane == ActivePane::Editor;
        column(ui).key(pane_key).width_percent(100.).height_percent(100.)
            .scroll_y(!is_editor)
            .padding_bottom(if is_editor { 0. } else { 56. })
            .gap(12).padding_top(0.) + |ui|
        {
            match pane {
                ActivePane::Editor => self.editor_ui(ui),
                ActivePane::Totp => self.totp_ui(ui),
                ActivePane::Generator => self.generator_ui(ui),
                ActivePane::Vault => {
                    if self.items.is_empty() {
                        column(ui).width_percent(100.).height_percent(100.)
                            .align(Align::Center).justify(Justify::Center)
                            .padding_x(16.).padding_bottom(60.) + |ui| {
                            surface(ui).width_percent(100.).max_width(420.).padding(28.).gap(12.)
                                .align(Align::Center) + |ui| {
                                self.empty_vault(ui);
                            };
                        };
                    } else if !visible.is_empty()
                        && let Some(item) = self.items.iter().find(|i| i.id == presented_id).cloned()
                    {
                        column(ui).key(detail_key).width_percent(100.).gap(12)
                            .opacity(0.94 + 0.06 * detail_progress)
                            .motion(plico::Motion::None) + |ui| {
                            self.detail(ui, &item, compact);
                        };
                    } else {
                        column(ui).width_percent(100.).height_percent(100.)
                            .radius(RADIUS).border(1., EDGE).background(Color::Panel)
                            .align(Align::Center).justify(Justify::Center)
                            .padding(28.).gap(10.) + |ui| {
                            column(ui).width(44.).height(44.).radius(22.)
                                .background(Color::Control).border(1., EDGE)
                                .align(Align::Center).justify(Justify::Center) + |ui| {
                                glyph(ui, "search", 18., MUTED);
                            };
                            text(ui, "No item selected").font_size(14).weight(600).color(INK);
                            text(ui, "Adjust your search or choose another category to inspect an item.")
                                .font_size(12).color(MUTED);
                        };
                    }
                }
            }
            if show_feedback {
                if copyable_error(ui, &self.error) {
                    self.commands.push(
                        crate::model::HostCommand::CopyError(self.error.clone()));
                }
                if !self.notice.is_empty() {
                    text(ui, &self.notice).font_size(13).color(MUTED)
                        .width_percent(100.);
                }
            }
        };
    }
    #[component]
    #[rustfmt::skip]
    fn window_controls(&mut self, ui: &mut UiContext) {
        use plico_renderer::WindowCommand;
        // Window chrome stays at OS point size regardless of content zoom.
        let unit = (1. / self.zoom.factor()) as f32;
        row(ui).absolute(16. * unit, 10. * unit).gap(0).height(24. * unit) + |ui| {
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
                    if (button_base(ui, label).width(20. * unit).min_width(20. * unit).height(24. * unit).padding(0)
                        .border(0., EDGE).align(Align::Center).justify(Justify::Center) + |ui|
                    {
                        let reveal = ui.hovered() || ui.pressed();
                        column(ui).width(12. * unit).height(12. * unit).radius(6. * unit).corner_smoothing(0.)
                            .background(Color::Literal(color)).align(Align::Center).justify(Justify::Center) + |ui|
                        {
                            if reveal {
                                glyph(ui, name, 8. * unit, Color::Literal(ink));
                            }
                        };
                    }).response.clicked()
                    {
                        self.commands.push(HostCommand::Window(command));
                    }
                });
            }
        };
    }
    #[component]
    #[rustfmt::skip]
    fn window_drag_region(&mut self, ui: &mut UiContext, title: bool) {
        if !self.custom_titlebar {
            text(ui, "Plicowarden").weight(700).color(INK);
            column(ui).grow(1.).end();
            return;
        }
        button_base(ui, "Move window").width(0.).grow(1.).min_width(32.).height_percent(100.).border(0., EDGE)
            .justify(Justify::Start).align(Align::Center).padding(0).children(|ui| {
            let pressed = ui.pressed();
            if pressed && !self.titlebar_pressed {
                self.commands.push(HostCommand::Window(plico_renderer::WindowCommand::StartDragging));
            }
            self.titlebar_pressed = pressed;
            if title {
                text(ui, "Plicowarden").weight(700).color(INK).width(0.).grow(1.).min_width(0.).ellipsis(true);
            }
        });
    }
    /// Triwarden keeps Sync and Lock in a floating capsule at the window's
    /// lower right, clear of the scrolling detail column.
    #[component]
    #[rustfmt::skip]
    fn vault_footer(&mut self, ui: &mut UiContext) {
        row(ui).position(plico::Position::Absolute).inset_right(VAULT_EDGE_INSET).inset_bottom(14.)
            .height(34.).padding_x(6.).gap(4.).radius(17.).corner_smoothing(1.)
            .background(Color::Panel).border(1., EDGE)
            .shadow(BoxShadow {
                offset_x: 0., offset_y: 4., blur: 14., spread: -1.,
                color: Color::Literal(0x0f172a), opacity: 0.14,
            })
            .align(Align::Center) + |ui| {
            let syncing = self.login_progress.steps.iter().any(|step| {
                matches!(step.state, crate::login_progress::StepState::Loading
                    | crate::login_progress::StepState::Waiting)
            });
            let sync_clicked = (button_base(ui, "Sync").width(26.).height(26.)
                .min_width(26.).min_height(26.).max_width(26.).max_height(26.)
                .shrink(0.).padding(5.).radius(13.).corner_smoothing(1.)
                .border(0., EDGE).disabled(!self.authenticated || (self.busy && !syncing)) + |ui| {
                if syncing {
                    plico::widgets::spinner_sized(ui, 16.);
                } else {
                    glyph(ui, "sync", 14., ICON);
                }
            }).response.clicked();
            if sync_clicked {
                self.sync_progress_open = !self.sync_progress_open;
                if !syncing {
                    self.request(Request::Sync);
                }
            }
            column(ui).width(1.).height(14.).background(EDGE);
            if footer_tool(ui, "lock", "Lock vault", false) {
                self.lock();
            }
        };
    }
    /// The sync progress card floats above the footer; it never takes part in
    /// the vault's layout, so entering the vault leaves no reserved block.
    #[component]
    #[rustfmt::skip]
    fn sync_progress_float(&mut self, ui: &mut UiContext) {
        let mut close = false;
        column(ui).position(plico::Position::Absolute).inset_right(VAULT_EDGE_INSET).inset_bottom(54.)
            .width(330.).max_height(260.).scroll_y(true).padding(14.).gap(8.)
            .radius(RADIUS).corner_smoothing(1.).background(Color::Panel)
            .elevation(Elevation::OVERLAY) + |ui| {
            row(ui).width_percent(100.).align(Align::Center).gap(8) + |ui| {
                text(ui, "Sync progress").font_size(13).weight(650).width(0.).grow(1.);
                if (button_base(ui, "Close sync progress").width(24.).height(24.)
                    .min_width(24.).min_height(24.).max_width(24.).max_height(24.)
                    .shrink(0.).padding(5.).radius(RADIUS).border(0., EDGE) + |ui| {
                    glyph(ui, "close", 12., MUTED);
                }).response.clicked()
                {
                    close = true;
                }
            };
            self.progress_steps(ui);
        };
        if close {
            self.sync_progress_open = false;
        }
    }
}
