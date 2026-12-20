use crate::{appearance::Appearance, generator};
use plico::TextBuffer;
use plicowarden_sdk::{Reply, Request, service::*};
use std::collections::{BTreeMap, HashMap, VecDeque};
use zeroize::{Zeroize, Zeroizing};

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
        has_passkey: id == "github",
    })
    .collect()
}
pub enum HostCommand {
    FlightRecorder(crate::logging::Action),
    CopyError(String),
    Transfer(crate::transfer::TransferIntent),
    Window(plico_renderer::WindowCommand),
    SshDecision { id: u64, allow: bool },
    Account { ticket: u64, request: Box<Request> },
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
pub struct Warden {
    pub items: Vec<Item>,
    pub query: String,
    pub search_ticket: Option<u64>,
    pub search_submitted: String,
    pub search_matches: Option<std::collections::HashSet<String>>,
    pub filter: String,
    pub selected: String,
    pub ascending: bool,
    pub sort_by_type: bool,
    pub transfer: crate::transfer::TransferForm,
    pub(crate) health: crate::ui::health::HealthPage,
    pub(crate) sends: crate::ui::sends::SendPage,
    pub transfer_dialog: bool,
    pub transfer_modal_open: bool,
    pub bulk_mode: bool,
    pub bulk_selected: std::collections::BTreeSet<String>,
    pub bulk_confirm: Option<String>,
    pub bulk_modal_open: bool,
    pub sidebar: bool,
    pub custom_titlebar: bool,
    pub opaque_window: bool,
    pub(crate) window_active: bool,
    pub titlebar_pressed: bool,
    pub reveal: bool,
    pub show_item_id: bool,
    /// Ephemeral copy-success indicator `(key, at)` for spring check-mark feedback.
    pub copied_feedback: Option<(String, std::time::Duration)>,
    pub settings_open: bool,
    pub(crate) pins: plicowarden_sdk::PinSessions,
    pub(crate) pin_setup: Option<crate::security::PinSetup>,
    pub(crate) unlock_pin: TextBuffer,
    pub(crate) use_master_password: bool,
    pub biometric_modal_open: bool,
    pub(crate) item_confirmation: crate::reprompt::ItemConfirmation,
    pub settings_tab: String,
    pub(crate) flight_status: crate::logging::Status,
    pub(crate) flight_feedback: Option<&'static str>,
    pub(crate) flight_exporting: bool,
    pub(crate) flight_recorder_open: bool,
    pub security: crate::security::SecuritySettings,
    pub active_security: crate::security::SecuritySettings,
    pub security_saving: bool,
    pub router: plico::Router<Page>,
    pub appearance: Appearance,
    pub(crate) shortcut_status: String,
    pub(crate) shortcut_triggers: Option<[String; 2]>,
    pub(crate) generator_error: Option<generator::Error>,
    pub generator_options: generator::Options,
    pub(crate) system_dark: bool,
    pub zoom: plico_desktop::ZoomController,
    pub notice: String,
    pub error: String,
    pub authenticated: bool,
    pub active_account_id: Option<String>,
    pub adding_account: bool,
    pub offline: bool,
    pub last_sync_at: Option<i64>,
    pub deferred_snapshot: Option<Box<VaultSnapshot>>,
    pub saved_accounts: Vec<plicowarden_sdk::cache::SavedAccount>,
    pub accounts_modal_open: bool,
    pub account_email: String,
    pub folders: Vec<VaultFolder>,
    pub details: Option<ItemDetails>,
    /// The newest item-details request. Detail loading is intentionally kept
    /// separate from the global operation ticket so a row switch never tears
    /// down the detail pane or makes the whole vault busy.
    pub detail_ticket: Option<u64>,
    pub(crate) refresh_detail_on_return: bool,
    /// Loading feedback is delayed so a local-cache hit does not paint a
    /// one-frame spinner that reads as a flash.
    pub detail_loading_started_at: Option<std::time::Duration>,
    /// Presentation swap time, sampled from the injected frame clock. The UI
    /// uses one short opacity animation for the whole keyed pane.
    pub detail_transition_started_at: Option<std::time::Duration>,
    /// Per-item detail cache: switching back to an item shows its last details
    /// immediately while the refresh round-trips; the busy state still gates
    /// the sensitive actions.
    pub detail_cache: HashMap<String, ItemDetails>,
    pub shown_password: Option<Zeroizing<String>>,
    pub code: Option<TotpCode>,
    pub code_received_at: Option<std::time::Duration>,
    /// Live TOTP codes keyed by item id for the dedicated One-time Codes page.
    pub totp_codes: HashMap<String, (TotpCode, std::time::Duration)>,
    /// In-flight TOTP request tickets mapped to their item id.
    pub totp_tickets: HashMap<u64, String>,
    /// Pending `Request::TotpBatch` ticket for the One-time Codes dashboard.
    pub totp_batch_ticket: Option<u64>,
    pub totp_query: String,
    pub frame_time: plico::FrameTime,
    pub editor: Option<Editor>,
    pub move_modal_open: bool,
    pub move_ids: Vec<String>,
    pub move_folder: String,
    pub folders_modal_open: bool,
    pub confirm_modal_open: bool,
    pub confirm_action: Option<(String, String)>,
    pub(crate) attachment_delete: Option<(String, String, String)>,
    pub folder_name: String,
    pub folder_names: BTreeMap<String, String>,

