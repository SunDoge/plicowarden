use crate::{
    model::{HostCommand, Warden},
    ui::*,
};
use plico_tree::prelude::*;
use plicowarden_sdk::{
    biometric,
    service::browser::{self, Browser, Decision},
};

pub(crate) const BIOMETRIC_PROMPT_HINT: &str = if cfg!(windows) {
    "Complete the Windows Security prompt. If it’s behind this window, select it on the taskbar."
} else {
    "Complete the Touch ID prompt."
};
pub use plicowarden_sdk::security::SecuritySettings;
use snafu::{ResultExt, Snafu};
use std::path::{Path, PathBuf};
#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Security preferences could not be read or saved: {source}"))]
    Io { source: std::io::Error },
    #[snafu(display("Security preferences are invalid: {source}"))]
    Json { source: serde_json::Error },
    #[snafu(display("Security preferences are too large."))]
    TooLarge,
}
pub fn path() -> Option<PathBuf> {
    crate::appearance::Appearance::path().map(|path| path.with_file_name("security.json"))
}
pub fn load(path: &Path) -> Result<SecuritySettings, Error> {
    if !path.exists() {
        return Ok(Default::default());
    }
    if std::fs::metadata(path).context(IoSnafu)?.len() > 16384 {
        return Err(Error::TooLarge);
    }
    let settings: SecuritySettings =
        serde_json::from_slice(&std::fs::read(path).context(IoSnafu)?).context(JsonSnafu)?;
    Ok(settings.validated())
}
pub fn save(path: &Path, settings: SecuritySettings) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context(IoSnafu)?;
    }
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| {
        std::fs::write(
            &temporary,
            serde_json::to_vec_pretty(&settings.validated()).context(JsonSnafu)?,
        )
        .context(IoSnafu)?;
        std::fs::rename(&temporary, path).context(IoSnafu)
    })();
    let _ = std::fs::remove_file(temporary);
    result
}
pub(crate) enum PinSetup {
    Verify(plico::TextBuffer),
    Choose {
        permit: Option<plicowarden_sdk::PinPermit>,
        pin: plico::TextBuffer,
        confirm: plico::TextBuffer,
        require_password: bool,
    },
}

impl PinSetup {
    pub(crate) fn start() -> Self {
        Self::Verify(plico::TextBuffer::secret())
    }

    pub(crate) fn authorized(&mut self, permit: plicowarden_sdk::PinPermit) {
        if matches!(self, Self::Verify(_)) {
            *self = Self::Choose {
                permit: Some(permit),
                pin: plico::TextBuffer::secret(),
                confirm: plico::TextBuffer::secret(),
                require_password: true,
            };
        }
    }
}

impl Drop for PinSetup {
    fn drop(&mut self) {
        match self {
            Self::Verify(password) => password.clear(),
            Self::Choose { pin, confirm, .. } => {
                pin.clear();
                confirm.clear();
            }
        }
    }
}

