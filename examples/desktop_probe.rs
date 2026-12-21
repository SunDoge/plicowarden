//! Synthetic native integration probe, paired with scripts/check-native-tray.py.
//! No credentials, SDK connection or user preferences are loaded by this host.
use plicowarden::{Warden, host::Host};
fn main() -> Result<(), plico_desktop::DesktopError> {
    let (desktop, tray) = plicowarden::desktop::integration(Default::default());
    desktop.notify_ssh();
    let host = Host::new(Warden::default(), false).with_desktop(desktop);
    plico_desktop::DesktopServices::full()
        .run_windows(
            vec![(
                Box::new(plicowarden::desktop_source::DesktopSource::new(host)),
                plicowarden::display::window_options(false),
            )],
            plico_desktop::EventLoopOptions {
                extensions: vec![Box::new(tray)],
                ..Default::default()
            },
        )
        .map(|_| ())
}
