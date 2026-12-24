use plico_renderer::testing::Command;
use plicowarden::{PreviewConfig, Warden, model::HostCommand, transfer::TransferIntent};
use plicowarden_test_support::Tester;
use zeroize::Zeroizing;
#[test]
fn export_requires_matching_passwords_and_drops_ui_secrets_before_file_selection() {
    let mut app = PreviewConfig {
        screen: "transfer".into(),
        ..Default::default()
    }
    .app();
    app.begin_export();
    assert!(!app.session.transfer_dialog);
    app.session
        .transfer
        .export_password
        .set(Zeroizing::new("synthetic-export-password".into()));
    app.session
        .transfer
        .confirmation
        .set(Zeroizing::new("different-password".into()));
    app.begin_export();
    assert!(!app.session.transfer_dialog);
    app.session
        .transfer
        .confirmation
        .set(Zeroizing::new("synthetic-export-password".into()));
    app.begin_export();
    assert!(app.session.transfer_dialog);
    assert!(
        app.session.transfer.export_password.is_empty()
            && app.session.transfer.confirmation.is_empty()
    );
    assert!(matches!(
        app.commands.last(),
        Some(HostCommand::Transfer(TransferIntent::Export(_)))
    ));
    app.lock();
    assert!(!app.session.transfer_dialog);
    assert!(app.session.transfer.import_password.is_empty());
}
#[test]
fn plaintext_export_and_import_require_explicit_choices_and_an_account() {
    let mut app = Warden::default();
    app.session.transfer.format = "json".into();
    app.session.transfer.plaintext_ack = true;
    app.session.transfer.import_ack = true;
    app.begin_export();
    app.begin_import();
    assert!(!app.session.transfer_dialog);
    app.session.authenticated = true;
    app.session.transfer.plaintext_ack = false;
    app.begin_export();
    assert!(!app.session.transfer_dialog);
    app.session.transfer.import_ack = false;
    app.begin_import();
    assert!(!app.session.transfer_dialog);
}
#[test]
fn cancelling_plaintext_export_does_not_open_the_file_chooser() {
    let mut app = PreviewConfig {
        screen: "transfer".into(),
        ..Default::default()
    }
    .app();
    app.session.transfer.format = "json".into();
    app.session.transfer.plaintext_ack = true;
    app.begin_export();
    assert!(!app.session.transfer_dialog && app.commands.is_empty());

    let mut ui = Tester::new(app, 1000, 720).unwrap();
    assert!(ui.text_evidence().contains("Confirm plaintext export"));
    ui.execute(Command::Click {
        role: "button".into(),
        label: "Cancel".into(),
        occurrence: None,
    })
    .unwrap();
    assert!(!ui.view().session.transfer_dialog && ui.view().commands.is_empty());
    assert!(!ui.text_evidence().contains("Confirm plaintext export"));
}

#[test]
fn transfer_passwords_do_not_enter_declaration_snapshots() {
    let app = PreviewConfig {
        screen: "transfer".into(),
        ..Default::default()
    }
    .app();
    app.session
        .transfer
        .export_password
        .set(Zeroizing::new("synthetic-export-secret".into()));
    let mut ui = Tester::new(app, 1000, 720).unwrap();
    ui.execute(Command::Snapshot).unwrap();
    assert!(!ui.text_evidence().contains("synthetic-export-secret"));
}
