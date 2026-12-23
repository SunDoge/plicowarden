//! Layout and visibility rules for the native settings pages.
use super::*;
use crate::settings_schema::{Block, Page, Part, Setting, SwitchField, Visibility};
use std::cell::OnceCell;

impl Warden {
    #[component]
    pub(super) fn settings_page(&mut self, ui: &mut Ui, page: &Page) {
        let stats = OnceCell::new();
        for block in &page.blocks {
            match block {
                Block::Inline(Part::SshHistory) if self.ssh_view != crate::model::SSH_HISTORY => {}
                Block::Inline(part @ (Part::Overview | Part::SshHistory)) => {
                    column()
                        .key(part)
                        .width_full()
                        .shrink(0.)
                        .gap(10.)
                        .show(ui, |ui| {
                            self.settings_part(ui, part, &stats);
                        });
                }
                Block::Inline(part) => self.settings_part(ui, part, &stats),
                Block::Card {
                    gap,
                    rows,
                    visible,
                    padding,
                    radius,
                } => {
                    let show = match visible {
                        Visibility::Always => true,
                        Visibility::Permissions => self.ssh_view != crate::model::SSH_HISTORY,
                        Visibility::Recorder => self.flight_status != Status::Unavailable,
                    };
                    if !show {
                        continue;
                    }
                    let gap = *gap as f32;
                    plico_ui::group()
                        .padding(*padding as f32)
                        .radius(*radius as f32)
                        .key(block.key())
                        .gap(gap)
                        .show(ui, |ui| {
                            for (i, part) in rows.iter().enumerate() {
                                // A separator belongs to the field that follows it.
                                let field = if matches!(part, Part::Divider) {
                                    rows.get(i + 1)
                                } else {
                                    Some(part)
                                };
                                if !cfg!(target_os = "linux")
                                    && matches!(
                                        field,
                                        Some(Part::Switch(SwitchField {
                                            binding: Setting::CustomTitlebar,
                                            ..
                                        }))
                                    )
                                {
                                    continue;
                                }
                                let divider = matches!(part, Part::Divider).then_some(i);
                                // One part can emit several siblings. Give them a real vertical
                                // layout rather than stacking them inside an identity scope.
                                column()
                                    .key((part, divider))
                                    .width_full()
                                    .shrink(0.)
                                    .gap(gap)
                                    .show(ui, |ui| {
                                        self.settings_part(ui, part, &stats);
                                    });
                            }
                        });
                }
            }
        }
    }

    #[component]
    fn settings_part(&mut self, ui: &mut Ui, part: &Part, stats: &OnceCell<statistics::Stats>) {
        let zh = ui.chinese();
        match *part {
            Part::Heading(key) => {
                TextRole::Body
                    .text(key.text(zh))
                    .weight(650)
                    .color(INK)
                    .show(ui);
            }
            Part::Body(key) => {
                TextRole::Body.text(key.text(zh)).color(MUTED).show(ui);
            }
            Part::Hint(key) => {
                TextRole::Callout.text(key.text(zh)).color(MUTED).show(ui);
            }
            Part::Divider => hairline_divider(ui),
            Part::Theme {
                label,
                preview_height,
                gap,
                radius,
            } => self.theme_picker(
                ui,
                label.text(zh),
                preview_height as f32,
                gap as f32,
                radius as f32,
            ),
            Part::Language(key) => self.language_choice(ui, key.text(zh)),
            Part::Switch(ref field) => self.switch_field(ui, field),
            Part::Scale => self.scale_controls(ui),
            Part::DeviceSecurity => self.security_device(ui),
            Part::SecurityError => self.security_error(ui),
            Part::Browser => self.security_browser(ui),
            Part::Pin => self.security_pin(ui),
            Part::Biometric => self.security_biometric(ui),
            Part::SshTabs => self.ssh_tabs(ui),
            Part::SshAgent => self.ssh_agent_controls(ui),
            Part::SshHistory => self.show_ssh_history(ui),
            Part::Profile => self.profile(ui),
            Part::Connection => self.connection(ui),
            Part::Session => self.session_actions(ui),
            Part::Overview => stats
                .get_or_init(|| statistics::Stats::new(self))
                .overview(self, ui),
            Part::Breakdown => stats
                .get_or_init(|| statistics::Stats::new(self))
                .breakdown(ui),
            Part::Organization => stats
                .get_or_init(|| statistics::Stats::new(self))
                .organization(ui),
            Part::Product => self.about_product(ui),
            Part::BuildInfo => self.about_build(ui),
            Part::Recorder => self.show_flight_recorder(ui),
        }
    }
}
