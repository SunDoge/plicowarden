#[path = "common/fixture.rs"]
mod fixture;
use fixture::english_app;
use plico_renderer::testing::{Command, Target};
use plicowarden::{PreviewConfig, Warden};
use plicowarden_test_support::Tester;

mod common;
use common::{click, text};
#[test]
fn csharp_demo_selection_search_reveal_filters_and_empty_recovery() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    assert_eq!(ui.view().session.selected, "github");
    click(&mut ui, "Select Linear");
    assert_eq!(ui.view().session.selected, "linear");
    text(&mut ui, "Search all vaults", "github");
    assert_eq!(ui.view().visible().len(), 1);
    assert_eq!(ui.view().session.selected, "github");
    click(&mut ui, "Show password");
    assert!(ui.view().session.revealed.reveal);
    click(&mut ui, "Hide password");
    assert!(!ui.view().session.revealed.reveal);
    ui.update_view(|view| view.session.search.query = "nothing-matches".into())
        .unwrap();
    assert!(ui.view().visible().is_empty());
    ui.update_view(|view| view.session.search.query.clear())
        .unwrap();
    click(&mut ui, "Favorites");
    assert_eq!(ui.view().visible().len(), 4);
    click(&mut ui, "All Items");
    assert_eq!(ui.view().visible().len(), 12);
    click(&mut ui, "Reverse sort");
    assert_eq!(
        ui.view().visible().first().unwrap().name,
        "Studio workstation"
    );
}

#[test]
fn totp_ring_paints_smoothly_between_integer_countdown_updates() {
    use plico_renderer::PaintCommand;
    use std::time::Duration;

    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let ring = |ui: &Tester<Warden>| {
        ui.scene()
            .flattened()
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::Shader { effect, .. }
                    if effect.source().wgsl().contains("fn ring_coverage") =>
                {
                    Some((effect.time(), effect.values().to_vec()))
                }
                _ => None,
            })
            .unwrap()
    };
    let initial = ring(&ui);
    assert!(
        ui.text_evidence().lines().any(|text| text == "30"),
        "{}",
        ui.text_evidence()
    );
    ui.advance(Duration::from_millis(250)).unwrap();
    let within_second = ring(&ui);
    assert!((within_second.0 - initial.0 - 0.25).abs() <= 0.001);
    assert_eq!(within_second.1, initial.1);
    assert!(ui.text_evidence().lines().any(|text| text == "30"));

    ui.advance(Duration::from_millis(750)).unwrap();
    assert!(ui.text_evidence().lines().any(|text| text == "29"));
}

#[test]
fn totp_progress_ring_is_a_valid_single_shader_surface() {
    let app = PreviewConfig {
        screen: "totp".into(),
        ..Default::default()
    }
    .app();
    let ui = Tester::new(app, 1000, 720).unwrap();
    let diagnostics = ui.shader_diagnostics().collect::<Vec<_>>();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn short_sync_progress_float_stays_above_the_footer() {
    let mut app = PreviewConfig {
        screen: "syncing".into(),
        ..Default::default()
    }
    .app();
    app.session.sync_progress_open = true;
    let ui = Tester::new(app, 950, 720).unwrap();
    let snapshot = ui.snapshot();
    let nodes = snapshot.exposed_nodes();
    let close = nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Close sync progress"))
        .expect("sync progress close button");
    let sync = nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Sync"))
        .expect("toolbar sync button");
    let lock = nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Lock vault"))
        .expect("toolbar lock button");
    assert!((950. - lock.bounds[2] - 21.).abs() < 2.);
    assert!(sync.bounds[3] > 710.);
    let gap = sync.bounds[1] - close.bounds[3];
    assert!(
        (0. ..100.).contains(&gap),
        "short progress card drifted away from toolbar: close={:?}, sync={:?}",
        close.bounds,
        sync.bounds
    );
}
#[test]
fn csharp_settings_generator_and_cancelled_login_paths() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Settings");
    assert!(ui.view().settings.open);
    ui.update_view(|view| view.appearance.ui_scale = 1.25)
        .unwrap();
    click(&mut ui, "Reset appearance");
    assert_eq!(
        ui.view().appearance.language,
        plicowarden::i18n::Language::System
    );
    ui.update_view(|view| view.appearance.language = plicowarden::i18n::Language::English)
        .unwrap();
    assert_eq!(
        ui.view().appearance.ui_scale,
        plicowarden::appearance::Appearance::default().ui_scale
    );
    click(&mut ui, "Close settings");
    click(&mut ui, "Generator");
    click(&mut ui, "Generate password");
    assert_eq!(ui.view().session.generator.generated.len(), 24);
    assert_eq!(ui.view().session.generator.history.len(), 2);
    click(&mut ui, "Connect account");
    assert!(ui.view().router.show(plicowarden::model::Page::Login));
    click(&mut ui, "Browse demo vault");
    assert!(ui.view().router.show(plicowarden::model::Page::Vault));
    assert!(ui.view().session.generator.generated.is_empty());
    assert_eq!(ui.view().visible().len(), 12);
}

#[test]
fn settings_tabs_reset_scroll_and_keep_the_header_close_to_the_sheet_edge() {
    use plico_renderer::{GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent};

    let mut ui = Tester::new(english_app(), 768, 504).unwrap();
    click(&mut ui, "Settings");
    let dialog = ui
        .snapshot()
        .exposed_nodes()
        .iter()
        .find(|n| n.role == plico_renderer::SemanticRole::Dialog)
        .unwrap()
        .bounds;
    let pane = |ui: &Tester<Warden>| {
        ui.nodes()
            .into_iter()
            .find(|node| {
                node.rect[0] > dialog[0]
                    && node.rect[2] <= dialog[2]
                    && node.rect[2] - node.rect[0] > 400.
                    && node.scroll().is_some_and(|port| port.max_scroll() > 0.)
            })
            .map(|node| (node.rect, node.scroll().unwrap().offset()))
            .expect("scrolling settings pane")
    };
    let initial = pane(&ui);
    assert!((40. ..=46.).contains(&(initial.0[1] - dialog[1])));
    assert!(dialog[2] - initial.0[2] <= 2.);
    click(&mut ui, "Statistics");
    let (rect, _) = pane(&ui);
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: Point {
            x: f64::from(rect[0] + 50.),
            y: f64::from(rect[1] + 80.),
        },
        delta_x: 0.,
        delta_y: 300.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }))
    .unwrap();
    assert!(pane(&ui).1 > 0.);
    click(&mut ui, "Appearance");
    assert_eq!(pane(&ui), initial);
}

#[test]
fn chinese_settings_localize_values_and_keep_their_numeric_keys() {
    let mut ui = Tester::new(english_app(), 1000, 720).unwrap();
    click(&mut ui, "Settings");
    click(&mut ui, "简体中文");
    for (tab, labels) in [
        ("安全", ["应用重启时锁定", "30 秒"]),
        ("SSH 代理", ["权限", "历史记录"]),
        ("账户", ["示例密码库", "暂无"]),
        ("统计", ["两步验证码", "已固定，方便快速访问"]),
    ] {
        click(&mut ui, tab);
        let snapshot = ui.snapshot();
        for label in labels {
            assert!(
                snapshot
                    .exposed_nodes()
                    .iter()
                    .any(|node| node.label.as_deref() == Some(label)
                        || node.value.as_deref() == Some(label)),
                "{tab} missing {label}"
            );
        }
    }
    assert_eq!(ui.view().settings.security.auto_lock_minutes, 5);
    assert_eq!(ui.view().settings.security.clipboard_seconds, 30);
}

#[test]
fn settings_sheet_keeps_the_same_bounds_across_tabs() {
    let mut ui = Tester::new(english_app(), 1000, 720).unwrap();
    click(&mut ui, "Settings");
    let dialog_bounds = |ui: &Tester<Warden>| {
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .find(|node| {
                node.role == plico_renderer::SemanticRole::Dialog
                    && node.label.as_deref() == Some("Settings")
            })
            .expect("settings dialog")
            .bounds
    };
    let expected = dialog_bounds(&ui);
    for tab in ["Security", "SSH agent", "Account", "Appearance"] {
        click(&mut ui, tab);
        assert_eq!(dialog_bounds(&ui), expected, "settings moved on {tab}");
    }
}

#[test]
fn pin_setup_masks_secrets_and_requires_matching_digits() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Event, Reply, Request};
    let mut app = english_app();
    app.session.authenticated = true;
    app.settings.open = true;
    app.settings.tab = "security".into();
    app.session.active_account_id = Some("synthetic-account".into());
    let mut ui = Tester::new(app, 1000, 720).unwrap();
    click(&mut ui, "Set PIN…");
    let has_field = |ui: &Tester<Warden>, label: &str| {
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|node| node.label.as_deref() == Some(label))
    };
    let reply = |ui: &mut Tester<Warden>, result| {
        let ticket = ui.view().pending.unwrap();
        ui.update_view(|view| view.apply(Event { ticket, result }))
            .unwrap();
    };
    assert!(has_field(&ui, "Master password"));
    assert!(!has_field(&ui, "New PIN"));
    assert!(!has_field(&ui, "Confirm PIN"));
    text(&mut ui, "Master password", "synthetic-password");
    assert!(!ui.text_evidence().contains("synthetic-password"));
    click(&mut ui, "Continue");
    assert!(ui.view().commands.iter().any(|command| matches!(command,
        HostCommand::Account {request, ..} if matches!(request.as_ref(),
            Request::AuthorizePin(password) if **password == "synthetic-password"
        )
    )));
    assert!(!has_field(&ui, "New PIN"));
    reply(&mut ui, Err("Incorrect master password".into()));
    assert!(ui.text_evidence().contains("Incorrect master password"));
    assert!(!has_field(&ui, "New PIN"));
    let authorize = |ui: &mut Tester<Warden>| {
        text(ui, "Master password", "synthetic-password");
        ui.execute(Command::Key {
            key: "Enter".into(),
        })
        .unwrap();
        reply(ui, Ok(Reply::PinAuthorized(Default::default())));
        assert!(!has_field(ui, "Master password"));
        assert!(has_field(ui, "New PIN"));
        assert!(has_field(ui, "Confirm PIN"));
    };
    authorize(&mut ui);
    click(&mut ui, "Cancel");
    click(&mut ui, "Set PIN…");
    assert!(!has_field(&ui, "New PIN"));
    authorize(&mut ui);
    text(&mut ui, "New PIN", "012345");
    text(&mut ui, "Confirm PIN", "654321");
    assert!(!ui.text_evidence().contains("012345"));
    assert!(!ui.text_evidence().contains("654321"));
    assert!(ui.text_evidence().contains("PINs do not match."));
    ui.execute(Command::Key {
        key: "Enter".into(),
    })
    .unwrap();
    assert!(ui.view().pending.is_none());
    for _ in 0..6 {
        ui.execute(Command::Key {
            key: "Backspace".into(),
        })
        .unwrap();
    }
    text(&mut ui, "Confirm PIN", "012345");
    assert!(!ui.text_evidence().contains("PINs do not match."));
    click(&mut ui, "Save PIN");
    assert!(ui.view().commands.iter().any(|command| matches!(command,
        HostCommand::Account {request, ..} if matches!(request.as_ref(),
            Request::ConfigurePin(Some((_, pin, plicowarden_sdk::PinMode::Session))) if **pin == "012345"
        )
    )));
    reply(&mut ui, Err("PIN setup expired".into()));
    assert!(has_field(&ui, "Master password"));
    assert!(!has_field(&ui, "New PIN"));
    authorize(&mut ui);
    text(&mut ui, "New PIN", "012345");
    text(&mut ui, "Confirm PIN", "012345");
    ui.execute(Command::Click(Target::new(
        "checkbox",
        "Require master password on restart",
    )))
    .unwrap();
    assert!(ui.text_evidence().contains("offline"));
    click(&mut ui, "Save PIN");
    assert!(
        matches!(ui.view().commands.last(),Some(HostCommand::Account{request,..})
        if matches!(request.as_ref(),Request::ConfigurePin(Some((_,_,plicowarden_sdk::PinMode::Persistent)))))
    );
    reply(&mut ui, Ok(Reply::PinConfigured(true)));
    assert!(!ui.view().busy);
    assert!(ui.view().settings.open);
    assert!(!has_field(&ui, "New PIN"));
    assert!(!has_field(&ui, "Master password"));
}

#[test]
fn touch_id_confirmation_masks_the_password_and_handles_cancel_retry_and_success() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Event, Reply, Request};

    let mut app = english_app();
    app.session.authenticated = true;
    app.settings.open = true;
    app.settings.tab = "security".into();
    app.login.email = "fixture@example.invalid".into();
    let config = app.account_configuration();
    let id = plicowarden_sdk::cache::account_id(&config).unwrap();
    app.session.active_account_id = Some(id.clone());
    app.saved_accounts
        .push(plicowarden_sdk::cache::SavedAccount {
            id,
            config,
            cached_at: 0,
            biometric_unlock: false,
        });
    let mut ui = Tester::new(app, 1000, 720).unwrap();
    assert!(
        !ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|node| { node.label.as_deref() == Some("Master password") })
    );
    if plicowarden_sdk::biometric::SUPPORTED {
        click(
            &mut ui,
            &format!("Enable {}…", plicowarden_sdk::biometric::NAME),
        );
    } else {
        ui.update_view(|view| view.settings.biometric_modal_open = true)
            .unwrap();
    }
    let enter = Command::Key {
        key: "Enter".into(),
    };
    let escape = Command::Key {
        key: "Escape".into(),
    };
    let secret = "synthetic-touch-id-password";

    ui.execute(enter.clone()).unwrap();
    assert!(ui.view().pending.is_none());
    ui.execute(Command::Text {
        text: secret.into(),
    })
    .unwrap();
    assert!(
        !ui.view().login.biometric_password.is_empty(),
        "the password field must autofocus"
    );
    assert!(!ui.text_evidence().contains(secret));
    ui.execute(escape.clone()).unwrap();
    assert!(!ui.view().settings.biometric_modal_open);
    assert!(ui.view().login.biometric_password.is_empty());
    assert!(ui.view().settings.open);

    ui.update_view(|view| view.settings.biometric_modal_open = true)
        .unwrap();
    text(&mut ui, "Master password", secret);
    ui.execute(enter).unwrap();
    let ticket = ui.view().pending.expect("Touch ID enrollment in progress");
    let prompt_hint = if cfg!(windows) {
        "Complete the Windows Security prompt."
    } else {
        "Complete the Touch ID prompt."
    };
    assert!(ui.nodes().iter().any(|node| {
        node.text()
            .is_some_and(|text| text.starts_with(prompt_hint))
    }));
    assert!(ui.view().commands.iter().any(|command| matches!(
        command,
        HostCommand::Account { request, .. }
            if matches!(request.as_ref(), Request::ConfigureBiometric { password: Some(password) } if password.as_str() == secret)
    )));
    assert!(ui.view().login.biometric_password.is_empty());
    ui.execute(escape).unwrap();
    assert!(ui.view().settings.biometric_modal_open);

    let message = "Incorrect master password";
    ui.update_view(|view| {
        view.apply(Event {
            ticket,
            result: Err(message.into()),
        })
    })
    .unwrap();
    assert!(ui.view().settings.biometric_modal_open);
    assert!(ui.nodes().iter().any(|node| node.text() == Some(message)));
    assert!(!ui.nodes().iter().any(|node| {
        node.text()
            .is_some_and(|text| text.starts_with(prompt_hint))
    }));
    text(&mut ui, "Master password", secret);
    click(
        &mut ui,
        &format!("Enable {}", plicowarden_sdk::biometric::NAME),
    );
    let ticket = ui.view().pending.unwrap();
    ui.update_view(|view| {
        view.apply(Event {
            ticket,
            result: Ok(Reply::BiometricConfigured(true)),
        })
    })
    .unwrap();
    assert!(!ui.view().settings.biometric_modal_open);
    assert!(ui.view().settings.open);
    assert!(ui.view().login.biometric_password.is_empty());
}

