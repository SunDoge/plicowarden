#[path = "common/fixture.rs"]
mod fixture;
use fixture::english_app;
use plico_renderer::testing::{Command, Target};
use plico_tree::TreeView;
use plicowarden::host::Host;
use plicowarden_test_support::Tester;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
fn click(ui: &mut Tester<Host>, label: &str) {
    ui.execute(Command::Click(Target::new("button", label)))
        .unwrap();
}
fn type_text(ui: &mut Tester<Host>, label: &str, value: &str) {
    ui.execute(Command::Focus(Target::new("textbox", label)))
        .unwrap();
    ui.execute(Command::Text { text: value.into() }).unwrap();
}
#[test]
fn rejected_login_preserves_password_for_retry_and_can_return_to_demo() {
    let (tx, rx) = mpsc::channel();
    let mut host = Host::new(english_app(), false);
    host.set_wake_callback(Arc::new(move || {
        let _ = tx.send(());
    }));
    let mut ui = Tester::new(host, 1440, 1000).unwrap();
    click(&mut ui, "Connect account");
    click(&mut ui, "Change server");
    click(&mut ui, "Self-hosted");
    type_text(&mut ui, "Server URL", "https://example.invalid");
    click(&mut ui, "Done");
    type_text(&mut ui, "Email address", "test@example.invalid");
    click(&mut ui, "Continue");
    // Bypass UI validation with a deterministic configuration error. URL
    // policy has focused unit coverage; this test exercises the host worker
    // reply without depending on an OS network timeout.
    ui.update_view(|view| view.app.login.region = "unsupported-test-region".into())
        .unwrap();
    type_text(&mut ui, "Master password", "synthetic-test-password");
    let tree = ui.text_evidence();
    assert!(!tree.contains("synthetic-test-password"));
    click(&mut ui, "Sign in");
    assert!(!ui.view().app.login.password.is_empty());
    // Completion notification, not sleeping/polling for an arbitrary amount of time.
    while ui.view().app.busy {
        rx.recv_timeout(Duration::from_secs(60))
            .expect("account worker did not finish");
        ui.poll_async().unwrap();
        ui.execute(Command::Snapshot).unwrap();
    }
    assert!(ui.view().app.error.contains("Unknown Bitwarden region"));
    assert!(!ui.view().app.login.password.is_empty());
    assert!(!ui.view().app.session.authenticated);
    click(&mut ui, "Browse demo vault");
    assert_eq!(ui.view().app.visible().len(), 12);
    assert_eq!(ui.view().app.session.selected, "github");
}
#[test]
fn saving_appearance_runs_in_host_and_reopens_the_saved_projection() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("appearance.json");
    let (tx, rx) = mpsc::channel();
    let mut host = Host::new(english_app(), false).with_settings_path(path.clone());
    host.set_wake_callback(Arc::new(move || {
        let _ = tx.send(());
    }));
    let mut ui = Tester::new(host, 1440, 1000).unwrap();
    click(&mut ui, "Settings");
    if cfg!(target_os = "linux") {
        ui.execute(Command::Click(Target::new(
            "switch",
            "Use custom title bar",
        )))
        .unwrap();
        assert!(ui.view().app.custom_titlebar);
        assert!(matches!(
            ui.take_effect().map(|effect| effect.payload),
            Some(plico_desktop::EffectPayload::WindowControl {
                window_id: None,
                command: plico_renderer::WindowCommand::SetDecorations(false)
            })
        ));
    }
    ui.update_view(|view| {
        view.app.zoom.set(1.25);
    })
    .unwrap();
    click(&mut ui, "Save appearance");
    while ui.view().app.settings.saving {
        rx.recv_timeout(Duration::from_secs(60))
            .expect("appearance worker did not finish");
        ui.poll_async().unwrap();
        ui.execute(Command::Snapshot).unwrap();
    }
    let appearance = plicowarden::appearance::Appearance::load(&path).unwrap();
    assert_eq!(appearance.ui_scale, 1.25);
    assert!(appearance.custom_titlebar);
}

#[test]
fn custom_header_routes_drag_once_and_keeps_toolbar_buttons_independent() {
    use plico_desktop::EffectPayload;
    use plico_renderer::{Modifiers, Point, PointerPhase, UiEvent, WindowCommand};
    let mut app = english_app();
    app.custom_titlebar = true;
    let mut ui = Tester::new(Host::new(app, false), 1440, 1000).unwrap();
    click(&mut ui, "Settings");
    assert!(ui.view().app.settings.open);
    assert!(ui.take_effect().map(|effect| effect.payload).is_none());
    // Settings is a modal sheet: close it before exercising the window drag.
    click(&mut ui, "Close settings");
    let snapshot = ui.snapshot();
    let drag_region = snapshot
        .exposed_nodes()
        .into_iter()
        .find(|n| n.label.as_deref() == Some("Move window"))
        .unwrap();
    let bounds = drag_region.bounds;
    // The centered palette trigger sits over the middle of the drag region.
    let position = Point {
        x: f64::from(bounds[0] + 8.),
        y: f64::from((bounds[1] + bounds[3]) / 2.),
    };
    for phase in [PointerPhase::Down, PointerPhase::Up, PointerPhase::Down] {
        ui.dispatch_event(UiEvent::mouse_drag(phase, position, Modifiers::empty()))
            .unwrap();
        if phase == PointerPhase::Down {
            assert_ne!(
                ui.snapshot().focus,
                Some(drag_region.id),
                "dragging must not focus the title bar and paint a focus ring"
            );
            assert!(matches!(
                ui.take_effect().map(|effect| effect.payload),
                Some(EffectPayload::WindowControl {
                    window_id: None,
                    command: WindowCommand::StartDragging
                })
            ));
        } else {
            assert!(ui.take_effect().map(|effect| effect.payload).is_none());
        }
        ui.execute(Command::Snapshot).unwrap();
        assert!(
            ui.take_effect().map(|effect| effect.payload).is_none(),
            "drag command repeated while held"
        );
    }
}

