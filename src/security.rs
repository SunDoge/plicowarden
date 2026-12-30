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
    if !path.try_exists().context(IoSnafu)? {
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

mod confirmation;
mod controls;
mod extension;

enum AccessChange {
    Setup,
    Disable,
}

enum Confirmation {
    Submit,
    Cancel,
}

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(crate) fn security_device(&mut self, ui: &mut Ui) {
        if controls::device(ui, &mut self.settings.security, self.settings.security_saving) {
            self.settings.security_saving = true;
            self.commands.push(HostCommand::SaveSecurity(self.settings.security));
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn security_error(&mut self, ui: &mut Ui) {
        if self.settings.pin_setup.is_none()
            && !self.settings.biometric_modal_open
            && !self.error.is_empty()
        {
            column().width_full().show(ui, |ui| {
                text(&self.error).font_size(12.).color(Color::Danger).show(ui);
            });
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn security_browser(&mut self, ui: &mut Ui) {
        if self.session.authenticated
            && browser::SUPPORTED
            && let Some(action) = extension::settings(ui, self.session.browser, self.busy)
        {
            self.request(plicowarden_sdk::Request::Browser(match action {
                extension::Action::Connect(kind) => Some(kind),
                extension::Action::Disconnect => None,
            }));
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn security_pin(&mut self, ui: &mut Ui) {
        if self.session.authenticated
            && let Some(id) = &self.session.active_account_id
        {
            let enabled = self.pins.enabled(id);
            let persistent = self.pins.persistent(id);

            match controls::pin(ui, enabled, persistent, self.busy) {
                Some(AccessChange::Setup) => {
                    self.error.clear();
                    self.settings.pin_setup = Some(PinSetup::start());
                }
                Some(AccessChange::Disable) => {
                    self.request(plicowarden_sdk::Request::ConfigurePin(None));
                }
                None => {}
            }
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn security_biometric(&mut self, ui: &mut Ui) {
        if biometric::SUPPORTED
            && self.session.authenticated
            && let Some(account) = self.saved_accounts.iter().find(|account| {
                self.session.active_account_id.as_deref() == Some(account.id.as_str())
            })
        {
            let enabled = account.biometric_unlock;

            match controls::biometric(ui, enabled, self.busy) {
                Some(AccessChange::Setup) => {
                    self.error.clear();
                    self.settings.biometric_modal_open = true;
                }
                Some(AccessChange::Disable) => {
                    self.request(plicowarden_sdk::Request::ConfigureBiometric { password: None });
                }
                None => {}
            }
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_pin_setup(&mut self, ui: &mut Ui) {
        if !self.session.authenticated || !self.settings.open || self.settings.tab != "security" {
            self.settings.pin_setup = None;
        }
        let Some(form) = self.settings.pin_setup.as_mut() else {
            return;
        };

        match confirmation::pin(ui, form, self.busy, &self.error) {
            None => {}
            Some(Confirmation::Cancel) => {
                self.settings.pin_setup = None;
                self.error.clear();
            }
            Some(Confirmation::Submit) => {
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
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_biometric_confirmation(&mut self, ui: &mut Ui) {
        if (!self.session.authenticated || !self.settings.open || self.settings.tab != "security")
            && self.settings.biometric_modal_open
        {
            self.settings.biometric_modal_open = false;
            self.login.biometric_password.clear();
        }

        match confirmation::biometric(ui, self.settings.biometric_modal_open, &self.login.biometric_password,
            self.login.awaiting_biometric, self.busy, &self.error) {
            None => {}
            Some(Confirmation::Cancel) => {
                self.settings.biometric_modal_open = false;
                self.login.biometric_password.clear();
                self.error.clear();
            }
            Some(Confirmation::Submit) => {
                self.request(plicowarden_sdk::Request::ConfigureBiometric {
                    password: Some(self.login.biometric_password.take()),
                });
            }
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(crate) fn show_browser_approval(&mut self, ui: &mut Ui) {
        let Some(approval) = self.session.browser_approval.as_ref() else {
            return;
        };
        let can_use_biometrics = biometric::SUPPORTED
            && self.saved_accounts.iter().any(|a| {
                a.biometric_unlock && self.session.active_account_id.as_ref() == Some(&a.id)
            });
        let decision = extension::approval(ui, approval, &self.session.account_email, &self.session.browser_password,
            can_use_biometrics, self.busy);
        let id = approval.id;
        if let Some(decision) = decision {
            self.session.browser_approval = None;
            self.session.browser_password.clear();
            let request = plicowarden_sdk::Request::BrowserDecision(id, decision);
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