#[test]
fn preview_forms_and_compact_layout_have_valid_native_trees() {
    for (width, height) in [(1440, 1000), (1000, 720), (820, 640)] {
        for screen in [
            "vault",
            "settings",
            "ssh-history",
            "login",
            "editor",
            "generator",
        ] {
            let app = PreviewConfig {
                screen: screen.into(),
                ..Default::default()
            }
            .app();
            let ui = Tester::new(app, width, height).unwrap();
            assert!(!ui.snapshot().exposed_nodes().is_empty());
            for node in ui.nodes() {
                assert!(node.rect.iter().all(|v| v.is_finite()));
            }
        }
    }
}

#[test]
fn narrow_windows_switch_panes_instead_of_squeezing_three_columns() {
    // 820: list and detail share the window; the sidebar is a separate pane.
    let mut ui = Tester::new(english_app(), 820, 640).unwrap();
    let labels = |ui: &Tester<Warden>| {
        ui.snapshot()
            .exposed_nodes()
            .into_iter()
            .filter_map(|node| node.label.clone())
            .collect::<Vec<_>>()
    };
    assert!(!labels(&ui).iter().any(|label| label == "All Items"));
    assert!(labels(&ui).iter().any(|label| label == "Select GitHub"));
    assert!(labels(&ui).iter().any(|label| label == "Copy username"));
    click(&mut ui, "Toggle sidebar");
    assert!(labels(&ui).iter().any(|label| label == "All Items"));
    assert!(!labels(&ui).iter().any(|label| label == "Select GitHub"));
    click(&mut ui, "Back");
    assert!(labels(&ui).iter().any(|label| label == "Select GitHub"));

    // 600: one pane at a time; selecting an item opens the detail, Back returns.
    let mut ui = Tester::new(english_app(), 600, 640).unwrap();
    assert!(labels(&ui).iter().any(|label| label == "Select GitHub"));
    assert!(!labels(&ui).iter().any(|label| label == "Copy username"));
    click(&mut ui, "Select GitHub");
    assert!(labels(&ui).iter().any(|label| label == "Copy username"));
    assert!(!labels(&ui).iter().any(|label| label == "Select GitHub"));
    click(&mut ui, "Back");
    assert!(labels(&ui).iter().any(|label| label == "Select GitHub"));
    assert!(!labels(&ui).iter().any(|label| label == "Copy username"));
}

#[test]
fn login_uses_a_branded_split_or_centered_card_and_vault_columns_keep_their_widths() {
    for (width, height) in [(1440, 1000), (1000, 720), (820, 640), (700, 640)] {
        let app = PreviewConfig {
            screen: "login".into(),
            ..Default::default()
        }
        .app();
        let ui = Tester::new(app, width, height).unwrap();
        let snapshot = ui.snapshot();
        let signin = snapshot
            .exposed_nodes()
            .into_iter()
            .find(|n| n.label.as_deref() == Some("Continue"))
            .unwrap();
        let center = (signin.bounds[0] + signin.bounds[2]) * 0.5;
        // A wide login splits into the brand pane and the form pane; narrow
        // windows keep the single centered card.
        let expected = if width >= 900 {
            let brand = (width as f32 * 0.44).clamp(280., 560.);
            width as f32 * 0.5 + brand * 0.5
        } else {
            width as f32 * 0.5
        };
        assert!(
            (center - expected).abs() < 2.,
            "{width}: {center}, expected {expected}"
        );
        assert!(signin.bounds[0] >= 24. && signin.bounds[2] <= width as f32 - 24.);
    }
    let ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let snapshot = ui.snapshot();
    let selected = snapshot
        .exposed_nodes()
        .into_iter()
        .find(|n| n.label.as_deref() == Some("Select GitHub"))
        .unwrap();
    // 280 px sidebar + 12 px gutter + 6 px list padding.
    assert!(
        (selected.bounds[0] - 298.).abs() <= 1.,
        "selection bounds {:?}",
        selected.bounds
    );
    let nodes = ui.nodes();
    let heading = nodes
        .iter()
        .find(|n| {
            n.text() == Some("GitHub") && n.text_style().is_some_and(|style| style.font_size >= 20.)
        })
        .unwrap();
    assert!(
        heading.rect[0] > selected.bounds[2] + 12.,
        "heading bounds {:?}",
        heading.rect
    );
}

#[cfg(target_os = "macos")]
#[test]
fn mac_vault_shortcuts_respect_drafts_modifiers_and_sync_state() {
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_tree::TreeView;
    let mut app = english_app();
    let now = std::time::Duration::ZERO;
    let cmd = |key: &str| KeyEvent::logical(KeyPhase::Down, key, Modifiers::META);
    assert!(!app.on_unhandled_key(&cmd("r"), now));
    app.session.authenticated = true;
    let mut shifted = cmd("K");
    shifted.modifiers |= Modifiers::SHIFT;
    assert!(!app.on_unhandled_key(&shifted, now));
    assert!(!app.session.palette.modal_open);
    let mut repeated = cmd("k");
    repeated.repeat = true;
    assert!(!app.on_unhandled_key(&repeated, now));
    assert!(app.on_unhandled_key(&cmd("n"), now));
    app.session.editor.as_mut().unwrap().favorite = true;
    assert!(!app.on_unhandled_key(&cmd("n"), now));
    assert!(!app.on_unhandled_key(&cmd("r"), now));
    assert!(app.session.editor.take().unwrap().favorite);
    assert!(app.commands.is_empty());
    assert!(app.on_unhandled_key(&cmd("r"), now));
    assert!(app.session.sync_progress_open);
    assert!(!app.on_unhandled_key(&cmd("r"), now));
    assert_eq!(app.commands.len(), 1);
}

#[test]
fn app_shortcuts_toggle_palette_settings_and_vault_actions() {
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_tree::TreeView;
    fn shortcut(key: &str, modifiers: Modifiers) -> KeyEvent {
        KeyEvent {
            code: format!("Key{}", key.to_uppercase()),
            ..KeyEvent::logical(KeyPhase::Down, key, modifiers)
        }
    }
    let mut app = english_app();
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    assert!(app.on_unhandled_key(&shortcut("f", primary), std::time::Duration::ZERO));
    assert!(app.session.palette.modal_open);
    app.session.palette.modal_open = false;
    assert!(app.on_unhandled_key(&shortcut("k", primary), std::time::Duration::ZERO));
    assert!(app.session.palette.modal_open);
    assert!(app.on_unhandled_key(&shortcut("k", primary), std::time::Duration::ZERO));
    assert!(!app.session.palette.modal_open);
    assert!(app.on_unhandled_key(&shortcut(",", primary), std::time::Duration::ZERO));
    assert!(app.settings.open);
    assert!(app.on_unhandled_key(&shortcut(",", primary), std::time::Duration::ZERO));
    assert!(!app.settings.open);
    assert!(app.on_unhandled_key(&shortcut("g", primary), std::time::Duration::ZERO));
    assert!(app.router.show(plicowarden::model::Page::Generator));
    app.session.authenticated = true;
    assert!(app.on_unhandled_key(&shortcut("n", primary), std::time::Duration::ZERO));
    assert!(app.session.editor.is_some());
    assert!(app.on_unhandled_key(&shortcut("l", primary), std::time::Duration::ZERO));
    assert!(!app.session.authenticated);
    assert!(!app.on_unhandled_key(
        &shortcut("k", Modifiers::empty()),
        std::time::Duration::ZERO
    ));
}

#[test]
fn arrow_keys_move_the_list_selection() {
    use plico::{KeyEvent, KeyPhase, Modifiers};
    use plico_tree::TreeView;
    fn arrow(key: &str) -> KeyEvent {
        KeyEvent {
            code: key.into(),
            ..KeyEvent::logical(KeyPhase::Down, key, Modifiers::empty())
        }
    }
    let mut app = english_app();
    let initial = app.session.selected.clone();
    assert!(app.on_unhandled_key(&arrow("ArrowDown"), std::time::Duration::ZERO));
    assert_ne!(app.session.selected, initial);
    assert!(app.on_unhandled_key(&arrow("ArrowUp"), std::time::Duration::ZERO));
    assert_eq!(app.session.selected, initial);
}

#[test]
fn generator_mode_controls_produce_values_through_real_buttons() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Generator");
    ui.update_view(|app| app.generator.options.separator = "/".into())
        .unwrap();
    click(&mut ui, "Passphrase");
    click(&mut ui, "Generate passphrase");
    assert_eq!(ui.view().session.generator.generated.split('/').count(), 6);
    click(&mut ui, "Username");
    assert!(
        ui.view()
            .session
            .generator
            .generated
            .rsplit_once('-')
            .is_some_and(
                |(_, suffix)| suffix.len() == 4 && suffix.bytes().all(|b| b.is_ascii_digit())
            )
    );
    click(&mut ui, "Generate username");
    assert!(
        ui.view()
            .session
            .generator
            .generated
            .rsplit_once('-')
            .is_some_and(
                |(_, suffix)| suffix.len() == 4 && suffix.bytes().all(|b| b.is_ascii_digit())
            )
    );
    click(&mut ui, "Copy generated value");
    assert!(
        matches!(ui.view().commands.last(), Some(plicowarden::model::HostCommand::Account { request, .. }) if matches!(request.as_ref(), plicowarden_sdk::Request::CopyText(_)))
    );
}

#[cfg(any(unix, windows))]
#[test]
fn ssh_settings_enable_and_disable_the_platform_agent() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Event, Reply, Request};
    let mut app = PreviewConfig {
        screen: "settings".into(),
        ..Default::default()
    }
    .app();
    app.session.authenticated = true;
    app.settings.tab = "ssh".into();
    let mut ui = Tester::new(app, 1200, 800).unwrap();
    click(&mut ui, "Enable SSH agent");
    assert!(
        matches!(ui.view().commands.last(), Some(HostCommand::Account{request,..}) if matches!(**request,Request::SshAgent(true)))
    );
    let path = if cfg!(windows) {
        r"\\.\pipe\plicowarden-preview"
    } else {
        "/synthetic/agent.sock"
    };
    ui.update_view(|app| {
        app.apply(Event {
            ticket: app.pending.unwrap(),
            result: Ok(Reply::SshStatus(Some(path.into()))),
        })
    })
    .unwrap();
    assert_eq!(ui.view().session.ssh.socket.as_deref(), Some(path));
    click(&mut ui, "Disable SSH agent");
    assert!(
        matches!(ui.view().commands.last(), Some(HostCommand::Account{request,..}) if matches!(**request,Request::SshAgent(false)))
    );
}

#[test]
fn ssh_approval_requires_an_explicit_decision_and_lock_discards_it() {
    let app = PreviewConfig {
        screen: "ssh-approval".into(),
        ..Default::default()
    }
    .app();
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    assert_eq!(ui.view().session.ssh.approvals.len(), 1);
    assert!(ui.view().commands.is_empty());
    click(&mut ui, "Allow SSH signature once");
    assert!(ui.view().session.ssh.approvals.is_empty());
    assert!(matches!(
        ui.view().commands.last(),
        Some(plicowarden::model::HostCommand::SshDecision { id: 1, allow: true })
    ));
    ui.update_view(|view| view.lock()).unwrap();
    assert!(ui.view().session.ssh.socket.is_none());
    assert!(!ui.view().session.ssh.modal_open);
    // Stale public approval after lock cannot reopen the signing dialog.
    ui.update_view(|view| {
        view.apply(plicowarden_sdk::Event {
            ticket: 0,
            result: Ok(plicowarden_sdk::Reply::SshApproval(
                plicowarden_sdk::ssh_agent::Approval {
                    id: 2,
                    name: "stale".into(),
                    fingerprint: "synthetic".into(),
                    process_id: None,
                },
            )),
        })
    })
    .unwrap();
    assert!(ui.view().session.ssh.approvals.is_empty());
}

#[test]
fn ssh_access_history_records_outcomes_filters_and_clears() {
    use plicowarden_sdk::ssh_agent::{AccessRecord, Outcome};
    let app = PreviewConfig {
        screen: "settings".into(),
        ..Default::default()
    }
    .app();
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    for (id, name, outcome) in [
        (1, "Key One", Outcome::Allowed),
        (2, "Key Two", Outcome::Denied),
        (3, "Key Three", Outcome::TimedOut),
    ] {
        ui.update_view(|view| {
            view.apply(plicowarden_sdk::Event {
                ticket: 0,
                result: Ok(plicowarden_sdk::Reply::SshAccess(AccessRecord {
                    id,
                    name: name.into(),
                    fingerprint: format!("SHA256:synthetic-{id}"),
                    process_id: Some(4000 + id as u32),
                    outcome,
                    at: 1,
                })),
            })
        })
        .unwrap();
    }
    assert_eq!(ui.view().session.ssh.history.len(), 3);
    click(&mut ui, "SSH agent");
    ui.execute(Command::Click(Target::new("radio", "History")))
        .unwrap();
    assert_eq!(ui.view().session.ssh.view, plicowarden::model::SSH_HISTORY);
    let shown =
        |ui: &Tester<Warden>, value: &str| ui.nodes().iter().any(|node| node.text() == Some(value));
    ui.execute(Command::Snapshot).unwrap();
    assert!(shown(&ui, "Key One"));
    assert!(shown(&ui, "Key Two"));
    assert!(shown(&ui, "Denied"));
    assert!(shown(&ui, "PID 4002 · SHA256:synthetic-2"));
    click(&mut ui, "Not allowed");
    ui.execute(Command::Snapshot).unwrap();
    assert!(!shown(&ui, "Key One"));
    assert!(shown(&ui, "Key Two"));
    assert!(shown(&ui, "Key Three"));
    click(&mut ui, "Clear history");
    assert!(ui.view().session.ssh.history.is_empty());
    assert!(matches!(
        ui.view().commands.last(),
        Some(plicowarden::model::HostCommand::Account { request, .. })
            if matches!(request.as_ref(), plicowarden_sdk::Request::ClearSshHistory)
    ));
}

fn static_icons(ui: &Tester<Warden>, bounds: [f32; 4]) -> Vec<([f32; 4], plico::Color)> {
    ui.nodes()
        .iter()
        .filter_map(|node| {
            let svg = node
                .widget
                .as_any()
                .downcast_ref::<plico_tree::widgets::SvgWidget>()?;
            let [x0, y0, x1, y1] = node.rect;
            (x0 >= bounds[0] && y0 >= bounds[1] && x1 <= bounds[2] && y1 <= bounds[3])
                .then_some((node.rect, svg.foreground()))
        })
        .collect()
}

