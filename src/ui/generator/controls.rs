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
                use crate::generator::UsernameKind;
                row().gap(4.).wrap(true).show(ui, |ui| {
                    for (label, kind) in [
                        ("Words", UsernameKind::Words),
                        ("Plus address", UsernameKind::Plus),
                        ("Catch-all", UsernameKind::CatchAll),
                        ("Forwarded", UsernameKind::Forwarded),
                    ] {
                        ui.keyed(label, |ui| {
                            if choice(tr(label), &mut options.username_kind, kind).show(ui) {
                                options.address.clear();
                                if let Some(buffer) = output.forward_key.take() {
                                    buffer.clear();
                                }
                            }
                        });
                    }
                });
                if options.username_kind == UsernameKind::Words {
                    row().height(26.).shrink(0.).show(ui, |ui| {
                        checkbox(tr("Capitalize words"), &mut options.username_capitalize).show(ui);
                    });
                    row().height(26.).shrink(0.).show(ui, |ui| {
                        checkbox(tr("Include a number"), &mut options.username_number).show(ui);
                    });
                    TextRole::Callout.text(tr(
                        "Random username · availability is not checked · not a password",
                    )).color(MUTED).show(ui);
                } else if options.username_kind == UsernameKind::Forwarded {
                    use crate::generator::Provider;
                    let token = output.forward_key.get_or_insert_with(plico::TextBuffer::secret);
                    row().gap(4.).wrap(true).show(ui, |ui| {
                        for (label, provider) in [
                            ("SimpleLogin", Provider::SimpleLogin),
                            ("Firefox Relay", Provider::Firefox),
                            ("DuckDuckGo", Provider::DuckDuckGo),
                        ] {
                            ui.keyed(label, |ui| {
                                if choice(label, &mut options.provider, provider).show(ui) {
                                    token.clear();
                                }
                            });
                        }
                    });
                    if buffer_input(ui, "Forwarding API key", token, |input| {
                        shadcn::field(input).placeholder(tr("Forwarding API key")).width_full()
                    }).changed()
                    {
                        ui.request_rebuild();
                    }
                    TextRole::Callout
                        .text(tr("Creating an alias sends the API key to the selected provider. The key is not saved."))
                        .color(MUTED).show(ui);
                } else {
                    let plus = options.username_kind == UsernameKind::Plus;
                    let label = tr(if plus { "Email address" } else { "Catch-all domain" });
                    text(label).color(MUTED).show(ui);
                    shadcn::field(text_input(label, &mut options.address))
                        .placeholder(if plus { "me@example.com" } else { "example.com" }).width_full().show(ui);
                    shadcn::field(text_input(tr("Alias tag"), &mut options.tag))
                        .placeholder(tr("Optional tag · random if empty")).width_full().show(ui);
                    TextRole::Callout.text(tr("Your email provider must support this address format.")).color(MUTED)
                        .show(ui);
                }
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
