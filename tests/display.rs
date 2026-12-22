use plico_desktop::ZoomSource;
use plico_renderer::{
    FrameSource, Modifiers, Point, PointerButton, PointerPhase, TextContext, UiEvent,
};
use plico_tree::TreeSource as Source;
use plicowarden::{Warden, appearance::Appearance, display};

fn source(factor: f64) -> ZoomSource {
    let app = Warden::default();
    app.zoom.set(factor);
    let zoom = app.zoom.clone();
    let mut source = ZoomSource::with_controller(Box::new(Source::new(app)), zoom);
    source.set_semantics_enabled(true);
    source
}
fn bounds(source: &ZoomSource, label: &str) -> [f32; 4] {
    let snapshot = source.semantic_snapshot().unwrap();
    snapshot
        .nodes
        .iter()
        .find(|n| n.label.as_deref() == Some(label))
        .unwrap_or_else(|| {
            panic!(
                "missing semantic node {label:?}; available labels: {:?}",
                snapshot
                    .nodes
                    .iter()
                    .filter_map(|node| node.label.as_deref())
                    .collect::<Vec<_>>()
            )
        })
        .bounds
}
fn click(source: &mut ZoomSource, text: &mut TextContext, label: &str) {
    let b = bounds(source, label);
    for event in UiEvent::click(Point::center_of(b)) {
        source.prepare_for_event(text).unwrap();
        source.handle_event(event);
    }
    source.prepare_layout(text, 1224, 850).unwrap();
}

#[test]
fn compact_controls_keep_logical_size_and_hit_targets_at_retina_density() {
    let mut baseline = source(1.);
    let mut text = TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    baseline
        .render_frame(&mut scene, &mut text, (1224, 850), 1.)
        .unwrap();
    let full = bounds(&baseline, "Select GitHub");
    let mut previous = None;
    for backing_scale in [1., 2.] {
        let mut compact = source(0.85);
        let mut text = TextContext::new();
        compact
            .render_frame(&mut scene, &mut text, (1224, 850), backing_scale)
            .unwrap();
        let row = bounds(&compact, "Select GitHub");
        assert!(((row[3] - row[1]) / (full[3] - full[1]) - 0.85).abs() < 0.02);
        if let Some(previous) = previous {
            assert_eq!(row, previous);
        }
        previous = Some(row);
        click(&mut compact, &mut text, "Search all vaults");
        compact.handle_event(UiEvent::TextInput("github".into()));
        compact.prepare_layout(&mut text, 1224, 850).unwrap();
        let tree = compact.semantic_snapshot().unwrap();
        assert!(
            tree.nodes
                .iter()
                .any(|n| n.label.as_deref() == Some("Select GitHub"))
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|n| n.label.as_deref() == Some("Select Linear"))
        );
        click(&mut compact, &mut text, "Settings");
        assert!(
            compact
                .semantic_snapshot()
                .unwrap()
                .nodes
                .iter()
                .any(|n| n.label.as_deref() == Some("Close settings"))
        );
    }
}

