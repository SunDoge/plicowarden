//! Application density is independent of the operating system's backing scale.
use plico_desktop::{WindowOptions, WindowStatePersistence, initial_window_resource_key};
use std::path::Path;

pub(crate) const CORNER_RADIUS: u16 = 8;

pub fn window_options(custom_titlebar: bool) -> WindowOptions {
    // Start above the compact toolbar (1120) and short list (780) breakpoints.
    WindowOptions::new()
        .title("Plicowarden")
        .background(plico_desktop::WindowBackground::Blurred)
        .decorations(!custom_titlebar)
        .titlebar_overlay(cfg!(target_os = "macos") && custom_titlebar)
        .linux_csd(cfg!(target_os = "linux"))
        .corner_radius(CORNER_RADIUS.into())
        .initial_inner_size(1200, 800)
        .centered(true)
        .min_inner_size(600, 500)
}

pub fn restore_window(data_dir: &Path, options: &mut WindowOptions) -> WindowStatePersistence {
    WindowStatePersistence::restore(
        data_dir.join("window-state.json"),
        initial_window_resource_key(0),
        options,
    )
}
