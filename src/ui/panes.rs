use super::*;
// Start on the first frame presenting the new item, even after an idle
// interval. Never mount two copies of a credential pane for a crossfade.
#[rustfmt::skip]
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
            if ui.display_preferences().reduce_motion || ui.now().saturating_sub(start) >= duration {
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

struct PaneFrame<'a> {
    pane: ActivePane,
    visible: &'a VisibleItems,
    presented_id: &'a str,
    pane_key: plico_tree::Key,
    detail_key: u64,
    detail_motion: Option<(Animated, Animated)>,
    compact: bool,
    show_feedback: bool,
}

#[rustfmt::skip]
#[component]
fn page_opacities(ui: &mut Ui, active_pane: ActivePane) -> [f32; ActivePane::PAINT_ORDER.len()] {
    let now = ui.now();
    let viewport = ui.viewport_size();
    let target_opacities = ActivePane::PAINT_ORDER.map(|pane| f32::from(pane == active_pane));
    ui.local(
        || {
            (
                viewport,
                active_pane,
                target_opacities.map(plico::ValueChannel::new),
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
                let editor_closed = pane == ActivePane::Editor && active_pane != ActivePane::Editor;
                // Fade the old labels out sooner so they do not compete
                // with the incoming content while both panes overlap.
                let duration = if pane == active_pane { 180 } else { 100 };
                let animation = plico::Animation::tween(std::time::Duration::from_millis(duration), Easing::EaseOut);
                let (opacity, moving) = channels[index].sample(now, target_opacities[index], animation,
                    reduced || editor_closed);
                if moving {
                    ui.request_animation_frame();
                }
                opacity
            })
        },
    )
}

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_vault_content(
        &mut self,
        ui: &mut Ui,
        visible: &VisibleItems,
        layout: VaultContentLayout,
    ) {
        let VaultContentLayout {
            hide_list: _,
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
        } else if self.router.show(Page::Generator) { ActivePane::Generator } else { ActivePane::Vault };
        let list_width = if single {
            viewport_width.max(1.)
        } else if narrow { 300. } else { list_width };


        let opacities = page_opacities(ui, active_pane);
        column().key("vault-content-slot").background(vault_style::canvas(ui)).width(0.).grow(1.).min_width(0.).height_full()
            .gap(0.).show(ui, |ui| {
                if self.session.bulk.mode {
                    self.show_bulk_toolbar(ui, visible);
                }
                row().position(plico::Position::Relative).width_full().height(0.).grow(1.).gap(0.).show(ui, |ui| {
                    let prefs = ui.display_preferences();
                    if !prefs.high_contrast && !prefs.reduce_transparency {
                        effects::sidebar_wash(ui, if ui.theme().is_dark() { 8 } else { 4 });
                    }
                    self.show_sliding_list(ui, visible, layout, list_width);
                    if !hide_detail {
                        let inset = if single { 0. } else { list_width };
                        column().size_full().show(ui, |ui| {
                            self.show_pane_stack(ui, visible, active_pane, opacities, inset, compact);
                            if !narrow && self.session.editor.is_none() {
                                row().width_full().shrink(0.).justify(Justify::End).padding_right(16.).padding_y(4.)
                                    .show(ui, |ui| self.show_vault_actions(ui));
                            }
                        });
                    }
                });
            });
    }

    #[rustfmt::skip]
    #[component]
    fn show_sliding_list(
        &mut self,
        ui: &mut Ui,
        visible: &VisibleItems,
        layout: VaultContentLayout,
        list_width: f32,
    ) {
        let VaultContentLayout {
            single,
            hide_list,
            hide_detail,
            ..
        } = layout;
        let list_target = if hide_list { 0. } else { 1. };
        let list_visibility = if single {
            list_target
        } else {
            ui.animate_to_keyed("vault.list.visibility", list_target,
                plico::Animation::tween(std::time::Duration::from_millis(220), Easing::EaseOut))
        };
        if list_visibility > f32::EPSILON {
            let extent = list_width * list_visibility;
            column().key("vault-list-slot").absolute(0., 0.).width(extent).height_full().shrink(0.).clip(true)
                .disabled(hide_list).show(ui, |ui| {
                    row().position(plico::Position::Relative).width(list_width).height_full().shrink(0.)
                        .translate(extent - list_width, 0.).show(ui, |ui| {
                            self.show_item_list(ui, visible, list_width, hide_detail);
                        });
                });
        }
    }

    #[rustfmt::skip]
    #[component]
    fn show_pane_stack(
        &mut self,
        ui: &mut Ui,
        visible: &VisibleItems,
        active_pane: ActivePane,
        page_opacities: [f32; ActivePane::PAINT_ORDER.len()],
        list_extent: f32,
        compact: bool,
    ) {
        column().key("vault-pane-stage").position(plico::Position::Relative).width_full().height(0.).grow(1.).clip(true).show(ui, |ui| {
            // A list click can synchronously swap cached details. Resolve the
            // heading, scroll identity and motion together after that click.
            let presented_id = self.session.details.as_ref().map(|details| details.id.as_str())
                .filter(|id| self.session.items.iter().any(|item| item.id == *id))
                .unwrap_or(self.session.selected.as_str()).to_owned();
            let detail_key = crate::model::business_key(&presented_id);
            let detail_motion = detail_enter_motion(ui, detail_key);
            for (pane, opacity) in ActivePane::PAINT_ORDER.into_iter().zip(page_opacities) {
                let active = pane == active_pane;
                if !active && opacity <= f32::EPSILON {
                    continue;
                }
                let list_inset = if matches!(pane, ActivePane::Vault | ActivePane::Editor) {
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
                column().key(pane).absolute(0., 0.).size_full()
                    // Keep each page in its final geometry so the fade can
                    // composite the same raster. The list animates separately.
                    .padding_left(list_inset).opacity(opacity).disabled(!active).show(ui, |ui| {
                        self.show_active_pane(
                            ui,
                            PaneFrame {
                                pane,
                                visible,
                                presented_id: &presented_id,
                                pane_key,
                                detail_key,
                                detail_motion,
                                compact,
                                show_feedback: active,
                            },
                        );
                    });
            }
        });
    }

    #[rustfmt::skip]
    #[component]
    fn show_active_pane(&mut self, ui: &mut Ui, frame: PaneFrame<'_>) {
        let tr = ui.translator();
        let PaneFrame {
            pane,
            visible,
            presented_id,
            pane_key,
            detail_key,
            detail_motion,
            compact,
            show_feedback,
        } = frame;
        let content = |ui: &mut Ui<'_>| {
            match pane {
                ActivePane::Editor => self.show_editor(ui),
                ActivePane::Health => self.show_health(ui),
                ActivePane::Send => self.show_sends(ui),
                ActivePane::Totp => self.show_totp(ui),
                ActivePane::Generator => self.show_generator(ui),
                ActivePane::Vault => {
                    if self.session.items.is_empty() {
                        column().size_full().center().padding_x(16.).padding_bottom(60.).show(ui, |ui| {
                            surface().width_full().max_width(420.).padding(28.).gap(12.)
                                .align(Align::Center).show(ui, |ui| {
                                    self.show_empty_vault(ui);
                                });
                        });
                    } else if !visible.is_empty()
                        && let Some(item) = self.session.items.iter().find(|i| i.id == presented_id).cloned()
                    {
                        let mut content = column().key(detail_key).width_full().gap(12.);
                        if let Some((y, opacity)) = detail_motion {
                            content = content.live_pose(LivePose {
                                y,
                                ..Default::default()
                            }).live_opacity(opacity);
                        }
                        content.show(ui, |ui| self.show_detail(ui, &item, compact));
                    } else {
                        empty_selection(ui);
                    }
                }
            }
            if show_feedback {
                if copyable_error(ui, &self.error) {
                    self.commands.push(HostCommand::CopyError(self.error.clone()));
                }
                if !self.notice.is_empty() {
                    TextRole::Body.text(tr(&self.notice)).color(MUTED).show(ui);
                }
            }
        };
        if pane == ActivePane::Editor {
            column().key(pane_key).size_full().gap(12.).show(ui, content);
        } else {
            let scroller = scroll().key(pane_key).size_full();
            if pane == ActivePane::Vault {
                // Vault details own their inset inside the animated layer.
                scroller.padding_bottom(12.).gap(12.).show(ui, content);
            } else {
                scroller.show(ui, |ui| {
                    vault_style::page(ui, compact).show(ui, content);
                });
            }
        }
    }
}

#[rustfmt::skip]
#[component]
fn empty_selection(ui: &mut Ui) {
    let tr = ui.translator();
    column().size_full().radius(RADIUS).border(1., EDGE).background(Color::Panel).center().padding(28.)
        .gap(10.).show(ui, |ui| {
            column().size(44., 44.).radius(22.).background(Color::Control).border(1., EDGE).center().show(ui, |ui| {
                glyph(ui, "search", 18., MUTED);
            });
            TextRole::Label.text(tr("No item selected")).color(INK).show(ui);
            TextRole::Callout.text(tr(
                "Adjust your search or choose another category to inspect an item.",
            )).color(MUTED).show(ui);
        });
}
