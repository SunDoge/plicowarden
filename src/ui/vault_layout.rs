use crate::{
    model::{Page, Warden},
    vault_schema::*,
};
use plico_tree::prelude::Ui;
pub(super) fn layout() -> &'static VaultLayout {
    &LAYOUT
}
pub(super) fn style(ui: &Ui) -> VaultStyle {
    *ui.env().expect("show_ui provides vault metrics")
}

// Material Symbols Rounded, filled at optical size 20. Keep the same tones in both panes.
macro_rules! symbol {
    ($name:literal, $light:literal, $dark:literal) => {
        MenuIcon {
            artwork: plico::SvgAsset::new(include_str!(concat!(
                "../../assets/icons/material/",
                $name,
                ".svg"
            ))),
            light: plico::Color::Literal($light),
            dark: plico::Color::Literal($dark),
        }
    };
}

pub(super) const FAVORITE: MenuIcon = symbol!("star", 0xb87106, 0xffca62);
pub(super) const CODE: MenuIcon = symbol!("schedule", 0x007d8b, 0x64d4de);
pub(super) const PASSKEY: MenuIcon = symbol!("passkey", 0x794db6, 0xc5a2ff);
pub(super) const FOLDER: MenuIcon = symbol!("folder", 0x4477bc, 0x87b8fc);
pub(super) const VAULT: MenuIcon = symbol!("lock", 0x545fbd, 0xa8b1ff);

fn item(target: Destination) -> MenuItem {
    use Destination::*;
    let icon = match target {
        All => symbol!("grid_view", 0x4567c4, 0x95b4ff),
        Favorites => FAVORITE,
        Health => symbol!("health_and_safety", 0x188354, 0x6ed6a0),
        Codes => CODE,
        Logins => symbol!("key", 0xbf5927, 0xffab7b),
        Cards => symbol!("credit_card", 0x5d55b8, 0xaca6ff),
        Identities => symbol!("person", 0xb04771, 0xf69fc1),
        Notes => symbol!("sticky_note_2", 0xa2710f, 0xeaca70),
        Ssh => symbol!("terminal", 0x47617a, 0xa1bed8),
        Passkeys => PASSKEY,
        Banks => symbol!("account_balance", 0x197863, 0x76d7b6),
        Passports => symbol!("passport", 0x355ca5, 0x89b1f5),
        Licenses => symbol!("badge", 0x16758b, 0x76d3e8),
        Generator => symbol!("auto_fix_high", 0x8d449e, 0xdb9cea),
        Send => symbol!("send", 0x1769b2, 0x86bcff),
        Transfer => symbol!("swap_horiz", 0x16796b, 0x69d3bf),
        Archive => symbol!("archive", 0x8c6044, 0xd7af8c),
        Trash => symbol!("delete", 0xb93844, 0xff9696),
    };
    MenuItem { target, icon }
}

// Vault dialog sizes. The host clamps the scrolling region to the window.
fn dialogs(compact: bool) -> DialogStyle {
    if compact {
        return DialogStyle {
            prompt_width: 420,
            panel_width: 500,
            inset: 16,
            gap: 12,
            list_height: 288,
            folder_row: 44,
            command_row: 32,
            item_row: 44,
            section_row: 22,
            row_gap: 2,
            result_limit: 8,
            label_rename: false,
        };
    }
    DialogStyle {
        prompt_width: 440,
        panel_width: 540,
        inset: 16,
        gap: 16,
        list_height: 368,
        folder_row: 48,
        command_row: 36,
        item_row: 48,
        section_row: 24,
        row_gap: 2,
        result_limit: 8,
        label_rename: true,
    }
}

// Logical pixels. The list header grows to include active filters.
fn vault_style() -> VaultStyle {
    VaultStyle {
        toolbar_gap: 8,
        pane_header: 52,
        auth: AuthStyle {
            card_width: 440,
            inset: 24,
            gap: 20,
            compact_inset: 20,
            compact_gap: 16,
        },
        dialogs: dialogs(false),
        compact_dialogs: dialogs(true),
        rows: RowStyle {
            height: 60,
            compact_height: 54,
            gap: 2,
            inset: 6,
            heading: 26,
            title: 15,
            subtitle: 13,
            icon_gap: 12,
        },
        detail: DetailStyle {
            inset: 20,
            compact_inset: 16,
            gap: 16,
            compact_gap: 12,
            icon: 52,
            title: 28,
            card_inset: 16,
            card_gap: 16,
        },
        settings: SheetStyle {
            width: 840,
            height: 558,
            navigation: 178,
            inset: 16,
            gap: 10,
        },
    }
}

