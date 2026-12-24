pub(crate) use crate::i18n::Messages;
mod accounts;
mod detail;
mod editor;
pub(crate) mod effects;
mod generator;
pub(crate) mod health;
mod item_action;
mod list;
mod login;
mod modals;
mod notifications;
mod overlays;
mod palette;

pub(crate) mod radix;
pub(crate) mod sends;
pub(crate) mod settings;
mod sidebar;
mod toolbar;
mod totp;
mod vault_layout;
mod widgets;

pub(crate) use widgets::*;

use crate::model::{HostCommand, Page, Warden};
pub(crate) use list::VisibleItems;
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
    #[component]
    pub fn show_ui(&mut self, ui: &mut Ui) {
        let design = vault_layout::layout();
        ui.provide(design.style, |ui| self.show_layout(ui, design));
    }

    #[component]
    fn show_layout(&mut self, ui: &mut Ui, design: &crate::vault_schema::VaultLayout) {
        self.apply_deferred_snapshot();
        if !self.router.show(Page::Send) {
            self.session.sends.close_editor();
        }
        self.update_local_search();
        let visible = self.visible_items(ui);
        self.session.bulk.selected.retain(|id| {
            visible
                .iter()
                .any(|row| &self.session.items[row.index].id == id)
        });
        if self.session.editor.is_none()
            && !self.busy
            && !visible.is_empty()
            && !visible
                .iter()
                .any(|row| self.session.items[row.index].id == self.session.selected)
        {
            self.select(&self.session.items[visible[0].index].id.clone());
        }
        if self.session.refresh_detail_on_return
            && self.router.show(Page::Vault)
            && !self.busy
            && self.session.editor.is_none()
            && !self.session.selected.is_empty()
        {
            self.request(Request::Details(self.session.selected.clone()));
        }
        column()
            .position(plico::Position::Relative)
            .size_full()
            .background(Color::Surface)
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
                use crate::vault_schema::PaneSet;
                let view = self.workspace(ui);
                let viewport_width = ui.viewport_width();
                let navigation_width = design.navigation.width(viewport_width);
                let list_width = design.list.width(viewport_width);
                let (single, narrow, compact) = (view.single, view.narrow, view.compact);
                let hide_list = matches!(view.panes, PaneSet::Utility | PaneSet::Detail);
                let hide_detail = view.panes == PaneSet::List;
                let layout = VaultContentLayout {
                    hide_list,
                    hide_detail,
                    single,
                    narrow,
                    viewport_width,
                    list_width,
                    compact,
                };
                // The custom window controls keep OS point size, so at UI zoom
                // levels below 100% the header must grow in logical units to keep
                // the panes clear of them.
                let header_height = if self.custom_titlebar {
                    46_f32.max(36. / self.zoom.factor() as f32 + 6.)
                } else {
                    44.
                };
                let extent = if narrow {
                    if self.session.compact_sidebar {
                        viewport_width
                    } else {
                        0.
                    }
                } else {
                    navigation_width
                        * ui.animate_to_keyed(
                            "vault.sidebar.visibility",
                            if self.sidebar { 1. } else { 0. },
                            Animation::tween(
                                std::time::Duration::from_millis(250),
                                Easing::EaseOut,
                            ),
                        )
                };
                column().size_full().gap(0.).show(ui, |ui| {
                    column()
                        .width_full()
                        .shrink(0.)
                        .background(Color::Surface)
                        .show(ui, |ui| {
                            let bar = self.custom_titlebar.then(|| self.header_bar(ui));
                            plico_ui::SurfaceRole::Toolbar.show(ui, |ui| {
                                let mut content = |ui: &mut Ui| {
                                    self.show_vault_header(ui, header_height, viewport_width, &view)
                                };
                                if let Some(bar) = bar {
                                    if let Some(command) = bar.show(ui, content) {
                                        self.commands.push(HostCommand::Window(command));
                                    }
                                } else {
                                    content(ui);
                                }
                            });
                        });
                    hairline_divider(ui);
                    row()
                        .position(plico::Position::Relative)
                        .width_full()
                        .height(0.)
                        .grow(1.)
                        .show(ui, |ui| {
                            // The backdrop and the three panes share the same body bounds.
                            if extent > f32::EPSILON {
                                column()
                                    .absolute(0., 0.)
                                    .width(extent)
                                    .height_full()
                                    .clip(true)
                                    .show(ui, |ui| {
                                        let prefs = ui.display_preferences();
                                        if !prefs.high_contrast && !prefs.reduce_transparency {
                                            effects::sidebar_wash(ui, design.wash);
                                        }
                                        box_()
                                            .absolute_right(0., 0.)
                                            .width(1.)
                                            .height_full()
                                            .background(EDGE)
                                            .show(ui);
                                    });
                            }
                            if narrow && self.session.compact_sidebar {
                                self.show_sidebar(ui, true, design);
                            } else {
                                if !narrow && extent > f32::EPSILON {
                                    column()
                                        .key("vault-sidebar-slot")
                                        .width(extent)
                                        .height_full()
                                        .shrink(0.)
                                        .clip(true)
                                        .show(ui, |ui| {
                                            column()
                                                .width(navigation_width)
                                                .height_full()
                                                .shrink(0.)
                                                .translate(extent - navigation_width, 0.)
                                                .show(ui, |ui| {
                                                    self.show_sidebar(ui, self.sidebar, design)
                                                });
                                        });
                                }
                                self.show_vault_content(ui, &visible, layout);
                            }
                        });
                });
                if !self.settings.open
                    && self.session.editor.is_none()
                    && self.session.sync_progress_open
                    && !self.login.progress.steps.is_empty()
                {
                    self.show_sync_progress_float(ui, header_height);
                }
                if let Some(action) = self.notifications.show(ui, header_height) {
                    self.apply_notification(action);
                }
                if self.show_settings_modal(ui) {
                    self.settings.open = false;
                }
                self.show_pin_setup(ui);
                self.show_biometric_confirmation(ui);
                self.show_item_confirmation(ui);
                if let Some(selection) = self.session.palette.show(
                    ui,
                    palette::Props {
                        commands: &design.commands,
                        items: &self.session.items,
                        show_item_id: self.session.show_item_id,
                    },
                ) {
                    self.apply_palette(selection, ui.viewport_width() < 640.);
                }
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
    fn show_vault_content(
        &mut self,
        ui: &mut Ui,
        visible: &VisibleItems,
        layout: VaultContentLayout,
    ) {
        let VaultContentLayout {
            hide_list,
            hide_detail,
            single,
            narrow,
            viewport_width,
            list_width,
            compact,
        } = layout;
        let active_pane = if self.session.editor.is_some() {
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
                    let editor_closed = pane == ActivePane::Editor && self.session.editor.is_none();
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
                if self.session.bulk.mode {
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
                                        .session
                                        .details
                                        .as_ref()
                                        .map(|details| details.id.as_str())
                                        .filter(|id| {
                                            self.session.items.iter().any(|item| item.id == *id)
                                        })
                                        .unwrap_or(self.session.selected.as_str())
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
                                                self.session.filter.as_str(),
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
        visible: &VisibleItems,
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
                    if self.session.items.is_empty() {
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
                        && let Some(item) = self
                            .session
                            .items
                            .iter()
                            .find(|i| i.id == presented_id)
                            .cloned()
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
            let scroller = scroll().key(pane_key).size_full();
            if pane == ActivePane::Vault {
                // Vault details own their inset inside the animated layer.
                scroller.padding_bottom(12.).gap(12.).show(ui, content);
            } else {
                scroller.show(ui, |ui| {
                    radix::page(ui, compact).show(ui, content);
                });
            }
        }
    }
}
