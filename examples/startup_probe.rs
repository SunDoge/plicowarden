//! Native first-frame probe using the vault preview fixture and the desktop host.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use plico_desktop::{EventLoopOptions, ExtensionContext, ShellExtension, ZoomSource};
use plico_renderer::WakeCallback;
use plicowarden::{PreviewConfig, desktop_source::DesktopSource, host::Host};

#[derive(Default)]
struct FinishProbe(Arc<AtomicBool>);

impl ShellExtension for FinishProbe {
    fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
        let done = self.0.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            done.store(true, Ordering::Release);
            wake();
        });
        Ok(())
    }

    fn poll(&mut self, context: &mut ExtensionContext<'_>) {
        if self.0.load(Ordering::Acquire) {
            context.exit();
        }
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    let mut app = PreviewConfig::default().app();
    for item in &mut app.items {
        item.icon_url = None;
    }
    let items = app.items.clone();
    for batch in 0..8 {
        app.items.extend(items.iter().cloned().map(|mut item| {
            item.id = format!("{}-{batch}", item.id);
            item
        }));
    }
    eprintln!("startup fixture: {} synthetic items", app.items.len());
    let options = plicowarden::display::window_options(app.custom_titlebar)
        .title("Plicowarden Startup Probe")
        .activate_on_show(false);
    let host = Host::new(app, false);
    let zoom = host.app.zoom.clone();
    let source = ZoomSource::with_controller(Box::new(DesktopSource::new(host)), zoom);
    plico_desktop::run_windows(
        vec![(Box::new(source), options)],
        EventLoopOptions {
            extensions: vec![Box::<FinishProbe>::default()],
            ..Default::default()
        },
    )
    .map(|_| ())
}