#[test]
fn platform_defaults_and_legacy_preferences_choose_independent_ui_scale() {
    assert_eq!(Appearance::default().ui_scale, 1.);
    assert_eq!(Warden::default().zoom.factor(), 1.);
    assert_eq!(
        display::window_options(true).decorations,
        cfg!(target_os = "macos")
    );
    assert_eq!(
        display::window_options(true).titlebar_overlay,
        cfg!(target_os = "macos")
    );
    assert!(display::window_options(false).decorations);
    assert_eq!(
        display::window_options(true).linux_csd,
        cfg!(target_os = "linux")
    );
    assert_eq!(
        display::window_options(false).linux_csd,
        cfg!(target_os = "linux")
    );
    assert_eq!(display::window_options(true).corner_radius, 8);
    assert_eq!(display::window_options(false).corner_radius, 8);
    assert!(display::window_options(true).has_shadow);
    assert!(display::window_options(false).has_shadow);
    assert_eq!(
        display::window_options(true).initial_inner_size,
        (1200, 800)
    );
    assert_eq!(
        display::window_options(false).initial_inner_size,
        (1200, 800)
    );
    assert_eq!(
        display::window_options(true).min_inner_size,
        Some((600, 500))
    );
    let legacy: Appearance = serde_json::from_str(r#"{"liquidGlass":false,"frost":0.42}"#).unwrap();
    assert_eq!(legacy.ui_scale, Appearance::default().ui_scale);
    let invalid = Appearance {
        ui_scale: f64::NAN,
        ..Default::default()
    }
    .validated();
    assert_eq!(invalid.ui_scale, Appearance::default().ui_scale);
}

#[test]
fn custom_titlebar_controls_keep_point_size_and_clear_content_at_different_zoom_levels() {
    use plico_renderer::SemanticRole;
    for (width, height, factor, sidebar) in [
        (1224, 850, 0.85, true),
        (950, 720, 1., true),
        (820, 640, 1., false),
        (1224, 850, 0.5, false),
        (1224, 850, 1.5, false),
        (600, 500, 1.5, false),
    ] {
        let mut app = Warden::default();
        app.custom_titlebar = true;
        app.sidebar = sidebar;
        app.zoom.set(factor);
        let mut source = Source::new(app);
        source.set_semantics_enabled(true);
        source
            .render_logical_frame(
                &mut plico_renderer::Scene::new(),
                &mut TextContext::new(),
                (width as f32 / factor as f32, height as f32 / factor as f32),
                factor * 2.,
            )
            .unwrap();
        let mounted = plicowarden_test_support::mounted_nodes(&source.tree);
        let mut controls = Vec::new();
        let mut tools = Vec::new();
        let snapshot = source.semantic_snapshot().unwrap();
        for node in &snapshot.nodes {
            if matches!(node.role, SemanticRole::Button | SemanticRole::TextInput) && !node.disabled
            {
                let Some(rect) = mounted
                    .iter()
                    .find(|widget| widget.id.raw() == node.id)
                    .and_then(|widget| source.tree.visible_rect_of(widget.id))
                else {
                    continue;
                };
                let [x0, y0, x1, y1] =
                    [rect.x0, rect.y0, rect.x1, rect.y1].map(|edge| edge * factor);
                if matches!(
                    node.label.as_deref(),
                    Some("Close window" | "Minimize window" | "Maximize or restore window")
                ) {
                    assert!(
                        (x1 - x0 - if cfg!(windows) { 46. } else { 32. }).abs() <= 1.5,
                        "{:?} at {factor}: {rect:?}",
                        node.label
                    );
                    let expected_height = if cfg!(windows) {
                        (46. * factor).max(36. + 6. * factor)
                    } else {
                        32.
                    };
                    assert!((y1 - y0 - expected_height).abs() < 1.5);
                    controls.push(rect);
                } else {
                    if cfg!(target_os = "macos") {
                        assert!(
                            x0 >= 77. || y0 >= 32.,
                            "native controls overlap {:?}",
                            node.label
                        );
                    }
                    tools.push((&node.label, rect));
                }
            }
        }
        if cfg!(windows) {
            assert_eq!(controls.len(), 3);
        }
        if cfg!(target_os = "macos") {
            assert!(controls.is_empty());
        }
        for control in controls {
            for (label, tool) in &tools {
                assert!(
                    control.intersect(*tool).area() < 1.,
                    "control {control:?} overlaps {label:?} at {factor}: {tool:?}"
                );
            }
        }
    }
}

#[test]
fn title_toolbar_uses_more_compact_controls_than_content_actions() {
    let mut source = source(1.);
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, 1224, 850).unwrap();

    for label in [
        "Toggle sidebar",
        "Search or run a command",
        "Settings",
        "Connect account",
    ] {
        let [_, top, _, bottom] = bounds(&source, label);
        assert!(
            (bottom - top - 24.).abs() < 1.,
            "{label} should use the compact 24px title-toolbar control: {top}..{bottom}"
        );
    }

    let [_, top, _, bottom] = bounds(&source, "Copy username");
    assert!(
        (bottom - top - 28.).abs() < 1.,
        "content actions should use their 28px size: {top}..{bottom}"
    );
}

