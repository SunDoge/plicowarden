use crate::{appearance::Appearance, generator};
use plico::TextBuffer;
use plicowarden_sdk::{Reply, Request, service::*};
use std::collections::{BTreeMap, HashMap, VecDeque};
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub user: String,
    pub site: String,
    pub icon_url: Option<String>,
    pub icon: Option<plico::ImageAsset>,
    pub mark: String,
    pub color: u32,
    pub favorite: bool,
    pub kind: String,
    pub folder: Option<String>,
    pub deleted: bool,
    pub archived: bool,
    pub has_totp: bool,
    pub has_passkey: bool,
    pub organization: Option<VaultScope>,
}
// Keep the fallback tile stable across syncs and renames, without retaining a hostname.
fn item_color(id: &str) -> u32 {
    const COLORS: [u32; 10] = [
        0x2671c9, 0x188269, 0xb65a1a, 0x8450ba, 0x56617b, 0xc53a61, 0x4c61c3, 0x157c94, 0x94651c,
        0x55555c,
    ];
    COLORS[business_key(id) as usize % COLORS.len()]
}

pub fn demo_items() -> Vec<Item> {
    [
        (
            "airbnb",
            "Airbnb",
            "hello@example.com",
            "airbnb.com",
            "A",
            0xd63960,
            true,
            "login",
        ),
        (
            "alarm",
            "Alarm system code",
            "Home",
            "",
            "A",
            0xce6a0e,
            false,
            "note",
        ),
        (
            "identity",
            "Demo User",
            "Personal identity",
            "",
            "A",
            0x8057bf,
            false,
            "identity",
        ),
        (
            "aliexpress",
            "AliExpress",
            "hello@example.com",
            "aliexpress.com",
            "Ali",
            0xd84a20,
            false,
            "login",
        ),
        (
            "amazon",
            "Amazon",
            "hello@example.com",
            "amazon.com",
            "a",
            0xb76410,
            true,
            "login",
        ),
        (
            "amex",
            "American Express",
            "demo-card",
            "americanexpress.com",
            "AM",
            0x2462a1,
            false,
            "card",
        ),
        (
            "apple",
            "Apple account",
            "hello@example.com",
            "apple.com",
            "A",
            0x353844,
            false,
            "login",
        ),
        (
            "figma",
            "Figma",
            "hello@example.com",
            "figma.com",
            "F",
            0x9250c5,
            false,
            "login",
        ),
        (
            "github",
            "GitHub",
            "demo",
            "github.com",
            "G",
            0x393a42,
            true,
            "login",
        ),
        (
            "linear",
            "Linear",
            "hello@example.com",
            "linear.app",
            "L",
            0x6761d9,
            true,
            "login",
        ),
        (
            "notion",
            "Notion",
            "hello@example.com",
            "notion.so",
            "N",
            0x47484d,
            false,
            "login",
        ),
        (
            "ssh",
            "Studio workstation",
            "demo@studio",
            "",
            ">_",
            0x4c7769,
            false,
            "ssh-key",
        ),
    ]
    .into_iter()
    .map(|(id, name, user, site, mark, color, favorite, kind)| Item {
        id: id.into(),
        name: name.into(),
        user: user.into(),
        site: site.into(),
        icon_url: (kind == "login" && !site.is_empty())
            .then(|| format!("https://icons.bitwarden.net/{site}/icon.png")),
        icon: None,
        mark: mark.into(),
        color,
        favorite,
        kind: kind.into(),
        folder: None,
        deleted: false,
        archived: false,
        has_totp: matches!(id, "github" | "amazon" | "airbnb" | "linear" | "figma"),
        organization: None,
        has_passkey: id == "github",
    })
    .collect()
}
pub enum HostCommand {
    ScanQr {
        clipboard: bool,
        send: std::sync::mpsc::Sender<Option<plicowarden_sdk::qr::Scan>>,
    },
    FlightRecorder(crate::logging::Action),
    CopyError(String),
    Transfer(crate::transfer::TransferIntent),
    Window(plico_renderer::WindowCommand),
    SshDecision {
        id: u64,
        allow: bool,
    },
    Account {
        ticket: u64,
        request: Box<Request>,
    },
    Disconnect,
    SaveAppearance(Appearance),
    SaveSecurity(crate::security::SecuritySettings),
}
/// Settings › SSH agent view, matching the order of the segmented control.
pub const SSH_PERMISSIONS: usize = 0;
pub const SSH_HISTORY: usize = 1;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SshHistoryFilter {
    All,
    Allowed,
    NotAllowed,
}
impl SshHistoryFilter {
    pub fn includes(self, outcome: plicowarden_sdk::ssh_agent::Outcome) -> bool {
        use plicowarden_sdk::ssh_agent::Outcome;
        let refused = matches!(
            outcome,
            Outcome::Denied | Outcome::TimedOut | Outcome::Locked | Outcome::Failed
        );
        match self {
            Self::All => true,
            Self::Allowed => !refused,
            Self::NotAllowed => refused,
        }
    }
}
pub struct Editor {
    pub id: Option<String>,
    pub kind: String,
    pub revision: Option<String>,
    pub fields: BTreeMap<String, TextBuffer>,
    pub(crate) password_visible: bool,
    pub(crate) qr: Option<std::sync::mpsc::Receiver<Option<plicowarden_sdk::qr::Scan>>>,
    pub(crate) scan_clipboard: Option<bool>,
    pub original: BTreeMap<String, Zeroizing<String>>,
    pub favorite: bool,
    pub reprompt: bool,
    pub folder: String,
    pub custom: Vec<plicowarden_sdk::FieldView>,
    pub custom_keys: Vec<u64>,
    pub(crate) visible_custom_key: Option<u64>,
    pub custom_buffers: BTreeMap<u64, TextBuffer>,
    pub next_custom_key: u64,
}
impl Editor {
    pub fn new() -> Self {
        Self {
            id: None,
            kind: "login".into(),
            revision: None,
            fields: BTreeMap::new(),
            password_visible: false,
            qr: None,
            scan_clipboard: None,
            original: BTreeMap::new(),
            favorite: false,
            reprompt: false,
            folder: String::new(),
            custom: Vec::new(),
            custom_keys: Vec::new(),
            visible_custom_key: None,
            custom_buffers: BTreeMap::new(),
            next_custom_key: 1,
        }
    }
    pub fn buffer(&mut self, key: &str, secret: bool, multiline: bool) -> TextBuffer {
        self.fields
            .entry(key.into())
            .or_insert_with(|| {
                if multiline {
                    TextBuffer::multiline()
                } else if secret {
                    TextBuffer::secret()
                } else {
                    TextBuffer::new()
                }
            })
            .clone()
    }
    pub fn from_edit(edit: EditData) -> Self {
        let mut result = Self::new();
        result.id = Some(edit.id);
        result.kind = edit.kind.into();
        result.revision = Some(edit.revision);
        result.favorite = edit.favorite;
        result.reprompt = edit.reprompt;
        result.folder = edit.folder_id.unwrap_or_default();
        result.custom = edit.custom_fields;
        result.custom_keys = (1..=result.custom.len() as u64).collect();
        result.next_custom_key = result.custom.len() as u64 + 1;
        for (key, value) in edit.fields {
            let secret = secret_field(&key);
            let buffer = result.buffer(&key, secret, multiline_field(&key));
            buffer.set(Zeroizing::new(value.clone()));
            result.original.insert(key, Zeroizing::new(value));
        }
        result
    }
    pub fn patch(&self) -> ItemPatch {
        let fields = self
            .fields
            .iter()
            .filter_map(|(key, buffer)| {
                let changed = buffer.with_value(|value| {
                    self.original
                        .get(key)
                        .map_or(!value.is_empty(), |old| old.as_str() != value)
                });
                (self.id.is_none() || changed).then(|| {
                    (
                        key.clone(),
                        buffer.with_value(|value| Zeroizing::new(value.into())),
                    )
                })
            })
            .collect();
        ItemPatch {
            kind: Some(self.kind.clone()),
            fields,
            favorite: Some(self.favorite),
            reprompt: Some(self.reprompt),
            folder_id: Some(self.folder.clone()),
            custom_fields: Some(self.custom.clone()),
            expected_revision: self.revision.clone(),
        }
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        for buffer in self.fields.values().chain(self.custom_buffers.values()) {
            buffer.clear();
        }
        for field in &mut self.custom {
            if let Some(value) = &mut field.value {
                use zeroize::Zeroize;
                value.zeroize();
            }
        }
    }
}
pub fn secret_field(key: &str) -> bool {
    matches!(
        key,
        "password"
            | "totp"
            | "code"
            | "number"
            | "ssn"
            | "passportNumber"
            | "licenseNumber"
            | "privateKey"
    )
}
pub fn multiline_field(key: &str) -> bool {
    matches!(key, "notes" | "uris" | "publicKey" | "privateKey")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    Error,
    SessionExpired,
    LoginRequest,
}
#[derive(Clone)]
pub struct AppNotification {
    pub id: u64,
    pub kind: NotificationKind,
    pub title: String,
    pub detail: String,
    pub at: i64,
    pub read: bool,
    pub approval_id: Option<u64>,
}
/// Pages that replace one another. Settings, the command palette and approval
/// dialogs stay modal state above the current page. List filters stay on the vault.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, plico::Route)]
pub enum Page {
    #[default]
    #[route(id = "vault", label = "Vault")]
    Vault,
    #[route(id = "health", label = "Vault health")]
    Health,
    #[route(id = "send", label = "Send")]
    Send,
    #[route(id = "generator", label = "Generator")]
    Generator,
    #[route(id = "codes", label = "One-time Codes")]
    Totp,
    #[route(id = "login", label = "Log in")]
    Login,
}
mod notifications;
pub use notifications::NotificationCenter;
mod state;
pub use state::*;

