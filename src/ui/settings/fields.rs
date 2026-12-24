//! Native renderers for the settings component descriptors.
use super::*;
use crate::settings_schema::{Action, Description, Msg, SwitchField};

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
            plico_ui::nova::switch_track(checked).show(ui);
        }).response;
    response.clicked()
}

#[rustfmt::skip]
#[component]
pub(super) fn action_bar(ui: &mut Ui, reset: Msg, save: Msg, saving: bool) -> Option<Action> {
    let tr = ui.translator();
    let mut action = None;

    radix::actions().justify(Justify::End).show(ui, |ui| {
        if radix::form_button(tr(reset.source())).ghost().show(ui).clicked() {
            action = Some(Action::Reset);
        }
        if radix::form_button(tr(save.source())).primary().disabled(saving).show(ui).clicked() {
            action = Some(Action::Save);
        }
    });
    action
}