#[test]
fn native_accessibility_preferences_adapt_the_ui_without_changing_saved_appearance() {
    let mut source = Source::with_clock(Warden::default(), plico::VirtualClock::default());
    let mut text = TextContext::new();
    let mut scene = plico_renderer::Scene::new();
    source
        .render_frame(&mut scene, &mut text, (1440, 1000), 1.)
        .unwrap();
    let subtitle = |source: &Source<Warden>| {
        let nodes = plicowarden_test_support::mounted_nodes(&source.tree);
        let style = nodes
            .iter()
            .find(|node| node.text() == Some("Demo vault"))
            .unwrap()
            .text_style()
            .unwrap();
        source.tree.theme().resolve_rgba(style.color)
    };
    let before = subtitle(&source);
    assert!(
        source
            .handle_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
                reduced_motion: true,
                reduced_transparency: true,
                high_contrast: true,
                ..Default::default()
            }))
            .request_redraw
    );
    source
        .render_frame(&mut scene, &mut text, (1440, 1000), 1.)
        .unwrap();
    assert_ne!(
        subtitle(&source),
        before,
        "secondary text follows native contrast"
    );
    fn fullscreen_shaders(scene: &plico_renderer::Scene) -> usize {
        scene
            .commands
            .iter()
            .filter(|command| {
                matches!(command, plico_renderer::PaintCommand::Shader { effect, .. }
                    if effect.uniform_words()[0] >= 1000.)
            })
            .count()
    }
    assert_eq!(
        fullscreen_shaders(&scene),
        0,
        "the flat window canvas requires no fullscreen shader"
    );
    assert!(!source.has_anim());
}

fn backdrop_shaders(scene: &plico_renderer::Scene) -> usize {
    scene.flattened()
            .commands
            .iter()
            .filter(|command| matches!(command, plico_renderer::PaintCommand::Shader { effect, .. } if effect.reads_backdrop()))
            .count()
}

#[test]
fn glass_is_local_to_vault_chrome_and_respects_system_preferences() {
    assert_eq!(
        display::window_options(false).background,
        plico_desktop::WindowBackground::Blurred
    );
    for (screen, reduced, contrast, expected) in [
        // Sidebar, toggle, search, settings, sign in and lock. Sync is disabled.
        ("vault", false, false, 6),
        ("vault", true, false, 0),
        ("vault", false, true, 0),
        ("login", false, false, 0),
    ] {
        let app = plicowarden::PreviewConfig {
            screen: screen.into(),
            ..Default::default()
        }
        .app();
        let mut source =
            Source::with_clock(app, plico::VirtualClock::default()).with_transparent_background();
        source.handle_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
            reduced_transparency: reduced,
            high_contrast: contrast,
            ..Default::default()
        }));
        let mut scene = plico_renderer::Scene::new();
        source
            .render_frame(&mut scene, &mut TextContext::new(), (1440, 1000), 1.)
            .unwrap();
        assert_eq!(
            backdrop_shaders(&scene),
            expected,
            "{screen}: reduced={reduced}, contrast={contrast}"
        );
    }
}

