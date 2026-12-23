//! Native renderers for the settings component descriptors.
use super::*;
use crate::settings_schema::{Action, Description, Msg, Setting, SwitchField};
use plico_tree::widgets::SwitchMotion;

impl Warden {
    #[component]
    pub(super) fn switch_field(&mut self, ui: &mut Ui, field: &SwitchField) {
        let checked = match field.binding {
            Setting::SiteIcons => self.appearance.site_icons,
            Setting::GlobalShortcuts => self.appearance.global_shortcuts,
            Setting::CustomTitlebar => self.appearance.custom_titlebar,
        };
        let label = field.label.text(ui.chinese());
        let response = switch_base(label, checked)
            .width_full()
            .align(Align::Center)
            .gap(12.)
            .radius(6.)
            .track_press()
            .show_children(ui, |ui| {
                column()
                    .width(0.)
                    .grow(1.)
                    .min_width(0.)
                    .gap(field.gap as f32)
                    .show(ui, |ui| {
                        TextRole::Label.text(label).semantic_hidden().show(ui);
                        match field.description {
                            Description::Text(key) => {
                                TextRole::Callout
                                    .text(key.text(ui.chinese()))
                                    .color(MUTED)
                                    .show(ui);
                            }
                            Description::Shortcuts => self.shortcut_hint(ui),
                        }
                    });
                switch_track(ui, field, checked);
            })
            .response;
        if response.clicked() {
            match field.binding {
                Setting::SiteIcons => self.appearance.site_icons = !checked,
                Setting::GlobalShortcuts => self.appearance.global_shortcuts = !checked,
                Setting::CustomTitlebar => {
                    self.appearance.custom_titlebar = !checked;
                    self.sync_titlebar(ui);
                }
            }
            ui.request_rebuild();
        }
    }

    #[component]
    pub(super) fn action_bar(&mut self, ui: &mut Ui, reset: Msg, save: Msg) {
        radix::actions().justify(Justify::End).show(ui, |ui| {
            if button(reset.text(ui.chinese())).ghost().show(ui).clicked() {
                self.appearance_action(ui, Action::Reset);
            }
            if button(save.text(ui.chinese()))
                .primary()
                .disabled(self.settings_saving)
                .show(ui)
                .clicked()
            {
                self.appearance_action(ui, Action::Save);
            }
        });
    }
}

#[component]
fn switch_track(ui: &mut Ui, field: &SwitchField, on: bool) {
    let motion = SwitchMotion::sample(
        ui,
        on,
        false,
        plico::Animation::tween(std::time::Duration::from_millis(140), Easing::EaseOut),
    );
    let (w, h) = (field.width as f32, field.height as f32);
    let diameter = h - 2. * field.inset as f32;
    let x = motion.center_x(w, h) - diameter * 0.5;
    let ink = ui
        .theme()
        .blend(Color::Muted, Color::Accent, motion.position);
    row()
        .size(w, h)
        .shrink(0.)
        .radius(h / 2.)
        .align(Align::Center)
        .background(ink)
        .show(ui, |ui| {
            column()
                .size(diameter, diameter)
                .radius(diameter / 2.)
                .translate(x, 0.)
                .background(Color::Literal(0xffffff))
                .show(ui, |_| {});
        });
}
