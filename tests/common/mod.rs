use plico_renderer::testing::{Command, Target};
use plicowarden::Warden;
use plicowarden_test_support::Tester;

pub fn click(ui: &mut Tester<Warden>, label: &str) {
    ui.execute(Command::Click(Target::new("button", label)))
        .unwrap();
}
pub fn text(ui: &mut Tester<Warden>, label: &str, value: &str) {
    ui.execute(Command::Focus(Target::new("textbox", label)))
        .unwrap();
    ui.execute(Command::Key { key: "Home".into() }).unwrap();
    ui.execute(Command::Text { text: value.into() }).unwrap();
}
