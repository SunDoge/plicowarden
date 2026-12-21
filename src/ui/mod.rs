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
mod toolbar;
mod totp;
mod widgets;

pub(crate) use widgets::*;

use crate::model::{HostCommand, Item, Page, Warden};
use plico_tree::prelude::*;
use plicowarden_sdk::Request;

// Start on the first frame presenting the new item, even after an idle
// interval. Never mount two copies of a credential pane for a crossfade.
#[component]
fn detail_enter_motion(ui: &mut Ui, key: u64) -> Option<(Animated, Animated)> {
    ui.local(
        || (key, None),
        |(previous, started), ui| {
            if std::mem::replace(previous, key) != key {
                *started = Some(ui.now());
            }
            let start = (*started)?;
            let duration = std::time::Duration::from_millis(180);
            if ui.display_preferences().reduce_motion || ui.now().saturating_sub(start) >= duration
            {
                *started = None;
                return None;
            }
            let track = |from, to| {
                let mut value = Animated::new(from);
                value.retarget(start, to, duration, Easing::EaseOut);
                value
            };
            Some((track(5., 0.), track(0.8, 1.)))
        },
    )
}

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
    fn glass_chrome(&self, ui: &Ui) -> bool {
        let prefs = ui.display_preferences();
        !self.opaque_window
            && !prefs.reduce_transparency
            && !prefs.high_contrast
            && !self.router.show(Page::Login)
    }

    fn window_material(&self, ui: &Ui, interactive: bool) -> LiquidGlass {
        LiquidGlass {
            enabled: self.glass_chrome(ui),
            interactive,
            frost: if interactive { 0.35 } else { 0.52 },
            rim: if interactive { 0.5 } else { 0.12 },
            fallback: if interactive {
                Color::Panel
            } else {
                Color::Surface
            },
            ..LiquidGlass::window()
        }
    }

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
        let navigation_width = (viewport_width * 0.18).round().clamp(204., 244.);
        let list_width = (viewport_width * 0.25).round().clamp(280., 360.);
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
            .size_full()
            .background(if self.glass_chrome(ui) {
                ui.theme().with_alpha(Color::Surface, 0.36)
            } else {
                Color::Surface
            })
            .show(ui, |ui| {
                if self.router.show(Page::Login) {
                    self.show_account(ui);
                    self.show_accounts_modal(ui);
                    self.show_flight_recorder_modal(ui);
                    if self.custom_titlebar {
                        let bar = self.header_bar(ui);
                        column().absolute(0., 0.).width_full().show(ui, |ui| {
                            if let Some(command) = bar.show(ui, |ui| {
                                row()
                                    .width_full()
                                    .height((44. / self.zoom.factor()) as f32)
                                    .show(ui, |ui| self.show_window_drag_region(ui, false));
                            }) {
                                self.commands.push(HostCommand::Window(command));
                            }
                        });
                    }
                    return;
                }
                // The custom window controls keep OS point size, so at UI zoom
                // levels below 100% the header must grow in logical units to keep
                // the panes clear of them.
                let header_height = if self.custom_titlebar {
                    46_f32.max(36. / self.zoom.factor() as f32 + 6.)
                } else {
                    44.
                };
                column().size_full().gap(0.).show(ui, |ui| {
                    column()
                        .width_full()
                        .shrink(0.)
                        .position(plico::Position::Relative)
                        .show(ui, |ui| {
                            if self.glass_chrome(ui) {
                                effects::chrome_wash(ui, false);
                            }
                            let bar = self.custom_titlebar.then(|| self.header_bar(ui));
                            plico_ui::toolbar_surface(self.window_material(ui, true)).show(
                                ui,
                                |ui| {
                                    let mut content = |ui: &mut Ui| {
                                        self.show_vault_header(
                                            ui,
                                            header_height,
                                            viewport_width,
                                            narrow,
                                            single,
                                        )
                                    };
                                    if let Some(bar) = bar {
                                        if let Some(command) = bar.show(ui, content) {
                                            self.commands.push(HostCommand::Window(command));
                                        }
                                    } else {
                                        content(ui);
                                    }
                                },
                            );
                        });
                    if ui.display_preferences().high_contrast {
                        hairline_divider(ui);
                    }
                    row()
                        .position(plico::Position::Relative)
                        .width_full()
                        .height(0.)
                        .grow(1.)
                        .show(ui, |ui| {
                            if narrow && self.compact_sidebar {
                                if self.glass_chrome(ui) {
                                    effects::chrome_wash(ui, true);
                                }
                                self.show_sidebar(
                                    ui,
                                    viewport_width.max(1.),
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
                                        let full_extent = navigation_width + 1.;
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
                                                        if self.glass_chrome(ui) {
                                                            effects::chrome_wash(ui, true);
                                                        }
                                                        box_()
                                                            .absolute_right(0., 0.)
                                                            .width(1.)
                                                            .height_full()
                                                            .background(EDGE)
                                                            .show(ui);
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
                if !self.settings_open
                    && self.editor.is_none()
                    && self.sync_progress_open
                    && !self.login_progress.steps.is_empty()
                {
                    self.show_sync_progress_float(ui, header_height);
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
        let list_width = if single {
            viewport_width.max(1.)
        } else if narrow {
            300.
        } else {
            list_width
        };
        let list_extent = list_width + if hide_detail { 0. } else { 1. };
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
            .background(Color::Surface)
            .width(0.)
            .grow(1.)
            .min_width(0.)
            .height_full()
            .gap(0.)
            .show(ui, |ui| {
                if self.bulk_mode {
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
                                        .background(EDGE)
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
                                .size_full()
                                .clip(true)
                                .show(ui, |ui| {
                                    // A list click can synchronously swap cached details. Resolve the
                                    // heading, scroll identity and motion together after that click.
                                    let presented_id = self
                                        .details
                                        .as_ref()
                                        .map(|details| details.id.as_str())
                                        .filter(|id| self.items.iter().any(|item| item.id == *id))
                                        .unwrap_or(self.selected.as_str())
                                        .to_owned();
                                    let detail_key = crate::model::business_key(&presented_id);
                                    let detail_motion = detail_enter_motion(ui, detail_key);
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
                                            .size_full()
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
                                                    detail_motion,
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
        detail_motion: Option<(Animated, Animated)>,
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
                            .size_full()
                            .center()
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
                        let mut content = column().key(detail_key).width_full().gap(12.);
                        if let Some((y, opacity)) = detail_motion {
                            content = content
                                .live_pose(LivePose {
                                    y,
                                    ..Default::default()
                                })
                                .live_opacity(opacity);
                        }
                        content.show(ui, |ui| self.show_detail(ui, &item, compact));
                    } else {
                        column()
                            .size_full()
                            .radius(RADIUS)
                            .border(1., EDGE)
                            .background(Color::Panel)
                            .center()
                            .padding(28.)
                            .gap(10.)
                            .show(ui, |ui| {
                                column()
                                    .size(44., 44.)
                                    .radius(22.)
                                    .background(Color::Control)
                                    .border(1., EDGE)
                                    .center()
                                    .show(ui, |ui| {
                                        glyph(ui, "search", 18., MUTED);
                                    });
                                TextRole::Label.text(ui.msg("No item selected"))
                                    .color(INK)
                                    .show(ui);
                                TextRole::Callout.text(ui.msg("Adjust your search or choose another category to inspect an item."))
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
                    TextRole::Body
                        .text(ui.msg(&self.notice))
                        .color(MUTED)
                        .show(ui);
                }
            }
        };
        if pane == ActivePane::Editor {
            column()
                .key(pane_key)
                .size_full()
                .gap(12.)
                .show(ui, content);
        } else {
            scroll()
                .key(pane_key)
                .size_full()
                .padding_bottom(12.)
                .gap(12.)
                .show(ui, content);
        }
    }
}