#[test]
fn opaque_surfaces_ignore_removed_legacy_preferences_and_render() {
    for screen in [
        "vault",
        "login",
        "settings",
        "editor",
        "folders",
        "transfer",
        "ssh-approval",
    ] {
        let mut app = plicowarden::PreviewConfig {
            opaque: true,
            screen: screen.into(),
            ..Default::default()
        }
        .app();
        app.appearance = serde_json::from_str(r#"{"liquidGlass":true,"animateReflections":true,"frost":0.1,"tint":0.2,"uiScale":1.25}"#).unwrap();
        assert_eq!(app.appearance.ui_scale, 1.25);
        let mut source = Source::with_clock(app, plico::VirtualClock::default());
        let mut text = TextContext::new();
        let mut scene = plico_renderer::Scene::new();
        source
            .render_frame(&mut scene, &mut text, (1440, 1000), 1.)
            .unwrap();
        assert_eq!(
            backdrop_shaders(&scene),
            0,
            "{screen}: app surfaces must stay opaque"
        );
    }
}

#[test]
fn normal_linux_windows_use_native_buttons_while_preview_controls_remain_explicit() {
    assert_eq!(
        Warden::default().custom_titlebar,
        !cfg!(target_os = "linux")
    );
    assert!(plicowarden::PreviewConfig::default().app().custom_titlebar);
}

#[test]
fn vault_rows_keep_hit_areas_and_spacing_when_sorting() {
    let mut source = source(1.);
    let mut text = TextContext::new();
    source.prepare_layout(&mut text, 1224, 850).unwrap();
    let nav = bounds(&source, "All Items");
    assert!((nav[3] - nav[1] - 32.).abs() < 1.);
    let check_pair = |source: &ZoomSource, a, b, gap: f32| {
        let first = bounds(source, a);
        let next = bounds(source, b);
        assert!((first[3] - first[1] - 54.).abs() < 1.);
        assert!((next[1] - first[3] - gap).abs() < 1.);
    };
    check_pair(&source, "Select Airbnb", "Select Alarm system code", 2.);
    check_pair(&source, "Select Figma", "Select GitHub", 28.);
    click(&mut source, &mut text, "Sort by type");
    check_pair(&source, "Select Airbnb", "Select AliExpress", 2.);
    click(&mut source, &mut text, "Sort by name");
    check_pair(&source, "Select Airbnb", "Select Alarm system code", 2.);
    check_pair(&source, "Select Figma", "Select GitHub", 28.);
}

#[test]
fn vault_rows_adapt_on_resize_and_keep_the_group_header_gap() {
    let mut source = source(1.);
    let mut text = TextContext::new();
    for (w, h, expected) in [(950, 720, 50.), (1440, 1000, 54.), (820, 640, 50.)] {
        source.prepare_layout(&mut text, w, h).unwrap();
        let previous = bounds(&source, "Select Figma");
        let selected = bounds(&source, "Select GitHub");
        assert!((selected[3] - selected[1] - expected).abs() < 1.);
        assert!((selected[1] - previous[3] - (26. + 2.)).abs() < 1.);
    }
}

#[test]
fn payment_card_responds_to_pointer_and_respects_accessibility() {
    let app = plicowarden::PreviewConfig {
        screen: "card".into(),
        ..Default::default()
    }
    .app();
    let mut source = Source::with_clock(app, plico::VirtualClock::default());
    let mut text = TextContext::new();
    let mut render = |source: &mut Source<Warden>| {
        let mut scene = plico_renderer::Scene::new();
        source
            .render_frame(&mut scene, &mut text, (1440, 1000), 1.)
            .unwrap();
        scene.flattened().commands.iter().find_map(|c| match c {
            plico_renderer::PaintCommand::Shader { effect, .. }
                if effect.source().wgsl().contains("fn irid_palette") =>
            {
                assert_eq!(effect.time(), 0.);
                Some([effect.values()[0], effect.values()[1]])
            }
            _ => None,
        })
    };
    let rest = render(&mut source).unwrap();
    source.handle_event(UiEvent::mouse_move(Point { x: 780., y: 242. }));
    assert_ne!(render(&mut source).unwrap(), rest);
    source.handle_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }));
    assert_eq!(render(&mut source), Some([-1., -1.]));
    source.handle_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
        high_contrast: true,
        ..Default::default()
    }));
    assert_eq!(render(&mut source), None);
}

