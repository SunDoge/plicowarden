use super::*;
use crate::lucide_icons as lucide;
use crate::model::{Item, Page, Warden};
use crate::vault_schema::{Destination, MenuItem, NavEvent, NavGroup};
use plico_tree::prelude::*;

pub(super) fn surface(ui: &Ui) -> Color {
    if ui.theme().is_dark() {
        Color::Literal(0x292831)
    } else {
        Color::Literal(0xedeef4)
    }
}
const HOVER: Color = Color::ControlHover;
const SELECTED: Color = Color::ControlPressed;
const NAV_ICON_SIZE: f32 = 20.;

fn secondary_ink(ui: &Ui) -> Color {
    if ui.display_preferences().high_contrast {
        INK
    } else {
        MUTED
    }
}

// Keep the folding folder group's clip in sync with the actual row height.
fn nav_row_height(ui: &Ui) -> f32 {
    (ui.viewport_size()[1] / 20.).round().clamp(33., 36.)
}

enum NavIcon {
    Symbol(crate::vault_schema::MenuIcon),
    Disclosure(bool),
}

struct NavItem<'a> {
    label: &'a str,
    accessible_name: &'a str,
    icon: NavIcon,
    count: Option<usize>,
    depth: usize,
}

#[rustfmt::skip]
#[component]
fn nav_item(ui: &mut Ui, item: NavItem<'_>, selected: bool, disabled: bool) -> bool {
    // Navigation keeps its current destination when focus moves to the vault.
    // Nova draws an independent inset ring for keyboard focus.
    let state = SelectionState::new(selected, false);
    let high_contrast = ui.display_preferences().high_contrast;
    let secondary = if selected || high_contrast { INK } else { MUTED };
    let height = nav_row_height(ui);
    let button = shadcn::sidebar_item(item.accessible_name, state, item.depth).height(height).min_height(height)
        .max_height(height).gap(10.).padding_left(10. + item.depth as f32 * 14.).padding_right(10.).disabled(disabled)
        .opacity(if disabled { 0.45 } else { 1. });
    let button = if selected {
        button.background(ui.theme().blend(surface(ui), INK, 0.11)).hover_background(ui.theme().blend(surface(ui), INK, 0.15))
            .pressed_background(SELECTED)
    } else {
        button.background(Color::Rgba(0)).hover_background(HOVER).pressed_background(SELECTED)
    };
    button.show_children(ui, |ui| {
        let hovered = !disabled && ui.hover_within();
        let ink = if hovered { INK } else { secondary };
        match item.icon {
            NavIcon::Symbol(artwork) => menu_icon(ui, artwork, NAV_ICON_SIZE),
            NavIcon::Disclosure(open) => {
                column().square(NAV_ICON_SIZE).shrink(0.).center().show(ui, |ui| {
                    line_icon(ui, if open { &lucide::CHEVRON_DOWN } else { &lucide::CHEVRON_RIGHT }, 12.,
                        ink);
                });
            }
        }
        TextRole::Body.text(item.label).font_size(15.).line_height(22.).grow(1.).ellipsis(true)
            .color(INK).weight(if selected { 600 } else { 400 }).show(ui);
        if let Some(count) = item.count {
            TextRole::Subheadline.text(count.to_string()).font_size(13.).color(secondary).show(ui);
        }
    }).response.clicked()
}

#[rustfmt::skip]
#[component]
fn nav(
    ui: &mut Ui,
    artwork: crate::vault_schema::MenuIcon,
    label: &str,
    count: Option<usize>,
    selected: bool,
    disabled: bool,
) -> bool {
    let tr = ui.translator();
    let label = tr(label);
    nav_item(
        ui,
        NavItem {
            label,
            accessible_name: label,
            icon: NavIcon::Symbol(artwork),
            count,
            depth: 0,
        },
        selected,
        disabled,
    )
}

