//! Plicowarden policy and preference persistence over Plico desktop services.
pub use plico_desktop::desktop::DesktopExtension as TrayExtension;
use plico_desktop::desktop::{
    self, DesktopClient, DesktopEvent, DesktopOptions, MenuAction, SessionEvent, TrayImage,
    TrayItem,
};
use plico_desktop::{NotificationRequest, WakeCallback};
use plicowarden_sdk::security::LockPolicy;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, mpsc};
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub close_to_tray: bool,
    pub ssh_notifications: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            ssh_notifications: true,
        }
    }
}
#[derive(Debug)]
pub enum AppEvent {
    Search,
    ShortcutStatus(String),
    ShortcutTriggers([String; 2]),
    Lock,
    Notice(String),
}

pub struct DesktopHost {
    language: crate::i18n::Language,
    native: DesktopClient,
    pub(crate) shortcut_events: mpsc::Sender<AppEvent>,
    pub(crate) shortcuts_enabled: Arc<std::sync::atomic::AtomicBool>,
    preferences: Preferences,
    save: mpsc::SyncSender<Preferences>,
    events: mpsc::Receiver<AppEvent>,
    wake: Arc<Mutex<Option<WakeCallback>>>,
}
impl DesktopHost {
    pub(crate) fn session_probe(&self) -> plicowarden_sdk::security::SessionProbe {
        use plicowarden_sdk::security::SessionStatus;
        let handle = self.native.handle();
        Box::new(move |policy| {
            // During startup or shutdown a native idle counter can still be
            // readable even though the lock and sleep observers are absent.
            if !handle.session_monitored() {
                return SessionStatus::default();
            }
            SessionStatus {
                monitoring: true,
                idle: if policy == LockPolicy::SystemIdle {
                    handle.system_idle_time()
                } else {
                    None
                },
            }
        })
    }

