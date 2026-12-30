//! GPL-3.0-only Warden application service. SDK sessions live only in this actor.
pub mod biometric;
pub mod cache;
mod clipboard;
pub mod generator;
pub mod icons;
mod notifications;
mod pin;
pub use pin::{PinMode, PinPermit, PinSessions};
pub mod protected;
pub mod qr;
mod search;
pub mod security;
pub mod server;
pub mod service;
pub mod ssh_agent;
pub use bitwarden_vault::{FieldType, FieldView};

use service::{
    AuthRequest, EditData, ItemDetails, ItemPatch, LoginOutcome, LoginRequest, Mutation, TotpCode,
    TwoFactorSubmitRequest, VaultService, VaultSnapshot,
};
use snafu::Snafu;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tokio::sync::{mpsc as async_mpsc, watch};
use zeroize::Zeroizing;

pub type Wake = Arc<dyn Fn() + Send + Sync>;
/// Deliberately not Debug/Serialize: requests can contain credentials.
pub enum Request {
    Browser(Option<service::browser::Browser>),
    BrowserDecision(uuid::Uuid, service::browser::Decision),
    VaultHealth,
    CheckExposure(String),
    Send(service::sends::Action),
    ConfigureSecurity(security::SecuritySettings),
    Login {
        config: LoginRequest,
        password: Zeroizing<String>,
    },
    Reconnect {
        config: LoginRequest,
        password: Zeroizing<String>,
    },
    LoginWithDevice(LoginRequest),
    UnlockPin {
        config: LoginRequest,
        pin: Zeroizing<String>,
    },
    AuthorizePin(Zeroizing<String>),
    ConfigurePin(Option<(PinPermit, Zeroizing<String>, PinMode)>),
    UnlockBiometric(service::LoginRequest),
    ConfigureBiometric {
        // A password enables biometric unlock. None removes the local credential.
        password: Option<Zeroizing<String>>,
    },
    TwoFactor(TwoFactorSubmitRequest),
    SendEmail,
    Sync,
    BackgroundSync,
    PendingAuthRequests,
    AnswerAuthRequest {
        id: String,
        approve: bool,
    },
    ForgetAccount(String),
    SshAgent(bool),
    SshDecision {
        id: u64,
        allow: bool,
    },
    ClearSshHistory,
    ConfirmItem {
        operation: Box<Request>,
        password: Zeroizing<String>,
    },
    Details(String),
    ForwardAlias(generator::Provider, Zeroizing<String>),
    Search(String),
    Reveal(String),
    RevealCardNumber(String),
    RevealCustomField {
        id: String,
        index: usize,
    },
    PasswordHistory(String),
    Totp(String),
    TotpBatch(Vec<String>),
    CopyField {
        id: String,
        field: String,
    },
    CopyText(Zeroizing<String>),
    Edit(String),
    Save {
        id: Option<String>,
        patch: ItemPatch,
    },
    ConfirmPlaintextExport(Zeroizing<String>),
    ExportVault {
        path: std::path::PathBuf,
        authorization: service::ExportAuthorization,
    },
    ImportKdbx {
        path: std::path::PathBuf,
        password: Zeroizing<String>,
        key_file: Option<std::path::PathBuf>,
    },
    ImportBackup {
        path: std::path::PathBuf,
        password: Zeroizing<String>,
    },
    DownloadAttachment {
        id: String,
        attachment: String,
        path: std::path::PathBuf,
    },
    UploadAttachment {
        id: String,
        path: std::path::PathBuf,
    },
    DeleteAttachment {
        id: String,
        attachment: String,
    },
    MoveToFolder {
        ids: Vec<String>,
        folder_id: Option<String>,
    },
    BatchAction {
        ids: Vec<String>,
        action: String,
    },
    Action {
        id: String,
        action: String,
    },
    Folder {
        id: Option<String>,
        name: String,
        delete: bool,
    },
}
pub enum Reply {
    Forwarded(generator::Provider, Zeroizing<String>),
    BrowserStatus(Option<service::browser::Browser>),
    BrowserApproval(service::browser::Approval),
    BrowserClosed(uuid::Uuid),
    VaultHealth(service::health::Report),
    Exposure {
        id: String,
        count: u32,
    },
    Send(service::sends::Outcome),
    SecurityConfigured(security::SecuritySettings),
    Login(LoginOutcome),
    LoginProgress(service::LoginStage),
    DeviceLoginFingerprint(String),
    Snapshot(VaultSnapshot),
    BackgroundSnapshot(VaultSnapshot),
    BackgroundLogin(LoginOutcome),
    BackgroundSyncFailed(String),
    BackgroundProgress(service::LoginStage),
    BackgroundSyncPaused,
    AuthRequests(Vec<AuthRequest>),
    AuthRequestAnswered {
        id: String,
        approved: bool,
    },
    SavedAccounts(Vec<cache::SavedAccount>),
    PinAuthorized(PinPermit),
    PinConfigured(bool),
    BiometricConfigured(bool),
    RepromptRequired {
        operation: Box<Request>,
        message: Option<String>,
    },
    Details(Box<ItemDetails>),
    SearchResults {
        query: String,
        ids: Vec<String>,
    },
    Revealed(Zeroizing<String>),
    CustomFieldRevealed {
        id: String,
        index: usize,
        value: Zeroizing<String>,
    },
    CardNumberRevealed {
        id: String,
        number: Zeroizing<String>,
    },
    PasswordHistory {
        id: String,
        entries: Vec<(i64, Zeroizing<String>)>,
    },
    Totp(TotpCode),
    TotpBatch(Vec<(String, TotpCode)>),
    Edit(EditData),
    Mutation(Mutation),
    BatchMutation(service::BatchMutation),
    PlaintextExportAuthorized(service::PlaintextExportPermit),
    Transfer(service::TransferResult),
    Copied,
    EmailSent,
    Locked,
    SshStatus(Option<String>),
    SshApproval(ssh_agent::Approval),
    SshClosed(u64),
    SshAccess(ssh_agent::AccessRecord),
    SshHistory(Vec<ssh_agent::AccessRecord>),
    TotpExpired(i64),
}
pub struct Event {
    pub ticket: u64,
    pub result: Result<Reply, String>,
}
#[derive(Debug, Snafu)]
pub enum SendError {
    #[snafu(display("The account worker is busy or has stopped. Try connecting again."))]
    Unavailable,
}
struct Work {
    ticket: u64,
    request: Request,
}

