//! GPL-3.0-only Rust frontend of Warden, aligned with the independent C# app.
pub mod appearance;
mod bulk;
pub mod desktop;
pub mod desktop_source;
pub mod display;
pub use plicowarden_sdk::generator;
pub mod host;
pub mod i18n;
mod icons;
#[doc(hidden)]
pub mod logging;
pub mod login_progress;
mod lucide_icons;
pub mod model;
pub mod preview;
mod reprompt;
pub mod security;
mod settings_schema;
mod shortcuts;
pub mod transfer;
mod ui;
pub use model::Warden;
mod vault_schema;

impl plico_tree::TreeView for Warden {
    fn show(&mut self, ui: &mut plico_tree::Ui<'_>) {
        self.frame_time = ui.time();
        self.appearance.ui_scale = self.zoom.factor();
        self.appearance.language.provide(ui, |ui| self.show_ui(ui));
    }
    fn theme(&self) -> plico::Theme {
        ui::vault_style::theme(self.appearance.theme.is_dark(self.system_dark))
    }
    fn on_unhandled_key(&mut self, key: &plico::KeyEvent, _now: std::time::Duration) -> bool {
        if self.session.browser_approval.is_some() && !matches!(key.key.as_str(), "l" | "L") {
            return false;
        }
        if key.phase == plico::KeyPhase::Down
            && !key.synthetic
            && !key.repeat
            && key.modifiers == plico::Modifiers::PRIMARY
        {
            self.notifications.open = false;
            match key.key.as_str() {
                "f" | "F" => {
                    self.session.palette.open();
                    return true;
                }
                "k" | "K" => {
                    if self.session.palette.modal_open {
                        self.session.palette.modal_open = false;
                    } else {
                        self.settings.open = false;
                        self.session.palette.open();
                    }
                    return true;
                }
                "," => {
                    self.session.palette.modal_open = false;
                    self.settings.open = !self.settings.open;
                    return true;
                }
                "g" | "G" => {
                    self.session.palette.modal_open = false;
                    self.settings.open = false;
                    self.open_generator();
                    return true;
                }
                "r" | "R" if cfg!(target_os = "macos") && self.start_vault_sync() => {
                    self.session.palette.modal_open = false;
                    return true;
                }
                "n" | "N"
                    if self.session.authenticated
                        && !self.busy
                        && self.session.editor.is_none() =>
                {
                    self.session.palette.modal_open = false;
                    self.settings.open = false;
                    self.session.editor = Some(crate::model::Editor::new());
                    return true;
                }
                "l" | "L" if self.session.authenticated => {
                    self.session.palette.modal_open = false;
                    self.lock();
                    return true;
                }
                "u" | "U" if self.copy_selected_login_field("username") => return true,
                "p" | "P" if self.copy_selected_login_field("password") => return true,
                "t" | "T" if self.copy_selected_login_field("totp") => return true,
                _ => {}
            }
        }
        if key.phase == plico::KeyPhase::Down
            && !key.synthetic
            && key.modifiers.is_empty()
            && !self.router.show(model::Page::Login)
            && !self.router.show(model::Page::Send)
            && !self.router.show(model::Page::Health)
            && !self.settings.open
            && self.session.editor.is_none()
            && !self.session.palette.modal_open
        {
            match key.key.as_str() {
                "ArrowDown" if self.move_selection(1) => return true,
                "ArrowUp" if self.move_selection(-1) => return true,
                _ => {}
            }
        }
        key.phase == plico::KeyPhase::Down
            && !key.synthetic
            && key.modifiers.is_empty()
            && self.handle_plain_key(&key.key)
    }
}