/// A collapsible sidebar section heading: a chevron and the quiet title.
#[rustfmt::skip]
#[component]
fn sidebar_section(ui: &mut Ui, label: &str, open: bool) -> bool {
    let tr = ui.translator();
    let ink = secondary_ink(ui);
    plico_ui::sidebar_header(tr(label)).height(32.).min_height(32.).max_height(32.)
        .padding_x(10.).gap(10.).hover_background(HOVER).pressed_background(SELECTED)
        .show_children(ui, |ui| {
            column().square(NAV_ICON_SIZE).center().show(ui, |ui| {
                line_icon(ui, if open { &lucide::CHEVRON_DOWN } else { &lucide::CHEVRON_RIGHT }, 14., ink);
            });
            TextRole::Subheadline.text(tr(label)).font_size(13.).weight(600).color(ink).show(ui);
            spacer().show(ui);
        }).response.clicked()
}

struct FolderNode {
    name: String,
    path: String,
    id: Option<String>,
    children: Vec<FolderNode>,
}

struct FolderRow {
    name: String,
    path: String,
    depth: usize,
    has_children: bool,
    open: bool,
    count: usize,
}
use crate::model::folder_path as normalized_folder_path;
fn folder_nodes(folders: &[plicowarden_sdk::service::VaultFolder]) -> Vec<FolderNode> {
    let mut roots = Vec::new();
    for folder in folders {
        let path = normalized_folder_path(&folder.name);
        let parts: Vec<&str> = path.split('/').collect();
        if !parts.is_empty() {
            insert_folder(&parts, "", Some(folder.id.as_str()), &mut roots);
        }
    }
    sort_folders(&mut roots);
    roots
}
fn insert_folder(parts: &[&str], prefix: &str, id: Option<&str>, nodes: &mut Vec<FolderNode>) {
    let Some(head) = parts.first() else { return };
    let path = if prefix.is_empty() {
        (*head).to_owned()
    } else {
        format!("{prefix}/{head}")
    };
    let index = match nodes.iter().position(|node| node.path == path) {
        Some(index) => index,
        None => {
            nodes.push(FolderNode {
                name: (*head).to_owned(),
                path: path.clone(),
                id: None,
                children: Vec::new(),
            });
            nodes.len() - 1
        }
    };
    if parts.len() == 1 {
        nodes[index].id = id.map(str::to_owned);
    } else {
        insert_folder(&parts[1..], &path, id, &mut nodes[index].children);
    }
}
fn sort_folders(nodes: &mut [FolderNode]) {
    nodes.sort_by_key(|node| node.name.to_lowercase());
    for node in nodes {
        sort_folders(&mut node.children);
    }
}
fn folder_count(
    path: &str,
    folders: &[plicowarden_sdk::service::VaultFolder],
    items: &[Item],
) -> usize {
    items
        .iter()
        .filter(|item| {
            !item.deleted
                && !item.archived
                && item.folder.as_deref().is_some_and(|id| {
                    folders
                        .iter()
                        .find(|folder| folder.id == id)
                        .is_some_and(|folder| {
                            let folder_path = normalized_folder_path(&folder.name);
                            folder_path == path || folder_path.starts_with(&format!("{path}/"))
                        })
                })
        })
        .count()
}
fn flatten_folders(
    nodes: &[FolderNode],
    depth: usize,
    closed: &std::collections::BTreeSet<String>,
    folders: &[plicowarden_sdk::service::VaultFolder],
    items: &[Item],
    rows: &mut Vec<FolderRow>,
) {
    for node in nodes {
        let open = !closed.contains(&node.path);
        rows.push(FolderRow {
            name: node.name.clone(),
            path: node.path.clone(),
            depth,
            has_children: !node.children.is_empty(),
            open,
            count: folder_count(&node.path, folders, items),
        });
        if open {
            flatten_folders(&node.children, depth + 1, closed, folders, items, rows);
        }
    }
}

#[rustfmt::skip]
#[component]
fn folder_row(ui: &mut Ui, row: &FolderRow, selected: bool, disabled: bool) -> bool {
    let icon = if row.has_children {
        NavIcon::Disclosure(row.open)
    } else {
        NavIcon::Symbol(vault_layout::FOLDER)
    };
    nav_item(
        ui,
        NavItem {
            label: &row.name,
            accessible_name: &row.path,
            icon,
            count: (row.count > 0).then_some(row.count),
            depth: row.depth,
        },
        selected,
        disabled,
    )
}