#[test]
fn notifications_keep_the_bell_centered_and_the_backdrop_translucent() {
    use plico_renderer::{PaintCommand, Point, PointerPhase, UiEvent};

    let mut app = PreviewConfig {
        screen: "notifications".into(),
        ..Default::default()
    }
    .app();
    app.notifications.open = false;
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    let snapshot = ui.snapshot();
    let sidebar_entry_width = |label| {
        let bounds = snapshot
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap()
            .bounds;
        bounds[2] - bounds[0]
    };
    assert_eq!(
        sidebar_entry_width("Archive"),
        sidebar_entry_width("All Items")
    );
    assert_eq!(
        sidebar_entry_width("Trash"),
        sidebar_entry_width("All Items")
    );
    let trigger = snapshot
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Notifications"))
        .unwrap()
        .bounds;
    let (bell, _) = static_icons(&ui, trigger)[0];
    assert!(((bell[1] + bell[3]) - (trigger[1] + trigger[3])).abs() <= 1.);

    click(&mut ui, "Notifications");
    assert!(ui.view().notifications.open);
    let black_fills = |ui: &Tester<Warden>| {
        ui.scene()
            .flattened()
            .commands
            .iter()
            .filter_map(|command| match command {
                PaintCommand::Fill {
                    brush: peniko::Brush::Solid(color),
                    ..
                } if color.components[..3] == [0.; 3] => Some(color.components[3]),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let resting = black_fills(&ui);
    assert!(resting.iter().any(|alpha| (alpha - 0.12).abs() < 0.01));
    let point = Point { x: 600., y: 700. };
    let [down, up] = UiEvent::click(point);
    for event in [UiEvent::mouse_move(point), down, up] {
        let released =
            matches!(&event, UiEvent::Pointer(pointer) if pointer.phase == PointerPhase::Up);
        ui.dispatch_event(event).unwrap();
        if !released {
            assert!(ui.view().notifications.open);
            assert_eq!(black_fills(&ui), resting);
        }
    }
    assert!(!ui.view().notifications.open);
}

#[test]
fn sidebar_icons_and_labels_share_the_button_center() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let check = |ui: &Tester<Warden>, label| {
        let snapshot = ui.snapshot();
        let bounds = snapshot
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap()
            .bounds;
        let nodes = ui.nodes();
        let title = nodes
            .iter()
            .find(|node| {
                node.text() == Some(label)
                    && node.rect[0] >= bounds[0]
                    && node.rect[1] >= bounds[1]
                    && node.rect[3] <= bounds[3]
            })
            .unwrap()
            .rect;
        let icon = static_icons(ui, [bounds[0], bounds[1], title[0], bounds[3]])[0].0;
        if label != "Appearance" {
            assert!((icon[2] - icon[0] - 20.).abs() < 0.1);
        }
        let center = |rect: [f32; 4]| (rect[1] + rect[3]) * 0.5;
        assert!((center(icon) - center(bounds)).abs() <= 0.5);
        assert!((center(title) - center(bounds)).abs() <= 0.5);
    };
    check(&ui, "All Items");
    check(&ui, "Generator");
    click(&mut ui, "Settings");
    check(&ui, "Appearance");
}

#[test]
fn pointer_selection_keeps_the_row_in_place_without_a_keyboard_outline() {
    use plico_renderer::{PaintCommand, UiEvent};
    use plico_tree::TreeView;

    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let row = ui
        .snapshot()
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some("Select Linear"))
        .unwrap()
        .bounds;
    let row_title = |ui: &Tester<Warden>| {
        ui.nodes()
            .into_iter()
            .find(|node| node.text() == Some("Linear") && node.rect[0] < row[2])
            .unwrap()
            .rect
    };
    let outline_count = |ui: &Tester<Warden>| {
        let focus = plico_tree::style::resolve_color(&ui.view().theme(), plico::Color::Focus);
        ui.scene()
            .flattened()
            .commands
            .iter()
            .filter(|command| {
                matches!(command, PaintCommand::Stroke { brush: peniko::Brush::Solid(color), .. } if *color == focus)
            })
            .count()
    };
    let before = row_title(&ui);
    let outlines_before = outline_count(&ui);
    for event in UiEvent::click(plico_renderer::Point::center_of(row)) {
        ui.dispatch_event(event).unwrap();
    }
    assert_eq!(ui.view().session.selected, "linear");
    assert_eq!(row_title(&ui)[0], before[0]);
    assert_eq!(row_title(&ui)[1], before[1]);
    assert_eq!(outline_count(&ui), outlines_before);
}

#[test]
fn appearance_saves_and_resets_zoom_without_a_live_scale_slider() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Settings");
    assert!(
        !ui.snapshot()
            .nodes
            .iter()
            .any(|node| node.label.as_deref() == Some("Interface scale"))
    );
    ui.update_view(|view| {
        view.zoom.set(0.85);
    })
    .unwrap();
    click(&mut ui, "Save appearance");
    assert!(
        matches!(ui.view().commands.last(), Some(plicowarden::model::HostCommand::SaveAppearance(value)) if (value.ui_scale-0.85).abs()<0.001)
    );
    click(&mut ui, "Reset appearance");
    assert_eq!(
        ui.view().zoom.factor(),
        plicowarden::appearance::Appearance::default().ui_scale
    );
}

#[test]
fn login_steps_preserve_email_clear_password_and_keep_server_choices() {
    let mut ui = Tester::new(
        PreviewConfig {
            screen: "login".into(),
            ..Default::default()
        }
        .app(),
        820,
        640,
    )
    .unwrap();
    let has_text = |ui: &Tester<Warden>, expected: &str| {
        ui.nodes().iter().any(|node| node.text() == Some(expected))
    };
    assert!(has_text(&ui, "bitwarden.com"));
    assert!(has_text(&ui, "Bitwarden · United States"));
    text(&mut ui, "Email address", "bad-address");
    click(&mut ui, "Continue");
    assert!(!ui.view().login.password_step);
    assert!(!ui.view().error.is_empty());
    ui.update_view(|view| view.login.email = "person@example.invalid".into())
        .unwrap();
    click(&mut ui, "Continue");
    assert!(has_text(&ui, "bitwarden.com"));
    text(&mut ui, "Master password", "synthetic-secret");
    let ime = ui.ime_state().expect("password field accepts composition");
    assert_eq!(
        ime.input.purpose,
        plico_renderer::WidgetImePurpose::Password
    );
    assert!(ime.input.surrounding_text.is_empty());
    ui.dispatch_event(plico_renderer::UiEvent::ime_preedit("zhong", None))
        .unwrap();
    ui.dispatch_event(plico_renderer::UiEvent::ime_commit("中文ＡA"))
        .unwrap();
    assert!(ui.ime_state().unwrap().input.surrounding_text.is_empty());
    assert!(!ui.text_evidence().contains("中文ＡA"));
    use plico_renderer::SemanticRole::{Button, TextInput};
    let reveal_bounds = |ui: &Tester<Warden>, role, label: &str| {
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .find(|node| node.role == role && node.label.as_deref() == Some(label))
            .unwrap()
            .bounds
    };
    let [_, top, right, bottom] = reveal_bounds(&ui, TextInput, "Master password");
    let eye @ [x, y, r, b] = reveal_bounds(&ui, Button, "Show master password");
    assert_eq!((r - x, b - y), (24., 24.));
    assert_eq!((y - top, right - r, bottom - b), (4., 4., 4.));
    click(&mut ui, "Show master password");
    assert_eq!(reveal_bounds(&ui, Button, "Hide master password"), eye);
    assert!(ui.view().login.show_password);
    assert_eq!(
        ui.view().login.password.with_value(str::to_owned),
        "synthetic-secret中文ＡA"
    );
    click(&mut ui, "Hide master password");
    assert!(!ui.view().login.show_password);
    click(&mut ui, "Back");
    assert!(ui.view().login.password.is_empty());
    assert_eq!(ui.view().login.email, "person@example.invalid");
    click(&mut ui, "Change server");
    click(&mut ui, "Self-hosted");
    text(&mut ui, "Server URL", "https://vault.example.invalid");
    click(&mut ui, "Done");
    click(&mut ui, "Continue");
    assert_eq!(ui.view().login.region, "self-hosted");
    assert_eq!(ui.view().login.server, "https://vault.example.invalid");
    assert!(has_text(&ui, "vault.example.invalid"));
    assert!(has_text(&ui, "Self-hosted server"));
    text(&mut ui, "Master password", "synthetic-secret");
    click(&mut ui, "Sign in");
    assert!(has_text(&ui, "vault.example.invalid"));
    assert!(has_text(&ui, "Target · vault.example.invalid"));
}

#[test]
fn supported_window_sizes_show_navigation_items_and_details_by_default() {
    let initial = plicowarden::display::window_options(false).initial_inner_size;
    for (width, height) in [initial, (1440, 1000), (1224, 850), (1000, 720)] {
        let ui = Tester::new(english_app(), width, height).unwrap();
        let snapshot = ui.snapshot();
        let nodes = snapshot.exposed_nodes();
        let nav = nodes
            .iter()
            .find(|n| {
                n.label.as_deref() == Some("All Items")
                    && n.role == plico_renderer::SemanticRole::Button
            })
            .unwrap();
        let item = nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Select GitHub"))
            .unwrap();
        let details = nodes
            .iter()
            .find(|n| {
                n.label.as_deref() == Some("Copy username")
                    && n.role == plico_renderer::SemanticRole::Button
            })
            .unwrap();
        assert!(
            nav.bounds[2] <= item.bounds[0],
            "navigation and list overlap at {width}"
        );
        assert!(
            item.bounds[2] < details.bounds[0],
            "list and details overlap at {width}"
        );
        assert!(
            details.bounds[2] <= width as f32,
            "details overflow at {width}"
        );
    }
}

#[test]
fn folders_remain_visible_in_demo_and_loaded_folders_filter_items() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "No folder");
    assert_eq!(ui.view().visible().len(), 12);
    let mut app = PreviewConfig {
        screen: "folders".into(),
        ..Default::default()
    }
    .app();
    let folder = app.session.folders[0].clone();
    let path = plicowarden::model::folder_path(&folder.name);
    let expected = app
        .session
        .items
        .iter()
        .filter(|item| {
            !item.deleted
                && !item.archived
                && item.folder.as_deref().is_some_and(|id| {
                    app.session
                        .folders
                        .iter()
                        .find(|candidate| candidate.id == id)
                        .is_some_and(|candidate| {
                            let candidate = plicowarden::model::folder_path(&candidate.name);
                            candidate == path || candidate.starts_with(&format!("{path}/"))
                        })
                })
        })
        .count();
    app.session.folders_modal_open = false;
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    click(&mut ui, &folder.name);
    assert_eq!(ui.view().session.filter, format!("path:{}", folder.name));
    assert_eq!(ui.view().visible().len(), expected);
    click(&mut ui, "Manage folders");
    assert!(
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|node| node.label.as_deref() == Some("New folder name"))
    );
}

#[test]
fn navigation_columns_scale_with_viewport_at_desktop_and_compact_sizes() {
    for (width, height, sidebar, list, row_height) in [
        (1440, 1000, 280., 360., 36.),
        (1200, 800, 264., 336., 36.),
        (1000, 720, 240., 280., 36.),
        (950, 720, 240., 280., 36.),
    ] {
        let ui = Tester::new(english_app(), width, height).unwrap();
        let snapshot = ui.snapshot();
        let nodes = snapshot.exposed_nodes();
        let nav = nodes
            .iter()
            .find(|n| {
                n.label.as_deref() == Some("All Items")
                    && n.role == plico_renderer::SemanticRole::Button
            })
            .unwrap();
        let item = nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Select GitHub"))
            .unwrap();
        // The full-height navigation rail has 8 px of menu padding.
        // Measure its slot from the list edge independently of the row.
        let sidebar_width = item.bounds[0] - 18.;
        assert!((nav.bounds[3] - nav.bounds[1] - row_height).abs() <= 1.);
        assert!((nav.bounds[0] - 8.).abs() <= 1.);
        assert!((sidebar_width - nav.bounds[2] - 8.).abs() <= 1.);
        let list_width = item.bounds[2] - item.bounds[0] + 24.;
        assert!(
            (sidebar_width - sidebar).abs() <= 2.,
            "{width}: sidebar={sidebar_width}, expected {sidebar}"
        );
        assert!(
            (list_width - list).abs() <= 2.,
            "{width}: list={list_width}, expected {list}"
        );
    }
}

#[test]
fn sidebar_toggle_stays_in_place_throughout_both_transitions() {
    for custom_titlebar in [false, true] {
        let app = PreviewConfig {
            screen: "vault".into(),
            custom_titlebar,
            ..Default::default()
        }
        .app();
        let mut ui = Tester::new(app, 1440, 900).unwrap();
        let bounds = |ui: &Tester<Warden>| {
            ui.snapshot()
                .nodes
                .iter()
                .find(|node| node.label.as_deref() == Some("Toggle sidebar"))
                .unwrap()
                .bounds
        };
        let initial = bounds(&ui);
        for _ in 0..2 {
            click(&mut ui, "Toggle sidebar");
            assert_eq!(bounds(&ui), initial);
            for ms in [100, 200] {
                ui.advance(std::time::Duration::from_millis(ms)).unwrap();
                assert_eq!(bounds(&ui), initial);
            }
        }
    }
}

#[test]
fn desktop_sidebar_animates_layout_width_and_retains_its_exit() {
    fn left(ui: &Tester<Warden>, label: &str) -> f32 {
        ui.snapshot()
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("missing {label}"))
            .bounds[0]
    }
    fn detail_width(ui: &Tester<Warden>) -> f32 {
        ui.nodes()
            .iter()
            .filter(|node| {
                node.scroll().is_some_and(|port| {
                    port.scrollable() && port.axis() == plico_tree::widgets::ScrollAxis::Vertical
                })
            })
            .max_by(|a, b| a.rect[0].total_cmp(&b.rect[0]))
            .map(|node| node.rect[2] - node.rect[0])
            .expect("desktop detail scroll port")
    }

    let mut ui = Tester::new(english_app(), 1000, 720).unwrap();
    let open_x = left(&ui, "Select GitHub");
    let open_detail_width = detail_width(&ui);
    click(&mut ui, "Toggle sidebar");
    let close_start_x = left(&ui, "Select GitHub");
    assert!(
        (close_start_x - open_x).abs() <= 1.,
        "animated layout width must not jump"
    );
    assert!(
        ui.animation_deadline().is_some(),
        "application-authored presentation values need a rebuild deadline"
    );
    assert!(
        ui.snapshot()
            .nodes
            .iter()
            .any(|node| node.label.as_deref() == Some("All Items")),
        "sidebar children stay mounted during exit"
    );

    ui.advance(std::time::Duration::from_millis(60)).unwrap();
    let closing_x = left(&ui, "Select GitHub");
    let closing_detail_width = detail_width(&ui);
    assert!(closing_x < open_x, "content should move left during close");
    assert!(
        ui.snapshot()
            .nodes
            .iter()
            .any(|node| node.label.as_deref() == Some("Copy username")),
        "the detail column must remain mounted during sidebar motion"
    );

    ui.advance(std::time::Duration::from_millis(200)).unwrap();
    let closed_x = left(&ui, "Select GitHub");
    let closed_detail_width = detail_width(&ui);
    assert!(closed_x < closing_x);
    assert!(
        open_x - closing_x < (open_x - closed_x) * 0.65,
        "the first 60 ms must not consume most of the sidebar travel"
    );
    assert!(
        open_detail_width < closing_detail_width && closing_detail_width < closed_detail_width,
        "detail width must follow the animated sidebar width: open={open_detail_width}, \
         moving={closing_detail_width}, closed={closed_detail_width}"
    );

    click(&mut ui, "Toggle sidebar");
    let reverse_x = left(&ui, "Select GitHub");
    assert!((reverse_x - closed_x).abs() <= 1., "opening must not jump");
    assert!((detail_width(&ui) - closed_detail_width).abs() <= 1.);
    ui.advance(std::time::Duration::from_millis(60)).unwrap();
    let opening_detail_width = detail_width(&ui);
    assert!(
        open_detail_width < opening_detail_width && opening_detail_width < closed_detail_width,
        "detail must shrink progressively while the sidebar opens"
    );
    ui.advance(std::time::Duration::from_millis(200)).unwrap();
    assert!((left(&ui, "Select GitHub") - open_x).abs() <= 1.);
    assert!((detail_width(&ui) - open_detail_width).abs() <= 1.);
}

