//! Layout and visibility rules for the native settings pages.
use super::*;
use crate::settings_schema::{Block, Page, Part, Setting, SwitchField, Visibility};
use std::cell::OnceCell;

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn settings_page(&mut self, ui: &mut Ui, page: &Page) {
        let stats = OnceCell::new();
        for block in &page.blocks {
            match block {
                Block::Inline(Part::SshHistory)
                    if self.session.ssh.view != crate::model::SSH_HISTORY => {}
                Block::Inline(part @ (Part::Overview | Part::SshHistory)) => {
                    column().key(part).width_full().shrink(0.).gap(10.).show(ui, |ui| {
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
                        Visibility::Permissions => {
                            self.session.ssh.view != crate::model::SSH_HISTORY
                        }
                        Visibility::Recorder => self.settings.flight_status != Status::Unavailable,
                    };
                    if !show {
                        continue;
                    }
                    let gap = *gap as f32;
                    plico_ui::group().padding(*padding as f32).radius(*radius as f32).key(block.key())
                        .gap(gap).show(ui, |ui| {
                            for (i, part) in rows.iter().enumerate() {
                                // A separator belongs to the field that follows it.
                                let field = if matches!(part, Part::Divider) { rows.get(i + 1) } else { Some(part) };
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
                                column().key((part, divider)).width_full().shrink(0.).gap(gap).show(ui, |ui| {
                                    self.settings_part(ui, part, &stats);
                                });
                            }
                        });
                }
            }
        }
    }

    #[rustfmt::skip]
    #[component]
    fn settings_part(&mut self, ui: &mut Ui, part: &Part, stats: &OnceCell<statistics::Stats>) {
        let tr = ui.translator();

        let statistics = || {
            stats.get_or_init(|| {
                statistics::Stats::new(&self.session.items, self.session.folders.len(), &self.session.ssh.history)
            })
        };
        match *part {
            Part::Heading(key) => {
                TextRole::Body.text(tr(key.source())).weight(650).color(INK).show(ui);
            }
            Part::Body(key) => {
                TextRole::Body.text(tr(key.source())).color(MUTED).show(ui);
            }
            Part::Hint(key) => {
                TextRole::Callout.text(tr(key.source())).color(MUTED).show(ui);
            }
            Part::Divider => hairline_divider(ui),
            Part::Theme {
                label,
                preview_height,
                gap,
                radius,
            } => theme_picker::theme_picker(&mut self.appearance.theme, ui, tr(label.source()), preview_height as f32,
                gap as f32, radius as f32),
            Part::Language(key) => {
                appearance::language_choice(ui, tr(key.source()), &mut self.appearance.language)
            }
            Part::Switch(ref field) => {
                let value = match field.binding {
                    Setting::SiteIcons => &mut self.appearance.site_icons,
                    Setting::GlobalShortcuts => &mut self.appearance.global_shortcuts,
                    Setting::CustomTitlebar => &mut self.appearance.custom_titlebar,
                };
                let status = if *value { self.settings.shortcut_status.as_str() } else { "" };
                if fields::switch_field(ui, field, *value, self.settings.shortcut_triggers.as_ref(), status) {
                    *value = !*value;
                    if matches!(field.binding, Setting::CustomTitlebar) {
                        self.sync_titlebar(ui);
                    }
                    ui.request_rebuild();
                }
            }
            Part::Scale => {
                if let Some(factor) = appearance::scale_controls(ui, self.zoom.factor()) {
                    self.appearance.ui_scale = factor;
                    self.zoom.set(factor);
                    ui.request_rebuild();
                }
            }
            Part::DeviceSecurity => self.security_device(ui),
            Part::SecurityError => self.security_error(ui),
            Part::Browser => self.security_browser(ui),
            Part::Pin => self.security_pin(ui),
            Part::Biometric => self.security_biometric(ui),
            Part::SshTabs => ssh::ssh_tabs(ui, &mut self.session.ssh.view),
            Part::SshAgent => {
                if let Some(action) = ssh::ssh_agent_controls(ui, self.session.ssh.socket.as_deref(),
                    self.session.authenticated, self.busy, &self.error) {
                    match action {
                        ssh::AgentAction::CopyPath(path) => {
                            self.copy_text(zeroize::Zeroizing::new(path))
                        }
                        ssh::AgentAction::Enable(enable) => self.request(Request::SshAgent(enable)),
                    }
                }
            }
            Part::SshHistory => {
                if ssh::show_ssh_history(ui, &self.session.ssh.history, &mut self.session.ssh.history_filter) {
                    self.clear_ssh_history();
                }
            }
            Part::Profile => {
                if let Some(action) = account::profile(ui, &self.session.account_email, self.session.authenticated,
                    self.busy) {
                    match action {
                        account::ProfileAction::CopyEmail(email) => {
                            self.copy_text(zeroize::Zeroizing::new(email))
                        }
                        account::ProfileAction::Sync => self.request(Request::Sync),
                        account::ProfileAction::Accounts => self.accounts_modal_open = true,
                    }
                }
            }
            Part::Connection => {
                if let Some(url) = account::connection(ui, &self.login.region, &self.login.server,
                    self.session.last_sync_at, self.session.authenticated, self.busy) {
                    self.copy_text(zeroize::Zeroizing::new(url));
                }
            }
            Part::Session => {
                if account::session_actions(ui, self.settings.active_security.auto_lock_minutes,
                    self.session.authenticated, self.busy) {
                    self.lock();
                }
            }
            Part::Overview => statistics().overview(ui, self.session.authenticated),
            Part::Breakdown => statistics().breakdown(ui),
            Part::Organization => statistics().organization(ui),
            Part::Product => about::about_product(ui),
            Part::BuildInfo => {
                if let Some(url) = about::about_build(ui, self.busy) {
                    self.copy_text(zeroize::Zeroizing::new(url.to_owned()));
                }
            }
            Part::Recorder => self.show_flight_recorder(ui),
        }
    }
}
