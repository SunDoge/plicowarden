use super::*;
use crate::appearance::ThemeMode;

impl Warden {
    #[component]
    pub(super) fn theme_picker(
        &mut self,
        ui: &mut Ui,
        label: &str,
        height: f32,
        gap: f32,
        radius: f32,
    ) {
        column().width_full().shrink(0.).gap(8.).show(ui, |ui| {
            TextRole::Label.text(label).show(ui);
            row().width_full().gap(gap).show(ui, |ui| {
                for (mode, name) in [
                    (ThemeMode::System, "System"),
                    (ThemeMode::Light, "Light"),
                    (ThemeMode::Dark, "Dark"),
                ] {
                    let selected = self.appearance.theme == mode;
                    let label = ui.msg(name);
                    let edge = if selected { Color::Accent } else { EDGE };
                    let stroke = if selected { 2. } else { 1. };
                    let response = button_base(label)
                        .key(mode)
                        .selected(selected)
                        .width(0.)
                        .min_width(0.)
                        .grow(1.)
                        .radius(radius)
                        .border(stroke, edge)
                        .padding(6. - stroke)
                        .hover_background(Color::Surface)
                        .show_children(ui, |ui| {
                            column()
                                .width_full()
                                .gap(6.)
                                .align(Align::Center)
                                .show(ui, |ui| {
                                    preview(ui, mode, height, (radius - 6.).max(0.));
                                    row()
                                        .align(Align::Center)
                                        .gap(4.)
                                        .height(20.)
                                        .show(ui, |ui| {
                                            if selected {
                                                glyph(ui, "check", 14., Color::Accent);
                                            }
                                            TextRole::Label
                                                .text(label)
                                                .semantic_hidden()
                                                .color(if selected { Color::Accent } else { INK })
                                                .show(ui);
                                        });
                                });
                        });
                    if response.response.clicked() && !selected {
                        self.appearance.theme = mode;
                        ui.request_rebuild();
                    }
                }
            });
        });
    }
}

// Resolve each pane independently so System can show both desktop palettes.
#[component]
fn preview(ui: &mut Ui, mode: ThemeMode, height: f32, radius: f32) {
    let left = radix::theme(mode.is_dark(false));
    let right = radix::theme(mode.is_dark(true));
    let inner_radius = (radius - 1.).max(0.);
    row()
        .width_full()
        .height(height)
        .background(Color::Literal(right.panel))
        .radius(radius)
        .clip(true)
        .border(1., Color::Literal(right.border))
        .show(ui, |ui| {
            column()
                .width_percent(35.)
                .height_full()
                .position(plico::Position::Relative)
                .radius(inner_radius)
                .background(Color::Literal(left.surface))
                .padding(6.)
                .gap(5.)
                .justify(Justify::Center)
                .show(ui, |ui| {
                    // Flex clips to a rectangle. Round the outside corners on the
                    // pane itself and fill just the two corners at the center seam.
                    column()
                        .absolute_right(0., 0.)
                        .width(inner_radius)
                        .height_full()
                        .background(Color::Literal(left.surface))
                        .show(ui, |_| {});
                    for i in 0..4 {
                        row()
                            .key(i)
                            .width_full()
                            .height(7.)
                            .radius(3.)
                            .background(Color::Literal(if i == 1 {
                                left.accent
                            } else {
                                left.border
                            }))
                            .show(ui, |_| {});
                    }
                });
            column()
                .width(0.)
                .grow(1.)
                .height_full()
                .padding(8.)
                .gap(6.)
                .justify(Justify::Center)
                .show(ui, |ui| {
                    row()
                        .width_percent(55.)
                        .height(5.)
                        .radius(2.5)
                        .background(Color::Literal(right.foreground))
                        .show(ui, |_| {});
                    for i in 0..2 {
                        row()
                            .key(i)
                            .width_full()
                            .align(Align::Center)
                            .gap(5.)
                            .show(ui, |ui| {
                                column()
                                    .size(12., 12.)
                                    .radius(4.)
                                    .background(Color::Literal(if i == 0 {
                                        right.selection
                                    } else {
                                        right.border
                                    }))
                                    .show(ui, |_| {});
                                column().width(0.).grow(1.).gap(3.).show(ui, |ui| {
                                    row()
                                        .width_percent(if i == 0 { 72. } else { 48. })
                                        .height(3.)
                                        .radius(1.5)
                                        .background(Color::Literal(right.muted))
                                        .show(ui, |_| {});
                                    row()
                                        .width_full()
                                        .height(3.)
                                        .radius(1.5)
                                        .background(Color::Literal(right.border))
                                        .show(ui, |_| {});
                                });
                            });
                    }
                });
        });
}
