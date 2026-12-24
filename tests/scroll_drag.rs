use plico_renderer::{Modifiers, Point, PointerPhase, UiEvent};
use plico_tree::{Size, TreeTester, widgets::ScrollAxis};

#[test]
fn dragging_over_unseen_groups_preserves_range_and_returns_to_start() {
    let mut app = plicowarden::PreviewConfig::default().app();
    let items = app.session.items.clone();
    for i in 1..9 {
        app.session
            .items
            .extend(items.iter().cloned().map(|mut item| {
                item.id = format!("{i}-{}", item.id);
                item
            }));
    }
    let mut t = TreeTester::with_viewport(app, Size::new(1200., 800.));
    let (index, (rect, start, range)) = t
        .scroll_viewports(ScrollAxis::Vertical)
        .into_iter()
        .enumerate()
        .find(|(_, (_, _, max))| *max > 5000.)
        .unwrap();
    let travel = rect.height()
        - 4.
        - (rect.height() * (rect.height() - 4.) / (rect.height() + f64::from(range))).max(24.);
    let y = rect.y0 + 11. + travel * f64::from(start / range);
    let event = |phase, dy| {
        UiEvent::mouse_drag(
            phase,
            Point {
                x: rect.x1 - 5.,
                y: y + dy,
            },
            Modifiers::empty(),
        )
    };
    assert!(t.dispatch_event(event(PointerPhase::Down, 0.)).handled);
    for step in (1..=100).chain((0..100).rev()) {
        assert!(
            t.dispatch_event(event(PointerPhase::Move, -3. * f64::from(step)))
                .handled
        );
        let (_, offset, current) = t.scroll_viewports(ScrollAxis::Vertical)[index];
        assert_eq!(current, range);
        let expected = f64::from(start) - f64::from(range) * 3. * f64::from(step) / travel;
        assert!(
            (f64::from(offset) - expected).abs() < 0.1,
            "step {step}: {offset} vs {expected}"
        );
    }
    t.dispatch_event(event(PointerPhase::Up, 0.));
    assert!((t.scroll_viewports(ScrollAxis::Vertical)[index].1 - start).abs() < 0.01);
}
