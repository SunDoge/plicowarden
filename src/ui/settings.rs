use super::*;
mod about;
mod account;
mod appearance;
mod fields;
mod layout;

mod ssh;
mod statistics;
mod theme_picker;
use crate::{
    icons,
    logging::{Action, Status},
    model::{HostCommand, Warden},
};
use plico_tree::prelude::*;
use plicowarden_sdk::{
    Request,
    ssh_agent::{self, AccessRecord, Outcome},
};

/// One SSH history record: who asked and which key on the left, a quiet
/// outlined outcome badge on the right, and the relative time below it.
#[component]
fn ssh_history_row(ui: &mut Ui, record: &AccessRecord, now: i64) {
    let (icon_name, label, color) = match record.outcome {
        Outcome::Allowed => ("check", "Allowed", MUTED),
        Outcome::Denied => ("close", "Denied", Color::Danger),
        Outcome::TimedOut => ("clock", "Timed out", MUTED),
        Outcome::Locked => ("lock", "Vault locked", MUTED),
        Outcome::Failed => ("close", "Failed", Color::Danger),
    };
    let peer = match record.process_id {
        Some(pid) => format!("PID {pid}"),
        None => "Local process".into(),
    };
    row()
        .width_full()
        .padding_y(10.)
        .gap(16.)
        .align(Align::Start)
        .show(ui, |ui| {
            column()
                .width(0.)
                .grow(1.)
                .min_width(0.)
                .gap(2.)
                .show(ui, |ui| {
                    TextRole::Label.text(&record.name).ellipsis(true).show(ui);
                    TextRole::Subheadline
                        .text(format!("{} · {}", peer, record.fingerprint))
                        .color(MUTED)
                        .ellipsis(true)
                        .show(ui);
                });
            column()
                .shrink(0.)
                .align(Align::End)
                .gap(5.)
                .show(ui, |ui| {
                    row()
                        .padding_x(7.)
                        .padding_y(3.)
                        .radius(RADIUS)
                        .corner_smoothing(1.)
                        .border(1., Color::Border)
                        .gap(4.)
                        .align(Align::Center)
                        .show(ui, |ui| {
                            glyph(ui, icon_name, 9., color);
                            TextRole::Caption
                                .text(ui.msg(label))
                                .weight(600)
                                .color(color)
                                .show(ui);
                        });
                    TextRole::Caption
                        .text(relative_time(ui, now, record.at))
                        .color(MUTED)
                        .show(ui);
                });
        });
}

#[component]
fn settings_nav(ui: &mut Ui, icon_name: &str, label: &str, selected: bool) -> bool {
    plico_ui::sidebar_item(label, SelectionState::new(selected, false), 0)
        .animate_style(plico::Animation::tween(
            std::time::Duration::from_millis(140),
            Easing::EaseOut,
        ))
        .show_children(ui, |ui| {
            glyph(
                ui,
                icon_name,
                15.,
                if selected { Color::Accent } else { MUTED },
            );
            column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                text(label)
                    .weight(if selected { 600 } else { 400 })
                    .color(if selected { Color::Accent } else { INK })
                    .ellipsis(true)
                    .show(ui);
            });
        })
        .response
        .clicked()
}

