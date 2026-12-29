use super::*;

pub struct LoginState {
    pub(crate) unlock_pin: TextBuffer,
    pub(crate) use_master_password: bool,
    pub adding_account: bool,
    pub lock_screen: bool,
    pub password_step: bool,
    pub(crate) device_login_phrase: Option<String>,
    pub show_password: bool,
    pub environment_open: bool,
    pub environment_error: String,
    pub focus: bool,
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
    pub progress: crate::login_progress::LoginProgress,
    pub stage: Option<plicowarden_sdk::service::LoginStage>,
    pub(crate) awaiting_biometric: bool,
}
impl Default for LoginState {
    fn default() -> Self {
        Self {
            unlock_pin: TextBuffer::secret(),
            use_master_password: false,
            adding_account: false,
            lock_screen: false,
            password_step: false,
            device_login_phrase: None,
            show_password: false,
            environment_open: false,
            environment_error: String::new(),
            focus: false,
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
            progress: Default::default(),
            stage: None,
            awaiting_biometric: false,
        }
    }
}

pub struct SettingsState {
    pub open: bool,
    pub(crate) pin_setup: Option<crate::security::PinSetup>,
    pub biometric_modal_open: bool,
    pub tab: String,
    pub(crate) flight_status: crate::logging::Status,
    pub(crate) flight_feedback: Option<&'static str>,
    pub(crate) flight_exporting: bool,
    pub(crate) flight_recorder_open: bool,
    pub security: crate::security::SecuritySettings,
    pub active_security: crate::security::SecuritySettings,
    pub security_saving: bool,
    pub(crate) shortcut_status: String,
    pub(crate) shortcut_triggers: Option<[String; 2]>,
    pub saving: bool,
}
impl Default for SettingsState {
    fn default() -> Self {
        Self {
            open: false,
            pin_setup: None,
            biometric_modal_open: false,
            tab: "appearance".into(),
            flight_status: Default::default(),
            flight_feedback: None,
            flight_exporting: false,
            flight_recorder_open: false,
            security: Default::default(),
            active_security: Default::default(),
            security_saving: false,
            shortcut_status: String::new(),
            shortcut_triggers: None,
            saving: false,
        }
    }
}

#[derive(Default)]
pub struct RevealedFields {
    pub reveal: bool,
    pub shown_password: Option<Zeroizing<String>>,
    pub(crate) exposure: Option<(String, u32)>,
    pub(crate) confirm_exposure: Option<String>,
    pub history: PasswordHistory,
    pub reveal_card_number: bool,
    pub(crate) shown_custom_field: Option<(usize, Zeroizing<String>)>,
    pub shown_card_number: Option<Zeroizing<String>>,
}

/// Lives only as long as the selected item's revealed fields.
#[derive(Default)]
pub struct PasswordHistory {
    pub visible: bool,
    pub ticket: Option<u64>,
    pub entries: Vec<(i64, Zeroizing<String>)>,
}

#[derive(Default)]
pub struct TotpState {
    pub code: Option<TotpCode>,
    pub code_received_at: Option<std::time::Duration>,
    /// Live TOTP codes keyed by item id for the dedicated One-time Codes page.
    pub codes: HashMap<String, (TotpCode, std::time::Duration)>,
    /// In-flight TOTP request tickets mapped to their item id.
    pub tickets: HashMap<u64, String>,
    /// Pending `Request::TotpBatch` ticket for the One-time Codes dashboard.
    pub batch_ticket: Option<u64>,
    pub query: String,
}

#[derive(Default)]
pub struct BulkState {
    pub mode: bool,
    pub selected: std::collections::BTreeSet<String>,
    pub confirm: Option<String>,
    pub modal_open: bool,
}

#[derive(Default)]
pub struct PaletteState {
    pub modal_open: bool,
    pub query: String,
    pub index: usize,
}

pub struct SshState {
    pub socket: Option<String>,
    pub approvals: VecDeque<plicowarden_sdk::ssh_agent::Approval>,
    pub view: usize,
    pub history: Vec<plicowarden_sdk::ssh_agent::AccessRecord>,
    pub history_filter: SshHistoryFilter,
    pub modal_open: bool,
}
impl Default for SshState {
    fn default() -> Self {
        Self {
            socket: None,
            approvals: VecDeque::new(),
            view: SSH_PERMISSIONS,
            history: Vec::new(),
            history_filter: SshHistoryFilter::All,
            modal_open: false,
        }
    }
}

#[derive(Default)]
pub struct SearchState {
    pub query: String,
    pub ticket: Option<u64>,
    pub submitted: String,
    pub matches: Option<std::collections::HashSet<String>>,
}