#[test]
fn overflowing_sidebar_accepts_wheel_scroll() {
    use plico_renderer::{GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent};

    let mut app = english_app();
    app.session.folders.clear();
    let mut ui = Tester::new(app, 1000, 500).unwrap();
    let nodes = ui.nodes();
    let sidebar = nodes
        .iter()
        .find(|node| {
            node.scroll().is_some_and(|port| {
                port.scrollable() && port.axis() == plico_tree::widgets::ScrollAxis::Vertical
            }) && node.scroll().is_some_and(|port| port.max_scroll() > 0.)
                && node.rect[0] < 40.
                && node.rect[2] < 300.
        })
        .expect("compact sidebar content should overflow instead of shrinking");
    let sidebar_id = sidebar.id;
    let position = Point {
        x: (sidebar.rect[0] + sidebar.rect[2]) as f64 * 0.5,
        y: (sidebar.rect[1] + sidebar.rect[3]) as f64 * 0.5,
    };
    assert!(
        ui.dispatch_event(UiEvent::Wheel(WheelEvent {
            position,
            delta_x: 0.,
            delta_y: 96.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }))
        .unwrap()
        .handled
    );
    let offset = ui
        .nodes()
        .iter()
        .find(|node| node.id == sidebar_id)
        .unwrap()
        .scroll()
        .unwrap()
        .offset();
    assert!(offset > 0., "wheel should move the sidebar, got {offset}");
}

#[test]
fn large_vault_mounts_only_visible_item_rows() {
    use plico_renderer::{GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent};

    const HEIGHT: u32 = 1000;
    const ROW_PITCH: u32 = 56;
    const OVERSCAN: u32 = 3;

    fn mounted_rows(ui: &Tester<Warden>) -> Vec<String> {
        let rows: Vec<_> = ui
            .nodes()
            .iter()
            .filter_map(|node| {
                node.widget
                    .as_any()
                    .downcast_ref::<plico_tree::widgets::ButtonWidget>()
            })
            .filter_map(|button| button.label.strip_prefix("Select ").map(str::to_owned))
            .collect();
        // Include offscreen rows and allow one pinned selection. Window controls
        // vary by platform and are independent of list virtualization.
        let limit = (HEIGHT.div_ceil(ROW_PITCH) + 2 * OVERSCAN + 1) as usize;
        assert!(
            (1..=limit).contains(&rows.len()),
            "mounted {} item rows, limit {limit}",
            rows.len()
        );
        rows
    }
    for custom_titlebar in [false, true] {
        let mut app = english_app();
        let sample = app.session.items.clone();
        for batch in 0..8 {
            app.session
                .items
                .extend(sample.iter().cloned().map(|mut item| {
                    item.id = format!("{}-{batch}", item.id);
                    item.name = format!("{} {batch}", item.name);
                    item
                }));
        }
        app.custom_titlebar = custom_titlebar;
        assert!(app.visible().len() > 100);
        let mut ui = Tester::new(app, 1440, HEIGHT).unwrap();
        let before = mounted_rows(&ui);
        assert!(
            ui.dispatch_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 400., y: 400. },
                delta_x: 0.,
                delta_y: -600.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .unwrap()
            .handled
        );
        ui.advance(std::time::Duration::from_millis(250)).unwrap();
        let after = mounted_rows(&ui);
        assert!(
            before.iter().any(|name| !after.contains(name)),
            "scrolling must unmount old rows"
        );
        assert!(
            after.iter().any(|name| !before.contains(name)),
            "scrolling must mount new rows"
        );
    }
}

#[test]
fn login_progress_keeps_request_pending_rejects_stale_updates_and_stops_on_failure() {
    use plicowarden_sdk::{Event, Reply, service::LoginStage};
    let app = PreviewConfig {
        screen: "login".into(),
        ..Default::default()
    }
    .app();
    let mut ui = Tester::new(app, 1000, 720).unwrap();
    ui.update_view(|view| {
        view.login.email = "recipe@example.invalid".into();
        view.login.password_step = true;
        view.login
            .password
            .edit(plico::InputEdit::Insert(zeroize::Zeroizing::new(
                "synthetic-only".into(),
            )));
        view.login();
    })
    .unwrap();
    let ticket = ui.view().pending.unwrap();
    ui.execute(Command::Snapshot).unwrap();
    assert!(
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|n| n.role == plico_renderer::SemanticRole::ProgressBar)
    );
    for stage in [
        LoginStage::Authenticating,
        LoginStage::Syncing,
        LoginStage::Decrypting,
    ] {
        ui.update_view(|view| {
            view.apply(Event {
                ticket,
                result: Ok(Reply::LoginProgress(stage)),
            })
        })
        .unwrap();
        assert!(ui.view().busy);
        assert_eq!(ui.view().pending, Some(ticket));
        assert_eq!(ui.view().login.stage, Some(stage));
        // Production host events request a declaration rebuild. This test
        // mutates the app directly, so make that boundary explicit while the
        // spinner itself advances on retained presentation frames.
        assert!(ui.nodes().iter().any(|n| n.text() == Some(stage.label())));
    }
    ui.update_view(|view| {
        view.apply(Event {
            ticket: ticket + 1,
            result: Ok(Reply::LoginProgress(LoginStage::Authenticating)),
        })
    })
    .unwrap();
    assert_eq!(ui.view().login.stage, Some(LoginStage::Decrypting));
    ui.update_view(|view| {
        view.apply(Event {
            ticket,
            result: Err("Synthetic failure".into()),
        })
    })
    .unwrap();
    assert!(!ui.view().busy);
    assert!(ui.view().login.stage.is_none());
    assert!(ui.view().error.contains("Unlocking vault"));
    use plicowarden::login_progress::StepState;
    assert_eq!(
        ui.view()
            .login
            .progress
            .steps
            .iter()
            .map(|step| step.state)
            .collect::<Vec<_>>(),
        [StepState::Complete, StepState::Complete, StepState::Failed]
    );

    ui.update_view(|view| {
        view.apply(Event {
            ticket: 0,
            result: Ok(Reply::Locked),
        })
    })
    .unwrap();
    assert_eq!(ui.view().login.progress.steps[2].state, StepState::Failed);

    assert!(
        ui.view().error.contains("Synthetic failure"),
        "the cleanup lock must preserve the login error"
    );
    assert!(
        !ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|n| n.role == plico_renderer::SemanticRole::ProgressBar)
    );
}

fn cached_detail(id: &str, name: &str) -> plicowarden_sdk::service::ItemDetails {
    plicowarden_sdk::service::ItemDetails {
        record_fields: vec![],
        attachments: vec![],
        id: id.into(),
        name: name.into(),
        kind: "login",
        username: Some("synthetic-user".into()),
        password: None,
        uris: Vec::new(),
        notes: None,
        totp: None,
        cardholder_name: None,
        card_brand: None,
        card_number: None,
        card_exp_month: None,
        card_exp_year: None,
        card_code: None,
        favorite: false,
        has_password: false,
        has_totp: false,
        passkeys: Vec::new(),
        has_card_number: false,
        has_card_code: false,
        editable: true,
        folder_id: None,
        deleted: false,
        fields: Vec::new(),
        ssh_public_key: None,
        ssh_fingerprint: None,
        has_private_key: false,
        identity_title: None,
        first_name: None,
        middle_name: None,
        last_name: None,
        address1: None,
        address2: None,
        address3: None,
        city: None,
        state: None,
        postal_code: None,
        country: None,
        company: None,
        email: None,
        phone: None,
        ssn: None,
        passport_number: None,
        license_number: None,
        has_ssn: false,
        has_passport_number: false,
        has_license_number: false,
        password_history: Vec::new(),
    }
}

#[test]
fn passkey_presence_and_public_metadata_are_visible_in_item_details() {
    use plicowarden_sdk::service::PasskeyDetails;

    let mut app = english_app();
    app.session.authenticated = true;
    let item = app
        .session
        .items
        .iter_mut()
        .find(|item| item.id == "github")
        .unwrap();
    item.has_passkey = true;
    let item_id = item.id.clone();
    let item_name = item.name.clone();
    let mut detail = cached_detail(&item_id, &item_name);
    detail.passkeys = vec![
        PasskeyDetails {
            rp_id: "github.com".into(),
            rp_name: Some("GitHub".into()),
            user_name: Some("octocat".into()),
            user_display_name: Some("The Octocat".into()),
            created_at: 1_700_000_000,
        },
        PasskeyDetails {
            rp_id: "github.com".into(),
            rp_name: None,
            user_name: Some("work-account".into()),
            user_display_name: None,
            created_at: 1_710_000_000,
        },
    ];
    app.session.selected = item_id;
    app.session.details = Some(detail);
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    let nodes = ui.nodes();
    let texts = nodes
        .iter()
        .filter_map(|node| node.text())
        .collect::<Vec<_>>();
    for expected in [
        "Passkeys · 2",
        "GitHub",
        "The Octocat",
        "github.com",
        "work-account",
    ] {
        assert!(texts.contains(&expected), "missing passkey text {expected}");
    }
    click(&mut ui, "Passkeys");
    assert_eq!(ui.view().visible().len(), 1);
    assert_eq!(ui.view().visible()[0].id, "github");
}

#[test]
fn login_credentials_keep_copy_controls_aligned_and_copy_the_current_code() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Request, service::TotpCode};

    let mut app = english_app();
    app.session.authenticated = true;
    let mut details = cached_detail("github", "GitHub");
    details.has_password = true;
    details.has_totp = true;
    app.session.details = Some(details);
    app.session.totp.code = Some(TotpCode {
        code: "12345678".into(),
        period: 30,
        valid_for: 25,
        expires_at: i64::MAX,
    });
    app.session.totp.code_received_at = Some(std::time::Duration::ZERO);
    let mut ui = Tester::new(app, 1200, 800).unwrap();
    let snapshot = ui.snapshot();
    let bounds = |label: &str| {
        snapshot
            .exposed_nodes()
            .into_iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap()
            .bounds
    };
    let password = bounds("Copy password");
    let generate = bounds("Generate current code");
    let code = bounds("Copy code");
    assert_eq!(password[1], code[1]);
    assert!(password[2] < generate[0] && generate[2] <= code[0]);
    click(&mut ui, "Copy code");
    assert!(ui.view().commands.iter().any(|command| matches!(command,
        HostCommand::Account {request, ..} if matches!(request.as_ref(),Request::CopyText(value) if value.as_str()=="12345678")
    )));
}

#[test]
fn cached_real_item_switch_does_not_flash_global_busy_or_loading_cards() {
    let mut app = english_app();
    app.session.authenticated = true;
    let first = app.session.items[0].clone();
    let second = app.session.items[1].clone();
    app.session
        .detail_cache
        .insert(first.id.clone(), cached_detail(&first.id, &first.name));
    app.session
        .detail_cache
        .insert(second.id.clone(), cached_detail(&second.id, &second.name));
    app.session.selected = first.id.clone();
    app.session.details = app.session.detail_cache.get(&first.id).cloned();
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    click(&mut ui, &format!("Select {}", second.name));
    assert!(!ui.view().busy);
    assert_eq!(ui.view().session.details.as_ref().unwrap().id, second.id);
    assert!(ui.view().session.detail_ticket.is_some());
    assert!(
        !ui.nodes()
            .iter()
            .any(|n| { n.text().is_some_and(|text| text.starts_with("Loading")) })
    );
    let fade = |ui: &Tester<Warden>| {
        ui.scene()
            .flattened()
            .commands
            .iter()
            .find_map(|command| match command {
                plico_renderer::PaintCommand::PushLayer { alpha, .. }
                    if (0.8..1.).contains(alpha) =>
                {
                    Some(*alpha)
                }
                _ => None,
            })
    };
    let start = fade(&ui).expect("detail starts visible");
    ui.advance(std::time::Duration::from_millis(70)).unwrap();
    let middle = fade(&ui).expect("detail still moving");
    assert!(start < middle && middle < 1.);
    ui.advance(std::time::Duration::from_millis(200)).unwrap();
    let ticket = ui.view().session.detail_ticket.unwrap();
    let refreshed = cached_detail(&second.id, &second.name);
    ui.update_view(|view| {
        view.apply(plicowarden_sdk::Event {
            ticket,
            result: Ok(plicowarden_sdk::Reply::Details(Box::new(refreshed))),
        })
    })
    .unwrap();
    assert!(
        !ui.has_animation(),
        "refreshing the already-presented item must not replay its enter motion"
    );
    // Switching again after the refresh keeps using the cached fast path.
    click(&mut ui, &format!("Select {}", first.name));
    assert_eq!(ui.view().session.selected, first.id);
}

#[test]
fn uncached_item_switch_keeps_the_presented_detail_until_the_reply_is_ready() {
    let mut app = english_app();
    app.session.authenticated = true;
    let first = app.session.items[0].clone();
    let second = app.session.items[1].clone();
    app.session.selected = first.id.clone();
    app.session.details = Some(cached_detail(&first.id, &first.name));
    let mut ui = Tester::new(app, 1440, 1000).unwrap();

    click(&mut ui, &format!("Select {}", second.name));

    assert_eq!(ui.view().session.selected, second.id);
    assert_eq!(ui.view().session.details.as_ref().unwrap().id, first.id);
    assert!(ui.view().session.detail_ticket.is_some());
    assert!(
        ui.nodes()
            .iter()
            .any(|node| { node.text() == Some(first.name.as_str()) })
    );
    assert!(
        !ui.nodes()
            .iter()
            .any(|node| { node.text() == Some("Opening…") }),
        "a fast local detail read must not flash a one-frame loading label"
    );
    assert!(
        !ui.nodes()
            .iter()
            .any(|node| { node.text().is_some_and(|text| text.starts_with("Loading")) })
    );

    ui.advance(std::time::Duration::from_millis(181)).unwrap();
    assert!(
        ui.nodes()
            .iter()
            .any(|node| { node.text() == Some("Opening…") }),
        "a genuinely slow detail read still needs feedback"
    );

    let ticket = ui.view().session.detail_ticket.unwrap();
    let detail = cached_detail(&second.id, &second.name);
    ui.update_view(|view| {
        view.apply(plicowarden_sdk::Event {
            ticket,
            result: Ok(plicowarden_sdk::Reply::Details(Box::new(detail))),
        })
    })
    .unwrap();
    assert_eq!(ui.view().session.details.as_ref().unwrap().id, second.id);
    assert!(
        ui.has_animation(),
        "the keyed replacement must request its short enter animation"
    );
    ui.advance(std::time::Duration::from_millis(200)).unwrap();
    assert!(
        ui.nodes()
            .iter()
            .filter(|node| { node.text() == Some(second.name.as_str()) })
            .all(|node| node
                .text_style()
                .is_some_and(|style| style.opacity >= 0.999))
    );
    assert!(!ui.has_animation());
}