impl Warden {
    #[component]
    pub(crate) fn security_device(&mut self, ui: &mut Ui) {
        text(ui.msg("Applies to this device."))
            .font_size(13.)
            .color(MUTED)
            .show(ui);
        let mut lock = self.settings.security.auto_lock_minutes.to_string();
        let locks: Vec<_> = plicowarden_sdk::security::AUTO_LOCK_MINUTES
            .iter()
            .map(|value| (value.to_string(), minutes_label(ui, *value)))
            .collect();
        let mut clipboard = self.settings.security.clipboard_seconds.to_string();
        let clipboards: Vec<_> = plicowarden_sdk::security::CLIPBOARD_SECONDS
            .iter()
            .map(|value| {
                (
                    value.to_string(),
                    if ui.chinese() {
                        format!("{value} 秒")
                    } else {
                        format!("{value} seconds")
                    },
                )
            })
            .collect();
        column()
            .width_full()
            .gap(8.)
            .disabled(self.settings.security_saving)
            .show(ui, |ui| {
                text(ui.msg("Auto-lock after"))
                    .font_size(14.)
                    .weight(600)
                    .show(ui);
                picker(ui, "Auto-lock after", &mut lock, &locks);
                text(ui.msg("Clear clipboard after"))
                    .font_size(14.)
                    .weight(600)
                    .show(ui);
                picker(ui, "Clear clipboard after", &mut clipboard, &clipboards);
                switch(
                    ui.msg("Minimize after copying"),
                    &mut self.settings.security.minimize_on_copy,
                )
                .show(ui);
            });
        self.settings.security.auto_lock_minutes = lock.parse().unwrap_or(5);
        self.settings.security.clipboard_seconds = clipboard.parse().unwrap_or(30);
        column().width_full().show(ui, |ui| {
            text(ui.msg("Clipboard expiry leaves newer clipboard content untouched."))
                .font_size(12.)
                .color(MUTED)
                .show(ui);
        });
        row().width_full().gap(10.).wrap(true).show(ui, |ui| {
            if button(ui.msg("Save changes"))
                .icon(crate::icons::get("save"))
                .primary()
                .radius(RADIUS)
                .elevation(Elevation::CONTROL)
                .disabled(self.settings.security_saving)
                .show(ui)
                .clicked()
            {
                self.settings.security = self.settings.security.validated();
                self.settings.security_saving = true;
                self.commands
                    .push(HostCommand::SaveSecurity(self.settings.security));
            }
            if button(ui.msg("Reset"))
                .icon(crate::icons::get("restore"))
                .ghost()
                .radius(RADIUS)
                .disabled(self.settings.security_saving)
                .show(ui)
                .clicked()
            {
                self.settings.security = Default::default();
            }
        });
    }

    #[component]
    pub(crate) fn security_error(&mut self, ui: &mut Ui) {
        if self.settings.pin_setup.is_none()
            && !self.settings.biometric_modal_open
            && !self.error.is_empty()
        {
            column().width_full().show(ui, |ui| {
                text(&self.error)
                    .font_size(12.)
                    .color(Color::Danger)
                    .show(ui);
            });
        }
    }

    #[component]
    pub(crate) fn security_browser(&mut self, ui: &mut Ui) {
        if self.session.authenticated && browser::SUPPORTED {
            self.show_browser_settings(ui);
        }
    }

    #[component]
    pub(crate) fn security_pin(&mut self, ui: &mut Ui) {
        if self.session.authenticated
            && let Some(id) = &self.session.active_account_id
        {
            let enabled = self.pins.enabled(id);
            let persistent = self.pins.persistent(id);
            surface().padding(18.).gap(10.).show(ui, |ui| {
                text(ui.msg("PIN unlock"))
                    .font_size(14.)
                    .weight(600)
                    .show(ui);
                text(ui.msg(if persistent {
                    "PIN stays enabled after restart. Five incorrect attempts disable it."
                } else if enabled {
                    "Expires on quit or after 5 consecutive incorrect attempts."
                } else {
                    "Choose whether to allow PIN unlock after restarting the app."
                }))
                .font_size(13.)
                .color(MUTED)
                .show(ui);
                row().gap(8.).show(ui, |ui| {
                    if button(if enabled {
                        ui.msg("Change PIN…")
                    } else {
                        ui.msg("Set PIN…")
                    })
                    .disabled(self.busy)
                    .show(ui)
                    .clicked()
                    {
                        self.error.clear();
                        self.settings.pin_setup = Some(PinSetup::start());
                    }
                    if enabled
                        && button(ui.msg("Disable PIN"))
                            .ghost()
                            .disabled(self.busy)
                            .show(ui)
                            .clicked()
                    {
                        self.request(plicowarden_sdk::Request::ConfigurePin(None));
                    }
                });
            });
        }
    }

