//! Global keys are registered and released on Plico's event-loop thread.
use crate::{
    Warden,
    desktop::{AppEvent, DesktopHost},
    model::Page,
};
use plico_desktop::{ExtensionContext, ShellExtension, WakeCallback};
use plico_shell::hotkeys::{GlobalShortcuts, HotkeyEvent};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

const SEARCH: &str = "plicowarden-search";
const LOCK: &str = "plicowarden-lock";

struct Shortcuts {
    enabled: Arc<AtomicBool>,
    attempted: bool,
    triggers: [String; 2],
    events: mpsc::Sender<AppEvent>,
    wake: Option<WakeCallback>,
    keys: Option<GlobalShortcuts<()>>,
}
impl DesktopHost {
    pub fn shortcuts(&self, enabled: bool) -> Box<dyn ShellExtension> {
        self.shortcuts_enabled.store(enabled, Ordering::Relaxed);
        Box::new(Shortcuts {
            enabled: self.shortcuts_enabled.clone(),
            attempted: false,
            triggers: Default::default(),
            events: self.shortcut_events.clone(),
            wake: None,
            keys: None,
        })
    }
}
impl Shortcuts {
    fn emit(&self, event: AppEvent) {
        if self.events.send(event).is_ok()
            && let Some(wake) = &self.wake
        {
            wake();
        }
    }
    fn register(
        &self,
        wake: WakeCallback,
    ) -> Result<GlobalShortcuts<()>, plico_shell::hotkeys::Error> {
        let mut manager = GlobalShortcuts::new(wake)?;
        manager.register(SEARCH, "CmdOrCtrl+Shift+K", "Search Plicowarden", ())?;
        manager.register(LOCK, "CmdOrCtrl+Shift+L", "Lock Plicowarden", ())?;
        Ok(manager)
    }
    fn unavailable(&mut self) {
        self.keys = None;
        self.emit(AppEvent::ShortcutStatus(
            "Shortcuts unavailable. Check desktop permissions or conflicting keys.".into(),
        ));
    }
}
impl ShellExtension for Shortcuts {
    fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
        self.wake = Some(wake);
        Ok(())
    }
    fn poll(&mut self, context: &mut ExtensionContext<'_>) {
        if !self.enabled.load(Ordering::Relaxed) {
            self.keys = None;
            self.attempted = false;
            self.triggers = Default::default();
            return;
        }
        if !self.attempted
            && let Some(wake) = &self.wake
        {
            self.attempted = true;
            match self.register(wake.clone()) {
                Ok(manager) => self.keys = Some(manager),
                Err(_) => self.unavailable(),
            }
        }
        while let Some(event) = self.keys.as_mut().and_then(GlobalShortcuts::try_next) {
            match event {
                HotkeyEvent::Pressed { id, .. } if id == SEARCH => {
                    context.show_window(plico_desktop::initial_window_resource_key(0));
                    self.emit(AppEvent::Search);
                }
                HotkeyEvent::Pressed { id, .. } if id == LOCK => self.emit(AppEvent::Lock),
                HotkeyEvent::Registered { id, trigger } => {
                    let slot = match id.as_str() {
                        SEARCH => 0,
                        LOCK => 1,
                        _ => continue,
                    };
                    self.triggers[slot] = trigger;
                    if self.triggers.iter().all(|s| !s.is_empty()) {
                        self.emit(AppEvent::ShortcutTriggers(self.triggers.clone()));
                    }
                }
                HotkeyEvent::Failed { .. } => self.unavailable(),
                _ => {}
            }
        }
    }
    fn shutdown(&mut self, _: &mut ExtensionContext<'_>) {
        self.keys = None;
    }
}
impl Warden {
    pub(crate) fn global_search(&mut self) {
        if self.session.browser_approval.is_some()
            || self.login.lock_screen
            || self.router.show(Page::Login)
            || self.busy
            || self.session.editor.is_some()
            || self.settings.open
            || self.session.item_confirmation.dialog
            || self.settings.pin_setup.is_some()
            || self.session.ssh.modal_open
            || self.session.auth_request_modal_open
            || self.accounts_modal_open
            || self.settings.biometric_modal_open
            || self.session.transfer_modal_open
            || self.session.transfer_dialog
            || self.session.confirm_modal_open
            || self.session.move_modal_open
            || self.session.folders_modal_open
            || self.session.bulk.modal_open
            || self.settings.flight_recorder_open
            || self.session.sends.editing()
        {
            return;
        }
        self.notifications.open = false;
        self.session.palette.open();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_never_bypasses_lock_or_an_approval() {
        let mut app = Warden::default();
        app.session.ssh.modal_open = true;
        app.global_search();
        assert!(!app.session.palette.modal_open);
        app.session.ssh.modal_open = false;
        app.global_search();
        assert!(app.session.palette.modal_open);
        app.lock();
        app.global_search();
        assert!(!app.session.palette.modal_open);
    }
}
