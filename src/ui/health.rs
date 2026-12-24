use super::*;
use crate::icons;
use plicowarden_sdk::service::health::{Issue, Report};

const CHECKS: [(Issue, &str, &str, &str); 5] = [
    (
        Issue::Reused,
        "copy",
        "Reused passwords",
        "Use a different password for each account.",
    ),
    (
        Issue::Weak,
        "key",
        "Weak passwords",
        "Replace predictable passwords with a generated password or passphrase.",
    ),
    (
        Issue::Duplicate,
        "folder",
        "Possible duplicates",
        "Review logins with the same username and website before removing any copies.",
    ),
    (
        Issue::Http,
        "globe",
        "HTTP websites",
        "Check whether the site supports HTTPS before updating the saved address.",
    ),
    (
        Issue::Expiring,
        "card",
        "Expiring cards",
        "These cards expire by the end of next month or have already expired.",
    ),
];

#[derive(Default)]
pub(crate) struct HealthPage {
    pub(crate) report: Option<Report>,
    selected: usize,
    page: usize,
}

impl HealthPage {
    pub(super) fn show_findings(&self, ui: &mut Ui, id: &str) {
        let Some(report) = &self.report else { return };
        for (issue, icon, label, _) in CHECKS {
            if report
                .findings
                .get(&issue)
                .is_some_and(|ids| ids.contains(id))
            {
                ui.keyed(issue, |ui| {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .gap(8.)
                        .padding_y(4.)
                        .show(ui, |ui| {
                            glyph(ui, icon, 15., Color::Warning);
                            text(ui.msg(label)).weight(600).show(ui);
                        });
                });
            }
        }
    }

    pub(crate) fn update(&mut self, report: Report) {
        self.selected = CHECKS
            .iter()
            .position(|(issue, ..)| report.findings.contains_key(issue))
            .unwrap_or_default();
        self.report = Some(report);
        self.page = 0;
    }
}

impl Warden {
    pub(crate) fn open_health(&mut self) {
        self.open_tool(Page::Health);
        self.notice.clear();
        self.error.clear();
        if self.session.health.report.is_none() {
            self.check_health();
        }
    }

    fn check_health(&mut self) {
        if self.session.authenticated {
            self.session.health = Default::default();
            self.request(Request::VaultHealth);
        } else {
            let mut report = Report {
                checked: self
                    .session
                    .items
                    .iter()
                    .filter(|i| matches!(i.kind.as_str(), "login" | "card"))
                    .count(),
                ..Default::default()
            };
            for (issue, id) in [
                (Issue::Reused, "airbnb"),
                (Issue::Reused, "linear"),
                (Issue::Reused, "github"),
                (Issue::Weak, "notion"),
                (Issue::Http, "aliexpress"),
                (Issue::Expiring, "amex"),
            ] {
                report.flag(issue, id);
            }
            self.session.health.update(report);
        }
    }

