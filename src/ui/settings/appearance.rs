use super::*;
use crate::i18n::Language;
use crate::i18n::interpolate;

#[rustfmt::skip]
#[component]
pub(super) fn language_choice(ui: &mut Ui, label: &str, language: &mut Language) {
    let tr = ui.translator();
    plico_ui::choice_row(
        label,
        language,
        &[
            (tr("System language"), Language::System),
            ("English", Language::English),
            ("简体中文", Language::Chinese),
        ],
    ).show(ui);
}

#[rustfmt::skip]
#[component]
pub(super) fn shortcut_hint(ui: &mut Ui, triggers: Option<&[String; 2]>, status: &str) {
    let tr = ui.translator();
    if let Some([search, lock]) = triggers {
        TextRole::Callout.text(interpolate(tr("{search}  Search · {lock}  Lock"),
            &[("search", search), ("lock", lock)])).color(MUTED).show(ui);
    } else {
        TextRole::Callout.text(if cfg!(target_os = "macos") {
            tr("⌘⇧K  Search · ⌘⇧L  Lock")
        } else {
            tr("Ctrl+Shift+K  Search · Ctrl+Shift+L  Lock")
        }).color(MUTED).show(ui);
    }
    if !status.is_empty() {
        TextRole::Callout.text(tr(status)).color(MUTED).show(ui);
    }
}

#[rustfmt::skip]
#[component]
pub(super) fn scale_controls(ui: &mut Ui, factor: f64) -> Option<f64> {
    let tr = ui.translator();
    let current_percent = (factor * 100.).round().clamp(50., 300.) as i32;
    let mut next_percent = current_percent;
    column().width_full().gap(10.).show(ui, |ui| {
        row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
            TextRole::Body.text(tr("Interface zoom")).weight(650).color(INK).show(ui);
            spacer().show(ui);
            if tool(ui, "minus", "Zoom out", current_percent <= 50) {
                next_percent = (current_percent - 5).max(50);
            }
            row().shrink(0.).padding_x(8.).padding_y(3.).radius(4.).background(Color::Panel)
                .border(1., EDGE).show(ui, |ui| {
                    TextRole::Callout.text(format!("{current_percent}%")).weight(650).font_family("monospace")
                        .color(Color::Accent).show(ui);
                });
            if tool(ui, "plus", "Zoom in", current_percent >= 200) {
                next_percent = (current_percent + 5).min(200);
            }
        });
        let mut slider_percent = f64::from(current_percent).clamp(50., 200.);
        let slider_before = slider_percent;
        slider("Interface zoom", &mut slider_percent, 50.0..=200.0).step(5.).width_full().show(ui);
        if (slider_percent - slider_before).abs() >= 0.5 {
            next_percent = slider_percent.round() as i32;
        }
        row().width_full().gap(6.).wrap(true).show(ui, |ui| {
            for preset in [75, 90, 100, 110, 125, 150] {
                let label = format!("{preset}%");
                let active = current_percent == preset;
                ui.keyed(preset as u64, |ui| {
                    let control = radix::form_button(&label).height(radix::COMPACT).padding_x(9.).radius(RADIUS)
                        .font_size(12.);
                    let control = if active {
                        control.background(Color::Selection).border(1., Color::Accent).text_color(Color::Accent)
                    } else {
                        control.background(Color::Panel).border(1., EDGE)
                    };
                    if control.show(ui).clicked() {
                        next_percent = preset;
                    }
                });
            }
        });
        TextRole::Callout.text(tr(
            "Scales text, panels and controls immediately. Save to keep your choice.",
        )).color(MUTED).show(ui);
    });
    (next_percent != current_percent).then(|| f64::from(next_percent) / 100.)
}
impl Warden {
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
                self.settings.saving = true;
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
