mod controls;
use super::*;
use crate::{icons, model::Warden};
use plico_tree::prelude::*;

impl Warden {
    #[component]
    pub(super) fn show_generator(&mut self, ui: &mut Ui) {
        if self.session.generated.is_empty() && self.session.generator_error.is_none() {
            self.generate();
        }
        let (generate_label, copy_label, value_label) = match self.generator_mode {
            crate::generator::Mode::Password => (
                "Generate password",
                "Copy generated password",
                "Generated password",
            ),
            crate::generator::Mode::Passphrase => (
                "Generate passphrase",
                "Copy generated value",
                "Generated passphrase",
            ),
            crate::generator::Mode::Username => (
                "Generate username",
                "Copy generated value",
                "Generated username",
            ),
        };
        radix::card(ui)
            .gap(18.)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .gap(14.)
                    .wrap(true)
                    .show(ui, |ui| {
                        row()
                            .width(0.)
                            .grow(1.)
                            .min_width(220.)
                            .align(Align::Center)
                            .gap(12.)
                            .show(ui, |ui| {
                                column()
                                    .size(40., 40.)
                                    .shrink(0.)
                                    .radius(10.)
                                    .corner_smoothing(1.)
                                    .background(Color::Literal(0xf3e8ff))
                                    .border(1., Color::Literal(0xe9d5ff))
                                    .center()
                                    .show(ui, |ui| {
                                        glyph(ui, "sliders", 20., Color::Literal(0x7c3aed));
                                    });
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(2.)
                                    .show(ui, |ui| {
                                        TextRole::Title1.emphasized().text(ui.msg("Generator"))
                                            .color(INK)
                                            .show(ui);
                                        TextRole::Callout.text(ui.msg("Generated on this device using the operating system’s cryptographic random source."))
                                            .color(MUTED)
                                            .show(ui);
                                    });
                            });
                        row()
                            .gap(2.)
                            .padding(3.)
                            .radius(RADIUS)
                            .background(Color::Control)
                            .border(1., EDGE)
                            .wrap(true)
                            .show(ui, |ui| {
                                for (label, mode) in [
                                    ("Password", crate::generator::Mode::Password),
                                    ("Passphrase", crate::generator::Mode::Passphrase),
                                    ("Username", crate::generator::Mode::Username),
                                ] {
                                    ui.keyed(label, |ui| {
                                        if choice(ui.msg(label), &mut self.generator_mode, mode).show(ui) {
                                            ui.request_rebuild();
                                            self.session.generated.clear();
                                            self.session.generator_error = None;
                                        }
                                    });
                                }
                            });
                    });
                hairline_divider(ui);
                let bits = if self.session.generated.is_empty() {
                    0.
                } else {
                    match self.generator_mode {
                        crate::generator::Mode::Password => {
                            effects::password_entropy_bits(self.session.generated.as_str())
                        }
                        crate::generator::Mode::Passphrase => {
                            (self.word_count.round() as f32) * 12.92
                        }
                        crate::generator::Mode::Username => 38.,
                    }
                };
                inset_card()
                    .position(plico::Position::Relative)
                    .clip(true)
                    .padding(18.)
                    .gap(12.)
                    .show(ui, |ui| {
                        if !self.session.generated.is_empty() {
                            effects::entropy_forge_backdrop(ui, bits, self.session.generated.as_str());
                        }
                        TextRole::Subheadline.text(ui.msg(value_label)).weight(600)
                            .color(MUTED)
                            .show(ui);
                        if let Some(error) = &self.session.generator_error {
                            text(ui.msg(&error.to_string())).color(Color::Danger).show(ui);
                        } else if self.session.generated.is_empty() {
                            TextRole::Title3.text(ui.msg("Generate a value to see it here."))
                                .color(MUTED)
                                .show(ui);
                        } else {
                            let displayed =
                                effects::cipher_scramble(ui, self.session.generated.as_str(), true);
                            TextRole::Title1.emphasized().text(&displayed)
                                .font_family("monospace")
                                .color(INK)
                                .show(ui);
                            if self.generator_mode != crate::generator::Mode::Username {
                                let (strength_label, _) = effects::strength_meta(bits);
                                effects::strength_meter(ui, bits, strength_label);
                            }
                        }
                    row()
                        .width_full()
                        .gap(10.)
                        .align(Align::Center)
                        .wrap(true)
                        .padding_top(2.)
                        .show(ui, |ui| {
                            if button(ui.msg(generate_label))
                                .icon(icons::get("sync"))
                                .height(34.)
                                .primary()
                                .show(ui)
                                .clicked()
                            {
                                self.generate();
                                ui.request_rebuild();
                            }
                            let copied = effects::is_copied(
                                ui,
                                self.session.copied_feedback.as_ref(),
                                "generator",
                            );
                            if button(if copied { ui.msg("Copied") } else { ui.msg(copy_label) })
                                .icon(icons::get(if copied { "check" } else { "copy" }))
                                .aria_label(ui.msg(copy_label))
                                .height(34.)
                                .radius(RADIUS)
                                .background(if copied {
                                    Color::Literal(0xdcfce7)
                                } else {
                                    Color::Panel
                                })
                                .border(
                                    1.,
                                    if copied {
                                        Color::Literal(0x86efac)
                                    } else {
                                        EDGE
                                    },
                                )
                                .disabled(self.session.generated.is_empty() || self.busy)
                                .show(ui)
                                .clicked()
                            {
                                self.mark_copied("generator");
                                self.copy_text(self.session.generated.clone());
                            }
                        });
                });
                row()
                    .width_full()
                    .gap(14.)
                    .align(Align::Stretch)
                    .wrap(true)
                    .show(ui, |ui| {
                        inset_card()
                            .width(0.)
                            .grow(1.)
                            .min_width(260.)
                            .min_height(match self.generator_mode {
                                crate::generator::Mode::Password if !self.generator_options.use_rules => 246. + 74. * (u8::from(self.symbols)+u8::from(self.generator_options.numbers)) as f32,
                                crate::generator::Mode::Passphrase => 322.,
                                _ => 180.,
                            })
                            .padding(16.)
                            .gap(12.)
                            .show(ui, |ui| {
                                TextRole::Callout.text(ui.msg("Options")).weight(650)
                                    .color(INK)
                                    .show(ui);
                                self.generator_controls(ui);
                            });
                        if !self.session.history.is_empty() {
                            scroll()
                                .background(Color::Control)
                                .radius(RADIUS)
                                .border(1., EDGE)
                                .width(320.)
                                .shrink(0.)
                                .max_height(260.)
                                .padding(16.)
                                .gap(8.)
                                .show(ui, |ui| {
                                    TextRole::Callout.text(ui.msg("History")).weight(650)
                                        .color(INK)
                                        .show(ui);
                                    let history: Vec<_> = self.session.history.iter().cloned().collect();
                                    for (index, value) in history.iter().enumerate() {
                                        ui.keyed(index as u64, |ui| {
                                            row()
                                                .width_full()
                                                .align(Align::Center)
                                                .gap(6.)
                                                .padding_x(8.)
                                                .padding_y(4.)
                                                .radius(6.)
                                                .background(Color::Panel)
                                                .border(1., EDGE)
                                                .show(ui, |ui| {
                                                    column()
                                                        .width(0.)
                                                        .grow(1.)
                                                        .min_width(0.)
                                                        .show(ui, |ui| {
                                                            TextRole::Callout.text(value.as_str())
                                                                .font_family("monospace")
                                                                .ellipsis(true)
                                                                .show(ui);
                                                        });
                                                    if tool(
                                                        ui,
                                                        "copy",
                                                        "Copy history value",
                                                        self.busy,
                                                    ) {
                                                        self.copy_text(value.clone());
                                                    }
                                                });
                                        });
                                    }
                                });
                        }
                    });
                TextRole::Subheadline.text(ui.msg("Recent generated values stay in memory until you lock or close the app."))
                    .color(MUTED)
                    .show(ui);
            });
    }
}