impl Warden {
    fn handle_plain_key(&mut self, key: &str) -> bool {
        if key == "Escape" && self.notifications.open {
            self.notifications.open = false;
            return true;
        }
        if key == "Escape" && !self.busy {
            if self.session.bulk.mode {
                self.session.bulk.mode = false;
                self.session.bulk.selected.clear();
                self.session.bulk.modal_open = false;
                return true;
            }
            if self.router.show(model::Page::Login) {
                if self.login.environment_open {
                    self.login.environment_open = false;
                    return true;
                }
                if self.login.password_step || !self.login.factors.is_empty() {
                    self.back_to_email();
                    return true;
                }
            }
            if let Some(approval) = self.session.ssh.approvals.front() {
                self.decide_ssh(approval.id, false);
                return true;
            }
            if self.session.editor.is_some() {
                self.session.editor = None;
                return true;
            }
            if self.settings.open {
                self.settings.open = false;
                return true;
            }
            if self.router.show(model::Page::Send)
                && !self.session.transfer_dialog
                && self.session.sends.cancel()
            {
                self.error.clear();
                return true;
            }
        }
        false
    }
}
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreviewConfig {
    pub screen: String,
    pub query: String,
    pub filter: Option<String>,
    pub selected: Option<String>,
    /// Accepted for older capture plans. All windows now use solid backgrounds.
    pub opaque: bool,
    #[serde(alias = "native_titlebar")]
    pub custom_titlebar: bool,
}
impl Default for PreviewConfig {
    fn default() -> Self {
        Self {
            screen: String::new(),
            query: String::new(),
            filter: None,
            selected: None,
            opaque: false,
            custom_titlebar: true,
        }
    }
}
fn synthetic_agent_path() -> &'static str {
    if cfg!(windows) {
        r"\\.\pipe\plicowarden-preview"
    } else {
        "/synthetic/plicowarden/agent.sock"
    }
}

