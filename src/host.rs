//! Native host owns all workers. Workers receive values, never references to UI state.
use crate::{
    appearance::Appearance,
    logging::{Action, FlightRecorder, RECORDER_TARGET, Status},
    model::{HostCommand, Warden},
};
use plico_desktop::{EffectPayload, EffectQueue, EffectRequest};
use plico_tree::TreeView;
use plicowarden_sdk::{Client, Wake};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};

pub struct Host {
    pub app: Warden,
    quick: crate::ui::Bridge,
    quick_copy: Option<u64>,
    desktop: Option<crate::desktop::DesktopHost>,
    flight_recorder: Option<FlightRecorder>,
    flight_export_tx: mpsc::Sender<Result<bool, &'static str>>,
    flight_export_rx: mpsc::Receiver<Result<bool, &'static str>>,
    effects: EffectQueue,
    client: Option<Client>,
    icon_loader: Option<plicowarden_sdk::icons::IconLoader>,
    icon_cache: std::collections::HashMap<String, Option<plico::ImageAsset>>,
    icon_pending: std::collections::HashSet<String>,
    transfer_generation: u64,
    transfer_tx: mpsc::Sender<(u64, Option<plicowarden_sdk::Request>)>,
    transfer_rx: mpsc::Receiver<(u64, Option<plicowarden_sdk::Request>)>,
    wake: Wake,
    settings_path: Option<PathBuf>,
    security_path: Option<PathBuf>,
    security_tx: mpsc::Sender<(crate::security::SecuritySettings, Result<(), String>)>,
    security_rx: mpsc::Receiver<(crate::security::SecuritySettings, Result<(), String>)>,
    settings_tx: mpsc::Sender<Result<(), String>>,
    settings_rx: mpsc::Receiver<Result<(), String>>,
    auth_poll_at: Option<std::time::Instant>,
    auth_poll_in_flight: bool,
}
impl Host {
    pub fn new(app: Warden, preferences: bool) -> Self {
        let (settings_tx, settings_rx) = mpsc::channel();
        let (transfer_tx, transfer_rx) = mpsc::channel();
        let (security_tx, security_rx) = mpsc::channel();
        let (flight_export_tx, flight_export_rx) = mpsc::channel();
        let mut host = Self {
            app,
            desktop: None,
            quick: Default::default(),
            quick_copy: None,
            flight_recorder: None,
            flight_export_tx,
            flight_export_rx,
            effects: EffectQueue::default(),
            client: None,
            icon_loader: None,
            icon_cache: Default::default(),
            icon_pending: Default::default(),
            transfer_generation: 0,
            transfer_tx,
            transfer_rx,
            wake: Arc::new(|| {}),
            settings_path: Appearance::path(),
            security_path: crate::security::path(),
            security_tx,
            security_rx,
            settings_tx,
            settings_rx,
            auth_poll_at: None,
            auth_poll_in_flight: false,
        };
        if preferences && let Some(path) = &host.settings_path {
            match Appearance::load(path) {
                Ok(value) => host.app.appearance = value,
                Err(_) => {
                    host.app.notice =
                        "Saved appearance could not be read. Defaults are active.".into()
                }
            }
        }
        if preferences {
            host.app.custom_titlebar = host.app.appearance.custom_titlebar;
        }
        if preferences && let Some(path) = &host.security_path {
            match crate::security::load(path) {
                Ok(settings) => {
                    host.app.settings.security = settings;
                    host.app.settings.active_security = settings;
                }
                Err(_) => {
                    // Corrupt or unreadable preferences must not silently remove an idle limit.
                    host.app.settings.security.lock_policy =
                        plicowarden_sdk::security::LockPolicy::AppIdle;
                    host.app.settings.active_security = host.app.settings.security;
                    host.app.notice =
                        "Security settings unreadable. App inactivity lock is active.".into()
                }
            }
        }
        if preferences && let Some(root) = plicowarden_sdk::cache::directory() {
            match plicowarden_sdk::cache::accounts(&root) {
                Ok(accounts) => {
                    host.app.saved_accounts = accounts;
                    let pins = plicowarden_sdk::PinSessions::restore(&root);
                    if let Ok(sessions) = &pins {
                        host.app.pins = sessions.clone();
                    }
                    if let Some(account) = host.app.saved_accounts.first().cloned() {
                        host.app.choose_account(&account);
                    }
                    if let Err(error) = pins {
                        host.app.notice = error;
                    }
                }
                Err(error) => host.app.notice = error,
            }
        }
        host.app.zoom.set(host.app.appearance.ui_scale);
        host
    }
    fn cache_site_icon(&mut self, url: String, bytes: Option<&[u8]>) {
        self.icon_pending.remove(&url);
        self.icon_cache
            .insert(url, bytes.map(plico::ImageAsset::from_bytes));
    }

