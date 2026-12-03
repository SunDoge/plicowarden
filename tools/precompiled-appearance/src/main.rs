//! An appearance settings utility backed by the precompiled Plico desktop SDK.

#[path = "../../../src/appearance.rs"]
mod appearance;

use appearance::Appearance;
use plico_sdk_client::Desktop;
use serde_json::{Value, json};
use snafu::{OptionExt, ResultExt, Snafu};
use std::{env, path::PathBuf};

const SMALLER: u32 = 1;
const LARGER: u32 = 2;
const TOGGLE_TITLEBAR: u32 = 3;
const RESET: u32 = 4;
const SAVE: u32 = 5;

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("Run through plico sdk exec to select a precompiled SDK"))]
    MissingSdk,
    #[snafu(display("Could not locate Plicowarden's appearance settings"))]
    MissingSettings,
    #[snafu(display("{source}"))]
    Appearance { source: appearance::Error },
    #[snafu(display("{source}"))]
    Desktop { source: plico_sdk_client::Error },
}

struct Settings {
    appearance: Appearance,
    path: PathBuf,
    notice: String,
}

impl Settings {
    fn action(&mut self, action: u32) -> Option<String> {
        self.notice.clear();
        match action {
            SMALLER => self.adjust_scale(-5.),
            LARGER => self.adjust_scale(5.),
            TOGGLE_TITLEBAR => self.appearance.custom_titlebar = !self.appearance.custom_titlebar,
            RESET => self.appearance = Appearance::default(),
            SAVE => {
                self.notice = match self.appearance.save(&self.path) {
                    Ok(()) => "Saved. Reopen Plicowarden to apply these settings.".into(),
                    Err(error) => error.to_string(),
                };
            }
            _ => return None,
        }
        Some(self.view())
    }

    fn adjust_scale(&mut self, delta: f64) {
        self.appearance.ui_scale =
            ((self.appearance.ui_scale * 100.).round() + delta).clamp(50., 300.) / 100.;
    }

    fn view(&self) -> String {
        let scale = self.appearance.ui_scale * 100.;
        let titlebar = if self.appearance.custom_titlebar {
            "Custom title bar"
        } else {
            "System title bar"
        };
        json!({
            "kind": "element",
            "element": "column",
            "style": { "padding": 20, "gap": 10 },
            "children": [
                text("Plicowarden appearance", 19),
                text(format!("Interface scale: {scale:.0}%"), 13),
                {
                    "kind": "element",
                    "element": "row",
                    "style": { "gap": 8 },
                    "children": [
                        button("−5%", SMALLER, scale <= 50.),
                        button("+5%", LARGER, scale >= 300.),
                        button("Reset", RESET, false)
                    ]
                },
                button(titlebar, TOGGLE_TITLEBAR, false),
                button("Save appearance", SAVE, false),
                text(&self.notice, 12)
            ]
        })
        .to_string()
    }
}

fn text(label: impl Into<String>, size: u32) -> Value {
    json!({
        "kind": "element", "element": "text", "label": label.into(),
        "style": { "font_size": size }
    })
}

fn button(label: &str, action: u32, disabled: bool) -> Value {
    json!({
        "kind": "element", "element": "pressable", "label": label, "action": action,
        "style": {
            "height": 32, "center": true, "padding": 8, "radius": 8, "disabled": disabled,
            "background": if disabled { 0xe2e4e8 } else { 0xdfeafa },
            "hover_background": 0xc5d8f3
        },
        "children": [text(label, 13)]
    })
}

fn main() -> Result<(), Error> {
    let sdk = PathBuf::from(env::var_os("PLICO_SDK_DIR").context(MissingSdkSnafu)?);
    let path = Appearance::path().context(MissingSettingsSnafu)?;
    let appearance = Appearance::load(&path).context(AppearanceSnafu)?;
    let mut settings = Settings {
        appearance,
        path,
        notice: String::new(),
    };
    // plico sdk exec selects a local SDK installed from the Plico release.
    let desktop = unsafe { Desktop::load(&sdk) }.context(DesktopSnafu)?;
    desktop
        .run(&settings.view(), move |action| settings.action(action))
        .context(DesktopSnafu)
}
