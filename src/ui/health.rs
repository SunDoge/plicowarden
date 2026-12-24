use super::*;
use crate::i18n::interpolate;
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
        let tr = ui.translator();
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
                            text(tr(label)).weight(600).show(ui);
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

    #[rustfmt::skip]
    #[component]
    pub(super) fn show_health(&mut self, ui: &mut Ui) {
        if refresh_button(ui, self.busy) {
            self.check_health();
        }
        if let Some(id) = self.session.health.results(ui, &self.session.items, self.session.authenticated, self.busy) {
            self.clear_search();
            self.set_filter("All Items");
            self.select(&id);
            self.session.compact_detail = true;
        }
    }
}

#[rustfmt::skip]
#[component]
fn refresh_button(ui: &mut Ui, busy: bool) -> bool {
    let tr = ui.translator();
    let mut refresh = false;
    row().width_full().gap(10.).align(Align::Center).wrap(true).show(ui, |ui| {
        TextRole::Title1.emphasized().text(tr("Vault health")).show(ui);
        column().grow(1.).show(ui, |_| {});
        refresh = radix::form_button(if busy { tr("Checking…") } else { tr("Check again") })
            .icon(icons::get("sync")).disabled(busy).show(ui).clicked();
    });
    refresh
}

impl HealthPage {
    #[rustfmt::skip]
    #[component]
    fn results(
        &mut self,
        ui: &mut Ui,
        items: &[crate::model::Item],
        authenticated: bool,
        busy: bool,
    ) -> Option<String> {
        let tr = ui.translator();
        let Some(report) = self.report.as_ref() else {
            text(if busy {
                tr("Checking logins and cards on this device…")
            } else {
                tr("Run a new check to see current results.")
            }).color(MUTED).show(ui);
            return None;
        };
        let status = if authenticated { "Checked on this device" } else { "Demo results" };
        text(interpolate(
            tr("{status}  ·  {checked} checked  ·  {skipped} skipped"),
            &[
                ("status", &tr(status)),
                ("checked", &report.checked),
                ("skipped", &report.skipped),
            ],
        )).color(MUTED).show(ui);
        let narrow = ui.viewport_width() < 760.;
        let mut open = None;
        let layout = if narrow { column() } else { row() };
        layout.width_full().align(Align::Start).gap(12.).show(ui, |ui| {
            let menu = if narrow { surface() } else { surface().width(238.) };
            menu.padding(6.).gap(2.).show(ui, |ui| {
                for (index, &(issue, icon, label, _)) in CHECKS.iter().enumerate() {
                    let count = report.findings.get(&issue).map_or(0, |ids| ids.len());
                    let active = index == self.selected;
                    let ink = if active { Color::Accent } else { INK };
                    ui.keyed(issue, |ui| {
                        if quiet_nav(tr(label), active).height(40.).padding_x(10.).gap(10.)
                            .justify(Justify::Start).show_children(ui, |ui| {
                                glyph(ui, icon, 16., if active { ink } else { MUTED });
                                text(tr(label)).color(ink).weight(if active { 600 } else { 450 }).show(ui);
                                column().grow(1.).show(ui, |_| {});
                                text(count.to_string()).color(if count > 0 { ink } else { MUTED }).weight(600)
                                    .show(ui);
                            }).response.clicked()
                        {
                            self.selected = index;
                            self.page = 0;
                        }
                    });
                }
            });
            let (issue, _, label, help) = CHECKS[self.selected];
            let ids = report.findings.get(&issue);
            let pane = if narrow { surface() } else { surface().width(0.).grow(1.) };
            pane.padding(16.).gap(10.).show(ui, |ui| {
                TextRole::Title3.emphasized().text(tr(label)).show(ui);
                text(tr(help)).color(MUTED).show(ui);
                hairline_divider(ui);
                if let Some(ids) = ids {
                    const LIMIT: usize = 40;
                    for item in items.iter().filter(|i| ids.contains(&i.id)).skip(self.page * LIMIT).take(LIMIT)
                    {
                        ui.keyed(&item.id, |ui| {
                            if quiet_nav(format!("Review {}", item.name), false).padding(8.).gap(12.)
                                .justify(Justify::Start).show_children(ui, |ui| {
                                    brand(ui, item, 32.);
                                    column().width(0.).grow(1.).gap(3.).show(ui, |ui| {
                                        text(&item.name).weight(600).ellipsis(true).show(ui);
                                        TextRole::Callout.text(&item.user).color(MUTED).ellipsis(true).show(ui);
                                    });
                                    glyph(ui, "chevron", 14., MUTED);
                                }).response.clicked()
                            {
                                open = Some(item.id.clone());
                            }
                        });
                    }
                    if ids.len() > LIMIT {
                        row().gap(8.).align(Align::Center).show(ui, |ui| {
                            if radix::form_button(tr("Previous")).disabled(self.page == 0).show(ui).clicked() {
                                self.page -= 1;
                            }
                            text(format!("{} / {}", self.page + 1, ids.len().div_ceil(LIMIT))).show(ui);
                            if radix::form_button(tr("Next")).disabled((self.page + 1) * LIMIT >= ids.len())
                                .show(ui).clicked()
                            {
                                self.page += 1;
                            }
                        });
                    }
                } else {
                    row().align(Align::Center).gap(8.).padding_y(12.).show(ui, |ui| {
                        glyph(ui, "check", 16., Color::Success);
                        text(tr("No matches in checked items")).color(MUTED).show(ui);
                    });
                }
            });
        });
        TextRole::Callout.text(tr(
            "Checks cover active logins and cards. Protected and unreadable items are skipped.",
        )).color(MUTED).show(ui);
        open
    }
}

#[cfg(test)]
mod tests;