#[test]
fn downloaded_site_icon_is_declared_as_an_image_in_list_and_details() {
    let mut app = english_app();
    let png: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240,
        31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    app.session.items[0].icon = Some(plico::ImageAsset::from_bytes(png));
    app.session.selected = app.session.items[0].id.clone();
    let ui = Tester::new(app, 1440, 1000).unwrap();
    assert!(
        ui.nodes()
            .iter()
            .filter(|n| n
                .widget
                .as_any()
                .is::<plico_tree::widgets::ImageAssetWidget>())
            .count()
            >= 2
    );
}

#[test]
fn demo_logins_use_the_bitwarden_icon_service() {
    for item in plicowarden::model::demo_items() {
        if item.kind == "login" {
            let expected = format!("https://icons.bitwarden.net/{}/icon.png", item.site);
            assert_eq!(
                item.icon_url.as_deref(),
                Some(expected.as_str()),
                "{} should use the same favicon path as a real vault login",
                item.name
            );
        } else {
            assert!(
                item.icon_url.is_none(),
                "{} is not a website login",
                item.name
            );
        }
    }
}

#[test]
fn account_picker_distinguishes_identical_emails_on_different_servers_and_shows_local_unlock() {
    let mut app = english_app();
    for server in ["https://one.example.invalid", "https://two.example.invalid"] {
        let config = plicowarden_sdk::service::LoginRequest {
            email: "same@example.invalid".into(),
            region: "self-hosted".into(),
            server_url: Some(server.into()),
            server_config: None,
        };
        app.saved_accounts
            .push(plicowarden_sdk::cache::SavedAccount {
                id: plicowarden_sdk::cache::account_id(&config).unwrap(),
                config,
                cached_at: 123,
                biometric_unlock: false,
            });
    }
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    click(&mut ui, "Switch account");
    click(
        &mut ui,
        "Unlock account same@example.invalid on https://two.example.invalid",
    );
    assert_eq!(ui.view().login.server, "https://two.example.invalid");
    assert!(
        ui.view().router.show(plicowarden::model::Page::Login) && ui.view().login.password_step
    );
    assert!(ui.view().login.password.is_empty());
    assert!(ui.view().has_cached_account());
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    assert!(
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|node| node.label.as_deref() == Some("Unlock"))
    );
}

#[test]
fn locked_and_login_screens_show_distinct_headings_at_both_widths() {
    for width in [390, 1440] {
        for (screen, heading, absent) in [
            ("locked", "Vault locked", "Welcome back"),
            ("login", "Welcome back", "Vault locked"),
        ] {
            let app = PreviewConfig {
                screen: screen.into(),
                ..Default::default()
            }
            .app();
            let ui = Tester::new(app, width, 850).unwrap();
            let visible = |label: &str| ui.nodes().iter().any(|node| node.text() == Some(label));
            assert!(visible(heading));
            assert!(!visible(absent));
            if screen == "locked" {
                assert!(visible("alex@example.invalid"));
                assert!(visible("Unlock"));
            }
        }
    }
}

#[test]
fn empty_search_places_single_recovery_by_search_across_wide_compact_and_single_pane() {
    for (width, height) in [(1440, 1000), (820, 640), (600, 640)] {
        let mut app = english_app();
        app.session.search.query = "no-such-item".into();
        app.session.filter = "Favorites".into();
        let mut ui = Tester::new(app, width, height).unwrap();

        let snapshot = ui.snapshot();
        let nodes = snapshot.exposed_nodes();
        let search = nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Search all vaults"))
            .unwrap_or_else(|| panic!("{width}: missing search field"));
        let show_all: Vec<_> = nodes
            .iter()
            .filter(|n| {
                n.role == plico_renderer::SemanticRole::Button
                    && n.label.as_deref() == Some("Show all items")
            })
            .collect();
        assert_eq!(
            show_all.len(),
            1,
            "{width}: recovery must appear once without duplicate controls"
        );
        // Recovery sits inside the list pane directly below the search input.
        assert!(
            show_all[0].bounds[1] >= search.bounds[3]
                && show_all[0].bounds[1] - search.bounds[3] < 240.,
            "{width}: recovery drifted far from search: search={:?}, show_all={:?}",
            search.bounds,
            show_all[0].bounds
        );
        assert!(
            show_all[0].bounds[0] < search.bounds[2] + 120.,
            "{width}: recovery should stay in the list column beside search: search={:?}, show_all={:?}",
            search.bounds,
            show_all[0].bounds
        );
        assert!(
            ui.nodes()
                .iter()
                .any(|n| n.text() == Some("No matching items")),
            "{width}: empty search must show guidance even in single-pane layout"
        );

        // Clicking Clear search recovers back to Favorites.
        ui.execute(Command::Click(Target::new("button", "Clear search").nth(1)))
            .unwrap();
        assert!(ui.view().session.search.query.is_empty());
        assert_eq!(ui.view().visible().len(), 4);
    }

    // Show all items widens an empty filtered search back to All Items.
    let mut app = english_app();
    app.session.filter = "Favorites".into();
    app.session.search.query = "figma".into();
    let mut ui = Tester::new(app, 820, 640).unwrap();
    assert!(ui.view().visible().is_empty());
    click(&mut ui, "Show all items");
    assert_eq!(ui.view().session.filter, "All Items");
    assert_eq!(ui.view().visible().len(), 1);
    assert_eq!(ui.view().session.selected, "figma");
}

#[test]
fn clearing_an_empty_code_search_restores_card_actions() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "One-time Codes");
    ui.advance(std::time::Duration::from_millis(240)).unwrap();
    text(&mut ui, "Filter one-time codes", "no-such-code");
    assert!(
        ui.nodes()
            .iter()
            .any(|node| node.text() == Some("No matching codes"))
    );
    click(&mut ui, "Clear filter");
    assert!(ui.view().session.totp.query.is_empty());
    click(&mut ui, "Copy code for GitHub");
    assert_eq!(
        ui.view()
            .session
            .copied_feedback
            .as_ref()
            .map(|(key, _)| key.as_str()),
        Some("totp:github")
    );
    assert!(ui.view().router.show(plicowarden::model::Page::Totp));
}

#[test]
fn one_time_codes_page_lists_all_totp_items_filters_and_opens_item() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "One-time Codes");
    assert!(ui.view().router.show(plicowarden::model::Page::Totp));
    let has_text = |ui: &Tester<Warden>, expected: &str| {
        ui.nodes().iter().any(|node| node.text() == Some(expected))
    };
    assert!(has_text(&ui, "One-time Codes"));
    assert!(has_text(&ui, "GitHub"));
    assert!(has_text(&ui, "Amazon"));
    // Middle vault list animates out smoothly and unmounts after the transition settles.
    ui.advance(std::time::Duration::from_millis(240)).unwrap();
    assert!(
        !ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|n| n.label.as_deref() == Some("Select GitHub"))
    );

    // Every One-time Codes card has the same column width, including the last row.
    let snapshot = ui.snapshot();
    let exposed = snapshot.exposed_nodes();
    let open_x = |name: &str| {
        exposed
            .iter()
            .find(|n| n.label.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"))
            .bounds[2]
    };
    // Demo vault has 5 TOTP items (Airbnb, Amazon, Figma, GitHub, Linear).
    // At 1440px (3 columns), row 1 has Airbnb/Amazon/Figma and row 2 has GitHub/Linear.
    // The 1st column card on row 2 (GitHub) must align with the 1st column card on row 1 (Airbnb),
    // and the 2nd column card on row 2 (Linear) must align with the 2nd column card on row 1 (Amazon).
    assert!(
        (open_x("Open Airbnb") - open_x("Open GitHub")).abs() <= 1.5,
        "row 2 col 1 should match row 1 col 1 width"
    );
    assert!(
        (open_x("Open Amazon") - open_x("Open Linear")).abs() <= 1.5,
        "row 2 col 2 should match row 1 col 2 width"
    );

    // Filtering narrows the visible TOTP cards.
    text(&mut ui, "Filter one-time codes", "github");
    assert!(has_text(&ui, "GitHub"));
    assert!(!has_text(&ui, "Amazon"));

    // Clicking Open returns to the vault detail for that item.
    click(&mut ui, "Open GitHub");
    assert!(ui.view().router.show(plicowarden::model::Page::Vault));
    assert_eq!(ui.view().session.selected, "github");
}

#[test]
fn item_uuid_is_hidden_by_default_and_can_be_revealed_and_copied() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let has_text = |ui: &Tester<Warden>, expected: &str| {
        ui.nodes().iter().any(|node| node.text() == Some(expected))
    };
    assert!(!ui.view().session.show_item_id);
    assert!(!has_text(&ui, "github"));

    click(&mut ui, "Show item ID");
    assert!(ui.view().session.show_item_id);
    assert!(has_text(&ui, "github"));

    click(&mut ui, "Copy item ID");
    assert!(matches!(
        ui.view().commands.last(),
        Some(plicowarden::model::HostCommand::CopyError(value)) if value == "github"
    ));

    click(&mut ui, "Hide item ID");
    assert!(!ui.view().session.show_item_id);
    assert!(!has_text(&ui, "github"));
}

#[test]
fn custom_wgsl_shaders_compile_cleanly_across_screens_and_copy_feedback_triggers() {
    for screen in ["login", "vault", "card", "codes", "generator"] {
        let app = PreviewConfig {
            screen: screen.into(),
            ..Default::default()
        }
        .app();
        let ui = Tester::new(app, 1440, 1000).unwrap();
        let diagnostics = ui.shader_diagnostics().collect::<Vec<_>>();
        assert!(
            diagnostics.is_empty(),
            "screen `{screen}` produced shader diagnostics: {diagnostics:?}"
        );
    }

    // Clicking Copy on the Generator activates ephemeral check-mark feedback.
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Generator");
    click(&mut ui, "Copy generated password");
    assert!(
        ui.view()
            .session
            .copied_feedback
            .as_ref()
            .is_some_and(|(key, _)| key == "generator")
    );
}

