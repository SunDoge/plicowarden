use super::*;
use crate::i18n::Language;

impl Warden {
    #[component]
    pub(super) fn language_choice(&mut self, ui: &mut Ui, label: &str) {
        plico_ui::choice_row(
            label,
            &mut self.appearance.language,
            &[
                (ui.msg("System language"), Language::System),
                (ui.msg("English"), Language::English),
                (ui.msg("简体中文"), Language::Chinese),
            ],
        )
        .show(ui);
    }

    #[component]
    pub(super) fn shortcut_hint(&self, ui: &mut Ui) {
        if let Some([search, lock]) = &self.shortcut_triggers {
            TextRole::Callout
                .text(if ui.chinese() {
                    format!("{search}  搜索 · {lock}  锁定")
                } else {
                    format!("{search}  Search · {lock}  Lock")
                })
                .color(MUTED)
                .show(ui);
        } else {
            TextRole::Callout
                .text(if cfg!(target_os = "macos") {
                    ui.msg("⌘⇧K  Search · ⌘⇧L  Lock")
                } else {
                    ui.msg("Ctrl+Shift+K  Search · Ctrl+Shift+L  Lock")
                })
                .color(MUTED)
                .show(ui);
        }
        if self.appearance.global_shortcuts && !self.shortcut_status.is_empty() {
            TextRole::Callout
                .text(ui.msg(&self.shortcut_status))
                .color(MUTED)
                .show(ui);
        }
    }

    #[component]
    pub(super) fn scale_controls(&mut self, ui: &mut Ui) {
        let current_percent = (self.zoom.factor() * 100.).round().clamp(50., 300.) as i32;
        let mut next_percent = current_percent;
        column().width_full().gap(10.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(8.)
                .show(ui, |ui| {
                    TextRole::Body
                        .text(ui.msg("Interface zoom"))
                        .weight(650)
                        .color(INK)
                        .show(ui);
                    spacer().show(ui);
                    if tool(ui, "minus", "Zoom out", current_percent <= 50) {
                        next_percent = (current_percent - 5).max(50);
                    }
                    row()
                        .shrink(0.)
                        .padding_x(8.)
                        .padding_y(3.)
                        .radius(4.)
                        .background(Color::Panel)
                        .border(1., EDGE)
                        .show(ui, |ui| {
                            TextRole::Callout
                                .text(format!("{current_percent}%"))
                                .weight(650)
                                .font_family("monospace")
                                .color(Color::Accent)
                                .show(ui);
                        });
                    if tool(ui, "plus", "Zoom in", current_percent >= 200) {
                        next_percent = (current_percent + 5).min(200);
                    }
                });
            let mut slider_percent = f64::from(current_percent).clamp(50., 200.);
            let slider_before = slider_percent;
            slider("Interface zoom", &mut slider_percent, 50.0..=200.0)
                .step(5.)
                .width_full()
                .show(ui);
            if (slider_percent - slider_before).abs() >= 0.5 {
                next_percent = slider_percent.round() as i32;
            }
            row().width_full().gap(6.).wrap(true).show(ui, |ui| {
                for preset in [75, 90, 100, 110, 125, 150] {
                    let label = format!("{preset}%");
                    let active = current_percent == preset;
                    ui.keyed(preset as u64, |ui| {
                        let control = button(&label)
                            .height(radix::COMPACT)
                            .padding_x(9.)
                            .radius(RADIUS)
                            .font_size(12.);
                        let control = if active {
                            control
                                .background(Color::Selection)
                                .border(1., Color::Accent)
                                .text_color(Color::Accent)
                        } else {
                            control.background(Color::Panel).border(1., EDGE)
                        };
                        if control.show(ui).clicked() {
                            next_percent = preset;
                        }
                    });
                }
            });
            TextRole::Callout
                .text(
                    ui.msg(
                        "Scales text, panels and controls immediately. Save to keep your choice.",
                    ),
                )
                .color(MUTED)
                .show(ui);
        });
        if next_percent != current_percent {
            let factor = f64::from(next_percent) / 100.;
            self.appearance.ui_scale = factor;
            self.zoom.set(factor);
            ui.request_rebuild();
        }
    }

    pub(super) fn sync_titlebar(&mut self, ui: &mut Ui) {
        if self.custom_titlebar != self.appearance.custom_titlebar {
            self.custom_titlebar = self.appearance.custom_titlebar;
            self.commands.push(HostCommand::Window(
                plico_renderer::WindowCommand::custom_header_bar(self.custom_titlebar),
            ));
            ui.request_rebuild();
        }
    }

    pub(super) fn appearance_action(
        &mut self,
        ui: &mut Ui,
        action: crate::settings_schema::Action,
    ) {
        use crate::settings_schema::Action;
        match action {
            Action::Save => {
                self.settings_saving = true;
                self.commands
                    .push(HostCommand::SaveAppearance(self.appearance.clone()));
            }
            Action::Reset => {
                self.appearance = Default::default();
                self.zoom.set(self.appearance.ui_scale);
                self.sync_titlebar(ui);
                ui.request_rebuild();
                self.notice = "Defaults restored. Save to keep them.".into();
            }
        }
    }
}
