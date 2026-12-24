use super::*;
use crate::i18n::interpolate;

#[rustfmt::skip]
#[component]
pub(super) fn device(ui: &mut Ui, settings: &mut SecuritySettings, saving: bool) -> bool {
    let tr = ui.translator();
    let mut save = false;
    text(tr("Applies to this device.")).font_size(13.).color(MUTED).show(ui);
    let mut lock = settings.auto_lock_minutes.to_string();
    let locks: Vec<_> = plicowarden_sdk::security::AUTO_LOCK_MINUTES.iter()
        .map(|value| (value.to_string(), minutes_label(ui, *value))).collect();
    let mut clipboard = settings.clipboard_seconds.to_string();
    let clipboards: Vec<_> = plicowarden_sdk::security::CLIPBOARD_SECONDS.iter().map(|value| {
        (
            value.to_string(),
            interpolate(tr("{value} seconds"), &[("value", value)]),
        )
    }).collect();
    column().width_full().gap(8.).disabled(saving).show(ui, |ui| {
        text(tr("Auto-lock after")).font_size(14.).weight(600).show(ui);
        picker(ui, "Auto-lock after", &mut lock, &locks);
        text(tr("Clear clipboard after")).font_size(14.).weight(600).show(ui);
        picker(ui, "Clear clipboard after", &mut clipboard, &clipboards);
        switch(tr("Minimize after copying"), &mut settings.minimize_on_copy).show(ui);
    });
    settings.auto_lock_minutes = lock.parse().unwrap_or(5);
    settings.clipboard_seconds = clipboard.parse().unwrap_or(30);
    column().width_full().show(ui, |ui| {
        text(tr("Clipboard expiry leaves newer clipboard content untouched.")).font_size(12.).color(MUTED).show(ui);
    });
    row().width_full().gap(10.).wrap(true).show(ui, |ui| {
        if button(tr("Save changes")).icon(crate::icons::get("save")).primary().radius(RADIUS)
            .elevation(Elevation::CONTROL).disabled(saving).show(ui).clicked()
        {
            *settings = settings.validated();
            save = true;
        }
        if button(tr("Reset")).icon(crate::icons::get("restore")).ghost().radius(RADIUS).disabled(saving).show(ui)
            .clicked()
        {
            *settings = Default::default();
        }
    });
    save
}

#[rustfmt::skip]
#[component]
pub(super) fn pin(
    ui: &mut Ui,
    enabled: bool,
    persistent: bool,
    busy: bool,
) -> Option<AccessChange> {
    let tr = ui.translator();
    let mut change = None;
    surface().padding(18.).gap(10.).show(ui, |ui| {
        text(tr("PIN unlock")).font_size(14.).weight(600).show(ui);
        text(tr(if persistent {
            "PIN stays enabled after restart. Five incorrect attempts disable it."
        } else if enabled {
            "Expires on quit or after 5 consecutive incorrect attempts."
        } else {
            "Choose whether to allow PIN unlock after restarting the app."
        })).font_size(13.).color(MUTED).show(ui);
        row().gap(8.).show(ui, |ui| {
            if button(if enabled { tr("Change PIN…") } else { tr("Set PIN…") }).disabled(busy).show(ui).clicked() {
                change = Some(AccessChange::Setup);
            }
            if enabled
                && button(tr("Disable PIN")).ghost().disabled(busy).show(ui).clicked()
            {
                change = Some(AccessChange::Disable);
            }
        });
    });
    change
}

#[rustfmt::skip]
#[component]
pub(super) fn biometric(ui: &mut Ui, enabled: bool, busy: bool) -> Option<AccessChange> {
    let tr = ui.translator();
    let mut change = None;
    surface().padding(18.).gap(12.).show(ui, |ui| {
        text(biometric::NAME).font_size(14.).weight(600).show(ui);
        if enabled {
            column().width_full().show(ui, |ui| {
                text(tr("Enabled for this account on this device.")).font_size(12.).color(MUTED).show(ui);
            });
            if button(format!("Disable {}", biometric::NAME)).disabled(busy).show(ui).clicked() {
                change = Some(AccessChange::Disable);
            }
        } else {
            #[cfg(target_os = "macos")]
            column().width_full().show(ui, |ui| {
                text(tr("Touch ID requires signing Plicowarden.app yourself.")).font_size(12.).color(MUTED).show(ui);
            });
            if button(format!("Enable {}…", biometric::NAME)).disabled(busy).show(ui).clicked() {
                change = Some(AccessChange::Setup);
            }
        }
    });
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Harness(Vec<AccessChange>);

    impl TreeView for Harness {
        fn show(&mut self, ui: &mut Ui) {
            if let Some(action) = pin(ui, true, false, false) {
                self.0.push(action);
            }
        }
    }

    #[test]
    fn pin_setup_and_disable_are_distinct_requests() {
        let mut t = plico_tree::TreeTester::new(Harness::default());
        t.click("Change PIN…");
        t.click("Disable PIN");
        assert!(matches!(
            t.view().0.as_slice(),
            [AccessChange::Setup, AccessChange::Disable]
        ));
    }
}