pub struct Warden {
    pub login: LoginState,
    pub settings: SettingsState,
    pub session: VaultSession,
    pub ascending: bool,
    pub sort_by_type: bool,
    pub sidebar: bool,
    pub custom_titlebar: bool,
    pub(crate) window_active: bool,
    pub(crate) pins: plicowarden_sdk::PinSessions,
    pub router: plico::Router<Page>,
    pub appearance: Appearance,
    pub generator: GeneratorSettings,
    pub(crate) system_dark: bool,
    pub zoom: plico_desktop::ZoomController,
    pub notice: String,
    pub error: String,
    pub saved_accounts: Vec<plicowarden_sdk::cache::SavedAccount>,
    pub accounts_modal_open: bool,
    pub frame_time: plico::FrameTime,
    pub busy: bool,
    pub(crate) sections: crate::vault_schema::Sections,
    pub notifications: NotificationCenter,
    pub commands: Vec<HostCommand>,
    pub pending: Option<u64>,
    ticket: u64,
    pub(crate) save_in_flight: bool,
}
impl Default for Warden {
    fn default() -> Self {
        Self {
            login: Default::default(),
            settings: Default::default(),
            session: VaultSession {
                items: demo_items(),
                selected: "github".into(),
                ..Default::default()
            },
            ascending: true,
            sort_by_type: false,
            sidebar: true,
            custom_titlebar: Appearance::default().custom_titlebar,
            window_active: true,
            pins: Default::default(),
            router: plico::Router::new(Page::Vault),
            appearance: Appearance::default(),
            generator: Default::default(),
            system_dark: false,
            zoom: Appearance::default().zoom_controller(),
            notice: String::new(),
            error: String::new(),
            saved_accounts: Vec::new(),
            accounts_modal_open: false,
            frame_time: Default::default(),
            busy: false,
            sections: crate::vault_schema::Sections {
                vaults: true,
                items: true,
                folders: true,
                tools: true,
            },
            notifications: Default::default(),
            commands: Vec::new(),
            pending: None,
            ticket: 0,
            save_in_flight: false,
        }
    }
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "login" => 0,
        "card" => 1,
        "identity" => 2,
        "note" => 3,
        "ssh-key" => 4,
        "bank-account" => 5,
        "passport" => 6,
        "drivers-license" => 7,
        _ => 8,
    }
}
fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}
fn is_unauthorized(error: &str) -> bool {
    let error = error.to_ascii_lowercase();
    error.contains("401")
        || error.contains("unauthorized")
        || error.contains("invalid_grant")
        || error.contains("token has expired")
}
/// A folder's normalized path: trims each `/`-separated segment and joins it
/// back, so tree rows and item folders compare consistently.
pub fn folder_path(name: &str) -> String {
    name.split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}
impl Warden {
    pub fn visible(&self) -> Vec<Item> {
        self.sorted_indices()
            .into_iter()
            .map(|i| self.session.items[i].clone())
            .collect()
    }