/// Login owns a progress-aware sync transport: response headers and body idle
/// periods have bounded waits, while a large body may keep making progress for
/// longer than an arbitrary wall-clock deadline. Other actor operations retain
/// a defensive total deadline.
fn operation_timeout(request: &Request) -> Option<Duration> {
    if matches!(request, Request::LoginWithDevice(_)) {
        return Some(Duration::from_secs(180));
    }
    (!matches!(
        request,
        Request::Login { .. } | Request::Reconnect { .. } | Request::TwoFactor(_)
    ))
    .then_some(Duration::from_secs(90))
}
pub struct Client {
    tx: async_mpsc::Sender<Work>,
    rx: mpsc::Receiver<Event>,
    close: watch::Sender<bool>,
    wake: Arc<Mutex<Option<Wake>>>,
    browser_stop: watch::Sender<()>,
    agent_gate: ssh_agent::Gate,
    activity: Arc<std::sync::atomic::AtomicBool>,
}
impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}
struct BackgroundTask {
    ticket: u64,
    handle: tokio::task::JoinHandle<Result<(), String>>,
}
impl Drop for BackgroundTask {
    fn drop(&mut self) {
        self.handle.abort();
    }
}
async fn cancel_background(task: &mut Option<BackgroundTask>) {
    if let Some(mut task) = task.take() {
        task.handle.abort();
        let _ = (&mut task.handle).await;
    }
}

fn restart_notifications(service: &VaultService, task: &mut Option<notifications::Task>) {
    *task = service
        .notification_source()
        .map(|(url, state)| notifications::spawn(url, state));
}

fn authenticated_reply(reply: &Reply) -> bool {
    matches!(
        reply,
        Reply::Login(LoginOutcome::Authenticated { .. })
            | Reply::BackgroundLogin(LoginOutcome::Authenticated { .. })
    )
}

