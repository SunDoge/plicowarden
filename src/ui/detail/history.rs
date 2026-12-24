use super::*;
use crate::i18n::interpolate;
use crate::model::PasswordHistory;

/// A copy request only identifies the row. Passwords stay in the session.
#[derive(Debug, PartialEq)]
pub(super) enum Intent {
    Load,
    Copy(usize),
}

impl PasswordHistory {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show(&mut self, ui: &mut Ui, count: usize, busy: bool) -> Option<Intent> {
        let tr = ui.translator();
        let mut action = None;

        text(interpolate(tr("{count} previous passwords retained"), &[("count", &count)])).color(MUTED).show(ui);
        if radix::form_button(if self.visible { tr("Hide password history") } else { tr("Show password history") })
            .icon(icons::get("clock")).ghost().disabled(busy).show(ui).clicked()
        {
            if self.visible {
                *self = Self::default();
                ui.request_rebuild();
            } else {
                action = Some(Intent::Load);
            }
        }
        if self.visible {
            for (index, (timestamp, password)) in self.entries.iter().enumerate() {
                let number = index + 1;
                let when = relative_time(ui, unix_seconds(), *timestamp);
                let label = interpolate(tr("Previous password {number} · last used {when}"),
                    &[("number", &number), ("when", &when)]);
                if copyable_field(ui, index, &label, password, "Copy previous password", busy) {
                    action = Some(Intent::Copy(index));
                }
            }
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Harness {
        history: PasswordHistory,
        requests: Vec<Intent>,
    }

    impl TreeView for Harness {
        fn show(&mut self, ui: &mut Ui) {
            column().width_full().show(ui, |ui| {
                if let Some(intent) = self.history.show(ui, 1, false) {
                    self.requests.push(intent);
                }
            });
        }
    }

    #[test]
    fn loading_and_copying_need_the_host_but_hiding_clears_locally() {
        let mut t = plico_tree::TreeTester::new(Harness::default());
        t.click("Show password history");
        assert_eq!(t.view().requests, [Intent::Load]);
        assert!(!t.view().history.visible);

        let history = &mut t.view_mut().history;
        history
            .entries
            .push((1, zeroize::Zeroizing::new("fixture".into())));
        history.visible = true;
        history.ticket = Some(9);
        t.source.request_rebuild();
        t.frame();
        t.click("Copy previous password");
        t.click("Hide password history");
        assert_eq!(t.view().requests, [Intent::Load, Intent::Copy(0)]);
        assert!(!t.view().history.visible);
        assert!(t.view().history.entries.is_empty());
        assert!(t.view().history.ticket.is_none());
    }
}