    #[component]
    pub(crate) fn security_biometric(&mut self, ui: &mut Ui) {
        if biometric::SUPPORTED
            && self.session.authenticated
            && let Some(account) = self.saved_accounts.iter().find(|account| {
                self.session.active_account_id.as_deref() == Some(account.id.as_str())
            })
        {
            let enabled = account.biometric_unlock;
            surface().padding(18.).gap(12.).show(ui, |ui| {
                text(biometric::NAME).font_size(14.).weight(600).show(ui);
                if enabled {
                    column().width_full().show(ui, |ui| {
                        text(ui.msg("Enabled for this account on this device."))
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                    });
                    if button(format!("Disable {}", biometric::NAME))
                        .disabled(self.busy)
                        .show(ui)
                        .clicked()
                    {
                        self.request(plicowarden_sdk::Request::ConfigureBiometric {
                            password: None,
                        });
                    }
                } else {
                    #[cfg(target_os = "macos")]
                    column().width_full().show(ui, |ui| {
                        text(ui.msg("Touch ID requires signing Plicowarden.app yourself."))
                            .font_size(12.)
                            .color(MUTED)
                            .show(ui);
                    });
                    if button(format!("Enable {}…", biometric::NAME))
                        .disabled(self.busy)
                        .show(ui)
                        .clicked()
                    {
                        self.error.clear();
                        self.settings.biometric_modal_open = true;
                    }
                }
            });
        }
    }
    #[component]
    pub(crate) fn show_pin_setup(&mut self, ui: &mut Ui) {
        if !self.session.authenticated || !self.settings.open || self.settings.tab != "security" {
            self.settings.pin_setup = None;
        }
        let Some(form) = self.settings.pin_setup.as_mut() else {
            return;
        };
        let mut cancel = false;
        let mut submit = false;
        let busy = self.busy;
        let response = radix::dialog(ui, ui.msg("Set PIN"), true, radix::Dialog::Prompt)
            .dismiss_on_escape(!busy)
            .dismiss_on_backdrop(false)
            .show(ui, |ui| {
                column().width_full().gap(12.).show(ui, |ui| {
                    text(ui.msg("Set PIN")).font_size(18.).weight(650).show(ui);
                    let (ready, enter, label) = match form {
                        PinSetup::Verify(password) => {
                            text(ui.msg("Verify your master password to continue."))
                                .color(MUTED)
                                .show(ui);
                            let placeholder = ui.msg("Master password");
                            let enter = buffer_input(ui, "Master password", password, |input| {
                                input
                                    .placeholder(placeholder)
                                    .autofocus(true)
                                    .width_full()
                                    .disabled(busy)
                            })
                            .submitted();
                            (
                                !password.is_empty(),
                                enter,
                                if busy { "Verifying…" } else { "Continue" },
                            )
                        }
                        PinSetup::Choose { pin, confirm, require_password, .. } => {
                            text(ui.msg("Use 6–32 digits for your PIN."))
                                .color(MUTED)
                                .show(ui);
                            let placeholder = ui.msg("New PIN");
                            buffer_input(ui, "New PIN", pin, |input| {
                                input
                                    .placeholder(placeholder)
                                    .autofocus(true)
                                    .width_full()
                                    .disabled(busy)
                            });
                            let placeholder = ui.msg("Confirm PIN");
                            let enter = buffer_input(ui, "Confirm PIN", confirm, |input| {
                                input.placeholder(placeholder).width_full().disabled(busy)
                            })
                            .submitted();
                            checkbox(
                                ui.msg("Require master password on restart"),
                                &mut *require_password,
                            )
                            .disabled(busy)
                            .show(ui);
                            let hint = if *require_password {
                                "Set up a new PIN each time you quit and reopen the app."
                            } else {
                                "Anyone with a copy of the local database can guess a short PIN offline, without the five-attempt limit."
                            };
                            text(ui.msg(hint))
                                .font_size(13.)
                                .color(if *require_password { MUTED } else { Color::Danger })
                                .show(ui);
                            let (valid, matches, incomplete) = pin.with_value(|pin| {
                                confirm.with_value(|confirm| {
                                    (
                                        plicowarden_sdk::PinSessions::valid_format(pin),
                                        pin == confirm,
                                        confirm.len() < pin.len(),
                                    )
                                })
                            });
                            if !confirm.is_empty() && !valid {
                                text(ui.msg("Use 6–32 digits for your PIN."))
                                    .color(Color::Danger)
                                    .show(ui);
                            } else if valid && !incomplete && !matches {
                                text(ui.msg("PINs do not match."))
                                    .color(Color::Danger)
                                    .show(ui);
                            }
                            (
                                valid && matches,
                                enter,
                                if busy { "Saving…" } else { "Save PIN" },
                            )
                        }
                    };
                    if !self.error.is_empty() {
                        text(&self.error).color(Color::Danger).show(ui);
                    }
                    row()
                        .width_full()
                        .gap(8.)
                        .justify(Justify::End)
                        .show(ui, |ui| {
                            cancel = button(ui.msg("Cancel"))
                                .ghost()
                                .disabled(busy)
                                .show(ui)
                                .clicked();
                            let clicked = button(ui.msg(label))
                                .primary()
                                .disabled(busy || !ready)
                                .show(ui)
                                .clicked();
                            submit = !busy && ready && (clicked || enter);
                        });
                });
            });
        if cancel || response.dismissed() {
            self.settings.pin_setup = None;
            self.error.clear();
        } else if submit {
            let request = match form {
                PinSetup::Verify(password) => {
                    plicowarden_sdk::Request::AuthorizePin(password.take())
                }
                PinSetup::Choose {
                    permit,
                    pin,
                    confirm,
                    require_password,
                } => {
                    confirm.clear();
                    let Some(permit) = permit.take() else { return };
                    let mode = if *require_password {
                        plicowarden_sdk::PinMode::Session
                    } else {
                        plicowarden_sdk::PinMode::Persistent
                    };
                    plicowarden_sdk::Request::ConfigurePin(Some((permit, pin.take(), mode)))
                }
            };
            self.request(request);
        }
    }