    pub fn set_wake(&self, wake: WakeCallback) {
        *self.wake.lock().unwrap() = Some(wake);
    }
    pub fn try_recv(&mut self, policy: LockPolicy) -> Option<AppEvent> {
        while let Some(event) = self.native.try_recv() {
            if let Some(event) = self.process(event, policy) {
                return Some(event);
            }
        }
        self.events.try_recv().ok()
    }
    fn process(&mut self, event: DesktopEvent, policy: LockPolicy) -> Option<AppEvent> {
        match event {
            DesktopEvent::Session(SessionEvent::ScreenLocked | SessionEvent::Suspending) => {
                (policy != LockPolicy::OnRestart).then_some(AppEvent::Lock)
            }
            DesktopEvent::Menu { id, checked: _ } if id == "lock" => Some(AppEvent::Lock),
            DesktopEvent::Menu {
                id,
                checked: Some(value),
            } if id == "close" || id == "notifications" => {
                if id == "close" {
                    self.preferences.close_to_tray = value;
                    self.native.handle().set_close_to_tray(value);
                } else {
                    self.preferences.ssh_notifications = value;
                    self.native.handle().set_notifications_enabled(value);
                }
                if self.save.try_send(self.preferences).is_err() {
                    return Some(AppEvent::Notice(
                        "Desktop preferences could not be saved. Changes apply until quit.".into(),
                    ));
                }
                None
            }
            DesktopEvent::TrayUnavailable => {
                tracing::warn!(target: "plicowarden::app_log", "System tray unavailable");
                Some(AppEvent::Notice(
                    "Tray unavailable. Closing the window will quit Plicowarden.".into(),
                ))
            }
            DesktopEvent::NotificationFailed(_) => {
                tracing::warn!(target: "plicowarden::app_log", "System notification failed");
                Some(AppEvent::Notice(
                    "System notification unavailable. Review pending approvals in Plicowarden."
                        .into(),
                ))
            }
            _ => None,
        }
    }
    pub fn notify_ssh(&self) {
        let tr = self.language.translator();
        // Notification contents are application policy. No approval metadata or secrets.
        let _ = self.native.handle().notify(
            1,
            NotificationRequest {
                title: tr("SSH signing approval").into(),
                body: Some(tr("Open Plicowarden to review a pending request.").into()),
                icon: None,
                silent: false,
            },
        );
    }
    pub fn notify_browser(&self) {
        let tr = self.language.translator();
        let _ = self.native.handle().notify(
            3,
            NotificationRequest {
                title: tr("Bitwarden extension").into(),
                body: Some(tr("Open Plicowarden to review a browser request.").into()),
                icon: None,
                silent: false,
            },
        );
    }
    pub fn notify_sign_in(&self) {
        let tr = self.language.translator();
        // Do not expose the account, server, address or fingerprint on a lock screen.
        let _ = self.native.handle().notify(
            2,
            NotificationRequest {
                title: tr("Sign-in approval").into(),
                body: Some(tr("Open Plicowarden to review a pending device request.").into()),
                icon: None,
                silent: false,
            },
        );
    }
}
pub fn integration(language: crate::i18n::Language) -> (DesktopHost, TrayExtension) {
    let tr = language.translator();
    let preferences = preferences_path()
        .as_deref()
        .and_then(load_preferences)
        .unwrap_or_default();
    let action = |id: &str, label: &str, action| TrayItem::Action {
        id: id.into(),
        label: tr(label).into(),
        action,
    };
    let toggle = |id: &str, label: &str, checked| TrayItem::Toggle {
        id: id.into(),
        label: tr(label).into(),
        checked,
    };
    let (native, extension) = desktop::integration(DesktopOptions {
        app_id: "plicowarden".into(),
        title: "Plicowarden".into(),
        window: plico_desktop::initial_window_resource_key(0),
        image: tray_image(cfg!(target_os = "macos")),
        menu: vec![
            action("open", "Open Plicowarden", MenuAction::ShowWindow),
            action("lock", "Lock vault", MenuAction::Emit),
            TrayItem::Separator,
            toggle(
                "close",
                "Keep running when closed",
                preferences.close_to_tray,
            ),
            toggle(
                "notifications",
                "Approval notifications",
                preferences.ssh_notifications,
            ),
            TrayItem::Separator,
            action("quit", "Quit Plicowarden", MenuAction::Exit),
        ],
        close_to_tray: preferences.close_to_tray,
        notifications_enabled: preferences.ssh_notifications,
    })
    .expect("static Plicowarden desktop declaration must be valid");
    let (save, receiver) = mpsc::sync_channel::<Preferences>(8);
    let (events_tx, events) = mpsc::channel();
    let wake: Arc<Mutex<Option<WakeCallback>>> = Arc::default();
    let worker_wake = wake.clone();
    let shortcut_events = events_tx.clone();
    std::thread::spawn(move || {
        while let Ok(preferences) = receiver.recv() {
            if save_preferences(preferences).is_err() {
                let _ = events_tx.send(AppEvent::Notice(
                    "Desktop preferences could not be saved. Changes apply until quit.".into(),
                ));
                if let Some(wake) = worker_wake.lock().ok().and_then(|slot| slot.clone()) {
                    wake();
                }
            }
        }
    });
    (
        DesktopHost {
            language,
            native,
            shortcut_events,
            shortcuts_enabled: Default::default(),
            preferences,
            save,
            events,
            wake,
        },
        extension,
    )
}
fn save_preferences(preferences: Preferences) -> Result<(), ()> {
    let path = preferences_path().ok_or(())?;
    std::fs::create_dir_all(path.parent().ok_or(())?).map_err(|_| ())?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = serde_json::to_vec_pretty(&preferences)
        .map_err(|_| ())
        .and_then(|bytes| std::fs::write(&temporary, bytes).map_err(|_| ()))
        .and_then(|()| std::fs::rename(&temporary, &path).map_err(|_| ()));
    let _ = std::fs::remove_file(temporary);
    result
}
fn load_preferences(path: &std::path::Path) -> Option<Preferences> {
    if std::fs::metadata(path).ok()?.len() > 16_384 {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
fn preferences_path() -> Option<std::path::PathBuf> {
    crate::security::path().map(|path| path.with_file_name("desktop.json"))
}

fn tray_image(template: bool) -> TrayImage {
    use resvg::{tiny_skia, usvg};

    let source = if template {
        include_str!("../packaging/icons/tray-template.svg")
    } else {
        include_str!("../packaging/icons/tray.svg")
    };
    let tree = usvg::Tree::from_str(source, &usvg::Options::default()).expect("bundled tray SVG");
    let size = tree.size().to_int_size();
    let mut pixels = tiny_skia::Pixmap::new(size.width(), size.height()).expect("tray pixmap");
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    // TrayImage expects straight alpha, including on anti-aliased edges.
    let rgba = pixels
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let c = pixel.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    TrayImage {
        rgba,
        width: size.width(),
        height: size.height(),
        macos_template: template,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_menu_and_failure_events_are_mapped_to_application_policy() {
        let (mut desktop, _) = integration(Default::default());
        assert!(matches!(
            desktop.process(
                DesktopEvent::Menu {
                    id: "lock".into(),
                    checked: None
                },
                LockPolicy::OnRestart
            ),
            Some(AppEvent::Lock)
        ));
        assert!(
            desktop
                .process(
                    DesktopEvent::NotificationActivated(1),
                    LockPolicy::OnRestart
                )
                .is_none()
        );
        assert!(matches!(
            desktop.process(DesktopEvent::NotificationFailed(1), LockPolicy::OnRestart),
            Some(AppEvent::Notice(_))
        ));
    }
    #[test]
    fn session_probe_falls_back_outside_the_desktop_lifetime() {
        let (desktop, extension) = integration(Default::default());
        let probe = desktop.session_probe();
        let check = || {
            for policy in [LockPolicy::Session, LockPolicy::SystemIdle] {
                let status = probe(policy);
                assert!(!status.monitoring);
                assert_eq!(status.idle, None);
            }
        };
        check();
        drop(extension);
        check();
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    #[ignore = "requires an interactive native desktop session"]
    fn native_system_idle_is_readable_from_a_worker() {
        let (desktop, extension) = integration(Default::default());
        let handle = desktop.native.handle();
        let worker = handle.clone();
        let idle = std::thread::spawn(move || worker.system_idle_time())
            .join()
            .unwrap();
        assert!(idle.is_some(), "native system idle reading unavailable");
        drop(extension);
        assert_eq!(handle.system_idle_time(), None);
    }

    #[test]
    fn native_session_events_follow_the_saved_lock_policy() {
        let (mut desktop, _) = integration(Default::default());
        for event in [SessionEvent::ScreenLocked, SessionEvent::Suspending] {
            assert!(
                desktop
                    .process(DesktopEvent::Session(event), LockPolicy::OnRestart)
                    .is_none()
            );
            for policy in [
                LockPolicy::Session,
                LockPolicy::AppIdle,
                LockPolicy::SystemIdle,
            ] {
                assert!(matches!(
                    desktop.process(DesktopEvent::Session(event), policy),
                    Some(AppEvent::Lock)
                ));
            }
        }
    }

    #[test]
    fn desktop_preferences_are_small_and_do_not_accept_account_fields() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.json");
        std::fs::write(&path, r#"{"closeToTray":false,"sshNotifications":false}"#).unwrap();
        let preferences = load_preferences(&path).unwrap();
        assert!(!preferences.close_to_tray && !preferences.ssh_notifications);
        std::fs::write(&path, r#"{"password":"unsupported"}"#).unwrap();
        assert!(load_preferences(&path).is_none());
        std::fs::write(&path, vec![b' '; 16_385]).unwrap();
        assert!(load_preferences(&path).is_none());
    }

    #[test]
    fn tray_keyhole_is_white_in_color_and_cut_out_in_the_menu_bar() {
        for template in [false, true] {
            let image = tray_image(template);
            assert_eq!((image.width, image.height), (32, 32));
            assert_eq!(image.macos_template, template);
            assert_eq!(image.rgba.len(), 32 * 32 * 4);
            let pixels = image.rgba.as_chunks::<4>().0;
            assert_eq!(pixels[0][3], 0);
            assert_eq!(pixels[13 * 32 + 7][3], 255);
            for y in [13, 20] {
                assert_eq!(
                    pixels[y * 32 + 16],
                    if template { [0; 4] } else { [255; 4] }
                );
            }
        }
    }
}