impl PreviewConfig {
    pub fn app(&self) -> Warden {
        let mut app = Warden::default();
        // Reference fixtures intentionally use 100% density on every platform.
        app.zoom.set(1.);
        app.appearance.language = crate::i18n::Language::English;
        app.custom_titlebar = self.custom_titlebar;
        app.session.search.query = self.query.clone();
        if let Some(filter) = &self.filter {
            app.session.filter = filter.clone();
        }
        if let Some(selected) = &self.selected {
            app.session.selected = selected.clone();
        }
        match self.screen.as_str() {
            "syncing" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.busy = true;
                app.login.progress.begin_sync();
            }
            "accounts" => {
                for server in ["https://one.example.invalid", "https://two.example.invalid"] {
                    let config = plicowarden_sdk::service::LoginRequest {
                        email: "same@example.invalid".into(),
                        region: "self-hosted".into(),
                        server_url: Some(server.into()),
                        server_config: None,
                    };
                    app.saved_accounts
                        .push(plicowarden_sdk::cache::SavedAccount {
                            id: plicowarden_sdk::cache::account_id(&config)
                                .expect("valid synthetic account"),
                            config,
                            cached_at: 123,
                            biometric_unlock: false,
                        });
                }
                app.session.active_account_id =
                    app.saved_accounts.first().map(|account| account.id.clone());
                app.accounts_modal_open = true;
            }
            "ssh-approval" => {
                // Synthetic preview only: no host/client, worker, socket or real key.
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.settings.open = true;
                app.settings.tab = "ssh".into();
                app.session.ssh.socket = Some(synthetic_agent_path().into());
                app.apply(plicowarden_sdk::Event {
                    ticket: 0,
                    result: Ok(plicowarden_sdk::Reply::SshApproval(
                        plicowarden_sdk::ssh_agent::Approval {
                            id: 1,
                            name: "Synthetic SSH key".into(),
                            fingerprint: "SHA256:synthetic-preview-not-a-real-fingerprint".into(),
                            process_id: Some(1234),
                        },
                    )),
                });
            }
            "login-approval" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.login.region = "self-hosted".into();
                app.login.server = "https://vault.example.invalid".into();
                app.apply(plicowarden_sdk::Event {
                    ticket: 0,
                    result: Ok(plicowarden_sdk::Reply::AuthRequests(vec![
                        plicowarden_sdk::service::AuthRequest {
                            id: "018f767d-6d67-7b5a-a281-9a54fd2f15b7".into(),
                            device_type: "Firefox extension on Linux".into(),
                            ip_address: "203.0.113.42".into(),
                            country: Some("Hong Kong".into()),
                            created: Some("2026-11-12T08:30:00Z".into()),
                            fingerprint: "paperweight-rinsing-pavilion-uncooked-unicycle".into(),
                        },
                    ])),
                });
            }
            "ssh-history" => {
                // Synthetic preview only: fixed public metadata, no worker or key.
                use plicowarden_sdk::ssh_agent::{AccessRecord, Outcome};
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.settings.open = true;
                app.settings.tab = "ssh".into();
                app.session.ssh.view = crate::model::SSH_HISTORY;
                app.session.ssh.socket = Some(synthetic_agent_path().into());
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|elapsed| elapsed.as_secs() as i64)
                    .unwrap_or(0);
                for (id, name, outcome, age, process_id) in [
                    (1, "Synthetic SSH key", Outcome::Allowed, 15, Some(4242)),
                    (2, "Synthetic SSH key", Outcome::Denied, 180, Some(4242)),
                    (3, "Release signing key", Outcome::TimedOut, 7200, None),
                    (4, "Synthetic SSH key", Outcome::Locked, 90000, Some(31337)),
                ] {
                    app.session.ssh.history.push(AccessRecord {
                        id,
                        name: name.into(),
                        fingerprint: format!("SHA256:synthetic-preview-{id}"),
                        process_id,
                        outcome,
                        at: now - age,
                    });
                }
            }
            "transfer" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.transfer_modal_open = true;
            }
            "folders" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.folders = vec![
                    plicowarden_sdk::service::VaultFolder {
                        id: "00000000-0000-4000-8000-000000000001".into(),
                        name: "Work".into(),
                    },
                    plicowarden_sdk::service::VaultFolder {
                        id: "00000000-0000-4000-8000-000000000002".into(),
                        name: "Work/Backend".into(),
                    },
                    plicowarden_sdk::service::VaultFolder {
                        id: "00000000-0000-4000-8000-000000000003".into(),
                        name: "Work/Frontend".into(),
                    },
                    plicowarden_sdk::service::VaultFolder {
                        id: "00000000-0000-4000-8000-000000000004".into(),
                        name: "Personal".into(),
                    },
                ];
                for item in &mut app.session.items {
                    item.folder = (item.id == "github")
                        .then(|| "00000000-0000-4000-8000-000000000001".into());
                    if item.id == "notion" {
                        item.folder = Some("00000000-0000-4000-8000-000000000002".into());
                    }
                }
                app.session.details = Some(synthetic_folder_details());
            }
            "bulk" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
            }
            "ssh-key" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.set_filter("SSH Keys");
                app.session.selected = "ssh".into();
                app.session.details = Some(synthetic_ssh_details());
            }
            "many-folders" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.folders = (0..24)
                    .map(|index| plicowarden_sdk::service::VaultFolder {
                        id: format!("00000000-0000-4000-8000-00000000{index:04}"),
                        name: format!("Work/Project {index:02}"),
                    })
                    .collect();
                app.session.folders_modal_open = true;
            }
            "notifications" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.ssh.socket = Some(synthetic_agent_path().into());
                app.notifications.push(
                    crate::model::NotificationKind::Error,
                    "Background sync failed",
                    "The local vault is still available; retry when the network returns.",
                    None,
                );
                app.notifications.push(
                    crate::model::NotificationKind::SessionExpired,
                    "Session expired",
                    "Sign in again to continue syncing this vault.",
                    None,
                );
                app.notifications.push(
                    crate::model::NotificationKind::LoginRequest,
                    "Device signing request",
                    "Studio workstation · SHA256:synthetic-preview-notification",
                    Some(7),
                );
                app.notifications.open = true;
            }
            "empty" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.items.clear();
                app.session.folders.clear();
                app.session.selected.clear();
                app.session.filter = "All Items".into();
                app.session.details = None;
            }
            "fields" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.selected = "github".into();
                app.session.details = Some(synthetic_fields_details());
            }
            "totp" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.set_filter("All Items");
                app.session.selected = "github".into();
                app.session.details = Some(synthetic_totp_details());
                app.session.totp.code = Some(plicowarden_sdk::service::TotpCode {
                    code: "522 719".into(),
                    period: 30,
                    expires_at: 0,
                    valid_for: 30,
                });
                app.session.totp.code_received_at = Some(std::time::Duration::ZERO);
            }
            "card" => {
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.set_filter("Cards");
                app.session.selected = "amex".into();
                app.session.details = Some(synthetic_card_details());
            }
            "settings" => app.settings.open = true,
            "palette" => app.session.palette.modal_open = true,
            "statistics" => {
                app.settings.open = true;
                app.settings.tab = "stats".into();
            }
            "browser-approval" => {
                use plicowarden_sdk::service::browser::{Approval, Browser};
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.session.browser = Some(Browser::Chrome);
                app.session.browser_approval = Some(Approval {
                    id: "c8c8daa8-a0e9-4143-b463-666666666666".parse().unwrap(),
                    browser: Browser::Chrome,
                    unlock: true,
                    server: "https://vault.example.invalid/api".into(),
                });
            }
            "security" | "pin-setup" => {
                if self.screen == "pin-setup" {
                    let mut form = crate::security::PinSetup::start();
                    // A synthetic permit has no matching worker authorization.
                    form.authorized(Default::default());
                    app.settings.pin_setup = Some(form);
                }
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.settings.open = true;
                app.settings.tab = "security".into();
            }
            "locked" | "locked-dark" => {
                if self.screen == "locked-dark" {
                    app.appearance.theme = appearance::ThemeMode::Dark;
                }
                app.login.email = "alex@example.invalid".into();
                app.login.region = "us".into();
                let config = app.account_configuration();
                app.saved_accounts
                    .push(plicowarden_sdk::cache::SavedAccount {
                        id: plicowarden_sdk::cache::account_id(&config)
                            .expect("valid synthetic account"),
                        config,
                        cached_at: 123,
                        biometric_unlock: false,
                    });
                app.lock();
            }
            "login" => app.open_login(),
            "health" => app.open_health(),
            "chinese" => app.appearance.language = crate::i18n::Language::Chinese,
            "dark" => app.appearance.theme = appearance::ThemeMode::Dark,
            "send" => {
                use plicowarden_sdk::service::sends::{Outcome, Summary};
                app.session.authenticated = true;
                app.session.account_email = "recipe@example.invalid".into();
                app.router.replace(model::Page::Send);
                let sample = |name: &str, kind, id: &str, disabled| Summary {
                    id: serde_json::from_value(serde_json::json!(id)).unwrap(),
                    name: name.into(),
                    kind,
                    auth: "Password",
                    editable: true,
                    disabled,
                    count: 1,
                    limit: Some(3),
                    deletion: "2032-01-15T12:00:00Z".parse().unwrap(),
                    expiration: Some("2032-01-10T12:00:00Z".parse().unwrap()),
                };
                app.apply_send(Outcome::List(vec![
                    sample(
                        "Guest Wi-Fi",
                        "Text",
                        "12345678-1234-4321-8234-012345678901",
                        false,
                    ),
                    sample(
                        "Project brief",
                        "File",
                        "12345678-1234-4321-8234-012345678902",
                        false,
                    ),
                    sample(
                        "Workshop notes",
                        "Text",
                        "12345678-1234-4321-8234-012345678903",
                        true,
                    ),
                ]));
            }
            "codes" => app.open_totp(),
            "generator" => app.open_generator(),
            "editor" => app.session.editor = Some(model::Editor::new()),
            _ => {}
        }
        app
    }
}