    #[component]
    pub(crate) fn show_biometric_confirmation(&mut self, ui: &mut Ui) {
        if (!self.session.authenticated || !self.settings.open || self.settings.tab != "security")
            && self.settings.biometric_modal_open
        {
            self.settings.biometric_modal_open = false;
            self.login.biometric_password.clear();
        }
        let mut state = std::mem::take(&mut self.settings.biometric_modal_open);
        let open = state;
        let title = format!("Enable {}", biometric::NAME);
        let response = radix::dialog(ui, &title, state, radix::Dialog::Prompt).dismiss_on_escape(!self.busy).dismiss_on_backdrop(false).show(ui, |ui| {
                column().width_full().gap(12.).show(ui, |ui| {
                    text(&title).font_size(18.).weight(650).show(ui);
                    #[cfg(target_os = "macos")]
                    column().width_full().show(ui, |ui| { text(ui.msg("Before enabling Touch ID, sign Plicowarden.app yourself with an Apple signing identity and a matching macOS provisioning profile that authorizes Keychain access.")).color(MUTED).show(ui); });
                    text(ui.msg("Confirm the master password for this account.")).color(MUTED).show(ui);
                    let placeholder=ui.msg("Master password");
                    let submitted = buffer_input(ui, "Master password", &self.login.biometric_password, |input| input.placeholder(placeholder).autofocus(true).width_full().disabled(self.busy)).submitted();
                    if self.login.awaiting_biometric {
                        text(BIOMETRIC_PROMPT_HINT).font_size(13.).color(MUTED).show(ui);
                    }
                    if !self.error.is_empty() {
                        text(&self.error).color(Color::Danger).show(ui);
                    }
                    row().width_full().gap(8.).wrap(true).justify(Justify::End).show(ui, |ui| {
                        if button(ui.msg("Cancel")).ghost().disabled(self.busy).show(ui).clicked() {
                            state = false;
                        }
                        let ready = open && !self.busy && !self.login.biometric_password.is_empty();
                        let confirmed = button(if self.busy { ui.msg("Enabling…") } else { &title }).primary().disabled(!ready).show(ui).clicked();
                        if ready && (confirmed || submitted) {
                            self.request(plicowarden_sdk::Request::ConfigureBiometric {
                                password: Some(self.login.biometric_password.take()),
                            });
                        }
                    });
                });
            });
        if response.dismissed() || (open && !state) {
            state = false;
            self.login.biometric_password.clear();
            self.error.clear();
        }
        self.settings.biometric_modal_open = state;
    }
}