impl Warden {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show_sidebar(
        &mut self,
        ui: &mut Ui,
        interactive: bool,
        design: &crate::vault_schema::VaultLayout,
    ) {
        let padding = design.padding as f32;
        let panel = column().size_full().disabled(!interactive);
        plico_ui::SurfaceRole::Sidebar.show(ui, |ui| {
            panel.show(ui, |ui| {
                scroll().width_full().height(0.).min_height(0.).grow(1.).shrink(1.).padding(padding).show(ui, |ui| {
                    for group in &design.groups {
                        match group {
                            NavGroup::Vaults if self.session.scopes.is_empty() => continue,
                            NavGroup::Archive(_) if !self.session.authenticated => continue,
                            _ => {}
                        }
                        column().key(std::mem::discriminant(group)).width_full().shrink(0.)
                            .padding_top(if matches!(group, NavGroup::Pinned(_)) { 0. } else { design.group_gap as f32 })
                            .show(ui, |ui| match group {
                                NavGroup::Pinned(rows) => {
                                    let tr = ui.translator();
                                    row().height(28.).align(Align::Center).padding_x(10.).show(ui, |ui| {
                                        TextRole::Subheadline.text(tr("Items")).weight(600).color(secondary_ink(ui)).show(ui);
                                    });
                                    self.menu_group(ui, rows);
                                }
                                NavGroup::Vaults => self.vault_group(ui),
                                NavGroup::Items(rows) => {
                                    if sidebar_section(ui, "Categories", self.sections.items) {
                                        self.navigate(ui, NavEvent::Items);
                                    }
                                    if self.sections.items { self.menu_group(ui, rows); }
                                }
                                NavGroup::Folders => self.folder_group(ui),
                                NavGroup::Tools(rows) => {
                                    if sidebar_section(ui, "Utilities", self.sections.tools) {
                                        self.navigate(ui, NavEvent::Tools);
                                    }
                                    if self.sections.tools { self.menu_group(ui, rows); }
                                }
                                NavGroup::Archive(rows) => {
                                    box_().width_full().height(1.).background(HOVER).show(ui);
                                    self.menu_group(ui, rows);
                                }
                            });
                    }
                });
                column().width_full().shrink(0.).padding(padding).show(ui, |ui| {
                    let email = if self.session.authenticated {
                        self.session.account_email.as_str()
                    } else {
                        "hello@example.com"
                    };
                    let status = if self.session.offline {
                        "Cached vault".to_owned()
                    } else if let Some(synced) = self.session.last_sync_at {
                        synced_label(ui, synced)
                    } else if self.session.authenticated {
                        "Encrypted vault".to_owned()
                    } else {
                        "Demo vault".to_owned()
                    };

                    if account_switch(ui, email, &status, design.radius as f32, self.busy) {
                        self.accounts_modal_open = true;
                    }
                });
            })
        });
    }

    #[component]
    fn vault_group(&mut self, ui: &mut Ui) {
        if sidebar_section(ui, "Vaults", self.sections.vaults) {
            self.navigate(ui, NavEvent::Vaults);
        }
        if !self.sections.vaults {
            return;
        }
        let tr = ui.translator();
        let mut chosen = None;
        for (key, name, depth) in &self.session.scopes {
            let label = if key == "Personal vault" {
                tr("Personal vault")
            } else {
                name.as_str()
            };
            let icon = if *depth == 0 {
                vault_layout::VAULT
            } else {
                vault_layout::FOLDER
            };
            let item = NavItem {
                label,
                accessible_name: label,
                depth: *depth,
                count: None,
                icon: NavIcon::Symbol(icon),
            };
            let selected = self.session.filter == *key && self.router.show(Page::Vault);
            let disabled = self.busy || self.session.editor.is_some();
            if ui.keyed(key, |ui| nav_item(ui, item, selected, disabled)) {
                chosen = Some(key.clone());
            }
        }
        if let Some(key) = chosen {
            self.set_filter(&key);
        }
    }

