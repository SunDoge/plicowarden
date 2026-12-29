use super::*;
impl LoginState {
    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_login_progress(&mut self, ui: &mut Ui, can_hide: bool) {
        let tr = ui.translator();
        if !self.progress.visible || self.progress.steps.is_empty() {
            return;
        }
        let mut hide = false;
        column().width_full().gap(10.).padding(12.).radius(RADIUS).background(Color::Control).show(ui, |ui| {
            row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                    TextRole::Label.text(tr("Connection progress")).show(ui);
                    TextRole::Subheadline.text(format!("Target · {}", self.login_server_target()))
                        .color(MUTED).ellipsis(true).show(ui);
                });
                if can_hide
                    && radix::form_button(tr("Hide progress")).ghost().height(radix::CONTROL).show(ui).clicked()
                {
                    hide = true;
                }
            });
            self.show_progress_steps(ui);
        });
        if hide {
            self.progress.visible = false;
        }
    }

    /// The stage rows shared by the login block and the floating sync card.
    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_progress_steps(&self, ui: &mut Ui) {
        let tr = ui.translator();
        use crate::login_progress::StepState;
        for (index, step) in self.progress.steps.iter().enumerate() {
            ui.keyed(index as u64, |ui| {
                let color = match step.state {
                    StepState::Complete => Color::Success,
                    StepState::Failed => Color::Danger,
                    _ => MUTED,
                };
                row().width_full().gap(10.).align(Align::Center).show(ui, |ui| {
                    if step.state == StepState::Loading {
                        spinner(16.).show(ui);
                    } else {
                        glyph(
                            ui,
                            if step.state == StepState::Complete {
                                "check"
                            } else if step.state == StepState::Failed { "close" } else { "clock" },
                            16.,
                            color,
                        );
                    }
                    column().width(0.).grow(1.).show(ui, |ui| {
                        TextRole::Body.text(if step.state == StepState::Loading {
                            tr(step.stage.label())
                        } else {
                            step.stage.title()
                        }).color(color).show(ui);
                    });
                    TextRole::Callout.text(match step.state {
                        StepState::Pending => "Pending",
                        StepState::Loading => "In progress",
                        StepState::Complete => "Done",
                        StepState::Failed => "Failed",
                        StepState::Waiting => "Verification required",
                        StepState::Paused => "Paused",
                    }).color(color).show(ui);
                });
            });
        }
    }
}