    pub lock_screen: bool,
    pub login_password_step: bool,
    pub(crate) device_login_phrase: Option<String>,
    pub login_show_password: bool,
    pub environment_open: bool,
    pub environment_error: String,
    pub login_focus: bool,
    /// Set when the login identity should be written back to persisted state;
    /// writing it on every keystroke rebuilt the form and dropped selections.
    pub persist_login_email: bool,
    /// Server/region changes are written when the environment editor is
    /// confirmed, not while their inputs are being edited.
    pub persist_login_settings: bool,
    pub region: String,
    pub server: String,
    pub email: String,
    pub password: TextBuffer,
    pub biometric_password: TextBuffer,
    pub otp: TextBuffer,
    pub api_url: String,
    pub identity_url: String,
    pub icons_url: String,
    pub advanced: bool,
    pub factors: Vec<TwoFactorOption>,
    pub factor: String,
    pub busy: bool,
    pub login_progress: crate::login_progress::LoginProgress,
    /// The floating sync-progress card is opened only by the footer's sync
    /// button; it never reserves layout space in the vault.
    pub sync_progress_open: bool,
    /// Narrow windows switch panes instead of squeezing three columns.
    pub compact_sidebar: bool,
    pub compact_detail: bool,
    pub sidebar_items_open: bool,
    pub sidebar_folders_open: bool,
    pub sidebar_utilities_open: bool,
    pub palette_modal_open: bool,
    pub palette_query: String,
    pub palette_index: usize,
    pub notifications: VecDeque<AppNotification>,
    pub notification_seq: u64,
    pub notification_open: bool,
    /// Reveal the selected row in the item list once, after selection came
    /// from the palette, a filter or the initial load.
    pub reveal_list_selection: bool,
    pub sidebar_closed_folders: std::collections::BTreeSet<String>,
    pub login_stage: Option<plicowarden_sdk::service::LoginStage>,
    pub(crate) awaiting_biometric: bool,
    pub generated: Zeroizing<String>,
    pub history: VecDeque<Zeroizing<String>>,
    pub length: f64,
    pub symbols: bool,
    pub generator_mode: generator::Mode,
    pub word_count: f64,
    pub(crate) exposure: Option<(String, u32)>,
    pub(crate) confirm_exposure: Option<String>,
    pub reveal_history: bool,
    pub reveal_card_number: bool,
    pub(crate) shown_custom_field: Option<(usize, Zeroizing<String>)>,
    pub shown_card_number: Option<Zeroizing<String>>,
    pub history_ticket: Option<u64>,
    pub previous_passwords: Vec<(i64, Zeroizing<String>)>,
    pub commands: Vec<HostCommand>,
    pub pending: Option<u64>,
    pub settings_saving: bool,
    pub(crate) browser: Option<plicowarden_sdk::service::browser::Browser>,
    pub(crate) browser_approval: Option<plicowarden_sdk::service::browser::Approval>,
    pub(crate) browser_password: TextBuffer,
    pub ssh_socket: Option<String>,
    pub ssh_approvals: VecDeque<plicowarden_sdk::ssh_agent::Approval>,
    pub ssh_view: usize,
    pub ssh_history: Vec<plicowarden_sdk::ssh_agent::AccessRecord>,
    pub ssh_history_filter: SshHistoryFilter,
    pub ssh_modal_open: bool,
    pub auth_requests: VecDeque<plicowarden_sdk::service::AuthRequest>,
    pub auth_request_modal_open: bool,
    ticket: u64,
    pub(crate) save_in_flight: bool,
}
impl Default for Warden {
    fn default() -> Self {
        Self {
            items: demo_items(),
            query: String::new(),
            search_ticket: None,
            search_submitted: String::new(),
            search_matches: None,
            filter: "All Items".into(),
            selected: "github".into(),
            ascending: true,
            sort_by_type: false,
            transfer: Default::default(),
            health: Default::default(),
            sends: Default::default(),
            transfer_dialog: false,
            transfer_modal_open: false,
            bulk_mode: false,
            bulk_selected: Default::default(),
            bulk_confirm: None,
            bulk_modal_open: false,
            sidebar: true,
            custom_titlebar: Appearance::default().custom_titlebar,
            opaque_window: false,
            window_active: true,
            titlebar_pressed: false,
            reveal: false,
            show_item_id: false,
            copied_feedback: None,
            settings_open: false,
            pins: Default::default(),
            pin_setup: None,
            unlock_pin: TextBuffer::secret(),
            use_master_password: false,
            biometric_modal_open: false,
            item_confirmation: Default::default(),
            settings_tab: "appearance".into(),
            flight_status: Default::default(),
            flight_feedback: None,
            flight_exporting: false,
            flight_recorder_open: false,
            security: Default::default(),
            active_security: Default::default(),
            security_saving: false,
            router: plico::Router::new(Page::Vault),
            appearance: Appearance::default(),
            system_dark: false,
            zoom: Appearance::default().zoom_controller(),
            notice: String::new(),
            error: String::new(),
            authenticated: false,
            active_account_id: None,
            adding_account: false,
            offline: false,
            last_sync_at: None,
            deferred_snapshot: None,
            saved_accounts: Vec::new(),
            accounts_modal_open: false,
            account_email: String::new(),
            folders: Vec::new(),
            details: None,
            detail_ticket: None,
            refresh_detail_on_return: false,
            detail_loading_started_at: None,
            detail_transition_started_at: None,
            detail_cache: HashMap::new(),
            shown_password: None,
            code: None,
            code_received_at: None,
            totp_codes: HashMap::new(),
            totp_tickets: HashMap::new(),
            totp_batch_ticket: None,
            totp_query: String::new(),
            frame_time: Default::default(),
            editor: None,
            move_modal_open: false,
            move_ids: Vec::new(),
            move_folder: String::new(),
            folders_modal_open: false,
            confirm_modal_open: false,
            confirm_action: None,
            attachment_delete: None,
            folder_name: String::new(),
            folder_names: BTreeMap::new(),

            lock_screen: false,
            login_password_step: false,
            device_login_phrase: None,
            login_show_password: false,
            environment_open: false,
            environment_error: String::new(),
            login_focus: false,
            persist_login_email: false,
            persist_login_settings: false,
            region: "us".into(),
            server: String::new(),
            email: String::new(),
            password: TextBuffer::secret(),
            biometric_password: TextBuffer::secret(),
            otp: TextBuffer::secret(),
            api_url: String::new(),
            identity_url: String::new(),
            icons_url: String::new(),
            advanced: false,
            factors: Vec::new(),
            factor: String::new(),
            busy: false,
            login_progress: Default::default(),
            sync_progress_open: false,
            compact_sidebar: false,
            compact_detail: false,
            sidebar_items_open: true,
            sidebar_folders_open: true,
            sidebar_utilities_open: true,
            palette_modal_open: false,
            palette_query: String::new(),
            palette_index: 0,
            notifications: VecDeque::new(),
            notification_seq: 0,
            notification_open: false,
            reveal_list_selection: false,
            sidebar_closed_folders: Default::default(),
            login_stage: None,
            awaiting_biometric: false,
            generated: Zeroizing::new(String::new()),
            history: VecDeque::new(),
            generator_mode: generator::Mode::Password,
            shortcut_status: String::new(),
            shortcut_triggers: None,
            generator_error: None,
            generator_options: Default::default(),
            word_count: 6.,
            exposure: None,
            confirm_exposure: None,
            reveal_history: false,
            reveal_card_number: false,
            shown_custom_field: None,
            shown_card_number: None,
            history_ticket: None,
            previous_passwords: Vec::new(),
            length: 24.,
            symbols: true,
            commands: Vec::new(),
            pending: None,
            settings_saving: false,
            browser: None,
            browser_approval: None,
            browser_password: TextBuffer::secret(),
            ssh_socket: None,
            ssh_approvals: VecDeque::new(),
            ssh_view: SSH_PERMISSIONS,
            ssh_history: Vec::new(),
            ssh_history_filter: SshHistoryFilter::All,
            ssh_modal_open: false,
            auth_requests: VecDeque::new(),
            auth_request_modal_open: false,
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
        let query = self.query.to_lowercase();
        let query_terms: Vec<_> = query.split_whitespace().collect();
        let mut result: Vec<_> = self
            .items
            .iter()
            .filter(|i| {
                (if self.filter == "Trash" {
                    i.deleted
                } else {
                    !i.deleted
                }) && (if self.filter == "Archive" {
                    i.archived
                } else {
                    self.filter == "Trash" || !i.archived
                }) && (!self.filter.starts_with("folder:")
                    || i.folder.as_deref() == Some(&self.filter[7..]))
                    && (!self.filter.starts_with("path:")
                        || i.folder.as_deref().is_some_and(|id| {
                            self.folders
                                .iter()
                                .find(|folder| folder.id == id)
                                .is_some_and(|folder| {
                                    let path = folder_path(&folder.name);
                                    let selected = &self.filter[5..];
                                    path == selected || path.starts_with(&format!("{selected}/"))
                                })
                        }))
                    && match self.filter.as_str() {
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
                    && if query.is_empty() {
                        true
                    } else if self.authenticated
                        && self.search_submitted == self.query
                        && self.search_ticket.is_none()
                    {
                        self.search_matches.as_ref().map_or_else(
                            || {
                                format!("{} {} {}", i.name, i.user, i.site)
                                    .to_lowercase()
                                    .contains(&query)
                            },
                            |ids| ids.contains(&i.id),
                        )
                    } else if self.authenticated && self.search_ticket.is_some() {
                        self.search_matches
                            .as_ref()
                            .is_none_or(|ids| ids.contains(&i.id))
                    } else {
                        let target = format!("{} {} {}", i.name, i.user, i.site).to_lowercase();
                        query_terms.iter().all(|part| target.contains(part))
                    }
            })
            .cloned()
            .collect();
        result.sort_by_cached_key(|item| {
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
        if !self.authenticated || self.busy || self.editor.is_some() || ids.is_empty() {
            return;
        }
        let mut unique = std::collections::BTreeSet::new();
        if ids.len() > 500
            || ids.iter().any(|id| {
                !unique.insert(id.clone())
                    || !self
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
                self.items
                    .iter()
                    .find(|item| &item.id == id)
                    .and_then(|item| item.folder.clone())
            })
            .collect();
        self.move_folder = if folders.len() == 1 {
            folders.into_iter().next().flatten().unwrap_or_default()
        } else {
            String::new()
        };
        self.error.clear();
        self.move_ids = ids;
        self.move_modal_open = true;
    }
    pub fn move_items(&mut self) {
        if !self.authenticated || self.busy || !self.move_modal_open || self.move_ids.is_empty() {
            return;
        }
        if !self.move_folder.is_empty()
            && !self
                .folders
                .iter()
                .any(|folder| folder.id == self.move_folder)
        {
            self.error = "The destination folder no longer exists. Sync and choose again.".into();
            return;
        }
        let ids = std::mem::take(&mut self.move_ids);
        let folder_id = (!self.move_folder.is_empty()).then(|| self.move_folder.clone());
        self.move_modal_open = false;
        self.request(Request::MoveToFolder { ids, folder_id });
    }
    pub fn apply_bulk_action(&mut self, action: &str) {
        if !self.authenticated || self.busy || self.bulk_selected.is_empty() {
            return;
        }
        self.request(Request::BatchAction {
            ids: self.bulk_selected.iter().cloned().collect(),
            action: action.into(),
        });
    }
    pub fn request(&mut self, request: Request) {
        if self.busy {
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        if matches!(&request, Request::Details(_)) {
            self.refresh_detail_on_return = false;
            self.detail_ticket = Some(self.ticket);
            self.detail_loading_started_at = Some(self.frame_time.now);
            self.commands.push(HostCommand::Account {
                ticket: self.ticket,
                request: Box::new(request),
            });
            return;
        }
        self.pending = Some(self.ticket);
        self.busy = !matches!(&request, Request::Totp(_));
        self.awaiting_biometric = matches!(
            &request,
            Request::UnlockBiometric(_) | Request::ConfigureBiometric { password: Some(_) }
        );
        let local_unlock = matches!(
            &request,
            Request::UnlockBiometric(_) | Request::UnlockPin { .. }
        ) || (matches!(&request, Request::Login { .. })
            && self.has_cached_account());
        self.login_stage = if local_unlock {
            Some(plicowarden_sdk::service::LoginStage::UnlockingCache)
        } else {
            matches!(
                &request,
                Request::Login { .. } | Request::Reconnect { .. } | Request::TwoFactor(_)
            )
            .then_some(plicowarden_sdk::service::LoginStage::Authenticating)
        };
        if matches!(&request, Request::Sync) {
            self.login_progress.begin_sync();
        } else if local_unlock
            || matches!(&request, Request::Login { .. } | Request::Reconnect { .. })
        {
            self.login_progress.begin(local_unlock);
        } else if matches!(&request, Request::TwoFactor(_)) {
            self.login_progress
                .activate(plicowarden_sdk::service::LoginStage::Authenticating);
        }
        self.error.clear();
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(request),
        });
    }
    pub fn apply_deferred_snapshot(&mut self) {
        if self.authenticated
            && self.pending.is_none()
            && !self.item_confirmation.dialog
            && self.editor.is_none()
            && !self.busy
            && let Some(snapshot) = self.deferred_snapshot.take()
        {
            self.snapshot(*snapshot);
            self.notice = "Vault is up to date.".into();
        }
    }
    pub fn update_local_search(&mut self) {
        if !self.authenticated || self.busy || self.search_submitted == self.query {
            return;
        }
        self.search_submitted = self.query.clone();
        if self.query.trim().is_empty() {
            self.search_matches = None;
            self.search_ticket = None;
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.search_ticket = Some(self.ticket);
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(Request::Search(self.query.clone())),
        });
    }
    pub fn select(&mut self, id: &str) {
        self.reveal_list_selection = true;
        if self.selected == id
            && (!self.authenticated || self.details.is_some() || self.detail_ticket.is_some())
        {
            return;
        }
        self.selected = id.into();
        if self.item_confirmation.revealed_item.is_some() {
            self.details = None;
        }
        self.item_confirmation = Default::default();
        // A cache hit swaps immediately; on a first visit the previous complete
        // pane stays mounted until the new details arrive, rather than flashing
        // a structurally different skeleton tree for one or two frames.
        if let Some(details) = self.detail_cache.get(id).cloned() {
            self.detail_transition_started_at = Some(self.frame_time.now);
            self.details = Some(details);
        } else if !self.authenticated {
            self.detail_transition_started_at = Some(self.frame_time.now);
        }
        self.shown_custom_field = None;
        self.shown_password = None;
        self.reveal = false;
        self.exposure = None;
        self.confirm_exposure = None;
        self.reveal_history = false;
        self.reveal_card_number = false;
        self.shown_card_number = None;
        self.history_ticket = None;
        self.previous_passwords.clear();
        self.code = None;
        self.code_received_at = None;
        self.totp_codes.clear();
        self.totp_tickets.clear();
        self.totp_batch_ticket = None;
        self.totp_query.clear();
        self.notice.clear();
        if self.authenticated {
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
            .position(|item| item.id == self.selected)
            .map(|index| index as i32)
            .unwrap_or(if delta > 0 { -1 } else { items.len() as i32 });
        let next = (current + delta).clamp(0, items.len() as i32 - 1) as usize;
        let id = items[next].id.clone();
        self.select(&id);
        self.reveal_list_selection = true;
        true
    }
    pub fn clear_search(&mut self) {
        self.query.clear();
        self.search_submitted.clear();
        self.search_ticket = None;
        self.search_matches = None;
    }
    pub fn set_filter(&mut self, filter: &str) {
        if !self.router.show(Page::Vault) && !self.router.show(Page::Login) {
            self.router.go(Page::Vault);
        }
        self.compact_sidebar = false;
        self.compact_detail = false;
        self.bulk_selected.clear();
        self.filter = filter.into();
        self.reveal = false;
        self.exposure = None;
        self.confirm_exposure = None;
        self.reveal_history = false;
        self.reveal_card_number = false;
        self.shown_card_number = None;
        self.history_ticket = None;
        self.previous_passwords.clear();
        self.shown_custom_field = None;
        self.shown_password = None;
    }
    pub fn open_login(&mut self) {
        self.lock_screen = false;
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
        if !self.authenticated || self.busy || id.is_empty() {
            return;
        }
        if self
            .totp_tickets
            .values()
            .any(|pending_id| pending_id == &id)
        {
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.totp_tickets.insert(self.ticket, id.clone());
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(Request::Totp(id)),
        });
    }
    pub fn refresh_all_totp(&mut self) {
        if !self.authenticated || self.busy || self.totp_batch_ticket.is_some() {
            return;
        }
        let ids: Vec<String> = self
            .items
            .iter()
            .filter(|item| {
                !item.deleted
                    && !item.archived
                    && item.has_totp
                    && !self.totp_codes.contains_key(&item.id)
            })
            .map(|item| item.id.clone())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        self.totp_batch_ticket = Some(self.ticket);
        self.commands.push(HostCommand::Account {
            ticket: self.ticket,
            request: Box::new(Request::TotpBatch(ids)),
        });
    }
    pub fn open_totp(&mut self) {
        self.router.go(Page::Totp);
        self.compact_sidebar = false;
        self.compact_detail = false;
        self.bulk_selected.clear();
        self.bulk_mode = false;
        self.editor = None;
        self.reveal = false;
        self.exposure = None;
        self.confirm_exposure = None;
        self.reveal_history = false;
        self.reveal_card_number = false;
        self.shown_card_number = None;
        self.history_ticket = None;
        self.previous_passwords.clear();
        self.shown_custom_field = None;
        self.shown_password = None;
        self.refresh_all_totp();
    }
    pub fn open_generator(&mut self) {
        self.open_tool(Page::Generator);
    }
    pub(crate) fn open_tool(&mut self, page: Page) {
        self.router.go(page);
        self.compact_sidebar = false;
        self.compact_detail = false;
        self.bulk_selected.clear();
        self.filter = "All Items".into();
        self.reveal = false;
        self.exposure = None;
        self.confirm_exposure = None;
        self.reveal_history = false;
        self.reveal_card_number = false;
        self.shown_card_number = None;
        self.history_ticket = None;
        self.previous_passwords.clear();
        self.shown_custom_field = None;
        self.shown_password = None;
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
        self.show_item_id = false;
        self.copied_feedback = None;
        self.move_modal_open = false;
        self.move_ids.clear();
        self.move_folder.clear();
        self.transfer_modal_open = false;
        self.sends = Default::default();
        self.health = Default::default();
        self.transfer.clear_secrets();
        self.transfer_dialog = false;
        self.bulk_selected.clear();
        self.bulk_mode = false;
        self.bulk_confirm = None;
        self.bulk_modal_open = false;
        self.commands.push(HostCommand::Disconnect);
        self.pending = None;
        self.device_login_phrase = None;
        self.refresh_detail_on_return = false;
        self.detail_ticket = None;
        self.detail_loading_started_at = None;
        self.detail_transition_started_at = None;
        self.busy = false;
        self.login_stage = None;
        self.awaiting_biometric = false;
        self.login_progress = Default::default();
        self.sync_progress_open = false;
        self.compact_sidebar = false;
        self.compact_detail = false;
        self.authenticated = false;
        self.active_account_id = None;
        self.offline = false;
        self.last_sync_at = None;
        self.deferred_snapshot = None;
        self.accounts_modal_open = false;
        self.browser = None;
        self.browser_approval = None;
        self.browser_password.clear();
        self.ssh_socket = None;
        self.ssh_approvals.clear();
        self.auth_requests.clear();
        self.notifications
            .retain(|notification| notification.kind != NotificationKind::LoginRequest);
        self.ssh_history.clear();
        self.ssh_modal_open = false;
        self.auth_request_modal_open = false;
        self.items.clear();
        self.folders.clear();
        self.detail_cache.clear();
        self.details = None;
        self.shown_custom_field = None;
        self.shown_password = None;
        self.code = None;
        self.code_received_at = None;
        self.totp_codes.clear();
        self.totp_tickets.clear();
        self.totp_batch_ticket = None;
        self.totp_query.clear();
        self.editor = None;
        self.password.clear();
        self.pin_setup = None;
        self.unlock_pin.clear();
        self.use_master_password = false;
        self.biometric_password.clear();
        self.login_password_step = false;
        self.login_show_password = false;
        self.environment_open = false;
        self.environment_error.clear();
        self.login_focus = true;
        self.otp.clear();
        self.factors.clear();
        self.account_email.clear();
        self.folder_names.clear();
        self.palette_modal_open = false;
        self.palette_query.clear();
        self.generator_error = None;
        self.generator_options.rules.clear();
        self.generator_options.use_rules = false;
        self.history.clear();
        self.generated.zeroize();
        self.query.clear();
        self.search_ticket = None;
        self.search_submitted.clear();
        self.search_matches = None;
        self.selected.clear();
        self.reveal = false;
        self.exposure = None;
        self.confirm_exposure = None;
        self.reveal_history = false;
        self.history_ticket = None;
        self.previous_passwords.clear();
        self.open_login();
        self.settings_open = false;
        self.biometric_modal_open = false;
        self.item_confirmation = Default::default();
        self.folders_modal_open = false;
        self.confirm_modal_open = false;
        self.confirm_action = None;
        self.attachment_delete = None;
        self.error.clear();
        self.lock_screen = true;
        self.notice = "Vault locked.".into();
        self.login_password_step = self.has_cached_account();
    }
    pub fn validate_login_server(&mut self) -> bool {
        self.environment_error.clear();
        if self.region == "self-hosted" {
            let config = plicowarden_sdk::server::CustomServer {
                api: optional(&self.api_url),
                identity: optional(&self.identity_url),
                icons: optional(&self.icons_url),
                ..Default::default()
            };
            if let Err(error) = config.resolve(Some(&self.server)) {
                self.environment_error = error;
                self.environment_open = true;
                return false;
            }
        }
        true
    }
    pub fn submit_verification(&mut self) {
        if self.busy
            || self.otp.is_empty()
            || !self
                .factors
                .iter()
                .any(|p| factor_id(p.id) == self.factor && p.supported)
        {
            return;
        }
        self.request(Request::TwoFactor(
            plicowarden_sdk::service::TwoFactorSubmitRequest {
                provider: self.factor.clone(),
                token: self.otp.take(),
            },
        ));
    }
    pub fn continue_login(&mut self) {
        if self.busy {
            return;
        }
        let email = self.email.trim();
        if !email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty() && domain.contains('.') && !email.contains(char::is_whitespace)
        }) {
            self.error = "Enter a valid email address.".into();
            return;
        }
        if !self.validate_login_server() {
            return;
        }
        self.email = self.email.trim().to_owned();
        self.lock_screen = self.has_cached_account();
        self.persist_login_email = true;
        self.error.clear();
        self.notice.clear();
        self.environment_open = false;
        self.login_password_step = true;
        self.login_focus = true;
        self.login_show_password = false;
    }
    pub fn back_to_email(&mut self) {
        self.persist_login_email = true;
        if self.busy {
            return;
        }
        if !self.factors.is_empty() {
            self.commands.push(HostCommand::Disconnect);
        }
        self.lock_screen = false;
        self.login_progress = Default::default();
        self.sync_progress_open = false;
        self.compact_sidebar = false;
        self.compact_detail = false;
        self.factors.clear();
        self.password.clear();
        self.unlock_pin.clear();
        self.otp.clear();
        self.login_focus = true;
        self.login_password_step = false;
        self.login_show_password = false;
        self.error.clear();
        self.notice.clear();
    }
    pub fn choose_account(&mut self, account: &plicowarden_sdk::cache::SavedAccount) {
        self.lock();
        self.adding_account = false;
        self.email = account.config.email.clone();
        self.region = account.config.region.clone();
        self.server = account.config.server_url.clone().unwrap_or_default();
        let custom = account.config.server_config.clone().unwrap_or_default();
        self.api_url = custom.api.unwrap_or_default();
        self.identity_url = custom.identity.unwrap_or_default();
        self.icons_url = custom.icons.unwrap_or_default();
        self.login_password_step = true;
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
        self.lock_screen = false;
        self.adding_account = true;
        self.email.clear();
        self.login_password_step = false;
        self.notice = "Connect another account.".into();
    }
    pub fn account_configuration(&self) -> LoginRequest {
        LoginRequest {
            region: self.region.clone(),
            email: self.email.trim().into(),
            server_url: (self.region == "self-hosted").then(|| self.server.clone()),
            server_config: (self.region == "self-hosted").then(|| {
                plicowarden_sdk::server::CustomServer {
                    api: optional(&self.api_url),
                    identity: optional(&self.identity_url),
                    icons: optional(&self.icons_url),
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
        self.password.clear();
        self.unlock_pin.clear();
        self.request(Request::UnlockBiometric(self.account_configuration()));
    }
    pub(crate) fn login_with_device(&mut self) {
        if self.busy || !self.login_password_step || !self.validate_login_server() {
            return;
        }
        self.commands.push(HostCommand::Disconnect);
        self.password.clear();
        self.factors.clear();
        self.notice.clear();
        self.login_progress = Default::default();
        self.device_login_phrase = Some(String::new());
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
        if self.email.trim().is_empty() || self.password.is_empty() {
            self.error = "Enter your email and master password.".into();
            return;
        }
        self.commands.push(HostCommand::Disconnect);
        self.factors.clear();
        let config = self.account_configuration();
        let password = self
            .password
            .with_value(|value| Zeroizing::new(value.to_owned()));
        self.request(if force_online {
            Request::Reconnect { config, password }
        } else {
            Request::Login { config, password }
        });
    }
    pub fn snapshot(&mut self, snapshot: VaultSnapshot) {
        self.health = Default::default();
        self.login_progress
            .finish(snapshot.offline, snapshot.decrypt_failures);
        self.login_progress.visible = false;
        self.adding_account = false;
        self.deferred_snapshot = None;
        self.authenticated = true;
        self.notifications
            .retain(|notification| notification.kind != NotificationKind::SessionExpired);
        self.offline = snapshot.offline;
        if !self.offline {
            self.last_sync_at = Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|elapsed| elapsed.as_secs() as i64)
                    .unwrap_or(0),
            );
        }
        if self.active_account_id != snapshot.account_id {
            // Signing history is vault-scoped public metadata; never carry it
            // into another account's session.
            self.ssh_history.clear();
            self.notifications.clear();
        }
        self.active_account_id = snapshot.account_id;
        self.search_ticket = None;
        self.search_matches = None;
        self.search_submitted.clear();
        if let Some(warning) = snapshot.cache_warning {
            self.record_error(format!("Local vault cache could not be updated: {warning}"));
        } else if self.offline {
            self.notice = "Unlocked local cache. Synchronizing in the background…".into();
        }
        self.account_email = snapshot.email;
        self.folders = snapshot.folders;
        self.items = snapshot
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
            })
            .collect();
        self.close_login();
        self.password.clear();
        self.unlock_pin.clear();
        self.otp.clear();
        self.factors.clear();
        // A surviving ID can still have different credentials or permissions.
        self.refresh_detail_on_return = !self.router.show(Page::Vault);
        self.detail_cache.clear();
        self.details = None;
        self.detail_ticket = None;
        self.item_confirmation = Default::default();
        self.shown_custom_field = None;
        self.shown_password = None;
        self.reveal = false;
        self.exposure = None;
        self.confirm_exposure = None;
        self.reveal_history = false;
        self.reveal_card_number = false;
        self.shown_card_number = None;
        self.history_ticket = None;
        self.previous_passwords.clear();
        self.code = None;
        self.code_received_at = None;
        self.totp_codes.clear();
        self.totp_tickets.clear();
        self.totp_batch_ticket = None;
        self.totp_query.clear();
        let visible = self.visible();
        if !visible.iter().any(|i| i.id == self.selected) {
            self.selected = visible.first().map(|i| i.id.clone()).unwrap_or_default();
        }
        if snapshot.decrypt_failures > 0 {
            self.error = format!(
                "{} items could not be decrypted. Sync again before editing.",
                snapshot.decrypt_failures
            );
        }
        if self.router.show(Page::Send) && !self.sends.loaded && !self.busy {
            self.request(Request::Send(sends::Action::List));
        } else if self.router.show(Page::Totp) {
            self.refresh_all_totp();
        } else if !self.selected.is_empty()
            && self.editor.is_none()
            && !self.router.show(Page::Send)
            && !self.router.show(Page::Health)
            && !self.router.show(Page::Generator)
        {
            self.request(Request::Details(self.selected.clone()));
        }
    }
    pub fn expire_session(&mut self) {
        let email = self.account_email.clone();
        self.lock();
        if !email.is_empty() {
            self.email = email;
        }
        self.login_password_step = false;
        self.lock_screen = false;
        self.notice = "Session expired. Sign in again.".into();
    }
    pub fn push_notification(
        &mut self,
        kind: NotificationKind,
        title: impl Into<String>,
        detail: impl Into<String>,
        approval_id: Option<u64>,
    ) {
        let title = title.into();
        let detail = detail.into();
        let now = now_seconds();
        if let Some(existing) = self.notifications.iter_mut().find(|notification| {
            notification.kind == kind
                && notification.title == title
                && notification.detail == detail
        }) {
            existing.at = now;
            existing.read = false;
            return;
        }
        self.notification_seq += 1;
        self.notifications.push_front(AppNotification {
            id: self.notification_seq,
            kind,
            title,
            detail,
            at: now,
            read: false,
            approval_id,
        });
        self.notifications.truncate(30);
    }
    pub fn unread_notifications(&self) -> usize {
        self.notifications
            .iter()
            .filter(|notification| !notification.read)
            .count()
    }
    pub fn toggle_notifications(&mut self) {
        if self.notification_open {
            self.notification_open = false;
        } else {
            self.notification_open = true;
            for notification in &mut self.notifications {
                if notification.kind != NotificationKind::LoginRequest {
                    notification.read = true;
                }
            }
        }
    }
    pub fn clear_read_notifications(&mut self) {
        self.notifications.retain(|notification| {
            notification.kind == NotificationKind::LoginRequest || !notification.read
        });
    }
    fn handle_unauthorized(&mut self) {
        self.push_notification(
            NotificationKind::SessionExpired,
            "Session expired",
            "Sign in again to continue syncing this vault.",
            None,
        );
        self.lock_screen = false;
        self.notice = "Session expired. Sign in to sync.".into();
    }
    fn record_error(&mut self, message: String) {
        self.push_notification(NotificationKind::Error, "Error", message, None);
    }
    pub fn apply(&mut self, event: plicowarden_sdk::Event) {
        if self.authenticated
            && let Err(error) = &event.result
            && is_unauthorized(error)
        {
            self.expire_session();
            return;
        }
        if let Ok(Reply::SearchResults { query, ids }) = &event.result {
            if self.search_ticket == Some(event.ticket) && query == &self.query {
                self.search_ticket = None;
                self.search_matches = Some(ids.iter().cloned().collect());
            }
            return;
        }
        if self.search_ticket == Some(event.ticket)
            && let Err(error) = &event.result
        {
            self.search_ticket = None;
            self.search_matches = None;
            self.error = format!("Local search failed: {error}");
            return;
        }
        if let Ok(Reply::BackgroundProgress(stage)) = &event.result {
            if self.authenticated && !self.login_progress.steps.is_empty() {
                self.login_progress.activate(*stage);
            }
            return;
        }
        if matches!(&event.result, Ok(Reply::BackgroundSyncPaused)) {
            self.login_progress.pause();
            return;
        }
        let event = match event {
            plicowarden_sdk::Event {
                result: Ok(Reply::BackgroundSyncFailed(error)),
                ..
            } => {
                if self.authenticated {
                    if is_unauthorized(&error) {
                        self.handle_unauthorized();
                    } else {
                        self.login_progress.fail();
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
                if self.authenticated
                    && self.account_email == snapshot.email
                    && self.active_account_id == snapshot.account_id
                {
                    if self.pending.is_none()
                        && self.editor.is_none()
                        && !self.item_confirmation.dialog
                    {
                        self.snapshot(snapshot);
                        self.offline = false;
                        self.notice = "Vault is up to date.".into();
                    } else {
                        self.deferred_snapshot = Some(Box::new(snapshot));
                    }
                }
                return;
            }
            event => event,
        };

        if let Ok(Reply::TotpExpired(expiry)) = &event.result {
            self.totp_codes
                .retain(|_, (code, _)| code.expires_at > *expiry);
            if self.router.show(Page::Totp) {
                self.refresh_all_totp();
            }
            if self
                .code
                .as_ref()
                .is_some_and(|code| code.expires_at <= *expiry)
            {
                self.code = None;
                self.code_received_at = None;
                if self.authenticated
                    && self.item_confirmation.revealed_item.as_deref()
                        != Some(self.selected.as_str())
                    && self
                        .items
                        .iter()
                        .any(|item| item.id == self.selected && item.has_totp)
                    && !self.selected.is_empty()
                {
                    self.request(Request::Totp(self.selected.clone()));
                }
            }
            return;
        }
        if self.totp_batch_ticket == Some(event.ticket) {
            self.totp_batch_ticket = None;
            if let Ok(Reply::TotpBatch(codes)) = event.result {
                for (item_id, code) in codes {
                    if item_id == self.selected {
                        self.code = Some(code.clone());
                        self.code_received_at = Some(self.frame_time.now);
                    }
                    self.totp_codes.insert(item_id, (code, self.frame_time.now));
                }
            }
            return;
        }
        if let Some(item_id) = self.totp_tickets.remove(&event.ticket) {
            if let Ok(Reply::Totp(code)) = event.result {
                if item_id == self.selected {
                    self.code = Some(code.clone());
                    self.code_received_at = Some(self.frame_time.now);
                }
                self.totp_codes.insert(item_id, (code, self.frame_time.now));
            }
            return;
        }

        if matches!(&event.result, Ok(Reply::Locked)) {
            // The worker reports a timeout error before its mandatory lock.
            // Clearing that error here made failed sign-ins look like a silent reset.
            let was_locked = self.lock_screen;
            let login_error = (self.router.show(Page::Login) && !self.authenticated)
                .then(|| std::mem::take(&mut self.error))
                .filter(|error| !error.is_empty());
            let retry_password = login_error.as_ref().map(|_| self.password.take());
            let progress = self.login_progress.clone();
            self.lock();
            if let Some(error) = login_error {
                self.lock_screen = was_locked;
                self.login_progress = progress;
                if let Some(password) = retry_password {
                    self.password.set(password);
                    self.login_password_step = true;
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
        if self.detail_ticket == Some(event.ticket) {
            self.detail_ticket = None;
            self.detail_loading_started_at = None;
            match event.result {
                Ok(Reply::Details(boxed)) => {
                    if self.detail_cache.len() >= 512 {
                        self.detail_cache.clear();
                    }
                    let details = *boxed;
                    let current = self.selected == details.id;
                    let generate_totp = current && details.has_totp;
                    let detail_id = details.id.clone();
                    if current {
                        if self
                            .details
                            .as_ref()
                            .is_none_or(|shown| shown.id != details.id)
                        {
                            self.detail_transition_started_at = Some(self.frame_time.now);
                        }
                        self.shown_custom_field = None;
                        self.details = Some(details.clone());
                    }
                    self.detail_cache.insert(details.id.clone(), details);
                    if generate_totp {
                        self.request(Request::Totp(detail_id));
                    }
                }
                Ok(Reply::RepromptRequired { operation, .. }) => {
                    if let Request::Details(id) = *operation
                        && self.selected == id
                    {
                        self.details = None;
                        self.item_confirmation.locked_details = Some(id);
                    }
                }
                Err(error) => {
                    // The old pane is still valid. Restore its row highlight
                    // so the list and detail never disagree after a failed
                    // first load, and keep the error copyable below the pane.
                    if let Some(details) = &self.details {
                        self.selected = details.id.clone();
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
                    if self.authenticated
                        && !self.lock_screen
                        && self.browser == Some(approval.browser)
                        && self.browser_approval.is_none()
                    {
                        self.browser_password.clear();
                        self.browser_approval = Some(approval.clone());
                    }
                    return;
                }
                Ok(Reply::BrowserClosed(id)) => {
                    if self.browser_approval.as_ref().is_some_and(|a| a.id == *id) {
                        self.browser_approval = None;
                        self.browser_password.clear();
                    }
                    return;
                }
                Ok(Reply::BrowserStatus(None)) => {
                    self.browser = None;
                    self.browser_approval = None;
                    self.browser_password.clear();
                    return;
                }
                Ok(Reply::AuthRequests(requests)) => {
                    if !self.authenticated {
                        return;
                    }
                    let current: std::collections::HashSet<_> =
                        requests.iter().map(|request| request.id.as_str()).collect();
                    self.auth_requests
                        .retain(|request| current.contains(request.id.as_str()));
                    for request in requests {
                        if !self
                            .auth_requests
                            .iter()
                            .any(|pending| pending.id == request.id)
                        {
                            self.auth_requests.push_back(request.clone());
                        }
                    }
                    if !self.auth_requests.is_empty() {
                        self.auth_request_modal_open = true;
                    }
                    return;
                }
                Ok(Reply::BackgroundLogin(LoginOutcome::Authenticated { snapshot })) => {
                    if !self.authenticated {
                        return;
                    }
                    self.filter = "All Items".into();
                    self.query.clear();
                    self.snapshot(snapshot.clone());
                    self.notice = "Vault is up to date.".into();
                    return;
                }
                Ok(Reply::BackgroundLogin(LoginOutcome::TwoFactorRequired { providers })) => {
                    if !self.authenticated {
                        return;
                    }
                    self.open_login();
                    self.login_password_step = true;
                    self.login_progress.verification();
                    self.factor = providers
                        .iter()
                        .find(|provider| provider.supported)
                        .map(|provider| factor_id(provider.id).into())
                        .unwrap_or_default();
                    self.factors = providers.clone();
                    self.login_focus = true;
                    self.notice = "Verify your identity to finish syncing. Your master password was reused once and has been cleared.".into();
                    return;
                }
                Ok(Reply::SshApproval(approval)) => {
                    if self.authenticated
                        && self.ssh_socket.is_some()
                        && !self.ssh_approvals.iter().any(|a| a.id == approval.id)
                    {
                        self.ssh_approvals.push_back(approval.clone());
                        self.ssh_modal_open = true;
                        self.push_notification(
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
                    self.ssh_history = records.clone();
                    return;
                }
                Ok(Reply::SshStatus(None)) => {
                    self.ssh_socket = None;
                    self.ssh_approvals.clear();
                    self.ssh_modal_open = false;
                    return;
                }
                _ => {}
            }
            if let Err(error) = event.result {
                self.busy = false;
                self.pending = None;
                self.awaiting_biometric = false;
                self.error = error;
                self.login_focus = self.router.show(Page::Login);
            }
            return;
        }
        if self.pending != Some(event.ticket) {
            return;
        }
        if let Ok(Reply::DeviceLoginFingerprint(phrase)) = event.result {
            if let Some(current) = &mut self.device_login_phrase {
                *current = phrase;
            }
            return;
        }
        if let Ok(Reply::LoginProgress(stage)) = &event.result {
            if self.device_login_phrase.take().is_some() {
                self.login_progress.begin(false);
            }
            self.login_stage = Some(*stage);
            self.login_progress.activate(*stage);
            return;
        }
        self.pending = None;
        self.device_login_phrase = None;
        self.busy = false;
        self.awaiting_biometric = false;
        if !matches!(&event.result, Ok(Reply::RepromptRequired { .. })) {
            self.item_confirmation.dialog = false;
        }
        let login_stage = self.login_stage.take();
        match event.result {
            Err(error) => {
                if matches!(
                    self.pin_setup,
                    Some(crate::security::PinSetup::Choose { permit: None, .. })
                ) {
                    self.pin_setup = Some(crate::security::PinSetup::start());
                }
                self.error = if let Some(stage) = login_stage {
                    self.login_progress.fail();
                    format!("{} {error}", stage.label())
                } else {
                    error
                };
                self.login_focus = self.router.show(Page::Login);
                self.save_in_flight = false;
            }
            Ok(reply) => match reply {
                Reply::BrowserStatus(browser) => {
                    self.browser = browser.filter(|_| self.authenticated && !self.lock_screen);
                    self.browser_approval = None;
                    self.browser_password.clear();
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
                    let was_bulk = self.bulk_mode;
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
                    self.bulk_selected = failed;
                    self.bulk_mode = was_bulk && !self.bulk_selected.is_empty();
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
                    self.filter = "All Items".into();
                    self.query.clear();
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
                    self.login_progress.verification();
                    self.factor = providers
                        .iter()
                        .find(|p| p.supported)
                        .map(|p| factor_id(p.id).into())
                        .unwrap_or_default();
                    self.factors = providers;
                    self.login_focus = true;
                }
                Reply::SshStatus(socket) => {
                    self.ssh_socket = if self.authenticated { socket } else { None };
                    if self.ssh_socket.is_none() {
                        self.ssh_approvals.clear();
                        self.ssh_modal_open = false;
                    }
                }
                Reply::SshClosed(id) => self.close_ssh_approval(id),
                Reply::SshAccess(record) => self.record_ssh_access(record),
                Reply::SshHistory(records) => self.ssh_history = records,
                Reply::SshApproval(_) => {}
                Reply::AuthRequests(_) => {}
                Reply::AuthRequestAnswered { id, approved } => {
                    self.auth_requests.retain(|request| request.id != id);
                    self.auth_request_modal_open = !self.auth_requests.is_empty();
                    self.notice = if approved {
                        "Sign-in approved.".into()
                    } else {
                        "Sign-in denied.".into()
                    };
                }
                Reply::Snapshot(snapshot) => self.snapshot(snapshot),
                Reply::PasswordHistory { id, entries } => {
                    if self.selected == id && self.history_ticket == Some(event.ticket) {
                        self.previous_passwords = entries;
                        self.reveal_history = true;
                    }
                    self.history_ticket = None;
                }
                Reply::Details(details) => {
                    if self.selected == details.id {
                        self.item_confirmation.revealed_item = Some(details.id.clone());
                        self.item_confirmation.locked_details = None;
                        self.detail_transition_started_at = Some(self.frame_time.now);
                        self.shown_custom_field = None;
                        self.details = Some(*details);
                    }
                }
                Reply::Revealed(password) => {
                    self.shown_password = Some(password);
                    self.reveal = true;
                }
                Reply::CustomFieldRevealed { id, index, value } => {
                    if self.authenticated
                        && self.selected == id
                        && self
                            .details
                            .as_ref()
                            .filter(|detail| detail.id == id)
                            .and_then(|detail| detail.fields.get(index))
                            .is_some_and(|field| field.hidden)
                    {
                        self.shown_custom_field = Some((index, value));
                    }
                }
                Reply::CardNumberRevealed { id, number } => {
                    if self.selected == id {
                        self.shown_card_number = Some(number);
                        self.reveal_card_number = true;
                    }
                }
                Reply::Totp(code) => {
                    self.code_received_at = Some(self.frame_time.now);
                    self.code = Some(code);
                }
                Reply::Edit(edit) => self.editor = Some(Editor::from_edit(edit)),
                Reply::Mutation(mutation) => {
                    if self.save_in_flight {
                        self.editor = None;
                        self.save_in_flight = false;
                    }
                    if let Some(id) = mutation.id {
                        self.selected = id;
                    }
                    self.snapshot(mutation.snapshot);
                    self.notice = "Vault updated.".into();
                }
                Reply::Copied => {
                    self.notice = format!(
                        "Copied. Clipboard clears after {} seconds if unchanged.",
                        self.active_security.clipboard_seconds
                    );
                    if self.active_security.minimize_on_copy {
                        self.commands
                            .push(HostCommand::Window(plico_renderer::WindowCommand::Minimize));
                    }
                }
                Reply::Exposure { id, count } => {
                    if self.selected == id {
                        self.exposure = Some((id, count));
                    }
                }
                Reply::VaultHealth(report) => self.health.update(report),
                Reply::Send(outcome) => self.apply_send(outcome),
                Reply::EmailSent => self.notice = "Verification email sent.".into(),
                Reply::PinAuthorized(permit) => {
                    if let Some(form) = &mut self.pin_setup {
                        form.authorized(permit);
                    }
                }
                Reply::PinConfigured(enabled) => {
                    self.pin_setup = None;
                    self.notice = if !enabled {
                        "PIN disabled."
                    } else if self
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
                        self.biometric_modal_open = false;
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
                    self.lock_screen = false;
                    self.adding_account = true;
                    self.email.clear();
                    self.login_password_step = false;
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
        if let Some(editor) = &self.editor {
            let request = Request::Save {
                id: editor.id.clone(),
                patch: editor.patch(),
            };
            self.save_in_flight = true;
            self.request(request);
        }
    }
    pub fn generate(&mut self) {
        self.generator_error = None;
        let result = match self.generator_mode {
            generator::Mode::Password => self
                .generator_options
                .password(self.length.round() as usize, self.symbols),
            generator::Mode::Passphrase => self
                .generator_options
                .passphrase(self.word_count.round() as usize),
            generator::Mode::Username => self.generator_options.username(),
        };
        match result {
            Ok(value) => {
                self.generated = value;
                self.history.push_front(self.generated.clone());
                self.history.truncate(5);
            }
            Err(error) => {
                self.generated.clear();
                self.generator_error = Some(error);
            }
        }
    }
    pub fn close_ssh_approval(&mut self, id: u64) {
        self.ssh_approvals.retain(|approval| approval.id != id);
        self.notifications
            .retain(|notification| notification.approval_id != Some(id));
        if self.ssh_approvals.is_empty() {
            self.ssh_modal_open = false;
        }
    }

    pub fn decide_ssh(&mut self, id: u64, allow: bool) {
        self.close_ssh_approval(id);
        self.commands.push(HostCommand::SshDecision { id, allow });
    }

    pub fn record_ssh_access(&mut self, record: plicowarden_sdk::ssh_agent::AccessRecord) {
        self.ssh_history.insert(0, record);
        self.ssh_history
            .truncate(plicowarden_sdk::ssh_agent::HISTORY_CAPACITY);
    }

    pub fn clear_ssh_history(&mut self) {
        if self.ssh_history.is_empty() {
            return;
        }
        self.ssh_history.clear();
        self.commands.push(HostCommand::Account {
            ticket: 0,
            request: Box::new(Request::ClearSshHistory),
        });
    }

    pub fn mark_copied(&mut self, key: impl Into<String>) {
        self.copied_feedback = Some((key.into(), self.frame_time.now));
    }

    pub fn copy_text(&mut self, value: Zeroizing<String>) {
        self.request(Request::CopyText(value));
    }

    pub fn copy_item_id(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if self.authenticated {
            self.copy_text(Zeroizing::new(id.to_owned()));
        } else {
            self.commands.push(HostCommand::CopyError(id.to_owned()));
            self.notice = "Item ID copied.".into();
        }
    }

    pub fn copy_selected_login_field(&mut self, field: &str) -> bool {
        if !self.authenticated
            || self.busy
            || self.editor.is_some()
            || self.settings_open
            || !self.router.show(Page::Vault)
        {
            return false;
        }
        let Some(item) = self
            .items
            .iter()
            .find(|item| item.id == self.selected && item.kind == "login" && !item.deleted)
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
