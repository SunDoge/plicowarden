use crate::{
    model::{Page, Warden},
    vault_schema::*,
};
use plico_kubai::duotone;
use plico_tree::prelude::Ui;
pub(super) fn layout() -> &'static VaultLayout {
    &LAYOUT
}
pub(super) fn style(ui: &Ui) -> VaultStyle {
    *ui.env().expect("show_ui provides vault metrics")
}
// Sidebar / SidebarGroup / SidebarMenuItem, adapted from shadcn sidebar-07.
// Paired foreground colors for light and dark surfaces.
fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r << 16 | g << 8 | b
}

fn item(target: Destination, icon: MenuIcon, light: u32, dark: u32) -> MenuItem {
    MenuItem {
        target,
        icon,
        light,
        dark,
    }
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

// Logical pixels. The two pane headers share one divider position.
fn vault_style() -> VaultStyle {
    VaultStyle {
        search_width: 300,
        toolbar_gap: 8,
        pane_header: 80,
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
            height: 54,
            compact_height: 50,
            gap: 2,
            inset: 6,
            heading: 26,
            title: 14,
            subtitle: 12,
            icon_gap: 10,
        },
        detail: DetailStyle {
            inset: 28,
            compact_inset: 16,
            gap: 16,
            compact_gap: 12,
            icon: 48,
            title: 20,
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
            min: 220,
            max: 264,
            percent: 20,
        },
        list: ColumnSize {
            min: 280,
            max: 360,
            percent: 25,
        },
        padding: 8,
        group_gap: 12,
        radius: 6,
        wash: 12,
        groups: vec![
            NavGroup::Items(vec![
                item(
                    Destination::All,
                    duotone::layout_grid,
                    rgb(62, 99, 221),
                    rgb(158, 177, 255),
                ),
                item(
                    Destination::Favorites,
                    duotone::star,
                    rgb(194, 106, 0),
                    rgb(255, 202, 88),
                ),
                item(
                    Destination::Logins,
                    duotone::key_round,
                    rgb(13, 116, 206),
                    rgb(112, 184, 255),
                ),
                item(
                    Destination::Cards,
                    duotone::credit_card,
                    rgb(0, 133, 115),
                    rgb(11, 216, 182),
                ),
                item(
                    Destination::Identities,
                    duotone::user,
                    rgb(110, 86, 207),
                    rgb(186, 167, 255),
                ),
                item(
                    Destination::Notes,
                    duotone::sticky_note,
                    rgb(229, 77, 46),
                    rgb(255, 151, 125),
                ),
                item(
                    Destination::Ssh,
                    duotone::terminal,
                    rgb(89, 99, 110),
                    rgb(176, 180, 186),
                ),
                item(
                    Destination::Banks,
                    duotone::landmark,
                    rgb(0, 133, 115),
                    rgb(11, 216, 182),
                ),
                item(
                    Destination::Passports,
                    duotone::passport,
                    rgb(110, 86, 207),
                    rgb(186, 167, 255),
                ),
                item(
                    Destination::Licenses,
                    duotone::id_card,
                    rgb(13, 116, 206),
                    rgb(112, 184, 255),
                ),
                item(
                    Destination::Archive,
                    duotone::archive,
                    rgb(89, 99, 110),
                    rgb(176, 180, 186),
                ),
                item(
                    Destination::Trash,
                    duotone::trash,
                    rgb(206, 44, 49),
                    rgb(255, 149, 146),
                ),
            ]),
            NavGroup::Folders,
            NavGroup::Tools(vec![
                item(
                    Destination::Transfer,
                    duotone::arrow_left_right,
                    rgb(0, 144, 164),
                    rgb(76, 204, 230),
                ),
                item(
                    Destination::Send,
                    duotone::send,
                    rgb(62, 99, 221),
                    rgb(158, 177, 255),
                ),
                item(
                    Destination::Health,
                    duotone::shield,
                    rgb(33, 131, 88),
                    rgb(61, 214, 140),
                ),
                item(
                    Destination::Codes,
                    duotone::clock,
                    rgb(110, 86, 207),
                    rgb(186, 167, 255),
                ),
                item(
                    Destination::Passkeys,
                    duotone::fingerprint,
                    rgb(194, 106, 0),
                    rgb(255, 202, 88),
                ),
                item(
                    Destination::Generator,
                    duotone::wand,
                    rgb(194, 41, 138),
                    rgb(248, 146, 206),
                ),
            ]),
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