impl Client {
    pub fn new() -> Self {
        Self::with_security(Default::default())
    }
    pub fn with_security(settings: security::SecuritySettings) -> Self {
        Self::with_pin_sessions(settings, PinSessions::default())
    }
    pub fn with_pin_sessions(settings: security::SecuritySettings, pins: PinSessions) -> Self {
        Self::with_session_probe(settings, pins, None)
    }
    pub fn with_session_probe(
        settings: security::SecuritySettings,
        pins: PinSessions,
        probe: Option<security::SessionProbe>,
    ) -> Self {
        let activity = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_activity = activity.clone();
        let (tx, mut incoming) = async_mpsc::channel::<Work>(8);
        let (outgoing, rx) = mpsc::channel();
        let (close, mut closed) = watch::channel(false);
        let wake: Arc<Mutex<Option<Wake>>> = Arc::new(Mutex::new(None));
        let worker_wake = Arc::clone(&wake);
        let agent_gate = ssh_agent::Gate::new(1);
        let access = agent_gate.clone();
        let (browser_stop, browser_cancel) = watch::channel(());
        std::thread::spawn(move || {
            let notify = move |event| {
                let _ = outgoing.send(event);
                let callback = worker_wake.lock().ok().and_then(|w| w.clone());
                if let Some(callback) = callback {
                    callback();
                }
            };
            let browser_notify = {
                let notify = notify.clone();
                Arc::new(move |reply| {
                    notify(Event {
                        ticket: 0,
                        result: Ok(reply),
                    })
                })
            };
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(_) => {
                    notify(Event {
                        ticket: 0,
                        result: Err("Could not start account worker.".into()),
                    });
                    return;
                }
            };
            runtime.block_on(async {
                let mut service = VaultService::default().with_account_cache(cache::directory());
                service.pins = pins;
                service.session_probe = probe;
                service.configure_security(settings);
                let mut broker = ssh_agent::Broker::new(access.clone());
                let mut browser_bridge = None;
                let mut agent: Option<ssh_agent::RunningAgent> = None;
                let mut interval = tokio::time::interval(Duration::from_secs(1));
                let mut code_expiry: Option<i64> = None;
                let mut background: Option<BackgroundTask> = None;
                let mut notifications: Option<notifications::Task> = None;
                let mut connected_once = false;
                let mut vault_dirty = false;
                loop {
                    observe_activity(&mut service, &worker_activity, &access, &mut agent, &mut broker, &mut code_expiry, &notify);
                    if service.is_locked() {
                        if browser_bridge.take().is_some() {
                            browser_notify(Reply::BrowserStatus(None));
                        }
                        cancel_background(&mut background).await;
                        notifications = None;
                        connected_once = false;
                        vault_dirty = false;
                    }
                    let work = tokio::select! { biased;
                        _ = closed.changed() => break,
                        _ = interval.tick() => {
                            observe_activity(&mut service, &worker_activity, &access, &mut agent, &mut broker, &mut code_expiry, &notify);
                            if service.lock_if_idle() {
                                stop_agent(&access, &mut agent, &mut broker, &notify);
                                notifications=None;
                                code_expiry=None; notify(Event { ticket: 0, result: Ok(Reply::Locked) });
                            }
                            for record in broker.expire() {
                                notify(Event { ticket: 0, result: Ok(Reply::SshClosed(record.id)) });
                                notify(Event { ticket: 0, result: Ok(Reply::SshAccess(record)) });
                            }
                            let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_secs() as i64).unwrap_or(0);
                            if let Some(expiry)=code_expiry.filter(|expiry|*expiry<=now) {
                                code_expiry=None;notify(Event {ticket:0,result:Ok(Reply::TotpExpired(expiry))});
                            }
                            // Coalesce bursts. A change during a download schedules another pass.
                            if vault_dirty && background.is_none() && !service.is_locked() {
                                vault_dirty = false;
                                Work {ticket:0, request:Request::BackgroundSync}
                            } else {continue;}
                        },
                        signal = async {
                            notifications
                                .as_mut()
                                .expect("notification task is present")
                                .receiver
                                .recv()
                                .await
                        }, if notifications.is_some() => {
                            if signal.is_none() {
                                notifications=None;
                            } else if !service.is_locked() {
                                if signal == Some(notifications::Signal::VaultChanged) {
                                    vault_dirty = true;
                                    continue;
                                }
                                if signal == Some(notifications::Signal::Connected) {
                                    // Login already syncs. Catch up after a websocket outage.
                                    vault_dirty |= connected_once;
                                    connected_once = true;
                                }
                                let requests = tokio::select! { biased;
                                    _ = closed.changed() => break,
                                    requests = service.pending_auth_requests() => requests,
                                };
                                if let Ok(requests) = requests {
                                    notify(Event {ticket:0,result:Ok(Reply::AuthRequests(requests))});
                                }
                            }
                            continue;
                        },
                        call = broker.incoming.recv() => {
                            if let Some(call) = call {
                                if service.lock_if_idle() {
                                    stop_agent(&access, &mut agent, &mut broker, &notify);
                                    notify(Event { ticket: 0, result: Ok(Reply::Locked) });
                                }
                                let approval = tokio::select! { biased;
                                    _ = closed.changed() => break,
                                    approval = broker.receive(call, &service) => approval,
                                };
                                if let Some(approval) = approval { notify(Event { ticket: 0, result: Ok(Reply::SshApproval(approval)) }); }
                            }
                            continue;
                        },
                        result = async { (&mut background.as_mut().expect("background task is present").handle).await }, if background.is_some() => {
                            let ticket = background.take().expect("completed background task").ticket;
                            let finish_sync = async {
                                match result {
                                    Ok(Ok(())) => {
                                        service.clear_cached_reauth();
                                        notify(Event {ticket:0,result:Ok(Reply::BackgroundProgress(service::LoginStage::Decrypting))});
                                        match service.background_snapshot().await {
                                            Ok(snapshot) => Reply::BackgroundSnapshot(snapshot),
                                            Err(error) => Reply::BackgroundSyncFailed(error),
                                        }
                                    },
                                    Ok(Err(error)) if service::is_unauthorized(&error) => {
                                        match service.reauthenticate_cached(|stage| {
                                            notify(Event {ticket:0,result:Ok(Reply::BackgroundProgress(stage))});
                                        }).await {
                                            Ok(Some(outcome)) => Reply::BackgroundLogin(outcome),
                                            Ok(None) => Reply::BackgroundSyncFailed(error),
                                            Err(reauth) => Reply::BackgroundSyncFailed(format!(
                                                "The saved session expired and automatic sign-in failed: {reauth}"
                                            )),
                                        }
                                    },
                                    Ok(Err(error)) => {
                                        service.clear_cached_reauth();
                                        Reply::BackgroundSyncFailed(error)
                                    },
                                    Err(_) => {
                                        service.clear_cached_reauth();
                                        Reply::BackgroundSyncFailed("Background synchronization was cancelled".into())
                                    },
                                }
                            };
                            let result = tokio::select! { biased;
                                _ = closed.changed() => break,
                                result = finish_sync => result,
                            };
                            if authenticated_reply(&result) {
                                restart_notifications(&service, &mut notifications);
                            }
                            notify(Event {ticket,result:Ok(result)});
                            continue;
                        },
                        work = incoming.recv() => match work { Some(work) => work, None => break },
                    };
                    let replacing_session = matches!(&work.request, Request::Login { .. } | Request::Reconnect {..} | Request::TwoFactor(_) | Request::LoginWithDevice(_) | Request::UnlockBiometric(_) | Request::UnlockPin {..});
                    if replacing_session || matches!(&work.request, Request::ForgetAccount(_)) {
                        if browser_bridge.take().is_some() {
                            browser_notify(Reply::BrowserStatus(None));
                        }
                        cancel_background(&mut background).await;
                        stop_agent(&access, &mut agent, &mut broker, &notify);
                    }
                    if replacing_session {
                        connected_once = false;
                        vault_dirty = false;
                        notifications=None;
                    }
                    observe_activity(&mut service, &worker_activity, &access, &mut agent, &mut broker, &mut code_expiry, &notify);
                    if service.lock_if_idle() {
                        stop_agent(&access, &mut agent, &mut broker, &notify);
                        notify(Event { ticket: 0, result: Ok(Reply::Locked) });
                    }
                    if service.is_locked() {
                        if browser_bridge.take().is_some() {
                            browser_notify(Reply::BrowserStatus(None));
                        }
                        cancel_background(&mut background).await;
                        notifications=None;
                    }
                    if matches!(&work.request,Request::BackgroundSync) {
                        if background.is_none() {
                            match service.spawn_background_sync() {
                                Ok(handle) => {
                                    background=Some(BackgroundTask {ticket:work.ticket,handle});
                                    notify(Event {ticket:0,result:Ok(Reply::BackgroundProgress(service::LoginStage::Syncing))});
                                },
                                Err(error) => notify(Event {ticket:work.ticket,result:Ok(Reply::BackgroundSyncFailed(error))}),
                            }
                        }
                        continue;
                    }
                    if background.is_some() && !matches!(&work.request,
                        Request::Details(_) | Request::Reveal(_) | Request::RevealCardNumber(_) | Request::RevealCustomField { .. } | Request::Search(_) |
                        Request::PasswordHistory(_) | Request::Totp(_) | Request::TotpBatch(_) | Request::CopyField {..} |
                        Request::Browser(_) | Request::BrowserDecision(..) | Request::CopyText(_) | Request::SshDecision {..} | Request::SshAgent(_) |
                        Request::ClearSshHistory | Request::ConfigureSecurity(_) | Request::Send(_) | Request::VaultHealth | Request::CheckExposure(_) |
                        Request::ConfigureBiometric { .. } | Request::AuthorizePin(_) | Request::ConfigurePin(_) |
                        Request::PendingAuthRequests | Request::AnswerAuthRequest {..}) {
                        // Give explicit synchronization and writes priority over a stale download.
                        cancel_background(&mut background).await;
                        notify(Event {ticket:0,result:Ok(Reply::BackgroundSyncPaused)});
                    }
                    let timeout = operation_timeout(&work.request);
                    let force_online = matches!(&work.request, Request::Reconnect { .. });
                    let operation = async {
                        match work.request {
                            Request::Browser(browser) => {
                                browser_bridge = None;
                                if let Some(kind) = browser {
                                    browser_bridge = Some(service.start_bridge(kind, browser_notify.clone(), browser_cancel.clone()).await?);
                                }
                                Ok(Reply::BrowserStatus(browser))
                            }
                            Request::BrowserDecision(id, decision) => {
                                let bridge = browser_bridge.as_ref().ok_or("Browser integration is disabled.")?;
                                let result = service.browser_decision(bridge, id, decision).await;
                                if service.is_locked() {
                                    stop_agent(&access, &mut agent, &mut broker, &notify);
                                    code_expiry = None;
                                    browser_notify(Reply::Locked);
                                }
                                result?;
                                Ok(Reply::BrowserClosed(id))
                            }
                            Request::SshAgent(enabled) => {
                                if !enabled {
                                    stop_agent(&access, &mut agent, &mut broker, &notify);
                                    Ok(Reply::SshStatus(None))
                                } else if service.is_locked() {
                                    Err("Unlock your vault before enabling SSH agent.".into())
                                } else {
                                    if agent.is_none() {
                                        let path = ssh_agent::RunningAgent::default_path()?;
                                        agent = Some(ssh_agent::RunningAgent::bind(&path, broker.endpoint.clone())?);
                                    }
                                    let epoch = access.access().epoch.saturating_add(1);
                                    if epoch == u64::MAX { return Err("SSH agent request cancelled.".into()); }
                                    access.set(epoch, true);
                                    Ok(Reply::SshStatus(agent.as_ref().map(|a| a.path.to_string_lossy().into_owned())))
                                }
                            }
                            Request::SshDecision { id, allow } => {
                                if let Some(record) = broker.decide(id, allow, &service).await {
                                    notify(Event { ticket: 0, result: Ok(Reply::SshAccess(record)) });
                                }
                                Ok(Reply::SshClosed(id))
                            }
                            Request::ClearSshHistory => {
                                broker.clear_history();
                                Ok(Reply::SshHistory(Vec::new()))
                            }
                            Request::Login { config, password } | Request::Reconnect { config, password } => {
                                if config.email.trim().is_empty() || password.is_empty() {
                                    Err("Enter your email and master password.".into())
                                } else {
                                    service.bypass_cache_once = force_online;
                                    service.login_with_progress(config, password, |stage| {
                                        notify(Event { ticket: work.ticket, result: Ok(Reply::LoginProgress(stage)) });
                                    }).await.map(Reply::Login)
                                }
                            }
                            Request::LoginWithDevice(config) => service.login_with_device(config, |phrase| {
                                notify(Event {ticket:work.ticket,result:Ok(Reply::DeviceLoginFingerprint(phrase))});
                            }, |stage| {
                                notify(Event {ticket:work.ticket,result:Ok(Reply::LoginProgress(stage))});
                            }).await.map(Reply::Login),
                            Request::TwoFactor(request) => service.submit_two_factor_with_progress(request, |stage| {
                                notify(Event {ticket:work.ticket,result:Ok(Reply::LoginProgress(stage))});
                            }).await.map(Reply::Login),
                            request => execute(&mut service, request).await,
                        }
                    };
                    let result = if let Some(timeout) = timeout {
                        tokio::select! { biased;
                            _ = closed.changed() => break,
                            result = tokio::time::timeout(timeout, operation) => result.ok(),
                        }
                    } else {
                        tokio::select! { biased;
                            _ = closed.changed() => break,
                            result = operation => Some(result),
                        }
                    };
                    match result {
                        Some(result) => {
                            match &result {
                                Ok(Reply::Totp(code)) => {
                                    code_expiry = Some(code_expiry.map_or(code.expires_at, |e| e.min(code.expires_at)));
                                }
                                Ok(Reply::TotpBatch(codes)) => {
                                    for (_, code) in codes {
                                        code_expiry = Some(code_expiry.map_or(code.expires_at, |e| e.min(code.expires_at)));
                                    }
                                }
                                _ => {}
                            }
                            if result.as_ref().is_ok_and(authenticated_reply) {
                                restart_notifications(&service, &mut notifications);
                            }
                            notify(Event { ticket: work.ticket, result });
                        },
                        None => {
                            cancel_background(&mut background).await;
                            notifications=None;
                            service.lock();
                            stop_agent(&access, &mut agent, &mut broker, &notify);
                            notify(Event { ticket: work.ticket, result: Err("The request timed out. Connect to your account again.".into()) });
                            notify(Event { ticket: 0, result: Ok(Reply::Locked) });
                        }
                    }
                }
                cancel_background(&mut background).await;
                drop(notifications);
                stop_agent(&access, &mut agent, &mut broker, &notify);
                service.lock();
            });
        });
        Self {
            tx,
            rx,
            close,
            wake,
            browser_stop,
            agent_gate,
            activity,
        }
    }
    pub fn note_activity(&self) {
        self.activity
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn send(&self, ticket: u64, request: Request) -> Result<(), SendError> {
        if matches!(
            &request,
            Request::Browser(None)
                | Request::Login { .. }
                | Request::Reconnect { .. }
                | Request::TwoFactor(_)
                | Request::LoginWithDevice(_)
                | Request::UnlockBiometric(_)
                | Request::UnlockPin { .. }
                | Request::ForgetAccount(_)
        ) {
            self.browser_stop.send_replace(());
        }
        if matches!(&request, Request::SshAgent(false)) {
            self.agent_gate.revoke();
        }
        self.tx
            .try_send(Work { ticket, request })
            .map_err(|_| SendError::Unavailable)
    }
    pub fn try_recv(&self) -> Option<Event> {
        self.rx.try_recv().ok()
    }
    pub fn set_wake(&self, wake: Wake) {
        if let Ok(mut slot) = self.wake.lock() {
            *slot = Some(wake);
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.browser_stop.send_replace(());
        self.agent_gate.set(u64::MAX, false);
        let _ = self.close.send(true);
    }
}
impl Request {
    fn reprompt_items(&self) -> Option<Vec<&str>> {
        match self {
            Self::Details(id)
            | Self::CheckExposure(id)
            | Self::Reveal(id)
            | Self::RevealCardNumber(id)
            | Self::RevealCustomField { id, .. }
            | Self::PasswordHistory(id)
            | Self::Totp(id)
            | Self::Edit(id)
            | Self::CopyField { id, .. }
            | Self::DownloadAttachment { id, .. }
            | Self::UploadAttachment { id, .. }
            | Self::DeleteAttachment { id, .. }
            | Self::Save { id: Some(id), .. }
            | Self::Action { id, .. } => Some(vec![id]),
            Self::BatchAction { ids, .. } | Self::MoveToFolder { ids, .. } => {
                Some(ids.iter().map(String::as_str).collect())
            }
            _ => None,
        }
    }
}

async fn execute(service: &mut VaultService, request: Request) -> Result<Reply, String> {
    if let Request::ConfirmItem {
        operation,
        password,
    } = request
    {
        let ids = operation
            .reprompt_items()
            .ok_or("This operation does not support item confirmation.")?;
        if let Err(message) = service.verify_master_password(&password).await {
            return Ok(Reply::RepromptRequired {
                operation,
                message: Some(message),
            });
        }
        drop(password);
        service.reprompt_items = ids.into_iter().map(str::to_owned).collect();
        let reply = execute_inner(service, *operation).await;
        service.reprompt_items.clear();
        return reply;
    }
    if let Some(ids) = request.reprompt_items()
        && service.requires_reprompt(&ids).await
    {
        return Ok(Reply::RepromptRequired {
            operation: Box::new(request),
            message: None,
        });
    }
    execute_inner(service, request).await
}

async fn execute_inner(service: &mut VaultService, request: Request) -> Result<Reply, String> {
    Ok(match request {
        Request::ConfigureSecurity(settings) => {
            let settings = settings.validated();
            service.configure_security(settings);
            Reply::SecurityConfigured(settings)
        }
        Request::Reconnect { config, password } => {
            service.bypass_cache_once = true;
            Reply::Login(service.login(config, password).await?)
        }
        Request::Login { config, password } => {
            if config.email.trim().is_empty() || password.is_empty() {
                return Err("Enter your email and master password.".into());
            }
            Reply::Login(service.login(config, password).await?)
        }
        Request::TwoFactor(input) => Reply::Login(service.submit_two_factor(input).await?),
        Request::LoginWithDevice(_) => unreachable!("handled by the worker"),
        Request::UnlockPin { config, pin } => Reply::Login(service.unlock_pin(config, pin).await?),
        Request::AuthorizePin(password) => {
            Reply::PinAuthorized(service.authorize_pin(password).await?)
        }
        Request::ConfigurePin(credentials) => {
            let enabled = credentials.is_some();
            service.configure_pin(credentials).await?;
            Reply::PinConfigured(enabled)
        }
        Request::UnlockBiometric(config) => Reply::Login(service.unlock_biometric(config).await?),
        Request::ConfigureBiometric { password } => {
            let enabled = password.is_some();
            service.configure_biometric(password).await?;
            Reply::BiometricConfigured(enabled)
        }
        Request::SendEmail => {
            service.send_two_factor_email().await?;
            Reply::EmailSent
        }
        Request::Browser(_)
        | Request::BrowserDecision(..)
        | Request::SshAgent(_)
        | Request::SshDecision { .. }
        | Request::ClearSshHistory
        | Request::ConfirmItem { .. } => {
            return Err("This command must be handled by the account actor.".into());
        }
        Request::Sync => Reply::Snapshot(service.refresh().await?),
        Request::BackgroundSync => match service.refresh().await {
            Ok(snapshot) => Reply::BackgroundSnapshot(snapshot),
            Err(error) => Reply::BackgroundSyncFailed(error),
        },
        Request::PendingAuthRequests => Reply::AuthRequests(service.pending_auth_requests().await?),
        Request::AnswerAuthRequest { id, approve } => {
            service.answer_auth_request(&id, approve).await?;
            Reply::AuthRequestAnswered {
                id,
                approved: approve,
            }
        }
        Request::ForgetAccount(id) => {
            if let Some(root) = cache::directory() {
                cache::forget(&root, &id)?;
                service.pins.remove(&id);
                Reply::SavedAccounts(cache::accounts(&root)?)
            } else {
                return Err("Account data directory is unavailable".into());
            }
        }
        Request::ForwardAlias(provider, token) => {
            Reply::Forwarded(provider, generator::forward(provider, token).await?)
        }
        Request::Search(query) => Reply::SearchResults {
            ids: service.search(&query).await?,
            query,
        },
        Request::Details(id) => Reply::Details(Box::new(service.details(&id).await?)),
        Request::PasswordHistory(id) => Reply::PasswordHistory {
            entries: service.password_history(&id).await?,
            id,
        },
        Request::Reveal(id) => Reply::Revealed(service.reveal_password(&id).await?),
        Request::RevealCustomField { id, index } => Reply::CustomFieldRevealed {
            value: service.reveal_custom_field(&id, index).await?,
            id,
            index,
        },
        Request::RevealCardNumber(id) => Reply::CardNumberRevealed {
            number: service.reveal_card_number(&id).await?,
            id,
        },
        Request::Totp(id) => Reply::Totp(service.totp_code(&id).await?),
        Request::TotpBatch(ids) => Reply::TotpBatch(service.totp_codes(&ids).await?),
        Request::CopyField { id, field } => {
            service.copy_field(&id, &field).await?;
            Reply::Copied
        }
        Request::Send(action) => service.send_action(action).await?,
        Request::CheckExposure(id) => Reply::Exposure {
            count: service.check_exposure(&id).await?,
            id,
        },
        Request::VaultHealth => Reply::VaultHealth(service.vault_health().await?),
        Request::CopyText(text) => {
            service.copy_text(text).await?;
            Reply::Copied
        }
        Request::Edit(id) => Reply::Edit(service.edit_data(&id).await?),
        Request::Save { id, patch } => {
            Reply::Mutation(service.save_item(id.as_deref(), patch).await?)
        }
        Request::ConfirmPlaintextExport(password) => {
            Reply::PlaintextExportAuthorized(service.authorize_plaintext_export(password).await?)
        }
        Request::ExportVault {
            path,
            authorization,
        } => Reply::Transfer(service.export_file(&path, authorization).await?),
        Request::ImportKdbx {
            path,
            password,
            key_file,
        } => Reply::Transfer(
            service
                .import_kdbx_file(&path, password, key_file.as_deref())
                .await?,
        ),
        Request::ImportBackup { path, password } => {
            Reply::Transfer(service.import_backup_file(&path, password).await?)
        }
        Request::DownloadAttachment {
            id,
            attachment,
            path,
        } => Reply::Transfer(service.download_attachment(&id, &attachment, &path).await?),
        Request::UploadAttachment { id, path } => {
            Reply::Transfer(service.upload_attachment(&id, &path).await?)
        }
        Request::DeleteAttachment { id, attachment } => {
            Reply::Transfer(service.delete_attachment(&id, &attachment).await?)
        }
        Request::MoveToFolder { ids, folder_id } => {
            Reply::BatchMutation(service.move_to_folder(ids, folder_id.as_deref()).await?)
        }
        Request::BatchAction { ids, action } => {
            Reply::BatchMutation(service.batch_action(ids, &action).await?)
        }
        Request::Action { id, action } => Reply::Mutation(service.item_action(&id, &action).await?),
        Request::Folder { id, name, delete } => {
            Reply::Mutation(service.folder_action(id.as_deref(), &name, delete).await?)
        }
    })
}

fn observe_activity(
    service: &mut VaultService,
    activity: &std::sync::atomic::AtomicBool,
    gate: &ssh_agent::Gate,
    agent: &mut Option<ssh_agent::RunningAgent>,
    broker: &mut ssh_agent::Broker,
    code_expiry: &mut Option<i64>,
    notify: &impl Fn(Event),
) {
    service.discard_expired_reauth();
    if activity.swap(false, std::sync::atomic::Ordering::Relaxed) && service.note_activity() {
        stop_agent(gate, agent, broker, notify);
        *code_expiry = None;
        notify(Event {
            ticket: 0,
            result: Ok(Reply::Locked),
        });
    }
}

fn stop_agent(
    gate: &ssh_agent::Gate,
    agent: &mut Option<ssh_agent::RunningAgent>,
    broker: &mut ssh_agent::Broker,
    notify: &impl Fn(Event),
) {
    gate.revoke();
    let active = agent.take().is_some();
    for record in broker.clear() {
        notify(Event {
            ticket: 0,
            result: Ok(Reply::SshClosed(record.id)),
        });
        notify(Event {
            ticket: 0,
            result: Ok(Reply::SshAccess(record)),
        });
    }
    if active {
        notify(Event {
            ticket: 0,
            result: Ok(Reply::SshStatus(None)),
        });
    }
}

#[cfg(test)]
mod timeout_tests {
    use super::*;

    fn login_request() -> LoginRequest {
        LoginRequest {
            region: "us".into(),
            server_url: None,
            server_config: None,
            email: "test@example.com".into(),
        }
    }

    #[test]
    fn login_flows_do_not_have_a_total_wall_clock_timeout() {
        assert!(
            operation_timeout(&Request::Login {
                config: login_request(),
                password: Zeroizing::new("secret".into()),
            })
            .is_none()
        );
        assert!(
            operation_timeout(&Request::Reconnect {
                config: login_request(),
                password: Zeroizing::new("secret".into()),
            })
            .is_none()
        );
        assert!(
            operation_timeout(&Request::TwoFactor(TwoFactorSubmitRequest {
                provider: "authenticator".into(),
                token: Zeroizing::new("000000".into()),
            }))
            .is_none()
        );
        assert_eq!(
            operation_timeout(&Request::Sync),
            Some(Duration::from_secs(90))
        );
    }
}
