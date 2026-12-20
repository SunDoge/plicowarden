use plico_renderer::testing::Command;
use plicowarden::{PreviewConfig, Warden, model::HostCommand};
use plicowarden_sdk::{Event, Reply, Request, service::AuthRequest};
use plicowarden_test_support::Tester;
use std::{cell::RefCell, time::Duration};
use tyle::Tyle;

type Ui = Tester<Warden>;

// Tester owns thread-affine UI resources. Tyle calls these synchronous imports
// on the runner thread. Each case starts without a mounted preview.
thread_local! {
    static SESSION: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

pub fn reset() {
    SESSION.set(None);
}

fn with_ui<T>(run: impl FnOnce(&mut Ui) -> Result<T, String>) -> Result<T, String> {
    SESSION.with_borrow_mut(|session| run(session.as_mut().ok_or("mount a preview first")?))
}

#[derive(Tyle)]
pub enum Fixture {
    DeviceFingerprint {
        ticket: u64,
        phrase: String,
    },
    ApprovalAnswered {
        ticket: u64,
        id: String,
        approved: bool,
    },
    LockedWithLateApproval,
    PasswordReprompt {
        ticket: u64,
        incorrect: bool,
    },
}

fn fixture(app: &mut Warden, event: Fixture) {
    let (ticket, reply) = match event {
        Fixture::DeviceFingerprint { ticket, phrase } => {
            (ticket, Reply::DeviceLoginFingerprint(phrase))
        }
        Fixture::ApprovalAnswered {
            ticket,
            id,
            approved,
        } => (ticket, Reply::AuthRequestAnswered { id, approved }),
        Fixture::PasswordReprompt { ticket, incorrect } => (
            ticket,
            Reply::RepromptRequired {
                operation: Box::new(Request::CopyField {
                    id: app.selected.clone(),
                    field: "password".into(),
                }),
                message: incorrect.then(|| "Incorrect master password.".into()),
            },
        ),
        Fixture::LockedWithLateApproval => {
            app.lock();
            (
                0,
                Reply::AuthRequests(vec![AuthRequest {
                    id: "synthetic-stale-request".into(),
                    device_type: "Synthetic device".into(),
                    ip_address: "203.0.113.42".into(),
                    country: None,
                    created: None,
                    fingerprint: "synthetic-stale-phrase".into(),
                }]),
            )
        }
    };
    app.apply(Event {
        ticket,
        result: Ok(reply),
    });
}

pub fn mount(screen: String, width: u32, height: u32) -> Result<(), String> {
    let reprompt = screen == "password-reprompt";
    let editor = screen == "edit-password";
    let mut app = PreviewConfig {
        screen,
        ..Default::default()
    }
    .app();
    if reprompt {
        app.authenticated = true;
    }
    if editor {
        app.editor = Some(plicowarden::model::Editor::from_edit(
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

    SESSION.set(Some(
        Tester::new(app, width, height).map_err(|e| e.to_string())?,
    ));
    Ok(())
}
pub fn click(label: String) -> Result<(), String> {
    with_ui(|ui| {
        ui.execute(Command::Click {
            role: "button".into(),
            label,
            occurrence: None,
        })
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn fill(label: String, text: String) -> Result<(), String> {
    with_ui(|ui| {
        ui.execute(Command::Focus {
            role: "textbox".into(),
            label,
            occurrence: None,
        })
        .map_err(|e| e.to_string())?;
        ui.execute(Command::Text { text })
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn advance(milliseconds: u32) -> Result<(), String> {
    with_ui(|ui| {
        ui.advance(Duration::from_millis(milliseconds.into()))
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
}

pub fn inject(event: Fixture) -> Result<(), String> {
    with_ui(|ui| {
        ui.update_view(|app| fixture(app, event))
            .map_err(|e| e.to_string())
    })
}

pub fn has_control(label: String) -> Result<bool, String> {
    with_ui(|ui| {
        Ok(ui
            .snapshot()
            .exposed_nodes()
            .iter()
            .any(|node| node.label.as_ref() == Some(&label)))
    })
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

pub fn has_text(value: String) -> Result<bool, String> {
    with_ui(|ui| Ok(texts(ui).contains(&value)))
}

pub fn preceding_text(value: String) -> Result<String, String> {
    with_ui(|ui| {
        let text = texts(ui);
        let index = text
            .iter()
            .position(|s| s == &value)
            .and_then(|i| i.checked_sub(1))
            .ok_or("missing text or predecessor")?;
        Ok(text[index].clone())
    })
}

#[derive(Tyle)]
pub enum Action {
    Disconnect,
    DeviceLogin {
        ticket: u64,
        email: String,
    },
    Approval {
        ticket: u64,
        id: String,
        approve: bool,
    },
    CopyField {
        id: String,
        field: String,
    },
    ConfirmCopy {
        id: String,
        field: String,
        fixture_password_matches: bool,
    },
    Other,
}

fn action(command: &HostCommand) -> Action {
    match command {
        HostCommand::Disconnect => Action::Disconnect,
        HostCommand::Account { ticket, request } => match request.as_ref() {
            Request::LoginWithDevice(config) => Action::DeviceLogin {
                ticket: *ticket,
                email: config.email.clone(),
            },
            Request::AnswerAuthRequest { id, approve } => Action::Approval {
                ticket: *ticket,
                id: id.clone(),
                approve: *approve,
            },
            Request::CopyField { id, field } => Action::CopyField {
                id: id.clone(),
                field: field.to_string(),
            },
            Request::ConfirmItem {
                operation,
                password,
            } => match operation.as_ref() {
                Request::CopyField { id, field } => Action::ConfirmCopy {
                    id: id.clone(),
                    field: field.to_string(),
                    fixture_password_matches: password.as_str() == "synthetic-reprompt",
                },
                _ => Action::Other,
            },
            _ => Action::Other,
        },
        _ => Action::Other,
    }
}

#[derive(Tyle)]
pub struct State {
    pending: Option<u64>,
    busy: bool,
    authenticated: bool,
    password_empty: bool,
    approvals: u32,
    approval_open: bool,
    notice: String,
    command_count: u32,
    last: Action,
}

pub fn inspect() -> Result<State, String> {
    with_ui(|ui| {
        let app = ui.view();
        Ok(State {
            pending: app.pending,
            busy: app.busy,
            authenticated: app.authenticated,
            password_empty: app.password.is_empty(),
            approvals: app.auth_requests.len() as u32,
            approval_open: app.auth_request_modal_open,
            notice: app.notice.clone(),
            command_count: app.commands.len() as u32,
            last: app.commands.last().map_or(Action::Other, action),
        })
    })
}
