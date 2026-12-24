use super::*;
pub(super) enum AgentAction {
    CopyPath(String),
    Enable(bool),
}

#[rustfmt::skip]
#[component]
pub(super) fn ssh_tabs(ui: &mut Ui, tab: &mut usize) {
    let tr = ui.translator();
    row().width_full().wrap(true).align(Align::Center).justify(Justify::End).gap(12.).show(ui, |ui| {
        if segmented(tab, &[tr("Permissions"), tr("History")]).show(ui) {
            ui.request_rebuild();
        }
    });
}

#[rustfmt::skip]
#[component]
pub(super) fn ssh_agent_controls(
    ui: &mut Ui,
    socket: Option<&str>,
    authenticated: bool,
    busy: bool,
    error: &str,
) -> Option<AgentAction> {
    let tr = ui.translator();
    let mut action = None;

    let enabled = socket.is_some();
    row().width_full().gap(12.).align(Align::Center).show(ui, |ui| {
        column().size(34., 34.).shrink(0.).radius(RADIUS).background(Color::Control).center().show(ui, |ui| {
            glyph(ui, "key", 16., if enabled { INK } else { MUTED });
        });
        column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
            TextRole::Label.text(if enabled { tr("Agent enabled") } else { tr("Agent off") }).show(ui);
            TextRole::Callout.text(if enabled {
                tr("Local tools can ask this vault to sign. Each request waits for your decision for 30 seconds.")
            } else {
                tr("Enable the agent to let local tools ask this vault to sign.")
            }).color(MUTED).show(ui);
        });
    });
    if let Some(socket) = socket {
        column().width_full().gap(4.).padding(10.).radius(RADIUS).background(Color::Control).show(ui, |ui| {
            TextRole::Callout.text(tr(if cfg!(windows) {
                "Windows OpenSSH named pipe"
            } else {
                "Socket · set SSH_AUTH_SOCK to this path"
            })).color(MUTED).show(ui);
            row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
                column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
                    TextRole::Callout.text(socket).ellipsis(true).show(ui);
                });
                let copy_label = if cfg!(windows) { "Copy pipe path" } else { "Copy socket path" };
                if tool(ui, "copy", copy_label, busy) {
                    action = Some(AgentAction::CopyPath(socket.to_owned()));
                }
            });
        });
    }
    if radix::form_button(if enabled { tr("Disable SSH agent") } else { tr("Enable SSH agent") })
        .icon(icons::get(if enabled { "power" } else { "terminal" }))
        .disabled(busy || (!authenticated && !enabled) || !ssh_agent::SUPPORTED).show(ui).clicked()
    {
        action = Some(AgentAction::Enable(!enabled));
    }
    TextRole::Callout
        .text(tr("Private keys stay in the unlocked vault. Locking or disabling the agent denies any request still waiting."))
        .color(MUTED).show(ui);
    if cfg!(windows) {
        let hint = if enabled {
            "Use Windows OpenSSH. Run ssh-add -L in PowerShell to list public keys."
        } else {
            "Windows OpenSSH shares one pipe. Stop any other SSH agent before enabling this one."
        };
        TextRole::Callout.text(tr(hint)).color(MUTED).show(ui);
    }
    if !error.is_empty() {
        TextRole::Callout.text(tr(error)).color(Color::Danger).show(ui);
    }
    if !ssh_agent::SUPPORTED {
        TextRole::Callout.text(tr("SSH agent is unavailable on this platform.")).color(MUTED).show(ui);
    } else if !authenticated {
        TextRole::Callout.text(tr("Connect your account to enable SSH agent.")).color(MUTED).show(ui);
    }
    action
}
#[rustfmt::skip]
#[component]
pub(super) fn show_ssh_history(
    ui: &mut Ui,
    history: &[AccessRecord],
    selected: &mut crate::model::SshHistoryFilter,
) -> bool {
    let tr = ui.translator();
    let mut clear = false;

    let now = unix_seconds();
    row().width_full().gap(8.).wrap(true).align(Align::Center).show(ui, |ui| {
        for (label, filter) in [
            ("All results", crate::model::SshHistoryFilter::All),
            ("Allowed", crate::model::SshHistoryFilter::Allowed),
            ("Not allowed", crate::model::SshHistoryFilter::NotAllowed),
        ] {
            ui.keyed(label, |ui| {
                if choice(tr(label), selected, filter).show(ui) {
                    ui.request_rebuild();
                }
            });
        }
        spacer().show(ui);
        if !history.is_empty()
            && radix::form_button(tr("Clear history")).icon(icons::get("trash")).ghost().show(ui).clicked()
        {
            clear = true;
        }
    });
    let history = if clear { &[][..] } else { history };
    let mut records = history.iter().filter(|record| selected.includes(record.outcome)).peekable();
    if records.peek().is_none() {
        surface().padding(28.).gap(8.).show(ui, |ui| {
            TextRole::Title3.emphasized()
                .text(if history.is_empty() { tr("No SSH requests yet") } else { tr("No matching requests") }).show(ui);
            TextRole::Body.text(if history.is_empty() {
                "Each time an app asks to sign with an SSH key, the request and its outcome appear here."
            } else {
                tr("Try another result filter.")
            }).color(MUTED).show(ui);
        });
        return clear;
    }
    surface().padding_x(14.).padding_y(4.).show(ui, |ui| {
        while let Some(record) = records.next() {
            ui.keyed(record.id, |ui| {
                ssh_history_row(ui, record, now);
                if records.peek().is_some() {
                    divider().show(ui);
                }
            });
        }
    });
    TextRole::Callout.text(tr(
        "Last 200 signing requests. Key listings and signatures are not recorded.",
    )).color(MUTED).show(ui);
    clear
}
