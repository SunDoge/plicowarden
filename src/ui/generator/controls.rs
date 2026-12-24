use super::*;
use crate::i18n::interpolate;

impl GeneratorSettings {
    #[rustfmt::skip]
    #[component]
    pub(super) fn generator_controls(&mut self, ui: &mut Ui, output: &mut GeneratorOutput) {
        let tr = ui.translator();
        let before = (
            self.options.clone(),
            self.symbols,
            self.length,
            self.word_count,
        );
        let options = &mut self.options;
        match self.mode {
            crate::generator::Mode::Password => {
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(tr("Use website password rules"), &mut options.use_rules).show(ui);
                });
                if options.use_rules {
                    text_input(tr("Password rules"), &mut options.rules).placeholder("minlength: 16; required: digit;")
                        .width_full().show(ui);
                    text(tr("Paste an HTML passwordrules value to override the manual options.")).color(MUTED).show(ui);
                } else {
                    row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                        TextRole::Callout.text(tr("Password length")).color(MUTED).show(ui);
                        row().padding_x(7.).padding_y(2.).radius(4.).background(Color::Panel)
                            .border(1., EDGE).show(ui, |ui| {
                                TextRole::Subheadline.text(interpolate(
                                    tr("{count} chars"),
                                    &[("count", &(self.length.round() as usize))],
                                )).weight(600).color(Color::Accent).show(ui);
                            });
                    });
                    slider("Password length", &mut self.length, 8.0..=128.0).step(1.).width_full().show(ui);
                    row().width_full().wrap(true).gap(12.).shrink(0.).show(ui, |ui| {
                        row().height(26.).shrink(0.).show(ui, |ui| {
                            checkbox(tr("Lowercase"), &mut options.lowercase).show(ui);
                        });
                        row().height(26.).shrink(0.).show(ui, |ui| {
                            checkbox(tr("Uppercase"), &mut options.uppercase).show(ui);
                        });
                        row().height(26.).shrink(0.).show(ui, |ui| {
                            checkbox(tr("Numbers"), &mut options.numbers).show(ui);
                        });
                        row().height(26.).shrink(0.).show(ui, |ui| {
                            checkbox(tr("Include symbols"), &mut self.symbols).show(ui);
                        });
                    });
                    row().height(26.).shrink(0.).show(ui, |ui| {
                        checkbox(tr("Avoid ambiguous characters"), &mut options.avoid_ambiguous).show(ui);
                    });
                    for (enabled, label, value) in [
                        (options.numbers, "Minimum numbers", &mut options.min_number),
                        (self.symbols, "Minimum symbols", &mut options.min_special),
                    ] {
                        if enabled {
                            ui.keyed(label, |ui| {
                                text(format!("{} · {}", tr(label), *value as u8)).color(MUTED).show(ui);
                                slider(label, value, 1.0..=9.0).step(1.).width_full().show(ui);
                            });
                        }
                    }
                }
            }
            crate::generator::Mode::Passphrase => {
                row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
                    TextRole::Callout.text(tr("Word count")).color(MUTED).show(ui);
                    row().padding_x(7.).padding_y(2.).radius(4.).background(Color::Panel)
                        .border(1., EDGE).show(ui, |ui| {
                            TextRole::Subheadline.text(interpolate(
                                tr("{count} words"),
                                &[("count", &(self.word_count.round() as usize))],
                            )).weight(600).color(Color::Accent).show(ui);
                        });
                });
                slider("Word count", &mut self.word_count, 3.0..=20.0).step(1.).width_full().show(ui);
                text(tr("Word separator")).color(MUTED).show(ui);
                text_input(tr("Word separator"), &mut options.separator).width_full().show(ui);
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(tr("Capitalize words"), &mut options.capitalize).show(ui);
                });
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(tr("Include a number"), &mut options.include_number).show(ui);
                });
                TextRole::Callout.text(tr("Independently selected EFF diceware words")).color(MUTED).show(ui);
            }
            crate::generator::Mode::Username => {
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(tr("Capitalize words"), &mut options.username_capitalize).show(ui);
                });
                row().height(26.).shrink(0.).show(ui, |ui| {
                    checkbox(tr("Include a number"), &mut options.username_number).show(ui);
                });
                TextRole::Callout.text(tr(
                    "Random username · availability is not checked · not a password",
                )).color(MUTED).show(ui);
            }
        }
        if before.0 != *options
            || before.1 != self.symbols
            || before.2 != self.length
            || before.3 != self.word_count
        {
            output.generated.clear();
            output.error = None;
            ui.request_rebuild();
        }
    }
}