    #[rustfmt::skip]
    #[component]
    fn folder_group(&mut self, ui: &mut Ui) {
        let tr = ui.translator();
        let ink = secondary_ink(ui);
        let blocked = self.busy || self.session.editor.is_some();
        row().width_full().align(Align::Center).show(ui, |ui| {
            column().width(0.).grow(1.).show(ui, |ui| {
                if sidebar_section(ui, "Folders", self.sections.folders) {
                    self.navigate(ui, NavEvent::Folders);
                }
            });
            if self.session.authenticated && button_base(tr("Manage folders")).tooltip(tr("Manage folders"))
                .square(32.).center().padding(0.).radius(6.).border(0., EDGE)
                .background(Color::Rgba(0)).hover_background(HOVER).pressed_background(SELECTED)
                .disabled(blocked).show_children(ui, |ui| {
                    line_icon(ui, &lucide::PLUS, 18., ink);
                }).response.clicked()
            {
                self.session.folders_modal_open = true;
            }
        });

        let props = FolderGroup {
            folders: &self.session.folders,
            items: &self.session.items,
            closed: &mut self.session.sidebar_closed_folders,
            active: self.router.show(Page::Vault).then_some(self.session.filter.as_str()),
            open: self.sections.folders,
            blocked,
        };
        if let Some(label) = props.show(ui) {
            self.set_filter(&label);
        }
    }

    #[rustfmt::skip]
    #[component]
    fn menu_group(&mut self, ui: &mut Ui, rows: &[MenuItem]) {
        let menu = Menu {
            items: &self.session.items,
            router: &self.router,
            filter: &self.session.filter,
            authenticated: self.session.authenticated,
            blocked: self.busy || self.session.editor.is_some(),
            transfer_open: self.session.transfer_modal_open,
            transfer_busy: self.session.transfer_dialog,
        };
        let mut chosen = None;
        for item in rows {
            ui.keyed(item.target, |ui| {
                if let Some(label) = menu.entry(ui, item) {
                    chosen = Some((item.target, label));
                }
            });
        }
        if let Some((target, label)) = chosen {
            use Destination::*;
            match target {
                Transfer => self.session.transfer_modal_open = true,
                Send => self.open_sends(),
                Health => self.open_health(),
                Codes => self.open_totp(),
                Generator => self.open_generator(),
                _ => self.set_filter(label),
            }
        }
    }
}

#[rustfmt::skip]
#[component]
fn account_switch(ui: &mut Ui, email: &str, status: &str, radius: f32, busy: bool) -> bool {
    let tr = ui.translator();
    let ink = secondary_ink(ui);
    let initial = account_initial(email).to_string();
    button_base(tr("Switch account")).width_full().padding(8.).align(Align::Center).gap(10.).radius(radius + 4.).border(1., EDGE)
        .background(ui.theme().with_alpha(INK, 0.05)).hover_background(HOVER).pressed_background(SELECTED).tooltip(email).disabled(busy).show_children(ui, |ui| {
            avatar(&initial).size(32.).colors(Color::Literal(0x555c96), Color::Literal(0xffffff)).show(ui);
            column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                TextRole::Label.text(email).color(INK).font_size(14.).ellipsis(true).show(ui);
                TextRole::Subheadline.text(tr(status)).font_size(13.).color(ink).show(ui);
            });
            line_icon(ui, &lucide::CHEVRON_DOWN, 16., ink);
        }).response.clicked()
}

struct Menu<'a> {
    items: &'a [Item],
    router: &'a plico::Router<Page>,
    filter: &'a str,
    authenticated: bool,
    blocked: bool,
    transfer_open: bool,
    transfer_busy: bool,
}