    pub(crate) fn matching_indices(&self) -> impl Iterator<Item = usize> + '_ {
        let query = VaultQuery::parse(&self.session.search.query);
        self.session
            .items
            .iter()
            .enumerate()
            .filter(move |(_, i)| {
                (if self.session.filter == "Trash" {
                    i.deleted
                } else {
                    !i.deleted
                }) && (if self.session.filter == "Archive" {
                    i.archived
                } else {
                    self.session.filter == "Trash" || !i.archived
                }) && (!self.session.filter.starts_with("folder:")
                    || i.folder.as_deref() == Some(&self.session.filter[7..]))
                    && (!self.session.filter.starts_with("path:")
                        || i.folder.as_deref().is_some_and(|id| {
                            self.session
                                .folders
                                .iter()
                                .find(|folder| folder.id == id)
                                .is_some_and(|folder| {
                                    let path = folder_path(&folder.name);
                                    let selected = &self.session.filter[5..];
                                    path == selected || path.starts_with(&format!("{selected}/"))
                                })
                        }))
                    && match self.session.filter.as_str() {
                        "No folder" => i.folder.is_none(),
                        "Favorites" => i.favorite,
                        "Logins" => i.kind == "login",
                        "Cards" => i.kind == "card",
                        "Identities" => i.kind == "identity",
                        "Secure Notes" => i.kind == "note",
                        "Bank accounts" => i.kind == "bank-account",
                        "Passports" => i.kind == "passport",
                        "Driver’s licenses" => i.kind == "drivers-license",
                        "SSH Keys" => i.kind == "ssh-key",
                        "One-time Codes" => i.has_totp,
                        "Passkeys" => i.has_passkey,
                        _ => true,
                    }
                    && i.in_scope(&self.session.filter)
                    && query.matches_filters(i, &self.session.folders)
                    && if query.text.is_empty() {
                        true
                    } else if self.session.authenticated
                        && self.session.search.submitted == self.session.search.query
                        && self.session.search.ticket.is_none()
                    {
                        self.session
                            .search
                            .matches
                            .as_ref()
                            .map_or_else(|| query.matches_summary(i), |ids| ids.contains(&i.id))
                    } else if self.session.authenticated && self.session.search.ticket.is_some() {
                        self.session
                            .search
                            .matches
                            .as_ref()
                            .is_none_or(|ids| ids.contains(&i.id))
                    } else {
                        query.matches_summary(i)
                    }
            })
            .map(|(i, _)| i)
    }

    pub(crate) fn sorted_indices(&self) -> Vec<usize> {
        let mut result: Vec<_> = self.matching_indices().collect();
        result.sort_by_cached_key(|&i| {
            let item = &self.session.items[i];
            let rank = if self.sort_by_type {
                kind_rank(&item.kind)
            } else {
                0
            };
            (rank, item.name.to_lowercase())
        });
        if !self.ascending {
            result.reverse();
        }
        result
    }
    pub fn open_move_dialog(&mut self, ids: Vec<String>) {
        if !self.session.authenticated
            || self.busy
            || self.session.editor.is_some()
            || ids.is_empty()
        {
            return;
        }
        let mut unique = std::collections::BTreeSet::new();
        if ids.len() > 500
            || ids.iter().any(|id| {
                !unique.insert(id.clone())
                    || !self
                        .session
                        .items
                        .iter()
                        .any(|item| &item.id == id && !item.deleted)
            })
        {
            return;
        }
        let folders: std::collections::BTreeSet<_> = ids
            .iter()
            .map(|id| {
                self.session
                    .items
                    .iter()
                    .find(|item| &item.id == id)
                    .and_then(|item| item.folder.clone())
            })
            .collect();
        self.session.move_folder = if folders.len() == 1 {
            folders.into_iter().next().flatten().unwrap_or_default()
        } else {
            String::new()
        };
        self.error.clear();
        self.session.move_ids = ids;
        self.session.move_modal_open = true;
    }
    pub fn move_items(&mut self) {
        if !self.session.authenticated
            || self.busy
            || !self.session.move_modal_open
            || self.session.move_ids.is_empty()
        {
            return;
        }
        if !self.session.move_folder.is_empty()
            && !self
                .session
                .folders
                .iter()
                .any(|folder| folder.id == self.session.move_folder)
        {
            self.error = "The destination folder no longer exists. Sync and choose again.".into();
            return;
        }
        let ids = std::mem::take(&mut self.session.move_ids);
        let folder_id =
            (!self.session.move_folder.is_empty()).then(|| self.session.move_folder.clone());
        self.session.move_modal_open = false;
        self.request(Request::MoveToFolder { ids, folder_id });
    }
    pub fn apply_bulk_action(&mut self, action: &str) {
        if !self.session.authenticated || self.busy || self.session.bulk.selected.is_empty() {
            return;
        }
        self.request(Request::BatchAction {
            ids: self.session.bulk.selected.iter().cloned().collect(),
            action: action.into(),
        });
    }
    pub(crate) fn start_vault_sync(&mut self) -> bool {
        if !self.session.authenticated || self.busy || self.session.editor.is_some() {
            return false;
        }
        self.notifications.open = false;
        self.session.sync_progress_open = true;
        self.request(Request::Sync);
        true
    }

    pub fn request(&mut self, request: Request) {
        if self.busy {
            return;
        }
        let copy_link = match &request {
            Request::Send(sends::Action::CopyLink(id)) => Some(*id),
            _ => None,
        };
        if copy_link.is_some_and(|id| {
            !self.session.authenticated
                || self
                    .session
                    .sends
                    .copy_ticket
                    .is_some_and(|(_, pending)| pending == id)
        }) {
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        if copy_link.is_some() || matches!(&request, Request::Details(_)) {
            // Neither operation owns the foreground ticket or disables the page.
            if let Some(id) = copy_link {
                self.session.sends.copy_ticket = Some((self.ticket, id));
            } else {
                self.session.refresh_detail_on_return = false;
                self.session.detail_ticket = Some(self.ticket);
                self.session.detail_loading_started_at = Some(self.frame_time.now);
            }
            self.commands.push(HostCommand::Account {
                ticket: self.ticket,
                request: Box::new(request),
            });
            return;
        }
        self.pending = Some(self.ticket);
        self.busy = !matches!(&request, Request::Totp(_));
        self.login.awaiting_biometric = matches!(
            &request,
            Request::UnlockBiometric(_) | Request::ConfigureBiometric { password: Some(_) }
        );
        let local_unlock = matches!(
            &request,
            Request::UnlockBiometric(_) | Request::UnlockPin { .. }
        ) || (matches!(&request, Request::Login { .. })
            && self.has_cached_account());
        self.login.stage = if local_unlock {
            Some(plicowarden_sdk::service::LoginStage::UnlockingCache)
        } else {
            matches!(
                &request,
                Request::Login { .. } | Request::Reconnect { .. } | Request::TwoFactor(_)
            )
            .then_some(plicowarden_sdk::service::LoginStage::Authenticating)
        };
        if matches!(&request, Request::Sync) {
            self.login.progress.begin_sync();
        } else if local_unlock
            || matches!(&request, Request::Login { .. } | Request::Reconnect { .. })
        {
            self.login.progress.begin(local_unlock);
        } else if matches!(&request, Request::TwoFactor(_)) {
            self.login
                .progress
                .activate(plicowarden_sdk::service::LoginStage::Authenticating);
        }
        self.error.clear();
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(request),
        });
    }
    pub fn apply_deferred_snapshot(&mut self) {
        if self.session.authenticated
            && self.pending.is_none()
            && !self.session.item_confirmation.dialog
            && self.session.editor.is_none()
            && !self.busy
            && let Some(snapshot) = self.session.deferred_snapshot.take()
        {
            self.snapshot(*snapshot);
            self.notice = "Vault is up to date.".into();
        }
    }
    pub fn update_local_search(&mut self) {
        if !self.session.authenticated
            || self.busy
            || self.session.search.submitted == self.session.search.query
        {
            return;
        }
        self.session.search.submitted = self.session.search.query.clone();
        let text = VaultQuery::parse(&self.session.search.query).text;
        if text.is_empty() {
            self.session.search.matches = None;
            self.session.search.ticket = None;
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.session.search.ticket = Some(self.ticket);
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(Request::Search(text)),
        });
    }
    pub fn select(&mut self, id: &str) {
        self.session.reveal_list_selection = true;
        if self.session.selected == id
            && (!self.session.authenticated
                || self.session.details.is_some()
                || self.session.detail_ticket.is_some())
        {
            return;
        }
        self.session.selected = id.into();
        if self.session.item_confirmation.revealed_item.is_some() {
            self.session.details = None;
        }
        self.session.item_confirmation = Default::default();
        // A cache hit swaps immediately; on a first visit the previous complete
        // pane stays mounted until the new details arrive, rather than flashing
        // a structurally different skeleton tree for one or two frames.
        if let Some(details) = self.session.detail_cache.get(id).cloned() {
            self.session.details = Some(details);
        }
        self.session.revealed = Default::default();
        self.session.totp = Default::default();
        self.notice.clear();
        if self.session.authenticated {
            self.request(Request::Details(id.into()));
        }
    }
    /// Move the list selection by one row; returns false for an empty list.
    pub fn move_selection(&mut self, delta: i32) -> bool {
        let items = self.visible();
        if items.is_empty() {
            return false;
        }
        let current = items
            .iter()
            .position(|item| item.id == self.session.selected)
            .map(|index| index as i32)
            .unwrap_or(if delta > 0 { -1 } else { items.len() as i32 });
        let next = (current + delta).clamp(0, items.len() as i32 - 1) as usize;
        let id = items[next].id.clone();
        self.select(&id);
        self.session.reveal_list_selection = true;
        true
    }
    pub fn clear_search(&mut self) {
        self.session.search.query.clear();
        self.session.search.submitted.clear();
        self.session.search.ticket = None;
        self.session.search.matches = None;
    }
    pub fn set_filter(&mut self, filter: &str) {
        if !self.router.show(Page::Vault) && !self.router.show(Page::Login) {
            self.router.go(Page::Vault);
        }
        self.session.compact_sidebar = false;
        self.session.compact_detail = false;
        self.session.bulk.selected.clear();
        self.session.filter = filter.into();
        self.session.revealed = Default::default();
    }
    pub fn open_login(&mut self) {
        self.login.lock_screen = false;
        self.router.go(Page::Login);
    }
    /// Show the vault, recording the previous page so Back can return to it.
    pub fn show_vault(&mut self) {
        if !self.router.show(Page::Vault) {
            self.router.go(Page::Vault);
        }
    }
    /// Request a live TOTP code for a specific item without disturbing
    /// `self.pending` or blocking the UI, so the One-time Codes page can load
    /// all codes concurrently.
    pub fn request_totp_for(&mut self, id: String) {
        if !self.session.authenticated || self.busy || id.is_empty() {
            return;
        }
        if self
            .session
            .totp
            .tickets
            .values()
            .any(|pending_id| pending_id == &id)
        {
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.session.totp.tickets.insert(self.ticket, id.clone());
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(Request::Totp(id)),
        });
    }
    pub fn refresh_all_totp(&mut self) {
        if !self.session.authenticated || self.busy || self.session.totp.batch_ticket.is_some() {
            return;
        }
        let ids: Vec<String> = self
            .session
            .items
            .iter()
            .filter(|item| {
                !item.deleted
                    && !item.archived
                    && item.has_totp
                    && !self.session.totp.codes.contains_key(&item.id)
            })
            .map(|item| item.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.session.totp.batch_ticket = Some(self.ticket);
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(Request::TotpBatch(ids)),
        });
    }
    pub fn open_totp(&mut self) {
        self.router.go(Page::Totp);
        self.session.compact_sidebar = false;
        self.session.compact_detail = false;
        self.session.bulk.selected.clear();
        self.session.bulk.mode = false;
        self.session.editor = None;
        self.session.revealed = Default::default();
        self.refresh_all_totp();
    }
    pub fn open_generator(&mut self) {
        self.open_tool(Page::Generator);
    }
    pub(crate) fn open_tool(&mut self, page: Page) {
        self.router.go(page);
        self.session.compact_sidebar = false;
        self.session.compact_detail = false;
        self.session.bulk.selected.clear();
        self.session.filter = "All Items".into();
        self.session.revealed = Default::default();
    }
    /// Login finished or was dismissed. Return to the page that opened it.
    pub fn close_login(&mut self) {
        if self.router.show(Page::Login) {
            if self.router.can_back() {
                self.router.back();
            } else {
                self.router.replace(Page::Vault);
            }
        }
    }
    pub fn lock(&mut self) {
        self.commands.clear();
        self.commands.push(HostCommand::Disconnect);
        self.pending = None;
        self.busy = false;
        self.session.reset();
        self.accounts_modal_open = false;
        self.notifications.on_lock();
        self.settings.on_lock();
        self.generator.options.address.clear();
        self.generator.options.tag.clear();
        self.generator.options.rules.clear();
        self.generator.options.use_rules = false;
        self.router.go(Page::Login);
        self.login.on_lock();
        self.login.password_step = self.has_cached_account();
        self.error.clear();
        self.notice = "Vault locked.".into();
    }
    pub fn validate_login_server(&mut self) -> bool {
        self.login.environment_error.clear();
        if self.login.region == "self-hosted" {
            let config = plicowarden_sdk::server::CustomServer {
                api: optional(&self.login.api_url),
                identity: optional(&self.login.identity_url),
                icons: optional(&self.login.icons_url),
                ..Default::default()
            };
            if let Err(error) = config.resolve(Some(&self.login.server)) {
                self.login.environment_error = error;
                self.login.environment_open = true;
                return false;
            }
        }
        true
    }
    pub fn submit_verification(&mut self) {
        if self.busy
            || self.login.otp.is_empty()
            || !self
                .login
                .factors
                .iter()
                .any(|p| factor_id(p.id) == self.login.factor && p.supported)
        {
            return;
        }
        self.request(Request::TwoFactor(
            plicowarden_sdk::service::TwoFactorSubmitRequest {
                provider: self.login.factor.clone(),
                token: self.login.otp.take(),
            },
        ));
    }
    pub fn continue_login(&mut self) {
        if self.busy {
            return;
        }
        let email = self.login.email.trim();
        if !email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty() && domain.contains('.') && !email.contains(char::is_whitespace)
        }) {
            self.error = "Enter a valid email address.".into();
            return;
        }
        if !self.validate_login_server() {
            return;
        }
        self.login.email = self.login.email.trim().to_owned();
        self.login.lock_screen = self.has_cached_account();
        self.login.persist_login_email = true;
        self.error.clear();
        self.notice.clear();
        self.login.environment_open = false;
        self.login.password_step = true;
        self.login.focus = true;
        self.login.show_password = false;
    }
    pub fn back_to_email(&mut self) {
        self.login.persist_login_email = true;
        if self.busy {
            return;
        }
        if !self.login.factors.is_empty() {
            self.commands.push(HostCommand::Disconnect);
        }
        self.login.lock_screen = false;
        self.login.progress = Default::default();
        self.session.sync_progress_open = false;
        self.session.compact_sidebar = false;
        self.session.compact_detail = false;
        self.login.factors.clear();
        self.login.password.clear();
        self.login.unlock_pin.clear();
        self.login.otp.clear();
        self.login.focus = true;
        self.login.password_step = false;
        self.login.show_password = false;
        self.error.clear();
        self.notice.clear();
    }
    pub fn choose_account(&mut self, account: &plicowarden_sdk::cache::SavedAccount) {
        self.lock();
        self.login.adding_account = false;
        self.login.email = account.config.email.clone();
        self.login.region = account.config.region.clone();
        self.login.server = account.config.server_url.clone().unwrap_or_default();
        let custom = account.config.server_config.clone().unwrap_or_default();
        self.login.api_url = custom.api.unwrap_or_default();
        self.login.identity_url = custom.identity.unwrap_or_default();
        self.login.icons_url = custom.icons.unwrap_or_default();
        self.login.password_step = true;
        self.notice = if self.pins.enabled(&account.id) {
            String::new()
        } else if account.biometric_unlock {
            format!(
                "Unlock the locally cached vault with {} or your master password.",
                plicowarden_sdk::biometric::NAME
            )
        } else {
            "Unlock the locally cached vault with your master password.".into()
        };
    }
    pub fn add_account(&mut self) {
        self.lock();
        self.login.lock_screen = false;
        self.login.adding_account = true;
        self.login.email.clear();
        self.login.password_step = false;
        self.notice = "Connect another account.".into();
    }
    pub fn account_configuration(&self) -> LoginRequest {
        LoginRequest {
            region: self.login.region.clone(),
            email: self.login.email.trim().into(),
            server_url: (self.login.region == "self-hosted").then(|| self.login.server.clone()),
            server_config: (self.login.region == "self-hosted").then(|| {
                plicowarden_sdk::server::CustomServer {
                    api: optional(&self.login.api_url),
                    identity: optional(&self.login.identity_url),
                    icons: optional(&self.login.icons_url),
                    ..Default::default()
                }
            }),
        }
    }
    pub fn has_cached_account(&self) -> bool {
        self.selected_cached_account().is_some()
    }
    pub(crate) fn selected_cached_account(&self) -> Option<&plicowarden_sdk::cache::SavedAccount> {
        let id = plicowarden_sdk::cache::account_id(&self.account_configuration()).ok()?;
        self.saved_accounts.iter().find(|account| account.id == id)
    }
    pub(crate) fn unlock_biometric(&mut self) {
        self.commands.push(HostCommand::Disconnect);
        self.login.password.clear();
        self.login.unlock_pin.clear();
        self.request(Request::UnlockBiometric(self.account_configuration()));
    }
    pub(crate) fn login_with_device(&mut self) {
        if self.busy || !self.login.password_step || !self.validate_login_server() {
            return;
        }
        self.commands.push(HostCommand::Disconnect);
        self.login.password.clear();
        self.login.factors.clear();
        self.notice.clear();
        self.login.progress = Default::default();
        self.login.device_login_phrase = Some(String::new());
        self.request(Request::LoginWithDevice(self.account_configuration()));
    }

    pub fn reconnect(&mut self) {
        self.start_login(true);
    }
    pub fn login(&mut self) {
        self.start_login(false);
    }
    fn start_login(&mut self, force_online: bool) {
        if self.busy {
            return;
        }
        if self.login.email.trim().is_empty() || self.login.password.is_empty() {
            self.error = "Enter your email and master password.".into();
            return;
        }
        self.commands.push(HostCommand::Disconnect);
        self.login.factors.clear();
        let config = self.account_configuration();
        let password = self
            .login
            .password
            .with_value(|value| Zeroizing::new(value.to_owned()));
        self.request(if force_online {
            Request::Reconnect { config, password }
        } else {
            Request::Login { config, password }
        });
    }
    pub fn snapshot(&mut self, snapshot: VaultSnapshot) {
        self.session.health = Default::default();
        self.login
            .progress
            .finish(snapshot.offline, snapshot.decrypt_failures);
        self.login.progress.visible = false;
        self.login.adding_account = false;
        self.session.deferred_snapshot = None;
        self.session.authenticated = true;
        self.notifications
            .entries
            .retain(|notification| notification.kind != NotificationKind::SessionExpired);
        self.session.offline = snapshot.offline;
        if !self.session.offline {
            self.session.last_sync_at = Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|elapsed| elapsed.as_secs() as i64)
                    .unwrap_or(0),
            );
        }
        if self.session.active_account_id != snapshot.account_id {
            // Signing history is vault-scoped public metadata; never carry it
            // into another account's session.
            self.session.ssh.history.clear();
            self.notifications.entries.clear();
        }
        self.session.active_account_id = snapshot.account_id;
        self.session.search.ticket = None;
        self.session.search.matches = None;
        self.session.search.submitted.clear();
        if let Some(warning) = snapshot.cache_warning {
            self.record_error(format!("Local vault cache could not be updated: {warning}"));
        } else if self.session.offline {
            self.notice = "Unlocked local cache. Synchronizing in the background…".into();
        }
        self.session.account_email = snapshot.email;
        self.session.folders = snapshot.folders;
        let mut organizations = BTreeMap::new();
        for org in snapshot
            .items
            .iter()
            .filter_map(|i| i.organization.as_ref())
        {
            let collections = organizations
                .entry((&org.name, &org.id))
                .or_insert_with(std::collections::BTreeSet::new);
            collections.extend(org.collections.iter().map(|(id, name)| (name, id)));
        }
        let scopes = &mut self.session.scopes;
        scopes.clear();
        if !organizations.is_empty() {
            scopes.push(("Personal vault".into(), "Personal vault".into(), 0));
            for ((name, id), collections) in organizations {
                scopes.push((format!("org:{id}"), name.clone(), 0));
                for (label, key) in collections {
                    scopes.push((format!("collection:{key}"), label.clone(), 1));
                }
            }
        }
        let scoped = self.session.filter == "Personal vault"
            || self.session.filter.starts_with("org:")
            || self.session.filter.starts_with("collection:");
        if scoped && !scopes.iter().any(|(key, _, _)| key == &self.session.filter) {
            self.session.filter = "All Items".into();
        }
        self.session.items = snapshot
            .items
            .into_iter()
            .map(|i| Item {
                mark: i
                    .name
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".into()),
                color: item_color(&i.id),
                id: i.id,
                name: i.name,
                user: i.subtitle,
                site: String::new(),
                icon_url: i.icon_url,
                icon: None,
                favorite: i.favorite,
                kind: i.kind.into(),
                folder: i.folder_id,
                deleted: i.deleted,
                archived: i.archived,
                has_totp: i.has_totp,
                has_passkey: i.has_passkey,
                organization: i.organization,
            })
            .collect();
        self.close_login();
        self.login.password.clear();
        self.login.unlock_pin.clear();
        self.login.otp.clear();
        self.login.factors.clear();
        // A surviving ID can still have different credentials or permissions.
        self.session.refresh_detail_on_return = !self.router.show(Page::Vault);
        self.session.detail_cache.clear();
        self.session.details = None;
        self.session.detail_ticket = None;
        self.session.item_confirmation = Default::default();
        self.session.revealed = Default::default();
        self.session.totp = Default::default();
        let visible = self.visible();
        if !visible.iter().any(|i| i.id == self.session.selected) {
            self.session.selected = visible.first().map(|i| i.id.clone()).unwrap_or_default();
        }
        if snapshot.decrypt_failures > 0 {
            self.error = format!(
                "{} items could not be decrypted. Sync again before editing.",
                snapshot.decrypt_failures
            );
        }
        if self.router.show(Page::Send) && !self.session.sends.loaded && !self.busy {
            self.request(Request::Send(sends::Action::List));
        } else if self.router.show(Page::Totp) {
            self.refresh_all_totp();
        } else if !self.session.selected.is_empty()
            && self.session.editor.is_none()
            && !self.router.show(Page::Send)
            && !self.router.show(Page::Health)
            && !self.router.show(Page::Generator)
        {
            self.request(Request::Details(self.session.selected.clone()));
        }
    }
    pub fn expire_session(&mut self) {
        let email = self.session.account_email.clone();
        self.lock();
        if !email.is_empty() {
            self.login.email = email;
        }
        self.login.password_step = false;
        self.login.lock_screen = false;
        self.notice = "Session expired. Sign in again.".into();
    }
    fn handle_unauthorized(&mut self) {
        self.notifications.push(
            NotificationKind::SessionExpired,
            "Session expired",
            "Sign in again to continue syncing this vault.",
            None,
        );
        self.login.lock_screen = false;
        self.notice = "Session expired. Sign in to sync.".into();
    }
    fn record_error(&mut self, message: String) {
        self.notifications
            .push(NotificationKind::Error, "Error", message, None);
    }
    pub fn apply(&mut self, event: plicowarden_sdk::Event) {
        if self.session.authenticated
            && let Err(error) = &event.result
            && is_unauthorized(error)
        {
            self.expire_session();
            return;
        }
        if self
            .session
            .sends
            .copy_ticket
            .is_some_and(|(ticket, _)| ticket == event.ticket)
        {
            self.session.sends.copy_ticket = None;
            match event.result {
                Ok(Reply::Copied) => {
                    self.session.sends.copy_result =
                        Some(Ok(self.settings.active_security.clipboard_seconds));
                    self.minimize_after_copy();
                }
                Err(error) => self.session.sends.copy_result = Some(Err(error)),
                _ => {}
            }
            return;
        }
        if let Ok(Reply::SearchResults { query, ids }) = &event.result {
            if self.session.search.ticket == Some(event.ticket)
                && self.session.search.submitted == self.session.search.query
                && query == &VaultQuery::parse(&self.session.search.query).text
            {
                self.session.search.ticket = None;
                self.session.search.matches = Some(ids.iter().cloned().collect());
            }
            return;
        }
        if self.session.search.ticket == Some(event.ticket)
            && let Err(error) = &event.result
        {
            self.session.search.ticket = None;
            self.session.search.matches = None;
            self.error = format!("Local search failed: {error}");
            return;
        }
        if let Ok(Reply::BackgroundProgress(stage)) = &event.result {
            if self.session.authenticated && !self.login.progress.steps.is_empty() {
                self.login.progress.activate(*stage);
            }
            return;
        }
        if matches!(&event.result, Ok(Reply::BackgroundSyncPaused)) {
            self.login.progress.pause();
            return;
        }
        let event = match event {
            plicowarden_sdk::Event {
                result: Ok(Reply::BackgroundSyncFailed(error)),
                ..
            } => {
                if self.session.authenticated {
                    if is_unauthorized(&error) {
                        self.handle_unauthorized();
                    } else {
                        self.login.progress.fail();
                        self.notice =
                            "Using the local vault. You can keep browsing while offline.".into();
                        self.record_error(format!("Background synchronization failed: {error}"));
                    }
                }
                return;
            }
            plicowarden_sdk::Event {
                result: Ok(Reply::BackgroundSnapshot(snapshot)),
                ..
            } => {
                if self.session.authenticated
                    && self.session.account_email == snapshot.email
                    && self.session.active_account_id == snapshot.account_id
                {
                    if self.pending.is_none()
                        && self.session.editor.is_none()
                        && !self.session.item_confirmation.dialog
                    {
                        self.snapshot(snapshot);
                        self.session.offline = false;
                        self.notice = "Vault is up to date.".into();
                    } else {
                        self.session.deferred_snapshot = Some(Box::new(snapshot));
                    }
                }
                return;
            }
            event => event,
        };

        if let Ok(Reply::TotpExpired(expiry)) = &event.result {
            self.session
                .totp
                .codes
                .retain(|_, (code, _)| code.expires_at > *expiry);
            if self.router.show(Page::Totp) {
                self.refresh_all_totp();
            }
            if self
                .session
                .totp
                .code
                .as_ref()
                .is_some_and(|code| code.expires_at <= *expiry)
            {
                self.session.totp.code = None;
                self.session.totp.code_received_at = None;
                if self.session.authenticated
                    && self.session.item_confirmation.revealed_item.as_deref()
                        != Some(self.session.selected.as_str())
                    && self
                        .session
                        .items
                        .iter()
                        .any(|item| item.id == self.session.selected && item.has_totp)
                    && !self.session.selected.is_empty()
                {
                    self.request(Request::Totp(self.session.selected.clone()));
                }
            }
            return;
        }
        if self.session.totp.batch_ticket == Some(event.ticket) {
            self.session.totp.batch_ticket = None;
            if let Ok(Reply::TotpBatch(codes)) = event.result {
                for (item_id, code) in codes {
                    if item_id == self.session.selected {
                        self.session.totp.code = Some(code.clone());
                        self.session.totp.code_received_at = Some(self.frame_time.now);
                    }
                    self.session
                        .totp
                        .codes
                        .insert(item_id, (code, self.frame_time.now));
                }
            }
            return;
        }
        if let Some(item_id) = self.session.totp.tickets.remove(&event.ticket) {
            if let Ok(Reply::Totp(code)) = event.result {
                if item_id == self.session.selected {
                    self.session.totp.code = Some(code.clone());
                    self.session.totp.code_received_at = Some(self.frame_time.now);
                }
                self.session
                    .totp
                    .codes
                    .insert(item_id, (code, self.frame_time.now));
            }
            return;
        }

        if matches!(&event.result, Ok(Reply::Locked)) {
            // The worker reports a timeout error before its mandatory lock.
            // Clearing that error here made failed sign-ins look like a silent reset.
            let was_locked = self.login.lock_screen;
            let login_error = (self.router.show(Page::Login) && !self.session.authenticated)
                .then(|| std::mem::take(&mut self.error))
                .filter(|error| !error.is_empty());
            let retry_password = login_error.as_ref().map(|_| self.login.password.take());
            let progress = self.login.progress.clone();
            self.lock();
            if let Some(error) = login_error {
                self.login.lock_screen = was_locked;
                self.login.progress = progress;
                if let Some(password) = retry_password {
                    self.login.password.set(password);
                    self.login.password_step = true;
                }
                self.error = error;
                self.notice = "Sign-in failed. Try again.".into();
            } else {
                self.notice = "Locked after inactivity or session expiry.".into();
            }
            return;
        }
        if matches!(&event.result, Ok(Reply::SecurityConfigured(_))) {
            // The host's last successfully saved settings remain authoritative;
            // an older queued worker acknowledgement must not roll them back.
            return;
        }
        if self.session.detail_ticket == Some(event.ticket) {
            self.session.detail_ticket = None;
            self.session.detail_loading_started_at = None;
            match event.result {
                Ok(Reply::Details(boxed)) => {
                    if self.session.detail_cache.len() >= 512 {
                        self.session.detail_cache.clear();
                    }
                    let details = *boxed;
                    let current = self.session.selected == details.id;
                    let generate_totp = current && details.has_totp;
                    let detail_id = details.id.clone();
                    if current {
                        self.session.revealed.shown_custom_field = None;
                        self.session.details = Some(details.clone());
                    }
                    self.session
                        .detail_cache
                        .insert(details.id.clone(), details);
                    if generate_totp {
                        self.request(Request::Totp(detail_id));
                    }
                }
                Ok(Reply::RepromptRequired { operation, .. }) => {
                    if let Request::Details(id) = *operation
                        && self.session.selected == id
                    {
                        self.session.details = None;
                        self.session.item_confirmation.locked_details = Some(id);
                    }
                }
                Err(error) => {
                    // The old pane is still valid. Restore its row highlight
                    // so the list and detail never disagree after a failed
                    // first load, and keep the error copyable below the pane.
                    if let Some(details) = &self.session.details {
                        self.session.selected = details.id.clone();
                    }
                    self.error = format!("Could not load item details: {error}");
                }
                Ok(_) => {}
            }
            return;
        }
        if event.ticket == 0 {
            match &event.result {
                Ok(Reply::BrowserApproval(approval)) => {
                    if self.session.authenticated
                        && !self.login.lock_screen
                        && self.session.browser == Some(approval.browser)
                        && self.session.browser_approval.is_none()
                    {
                        self.session.browser_password.clear();
                        self.session.browser_approval = Some(approval.clone());
                    }
                    return;
                }
                Ok(Reply::BrowserClosed(id)) => {
                    if self
                        .session
                        .browser_approval
                        .as_ref()
                        .is_some_and(|a| a.id == *id)
                    {
                        self.session.browser_approval = None;
                        self.session.browser_password.clear();
                    }
                    return;
                }
                Ok(Reply::BrowserStatus(None)) => {
                    self.session.browser = None;
                    self.session.browser_approval = None;
                    self.session.browser_password.clear();
                    return;
                }
                Ok(Reply::AuthRequests(requests)) => {
                    if !self.session.authenticated {
                        return;
                    }
                    let current: std::collections::HashSet<_> =
                        requests.iter().map(|request| request.id.as_str()).collect();
                    self.session
                        .auth_requests
                        .retain(|request| current.contains(request.id.as_str()));
                    for request in requests {
                        if !self
                            .session
                            .auth_requests
                            .iter()
                            .any(|pending| pending.id == request.id)
                        {
                            self.session.auth_requests.push_back(request.clone());
                        }
                    }
                    if !self.session.auth_requests.is_empty() {
                        self.session.auth_request_modal_open = true;
                    }
                    return;
                }
                Ok(Reply::BackgroundLogin(LoginOutcome::Authenticated { snapshot })) => {
                    if !self.session.authenticated {
                        return;
                    }
                    self.session.filter = "All Items".into();
                    self.session.search.query.clear();
                    self.snapshot(snapshot.clone());
                    self.notice = "Vault is up to date.".into();
                    return;
                }
                Ok(Reply::BackgroundLogin(LoginOutcome::TwoFactorRequired { providers })) => {
                    if !self.session.authenticated {
                        return;
                    }
                    self.open_login();
                    self.login.password_step = true;
                    self.login.progress.verification();
                    self.login.factor = providers
                        .iter()
                        .find(|provider| provider.supported)
                        .map(|provider| factor_id(provider.id).into())
                        .unwrap_or_default();
                    self.login.factors = providers.clone();
                    self.login.focus = true;
                    self.notice = "Verify your identity to finish syncing. Your master password was reused once and has been cleared.".into();
                    return;
                }
                Ok(Reply::SshApproval(approval)) => {
                    if self.session.authenticated
                        && self.session.ssh.socket.is_some()
                        && !self
                            .session
                            .ssh
                            .approvals
                            .iter()
                            .any(|a| a.id == approval.id)
                    {
                        self.session.ssh.approvals.push_back(approval.clone());
                        self.session.ssh.modal_open = true;
                        self.notifications.push(
                            NotificationKind::LoginRequest,
                            "Device signing request",
                            format!("{} · {}", approval.name, approval.fingerprint),
                            Some(approval.id),
                        );
                    }
                    return;
                }
                Ok(Reply::SshClosed(id)) => {
                    self.close_ssh_approval(*id);
                    return;
                }
                Ok(Reply::SshAccess(record)) => {
                    self.record_ssh_access(record.clone());
                    return;
                }
                Ok(Reply::SshHistory(records)) => {
                    self.session.ssh.history = records.clone();
                    return;
                }
                Ok(Reply::SshStatus(None)) => {
                    self.session.ssh.socket = None;
                    self.session.ssh.approvals.clear();
                    self.session.ssh.modal_open = false;
                    return;
                }
                _ => {}
            }
            if let Err(error) = event.result {
                self.busy = false;
                self.pending = None;
                self.login.awaiting_biometric = false;
                self.error = error;
                self.login.focus = self.router.show(Page::Login);
            }
            return;
        }
        if self.pending != Some(event.ticket) {
            return;
        }
        if let Ok(Reply::DeviceLoginFingerprint(phrase)) = event.result {
            if let Some(current) = &mut self.login.device_login_phrase {
                *current = phrase;
            }
            return;
        }
        if let Ok(Reply::LoginProgress(stage)) = &event.result {
            if self.login.device_login_phrase.take().is_some() {
                self.login.progress.begin(false);
            }
            self.login.stage = Some(*stage);
            self.login.progress.activate(*stage);
            return;
        }
        self.pending = None;
        self.login.device_login_phrase = None;
        self.busy = false;
        self.login.awaiting_biometric = false;
        if !matches!(&event.result, Ok(Reply::RepromptRequired { .. })) {
            self.session.item_confirmation.dialog = false;
        }
        let login_stage = self.login.stage.take();
        match event.result {
            Err(error) => {
                if matches!(
                    self.settings.pin_setup,
                    Some(crate::security::PinSetup::Choose { permit: None, .. })
                ) {
                    self.settings.pin_setup = Some(crate::security::PinSetup::start());
                }
                self.error = if let Some(stage) = login_stage {
                    self.login.progress.fail();
                    format!("{} {error}", stage.label())
                } else {
                    error
                };
                self.login.focus = self.router.show(Page::Login);
                self.save_in_flight = false;
            }
            Ok(reply) => match reply {
                Reply::BrowserStatus(browser) => {
                    self.session.browser =
                        browser.filter(|_| self.session.authenticated && !self.login.lock_screen);
                    self.session.browser_approval = None;
                    self.session.browser_password.clear();
                }
                Reply::BrowserApproval(_) | Reply::BrowserClosed(_) => {}
                Reply::RepromptRequired { operation, message } => {
                    self.require_item_confirmation(operation, message);
                }
                Reply::LoginProgress(_) | Reply::DeviceLoginFingerprint(_) => {
                    unreachable!("progress is handled without completing the request")
                }
                Reply::SecurityConfigured(_) => {}
                Reply::PlaintextExportAuthorized(token) => self.plaintext_export_authorized(token),
                Reply::Transfer(result) => {
                    if let Some(snapshot) = result.snapshot {
                        self.snapshot(snapshot);
                    }
                    self.notice = result.message;
                }
                Reply::BatchMutation(result) => {
                    let was_bulk = self.session.bulk.mode;
                    let count = result.succeeded.len();
                    let errors: Vec<_> = result
                        .failed
                        .iter()
                        .map(|failure| failure.message.clone())
                        .collect();
                    let failed: std::collections::BTreeSet<_> = result
                        .failed
                        .into_iter()
                        .map(|failure| failure.id)
                        .collect();
                    self.snapshot(result.snapshot);
                    self.session.bulk.selected = failed;
                    self.session.bulk.mode = was_bulk && !self.session.bulk.selected.is_empty();
                    self.notice =
                        format!("Updated {count} item{}.", if count == 1 { "" } else { "s" });
                    if !errors.is_empty() {
                        if !self.error.is_empty() {
                            self.error.push('\n');
                        }
                        self.error.push_str(&errors.join("\n"));
                    }
                }
                Reply::Login(LoginOutcome::Authenticated { snapshot }) => {
                    self.session.filter = "All Items".into();
                    self.session.search.query.clear();
                    let cached = snapshot.offline;
                    self.snapshot(snapshot);
                    if cached {
                        self.commands.push(HostCommand::Account {
                            ticket: 0,
                            request: Box::new(Request::BackgroundSync),
                        });
                    }
                }
                Reply::Login(LoginOutcome::TwoFactorRequired { providers }) => {
                    self.login.progress.verification();
                    self.login.factor = providers
                        .iter()
                        .find(|p| p.supported)
                        .map(|p| factor_id(p.id).into())
                        .unwrap_or_default();
                    self.login.factors = providers;
                    self.login.focus = true;
                }
                Reply::SshStatus(socket) => {
                    self.session.ssh.socket = if self.session.authenticated {
                        socket
                    } else {
                        None
                    };
                    if self.session.ssh.socket.is_none() {
                        self.session.ssh.approvals.clear();
                        self.session.ssh.modal_open = false;
                    }
                }
                Reply::SshClosed(id) => self.close_ssh_approval(id),
                Reply::SshAccess(record) => self.record_ssh_access(record),
                Reply::SshHistory(records) => self.session.ssh.history = records,
                Reply::SshApproval(_) => {}
                Reply::AuthRequests(_) => {}
                Reply::AuthRequestAnswered { id, approved } => {
                    self.session
                        .auth_requests
                        .retain(|request| request.id != id);
                    self.session.auth_request_modal_open = !self.session.auth_requests.is_empty();
                    self.notice = if approved {
                        "Sign-in approved.".into()
                    } else {
                        "Sign-in denied.".into()
                    };
                }
                Reply::Snapshot(snapshot) => self.snapshot(snapshot),
                Reply::PasswordHistory { id, entries } => {
                    if self.session.selected == id
                        && self.session.revealed.history.ticket == Some(event.ticket)
                    {
                        self.session.revealed.history.entries = entries;
                        self.session.revealed.history.visible = true;
                    }
                    self.session.revealed.history.ticket = None;
                }
                Reply::Details(details) => {
                    if self.session.selected == details.id {
                        self.session.item_confirmation.revealed_item = Some(details.id.clone());
                        self.session.item_confirmation.locked_details = None;
                        self.session.revealed.shown_custom_field = None;
                        self.session.details = Some(*details);
                    }
                }
                Reply::Revealed(password) => {
                    self.session.revealed.shown_password = Some(password);
                    self.session.revealed.reveal = true;
                }
                Reply::CustomFieldRevealed { id, index, value } => {
                    if self.session.authenticated
                        && self.session.selected == id
                        && self
                            .session
                            .details
                            .as_ref()
                            .filter(|detail| detail.id == id)
                            .and_then(|detail| detail.fields.get(index))
                            .is_some_and(|field| field.hidden)
                    {
                        self.session.revealed.shown_custom_field = Some((index, value));
                    }
                }
                Reply::CardNumberRevealed { id, number } => {
                    if self.session.selected == id {
                        self.session.revealed.shown_card_number = Some(number);
                        self.session.revealed.reveal_card_number = true;
                    }
                }
                Reply::Totp(code) => {
                    self.session.totp.code_received_at = Some(self.frame_time.now);
                    self.session.totp.code = Some(code);
                }
                Reply::Edit(edit) => self.session.editor = Some(Editor::from_edit(edit)),
                Reply::Mutation(mutation) => {
                    if self.save_in_flight {
                        self.session.editor = None;
                        self.save_in_flight = false;
                    }
                    if let Some(id) = mutation.id {
                        self.session.selected = id;
                    }
                    self.snapshot(mutation.snapshot);
                    self.notice = "Vault updated.".into();
                }
                Reply::Copied => {
                    self.notice = format!(
                        "Copied. Clipboard clears after {} seconds if unchanged.",
                        self.settings.active_security.clipboard_seconds
                    );
                    self.minimize_after_copy();
                }
                Reply::Exposure { id, count } => {
                    if self.session.selected == id {
                        self.session.revealed.exposure = Some((id, count));
                    }
                }
                Reply::Forwarded(provider, alias) => {
                    let output = &mut self.session.generator;
                    output.history.push_front(alias.clone());
                    output.history.truncate(5);
                    if self.generator.options.provider == provider
                        && self.generator.mode == generator::Mode::Username
                        && self.generator.options.username_kind
                            == generator::UsernameKind::Forwarded
                    {
                        output.generated = alias;
                        output.error = None;
                    }
                }
                Reply::VaultHealth(report) => self.session.health.update(report),
                Reply::Send(outcome) => self.apply_send(outcome),
                Reply::EmailSent => self.notice = "Verification email sent.".into(),
                Reply::PinAuthorized(permit) => {
                    if let Some(form) = &mut self.settings.pin_setup {
                        form.authorized(permit);
                    }
                }
                Reply::PinConfigured(enabled) => {
                    self.settings.pin_setup = None;
                    self.notice = if !enabled {
                        "PIN disabled."
                    } else if self
                        .session
                        .active_account_id
                        .as_ref()
                        .is_some_and(|id| self.pins.persistent(id))
                    {
                        "PIN enabled across restarts."
                    } else {
                        "PIN enabled until you quit Plicowarden."
                    }
                    .into();
                }
                Reply::BiometricConfigured(enabled) => {
                    if enabled {
                        self.settings.biometric_modal_open = false;
                    }
                    self.notice = if enabled {
                        format!(
                            "{} enabled for this account.",
                            plicowarden_sdk::biometric::NAME
                        )
                    } else {
                        format!(
                            "{} disabled for this account.",
                            plicowarden_sdk::biometric::NAME
                        )
                    };
                }
                Reply::SavedAccounts(accounts) => {
                    self.lock();
                    self.saved_accounts = accounts;
                    self.login.lock_screen = false;
                    self.login.adding_account = true;
                    self.login.email.clear();
                    self.login.password_step = false;
                    self.notice = "Account removed from this device.".into();
                }
                Reply::SearchResults { .. } => unreachable!("search replies handled separately"),
                Reply::BackgroundSnapshot(_)
                | Reply::BackgroundLogin(_)
                | Reply::BackgroundSyncFailed(_)
                | Reply::BackgroundProgress(_)
                | Reply::BackgroundSyncPaused => {
                    unreachable!("background replies handled separately")
                }
                Reply::Locked | Reply::TotpExpired(_) | Reply::TotpBatch(_) => {}
            },
        }
    }
    pub fn save_editor(&mut self) {
        if let Some(editor) = &self.session.editor {
            let request = Request::Save {
                id: editor.id.clone(),
                patch: editor.patch(),
            };
            self.save_in_flight = true;
            self.request(request);
        }
    }
    pub fn generate(&mut self) {
        self.generator.generate(&mut self.session.generator);
    }
    pub fn close_ssh_approval(&mut self, id: u64) {
        self.session
            .ssh
            .approvals
            .retain(|approval| approval.id != id);
        self.notifications
            .entries
            .retain(|notification| notification.approval_id != Some(id));
        if self.session.ssh.approvals.is_empty() {
            self.session.ssh.modal_open = false;
        }
    }

    pub fn decide_ssh(&mut self, id: u64, allow: bool) {
        self.close_ssh_approval(id);
        self.commands.push(HostCommand::SshDecision { id, allow });
    }

    pub fn record_ssh_access(&mut self, record: plicowarden_sdk::ssh_agent::AccessRecord) {
        self.session.ssh.history.insert(0, record);
        self.session
            .ssh
            .history
            .truncate(plicowarden_sdk::ssh_agent::HISTORY_CAPACITY);
    }

    pub fn clear_ssh_history(&mut self) {
        if self.session.ssh.history.is_empty() {
            return;
        }
        self.session.ssh.history.clear();
        self.commands.push(HostCommand::Account {
            ticket: 0,
            request: Box::new(Request::ClearSshHistory),
        });
    }

    pub fn mark_copied(&mut self, key: impl Into<String>) {
        self.session.copied_feedback = Some((key.into(), self.frame_time.now));
    }

    fn minimize_after_copy(&mut self) {
        if self.settings.active_security.minimize_on_copy {
            self.commands
                .push(HostCommand::Window(plico_renderer::WindowCommand::Minimize));
        }
    }

    pub fn copy_text(&mut self, value: Zeroizing<String>) {
        self.request(Request::CopyText(value));
    }

    pub fn copy_item_id(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if self.session.authenticated {
            self.copy_text(Zeroizing::new(id.to_owned()));
        } else {
            self.commands.push(HostCommand::CopyError(id.to_owned()));
            self.notice = "Item ID copied.".into();
        }
    }

    pub fn copy_selected_login_field(&mut self, field: &str) -> bool {
        if !self.session.authenticated
            || self.busy
            || self.session.editor.is_some()
            || self.settings.open
            || !self.router.show(Page::Vault)
        {
            return false;
        }
        let Some(item) =
            self.session.items.iter().find(|item| {
                item.id == self.session.selected && item.kind == "login" && !item.deleted
            })
        else {
            return false;
        };
        if field == "totp" && !item.has_totp {
            return false;
        }
        self.request(Request::CopyField {
            id: item.id.clone(),
            field: field.into(),
        });
        true
    }
}
fn optional(s: &str) -> Option<String> {
    (!s.trim().is_empty()).then(|| s.trim().into())
}
pub fn factor_id(id: TwoFactorProviderId) -> &'static str {
    match id {
        TwoFactorProviderId::Authenticator => "authenticator",
        TwoFactorProviderId::Email => "email",
        TwoFactorProviderId::Yubikey => "yubikey",
        TwoFactorProviderId::Duo => "duo",
        TwoFactorProviderId::Webauthn => "webauthn",
    }
}

pub fn business_key(value: &str) -> u64 {
    // Stable string business identity without leaking dynamic strings into static keys.
    value.bytes().fold(0xcbf29ce484222325, |hash, b| {
        (hash ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

mod query;
pub(crate) use query::VaultQuery;

impl Item {
    pub(crate) fn matches_summary(&self, lowercase_query: &str) -> bool {
        lowercase_query.is_empty()
            || [&self.name, &self.user, &self.site]
                .iter()
                .any(|field| field.to_lowercase().contains(lowercase_query))
    }
}
