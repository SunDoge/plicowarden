use super::*;
use crate::{icons, model::Warden};
use plico_tree::prelude::*;

impl Warden {
    #[component]
    pub(super) fn show_generator(&mut self, ui: &mut Ui) {
        if self.generated.is_empty() && self.generator_error.is_none() {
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
                                        text(ui.msg("Generator"))
                                            .font_size(20.)
                                            .weight(700)
                                            .color(INK)
                                            .show(ui);
                                        text(ui.msg("Generated on this device using the operating system’s cryptographic random source."))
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
                                        if choice(ui.msg(label), &mut self.generator_mode, mode).show(ui) {
                                            ui.request_rebuild();
                                            self.generated.clear();
                                            self.generator_error = None;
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
                        text(ui.msg(value_label))
                            .font_size(11.)
                            .weight(600)
                            .color(MUTED)
                            .show(ui);
                        if let Some(error) = &self.generator_error {
                            text(ui.msg(&error.to_string())).color(Color::Danger).show(ui);
                        } else if self.generated.is_empty() {
                            text(ui.msg("Generate a value to see it here."))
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
                                self.copied_feedback.as_ref(),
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
                            .min_height(match self.generator_mode {
                                crate::generator::Mode::Password if !self.generator_options.use_rules => 246. + 74. * (u8::from(self.symbols)+u8::from(self.generator_options.numbers)) as f32,
                                crate::generator::Mode::Passphrase => 322.,
                                _ => 180.,
                            })
                            .padding(16.)
                            .gap(12.)
                            .show(ui, |ui| {
                                text(ui.msg("Options"))
                                    .font_size(12.)
                                    .weight(650)
                                    .color(INK)
                                    .show(ui);
                                self.generator_controls(ui);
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
                                    text(ui.msg("History"))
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
                text(ui.msg("Recent generated values stay in memory until you lock or close the app."))
                    .font_size(11.)
                    .color(MUTED)
                    .show(ui);
            });
    }
    fn generator_controls(&mut self, ui: &mut Ui) {
        let before = (
            self.generator_options.clone(),
            self.symbols,
            self.length,
            self.word_count,
        );
        let options = &mut self.generator_options;
        match self.generator_mode {
            crate::generator::Mode::Password => {
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(ui.msg("Use website password rules"), &mut options.use_rules).show(ui);
                });
                if options.use_rules {
                    text_input(ui.msg("Password rules"), &mut options.rules)
                        .placeholder("minlength: 16; required: digit;")
                        .width_full()
                        .show(ui);
                    text(
                        ui.msg("Paste an HTML passwordrules value to override the manual options."),
                    )
                    .color(MUTED)
                    .show(ui);
                } else {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .justify(Justify::SpaceBetween)
                        .show(ui, |ui| {
                            text(ui.msg("Password length"))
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
                                        "{} {}",
                                        self.length.round() as usize,
                                        if ui.chinese() { "个字符" } else { "chars" }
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
                    row()
                        .width_full()
                        .wrap(true)
                        .gap(12.)
                        .shrink(0.)
                        .show(ui, |ui| {
                            row().height(26.).shrink(0.).show(ui, |ui| {
                                checkbox(ui.msg("Lowercase"), &mut options.lowercase).show(ui);
                            });
                            row().height(26.).shrink(0.).show(ui, |ui| {
                                checkbox(ui.msg("Uppercase"), &mut options.uppercase).show(ui);
                            });
                            row().height(26.).shrink(0.).show(ui, |ui| {
                                checkbox(ui.msg("Numbers"), &mut options.numbers).show(ui);
                            });
                            row().height(26.).shrink(0.).show(ui, |ui| {
                                checkbox(ui.msg("Include symbols"), &mut self.symbols).show(ui);
                            });
                        });
                    row().height(26.).shrink(0.).show(ui, |ui| {
                        checkbox(
                            ui.msg("Avoid ambiguous characters"),
                            &mut options.avoid_ambiguous,
                        )
                        .show(ui);
                    });
                    for (enabled, label, value) in [
                        (options.numbers, "Minimum numbers", &mut options.min_number),
                        (self.symbols, "Minimum symbols", &mut options.min_special),
                    ] {
                        if enabled {
                            ui.keyed(label, |ui| {
                                text(format!("{} · {}", ui.msg(label), *value as u8))
                                    .color(MUTED)
                                    .show(ui);
                                slider(label, value, 1.0..=9.0)
                                    .step(1.)
                                    .width_full()
                                    .show(ui);
                            });
                        }
                    }
                }
            }
            crate::generator::Mode::Passphrase => {
                row()
                    .width_full()
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .show(ui, |ui| {
                        text(ui.msg("Word count"))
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
                                    "{} {}",
                                    self.word_count.round() as usize,
                                    if ui.chinese() { "个单词" } else { "words" }
                                ))
                                .font_size(11.)
                                .weight(600)
                                .color(Color::Accent)
                                .show(ui);
                            });
                    });
                slider("Word count", &mut self.word_count, 3.0..=20.0)
                    .step(1.)
                    .width_full()
                    .show(ui);
                text(ui.msg("Word separator")).color(MUTED).show(ui);
                text_input(ui.msg("Word separator"), &mut options.separator)
                    .width_full()
                    .show(ui);
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(ui.msg("Capitalize words"), &mut options.capitalize).show(ui);
                });
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(ui.msg("Include a number"), &mut options.include_number).show(ui);
                });
                text(ui.msg("Independently selected EFF diceware words"))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            }
            crate::generator::Mode::Username => {
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(ui.msg("Capitalize words"), &mut options.username_capitalize).show(ui);
                });
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(ui.msg("Include a number"), &mut options.username_number).show(ui);
                });
                text(ui.msg("Random username · availability is not checked · not a password"))
                    .font_size(12.)
                    .color(MUTED)
                    .show(ui);
            }
        }
        if before.0 != *options
            || before.1 != self.symbols
            || before.2 != self.length
            || before.3 != self.word_count
        {
            self.generated.clear();
            self.generator_error = None;
            ui.request_rebuild();
        }
    }
}
