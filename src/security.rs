use crate::{
    model::{HostCommand, Warden},
    ui::*,
};
use plico::prelude::*;
use plicowarden_sdk::biometric;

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
impl Warden {
    #[component]
    #[rustfmt::skip]
    pub fn security_ui(&mut self, ui: &mut UiContext) {
        surface(ui).padding(18.).gap(12.) + |ui| {
        text(ui, "Applies to this device.").font_size(13).color(MUTED).width_percent(100.);
        let mut lock = self.security.auto_lock_minutes.to_string();
        let locks: Vec<_> = plicowarden_sdk::security::AUTO_LOCK_MINUTES.iter().map(|value| {
            (
                value.to_string(),
                format!("{value} minute{}", if *value == 1 { "" } else { "s" }),
            )
        }).collect();
        let mut clipboard = self.security.clipboard_seconds.to_string();
        let clipboards: Vec<_> = plicowarden_sdk::security::CLIPBOARD_SECONDS.iter()
            .map(|value| (value.to_string(), format!("{value} seconds"))).collect();
        column(ui).width_percent(100.).gap(8).disabled(self.security_saving) + |ui| {
            text(ui, "Auto-lock after").font_size(14).weight(600);
            crate::forms::picker(ui, "Auto-lock after", &mut lock,
                self.popups.entry("auto-lock".into()).or_default(), &locks);
            text(ui, "Clear clipboard after").font_size(14).weight(600);
            crate::forms::picker(ui, "Clear clipboard after", &mut clipboard,
                self.popups.entry("clipboard-expiry".into()).or_default(), &clipboards);
            switch(ui, "Minimize after copying", &mut self.security.minimize_on_copy);
        };
        self.security.auto_lock_minutes = lock.parse().unwrap_or(5);
        self.security.clipboard_seconds = clipboard.parse().unwrap_or(30);
        text(ui, "Clipboard expiry leaves newer clipboard content untouched.").font_size(12).color(MUTED).width_percent(100.);
        row(ui).width_percent(100.).gap(10).wrap(true) + |ui| {
            if button(ui).text("Save changes").icon(crate::icons::get("save")).primary().radius(RADIUS)
                .elevation(Elevation::CONTROL).disabled(self.security_saving).clicked()
            {
                self.security = self.security.validated();
                self.security_saving = true;
                self.commands.push(HostCommand::SaveSecurity(self.security));
            }
            if button(ui).text("Reset").icon(crate::icons::get("restore")).ghost().radius(RADIUS)
                .disabled(self.security_saving).clicked()
            {
                self.security = Default::default();
            }
        };
        };
        if biometric::SUPPORTED
            && self.authenticated
            && let Some(account) = self.saved_accounts.iter().find(|account| {
                self.active_account_id.as_deref() == Some(account.id.as_str())
            })
        {
            let enabled = account.biometric_unlock;
            surface(ui).padding(18.).gap(12.) + |ui| {
                text(ui, biometric::NAME).font_size(14).weight(600);
                if enabled {
                    text(ui, "Enabled for this account on this device.")
                        .font_size(12).color(MUTED).width_percent(100.);
                    if button(ui).text(format!("Disable {}", biometric::NAME)).disabled(self.busy).clicked() {
                        self.request(plicowarden_sdk::Request::ConfigureBiometric { password: None });
                    }
                } else {
                    #[cfg(target_os = "macos")]
                    text(ui, "Touch ID requires signing Plicowarden.app yourself.")
                        .font_size(12).color(MUTED).width_percent(100.);
                    if button(ui).text(format!("Enable {}…", biometric::NAME)).disabled(self.busy).clicked() {
                        self.error.clear();
                        self.biometric_modal.open();
                    }
                }
                if !self.biometric_modal.is_open() && !self.error.is_empty() {
                    text(ui, &self.error).font_size(12).color(Color::Danger).width_percent(100.);
                }
            };
        }
    }

    #[component]
    #[rustfmt::skip]
    pub(crate) fn biometric_confirmation(&mut self, ui: &mut UiContext) {
        if (!self.authenticated || !self.settings_open || self.settings_tab != "security")
            && self.biometric_modal.is_open()
        {
            self.biometric_modal.close();
            self.biometric_password.clear();
        }
        let mut state = std::mem::take(&mut self.biometric_modal);
        let open = state.is_open();
        let title = format!("Enable {}", biometric::NAME);
        let response = modal(ui, &mut state)
            .title(&title)
            .width(420.)
            .header(false)
            .dismiss_on_escape(!self.busy)
            .dismiss_on_backdrop(false)
            .children(|ui| {
                column(ui).width_percent(100.).gap(12.) + |ui| {
                    text(ui, &title).font_size(18).weight(650);
                    #[cfg(target_os = "macos")]
                    text(ui, "Before enabling Touch ID, sign Plicowarden.app yourself with an Apple signing identity and a matching macOS provisioning profile that authorizes Keychain access.")
                        .color(MUTED).width_percent(100.);
                    text(ui, "Confirm the master password for this account.")
                        .color(MUTED).width_percent(100.);
                    let submitted = text_input(ui, "Master password", &self.biometric_password)
                        .placeholder("Master password").autofocus(true).ime_enabled(false)
                        .width_percent(100.).disabled(self.busy).response().submitted();
                    if self.awaiting_biometric {
                        text(ui, BIOMETRIC_PROMPT_HINT).font_size(13)
                            .color(MUTED).width_percent(100.);
                    }
                    if !self.error.is_empty() {
                        text(ui, &self.error).color(Color::Danger).width_percent(100.);
                    }
                    row(ui).width_percent(100.).gap(8.).wrap(true).justify(Justify::End) + |ui| {
                        if button(ui).text("Cancel").ghost().disabled(self.busy).clicked() {
                            ui.close_modal();
                        }
                        let ready = open && !self.busy && !self.biometric_password.is_empty();
                        let confirmed = button(ui)
                            .text(if self.busy { "Enabling…" } else { &title })
                            .primary().disabled(!ready).clicked();
                        if ready && (confirmed || submitted) {
                            self.request(plicowarden_sdk::Request::ConfigureBiometric {
                                password: Some(self.biometric_password.take()),
                            });
                        }
                    };
                };
            });
        if response.dismissed() {
            self.biometric_password.clear();
            self.error.clear();
        }
        self.biometric_modal = state;
    }
}
