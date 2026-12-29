mod controls;
use super::*;
use crate::{
    icons,
    model::{GeneratorOutput, GeneratorSettings, Warden},
};
use plico_tree::prelude::*;

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_generator(&mut self, ui: &mut Ui) {
        let intent = self.generator.show(ui, &mut self.session.generator, self.session.copied_feedback.as_ref(),
            self.busy);
        let output = &self.session.generator;
        match intent {
            Some(CopyValue::CreateAlias) => {
                if !self.session.authenticated {
                    self.error = "Unlock your vault before creating a forwarding alias.".into();
                } else if let Some(buffer) = &output.forward_key {
                    let token = buffer.with_value(|s| zeroize::Zeroizing::new(s.to_owned()));
                    buffer.clear();
                    self.request(Request::ForwardAlias(self.generator.options.provider, token));
                }
            }
            Some(CopyValue::Current) => {
                let value = output.generated.clone();
                self.mark_copied("generator");
                self.copy_text(value);
            }
            Some(CopyValue::Previous(index)) => {
                if let Some(value) = output.history.get(index) {
                    self.copy_text(value.clone());
                }
            }
            None => {}
        }
    }
}

enum CopyValue {
    CreateAlias,
    Current,
    Previous(usize),
}

type Feedback<'a> = Option<&'a (String, std::time::Duration)>;
impl GeneratorSettings {
    #[rustfmt::skip]
    #[component]
    fn show(
        &mut self,
        ui: &mut Ui,
        output: &mut GeneratorOutput,
        feedback: Feedback<'_>,
        busy: bool,
    ) -> Option<CopyValue> {
        let tr = ui.translator();
        let alias = self.mode == crate::generator::Mode::Username
            && self.options.username_kind != crate::generator::UsernameKind::Words;
        if !alias && output.generated.is_empty() && output.error.is_none() {
            self.generate(output);
        }

        let mut intent = None;
        vault_style::card(ui).gap(18.).show(ui, |ui| {
            self.heading(ui, output);
            hairline_divider(ui);
            intent = self.result(ui, output, feedback, busy);
            row().width_full().gap(14.).align(Align::Stretch).wrap(true).show(ui, |ui| {
                inset_card().width(0.).grow(1.).min_width(260.).min_height(match self.mode {
                    crate::generator::Mode::Password if !self.options.use_rules => {
                        246. + 74.
                            * (u8::from(self.symbols) + u8::from(self.options.numbers))
                                as f32
                    }
                    crate::generator::Mode::Passphrase => 322.,
                    _ => 180.,
                }).padding(16.).gap(12.).show(ui, |ui| {
                    TextRole::Callout.text(tr("Options")).weight(650).color(INK).show(ui);
                    self.generator_controls(ui, output);
                });

                if let Some(index) = history(ui, output, busy) {
                    intent = Some(CopyValue::Previous(index));
                }
            });
            TextRole::Subheadline.text(tr(
                "Recent generated values stay in memory until you lock or close the app.",
            )).color(MUTED).show(ui);
        });
        intent
    }

