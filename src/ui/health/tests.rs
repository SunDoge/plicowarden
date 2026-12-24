use super::*;
use plico_tree::TreeTester;

#[test]
fn health_pages_reset_on_filter_change_and_recheck() {
    let mut app = crate::PreviewConfig {
        screen: "health".into(),
        ..Default::default()
    }
    .app();
    let mut report = Report::default();
    let sample = app.session.items[0].clone();
    app.session.items = (0..41)
        .map(|index| {
            let mut item = sample.clone();
            item.id = format!("synthetic-{index}");
            item.name = format!("Entry {index}");
            report.flag(Issue::Reused, &item.id);
            item
        })
        .collect();
    app.session.health.update(report);
    let mut ui = TreeTester::new(app);
    ui.resize(1200, 4200);
    assert!(ui.has_text("1 / 2"));
    ui.click_button("Next");
    assert!(ui.has_text("2 / 2"));
    assert!(ui.has_text("Entry 40"));
    assert!(!ui.has_text("Entry 39"));
    ui.click_button("Previous");
    assert!(ui.has_text("Entry 39"));
    ui.click_button("Next");
    ui.click_button("Weak passwords");
    assert!(ui.has_text("No matches in checked items"));
    ui.click_button("Reused passwords");
    assert!(ui.has_text("1 / 2"));
    ui.click_button("Check again");
    assert!(!ui.has_text("1 / 2"));
}

#[test]
fn narrow_health_stacks_results_and_restores_columns() {
    let app = crate::PreviewConfig {
        screen: "health".into(),
        ..Default::default()
    }
    .app();
    let mut ui = TreeTester::new(app);
    ui.resize(580, 1100);
    let last = ui.text_bounds("Expiring cards").unwrap();
    let help = ui
        .text_bounds("Use a different password for each account.")
        .unwrap();
    assert!(help.y0 > last.y1);
    ui.resize(1200, 850);
    assert!(
        ui.text_bounds("Use a different password for each account.")
            .unwrap()
            .x0
            > ui.text_bounds("Expiring cards").unwrap().x1
    );
}