    fn poll_site_icons(&mut self) -> bool {
        if !self.app.session.authenticated || !self.app.appearance.site_icons {
            if self.icon_loader.is_none() && self.icon_cache.is_empty() {
                return false;
            }
            for item in &mut self.app.session.items {
                item.icon = None;
            }
            self.icon_loader = None;
            self.icon_cache.clear();
            self.icon_pending.clear();
            return true;
        }
        let mut changed = false;
        while let Some((url, bytes)) = self
            .icon_loader
            .as_ref()
            .and_then(|loader| loader.try_recv())
        {
            self.cache_site_icon(url, bytes.as_deref());
            changed = true;
        }
        for item in &mut self.app.session.items {
            let Some(url) = &item.icon_url else { continue };
            if let Some(icon) = self.icon_cache.get(url) {
                if item.icon.is_none() {
                    item.icon = icon.clone();
                }
                continue;
            }
            if self.icon_pending.contains(url) {
                continue;
            }
            if self.icon_cache.len() + self.icon_pending.len() >= 512 {
                break;
            }
            if self.icon_loader.is_none() {
                self.icon_loader = plicowarden_sdk::icons::IconLoader::new(self.wake.clone());
            }
            if self
                .icon_loader
                .as_ref()
                .is_some_and(|loader| loader.request(url.clone()))
            {
                self.icon_pending.insert(url.clone());
            } else {
                break;
            }
        }
        changed
    }
    pub fn with_desktop(mut self, desktop: crate::desktop::DesktopHost) -> Self {
        self.desktop = Some(desktop);
        self
    }
    pub fn with_flight_recorder(mut self, recorder: Option<FlightRecorder>) -> Self {
        if let Some(recorder) = &recorder {
            self.app.settings.flight_status = recorder.status();
        }
        self.flight_recorder = recorder;
        self
    }