    #[component]
    pub(super) fn show_health(&mut self, ui: &mut Ui) {
        let mut refresh = false;
        row()
            .width_full()
            .gap(10.)
            .align(Align::Center)
            .wrap(true)
            .show(ui, |ui| {
                TextRole::Title1
                    .emphasized()
                    .text(ui.msg("Vault health"))
                    .show(ui);
                column().grow(1.).show(ui, |_| {});
                refresh = button(if self.busy {
                    ui.msg("Checking…")
                } else {
                    ui.msg("Check again")
                })
                .icon(icons::get("sync"))
                .disabled(self.busy)
                .show(ui)
                .clicked();
            });
        if refresh {
            self.check_health();
        }
        let Some(report) = self.session.health.report.as_ref() else {
            text(if self.busy {
                ui.msg("Checking logins and cards on this device…")
            } else {
                ui.msg("Run a new check to see current results.")
            })
            .color(MUTED)
            .show(ui);
            return;
        };
        let status = if self.session.authenticated {
            "Checked on this device"
        } else {
            "Demo results"
        };
        text(if ui.chinese() {
            format!(
                "{}  ·  已检查 {} 项  ·  已跳过 {} 项",
                ui.msg(status),
                report.checked,
                report.skipped
            )
        } else {
            format!(
                "{status}  ·  {} checked  ·  {} skipped",
                report.checked, report.skipped
            )
        })
        .color(MUTED)
        .show(ui);
        let narrow = ui.viewport_width() < 760.;
        let mut open = None;
        let layout = if narrow { column() } else { row() };
        layout
            .width_full()
            .align(Align::Start)
            .gap(12.)
            .show(ui, |ui| {
                let menu = if narrow {
                    surface()
                } else {
                    surface().width(238.)
                };
                menu.padding(6.).gap(2.).show(ui, |ui| {
                    for (index, &(issue, icon, label, _)) in CHECKS.iter().enumerate() {
                        let count = report.findings.get(&issue).map_or(0, |ids| ids.len());
                        let active = index == self.session.health.selected;
                        let ink = if active { Color::Accent } else { INK };
                        ui.keyed(issue, |ui| {
                            if quiet_nav(ui.msg(label), active)
                                .height(40.)
                                .padding_x(10.)
                                .gap(10.)
                                .justify(Justify::Start)
                                .show_children(ui, |ui| {
                                    glyph(ui, icon, 16., if active { ink } else { MUTED });
                                    text(ui.msg(label))
                                        .color(ink)
                                        .weight(if active { 600 } else { 450 })
                                        .show(ui);
                                    column().grow(1.).show(ui, |_| {});
                                    text(count.to_string())
                                        .color(if count > 0 { ink } else { MUTED })
                                        .weight(600)
                                        .show(ui);
                                })
                                .response
                                .clicked()
                            {
                                self.session.health.selected = index;
                                self.session.health.page = 0;
                            }
                        });
                    }
                });
                let (issue, _, label, help) = CHECKS[self.session.health.selected];
                let ids = report.findings.get(&issue);
                let pane = if narrow {
                    surface()
                } else {
                    surface().width(0.).grow(1.)
                };
                pane.padding(16.).gap(10.).show(ui, |ui| {
                    TextRole::Title3.emphasized().text(ui.msg(label)).show(ui);
                    text(ui.msg(help)).color(MUTED).show(ui);
                    hairline_divider(ui);
                    if let Some(ids) = ids {
                        const LIMIT: usize = 40;
                        for item in self
                            .session
                            .items
                            .iter()
                            .filter(|i| ids.contains(&i.id))
                            .skip(self.session.health.page * LIMIT)
                            .take(LIMIT)
                        {
                            ui.keyed(&item.id, |ui| {
                                if quiet_nav(format!("Review {}", item.name), false)
                                    .padding(8.)
                                    .gap(12.)
                                    .justify(Justify::Start)
                                    .show_children(ui, |ui| {
                                        brand(ui, item, 32.);
                                        column().width(0.).grow(1.).gap(3.).show(ui, |ui| {
                                            text(&item.name).weight(600).ellipsis(true).show(ui);
                                            TextRole::Callout
                                                .text(&item.user)
                                                .color(MUTED)
                                                .ellipsis(true)
                                                .show(ui);
                                        });
                                        glyph(ui, "chevron", 14., MUTED);
                                    })
                                    .response
                                    .clicked()
                                {
                                    open = Some(item.id.clone());
                                }
                            });
                        }
                        if ids.len() > LIMIT {
                            row().gap(8.).align(Align::Center).show(ui, |ui| {
                                if button(ui.msg("Previous"))
                                    .disabled(self.session.health.page == 0)
                                    .show(ui)
                                    .clicked()
                                {
                                    self.session.health.page -= 1;
                                }
                                text(format!(
                                    "{} / {}",
                                    self.session.health.page + 1,
                                    ids.len().div_ceil(LIMIT)
                                ))
                                .show(ui);
                                if button(ui.msg("Next"))
                                    .disabled((self.session.health.page + 1) * LIMIT >= ids.len())
                                    .show(ui)
                                    .clicked()
                                {
                                    self.session.health.page += 1;
                                }
                            });
                        }
                    } else {
                        row()
                            .align(Align::Center)
                            .gap(8.)
                            .padding_y(12.)
                            .show(ui, |ui| {
                                glyph(ui, "check", 16., Color::Success);
                                text(ui.msg("No matches in checked items"))
                                    .color(MUTED)
                                    .show(ui);
                            });
                    }
                });
            });
        TextRole::Callout
            .text(ui.msg(
                "Checks cover active logins and cards. Protected and unreadable items are skipped.",
            ))
            .color(MUTED)
            .show(ui);
        if let Some(id) = open {
            self.clear_search();
            self.set_filter("All Items");
            self.select(&id);
            self.session.compact_detail = true;
        }
    }
}

#[cfg(test)]
mod tests;
