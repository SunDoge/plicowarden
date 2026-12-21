#![cfg_attr(windows, windows_subsystem = "windows")]

use plicowarden::{PreviewConfig, Warden, host::Host, logging};
use snafu::{ResultExt, Snafu};
use std::path::PathBuf;

#[derive(usage_rs::Cli)]
#[usage(about = "Plicowarden — a native Rust Bitwarden client using Plico")]
struct Options {
    /// Use an opaque window on virtual displays without alpha compositing.
    #[usage(long)]
    opaque_window: bool,
    #[usage(long)]
    capture: Option<PathBuf>,
    #[usage(long)]
    scenario: Option<PathBuf>,
    #[usage(long, default = "1440")]
    width: u32,
    #[usage(long, default = "1000")]
    height: u32,
    #[usage(long, default = "vault")]
    screen: String,
}
#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("Preview failed: {source}"))]
    Preview { source: plico_desktop::PreviewError },
    #[snafu(display("Capture failed: {source}"))]
    Capture { source: plico_desktop::CaptureError },
    #[snafu(display("Desktop failed: {source}"))]
    Desktop { source: plico_desktop::DesktopError },
}
fn main() -> Result<(), Error> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    if plicowarden_sdk::service::browser::run_if_host() {
        return Ok(());
    }
    let auth_trace =
        std::env::var_os("PLICOWARDEN_AUTH_TRACE").as_deref() == Some(std::ffi::OsStr::new("1"));
    #[cfg(windows)]
    if auth_trace || std::env::args_os().nth(1).is_some() {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: Attaches only to an existing parent console. Invocations from
        // Explorer and processes with redirected handles need no new console.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let options = Options::parse();
    if let Some(output) = options.capture {
        let from_file = options.scenario.is_some();
        let mut scenario = if let Some(path) = options.scenario {
            plico_desktop::PreviewScenario::<PreviewConfig>::load(path).context(PreviewSnafu)?
        } else {
            plico_desktop::PreviewScenario::<PreviewConfig>::default()
        };
        scenario.state.opaque |= options.opaque_window;
        if scenario.state.screen.is_empty() {
            scenario.state.screen = options.screen;
        }
        // Capture only synthetic fixtures; this code path never opens an SDK client or loads preferences.
        if !from_file {
            scenario.viewport.width = options.width;
            scenario.viewport.height = options.height;
        }
        plicowarden::preview::render(scenario, &mut plico_desktop::CaptureSession::default())
            .context(PreviewSnafu)?
            .write_png(output)
            .context(CaptureSnafu)?;
        return Ok(());
    }
    let data_dir = directories::ProjectDirs::from("", "", "Plicowarden");
    let flight_recorder = logging::init(data_dir.as_ref().map(|d| d.data_local_dir()), auth_trace);
    tracing::info!(target: "plicowarden::app_log", version = env!("CARGO_PKG_VERSION"), "Application started");
    let mut host = Host::new(Warden::default(), true);
    host.app.opaque_window = options.opaque_window;
    let (desktop, tray) = plicowarden::desktop::integration(host.app.appearance.language);
    let shortcuts = desktop.shortcuts(host.app.appearance.global_shortcuts);
    let host = host
        .with_desktop(desktop)
        .with_flight_recorder(flight_recorder);
    let mut window_options = plicowarden::display::window_options(host.app.custom_titlebar);
    if options.opaque_window {
        window_options = window_options
            .background(plico_desktop::WindowBackground::Opaque)
            .linux_csd(false)
            .corner_radius(0);
    }
    let zoom = host.app.zoom.clone();
    let mut extensions: Vec<Box<dyn plico_desktop::ShellExtension>> =
        vec![Box::new(tray), shortcuts];
    if let Some(dirs) = data_dir {
        let root = dirs.data_local_dir();
        extensions.push(Box::new(plicowarden::display::restore_window(
            root,
            &mut window_options,
        )));
        extensions.push(Box::new(plico_desktop::PersistedStatePersistence::new(
            root.join("persisted-state.plico"),
        )));
    }
    let result = plico_desktop::DesktopServices::interactive()
        .clipboard()
        .notifications()
        .context_menus()
        .open_url()
        .run_windows(
            vec![(
                Box::new(plico_desktop::ZoomSource::with_controller(
                    Box::new(plicowarden::desktop_source::DesktopSource::new(host)),
                    zoom,
                )),
                window_options,
            )],
            plico_desktop::EventLoopOptions {
                extensions,
                ..Default::default()
            },
        )
        .map(|_| ())
        .context(DesktopSnafu);
    if result.is_ok() {
        tracing::info!(target: "plicowarden::app_log", "Application stopped");
    } else {
        tracing::error!(target: "plicowarden::app_log", "Desktop event loop failed");
    }
    result
}