#[test]
fn reversing_a_page_transition_keeps_both_panes_at_the_current_sample() {
    use std::time::Duration;

    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let placement = |ui: &Tester<Warden>, label| {
        ui.nodes()
            .into_iter()
            .find(|node| node.text() == Some(label))
            .map(|node| (node.id, node.rect))
    };
    let fading_layers = |ui: &Tester<Warden>| {
        ui.scene()
            .flattened()
            .commands
            .iter()
            .filter_map(|command| match command {
                plico_renderer::PaintCommand::PushLayer {
                    alpha,
                    clip: None,
                    filter: None,
                    ..
                } if (0. ..1.).contains(alpha) && *alpha > 0. => Some(*alpha),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let vault_at_rest = placement(&ui, "Username").unwrap();
    click(&mut ui, "Generator");
    ui.advance(Duration::from_millis(60)).unwrap();
    let vault_mid = placement(&ui, "Username").unwrap();
    let generator_mid = placement(&ui, "Generated password").unwrap();
    assert_eq!(vault_mid, vault_at_rest);
    let fading_before = fading_layers(&ui);
    assert!(fading_before.len() >= 2);

    click(&mut ui, "All Items");
    assert_eq!(placement(&ui, "Username"), Some(vault_mid));
    assert_eq!(placement(&ui, "Generated password"), Some(generator_mid));
    assert_eq!(fading_layers(&ui), fading_before);

    ui.advance(Duration::from_millis(220)).unwrap();
    assert_eq!(placement(&ui, "Username"), Some(vault_at_rest));
    assert!(placement(&ui, "Generated password").is_none());
}

#[test]
fn a_resize_skips_only_new_page_crossfades() {
    use std::time::Duration;

    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let has_text = |ui: &Tester<Warden>, label| {
        ui.nodes()
            .into_iter()
            .any(|node| node.text() == Some(label))
    };
    let vault_field = ui
        .nodes()
        .into_iter()
        .find(|node| node.text() == Some("Username"))
        .unwrap()
        .id;

    ui.update_view_at_size((1452, 1008), Warden::open_generator)
        .unwrap();
    assert!(has_text(&ui, "Generated password"));
    assert!(!ui.nodes().into_iter().any(|node| node.id == vault_field));

    click(&mut ui, "All Items");
    ui.advance(Duration::from_millis(60)).unwrap();
    assert!(has_text(&ui, "Username"));
    assert!(has_text(&ui, "Generated password"));

    ui.update_view_at_size((1464, 1016), |_| {}).unwrap();
    assert!(has_text(&ui, "Generated password"));
    ui.advance(Duration::from_millis(220)).unwrap();
    assert!(has_text(&ui, "Username"));
    assert!(!has_text(&ui, "Generated password"));
}

#[test]
fn page_switch_crossfades_without_blank_flash_and_sidebar_toggle_preserves_totp_grid() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let text_node = |ui: &Tester<Warden>, label: &str| {
        ui.nodes()
            .iter()
            .find(|node| node.text() == Some(label))
            .map(|node| (node.id, node.rect[0]))
    };
    let has_text = |ui: &Tester<Warden>, label| text_node(ui, label).is_some();
    let (vault_id, vault_x) = text_node(&ui, "Username").expect("vault detail is mounted");

    // Switch Vault -> One-time Codes: mid-transition retains both outgoing and incoming panes.
    click(&mut ui, "One-time Codes");
    ui.advance(std::time::Duration::from_millis(60)).unwrap();
    assert!(
        has_text(&ui, "One-time Codes"),
        "incoming page must be mounted mid-transition"
    );
    let (outgoing_id, outgoing_x) =
        text_node(&ui, "Username").expect("outgoing detail must remain mounted");
    assert_eq!(outgoing_id, vault_id, "outgoing detail was remounted");
    assert!(
        (outgoing_x - vault_x).abs() < 0.5,
        "closing list moved outgoing detail"
    );

    // After transition settles, outgoing pane and collapsed list unmount cleanly.
    ui.advance(std::time::Duration::from_millis(220)).unwrap();
    assert!(has_text(&ui, "One-time Codes"));
    assert!(!has_text(&ui, "Username"));

    // Switch One-time Codes -> Generator: cross-fade retains both without key collision.
    click(&mut ui, "Generator");
    ui.advance(std::time::Duration::from_millis(60)).unwrap();
    let incoming = text_node(&ui, "Generated password").expect("generator is mounted");
    assert!(has_text(&ui, "5 codes"));
    ui.advance(std::time::Duration::from_millis(220)).unwrap();
    assert_eq!(text_node(&ui, "Generated password"), Some(incoming));
    assert!(!has_text(&ui, "5 codes"));

    // Toggling the sidebar on One-time Codes animates smoothly without remount errors.
    click(&mut ui, "One-time Codes");
    ui.advance(std::time::Duration::from_millis(240)).unwrap();
    click(&mut ui, "Toggle sidebar");
    ui.advance(std::time::Duration::from_millis(60)).unwrap();
    assert!(has_text(&ui, "GitHub"));
    ui.advance(std::time::Duration::from_millis(220)).unwrap();
    assert!(has_text(&ui, "GitHub"));
}

#[test]
fn settings_appearance_zoom_controls_update_and_save_ui_scale() {
    let mut ui = Tester::new(english_app(), 1200, 820).unwrap();
    click(&mut ui, "Settings");
    click(&mut ui, "125%");
    assert!((ui.view().zoom.factor() - 1.25).abs() < 0.001);
    assert!((ui.view().appearance.ui_scale - 1.25).abs() < 0.001);
    click(&mut ui, "Zoom out");
    assert!((ui.view().zoom.factor() - 1.20).abs() < 0.001);
    click(&mut ui, "Zoom in");
    assert!((ui.view().zoom.factor() - 1.25).abs() < 0.001);
    click(&mut ui, "Save appearance");
    assert!(matches!(
        ui.view().commands.last(),
        Some(plicowarden::model::HostCommand::SaveAppearance(value))
            if (value.ui_scale - 1.25).abs() < 0.001
    ));
    click(&mut ui, "Reset appearance");
    assert!((ui.view().zoom.factor() - 1.0).abs() < 0.001);
    assert!((ui.view().appearance.ui_scale - 1.0).abs() < 0.001);
}

#[test]
fn settings_statistics_and_about_tabs_render_vault_metrics_and_metadata() {
    let mut ui = Tester::new(english_app(), 1200, 820).unwrap();
    let has_text = |ui: &Tester<Warden>, label: &str| {
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|node| node.label.as_deref() == Some(label))
    };
    click(&mut ui, "Settings");
    click(&mut ui, "Statistics");
    assert_eq!(ui.view().settings.tab, "stats");
    assert!(has_text(&ui, "Active items"));
    assert!(has_text(&ui, "Item breakdown"));
    assert!(has_text(&ui, "Security & organization"));
    assert!(has_text(&ui, "SSH signing history"));
    assert!(has_text(&ui, "Passkeys configured"));
    assert!(has_text(&ui, "12"));

    click(&mut ui, "About");
    assert_eq!(ui.view().settings.tab, "about");
    assert!(has_text(&ui, "Build & runtime"));
    assert!(has_text(&ui, "GPL-3.0-only"));
    assert!(has_text(&ui, "Plico (Apache-2.0)"));
    assert!(has_text(&ui, &format!("v{}", env!("CARGO_PKG_VERSION"))));
    click(&mut ui, "Copy repository URL");
    assert!(
        matches!(ui.view().commands.last(), Some(plicowarden::model::HostCommand::Account { request, .. }) if matches!(request.as_ref(), plicowarden_sdk::Request::CopyText(text) if text.as_str() == env!("CARGO_PKG_REPOSITORY")))
    );
}

#[test]
fn send_editor_routes_secrets_to_worker_and_discards_on_lock() {
    use plicowarden::model::{HostCommand, Page};
    use plicowarden_sdk::{
        Event, Reply, Request,
        service::sends::{Action, Outcome},
    };
    let mut app = english_app();
    app.session.authenticated = true;
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    click(&mut ui, "Send");
    ui.advance(std::time::Duration::from_millis(220)).unwrap();
    assert!(ui.view().router.show(Page::Send));
    ui.update_view(|app| {
        let ticket = app.pending.unwrap();
        app.commands.clear();
        app.apply(Event {
            ticket,
            result: Ok(Reply::Send(Outcome::List(Vec::new()))),
        });
    })
    .unwrap();
    click(&mut ui, "New text");
    text(&mut ui, "Send name", "Fixture");
    text(&mut ui, "Send text", "synthetic body");
    text(&mut ui, "Send password", "synthetic key");
    assert!(!ui.text_evidence().contains("synthetic key"));
    text(&mut ui, "Maximum views", "2");
    click(&mut ui, "Create Send");
    assert!(ui.view().commands.iter().any(|cmd|matches!(cmd,HostCommand::Account{request,..} if matches!(request.as_ref(),Request::Send(Action::Save(d,None)) if d.name=="Fixture" && *d.text=="synthetic body" && *d.password=="synthetic key" && d.limit==Some(2) && d.delete_hours==Some(168)))));
    ui.update_view(|app| app.lock()).unwrap();
    assert!(!ui.text_evidence().contains("synthetic body"));
    assert!(
        !ui.view()
            .commands
            .iter()
            .any(|cmd| matches!(cmd, HostCommand::Account { .. }))
    );
}

#[test]
fn send_page_keeps_outer_gutters_and_aligns_editor_actions() {
    for (width, height, sidebar, gutter) in [
        (820, 640, 0., 16.),
        (960, 720, 240., 16.),
        (1440, 1000, 280., 20.),
    ] {
        let app = PreviewConfig {
            screen: "send".into(),
            ..Default::default()
        }
        .app();
        let mut ui = Tester::new(app, width, height).unwrap();
        let bounds = |ui: &Tester<Warden>, label: &str| {
            ui.snapshot()
                .exposed_nodes()
                .into_iter()
                .find(|node| node.label.as_deref() == Some(label))
                .unwrap_or_else(|| panic!("missing {label} at {width}"))
                .bounds
        };
        let check = |actual: f32, expected: f32| {
            assert!(
                (actual - expected).abs() <= 1.,
                "{width}: {actual} expected {expected}"
            );
        };
        let left = sidebar + gutter;
        let right = width as f32 - gutter;
        check(bounds(&ui, "Search Sends")[0], left);
        check(bounds(&ui, "New file")[2], right);
        if sidebar == 0. {
            check(bounds(&ui, "Search Sends")[2], right);
        }
        click(&mut ui, "New text");
        let field = bounds(&ui, "Send name");
        check(field[0], left + 16.);
        check(field[2], right - 16.);
        check(bounds(&ui, "Create Send")[2], field[2]);
    }
}

#[test]
fn send_list_filters_and_requires_confirmation_before_deleting() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Event, Reply, Request, service::sends::Action};
    let app = PreviewConfig {
        screen: "send".into(),
        ..Default::default()
    }
    .app();
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    let id = serde_json::from_value::<plicowarden_sdk::service::sends::SendId>(serde_json::json!(
        "12345678-1234-4321-8234-012345678902"
    ))
    .unwrap();
    text(&mut ui, "Search Sends", "brief");
    let bounds = |ui: &Tester<Warden>, label: &str| {
        ui.snapshot()
            .exposed_nodes()
            .into_iter()
            .find(|n| n.label.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("missing {label}"))
            .bounds
    };
    let before = bounds(&ui, "Copy link");
    click(&mut ui, "Copy link");
    assert!(!ui.view().busy);
    assert!(ui.view().pending.is_none());
    assert_eq!(before, bounds(&ui, "Copy link"));
    click(&mut ui, "Copy link");
    let mut copies = ui.view().commands.iter().filter_map(|command| {
        let HostCommand::Account { ticket, request } = command else {
            return None;
        };
        matches!(request.as_ref(), Request::Send(Action::CopyLink(target)) if *target == id)
            .then_some(*ticket)
    });
    let ticket = copies.next().unwrap();
    assert_eq!(copies.next(), None);
    ui.update_view(|app| {
        app.commands.clear();
        app.apply(Event {
            ticket,
            result: Ok(Reply::Copied),
        });
    })
    .unwrap();
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    assert_eq!(before, bounds(&ui, "Copy link"));
    let close = bounds(&ui, "Close toast");
    assert!(
        close[0] > 1000. && close[1] > 800. && close[2] <= 1440. && close[3] <= 1000.,
        "{close:?}"
    );
    assert!(ui.view().notice.is_empty());
    ui.advance(std::time::Duration::from_secs(5)).unwrap();
    ui.advance(std::time::Duration::from_millis(400)).unwrap();
    assert!(!has_copy_toast(&ui));
    assert_eq!(before, bounds(&ui, "Copy link"));
    click(&mut ui, "Delete Send");
    assert!(ui.view().pending.is_none());
    click(&mut ui, "Cancel");
    click(&mut ui, "Delete Send");
    click(&mut ui, "Delete permanently");
    assert!(ui.view().commands.iter().any(|cmd|matches!(cmd,HostCommand::Account{request,..} if matches!(request.as_ref(),Request::Send(Action::Delete(target)) if *target==id))));
}

#[test]
fn send_copy_replays_motion_and_accepts_pointer_dismissal() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Event, Reply, Request, service::sends::Action};
    use std::time::Duration;
    let mut ui = Tester::new(
        PreviewConfig {
            screen: "send".into(),
            ..Default::default()
        }
        .app(),
        960,
        720,
    )
    .unwrap();
    let close = |ui: &Tester<Warden>| {
        ui.snapshot()
            .exposed_nodes()
            .into_iter()
            .find(|n| n.label.as_deref() == Some("Close toast"))
            .unwrap()
            .bounds
    };
    let pointer = |ui: &mut Tester<Warden>, label: &str| {
        ui.execute(Command::PointerClick(Target::new("button", label)))
            .unwrap()
    };
    for _ in 0..2 {
        pointer(&mut ui, "Copy link");
        ui.update_view(|app| {
            let ticket = app
                .commands
                .drain(..)
                .find_map(|cmd| match cmd {
                    HostCommand::Account { ticket, request }
                        if matches!(*request, Request::Send(Action::CopyLink(_))) =>
                    {
                        Some(ticket)
                    }
                    _ => None,
                })
                .unwrap();
            app.apply(Event {
                ticket,
                result: Ok(Reply::Copied),
            });
        })
        .unwrap();
        ui.advance(Duration::from_millis(50)).unwrap();
        let entering = close(&ui);
        ui.advance(Duration::from_millis(180)).unwrap();
        let settled = close(&ui);
        assert!(entering[1] > settled[1] + 4., "{entering:?} {settled:?}");
        assert_eq!(
            ui.snapshot()
                .exposed_nodes()
                .iter()
                .filter(|n| n.label.as_deref() == Some("Close toast"))
                .count(),
            1
        );
    }
    let settled = close(&ui);
    ui.execute(Command::PointerMove(plico_renderer::Point {
        x: f64::from(settled[0] + settled[2]) * 0.5,
        y: f64::from(settled[1] + settled[3]) * 0.5,
    }))
    .unwrap();
    ui.advance(Duration::from_secs(6)).unwrap();
    assert_eq!(settled, close(&ui));
    pointer(&mut ui, "Close toast");
    ui.advance(Duration::from_millis(50)).unwrap();
    assert!(close(&ui)[0] > settled[0]);
    ui.advance(Duration::from_millis(200)).unwrap();
    assert!(!has_copy_toast(&ui));
}

fn has_copy_toast(ui: &Tester<Warden>) -> bool {
    ui.snapshot()
        .exposed_nodes()
        .iter()
        .any(|n| n.label.as_deref() == Some("Close toast"))
}

#[test]
fn send_copy_does_not_consume_a_foreground_reply_or_survive_lock() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::{Event, Reply, Request, service::sends::Action};
    let app = PreviewConfig {
        screen: "send".into(),
        ..Default::default()
    }
    .app();
    let mut ui = Tester::new(app, 960, 720).unwrap();
    click(&mut ui, "Copy link");
    assert!(!has_copy_toast(&ui));
    let (ticket, id) = ui
        .view()
        .commands
        .iter()
        .find_map(|cmd| {
            let HostCommand::Account { ticket, request } = cmd else {
                return None;
            };
            match request.as_ref() {
                Request::Send(Action::CopyLink(id)) => Some((*ticket, *id)),
                _ => None,
            }
        })
        .unwrap();
    ui.update_view(|app| {
        app.request(Request::Send(Action::List));
        let foreground = app.pending.unwrap();
        app.apply(Event {
            ticket,
            result: Err("Clipboard unavailable".into()),
        });
        assert_eq!(app.pending, Some(foreground));
        assert!(app.busy);
        assert!(app.error.is_empty());
    })
    .unwrap();
    ui.advance(std::time::Duration::from_millis(250)).unwrap();
    assert!(has_copy_toast(&ui));
    ui.update_view(|app| {
        app.apply(Event {
            ticket: app.pending.unwrap(),
            result: Ok(Reply::Send(plicowarden_sdk::service::sends::Outcome::List(
                vec![],
            ))),
        });
        app.commands.clear();
        app.request(Request::Send(Action::CopyLink(id)));
    })
    .unwrap();
    let HostCommand::Account { ticket: late, .. } = ui.view().commands[0] else {
        panic!()
    };
    assert_ne!(late, ticket);
    ui.update_view(|app| app.lock()).unwrap();
    assert!(!has_copy_toast(&ui));
    ui.update_view(|app| {
        app.apply(Event {
            ticket: late,
            result: Ok(Reply::Copied),
        })
    })
    .unwrap();
    assert!(!has_copy_toast(&ui));
}

#[test]
fn health_findings_open_the_selected_login() {
    let mut ui = Tester::new(
        PreviewConfig {
            screen: "health".into(),
            ..Default::default()
        }
        .app(),
        1200,
        820,
    )
    .unwrap();
    click(&mut ui, "Weak passwords");
    click(&mut ui, "Review Notion");
    assert!(ui.view().router.show(plicowarden::model::Page::Vault));
    assert_eq!(ui.view().session.selected, "notion");
}

#[test]
fn appearance_overrides_the_system_and_can_disable_icons() {
    use plicowarden::appearance::ThemeMode;
    let mut ui = Tester::new(english_app(), 1200, 820).unwrap();
    click(&mut ui, "Settings");
    click(&mut ui, "Dark");
    assert!(ui.view().appearance.theme.is_dark(false));
    click(&mut ui, "Light");
    assert!(!ui.view().appearance.theme.is_dark(true));
    click(&mut ui, "System");
    assert_eq!(ui.view().appearance.theme, ThemeMode::System);
    ui.execute(Command::Click(Target::new("switch", "Show website icons")))
        .unwrap();
    assert!(!ui.view().appearance.site_icons);
}

#[test]
fn language_switch_preserves_filter_keys() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Settings");
    click(&mut ui, "简体中文");
    click(&mut ui, "关闭设置");
    click(&mut ui, "收藏夹");
    assert_eq!(ui.view().session.filter, "Favorites");
    click(&mut ui, "设置");
    click(&mut ui, "English");
    click(&mut ui, "Close settings");
    assert_eq!(ui.view().session.filter, "Favorites");
}

#[test]
fn breach_lookup_requires_explicit_confirmation() {
    let mut app = english_app();
    app.session.authenticated = true;
    app.session.selected = "github".into();
    let mut detail = cached_detail("github", "GitHub");
    detail.has_password = true;
    app.session.details = Some(detail);
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    let requested = |app: &Warden| {
        app.commands.iter().any(|command|matches!(command,plicowarden::model::HostCommand::Account { request,.. } if matches!(request.as_ref(),plicowarden_sdk::Request::CheckExposure(id) if id=="github")))
    };
    click(&mut ui, "Check for breaches");
    assert!(!requested(ui.view()));
    click(&mut ui, "Cancel");
    assert!(!requested(ui.view()));
    click(&mut ui, "Check for breaches");
    click(&mut ui, "Check online");
    assert!(requested(ui.view()));
}

#[test]
fn passport_number_copy_sends_only_an_item_and_field_reference() {
    let mut app = english_app();
    app.session.authenticated = true;
    app.session.selected = "github".into();
    app.session
        .items
        .iter_mut()
        .find(|item| item.id == "github")
        .unwrap()
        .kind = "passport".into();
    let mut detail = cached_detail("github", "Passport");
    detail.kind = "passport";
    detail.username = None;
    detail.editable = false;
    detail.record_fields = vec![plicowarden_sdk::service::RecordField {
        label: "Passport number",
        value: None,
    }];
    app.session.details = Some(detail);
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    click(&mut ui, "Copy Passport number");
    assert!(
        matches!(ui.view().commands.last(),Some(plicowarden::model::HostCommand::Account { request,.. }) if matches!(request.as_ref(),plicowarden_sdk::Request::CopyField{id,field} if id=="github" && field=="Passport number"))
    );
}