    fn flight_action(&mut self, action: Action) {
        let Some(recorder) = &self.flight_recorder else {
            return;
        };
        if self.app.settings.flight_exporting {
            return;
        }
        self.app.settings.flight_feedback = None;
        match action {
            Action::Start => {
                if recorder.start().is_err() {
                    self.app.settings.flight_feedback = Some("Could not start recording.");
                }
            }
            Action::Stop => recorder.stop(),
            Action::Discard => {
                if recorder.discard().is_err() {
                    self.app.settings.flight_feedback = Some("Could not discard the recording.");
                }
            }
            Action::Export => {
                self.app.settings.flight_exporting = true;
                let recorder = recorder.clone();
                let tx = self.flight_export_tx.clone();
                let wake = self.wake.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(recorder.export());
                    wake();
                });
            }
        }
        self.app.settings.flight_status = recorder.status();
    }
    pub fn with_settings_path(mut self, path: PathBuf) -> Self {
        self.settings_path = Some(path);
        self
    }
    pub fn with_security_path(mut self, path: PathBuf) -> Self {
        self.security_path = Some(path);
        self
    }
    pub(crate) fn note_activity(&self) {
        if let Some(client) = &self.client {
            client.note_activity();
        }
    }

    pub fn window_factory(&self) -> plico_desktop::FrameSourceFactory {
        self.quick.factory()
    }
    fn flush(&mut self) {
        if !self.app.session.authenticated
            || self.app.search_blocked()
            || !self.app.appearance.global_shortcuts
        {
            self.quick.dismiss();
        }
        if let Some(desktop) = &self.desktop {
            let enabled = self.app.appearance.global_shortcuts;
            if desktop
                .shortcuts_enabled
                .swap(enabled, std::sync::atomic::Ordering::Relaxed)
                != enabled
            {
                self.app.settings.shortcut_status.clear();
                self.app.settings.shortcut_triggers = None;
                (self.wake)();
            }
        }
        for command in std::mem::take(&mut self.app.commands) {
            match command {
                HostCommand::FlightRecorder(action) => self.flight_action(action),
                HostCommand::SaveSecurity(settings) => {
                    let path = self.security_path.clone();
                    let tx = self.security_tx.clone();
                    let wake = self.wake.clone();
                    std::thread::spawn(move || {
                        let result = path
                            .ok_or_else(|| {
                                "The application data directory is unavailable.".to_owned()
                            })
                            .and_then(|path| {
                                crate::security::save(&path, settings)
                                    .map_err(|error| error.to_string())
                            });
                        let _ = tx.send((settings, result));
                        wake();
                    });
                }
                HostCommand::ScanQr { clipboard, send } => {
                    let wake = self.wake.clone();
                    std::thread::spawn(move || {
                        let result = if clipboard {
                            Some(plicowarden_sdk::qr::clipboard())
                        } else {
                            rfd::FileDialog::new()
                                .add_filter("QR image", &["png", "jpg", "jpeg"])
                                .pick_file()
                                .map(|path| plicowarden_sdk::qr::file(&path))
                        };
                        let _ = send.send(result);
                        wake();
                    });
                }
                HostCommand::Transfer(intent) => {
                    self.transfer_generation = self.transfer_generation.wrapping_add(1);
                    let generation = self.transfer_generation;
                    let tx = self.transfer_tx.clone();
                    let wake = self.wake.clone();
                    std::thread::spawn(move || {
                        let request = intent.choose_file();
                        let _ = tx.send((generation, request));
                        wake();
                    });
                }
                HostCommand::CopyError(text) => {
                    self.effects.push(EffectPayload::ClipboardWrite { text });
                }
                HostCommand::Window(command) => {
                    self.effects.push(EffectPayload::WindowControl {
                        window_id: None,
                        command,
                    });
                }
                HostCommand::SshDecision { id, allow } => {
                    if let Some(client) = &self.client
                        && let Err(error) =
                            client.send(0, plicowarden_sdk::Request::SshDecision { id, allow })
                    {
                        self.app.error = error.to_string();
                    }
                }
                HostCommand::Disconnect => {
                    tracing::info!(target: RECORDER_TARGET, "Vault session closed");
                    self.transfer_generation = self.transfer_generation.wrapping_add(1);
                    self.app.session.transfer_dialog = false;
                    self.auth_poll_at = None;
                    self.auth_poll_in_flight = false;
                    self.client.take();
                }
                HostCommand::Account { ticket, request } => {
                    let operation = match request.as_ref() {
                        plicowarden_sdk::Request::Login { .. } => Some("sign_in_or_unlock"),
                        plicowarden_sdk::Request::Reconnect { .. } => Some("reconnect"),
                        plicowarden_sdk::Request::LoginWithDevice(_) => Some("device_sign_in"),
                        plicowarden_sdk::Request::UnlockBiometric(_) => Some("biometric_unlock"),
                        plicowarden_sdk::Request::TwoFactor(_) => Some("verify_sign_in"),
                        plicowarden_sdk::Request::Sync => Some("sync"),
                        plicowarden_sdk::Request::BackgroundSync => Some("background_sync"),
                        _ => None,
                    };
                    if let Some(operation) = operation {
                        tracing::info!(target: RECORDER_TARGET, operation, "Account operation requested");
                    }
                    let settings = self.app.settings.active_security;
                    let client = self.client.get_or_insert_with(|| {
                        let probe = self
                            .desktop
                            .as_ref()
                            .map(crate::desktop::DesktopHost::session_probe);
                        let client =
                            Client::with_session_probe(settings, self.app.pins.clone(), probe);
                        client.set_wake(Arc::clone(&self.wake));
                        client
                    });
                    if let Err(error) = client.send(ticket, *request) {
                        self.app.apply(plicowarden_sdk::Event {
                            ticket,
                            result: Err(error.to_string()),
                        });
                    }
                }
                HostCommand::SaveAppearance(value) => {
                    let path = self.settings_path.clone();
                    let tx = self.settings_tx.clone();
                    let wake = Arc::clone(&self.wake);
                    std::thread::spawn(move || {
                        let result = path
                            .ok_or_else(|| "The application data directory is unavailable.".into())
                            .and_then(|path| value.save(&path).map_err(|error| error.to_string()));
                        let _ = tx.send(result);
                        wake();
                    });
                }
            }
        }
    }
}
impl TreeView for Host {
    fn discard_declaration(&mut self) {
        self.app.commands.clear();
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }
    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        self.poll_site_icons();
        if matches!(self.app.settings.flight_status, Status::Recording(_))
            && let Some(recorder) = &self.flight_recorder
        {
            self.app.settings.flight_status = recorder.status();
        }
        self.app.show(ui);
    }
    fn theme(&self) -> plico::Theme {
        self.app.theme()
    }
    fn commit_declaration(&mut self) -> bool {
        let previous = (
            self.app.settings.flight_status,
            self.app.settings.flight_feedback,
            self.app.settings.flight_exporting,
        );
        self.flush();
        previous
            != (
                self.app.settings.flight_status,
                self.app.settings.flight_feedback,
                self.app.settings.flight_exporting,
            )
    }
    fn on_unhandled_key(
        &mut self,
        key: &plico_renderer::KeyEvent,
        now: std::time::Duration,
    ) -> bool {
        let handled = self.app.on_unhandled_key(key, now);
        self.flush();
        handled
    }
    fn set_wake_callback(&mut self, wake: plico_renderer::WakeCallback) {
        if let Some(desktop) = &self.desktop {
            desktop.set_wake(wake.clone());
        }
        self.wake = wake;
        if let Some(loader) = &self.icon_loader {
            loader.set_wake(self.wake.clone());
        }
        if let Some(client) = &self.client {
            client.set_wake(Arc::clone(&self.wake));
        }
    }
    fn poll_updates(&mut self) -> bool {
        let mut changed = self.poll_site_icons();
        // The receiver belongs to this draft. Cancelling or locking drops it.
        if let Some(editor) = self.app.session.editor.as_mut()
            && let Some(rx) = &editor.qr
            && let Some(result) = match rx.try_recv() {
                Ok(scan) => Some(scan),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some(Some(Err("Could not read the QR image.")))
                }
            }
        {
            editor.qr = None;
            changed = true;
            if editor.kind == "login" {
                let buffer = editor.buffer("totp", true, false);
                match result {
                    Some(Ok(uri)) if buffer.with_value(str::is_empty) => {
                        buffer.set(uri);
                        self.app.error.clear();
                    }
                    Some(Err(message)) => self.app.error = message.into(),
                    _ => {}
                }
            }
        }
        while let Ok(result) = self.flight_export_rx.try_recv() {
            self.app.settings.flight_exporting = false;
            self.app.settings.flight_feedback = match result {
                Ok(true) => Some("Recording saved."),
                Ok(false) => None,
                Err(error) => Some(error),
            };
            changed = true;
        }
        if self.app.session.authenticated
            && !self.auth_poll_in_flight
            && self
                .auth_poll_at
                .is_none_or(|at| at.elapsed() >= std::time::Duration::from_secs(30))
            && let Some(client) = &self.client
            && client
                .send(0, plicowarden_sdk::Request::PendingAuthRequests)
                .is_ok()
        {
            self.auth_poll_at = Some(std::time::Instant::now());
            self.auth_poll_in_flight = true;
        }
        while let Some(event) = self
            .desktop
            .as_mut()
            .and_then(|desktop| desktop.try_recv(self.app.settings.active_security.lock_policy))
        {
            match event {
                crate::desktop::AppEvent::Lock => self.app.lock(),
                crate::desktop::AppEvent::Search => {
                    if self.app.session.authenticated
                        && !self.app.search_blocked()
                        && self.app.appearance.global_shortcuts
                    {
                        self.app.notifications.open = false;
                        self.app.session.palette.modal_open = false;
                        self.quick
                            .open(&self.app, self.wake.clone(), &mut self.effects);
                    } else {
                        self.app.global_search();
                        self.app
                            .commands
                            .push(HostCommand::Window(plico_renderer::WindowCommand::Show));
                    }
                }
                crate::desktop::AppEvent::ShortcutTriggers(triggers) => {
                    self.app.settings.shortcut_triggers = Some(triggers);
                }
                crate::desktop::AppEvent::ShortcutStatus(status) => {
                    self.app.settings.shortcut_triggers = None;
                    self.app.settings.shortcut_status = status
                }
                crate::desktop::AppEvent::Notice(message) => self.app.notice = message,
            }
            self.flush();
            changed = true;
        }
        while let Some(event) = self.client.as_ref().and_then(Client::try_recv) {
            let auth_poll = event.ticket == 0
                && matches!(
                    &event.result,
                    Ok(plicowarden_sdk::Reply::AuthRequests(_)) | Err(_)
                );
            if auth_poll {
                self.auth_poll_in_flight = false;
                let wake = Arc::clone(&self.wake);
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    wake();
                });
                if event.result.is_err() {
                    continue;
                }
            }
            let previous = self.app.session.ssh.approvals.len();
            let previous_auth = self.app.session.auth_requests.len();
            let reload_accounts = matches!(
                &event.result,
                Ok(plicowarden_sdk::Reply::Login(_))
                    | Ok(plicowarden_sdk::Reply::Snapshot(_))
                    | Ok(plicowarden_sdk::Reply::BackgroundSnapshot(_))
                    | Ok(plicowarden_sdk::Reply::BiometricConfigured(_))
            );
            let had_browser_request = self.app.session.browser_approval.is_some();
            let quick_failure = self.quick_copy == Some(event.ticket) && event.result.is_err();
            if self.quick_copy == Some(event.ticket) {
                self.quick_copy = None;
            }
            let confirming = self.app.session.item_confirmation.dialog;
            if reload_accounts {
                self.quick.dismiss();
            }
            self.app.apply(event);
            if quick_failure || (!confirming && self.app.session.item_confirmation.dialog) {
                self.app
                    .commands
                    .push(HostCommand::Window(plico_renderer::WindowCommand::Show));
            }
            if !had_browser_request
                && self.app.session.browser_approval.is_some()
                && let Some(desktop) = &self.desktop
            {
                desktop.notify_browser();
            }
            if reload_accounts
                && let Some(root) = plicowarden_sdk::cache::directory()
                && let Ok(accounts) = plicowarden_sdk::cache::accounts(&root)
            {
                self.app.saved_accounts = accounts;
            }
            if self.app.session.ssh.approvals.len() > previous
                && let Some(desktop) = &self.desktop
            {
                desktop.notify_ssh();
            }
            if self.app.session.auth_requests.len() > previous_auth
                && let Some(desktop) = &self.desktop
            {
                desktop.notify_sign_in();
            }
            changed = true;
        }
        while let Ok(result) = self.settings_rx.try_recv() {
            self.app.settings.saving = false;
            match result {
                Ok(()) => self.app.notice = "Appearance saved.".into(),
                Err(error) => self.app.error = error,
            }
            changed = true;
        }
        while let Ok((settings, result)) = self.security_rx.try_recv() {
            self.app.settings.security_saving = false;
            match result {
                Ok(()) => {
                    self.app.settings.active_security = settings;
                    self.app.notice = "Security settings saved.".into();
                    if let Some(client) = &self.client
                        && client
                            .send(0, plicowarden_sdk::Request::ConfigureSecurity(settings))
                            .is_err()
                    {
                        self.app.error =
                            "Saved security settings will apply the next time you connect.".into();
                    }
                }
                Err(error) => self.app.error = error,
            }
            changed = true;
        }
        while let Ok((generation, request)) = self.transfer_rx.try_recv() {
            if generation != self.transfer_generation
                || !self.app.session.authenticated
                || !self.app.session.transfer_dialog
            {
                continue;
            }
            self.app.session.transfer_dialog = false;
            if let Some(request) = request {
                self.app.request(request);
            } else {
                self.app.notice = "File selection cancelled.".into();
            }
            changed = true;
        }
        if let Some((id, field)) = self.quick.selection()
            && self.app.session.authenticated
            && !self.app.search_blocked()
            && self.app.appearance.global_shortcuts
            && self.app.session.items.iter().any(|item| {
                item.id == id
                    && item.kind == "login"
                    && !item.deleted
                    && !item.archived
                    && (field != "totp" || item.has_totp)
            })
        {
            self.note_activity();
            self.app.request(plicowarden_sdk::Request::CopyField {
                id,
                field: field.into(),
            });
            self.quick_copy = self.app.pending;
            changed = true;
        }
        self.flush();
        changed
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Revoke the signing gate synchronously, including native application quit.
        self.client.take();
        self.app.lock();
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    #[test]
    fn completed_site_icons_share_bytes_and_cache_missing_results() {
        let mut app = Warden::default();
        app.session.authenticated = true;
        app.appearance.site_icons = true;
        let url = "https://icons.example.invalid/shared";
        for item in &mut app.session.items {
            item.icon_url = Some(url.to_owned());
            item.icon = None;
        }
        let mut host = Host::new(app, false);
        let missing = "https://icons.example.invalid/missing";
        host.icon_pending
            .extend([url.to_owned(), missing.to_owned()]);
        host.cache_site_icon(url.to_owned(), Some(&[0, 127, 128, 255]));
        host.cache_site_icon(missing.to_owned(), None);
        host.poll_site_icons();
        let icon = host.icon_cache[url].as_ref().unwrap();
        assert_eq!(icon.data(), &[0, 127, 128, 255]);
        assert!(host.icon_cache[missing].is_none());
        assert!(!host.app.session.items.is_empty());
        for item in &host.app.session.items {
            assert!(std::ptr::eq(
                item.icon.as_ref().unwrap().data(),
                icon.data()
            ));
        }
        assert!(host.icon_loader.is_none());
        assert!(host.icon_pending.is_empty());
    }

    #[test]
    fn disabling_icons_clears_cached_images_without_starting_a_worker() {
        let mut app = Warden::default();
        app.session.authenticated = true;
        app.appearance.site_icons = false;
        let url = "https://icons.example.invalid/test".to_owned();
        app.session.items[0].icon_url = Some(url.clone());
        let mut host = Host::new(app, false);
        host.icon_cache.insert(url.clone(), None);
        host.icon_pending.insert(url);
        assert!(host.poll_site_icons());
        assert!(host.icon_cache.is_empty() && host.icon_pending.is_empty());
        assert!(!host.poll_site_icons());
        assert!(host.icon_loader.is_none());
    }
    #[test]
    fn stale_file_dialog_results_cannot_reuse_a_disconnected_session() {
        let mut app = Warden::default();
        app.session.authenticated = true;
        app.session.transfer_dialog = true;
        let mut host = Host::new(app, false);
        host.transfer_generation = 2;
        host.transfer_tx
            .send((1, Some(plicowarden_sdk::Request::Sync)))
            .unwrap();
        host.poll_updates();
        assert!(!host.app.busy);
        assert!(host.client.is_none());
        host.app.lock();
        host.flush();
        host.transfer_tx
            .send((2, Some(plicowarden_sdk::Request::Sync)))
            .unwrap();
        host.poll_updates();
        assert!(!host.app.busy);
        assert!(host.client.is_none());
    }
}
