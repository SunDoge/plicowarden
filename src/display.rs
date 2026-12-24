//! Application density is independent of the operating system's backing scale.
use plico_desktop::{WindowOptions, WindowStatePersistence, initial_window_resource_key};
use std::path::Path;

// Keep the radius ready for live header changes. Native decorations own their contour.
const WINDOW_RADIUS: u32 = if cfg!(target_os = "linux") { 14 } else { 8 };

pub fn window_options(custom_titlebar: bool) -> WindowOptions {
    // Start above the compact toolbar (1120) and short list (780) breakpoints.
    WindowOptions::new()
        .title("Plicowarden")
        .background(plico_desktop::WindowBackground::Opaque)
        .custom_header_bar(custom_titlebar)
        .linux_csd(cfg!(target_os = "linux"))
        .corner_radius(WINDOW_RADIUS)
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
