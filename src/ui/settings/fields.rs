//! Native renderers for the settings component descriptors.
use super::*;
use crate::settings_schema::{Action, Description, Msg, SwitchField};
use plico_tree::widgets::SwitchMotion;

#[rustfmt::skip]
#[component]
pub(super) fn switch_field(
    ui: &mut Ui,
    field: &SwitchField,
    checked: bool,
    triggers: Option<&[String; 2]>,
    status: &str,
) -> bool {
    let tr = ui.translator();
    let label = tr(field.label.source());
    let response = switch_base(label, checked).width_full().align(Align::Center).gap(12.).radius(6.)
        .track_press().show_children(ui, |ui| {
            column().width(0.).grow(1.).min_width(0.).gap(field.gap as f32).show(ui, |ui| {
                TextRole::Label.text(label).semantic_hidden().show(ui);
                match field.description {
                    Description::Text(key) => {
                        TextRole::Callout.text(tr(key.source())).color(MUTED).show(ui);
                    }
                    Description::Shortcuts => appearance::shortcut_hint(ui, triggers, status),
                }
            });
            switch_track(ui, field, checked);
        }).response;
    response.clicked()
}

#[rustfmt::skip]
#[component]
pub(super) fn action_bar(ui: &mut Ui, reset: Msg, save: Msg, saving: bool) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    radix::actions().justify(Justify::End).show(ui, |ui| {
        if button(tr(reset.source())).ghost().show(ui).clicked() {
            action = Some(Action::Reset);
        }
        if button(tr(save.source())).primary().disabled(saving).show(ui).clicked() {
            action = Some(Action::Save);
        }
    });
    action
}

#[rustfmt::skip]
#[component]
fn switch_track(ui: &mut Ui, field: &SwitchField, on: bool) {
    let motion = SwitchMotion::sample(ui, on, false,
        plico::Animation::tween(std::time::Duration::from_millis(140), Easing::EaseOut));
    let (w, h) = (field.width as f32, field.height as f32);
    let diameter = h - 2. * field.inset as f32;
    let x = motion.center_x(w, h) - diameter * 0.5;
    let ink = ui.theme().blend(Color::Muted, Color::Accent, motion.position);
    row().size(w, h).shrink(0.).radius(h / 2.).align(Align::Center).background(ink).show(ui, |ui| {
        column().size(diameter, diameter).radius(diameter / 2.).translate(x, 0.)
            .background(Color::Literal(0xffffff)).show(ui, |_| {});
    });
}
