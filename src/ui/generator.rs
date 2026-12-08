use super::*;
use crate::{icons, model::Warden};
use plico_tree::prelude::*;

impl Warden {
    #[component]
    pub(super) fn show_generator(&mut self, ui: &mut Ui) {
        if self.generated.is_empty() {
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
        surface()
            .padding_x(24.)
            .padding_y(20.)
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
                                    .width(40.)
                                    .height(40.)
                                    .shrink(0.)
                                    .radius(10.)
                                    .corner_smoothing(1.)
                                    .background(Color::Literal(0xf3e8ff))
                                    .border(1., Color::Literal(0xe9d5ff))
                                    .align(Align::Center)
                                    .justify(Justify::Center)
                                    .show(ui, |ui| {
                                        glyph(ui, "sliders", 20., Color::Literal(0x7c3aed));
                                    });
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(2.)
                                    .show(ui, |ui| {
                                        text("Generator")
                                            .font_size(20.)
                                            .weight(700)
                                            .color(INK)
                                            .show(ui);
                                        text("Generated on this device using the operating system’s cryptographic random source.")
                                            .font_size(12.)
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
                                        if choice(label, &mut self.generator_mode, mode).show(ui) {
                                            ui.request_rebuild();
                                            self.generated.clear();
                                        }
                                    });
                                }
                            });
                    });
                hairline_divider(ui);
                let bits = if self.generated.is_empty() {
                    0.
                } else {
                    match self.generator_mode {
                        crate::generator::Mode::Password => {
                            effects::password_entropy_bits(self.generated.as_str())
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
                        if !self.generated.is_empty() {
                            effects::entropy_forge_backdrop(ui, bits, self.generated.as_str());
                        }
                        text(value_label)
                            .font_size(11.)
                            .weight(600)
                            .color(MUTED)
                            .show(ui);
                        if self.generated.is_empty() {
                            text("Generate a value to see it here.")
                                .font_size(16.)
                                .color(MUTED)
                                .show(ui);
                        } else {
                            let displayed =
                                effects::cipher_scramble(ui, self.generated.as_str(), true);
                            text(&displayed)
                                .font_size(22.)
                                .weight(650)
                                .font_family("monospace")
                                .color(INK)
                                .show(ui);
                            let (strength_label, _) = effects::strength_meta(bits);
                            effects::strength_meter(ui, bits, strength_label);
                        }
                    row()
                        .width_full()
                        .gap(10.)
                        .align(Align::Center)
                        .wrap(true)
                        .padding_top(2.)
                        .show(ui, |ui| {
                            if button(generate_label)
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
                                self.copied_feedback.as_ref(),
                                "generator",
                            );
                            if button(if copied { "Copied" } else { copy_label })
                                .icon(icons::get(if copied { "check" } else { "copy" }))
                                .aria_label(copy_label)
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
                                .disabled(self.generated.is_empty() || self.busy)
                                .show(ui)
                                .clicked()
                            {
                                self.mark_copied("generator");
                                self.copy_text(self.generated.clone());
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
                            .padding(16.)
                            .gap(12.)
                            .show(ui, |ui| {
                                text("Options")
                                    .font_size(12.)
                                    .weight(650)
                                    .color(INK)
                                    .show(ui);
                                match self.generator_mode {
                                    crate::generator::Mode::Password => {
                                        row()
                                            .width_full()
                                            .align(Align::Center)
                                            .justify(Justify::SpaceBetween)
                                            .show(ui, |ui| {
                                                text("Password length")
                                                    .font_size(12.)
                                                    .color(MUTED)
                                                    .show(ui);
                                                row()
                                                    .padding_x(7.)
                                                    .padding_y(2.)
                                                    .radius(4.)
                                                    .background(Color::Panel)
                                                    .border(1., EDGE)
                                                    .show(ui, |ui| {
                                                        text(format!(
                                                            "{} chars",
                                                            self.length.round() as usize
                                                        ))
                                                        .font_size(11.)
                                                        .weight(600)
                                                        .color(Color::Accent)
                                                        .show(ui);
                                                    });
                                            });
                                        slider("Password length", &mut self.length, 8.0..=128.0)
                                            .step(1.)
                                            .width_full()
                                            .show(ui);
                                        switch("Include symbols", &mut self.symbols).show(ui);
                                    }
                                    crate::generator::Mode::Passphrase => {
                                        row()
                                            .width_full()
                                            .align(Align::Center)
                                            .justify(Justify::SpaceBetween)
                                            .show(ui, |ui| {
                                                text("Word count")
                                                    .font_size(12.)
                                                    .color(MUTED)
                                                    .show(ui);
                                                row()
                                                    .padding_x(7.)
                                                    .padding_y(2.)
                                                    .radius(4.)
                                                    .background(Color::Panel)
                                                    .border(1., EDGE)
                                                    .show(ui, |ui| {
                                                        text(format!(
                                                            "{} words",
                                                            self.word_count.round() as usize
                                                        ))
                                                        .font_size(11.)
                                                        .weight(600)
                                                        .color(Color::Accent)
                                                        .show(ui);
                                                    });
                                            });
                                        slider("Word count", &mut self.word_count, 6.0..=12.0)
                                            .step(1.)
                                            .width_full()
                                            .show(ui);
                                        text("Independently selected EFF diceware words")
                                            .font_size(12.)
                                            .color(MUTED)
                                            .show(ui);
                                    }
                                    crate::generator::Mode::Username => {
                                        text("Random username · availability is not checked · not a password")
                                            .font_size(12.)
                                            .color(MUTED)
                                            .show(ui);
                                    }
                                }
                            });
                        if !self.history.is_empty() {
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
                                    text("History")
                                        .font_size(12.)
                                        .weight(650)
                                        .color(INK)
                                        .show(ui);
                                    let history: Vec<_> = self.history.iter().cloned().collect();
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
                                                            text(value.as_str())
                                                                .font_size(12.)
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
                text("Recent generated values stay in memory until you lock or close the app.")
                    .font_size(11.)
                    .color(MUTED)
                    .show(ui);
            });
    }
}
