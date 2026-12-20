use serde::{Deserialize, Serialize};
use snafu::{ResultExt, Snafu};
use std::path::{Path, PathBuf};
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Dark => true,
            Self::Light => false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub theme: ThemeMode,
    pub language: crate::i18n::Language,
    pub global_shortcuts: bool,
    pub site_icons: bool,
    pub ui_scale: f64,
    pub custom_titlebar: bool,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: Default::default(),
            global_shortcuts: false,
            site_icons: true,
            ui_scale: 1.,
            custom_titlebar: !cfg!(target_os = "linux"),
        }
    }
}
#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Appearance preferences could not be read or saved: {source}"))]
    Io { source: std::io::Error },
    #[snafu(display("Appearance preferences are invalid: {source}"))]
    Json { source: serde_json::Error },
    #[snafu(display("Appearance preferences are too large."))]
    TooLarge,
}
impl Appearance {
    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "Plicowarden")
            .map(|d| d.data_local_dir().join("appearance.json"))
    }
    pub fn zoom_controller(&self) -> plico_desktop::ZoomController {
        let controller = plico_desktop::ZoomController::default();
        controller.set(self.clone().validated().ui_scale);
        controller
    }
    pub fn validated(mut self) -> Self {
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(0.5, 3.)
        } else {
            Self::default().ui_scale
        };
        self
    }
    pub fn load(path: &Path) -> Result<Self, Error> {
        if !path.exists() {
            return Ok(Self::default());
        }
        if std::fs::metadata(path).context(IoSnafu)?.len() > 16384 {
            return Err(Error::TooLarge);
        }
        Ok(
            serde_json::from_slice::<Self>(&std::fs::read(path).context(IoSnafu)?)
                .context(JsonSnafu)?
                .validated(),
        )
    }
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).context(IoSnafu)?;
        }
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let result = (|| {
            std::fs::write(
                &temporary,
                serde_json::to_vec_pretty(&self.clone().validated()).context(JsonSnafu)?,
            )
            .context(IoSnafu)?;
            std::fs::rename(&temporary, path).context(IoSnafu)
        })();
        let _ = std::fs::remove_file(temporary);
        result
    }
}
