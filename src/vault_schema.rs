#[derive(Clone, Copy)]
pub struct AccountLayout {
    pub width: u32,
    pub inset: u32,
    pub gap: u32,
    pub row_height: u32,
    pub avatar: u32,
    pub max_rows: u32,
    pub show_badge: bool,
}

pub struct VaultLayout {
    pub style: VaultStyle,
    pub navigation: ColumnSize,
    pub list: ColumnSize,
    pub padding: u32,
    pub group_gap: u32,
    pub radius: u32,
    pub groups: Vec<NavGroup>,
    pub commands: Vec<PaletteCommand>,
    pub wash: u32,
}
#[derive(Clone, Copy)]
pub struct VaultStyle {
    pub search_width: u32,
    pub toolbar_gap: u32,
    pub pane_header: u32,
    pub rows: RowStyle,
    pub detail: DetailStyle,
    pub settings: SheetStyle,
    pub auth: AuthStyle,
    pub dialogs: DialogStyle,
    pub compact_dialogs: DialogStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaletteCommand {
    NewItem,
    Codes,
    Generator,
    Health,
    Send,
    Settings,
    Statistics,
    About,
    ToggleIds,
    Sync,
    Lock,
    Accounts,
}

#[derive(Clone, Copy)]
pub struct AuthStyle {
    pub card_width: u32,
    pub inset: u32,
    pub gap: u32,
    pub compact_inset: u32,
    pub compact_gap: u32,
}

#[derive(Clone, Copy)]
pub struct DialogStyle {
    pub prompt_width: u32,
    pub panel_width: u32,
    pub inset: u32,
    pub gap: u32,
    pub list_height: u32,
    pub folder_row: u32,
    pub command_row: u32,
    pub item_row: u32,
    pub section_row: u32,
    pub row_gap: u32,
    pub result_limit: u32,
    pub label_rename: bool,
}

#[derive(Clone, Copy, Hash)]
pub struct RowStyle {
    pub height: u32,
    pub compact_height: u32,
    pub gap: u32,
    pub inset: u32,
    pub heading: u32,
    pub title: u32,
    pub subtitle: u32,
    pub icon_gap: u32,
}

#[derive(Clone, Copy)]
pub struct DetailStyle {
    pub inset: u32,
    pub compact_inset: u32,
    pub gap: u32,
    pub compact_gap: u32,
    pub icon: u32,
    pub title: u32,
    pub card_inset: u32,
    pub card_gap: u32,
}

#[derive(Clone, Copy)]
pub struct SheetStyle {
    pub width: u32,
    pub height: u32,
    pub navigation: u32,
    pub inset: u32,
    pub gap: u32,
}

pub struct ColumnSize {
    pub min: u32,
    pub max: u32,
    pub percent: u32,
}
impl ColumnSize {
    pub fn width(&self, viewport: f32) -> f32 {
        (viewport * self.percent as f32 / 100.)
            .round()
            .clamp(self.min as f32, self.max as f32)
    }
}
pub enum NavGroup {
    Items(Vec<MenuItem>),
    Folders,
    Tools(Vec<MenuItem>),
}
pub struct MenuItem {
    pub target: Destination,
    pub icon: MenuIcon,
    pub light: u32,
    pub dark: u32,
}
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub enum Destination {
    All,
    Favorites,
    Logins,
    Cards,
    Identities,
    Notes,
    Ssh,
    Banks,
    Passports,
    Licenses,
    Archive,
    Trash,
    Transfer,
    Send,
    Health,
    Codes,
    Passkeys,
    Generator,
}

#[derive(Copy, Clone)]
pub enum MenuIcon {
    Archive,
    Card,
    Clock,
    Grid,
    Key,
    Mail,
    Note,
    Person,
    Shield,
    Sliders,
    Star,
    Sync,
    Terminal,
    Trash,
}

impl MenuIcon {
    pub fn name(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::Card => "card",
            Self::Clock => "clock",
            Self::Grid => "grid",
            Self::Key => "key",
            Self::Mail => "mail",
            Self::Note => "note",
            Self::Person => "person",
            Self::Shield => "shield",
            Self::Sliders => "sliders",
            Self::Star => "star",
            Self::Sync => "sync",
            Self::Terminal => "terminal",
            Self::Trash => "trash",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sections {
    pub items: bool,
    pub folders: bool,
    pub tools: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavEvent {
    Render,
    Header,
    Items,
    Folders,
    Tools,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkspaceInput {
    pub width: u32,
    pub available: u32,
    pub connected: bool,
    pub utility: bool,
    pub sidebar: bool,
    pub overlay: bool,
    pub detail: bool,
    pub sections: Sections,
    pub event: NavEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderAction {
    Collapse,
    Expand,
    Open,
    Back,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneSet {
    Split,
    List,
    Detail,
    Utility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Settings,
    NewItem,
    Connect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarItem {
    pub tool: Tool,
    pub labelled: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Workspace {
    pub compact: bool,
    pub narrow: bool,
    pub single: bool,
    pub sidebar: bool,
    pub overlay: bool,
    pub detail: bool,
    pub sections: Sections,
    pub header: HeaderAction,
    pub panes: PaneSet,
    pub actions: Option<[ToolbarItem; 2]>,
}

impl PaletteCommand {
    pub fn presentation(self, show_ids: bool) -> (&'static str, &'static str) {
        match self {
            Self::NewItem => ("plus", "New item"),
            Self::Codes => ("clock", "One-time Codes"),
            Self::Generator => ("sliders", "Generator"),
            Self::Health => ("shield", "Vault health"),
            Self::Send => ("mail", "Send"),
            Self::Settings => ("settings", "Settings"),
            Self::Statistics => ("grid", "Vault statistics"),
            Self::About => ("globe", "About Plicowarden"),
            Self::ToggleIds => (
                "terminal",
                if show_ids {
                    "Hide item IDs"
                } else {
                    "Show item IDs"
                },
            ),
            Self::Sync => ("sync", "Sync now"),
            Self::Lock => ("lock", "Lock vault"),
            Self::Accounts => ("person", "Accounts"),
        }
    }
}