// Synthetic UI fixture only; never constructed by the real account host.
fn synthetic_folder_details() -> plicowarden_sdk::service::ItemDetails {
    plicowarden_sdk::service::ItemDetails {
        record_fields: vec![],
        attachments: vec![],
        id: "github".into(),
        name: "GitHub".into(),
        kind: "login",
        username: Some("recipe@example.invalid".into()),
        password: None,
        uris: vec!["https://github.com".into()],
        notes: None,
        totp: None,
        cardholder_name: None,
        card_brand: None,
        card_number: None,
        card_exp_month: None,
        card_exp_year: None,
        card_code: None,
        favorite: true,
        has_password: true,
        has_totp: false,
        passkeys: Vec::new(),
        has_card_number: false,
        has_card_code: false,
        editable: true,
        folder_id: Some("00000000-0000-4000-8000-000000000001".into()),
        deleted: false,
        fields: Vec::new(),
        ssh_public_key: None,
        ssh_fingerprint: None,
        has_private_key: false,
        identity_title: None,
        first_name: None,
        middle_name: None,
        last_name: None,
        address1: None,
        address2: None,
        address3: None,
        city: None,
        state: None,
        postal_code: None,
        country: None,
        company: None,
        email: None,
        phone: None,
        ssn: None,
        passport_number: None,
        license_number: None,
        has_ssn: false,
        has_passport_number: false,
        has_license_number: false,
        password_history: vec![],
    }
}