/// Data bound to one unlocked vault. The locked state is empty, so the
/// host can still declare a login screen and receive service messages.
pub struct VaultSession {
    pub revealed: RevealedFields,
    pub totp: TotpState,
    pub bulk: BulkState,
    pub palette: PaletteState,
    pub ssh: SshState,
    pub search: SearchState,
    pub items: Vec<Item>,
    pub scopes: Vec<(String, String, usize)>,
    pub filter: String,
    pub selected: String,
    pub transfer: crate::transfer::TransferForm,
    pub(crate) health: crate::ui::health::HealthPage,
    pub(crate) sends: crate::ui::sends::SendPage,
    pub transfer_dialog: bool,
    pub transfer_modal_open: bool,
    pub show_item_id: bool,
    /// Ephemeral copy-success indicator `(key, at)` for spring check-mark feedback.
    pub generator: GeneratorOutput,
    pub copied_feedback: Option<(String, std::time::Duration)>,
    pub(crate) item_confirmation: crate::reprompt::ItemConfirmation,
    pub authenticated: bool,
    pub active_account_id: Option<String>,
    pub offline: bool,
    pub last_sync_at: Option<i64>,
    pub deferred_snapshot: Option<Box<VaultSnapshot>>,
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
    /// Per-item detail cache: switching back to an item shows its last details
    /// immediately while the refresh round-trips; the busy state still gates
    /// the sensitive actions.
    pub detail_cache: HashMap<String, ItemDetails>,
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
    /// The floating sync-progress card is opened only by the footer's sync
    /// button; it never reserves layout space in the vault.
    pub sync_progress_open: bool,
    /// Narrow windows switch panes instead of squeezing three columns.
    pub compact_sidebar: bool,
    pub compact_detail: bool,
    /// Reveal the selected row in the item list once, after selection came
    /// from the palette, a filter or the initial load.
    pub reveal_list_selection: bool,
    pub sidebar_closed_folders: std::collections::BTreeSet<String>,
    pub(crate) browser: Option<plicowarden_sdk::service::browser::Browser>,
    pub(crate) browser_approval: Option<plicowarden_sdk::service::browser::Approval>,
    pub(crate) browser_password: TextBuffer,
    pub auth_requests: VecDeque<plicowarden_sdk::service::AuthRequest>,
    pub auth_request_modal_open: bool,
}
impl Default for VaultSession {
    fn default() -> Self {
        Self {
            revealed: Default::default(),
            totp: Default::default(),
            bulk: Default::default(),
            palette: Default::default(),
            ssh: Default::default(),
            search: Default::default(),
            items: Vec::new(),
            scopes: Vec::new(),
            filter: "All Items".into(),
            selected: String::new(),
            transfer: Default::default(),
            health: Default::default(),
            sends: Default::default(),
            transfer_dialog: false,
            transfer_modal_open: false,
            show_item_id: false,
            generator: Default::default(),
            copied_feedback: None,
            item_confirmation: Default::default(),
            authenticated: false,
            active_account_id: None,
            offline: false,
            last_sync_at: None,
            deferred_snapshot: None,
            account_email: String::new(),
            folders: Vec::new(),
            details: None,
            detail_ticket: None,
            refresh_detail_on_return: false,
            detail_loading_started_at: None,
            detail_cache: HashMap::new(),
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
            sync_progress_open: false,
            compact_sidebar: false,
            compact_detail: false,
            reveal_list_selection: false,
            sidebar_closed_folders: Default::default(),
            browser: None,
            browser_approval: None,
            browser_password: TextBuffer::secret(),
            auth_requests: VecDeque::new(),
            auth_request_modal_open: false,
        }
    }
}

impl VaultSession {
    pub(super) fn reset(&mut self) {
        // Mounted inputs may still hold these shared buffers for one frame.
        self.transfer.clear_secrets();
        if let Some(buffer) = &self.generator.forward_key {
            buffer.clear();
        }
        self.browser_password.clear();
        *self = Self::default();
    }
}

impl LoginState {
    pub(super) fn on_lock(&mut self) {
        // Preserve the selected account and server, but never a credential.
        self.password.clear();
        self.otp.clear();
        self.biometric_password.clear();
        self.unlock_pin.clear();
        self.device_login_phrase = None;
        self.stage = None;
        self.awaiting_biometric = false;
        self.progress = Default::default();
        self.use_master_password = false;
        self.show_password = false;
        self.environment_open = false;
        self.environment_error.clear();
        self.focus = true;
        self.factors.clear();
        self.factor.clear();
        self.lock_screen = true;
    }
}

impl SettingsState {
    pub(super) fn on_lock(&mut self) {
        self.pin_setup = None;
        self.open = false;
        self.biometric_modal_open = false;
        self.flight_recorder_open = false;
    }
}

pub struct GeneratorSettings {
    pub length: f64,
    pub symbols: bool,
    pub word_count: f64,
    pub mode: generator::Mode,
    pub options: generator::Options,
}
impl Default for GeneratorSettings {
    fn default() -> Self {
        Self {
            length: 24.,
            symbols: true,
            word_count: 6.,
            mode: generator::Mode::Password,
            options: Default::default(),
        }
    }
}
#[derive(Default)]
pub struct GeneratorOutput {
    pub(crate) forward_key: Option<TextBuffer>,
    pub generated: Zeroizing<String>,
    pub history: VecDeque<Zeroizing<String>>,
    pub(crate) error: Option<generator::Error>,
}
impl GeneratorSettings {
    pub fn generate(&self, output: &mut GeneratorOutput) {
        output.error = None;
        if self.mode == generator::Mode::Username
            && self.options.username_kind == generator::UsernameKind::Forwarded
        {
            return;
        }
        let result = match self.mode {
            generator::Mode::Password => self
                .options
                .password(self.length.round() as usize, self.symbols),
            generator::Mode::Passphrase => {
                self.options.passphrase(self.word_count.round() as usize)
            }
            generator::Mode::Username => self.options.username(),
        };
        match result {
            Ok(value) => {
                output.generated = value;
                output.history.push_front(output.generated.clone());
                output.history.truncate(5);
            }
            Err(error) => {
                output.generated.clear();
                output.error = Some(error);
            }
        }
    }
}
