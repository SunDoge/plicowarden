pub(crate) use crate::i18n::Messages;
mod detail;
mod editor;
pub(crate) mod effects;
mod generator;
pub(crate) mod health;
mod list;
mod login;
mod modals;
mod overlays;
pub(crate) mod sends;
mod settings;
mod sidebar;
mod totp;
mod widgets;

pub(crate) use widgets::*;

use crate::model::{HostCommand, Item, Page, Warden};
use plico::BoxShadow;
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum ActivePane {
    Editor,
    Totp,
    Generator,
    Health,
    Send,
    Vault,
}

impl ActivePane {
    // Keep layer order independent of navigation direction. Changing it while
    // two panes overlap would change the composite even at the same opacities.
    const PAINT_ORDER: [Self; 6] = [
        Self::Vault,
        Self::Editor,
        Self::Totp,
        Self::Generator,
        Self::Health,
        Self::Send,
    ];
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
}

impl Warden {
    #[component]
    pub fn show_ui(&mut self, ui: &mut Ui) {
        self.apply_deferred_snapshot();
        if !self.router.show(Page::Send) {
            self.sends.close_editor();
        }
        self.update_local_search();
        let visible = self.visible();
        self.bulk_selected
            .retain(|id| visible.iter().any(|item| &item.id == id));
        if self.editor.is_none()
            && !self.busy
            && !visible.is_empty()
            && !visible.iter().any(|i| i.id == self.selected)
        {
            self.select(&visible[0].id);
        }
        if self.refresh_detail_on_return
            && self.router.show(Page::Vault)
            && !self.busy
            && self.editor.is_none()
            && !self.selected.is_empty()
        {
            self.request(Request::Details(self.selected.clone()));
        }
        let compact = ui.viewport_width() < 1120.;
        let viewport_width = ui.viewport_width();
        // Give names and account subtitles room as the window widens.
        let navigation_width = (viewport_width * 0.19).round().clamp(208., 300.);
        let list_width = (viewport_width * 0.26).round().clamp(276., 416.);
        let narrow = viewport_width < 900.;
        let single = viewport_width < 640.;
        let utility_page = self.router.show(Page::Health)
            || self.router.show(Page::Send)
            || self.router.show(Page::Totp)
            || self.router.show(Page::Generator);
        let hide_list = utility_page || (single && self.compact_detail && !self.compact_sidebar);
        let hide_detail = !utility_page && single && !self.compact_detail && !self.compact_sidebar;
        let layout = VaultContentLayout {
            hide_list,
            hide_detail,
            single,
            narrow,
            viewport_width,
            list_width,
            compact,
        };
        column()
            .position(plico::Position::Relative)
            .width_full()
            .height_full()
            .background(Color::Surface)
            .show(ui, |ui| {
                if self.router.show(Page::Login) {
                    self.show_account(ui);
                    self.show_accounts_modal(ui);
                    self.show_flight_recorder_modal(ui);
                    if self.custom_titlebar {
                        self.show_window_controls(ui);
                        let inset = (76. / self.zoom.factor()) as f32;
                        let width = (ui.viewport_width() - inset).max(1.);
                        row()
                            .absolute(inset, 0.)
                            .width(width)
                            .height((44. / self.zoom.factor()) as f32)
                            .show(ui, |ui| {
                                self.show_window_drag_region(ui, false);
                            });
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
                column()
                    .width_full()
                    .height_full()
                    .padding_left(VAULT_EDGE_INSET)
                    .padding_right(VAULT_EDGE_INSET)
                    .padding_bottom(VAULT_EDGE_INSET)
                    .padding_top(4.)
                    .gap(4.)
                    .show(ui, |ui| {
                        self.show_vault_header(ui, header_height, viewport_width, narrow, single);
                        row()
                            .position(plico::Position::Relative)
                            .width_full()
                            .height(0.)
                            .grow(1.)
                            .show(ui, |ui| {
                                if narrow && self.compact_sidebar {
                                    self.show_sidebar(
                                        ui,
                                        (viewport_width - 16.).max(1.),
                                        true,
                                        false,
                                        false,
                                        1.,
                                    );
                                } else {
                                    if !narrow {
                                        let target = if self.sidebar { 1. } else { 0. };
                                        let visibility = ui.animate_to_keyed(
                                            "vault.sidebar.visibility",
                                            target,
                                            // Match MyGO's sidebar cadence. With the same cubic
                                            // ease-out curve, 180 ms front-loads about 70% of the
                                            // travel into the first 60 ms and looks like a jump.
                                            Animation::tween(
                                                std::time::Duration::from_millis(250),
                                                Easing::EaseOut,
                                            ),
                                        );
                                        if visibility > f32::EPSILON {
                                            // Animate the participating width and slide a fixed-width
                                            // panel through its clipped viewport. Plico owns
                                            // retargeting, frame scheduling and the reduced-motion
                                            // policy.
                                            let full_extent = navigation_width + 8.;
                                            let extent = full_extent * visibility;
                                            column()
                                                .key("vault-sidebar-slot")
                                                .position(plico::Position::Relative)
                                                .width(extent)
                                                .height_full()
                                                .shrink(0.)
                                                .clip(true)
                                                .show(ui, |ui| {
                                                    column()
                                                        .position(plico::Position::Relative)
                                                        .width(full_extent)
                                                        .height_full()
                                                        .shrink(0.)
                                                        .translate(extent - full_extent, 0.)
                                                        .show(ui, |ui| {
                                                            self.show_sidebar(
                                                                ui,
                                                                navigation_width,
                                                                self.sidebar,
                                                                false,
                                                                false,
                                                                1.,
                                                            );
                                                        });
                                                });
                                        }
                                    }
                                    self.show_vault_content(ui, &visible, layout);
                                }
                            });
                    });
                if !self.settings_open && self.editor.is_none() {
                    self.show_vault_footer(ui);
                    if self.sync_progress_open && !self.login_progress.steps.is_empty() {
                        self.show_sync_progress_float(ui);
                    }
                }
                self.show_notifications_panel(ui, header_height);
                if self.show_settings_modal(ui) {
                    self.settings_open = false;
                }
                self.show_pin_setup(ui);
                self.show_biometric_confirmation(ui);
                self.show_item_confirmation(ui);
                let mut palette_state = std::mem::take(&mut self.palette_modal_open);
                self.show_palette(ui, &mut palette_state);
                self.palette_modal_open = palette_state;
                self.show_accounts_modal(ui);
                self.show_transfer_modal(ui);
                self.show_move_dialog(ui);
                self.show_folder_manager(ui);
                self.show_confirm_modal(ui);
                self.show_bulk_confirmation(ui);
                self.show_ssh_approval(ui);
                self.show_auth_request(ui);
                self.show_browser_approval(ui);
                if self.custom_titlebar {
                    self.show_window_controls(ui);
                }
            });
    }

    #[component]
    fn show_vault_header(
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
                if viewport_width >= 1000. {
                    let pill = 340.;
                    let x = (viewport_width * 0.5 - pill * 0.5 - 8.).max(120.);
                    let y = (header_height - 28.) * 0.5;
                    if button_base(ui.msg("Search or run a command"))
                        .absolute(x, y)
                        .width(pill)
                        .height(28.)
                        .padding_left(10.)
                        .padding_right(6.)
                        .gap(8.)
                        .radius(RADIUS)
                        .border(1., EDGE)
                        .background(Color::Panel)
                        .hover_background(Color::Control)
                        .justify(Justify::Start)
                        .align(Align::Center)
                        .show_children(ui, |ui| {
                            glyph(ui, "search", 15., MUTED);
                            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                text(ui.msg("Search or run a command"))
                                    .font_size(13.5)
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
                                .align(Align::Center)
                                .justify(Justify::Center)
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
                    if button(ui.msg("Notifications"))
                        .width(32.)
                        .height(28.)
                        .radius(RADIUS)
                        .border(0., EDGE)
                        .align(Align::Center)
                        .justify(Justify::Center)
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
            });
    }

    #[component]
    fn show_vault_content(&mut self, ui: &mut Ui, visible: &[Item], layout: VaultContentLayout) {
        let VaultContentLayout {
            hide_list,
            hide_detail,
            single,
            narrow,
            viewport_width,
            list_width,
            compact,
        } = layout;
        let presented_id = self
            .details
            .as_ref()
            .map(|details| details.id.as_str())
            .filter(|id| self.items.iter().any(|item| item.id == *id))
            .unwrap_or(self.selected.as_str())
            .to_owned();
        let active_pane = if self.editor.is_some() {
            ActivePane::Editor
        } else if self.router.show(Page::Health) {
            ActivePane::Health
        } else if self.router.show(Page::Send) {
            ActivePane::Send
        } else if self.router.show(Page::Totp) {
            ActivePane::Totp
        } else if self.router.show(Page::Generator) {
            ActivePane::Generator
        } else {
            ActivePane::Vault
        };
        let detail_mode = active_pane == ActivePane::Vault && !visible.is_empty();
        let detail_key = crate::model::business_key(&presented_id);
        let list_width = if single {
            (viewport_width - 16.).max(1.)
        } else if narrow {
            300.
        } else {
            list_width
        };
        let list_extent = list_width + if hide_detail { 0. } else { 8. };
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
        let now = ui.now();
        let viewport = ui.viewport_size();
        let target_opacities = ActivePane::PAINT_ORDER.map(|pane| f32::from(pane == active_pane));
        let page_opacities = ui.local(
            || {
                (
                    viewport,
                    active_pane,
                    target_opacities.map(|opacity| plico::ValueChannel::new(opacity, now)),
                )
            },
            |(previous_viewport, previous_pane, channels), ui| {
                let resized = std::mem::replace(previous_viewport, viewport) != viewport;
                let switched = std::mem::replace(previous_pane, active_pane) != active_pane;
                // A simultaneous resize already moves the panes. Skip starting a
                // crossfade that would rasterize both pages at the new size.
                let reduced = ui.display_preferences().reduce_motion || (resized && switched);
                std::array::from_fn::<_, { ActivePane::PAINT_ORDER.len() }, _>(|index| {
                    let pane = ActivePane::PAINT_ORDER[index];
                    let editor_closed = pane == ActivePane::Editor && self.editor.is_none();
                    // Fade the old labels out sooner so they do not compete
                    // with the incoming content while both panes overlap.
                    let duration = if pane == active_pane { 180 } else { 100 };
                    let animation = plico::Animation::tween(
                        std::time::Duration::from_millis(duration),
                        Easing::EaseOut,
                    );
                    let (opacity, moving) = channels[index].sample(
                        now,
                        target_opacities[index],
                        animation,
                        reduced || editor_closed,
                    );
                    if moving {
                        ui.request_animation_frame();
                    }
                    opacity
                })
            },
        );
        column()
            .key("vault-content-slot")
            .width(0.)
            .grow(1.)
            .min_width(0.)
            .height_full()
            .gap(0.)
            .show(ui, |ui| {
                if self.bulk_mode && !self.settings_open {
                    self.show_bulk_toolbar(ui, visible);
                }
                row()
                    .position(plico::Position::Relative)
                    .width_full()
                    .height(0.)
                    .grow(1.)
                    .gap(0.)
                    .show(ui, |ui| {
                        let list_target = if hide_list { 0. } else { 1. };
                        let list_visibility = if single {
                            list_target
                        } else {
                            ui.animate_to_keyed(
                                "vault.list.visibility",
                                list_target,
                                plico::Animation::tween(
                                    std::time::Duration::from_millis(220),
                                    Easing::EaseOut,
                                ),
                            )
                        };
                        if list_visibility > f32::EPSILON {
                            let gap = list_extent - list_width;
                            let extent = list_extent * list_visibility;
                            column()
                                .key("vault-list-slot")
                                .absolute(0., 0.)
                                .width(extent)
                                .height_full()
                                .shrink(0.)
                                .clip(true)
                                .disabled(hide_list)
                                .show(ui, |ui| {
                                    row()
                                        .position(plico::Position::Relative)
                                        .width(list_extent)
                                        .height_full()
                                        .shrink(0.)
                                        .padding_right(gap)
                                        .translate(extent - list_extent, 0.)
                                        .show(ui, |ui| {
                                            self.show_item_list(
                                                ui,
                                                visible,
                                                list_width,
                                                hide_detail,
                                            );
                                        });
                                });
                        }
                        if !hide_detail {
                            column()
                                .key("vault-pane-stage")
                                .position(plico::Position::Relative)
                                .width_full()
                                .height_full()
                                .clip(true)
                                .show(ui, |ui| {
                                    for (pane, opacity) in
                                        ActivePane::PAINT_ORDER.into_iter().zip(page_opacities)
                                    {
                                        let active = pane == active_pane;
                                        if !active && opacity <= f32::EPSILON {
                                            continue;
                                        }
                                        let list_inset = if !single
                                            && matches!(
                                                pane,
                                                ActivePane::Vault | ActivePane::Editor
                                            ) {
                                            list_extent
                                        } else {
                                            0.
                                        };
                                        let pane_key = plico_tree::Key::of((
                                            pane,
                                            (pane == ActivePane::Vault).then_some((
                                                self.filter.as_str(),
                                                (!visible.is_empty()).then_some(detail_key),
                                            )),
                                        ));
                                        column()
                                            .key(pane)
                                            .absolute(0., 0.)
                                            .width_full()
                                            .height_full()
                                            // Keep each page in its final geometry so the fade can
                                            // composite the same raster. The list animates separately.
                                            .padding_left(list_inset)
                                            .opacity(opacity)
                                            .disabled(!active)
                                            .show(ui, |ui| {
                                                self.show_active_pane(
                                                    ui,
                                                    pane,
                                                    visible,
                                                    &presented_id,
                                                    pane_key,
                                                    detail_key,
                                                    detail_progress,
                                                    compact,
                                                    active,
                                                );
                                            });
                                    }
                                });
                        }
                    });
            });
    }

    #[component]
    #[allow(clippy::too_many_arguments)]
    fn show_active_pane(
        &mut self,
        ui: &mut Ui,
        pane: ActivePane,
        visible: &[Item],
        presented_id: &str,
        pane_key: plico_tree::Key,
        detail_key: u64,
        detail_progress: f32,
        compact: bool,
        show_feedback: bool,
    ) {
        let content = |ui: &mut Ui<'_>| {
            match pane {
                ActivePane::Editor => self.show_editor(ui),
                ActivePane::Health => self.show_health(ui),
                ActivePane::Send => self.show_sends(ui),
                ActivePane::Totp => self.show_totp(ui),
                ActivePane::Generator => self.show_generator(ui),
                ActivePane::Vault => {
                    if self.items.is_empty() {
                        column()
                            .width_full()
                            .height_full()
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .padding_x(16.)
                            .padding_bottom(60.)
                            .show(ui, |ui| {
                                surface()
                                    .width_full()
                                    .max_width(420.)
                                    .padding(28.)
                                    .gap(12.)
                                    .align(Align::Center)
                                    .show(ui, |ui| {
                                        self.show_empty_vault(ui);
                                    });
                            });
                    } else if !visible.is_empty()
                        && let Some(item) =
                            self.items.iter().find(|i| i.id == presented_id).cloned()
                    {
                        column()
                            .key(detail_key)
                            .width_full()
                            .gap(12.)
                            .opacity(0.94 + 0.06 * detail_progress)
                            .show(ui, |ui| {
                                self.show_detail(ui, &item, compact);
                            });
                    } else {
                        column()
                            .width_full()
                            .height_full()
                            .radius(RADIUS)
                            .border(1., EDGE)
                            .background(Color::Panel)
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .padding(28.)
                            .gap(10.)
                            .show(ui, |ui| {
                                column()
                                    .width(44.)
                                    .height(44.)
                                    .radius(22.)
                                    .background(Color::Control)
                                    .border(1., EDGE)
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .show(ui, |ui| {
                                        glyph(ui, "search", 18., MUTED);
                                    });
                                text(ui.msg("No item selected"))
                                    .font_size(14.)
                                    .weight(600)
                                    .color(INK)
                                    .show(ui);
                                text(ui.msg("Adjust your search or choose another category to inspect an item."))
                                    .font_size(12.)
                                    .color(MUTED)
                                    .show(ui);
                            });
                    }
                }
            }
            if show_feedback {
                if copyable_error(ui, &self.error) {
                    self.commands
                        .push(HostCommand::CopyError(self.error.clone()));
                }
                if !self.notice.is_empty() {
                    text(ui.msg(&self.notice))
                        .font_size(13.)
                        .color(MUTED)
                        .show(ui);
                }
            }
        };
        if pane == ActivePane::Editor {
            column()
                .key(pane_key)
                .width_full()
                .height_full()
                .gap(12.)
                .show(ui, content);
        } else {
            scroll()
                .key(pane_key)
                .width_full()
                .height_full()
                .padding_bottom(56.)
                .gap(12.)
                .show(ui, content);
        }
    }

    #[component]
    fn show_window_controls(&mut self, ui: &mut Ui) {
        use plico_renderer::WindowCommand;
        // Window chrome stays at OS point size regardless of content zoom.
        let unit = (1. / self.zoom.factor()) as f32;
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
                        if button_base(ui.msg(label))
                            .width(20. * unit)
                            .min_width(20. * unit)
                            .height(24. * unit)
                            .padding(0.)
                            .border(0., EDGE)
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .show_children(ui, |ui| {
                                column()
                                    .width(12. * unit)
                                    .height(12. * unit)
                                    .radius(6. * unit)
                                    .corner_smoothing(0.)
                                    .background(Color::Literal(color))
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .show(ui, |ui| {
                                        glyph(ui, name, 8. * unit, Color::Literal(ink));
                                    });
                            })
                            .response
                            .clicked()
                        {
                            self.commands.push(HostCommand::Window(command));
                        }
                    });
                }
            });
    }

    #[component]
    fn show_window_drag_region(&mut self, ui: &mut Ui, title: bool) {
        if !self.custom_titlebar {
            text("Plicowarden").weight(700).color(INK).show(ui);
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
                            .weight(700)
                            .color(INK)
                            .ellipsis(true)
                            .show(ui);
                    });
                }
            });
    }

    /// Triwarden keeps Sync and Lock in a floating capsule at the window's
    /// lower right, clear of the scrolling detail column.
    #[component]
    fn show_vault_footer(&mut self, ui: &mut Ui) {
        row()
            .absolute_bottom_right(VAULT_EDGE_INSET, 14.)
            .height(34.)
            .padding_x(6.)
            .gap(4.)
            .radius(17.)
            .corner_smoothing(1.)
            .background(Color::Panel)
            .border(1., EDGE)
            .elevation(Elevation {
                contact: Some(BoxShadow {
                    offset_x: 0.,
                    offset_y: 4.,
                    blur: 14.,
                    spread: -1.,
                    color: Color::Literal(0x0f172a),
                    opacity: 0.14,
                }),
                ambient: None,
            })
            .align(Align::Center)
            .show(ui, |ui| {
                let syncing = self.login_progress.steps.iter().any(|step| {
                    matches!(
                        step.state,
                        crate::login_progress::StepState::Loading
                            | crate::login_progress::StepState::Waiting
                    )
                });
                let sync_clicked = button_base(ui.msg("Sync"))
                    .width(26.)
                    .height(26.)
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
                    self.sync_progress_open = !self.sync_progress_open;
                    if !syncing {
                        self.request(Request::Sync);
                    }
                }
                vertical_divider(ui, 14.);
                if footer_tool(ui, "lock", "Lock vault", false) {
                    self.lock();
                }
            });
    }

    /// The sync progress card floats above the footer; it never takes part in
    /// the vault's layout, so entering the vault leaves no reserved block.
    #[component]
    fn show_sync_progress_float(&mut self, ui: &mut Ui) {
        let mut close = false;
        scroll()
            .absolute_bottom_right(VAULT_EDGE_INSET, 54.)
            .width(330.)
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
                            .width(24.)
                            .height(24.)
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