fn synthetic_card_details() -> plicowarden_sdk::service::ItemDetails {
    let mut detail = synthetic_folder_details();
    detail.id = "amex".into();
    detail.name = "American Express".into();
    detail.kind = "card";
    detail.username = None;
    detail.password = None;
    detail.uris = Vec::new();
    detail.cardholder_name = Some("Demo User".into());
    detail.card_brand = Some("American Express".into());
    detail.card_number = Some("3782 822463 10005".into());
    detail.card_exp_month = Some("12".into());
    detail.card_exp_year = Some("2030".into());
    detail.card_code = Some("1234".into());
    detail.has_card_number = true;
    detail.has_card_code = true;
    detail.has_password = false;
    detail.has_totp = false;
    detail.editable = true;
    detail
}

fn synthetic_ssh_details() -> plicowarden_sdk::service::ItemDetails {
    let mut detail = synthetic_folder_details();
    detail.id = "ssh".into();
    detail.name = "Studio workstation".into();
    detail.kind = "ssh-key";
    detail.username = Some("demo@studio".into());
    detail.password = None;
    detail.uris = Vec::new();
    detail.folder_id = None;
    detail.has_password = false;
    detail.has_totp = false;
    detail.ssh_public_key =
        Some("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIExampleKeyForPreviewOnly demo@studio".into());
    detail.ssh_fingerprint = Some("SHA256:8f3Jc1n0YpQ2r5s7t9uVwXyZaBcDeFgHiJkLmNoPqRs".into());
    detail.has_private_key = true;
    detail
}

fn synthetic_totp_details() -> plicowarden_sdk::service::ItemDetails {
    let mut detail = synthetic_folder_details();
    detail.id = "github".into();
    detail.name = "GitHub".into();
    detail.kind = "login";
    detail.has_totp = true;
    detail.totp = Some("otpauth://totp/GitHub:demo?secret=PREVIEW".into());
    detail
}

fn synthetic_fields_details() -> plicowarden_sdk::service::ItemDetails {
    let mut detail = synthetic_folder_details();
    detail.fields = vec![
        plicowarden_sdk::service::DetailField {
            name: Some("Recovery email".into()),
            value: Some("backup@example.invalid".into()),
            hidden: false,
            boolean: false,
        },
        plicowarden_sdk::service::DetailField {
            name: Some("API token".into()),
            value: None,
            hidden: true,
            boolean: false,
        },
        plicowarden_sdk::service::DetailField {
            name: Some("2FA enabled".into()),
            value: Some("true".into()),
            hidden: false,
            boolean: true,
        },
    ];
    detail
}
