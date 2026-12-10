use plico_renderer::testing::Command;
use plicowarden::{Warden, host::Host, logging};
use plicowarden_test_support::Tester;

fn click(ui: &mut Tester<Host>, label: &str) {
    ui.execute(Command::Click {
        role: "button".into(),
        label: label.into(),
        occurrence: None,
    })
    .unwrap();
}

#[test]
fn recording_started_in_settings_can_be_stopped_from_sign_in() {
    let data = tempfile::tempdir().unwrap();
    let recorder = logging::init(Some(data.path()), false);
    let host = Host::new(Warden::default(), false).with_flight_recorder(recorder);
    let mut ui = Tester::new(host, 1440, 1000).unwrap();

    click(&mut ui, "Settings");
    click(&mut ui, "About");
    click(&mut ui, "Start recording");
    click(&mut ui, "Close settings");
    click(&mut ui, "Connect account");
    click(&mut ui, "Flight Recorder");
    click(&mut ui, "Stop recording");

    let path = data.path().join("logs/flight-recorder.log");
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("Recording started")
    );
    click(&mut ui, "Discard recording");
    assert!(!path.exists());
    click(&mut ui, "Start recording");
}