#[test]
fn first_launch_uses_full_layout_and_reopens_at_the_saved_logical_size() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("window-state.json");
    let restore = || {
        let mut options = display::window_options(false);
        let _hook = display::restore_window(dir.path(), &mut options);
        options
    };
    let first = restore();
    assert!(first.centered);
    assert_eq!(first.initial_inner_size, (1200, 800));
    std::fs::write(&state, br#"{"width":950,"height":720}"#).unwrap();
    assert_eq!(restore().initial_inner_size, (950, 720));
    std::fs::write(&state, b"invalid").unwrap();
    assert_eq!(restore().initial_inner_size, first.initial_inner_size);
}

#[test]
fn toolbar_glass_follows_hover_and_press_without_moving_the_hit_target() {
    use plicowarden_test_support::Tester;
    use std::time::Duration;
    let mut ui = Tester::new(Warden::default(), 1440, 1000).unwrap();
    let settings = |ui: &Tester<Warden>| {
        ui.snapshot()
            .nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Settings"))
            .unwrap()
            .bounds
    };
    let b = settings(&ui);
    let pointer = |phase| {
        UiEvent::mouse(
            phase,
            Point::center_of(b),
            (phase == PointerPhase::Down).then_some(PointerButton::Primary),
            u32::from(phase == PointerPhase::Down),
            Modifiers::empty(),
        )
    };
    // Only the hovered glass control should change its two feedback channels.
    let feedback = |ui: &Tester<Warden>| {
        ui.scene()
            .flattened()
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                plico_renderer::PaintCommand::Shader { effect, .. } if effect.reads_backdrop() => {
                    let v = effect.values();
                    Some([v[16], v[17]])
                }
                _ => None,
            })
            .filter(|v| *v != [0., 0.])
            .collect::<Vec<_>>()
    };
    assert!(feedback(&ui).is_empty());
    ui.dispatch_event(pointer(PointerPhase::Move)).unwrap();
    ui.advance(Duration::from_millis(60)).unwrap();
    let hover = feedback(&ui);
    assert_eq!(hover.len(), 1);
    assert!(hover[0][0] > 0. && hover[0][0] < 1.);
    assert_eq!(hover[0][1], 0.);
    ui.dispatch_event(pointer(PointerPhase::Down)).unwrap();
    ui.advance(Duration::from_millis(75)).unwrap();
    let pressed = feedback(&ui);
    assert_eq!(pressed.len(), 1);
    assert_eq!(pressed[0][0], 1.);
    assert!(pressed[0][1] > 0. && pressed[0][1] < 1.);
    ui.advance(Duration::from_millis(80)).unwrap();
    assert_eq!(feedback(&ui), [[1., 1.]]);
    assert_eq!(settings(&ui), b);
}

#[test]
fn unlock_background_advances_only_when_motion_is_enabled() {
    for reduced_motion in [false, true] {
        let app = plicowarden::PreviewConfig {
            screen: "locked".into(),
            ..Default::default()
        }
        .app();
        let clock = plico::VirtualClock::default();
        let mut source = Source::with_clock(app, clock.clone());
        source.handle_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
            reduced_motion,
            ..Default::default()
        }));
        let mut text = TextContext::new();
        let mut sample = || {
            let mut scene = plico_renderer::Scene::new();
            source
                .render_frame(&mut scene, &mut text, (1024, 720), 1.)
                .unwrap();
            scene
                .flattened()
                .commands
                .iter()
                .find_map(|command| {
                    if let plico_renderer::PaintCommand::Shader { effect, .. } = command {
                        let [width, height, seconds, ..] = effect.uniform_words();
                        return (width == 1024. && height == 720.).then_some(seconds);
                    }
                    None
                })
                .expect("full-window unlock shader")
        };
        let start = sample();
        clock.advance(std::time::Duration::from_secs(2)).unwrap();
        assert_eq!(sample() - start, if reduced_motion { 0. } else { 2. });
    }
}