    #[rustfmt::skip]
    #[component]
    fn heading(&mut self, ui: &mut Ui, output: &mut GeneratorOutput) {
        let tr = ui.translator();
        row().width_full().align(Align::Center).gap(14.).wrap(true).show(ui, |ui| {
            row().width(0.).grow(1.).min_width(220.).align(Align::Center).gap(12.).show(ui, |ui| {
                column().size(40., 40.).shrink(0.).radius(10.).corner_smoothing(1.).background(Color::Literal(0xf3e8ff))
                    .border(1., Color::Literal(0xe9d5ff)).center().show(ui, |ui| {
                        glyph(ui, "sliders", 20., Color::Literal(0x7c3aed));
                    });
                column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                    TextRole::Title1.emphasized().text(tr("Generator")).color(INK).show(ui);
                    TextRole::Callout
                        .text(tr(if self.mode == crate::generator::Mode::Username && self.options.username_kind == crate::generator::UsernameKind::Forwarded {
                            "Create an email alias with your forwarding provider."
                        } else { "Generated on this device using the operating system’s cryptographic random source." }))
                        .color(MUTED).show(ui);
                });
            });
            row().gap(2.).padding(3.).radius(RADIUS).background(Color::Control).border(1., EDGE)
                .wrap(true).show(ui, |ui| {
                    for (label, mode) in [
                        ("Password", crate::generator::Mode::Password),
                        ("Passphrase", crate::generator::Mode::Passphrase),
                        ("Username", crate::generator::Mode::Username),
                    ] {
                        ui.keyed(label, |ui| {
                            if choice(tr(label), &mut self.mode, mode).show(ui) {
                                ui.request_rebuild();
                                if let Some(buffer) = output.forward_key.take() {buffer.clear();}
                                output.generated.clear();
                                output.error = None;
                            }
                        });
                    }
                });
        });
    }

    #[rustfmt::skip]
    #[component]
    fn result(
        &mut self,
        ui: &mut Ui,
        output: &mut GeneratorOutput,
        feedback: Feedback<'_>,
        busy: bool,
    ) -> Option<CopyValue> {
        let tr = ui.translator();
        let mut copy = false;
        let mut create = false;
        let online = self.mode == crate::generator::Mode::Username
            && self.options.username_kind == crate::generator::UsernameKind::Forwarded;
        let (generate_label, copy_label, value_label) = match self.mode {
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
        let bits = if output.generated.is_empty() {
            0.
        } else {
            match self.mode {
                crate::generator::Mode::Password => {
                    effects::password_entropy_bits(output.generated.as_str())
                }
                crate::generator::Mode::Passphrase => (self.word_count.round() as f32) * 12.92,
                crate::generator::Mode::Username => 38.,
            }
        };
        inset_card().position(plico::Position::Relative).clip(true).padding(18.).gap(12.).show(ui, |ui| {
            if !output.generated.is_empty() {
                effects::entropy_forge_backdrop(ui, bits, output.generated.as_str());
            }
            TextRole::Subheadline.text(tr(value_label)).weight(600).color(MUTED).show(ui);
            if let Some(error) = &output.error {
                text(tr(&error.to_string())).color(Color::Danger).show(ui);
            } else if output.generated.is_empty() {
                TextRole::Title3.text(tr("Generate a value to see it here.")).color(MUTED).show(ui);
            } else {
                let displayed = effects::cipher_scramble(ui, output.generated.as_str(), true);
                TextRole::Title1.emphasized().text(&displayed).font_family("monospace").color(INK).show(ui);
                if self.mode != crate::generator::Mode::Username {
                    let (strength_label, _) = effects::strength_meta(bits);
                    effects::strength_meter(ui, bits, strength_label);
                }
            }
            row().width_full().gap(10.).align(Align::Center).wrap(true).padding_top(2.).show(ui, |ui| {
                if online {
                    let empty = output.forward_key.as_ref()
                        .is_none_or(|b| b.with_value(|v| v.trim().is_empty()));
                    create = shadcn::button(tr("Create online alias")).primary().disabled(empty || busy)
                        .show(ui).clicked();
                } else if shadcn::button(tr(generate_label)).icon(icons::get("sync")).primary().show(ui)
                    .clicked()
                {
                    self.generate(output);
                    ui.request_rebuild();
                }
                let copied = effects::is_copied(ui, feedback, "generator");
                if shadcn::button(if copied { tr("Copied") } else { tr(copy_label) })
                    .icon(icons::get(if copied { "check" } else { "copy" })).aria_label(tr(copy_label))
                    .radius(RADIUS).background(if copied { Color::Literal(0xdcfce7) } else { Color::Panel })
                    .border(
                    1.,
                    if copied { Color::Literal(0x86efac) } else { EDGE },
                ).disabled(output.generated.is_empty() || busy).show(ui).clicked()
                {
                    copy = true;
                }
            });
        });
        if create { Some(CopyValue::CreateAlias) } else { copy.then_some(CopyValue::Current) }
    }
}

#[rustfmt::skip]
#[component]
fn history(ui: &mut Ui, output: &GeneratorOutput, busy: bool) -> Option<usize> {
    let tr = ui.translator();
    let mut selected = None;
    if !output.history.is_empty() {
        scroll().background(Color::Control).radius(RADIUS).border(1., EDGE).width(320.).shrink(0.).max_height(260.)
            .padding(16.).gap(8.).show(ui, |ui| {
                TextRole::Callout.text(tr("History")).weight(650).color(INK).show(ui);
                for (index, value) in output.history.iter().enumerate() {
                    ui.keyed(index as u64, |ui| {
                        row().width_full().align(Align::Center).gap(6.).padding_x(8.).padding_y(4.).radius(6.)
                            .background(Color::Panel).border(1., EDGE).show(ui, |ui| {
                                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                                    TextRole::Callout.text(value.as_str()).font_family("monospace").ellipsis(true)
                                        .show(ui);
                                });
                                if tool(ui, "copy", "Copy history value", busy) {
                                    selected = Some(index);
                                }
                            });
                    });
                }
            });
    }
    selected
}
