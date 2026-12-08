//! Interactive headless test transport. Mounts synthetic previews only.
#[path = "../tests/support/retained.rs"]
mod retained;
use plico_renderer::testing::Command;
use plicowarden::{PreviewConfig, Warden, model::HostCommand};
use plicowarden_sdk::{Event, Reply, Request, service::AuthRequest};
use retained::Tester;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    time::Duration,
};

type Ui = Tester<Warden>;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Input {
    Mount {
        screen: String,
        width: u32,
        height: u32,
    },
    Command {
        command: Command,
    },
    Advance {
        milliseconds: u32,
    },
    Fixture {
        event: Fixture,
    },
    Inspect,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Fixture {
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

fn inspect(app: &Warden) -> Value {
    let commands: Vec<_> = app
        .commands
        .iter()
        .map(|command| match command {
            HostCommand::Disconnect => json!({"kind": "disconnect"}),
            HostCommand::Account { ticket, request } => match request.as_ref() {
                Request::LoginWithDevice(config) => {
                    json!({"kind": "device_login", "ticket": ticket, "email": config.email})
                }
                Request::AnswerAuthRequest { id, approve } => {
                    json!({"kind": "approval", "ticket": ticket, "id": id, "approve": approve})
                }
                Request::CopyField { id, field } => {
                    json!({"kind": "copy_field", "id": id, "field": field})
                }
                Request::ConfirmItem {
                    operation,
                    password,
                } => match operation.as_ref() {
                    Request::CopyField { id, field } => json!({
                        "kind": "confirm_copy", "id": id, "field": field,
                        "fixturePasswordMatches": password.as_str() == "synthetic-reprompt",
                    }),
                    _ => json!({"kind": "other"}),
                },
                _ => json!({"kind": "other"}),
            },
            _ => json!({"kind": "other"}),
        })
        .collect();
    json!({
        "pending": app.pending,
        "busy": app.busy,
        "authenticated": app.authenticated,
        "passwordEmpty": app.password.is_empty(),
        "approvals": app.auth_requests.len(),
        "approvalOpen": app.auth_request_modal_open,
        "notice": app.notice,
        "commands": commands
    })
}

fn execute(session: &mut Option<Ui>, input: Input) -> Result<Value, String> {
    if let Input::Mount {
        screen,
        width,
        height,
    } = input
    {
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
        *session = Some(Tester::new(app, width, height).map_err(|error| error.to_string())?);
        return Ok(Value::Null);
    }
    let tester = session.as_mut().ok_or("Mount a preview first.")?;
    match input {
        Input::Command { command } => {
            tester.execute(command).map_err(|error| error.to_string())?;
        }
        Input::Advance { milliseconds } => {
            tester
                .advance(Duration::from_millis(milliseconds.into()))
                .map_err(|error| error.to_string())?;
        }
        Input::Fixture { event } => {
            tester
                .update_view(|view| fixture(view, event))
                .map_err(|error| error.to_string())?;
        }
        Input::Inspect => return Ok(inspect(tester.view())),
        Input::Mount { .. } => unreachable!(),
    }
    let snapshot = tester.snapshot();
    let controls: Vec<_> = snapshot
        .exposed_nodes()
        .iter()
        .map(|node| {
            json!({
                "role": node.role.as_str(),
                "label": node.label,
                "disabled": node.disabled,
                "bounds": node.bounds,
            })
        })
        .collect();
    let mut text: Vec<_> = tester
        .nodes()
        .iter()
        .filter_map(|node| node.text().map(str::to_owned))
        .collect();
    text.extend(
        snapshot
            .exposed_nodes()
            .into_iter()
            .filter(|node| node.role == plico_renderer::SemanticRole::Label)
            .filter_map(|node| node.label.clone()),
    );
    Ok(json!({"controls": controls, "text": text}))
}

fn main() -> io::Result<()> {
    let mut session = None;
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response = match serde_json::from_str(&line?)
            .map_err(|_| "Invalid test command.".to_owned())
            .and_then(|request| execute(&mut session, request))
        {
            Ok(value) => json!({"ok": value}),
            Err(error) => json!({"error": error}),
        };
        serde_json::to_writer(&mut output, &response)?;
        writeln!(output)?;
        output.flush()?;
    }
    Ok(())
}