static LAYOUT: std::sync::LazyLock<VaultLayout> = std::sync::LazyLock::new(|| {
    use PaletteCommand::*;
    VaultLayout {
        style: vault_style(),
        navigation: ColumnSize {
            min: 240,
            max: 280,
            percent: 22,
        },
        list: ColumnSize {
            min: 280,
            max: 360,
            percent: 28,
        },
        padding: 8,
        group_gap: 10,
        radius: 8,
        wash: 5,
        groups: vec![
            NavGroup::Pinned(vec![
                item(Destination::All),
                item(Destination::Favorites),
                item(Destination::Health),
                item(Destination::Codes),
            ]),
            NavGroup::Vaults,
            NavGroup::Items(vec![
                item(Destination::Logins),
                item(Destination::Cards),
                item(Destination::Identities),
                item(Destination::Notes),
                item(Destination::Ssh),
                item(Destination::Passkeys),
                item(Destination::Banks),
                item(Destination::Passports),
                item(Destination::Licenses),
            ]),
            NavGroup::Folders,
            NavGroup::Tools(vec![
                item(Destination::Generator),
                item(Destination::Send),
                item(Destination::Transfer),
            ]),
            NavGroup::Archive(vec![item(Destination::Archive), item(Destination::Trash)]),
        ],
        commands: vec![
            NewItem, Codes, Generator, Health, Send, Settings, Statistics, About, ToggleIds, Sync,
            Lock, Accounts,
        ],
    }
});
pub(super) fn account_picker([width, height]: [f32; 2]) -> AccountLayout {
    if width < 480. || height < 460. {
        return AccountLayout {
            width: 440,
            inset: 16,
            gap: 12,
            row_height: 56,
            avatar: 32,
            max_rows: 4,
            show_badge: false,
        };
    }
    AccountLayout {
        width: 480,
        inset: 16,
        gap: 16,
        row_height: 64,
        avatar: 36,
        max_rows: 6,
        show_badge: true,
    }
}

fn project(input: WorkspaceInput) -> Workspace {
    let single = input.width < 640;
    let narrow = input.width < 900;
    let WorkspaceInput {
        mut sidebar,
        mut overlay,
        mut detail,
        mut sections,
        ..
    } = input;
    match input.event {
        NavEvent::Header if !narrow => sidebar = !sidebar,
        NavEvent::Header if overlay => overlay = false,
        NavEvent::Header if single && detail => detail = false,
        NavEvent::Header => overlay = true,
        NavEvent::Vaults => sections.vaults = !sections.vaults,
        NavEvent::Items => sections.items = !sections.items,
        NavEvent::Folders => sections.folders = !sections.folders,
        NavEvent::Tools => sections.tools = !sections.tools,
        NavEvent::Render => {}
    }
    let header = match (narrow, sidebar, overlay || single && detail) {
        (false, true, _) => HeaderAction::Collapse,
        (false, false, _) => HeaderAction::Expand,
        (true, _, true) => HeaderAction::Back,
        (true, _, false) => HeaderAction::Open,
    };
    let panes = if input.utility {
        PaneSet::Utility
    } else if !single || overlay {
        PaneSet::Split
    } else if detail {
        PaneSet::Detail
    } else {
        PaneSet::List
    };
    let wide = !narrow && input.available >= 800;
    let actions = if single && detail && !overlay {
        None
    } else {
        Some([
            ToolbarItem {
                tool: Tool::Settings,
                labelled: wide,
            },
            if input.connected {
                ToolbarItem {
                    tool: Tool::NewItem,
                    labelled: wide,
                }
            } else {
                ToolbarItem {
                    tool: Tool::Connect,
                    labelled: input.available >= 360,
                }
            },
        ])
    };
    Workspace {
        compact: input.width < 1120,
        narrow,
        single,
        sidebar,
        overlay,
        detail,
        sections,
        header,
        panes,
        actions,
    }
}
impl Warden {
    fn workspace_input(&self, ui: &Ui, event: NavEvent) -> WorkspaceInput {
        let [left, right] = if self.custom_titlebar {
            self.header_bar(ui).control_insets(ui)
        } else {
            [0., 0.]
        };
        WorkspaceInput {
            width: ui.viewport_width() as u32,
            available: (ui.viewport_width() - left - right) as u32,
            connected: self.session.authenticated,
            utility: self.router.show(Page::Health)
                || self.router.show(Page::Send)
                || self.router.show(Page::Totp)
                || self.router.show(Page::Generator),
            sidebar: self.sidebar,
            overlay: self.session.compact_sidebar,
            detail: self.session.compact_detail,
            sections: self.sections,
            event,
        }
    }

    pub(super) fn workspace(&self, ui: &Ui) -> Workspace {
        project(self.workspace_input(ui, NavEvent::Render))
    }
    pub(super) fn navigate(&mut self, ui: &mut Ui, event: NavEvent) {
        let view = project(self.workspace_input(ui, event));
        self.sidebar = view.sidebar;
        self.session.compact_sidebar = view.overlay;
        self.session.compact_detail = view.detail;
        self.sections = view.sections;
        ui.request_rebuild();
    }
}

#[cfg(test)]
mod tests;