impl Menu<'_> {
    #[rustfmt::skip]
    #[component]
    fn entry(&self, ui: &mut Ui, entry: &MenuItem) -> Option<&'static str> {
        use Destination::*;
        let target = entry.target;
        let (label, kind) = match target {
            All => ("All Items", ""),
            Favorites => ("Favorites", "*"),
            Logins => ("Logins", "login"),
            Cards => ("Cards", "card"),
            Identities => ("Identities", "identity"),
            Notes => ("Secure Notes", "note"),
            Ssh => ("SSH Keys", "ssh-key"),
            Banks => ("Bank accounts", "bank-account"),
            Passports => ("Passports", "passport"),
            Licenses => ("Driver’s licenses", "drivers-license"),
            Archive => ("Archive", ""),
            Trash => ("Trash", ""),
            Transfer => ("Import / Export", ""),
            Send => ("Send", ""),
            Health => ("Vault health", ""),
            Codes => ("One-time Codes", ""),
            Passkeys => ("Passkeys", ""),
            Generator => ("Generator", ""),
        };
        if matches!(target, Archive | Trash) && !self.authenticated {
            return None;
        }
        let count = match target {
            Transfer | Send | Health | Passkeys | Generator => None,
            _ => Some(
                self.items.iter().filter(|i| match target {
                    Archive => i.archived && !i.deleted,
                    Trash => i.deleted,
                    _ if i.deleted || i.archived => false,
                    Codes => i.has_totp,
                    Favorites => i.favorite,
                    _ => kind.is_empty() || i.kind == kind,
                }).count(),
            ),
        };
        if matches!(target, Banks | Passports | Licenses)
            && self.filter != label
            && count == Some(0)
        {
            return None;
        }
        let selected = match target {
            Send => self.router.show(Page::Send),
            Health => self.router.show(Page::Health),
            Codes => self.router.show(Page::Totp),
            Generator => self.router.show(Page::Generator),
            Transfer => self.transfer_open,
            _ => self.router.show(Page::Vault) && self.filter == label,
        };
        let disabled = self.blocked
            || (target == Passkeys && !self.authenticated)
            || (target == Send && self.transfer_busy);
        nav(ui, entry.icon, label, count, selected, disabled).then_some(label)
    }
}

struct FolderGroup<'a> {
    folders: &'a [plicowarden_sdk::service::VaultFolder],
    items: &'a [Item],
    closed: &'a mut std::collections::BTreeSet<String>,
    active: Option<&'a str>,
    open: bool,
    blocked: bool,
}

impl FolderGroup<'_> {
    #[rustfmt::skip]
    #[component]
    fn show(self, ui: &mut Ui) -> Option<String> {
        let mut action = None;
        let tree = folder_nodes(self.folders);
        let mut folder_rows = Vec::new();
        flatten_folders(&tree, 0, self.closed, self.folders, self.items, &mut folder_rows);
        let folders_height = (1 + folder_rows.len()) as f32 * nav_row_height(ui);
        column().width_full().height(if self.open { folders_height } else { 0. }).shrink(0.).clip(true)
            .disabled(!self.open).show(ui, |ui| {
                let unfiled = self.items.iter().filter(|item| item.folder.is_none() && !item.deleted && !item.archived)
                    .count();
                if nav(ui, vault_layout::FOLDER, "No folder", Some(unfiled), self.active == Some("No folder"),
                    self.blocked) {
                    action = Some("No folder".into());
                }
                let mut toggle = None;
                let mut choose = None;
                for row in &folder_rows {
                    let selected = self.active.is_some_and(|value| value == format!("path:{}", row.path));
                    ui.keyed(crate::model::business_key(&row.path), |ui| {
                        if folder_row(ui, row, selected, self.blocked) {
                            choose = Some(row.path.clone());
                            if row.has_children {
                                toggle = Some(row.path.clone());
                            }
                        }
                    });
                }
                if let Some(path) = toggle {
                    if !self.closed.remove(&path) {
                        self.closed.insert(path);
                    }
                    ui.request_rebuild();
                }
                if let Some(path) = choose {
                    action = Some(format!("path:{path}"));
                }
            });
        action
    }
}