#[test]
#[cfg(not(target_os = "macos"))]
fn custom_window_buttons_dispatch_real_commands_on_vault_and_login() {
    use plico_desktop::{EffectPayload, WindowCommand};
    for login in [false, true] {
        let mut app = english_app();
        if login {
            app.open_login();
        }
        app.custom_titlebar = true;
        let mut ui = Tester::new(Host::new(app, false), 820, 640).unwrap();
        for (label, expected) in [
            ("Minimize window", WindowCommand::Minimize),
            ("Maximize or restore window", WindowCommand::ToggleMaximized),
            ("Maximize or restore window", WindowCommand::ToggleMaximized),
            ("Close window", WindowCommand::Close),
        ] {
            // Linux desktop preferences may omit individual caption buttons.
            if cfg!(target_os = "linux")
                && !ui
                    .snapshot()
                    .exposed_nodes()
                    .iter()
                    .any(|node| node.label.as_deref() == Some(label))
            {
                continue;
            }
            click(&mut ui, label);
            assert_eq!(
                ui.take_effect().map(|effect| effect.payload),
                Some(EffectPayload::WindowControl {
                    window_id: None,
                    command: expected
                })
            );
            assert!(ui.take_effect().map(|effect| effect.payload).is_none());
        }
    }
}

#[test]
fn saving_security_updates_live_preferences_only_after_successful_persistence() {
    for fail in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let path = if fail {
            directory.path().to_owned()
        } else {
            directory.path().join("security.json")
        };
        let (tx, rx) = mpsc::channel();
        let mut host = Host::new(english_app(), false).with_security_path(path.clone());
        host.set_wake_callback(Arc::new(move || {
            let _ = tx.send(());
        }));
        let mut ui = Tester::new(host, 820, 640).unwrap();
        click(&mut ui, "Settings");
        ui.execute(Command::Click(Target::new("button", "Security")))
            .unwrap();
        ui.update_view(|view| {
            view.app.settings.security.lock_policy =
                plicowarden_sdk::security::LockPolicy::SystemIdle;
            view.app.settings.security.auto_lock_minutes = 1;
            view.app.settings.security.clipboard_seconds = 10;
        })
        .unwrap();
        click(&mut ui, "Save changes");
        while ui.view().app.settings.security_saving {
            rx.recv_timeout(Duration::from_secs(10))
                .expect("security worker did not finish");
            ui.poll_async().unwrap();
            ui.execute(Command::Snapshot).unwrap();
        }
        use plicowarden_sdk::security::LockPolicy;
        assert_eq!(
            ui.view().app.settings.active_security.lock_policy,
            if fail {
                LockPolicy::OnRestart
            } else {
                LockPolicy::SystemIdle
            }
        );
        if fail {
            assert!(!ui.view().app.error.is_empty());
            assert_eq!(ui.view().app.settings.active_security.auto_lock_minutes, 5);
        } else {
            assert_eq!(
                plicowarden::security::load(&path)
                    .unwrap()
                    .auto_lock_minutes,
                1
            );
            assert_eq!(ui.view().app.settings.active_security.clipboard_seconds, 10);
        }
    }
}

#[test]
fn copy_login_error_uses_native_clipboard_without_clearing_error_or_starting_account_work() {
    use plico_desktop::EffectPayload;
    let mut app = plicowarden::PreviewConfig {
        screen: "login".into(),
        ..Default::default()
    }
    .app();
    let message = "Connecting and authenticating…
Synthetic server error: request timed out.
Additional diagnostic detail.";
    app.error = message.into();
    let mut ui = Tester::new(Host::new(app, false), 1000, 720).unwrap();
    click(&mut ui, "Copy error");
    assert_eq!(
        ui.take_effect().map(|effect| effect.payload),
        Some(EffectPayload::ClipboardWrite {
            text: message.into()
        })
    );
    assert_eq!(ui.view().app.error, message);
    assert!(!ui.view().app.busy);
    assert!(ui.view().app.pending.is_none());
    assert!(!ui.view().app.session.authenticated);
    click(&mut ui, "Copy error");
    assert_eq!(
        ui.take_effect().map(|effect| effect.payload),
        Some(EffectPayload::ClipboardWrite {
            text: message.into()
        })
    );
}
