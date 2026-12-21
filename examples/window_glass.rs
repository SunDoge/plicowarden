//! Native compositor check using only the demo vault, without an SDK or user settings.
use plicowarden::{PreviewConfig, display};

fn main() -> Result<(), plico_desktop::DesktopError> {
    let app = PreviewConfig {
        screen: "vault".into(),
        ..Default::default()
    }
    .app();
    let options = display::window_options(app.custom_titlebar);
    plico_desktop::run_tree_with_services(
        plicowarden::host::Host::new(app, false),
        options,
        plico_desktop::DesktopServices::interactive(),
    )
}
