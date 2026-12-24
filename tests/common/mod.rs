use plico_renderer::testing::Command;
use plicowarden::Warden;
use plicowarden_test_support::Tester;

pub fn click(ui: &mut Tester<Warden>, label: &str) {
    ui.execute(Command::Click {
        role: "button".into(),
        label: label.into(),
        occurrence: None,
    })
    .unwrap();
}
pub fn text(ui: &mut Tester<Warden>, label: &str, value: &str) {
    ui.execute(Command::Focus {
        role: "textbox".into(),
        label: label.into(),
        occurrence: None,
    })
    .unwrap();
    ui.execute(Command::Key { key: "Home".into() }).unwrap();
    ui.execute(Command::Text { text: value.into() }).unwrap();
}