#[test]
fn browser_approval_requires_an_explicit_decision_and_lock_discards_it() {
    use plicowarden_sdk::{
        Event, Reply, Request,
        service::browser::{Approval, Browser, Decision},
    };
    let mut app = english_app();
    app.session.authenticated = true;
    app.request(Request::Browser(Some(Browser::Chrome)));
    app.apply(Event {
        ticket: app.pending.unwrap(),
        result: Ok(Reply::BrowserStatus(Some(Browser::Chrome))),
    });
    app.commands.clear();
    let id = "c8c8daa8-a0e9-4143-b463-666666666666".parse().unwrap();
    let prompt = |view: &mut Warden| {
        view.apply(Event {
            ticket: 0,
            result: Ok(Reply::BrowserApproval(Approval {
                id,
                browser: Browser::Chrome,
                server: "https://example.test".into(),
                unlock: true,
            })),
        })
    };
    prompt(&mut app);
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    assert!(ui.view().commands.is_empty());
    click(&mut ui, "Deny");
    assert!(
        matches!(ui.view().commands.last(),Some(plicowarden::model::HostCommand::Account{request,..}) if matches!(**request,Request::BrowserDecision(k,Decision::Deny) if k==id))
    );
    ui.update_view(prompt).unwrap();
    text(&mut ui, "Master password", "synthetic");
    click(&mut ui, "Approve once");
    assert!(
        matches!(ui.view().commands.last(),Some(plicowarden::model::HostCommand::Account{request,..}) if matches!(&**request,Request::BrowserDecision(k,Decision::Password(p)) if *k==id && **p=="synthetic"))
    );
    ui.update_view(|app| {
        app.lock();
        prompt(app);
    })
    .unwrap();
    assert!(!ui.view().session.authenticated);
    assert!(
        !ui.view()
            .commands
            .iter()
            .any(|c| matches!(c, plicowarden::model::HostCommand::Account { .. }))
    );
}

#[test]
fn sidebar_selection_survives_focus_changes_while_list_ink_tracks_focus() {
    use plico_tree::{TreeView, prelude::Color};

    let mut ui = Tester::new(english_app(), 1200, 800).unwrap();
    let title_color = |ui: &Tester<Warden>, label: &str, font_size: f32| {
        ui.nodes()
            .iter()
            .find_map(|node| {
                let text = node.text_style()?;
                if text.content != label || text.font_size != font_size {
                    return None;
                }
                assert_eq!(text.font_family_name(), None, "inherit the system UI font");
                Some(text.color)
            })
            .unwrap()
    };
    let all_items = |ui: &Tester<Warden>| {
        let snapshot = ui.snapshot();
        let row = snapshot
            .nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("All Items"))
            .unwrap();
        assert_eq!(row.states.selected, Some(true));
        let style = ui
            .nodes()
            .into_iter()
            .find_map(|node| {
                let button = node
                    .widget
                    .as_any()
                    .downcast_ref::<plico_tree::widgets::ButtonWidget>()?;
                (button.label == "All Items").then_some(button.style)
            })
            .unwrap();
        let ink = title_color(ui, "All Items", 15.);
        assert_eq!(ink, Color::Foreground);
        for color in [
            style.background,
            style.hover_background,
            style.pressed_background,
        ] {
            assert!(ui.view().theme().contrast_ratio(ink, color.unwrap()) >= 4.5);
        }
        (style.background, static_icons(ui, row.bounds)[0].1)
    };
    let initial = all_items(&ui);
    for (focus, list) in [
        ("All Items", false),
        ("Select GitHub", true),
        ("Reverse sort", false),
    ] {
        ui.execute(Command::Focus(Target::new("button", focus)))
            .unwrap();
        ui.advance(std::time::Duration::from_millis(300)).unwrap();
        let ink = if list {
            Color::OnAccent
        } else {
            Color::Foreground
        };
        assert_eq!(all_items(&ui), initial, "{focus}");
        assert_eq!(title_color(&ui, "GitHub", 15.), ink, "{focus}");
        assert_eq!(ui.view().session.selected, "github");
    }
}

#[test]
fn sidebar_hover_preserves_icon_colors_and_only_keyboard_focus_draws_a_ring() {
    use peniko::kurbo::Shape;
    use plico_renderer::{PaintCommand, Point};
    use plico_tree::TreeView;
    use std::time::Duration;

    let mut ui = Tester::new(
        PreviewConfig {
            screen: "dark".into(),
            ..Default::default()
        }
        .app(),
        1200,
        800,
    )
    .unwrap();
    let snapshot = ui.snapshot();
    let row = snapshot
        .nodes
        .iter()
        .find(|n| n.label.as_deref() == Some("Favorites"))
        .unwrap();
    let focus = plico_tree::style::resolve_color(&ui.view().theme(), plico::Color::Focus);
    let ring = |ui: &Tester<Warden>| {
        ui.scene().flattened().commands.iter().any(|command| {
            let PaintCommand::Stroke {
                transform,
                shape,
                brush: peniko::Brush::Solid(color),
                ..
            } = command
            else {
                return false;
            };
            *color == focus
                && row
                    .rect()
                    .contains_rect(transform.transform_rect_bbox(shape.bounding_box()))
        })
    };
    let artwork = |ui: &Tester<Warden>| static_icons(ui, row.bounds)[0].1;
    let resting = artwork(&ui);
    ui.execute(Command::PointerMove(Point::center_of(row.bounds)))
        .unwrap();
    let highlighted = artwork(&ui);
    assert_eq!(highlighted, resting, "hover preserves the icon artwork");
    ui.advance(Duration::from_millis(120)).unwrap();
    assert_eq!(
        artwork(&ui),
        highlighted,
        "hover should not animate the artwork"
    );
    ui.execute(Command::PointerLeave).unwrap();
    ui.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(artwork(&ui), resting);

    let item = Target::new("button", "Favorites");
    ui.execute(Command::Focus(item.clone())).unwrap();
    ui.advance(Duration::from_millis(300)).unwrap();
    assert!(ring(&ui));
    assert_eq!(ui.view().session.filter, "All Items");
    ui.execute(Command::PointerClick(item)).unwrap();
    ui.advance(Duration::from_millis(300)).unwrap();
    assert!(!ring(&ui));
    assert_eq!(ui.view().session.filter, "Favorites");
}