impl Warden {
    #[component]
    fn show_browser_settings(&mut self, ui: &mut Ui) {
        surface().padding(18.).gap(10.).show(ui, |ui| {
            text(ui.msg("Bitwarden extension")).font_size(14.).weight(600).show(ui);
            let hint = "Connect one browser until the vault locks. Each request requires confirmation here.";
            text(ui.msg(hint)).color(MUTED).font_size(13.).show(ui);
            if let Some(browser) = self.session.browser {
                let setup = "In the official extension, enable Unlock with biometrics under Settings → Account security.";
                text(ui.msg(setup)).font_size(13.).show(ui);
                row().gap(10.).show(ui, |ui| {
                    text(browser.name()).show(ui);
                    if button(ui.msg("Disconnect browser")).disabled(self.busy).show(ui).clicked() {
                        self.request(plicowarden_sdk::Request::Browser(None));
                    }
                });
            } else {
                row().width_full().wrap(true).gap(6.).show(ui, |ui| {
                    for kind in [Browser::Chrome, Browser::Chromium, Browser::Brave, Browser::Edge] {
                        ui.keyed(kind.name(), |ui| {
                            if button(kind.name()).disabled(self.busy).show(ui).clicked() {
                                self.request(plicowarden_sdk::Request::Browser(Some(kind)));
                            }
                        });
                    }
                });
            }
        });
    }

    #[component]
    pub(crate) fn show_browser_approval(&mut self, ui: &mut Ui) {
        let Some(approval) = self.session.browser_approval.clone() else {
            return;
        };
        let mut decision = None;
        let response = radix::dialog(
            ui,
            ui.msg("Bitwarden extension"),
            true,
            radix::Dialog::Prompt,
        )
        .dismiss_on_backdrop(false)
        .show(ui, |ui| {
            column().width_full().gap(12.).show(ui, |ui| {
                text(ui.msg(if approval.unlock {
                    "Unlock browser extension?"
                } else {
                    "Confirm browser sign-in?"
                }))
                .font_size(18.)
                .weight(650)
                .show(ui);
                text(format!(
                    "{} · {}",
                    approval.browser.name(),
                    self.session.account_email
                ))
                .weight(600)
                .show(ui);
                text(&approval.server).font_size(13.).color(MUTED).show(ui);
                text(ui.msg(if approval.unlock {
                    "Approval shares this account’s vault key with the extension."
                } else {
                    "This request only verifies your identity."
                }))
                .show(ui);
                text(ui.msg("Only approve requests you started. Expires after 45 seconds."))
                    .color(MUTED)
                    .show(ui);
                let placeholder = ui.msg("Master password");
                buffer_input(
                    ui,
                    "Master password",
                    &self.session.browser_password,
                    |input| {
                        input
                            .placeholder(placeholder)
                            .width_full()
                            .disabled(self.busy)
                    },
                );
                row()
                    .gap(8.)
                    .width_full()
                    .wrap(true)
                    .justify(Justify::End)
                    .show(ui, |ui| {
                        if button(ui.msg("Deny")).ghost().show(ui).clicked() {
                            decision = Some(Decision::Deny);
                        }
                        if biometric::SUPPORTED
                            && self.saved_accounts.iter().any(|a| {
                                a.biometric_unlock
                                    && self.session.active_account_id.as_ref() == Some(&a.id)
                            })
                            && button(ui.msg("Approve with Touch ID"))
                                .disabled(self.busy)
                                .show(ui)
                                .clicked()
                        {
                            decision = Some(Decision::Biometric);
                        }
                        if button(ui.msg("Approve once"))
                            .primary()
                            .disabled(self.busy || self.session.browser_password.is_empty())
                            .show(ui)
                            .clicked()
                        {
                            decision =
                                Some(Decision::Password(self.session.browser_password.take()));
                        }
                    });
            });
        });
        if response.dismissed() {
            decision = Some(Decision::Deny);
        }
        if let Some(decision) = decision {
            self.session.browser_approval = None;
            self.session.browser_password.clear();
            let request = plicowarden_sdk::Request::BrowserDecision(approval.id, decision);
            if matches!(
                request,
                plicowarden_sdk::Request::BrowserDecision(_, Decision::Deny)
            ) {
                self.commands.push(HostCommand::Account {
                    ticket: 0,
                    request: Box::new(request),
                });
            } else {
                self.request(request);
            }
        }
    }
}
