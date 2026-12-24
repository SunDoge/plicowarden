use plicowarden::{PreviewConfig, Warden};
use plicowarden_test_support::Tester;

mod common;
use common::{click, text};
use plicowarden::model::HostCommand;
use plicowarden_sdk::{Event, Reply, Request, service::AuthRequest};

const PHRASE: &str = "paperweight-rinsing-pavilion-uncooked-unicycle";
type Ui = Tester<Warden>;

fn mount(screen: &str, width: u32, height: u32) -> Ui {
    let mut app = PreviewConfig {
        screen: screen.into(),
        ..Default::default()
    }
    .app();
    if screen == "password-reprompt" {
        app.session.authenticated = true;
    }
    if screen == "edit-password" {
        app.session.editor = Some(plicowarden::model::Editor::from_edit(
            plicowarden_sdk::service::EditData {
                id: "github".into(),
                kind: "login",
                revision: "synthetic-revision".into(),
                fields: [
                    ("name".into(), "Synthetic login".into()),
                    ("password".into(), "example-editor-password".into()),
                ]
                .into(),
                favorite: false,
                reprompt: false,
                folder_id: None,
                custom_fields: Vec::new(),
            },
        ));
    }
    Tester::new(app, width, height).unwrap()
}
fn control(ui: &Ui, label: &str) -> bool {
    ui.snapshot()
        .exposed_nodes()
        .iter()
        .any(|node| node.label.as_deref() == Some(label))
}
fn texts(ui: &Ui) -> Vec<String> {
    let mut text: Vec<_> = ui
        .nodes()
        .iter()
        .filter_map(|node| node.text().map(str::to_owned))
        .collect();
    text.extend(
        ui.snapshot()
            .exposed_nodes()
            .into_iter()
            .filter(|node| node.role == plico_renderer::SemanticRole::Label)
            .filter_map(|node| node.label.clone()),
    );
    text
}
fn reply(ui: &mut Ui, ticket: u64, value: Reply) {
    ui.update_view(|app| {
        app.apply(Event {
            ticket,
            result: Ok(value),
        })
    })
    .unwrap();
}
fn pending(ui: &Ui) -> (u64, &Request) {
    let Some(HostCommand::Account { ticket, request }) = ui.view().commands.last() else {
        panic!("expected an account request")
    };
    assert_eq!(ui.view().pending, Some(*ticket));
    (*ticket, request.as_ref())
}
#[test]
fn totp_counts_down_with_virtual_clock() {
    let mut ui = mount("", 950, 720);
    assert!(texts(&ui).contains(&"30".into()));
    ui.advance(std::time::Duration::from_secs(1)).unwrap();
    assert!(texts(&ui).contains(&"29".into()));
}
fn device_sign_in(width: u32) {
    let mut ui = mount("login", width, 680);
    let email = "person@example.invalid";
    text(&mut ui, "Email address", email);
    click(&mut ui, "Continue");
    text(&mut ui, "Master password", "discarded-fixture");
    click(&mut ui, "Log in with another device");
    assert!(ui.view().login.password.is_empty());
    let (ticket, request) = pending(&ui);
    assert!(matches!(request,Request::LoginWithDevice(config) if config.email==email));
    reply(
        &mut ui,
        ticket,
        Reply::DeviceLoginFingerprint(PHRASE.into()),
    );
    assert!(texts(&ui).contains(&PHRASE.into()));
    assert!(ui.view().busy);
    click(&mut ui, "Cancel sign-in");
    reply(
        &mut ui,
        ticket,
        Reply::DeviceLoginFingerprint(PHRASE.into()),
    );
    assert!(!texts(&ui).contains(&PHRASE.into()));
    assert!(!ui.view().session.authenticated && !ui.view().busy);
    assert_eq!(ui.view().commands.len(), 1);
    assert!(matches!(
        ui.view().commands.last(),
        Some(HostCommand::Disconnect)
    ));
}
#[test]
fn device_sign_in_ignores_late_reply_420px() {
    device_sign_in(420)
}
#[test]
fn device_sign_in_ignores_late_reply_1000px() {
    device_sign_in(1000)
}
#[test]
fn device_approval_waits_for_worker_reply() {
    let mut ui = mount("login-approval", 1440, 1000);
    assert_eq!(ui.view().session.auth_requests.len(), 1);
    assert!(ui.view().session.auth_request_modal_open);
    assert!(texts(&ui).contains(&"203.0.113.42".into()));
    assert!(texts(&ui).contains(&PHRASE.into()));
    click(&mut ui, "Approve");
    let id = "018f767d-6d67-7b5a-a281-9a54fd2f15b7";
    assert!(ui.view().busy && ui.view().session.auth_requests.len() == 1);
    let (ticket, request) = pending(&ui);
    assert!(matches!(request,Request::AnswerAuthRequest{id:sent,approve:true} if sent==id));
    reply(
        &mut ui,
        ticket,
        Reply::AuthRequestAnswered {
            id: id.into(),
            approved: true,
        },
    );
    assert!(
        ui.view().session.auth_requests.is_empty() && !ui.view().session.auth_request_modal_open
    );
    assert_eq!(ui.view().notice, "Sign-in approved.");
    ui.update_view(|app| app.lock()).unwrap();
    reply(
        &mut ui,
        0,
        Reply::AuthRequests(vec![AuthRequest {
            id: "synthetic-stale-request".into(),
            device_type: "Synthetic device".into(),
            ip_address: "203.0.113.42".into(),
            country: None,
            created: None,
            fingerprint: "synthetic-stale-phrase".into(),
        }]),
    );
    assert!(
        ui.view().session.auth_requests.is_empty() && !ui.view().session.auth_request_modal_open
    );
}
#[test]
fn protected_quick_copy_can_cancel_after_failed_password() {
    let mut ui = mount("password-reprompt", 1440, 1000);
    let is_copy = |r: &Request| matches!(r, Request::CopyField{id,field} if id=="github" && field.as_str()=="password");
    let prompt = |message| Reply::RepromptRequired {
        operation: Box::new(Request::CopyField {
            id: "github".into(),
            field: "password".into(),
        }),
        message,
    };
    click(&mut ui, "Copy selected password");
    let (ticket, request) = pending(&ui);
    assert!(is_copy(request));
    reply(&mut ui, ticket, prompt(None));
    assert!(control(&ui, "Confirm master password"));
    text(&mut ui, "Master password", "synthetic-reprompt");
    click(&mut ui, "Confirm");
    let (ticket, request) = pending(&ui);
    assert!(
        matches!(request,Request::ConfirmItem{operation,password} if is_copy(operation) && password.as_str()=="synthetic-reprompt")
    );
    reply(
        &mut ui,
        ticket,
        prompt(Some("Incorrect master password.".into())),
    );
    assert!(texts(&ui).contains(&"Incorrect master password.".into()));
    click(&mut ui, "Cancel");
    assert!(ui.view().pending.is_none());
    assert!(!control(&ui, "Confirm master password"));
}
#[test]
fn edit_form_reveals_and_hides_saved_password() {
    let password = String::from("example-editor-password");
    let mut ui = mount("edit-password", 1000, 720);
    assert!(!texts(&ui).contains(&password));
    click(&mut ui, "Show password");
    assert!(control(&ui, "Hide password"));
    assert!(!texts(&ui).contains(&password));
    click(&mut ui, "Hide password");
    assert!(control(&ui, "Show password"));
    click(&mut ui, "Show password");
    click(&mut ui, "Cancel editing");
    let ui = mount("edit-password", 1000, 720);
    assert!(control(&ui, "Show password"));
    assert!(!texts(&ui).contains(&password));
}
#[test]
fn sidebar_avatar_uses_account_email_initial() {
    let ui = mount("folders", 1440, 1000);
    assert!(control(&ui, "Switch account"));
    assert!(
        texts(&ui)
            .windows(2)
            .any(|t| t == ["R", "recipe@example.invalid"])
    );
}