impl Warden {
    /// Settings opens over the vault as a compact sheet with its own section
    /// sidebar, like Triwarden's System Settings layout, instead of replacing
    /// the detail column.
    #[component]
    pub(super) fn show_settings_modal(&mut self, ui: &mut Ui) -> bool {
        let [viewport_width, viewport_height] = ui.viewport_size();
        let sheet = vault_layout::style(ui).settings;
        let width = (viewport_width - 48.).clamp(560., sheet.width as f32);
        // The sheet belongs to the window, not to the selected tab. Keep its
        // frame stable and let the right pane scroll so switching sections
        // never moves the dialog or the controls under the pointer.
        let height = (viewport_height - 120.).clamp(440., sheet.height as f32);
        // The sheet supplies its own title bar and scrolling pane. Leave only
        // the modal's hairline border outside the clipped content.
        let border = 1u16;
        let metrics = ui.theme().metrics;
        let inner_radius = metrics.inset_radius(metrics.surface_radius(), border);
        // Settings is a full sheet of controls; an enter animation over that
        // much content reads as a stutter. It opens and closes in one step,
        // like a system settings window.
        let response = modal(ui.msg("Settings"), self.settings_open)
            .width(width)
            .padding(f32::from(border))
            .motion(plico::Motion::None)
            .show(ui, |ui| {
                let pages = &*crate::settings_schema::PAGES;
                column()
                    .width_full()
                    .height(height)
                    .radius(f32::from(inner_radius))
                    .clip(true)
                    .show(ui, |ui| {
                        row()
                            .width_full()
                            .height(42.)
                            .shrink(0.)
                            .padding_x(sheet.inset as f32)
                            .align(Align::Center)
                            .gap(12.)
                            .show(ui, |ui| {
                                TextRole::Title3
                                    .emphasized()
                                    .text(ui.msg("Settings"))
                                    .color(INK)
                                    .show(ui);
                                spacer().show(ui);
                                if button(ui.msg("Close settings"))
                                    .icon(icons::get("close"))
                                    .ghost()
                                    .show(ui)
                                    .clicked()
                                {
                                    self.settings_open = false;
                                }
                            });
                        hairline_divider(ui);
                        row()
                            .width_full()
                            .height(0.)
                            .grow(1.)
                            .gap(0.)
                            .show(ui, |ui| {
                                column()
                                    .width(sheet.navigation as f32)
                                    .shrink(0.)
                                    .height_full()
                                    .padding_x(8.)
                                    .padding_y(8.)
                                    .gap(2.)
                                    .background(Color::Surface)
                                    .show(ui, |ui| {
                                        for page in pages.iter() {
                                            let tab = page.id;
                                            ui.keyed(tab, |ui| {
                                                if settings_nav(
                                                    ui,
                                                    page.icon,
                                                    page.title.text(ui.chinese()),
                                                    self.settings_tab == tab,
                                                ) {
                                                    self.settings_tab = tab.into();
                                                    ui.request_rebuild();
                                                }
                                            });
                                        }
                                    });
                                column()
                                    .width(1.)
                                    .height_full()
                                    .shrink(0.)
                                    .background(EDGE)
                                    .show(ui, |_| {});
                                let page = pages
                                    .iter()
                                    .find(|page| page.id == self.settings_tab)
                                    .unwrap_or_else(|| {
                                        pages.iter().find(|page| page.id == "appearance").unwrap()
                                    });
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .height_full()
                                    .show(ui, |ui| {
                                        scroll()
                                            .key(&self.settings_tab)
                                            .width_full()
                                            .height(0.)
                                            .grow(1.)
                                            .min_height(0.)
                                            .padding(sheet.inset as f32)
                                            .gap(sheet.gap as f32)
                                            .show(ui, |ui| {
                                                TextRole::Title2
                                                    .emphasized()
                                                    .text(page.title.text(ui.chinese()))
                                                    .show(ui);
                                                self.settings_page(ui, page);
                                            });
                                        if let crate::settings_schema::Footer::Appearance {
                                            reset,
                                            save,
                                        } = &page.footer
                                        {
                                            hairline_divider(ui);
                                            column()
                                                .width_full()
                                                .shrink(0.)
                                                .padding_x(sheet.inset as f32)
                                                .padding_y(10.)
                                                .show(ui, |ui| self.action_bar(ui, *reset, *save));
                                        }
                                    });
                            });
                    });
            });
        response.dismissed()
    }

    #[component]
    pub(super) fn show_flight_recorder_modal(&mut self, ui: &mut Ui) {
        if modal(ui.msg("Flight Recorder"), self.flight_recorder_open)
            .width((ui.viewport_width() - 48.).clamp(240., 440.))
            .show(ui, |ui| {
                self.show_flight_recorder(ui);
                if button(ui.msg("Close Flight Recorder"))
                    .ghost()
                    .show(ui)
                    .clicked()
                {
                    self.flight_recorder_open = false;
                }
            })
            .dismissed()
        {
            self.flight_recorder_open = false;
        }
    }

    #[component]
    fn show_flight_recorder(&mut self, ui: &mut Ui) {
        TextRole::Body
            .text(ui.msg("Flight Recorder"))
            .weight(650)
            .show(ui);
        TextRole::Callout.text(ui.msg("Record up to 10 minutes of app and connection diagnostics. Save a copy to share it, or discard it here. Passwords and vault contents are excluded."))
            .color(MUTED)
            .show(ui);

        let action = match self.flight_status {
            Status::Unavailable => return,
            Status::Idle => button(ui.msg("Start recording"))
                .primary()
                .show(ui)
                .clicked()
                .then_some(Action::Start),
            Status::Recording(deadline) => {
                let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                let seconds = remaining.as_millis().div_ceil(1_000);
                TextRole::Label
                    .text(format!(
                        "Recording · {}:{:02} remaining",
                        seconds / 60,
                        seconds % 60
                    ))
                    .show(ui);
                ui.request_rebuild_at(ui.now() + remaining.min(std::time::Duration::from_secs(1)));
                button(ui.msg("Stop recording"))
                    .show(ui)
                    .clicked()
                    .then_some(Action::Stop)
            }
            Status::Ready => {
                let label = if self.flight_exporting {
                    "Saving recording…"
                } else {
                    "Save recording…"
                };
                let export = button(ui.msg(label))
                    .primary()
                    .disabled(self.flight_exporting)
                    .show(ui)
                    .clicked();
                let discard = button(ui.msg("Discard recording"))
                    .ghost()
                    .disabled(self.flight_exporting)
                    .show(ui)
                    .clicked();
                export
                    .then_some(Action::Export)
                    .or(discard.then_some(Action::Discard))
            }
        };
        if let Some(action) = action {
            self.commands.push(HostCommand::FlightRecorder(action));
            ui.request_rebuild();
        }
        if let Some(feedback) = self.flight_feedback {
            TextRole::Callout.text(feedback).color(MUTED).show(ui);
        }
    }
}