#[test]
fn name_headings_follow_sort_and_search_without_repeating_each_initial() {
    let mut app = english_app();
    let names = ["!note", "1mail", "2bank", "alpha", "Apple", "中文"];
    app.session.items.truncate(names.len());
    for (item, name) in app.session.items.iter_mut().zip(names) {
        item.name = name.into();
    }
    app.session.selected = app.session.items[0].id.clone();
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    let headings = |ui: &Tester<Warden>| {
        ui.nodes()
            .iter()
            .filter_map(|node| {
                let style = node.text_style()?;
                let label = node.text()?;
                (style.font_size == 12.
                    && style.weight == 600
                    && matches!(label, "#" | "1" | "2" | "A" | "中"))
                .then(|| label.to_owned())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(headings(&ui), ["#", "1", "2", "A", "中"]);
    click(&mut ui, "Reverse sort");
    assert_eq!(headings(&ui), ["中", "A", "2", "1", "#"]);
    click(&mut ui, "Sort by type");
    assert!(headings(&ui).is_empty());
    click(&mut ui, "Sort by name");
    ui.update_view(|app| app.session.search.query = "alpha".into())
        .unwrap();
    assert_eq!(headings(&ui), ["A"]);
}

#[test]
fn hidden_custom_field_is_requested_on_demand_and_not_cached() {
    use plicowarden_sdk::{Event, Reply, Request, service::DetailField};
    let mut app = english_app();
    app.session.authenticated = true;
    app.session.selected = "github".into();
    let mut detail = cached_detail("github", "GitHub");
    for hidden in [false, true] {
        detail.fields.push(DetailField {
            name: Some("Synthetic field".into()),
            value: None,
            hidden,
            boolean: false,
        });
    }
    app.session.details = Some(detail);
    let mut ui = Tester::new(app, 1440, 1200).unwrap();
    for action in ["hide", "select", "lock"] {
        click(&mut ui, "Show field value");
        assert!(
            matches!(ui.view().commands.last(),Some(plicowarden::model::HostCommand::Account { request,.. }) if matches!(request.as_ref(),Request::RevealCustomField{id,index:1} if id=="github"))
        );
        ui.update_view(|app| {
            app.apply(Event {
                ticket: app.pending.unwrap(),
                result: Ok(Reply::CustomFieldRevealed {
                    id: "github".into(),
                    index: 1,
                    value: zeroize::Zeroizing::new("synthetic token".into()),
                }),
            })
        })
        .unwrap();
        assert!(
            ui.view().session.details.as_ref().unwrap().fields[1]
                .value
                .is_none()
        );
        assert!(ui.text_evidence().contains("synthetic token"));
        match action {
            "hide" => click(&mut ui, "Hide field value"),
            "select" => ui
                .update_view(|app| {
                    app.select("linear");
                    app.select("github");
                })
                .unwrap(),
            _ => ui.update_view(|app| app.lock()).unwrap(),
        }
        assert!(!ui.text_evidence().contains("synthetic token"));
    }
}

#[test]
fn hidden_custom_field_editor_toggles_without_changing_value() {
    let mut app = english_app();
    app.session.authenticated = true;
    let mut editor = plicowarden::model::Editor::new();
    editor.custom.push(plicowarden_sdk::FieldView {
        name: Some("API token".into()),
        value: Some("synthetic-token".into()),
        r#type: plicowarden_sdk::FieldType::Hidden,
        linked_id: None,
    });
    editor.custom_keys.push(1);
    editor.next_custom_key = 2;
    app.session.editor = Some(editor);
    let mut ui = Tester::new(app, 1800, 1600).unwrap();
    click(&mut ui, "Show field value");
    click(&mut ui, "Hide field value");
    assert_eq!(
        ui.view().session.editor.as_ref().unwrap().custom[0]
            .value
            .as_deref(),
        Some("synthetic-token")
    );
}

#[test]
fn account_tools_follow_search_and_item_status_icons_keep_their_columns() {
    let ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let snapshot = ui.snapshot();
    let bounds = |label: &str| {
        snapshot
            .exposed_nodes()
            .into_iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap()
            .bounds
    };
    assert!(bounds("Search or run a command")[2] < bounds("Connect account")[0]);
    assert!(bounds("Connect account")[2] < bounds("Settings")[0]);

    let icons = |label| {
        let [_, top, right, bottom] = bounds(label);
        let mut positions = static_icons(&ui, [right - 80., top, right, bottom])
            .into_iter()
            .map(|(rect, _)| rect[0])
            .collect::<Vec<_>>();
        positions.sort_by(f32::total_cmp);
        positions
    };
    let all = icons("Select GitHub");
    assert_eq!(all.len(), 3);
    assert_eq!(icons("Select Airbnb"), all[..2]);
    assert_eq!(icons("Select Figma"), all[1..2]);
}

#[test]
fn quick_copy_controls_stay_inside_the_full_selection_and_take_clicks() {
    let mut app = english_app();
    app.session.authenticated = true;
    app.session.selected = "linear".into();
    app.session
        .detail_cache
        .insert("github".into(), cached_detail("github", "GitHub"));
    let mut ui = Tester::new(app, 1440, 1000).unwrap();
    let bounds = |ui: &Tester<Warden>, label: &str| {
        ui.snapshot()
            .exposed_nodes()
            .into_iter()
            .find(|n| n.label.as_deref() == Some(label))
            .unwrap()
            .bounds
    };
    let before = bounds(&ui, "Select GitHub");
    click(&mut ui, "Select GitHub");
    let after = bounds(&ui, "Select GitHub");
    assert_eq!(after, before);
    for field in ["username", "password", "verification code"] {
        let rect = bounds(&ui, &format!("Copy selected {field}"));
        assert!(rect[0] >= after[0] && rect[2] <= after[2]);
        assert!(rect[1] >= after[1] && rect[3] <= after[3]);
    }
    click(&mut ui, "Copy selected password");
    assert!(matches!(ui.view().commands.last(),
        Some(plicowarden::model::HostCommand::Account { request, .. })
            if matches!(request.as_ref(), plicowarden_sdk::Request::CopyField { id, field }
                if id == "github" && field == "password")));
}

#[test]
fn settings_keeps_vault_toolbar_and_content_in_place() {
    for (width, bulk) in [(820, false), (1224, false), (1224, true)] {
        let mut app = english_app();
        app.session.authenticated = true;
        app.session.bulk.mode = bulk;
        app.custom_titlebar = true;
        let mut ui = Tester::new(app, width, 850).unwrap();
        let snapshot = ui.snapshot();
        let targets = [
            "Settings",
            "New item",
            "Sync",
            "Lock vault",
            "Select GitHub",
        ]
        .map(|label| {
            let id = snapshot
                .exposed_nodes()
                .into_iter()
                .find(|node| node.label.as_deref() == Some(label))
                .unwrap_or_else(|| panic!("missing {label} at {width}"))
                .id;
            let rect = ui
                .nodes()
                .into_iter()
                .find(|n| n.id.raw() == id)
                .unwrap()
                .rect;
            (label, id, rect)
        });
        for action in ["Settings", "Close settings"] {
            click(&mut ui, action);
            assert_eq!(ui.view().settings.open, action == "Settings");
            let nodes = ui.nodes();
            for (label, id, rect) in targets {
                let mounted = nodes.iter().find(|node| node.id.raw() == id);
                assert_eq!(
                    mounted.map(|n| n.rect),
                    Some(rect),
                    "{label} moved at {width}, bulk={bulk}, action={action}"
                );
            }
        }
    }
}

#[test]
fn settings_blocks_pointer_clicks_on_vault_tools() {
    use plico_renderer::{Point, UiEvent};

    for label in ["Sync", "Lock vault"] {
        let mut app = english_app();
        app.session.authenticated = true;
        app.custom_titlebar = true;
        let mut ui = Tester::new(app, 1224, 850).unwrap();
        let bounds = ui
            .snapshot()
            .exposed_nodes()
            .into_iter()
            .find(|n| n.label.as_deref() == Some(label))
            .unwrap()
            .bounds;
        click(&mut ui, "Settings");
        assert!(ui.view().settings.open);
        for event in UiEvent::click(Point::center_of(bounds)) {
            ui.dispatch_event(event).unwrap();
        }
        assert!(ui.view().session.authenticated);
        assert!(!ui.view().session.sync_progress_open);
        assert!(ui.view().commands.is_empty(), "{label} received a click");
    }
}

#[test]
fn website_and_revealed_history_stack_values_clear_of_copy_buttons() {
    for width in [960, 1440] {
        let mut app = english_app();
        app.session.authenticated = true;
        let mut detail = cached_detail("github", "GitHub");
        let url = format!("https://example.invalid/{}", "path".repeat(50));
        let password = "synthetic".repeat(20);
        detail.uris = vec!["https://example.invalid".into(), url.clone()];
        for value in [&password, "second"] {
            detail
                .password_history
                .push(plicowarden_sdk::service::PasswordHistoryEntry {
                    last_used_at: 1,
                    password: None,
                });
            app.session
                .revealed
                .history
                .entries
                .push((1, zeroize::Zeroizing::new(value.to_owned())));
        }
        app.session.details = Some(detail);
        app.session.revealed.history.visible = true;
        let ui = Tester::new(app, width, 1100).unwrap();
        let nodes = ui.nodes();
        let rect = |prefix: &str, index| {
            nodes
                .iter()
                .filter(|n| n.text().is_some_and(|s| s.starts_with(prefix)))
                .nth(index)
                .unwrap_or_else(|| panic!("missing {prefix}"))
                .rect
        };
        for (label, index, value, copy) in [
            ("Website", 1, url.as_str(), "Copy website"),
            (
                "Previous password 1",
                0,
                password.as_str(),
                "Copy previous password",
            ),
        ] {
            let title = rect(label, index);
            let body = rect(value, 0);
            let button = ui
                .snapshot()
                .exposed_nodes()
                .into_iter()
                .filter(|n| {
                    n.role == plico_renderer::SemanticRole::Button
                        && n.label.as_deref() == Some(copy)
                })
                .nth(index)
                .unwrap()
                .bounds;
            assert!(title[3] + 3. <= body[1], "{label}: {title:?} {body:?}");
            assert!(body[2] <= button[0], "{label}: {body:?} {button:?}");
        }
        let secret = rect(&password, 0);
        assert!(secret[3] - secret[1] > 24.);
        assert!(secret[3] < rect("Previous password 2", 0)[1]);
    }
}

#[test]
fn settings_keep_native_rows_separate() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Settings");
    let bounds = |ui: &Tester<Warden>, label: &str| {
        ui.nodes()
            .into_iter()
            .find(|node| node.text() == Some(label))
            .unwrap_or_else(|| panic!("missing text {label}"))
            .rect
    };
    if cfg!(target_os = "linux") {
        let label = bounds(&ui, "Use custom title bar");
        let switch = ui
            .snapshot()
            .exposed_nodes()
            .iter()
            .find(|node| node.label.as_deref() == Some("Use custom title bar"))
            .unwrap()
            .bounds;
        let hint = bounds(
            &ui,
            "Replace the desktop's native frame with Plicowarden's compact header. The window updates immediately; save to keep it.",
        );
        assert!(switch[1] <= label[1] && hint[3] <= switch[3]);
        assert!(label[3] <= hint[1], "{label:?} {hint:?}");
    }
    click(&mut ui, "Account");
    let mut bottom = 0.;
    for label in [
        "Connection",
        "Server",
        "Region",
        "Last sync",
        "Change the server from the lock screen.",
        "Session",
    ] {
        let rect = bounds(&ui, label);
        assert!(
            rect[1] >= bottom,
            "{label} starts at {} before previous row ends at {bottom}",
            rect[1]
        );
        bottom = rect[3];
    }
}

#[test]
fn appearance_switch_keyboard_and_persistent_actions() {
    for (w, h) in [(768, 504), (1440, 1000)] {
        let mut ui = Tester::new(english_app(), w, h).unwrap();
        click(&mut ui, "Settings");
        let snapshot = ui.snapshot();
        let save = snapshot
            .exposed_nodes()
            .iter()
            .find(|node| node.label.as_deref() == Some("Save appearance"))
            .unwrap()
            .bounds;
        assert!(
            save[1] > 0. && save[3] <= h as f32 && save[3] - save[1] >= 30.,
            "{save:?}"
        );
        ui.execute(Command::Focus(Target::new("switch", "Show website icons")))
            .unwrap();
        let initial = ui.view().appearance.site_icons;
        for (key, expected) in [("Space", !initial), ("Enter", initial)] {
            ui.execute(Command::Key { key: key.into() }).unwrap();
            assert_eq!(ui.view().appearance.site_icons, expected, "{key}");
        }
    }
}

#[test]
fn theme_previews_keep_their_bounds_when_selection_moves() {
    for (w, h) in [(768, 504), (1440, 1000)] {
        let mut ui = Tester::new(english_app(), w, h).unwrap();
        click(&mut ui, "Settings");
        let bounds = |ui: &Tester<Warden>| {
            let snapshot = ui.snapshot();
            ["System", "Light", "Dark"].map(|name| {
                snapshot
                    .exposed_nodes()
                    .iter()
                    .find(|node| {
                        node.role == plico_renderer::SemanticRole::Button
                            && node.label.as_deref() == Some(name)
                    })
                    .unwrap()
                    .bounds
            })
        };
        let original = bounds(&ui);
        for pair in original.windows(2) {
            assert!(pair[0][2] < pair[1][0]);
            assert_eq!(pair[0][1], pair[1][1]);
            assert_eq!(pair[0][3], pair[1][3]);
        }
        for name in ["Light", "Dark", "System"] {
            click(&mut ui, name);
            assert_eq!(bounds(&ui), original, "{name}");
        }
    }
}

#[test]
fn vault_panes_align_below_toolbar_and_keep_footer_clear() {
    use plico_tree::widgets::ShaderWidget;
    for (width, height, nav, list) in [
        (1440, 1000, 280., 360.),
        (1200, 800, 264., 336.),
        (1000, 720, 240., 280.),
    ] {
        for custom_titlebar in [true, false] {
            let app = PreviewConfig {
                screen: "vault".into(),
                custom_titlebar,
                ..Default::default()
            }
            .app();
            let ui = Tester::new(app, width, height).unwrap();
            let nodes = ui.nodes();
            let rail = nodes
                .iter()
                .find(|n| {
                    n.widget.as_any().is::<ShaderWidget>() && n.rect[0] == 0. && n.rect[2] == nav
                })
                .expect("vault sidebar wash")
                .rect;
            let detail = nodes
                .iter()
                .find(|n| n.scroll().is_some() && n.rect[0] == nav + list)
                .expect("detail viewport")
                .rect;
            assert!(detail[1] >= 44.);
            assert_eq!(rail, [0., detail[1], nav, height as f32]);
            assert!(
                nodes
                    .iter()
                    .any(|n| n.rect == [nav, detail[1], nav + list, height as f32]),
                "list viewport"
            );
            let snapshot = ui.snapshot();
            let lock = snapshot
                .nodes
                .iter()
                .find(|n| n.label.as_deref() == Some("Lock vault"))
                .unwrap();
            assert!(detail[3] <= lock.bounds[1] && lock.bounds[3] <= height as f32);
            let password = nodes
                .iter()
                .find(|n| n.text() == Some("Password"))
                .unwrap()
                .rect;
            let code = nodes
                .iter()
                .find(|n| n.text() == Some("One-time code"))
                .unwrap()
                .rect;
            if width >= 1200 {
                assert!(code[0] > password[2] && (code[1] - password[1]).abs() <= 10.);
            } else {
                assert!(code[1] > password[3] && code[0] == password[0]);
            }
        }
    }
}

#[test]
fn sidebar_toggles_preserve_selection_and_other_sections() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    let exposed = |ui: &Tester<Warden>, label: &str| {
        ui.snapshot()
            .exposed_nodes()
            .iter()
            .any(|n| n.label.as_deref() == Some(label))
    };
    let snapshot = ui.snapshot();
    let top = |label: &str| {
        snapshot
            .nodes
            .iter()
            .find(|node| {
                node.label.as_deref() == Some(label)
                    && node.role == plico_renderer::SemanticRole::Button
            })
            .unwrap()
            .bounds[1]
    };
    assert!(top("Switch account") > top("Utilities"));
    assert!(top("One-time Codes") < top("Categories"));
    assert!(top("Categories") < top("Logins"));
    assert!(top("Folders") < top("Utilities"));
    click(&mut ui, "Select Linear");
    for (group, row, other) in [
        ("Categories", "Logins", "All Items"),
        ("Utilities", "Generator", "All Items"),
    ] {
        for _ in 0..2 {
            click(&mut ui, group);
            assert!(!exposed(&ui, row));
            assert!(exposed(&ui, other));
            click(&mut ui, group);
            assert!(exposed(&ui, row));
            assert_eq!(ui.view().session.selected, "linear");
        }
    }
}

#[test]
fn account_picker_forgets_only_the_confirmed_server() {
    use plicowarden::model::HostCommand;
    use plicowarden_sdk::Request;
    let app = PreviewConfig {
        screen: "accounts".into(),
        ..Default::default()
    }
    .app();
    let second = app.saved_accounts[1].id.clone();
    let mut ui = Tester::new(app, 390, 480).unwrap();
    let forget = "Forget account same@example.invalid on https://two.example.invalid";
    let requested = |app: &Warden| {
        app.commands.iter().any(|command| {
            matches!(command, HostCommand::Account {request, ..}
            if matches!(request.as_ref(), Request::ForgetAccount(id) if id == &second))
        })
    };
    click(&mut ui, forget);
    assert!(ui.text_evidence().contains("Forget this account?"));
    assert!(ui.text_evidence().contains("https://two.example.invalid"));
    assert!(!requested(ui.view()));
    click(&mut ui, "Cancel");
    assert!(!requested(ui.view()));
    click(&mut ui, forget);
    click(&mut ui, "Forget");
    assert!(requested(ui.view()));
    assert!(!ui.view().accounts_modal_open);
}

#[test]
fn account_picker_many_accounts_keep_add_action_visible() {
    let mut app = PreviewConfig {
        screen: "accounts".into(),
        ..Default::default()
    }
    .app();
    for index in 0..10 {
        let mut account = app.saved_accounts[0].clone();
        account.id = format!("sample-{index}");
        account.config.email = format!("long-account-name-{index}@example.invalid");
        app.saved_accounts.push(account);
    }
    let mut ui = Tester::new(app, 390, 420).unwrap();
    assert!(
        ui.nodes()
            .iter()
            .any(|n| n.scroll().is_some_and(|s| s.max_scroll() > 400.)
                && n.rect[1] > 90.
                && n.rect[3] < 380.)
    );
    click(&mut ui, "Add account");
    assert!(ui.view().login.adding_account);
    assert!(!ui.view().accounts_modal_open);
}

#[test]
fn palette_keeps_the_autofocus_ring_inside_the_modal_scrollport() {
    for (width, height) in [(600, 500), (1440, 1000)] {
        let mut app = english_app();
        app.session.palette.modal_open = true;
        let ui = Tester::new(app, width, height).unwrap();
        let snapshot = ui.snapshot();
        let nodes = snapshot.exposed_nodes();
        let [left, top, right, bottom] = nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Search vault or commands"))
            .unwrap()
            .bounds;
        let dialog = nodes
            .iter()
            .find(|n| n.role == plico_renderer::SemanticRole::Dialog)
            .unwrap()
            .bounds;
        let clip = ui
            .nodes()
            .into_iter()
            .find(|n| {
                let [x0, y0, x1, y1] = n.rect;
                n.scroll().is_some()
                    && x0 >= dialog[0]
                    && x1 <= dialog[2]
                    && y0 <= top
                    && y1 >= bottom
                    && x0 <= left
                    && x1 >= right
            })
            .expect("modal body")
            .rect;
        assert!(
            clip[0] <= left - 2.
                && clip[1] <= top - 2.
                && clip[2] >= right + 2.
                && clip[3] >= bottom + 2.,
            "{clip:?}"
        );
    }
}

#[test]
fn palette_keyboard_crosses_into_items_and_resets_on_search() {
    let mut app = english_app();
    app.session.palette.modal_open = true;
    let mut ui = Tester::new(app, 600, 500).unwrap();
    for _ in 0..12 {
        ui.execute(Command::Key {
            key: "ArrowDown".into(),
        })
        .unwrap();
    }
    assert_eq!(ui.view().session.palette.index, 12);
    let snapshot = ui.snapshot();
    let label = format!(
        "Open {}",
        ui.view()
            .session
            .items
            .iter()
            .find(|item| !item.deleted && !item.archived)
            .unwrap()
            .name
    );
    let item = snapshot
        .exposed_nodes()
        .iter()
        .find(|node| node.label.as_deref() == Some(&label))
        .copied()
        .unwrap();
    assert!(
        item.bounds[1] > 0. && item.bounds[3] < 500.,
        "{:?}",
        item.bounds
    );
    ui.execute(Command::Text {
        text: "github".into(),
    })
    .unwrap();
    assert_eq!(ui.view().session.palette.index, 0);
    ui.execute(Command::Key {
        key: "Enter".into(),
    })
    .unwrap();
    assert_eq!(ui.view().session.selected, "github");
    assert!(!ui.view().session.palette.modal_open);
}

#[test]
fn generator_keeps_native_fields_and_mode_specific_options() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Generator");
    let toggle = |ui: &mut Tester<Warden>, label: &str| {
        ui.execute(Command::Click(Target::new("checkbox", label)))
            .unwrap();
    };
    let initial = ui.view().generator.options.numbers;
    toggle(&mut ui, "Numbers");
    assert_ne!(ui.view().generator.options.numbers, initial);
    toggle(&mut ui, "Numbers");
    toggle(&mut ui, "Use website password rules");
    assert!(ui.view().generator.options.use_rules);
    text(&mut ui, "Password rules", "minlength: 16;");
    assert_eq!(ui.view().generator.options.rules, "minlength: 16;");
    toggle(&mut ui, "Use website password rules");
    click(&mut ui, "Passphrase");
    toggle(&mut ui, "Capitalize words");
    assert!(ui.view().generator.options.capitalize);
    click(&mut ui, "Username");
    assert!(!ui.view().generator.options.username_capitalize);
    toggle(&mut ui, "Capitalize words");
    assert!(ui.view().generator.options.username_capitalize);
    assert!(ui.view().generator.options.capitalize);
}

#[test]
fn settings_and_palette_zoom_only_when_motion_is_enabled() {
    use plico_renderer::PaintCommand;
    use plico_tree::TreeTester;
    use std::time::Duration;

    for reduced in [false, true] {
        let mut ui = TreeTester::new(english_app());
        ui.resize(1200, 840);
        ui.set_reduced_motion(reduced);
        let zoomed = |ui: &TreeTester<Warden>| {
            ui.scene.flattened().commands.iter().any(|command| {
                matches!(command, PaintCommand::Fill { shape, transform, .. }
                    if shape.continuous_geometry().is_some_and(|g| g.rect.width() > 300.)
                        && (0.95..1.).contains(&transform.as_coeffs()[0]))
            })
        };
        for (trigger, child) in [
            ("Settings", "Close settings"),
            ("Search or run a command", "Search vault or commands"),
        ] {
            ui.click_button(trigger);
            ui.advance(Duration::from_millis(35));
            assert!(ui.find(child).is_some(), "{trigger}");
            assert_eq!(zoomed(&ui), !reduced, "entering {trigger}");
            ui.advance(Duration::from_millis(150));
            assert!(!zoomed(&ui));
            ui.press_key("Escape");
            ui.advance(Duration::from_millis(35));
            assert_eq!(zoomed(&ui), !reduced, "exiting {trigger}");
            ui.advance(Duration::from_millis(150));
            assert!(ui.find(child).is_none(), "{trigger}");
            assert!(!zoomed(&ui));
        }
    }
}

#[test]
fn username_plus_alias_uses_the_entered_tag() {
    let mut ui = Tester::new(english_app(), 1440, 1000).unwrap();
    click(&mut ui, "Generator");
    click(&mut ui, "Username");
    click(&mut ui, "Plus address");
    text(&mut ui, "Email address", "me@example.org");
    text(&mut ui, "Alias tag", "git");
    click(&mut ui, "Generate username");
    assert_eq!(
        ui.view().session.generator.generated.as_str(),
        "me+git@example.org"
    );
    click(&mut ui, "Forwarded");
    assert!(ui.view().session.generator.generated.is_empty());
    assert!(!ui.view().busy);
}
