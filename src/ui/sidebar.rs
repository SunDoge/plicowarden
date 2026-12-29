use super::*;
use crate::model::{Item, Page, Warden};
use crate::vault_schema::{Destination, MenuItem, NavEvent, NavGroup};
use plico_kubai::{duotone, icon as kubai};
use plico_tree::prelude::*;

enum NavIcon {
    Duotone(&'static duotone::Icon, Color),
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
    let theme = *ui.theme();
    let high_contrast = ui.display_preferences().high_contrast;
    let accent = if high_contrast { INK } else { Color::AccentHover };
    let emphasis = selected || high_contrast;
    let secondary = if emphasis { accent } else { MUTED };
    let button = plico_ui::nova::sidebar_item(item.accessible_name, state, item.depth).disabled(disabled)
        .opacity(if disabled { 0.45 } else { 1. });
    let button = if selected {
        button.background(theme.blend(Color::Panel, Color::Accent, 0.16))
            .hover_background(theme.blend(Color::Panel, Color::Accent, 0.20))
            .pressed_background(theme.blend(Color::Panel, Color::Accent, 0.22))
    } else {
        button.hover_background(Color::Panel).pressed_background(Color::ControlPressed)
    };
    button.show_children(ui, |ui| {
        let hovered = !disabled && ui.hover_within();
        match item.icon {
            NavIcon::Duotone(artwork, tint) => {
                let base = if emphasis { accent } else { tint };
                let ink = if hovered { theme.blend(base, INK, 0.16) } else { base };
                kubai(artwork).square(radix::ICON_SIZE).color(ink).hovered(hovered).show(ui);
            }
            NavIcon::Disclosure(open) => {
                column().square(radix::ICON_SIZE).shrink(0.).center().show(ui, |ui| {
                    glyph_transition(ui, if open { "chevron-down" } else { "chevron" }, 10.,
                        if hovered && !selected { INK } else { secondary });
                });
            }
        }
        TextRole::Body.text(item.label).grow(1.).ellipsis(true).color(if selected { accent } else { INK })
            .weight(if selected { 500 } else { 400 }).show(ui);
        if let Some(count) = item.count {
            TextRole::Subheadline.text(count.to_string()).color(secondary).show(ui);
        }
    }).response.clicked()
}

#[rustfmt::skip]
#[component]
fn nav(
    ui: &mut Ui,
    artwork: crate::vault_schema::MenuIcon,
    tint: Color,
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
            icon: NavIcon::Duotone(artwork(), tint),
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
    plico_ui::sidebar_header(tr(label)).height(radix::CONTROL).min_height(radix::CONTROL)
        .max_height(radix::CONTROL).show_children(ui, |ui| {
            TextRole::Subheadline.text(tr(label)).weight(500).color(MUTED).show(ui);
            spacer().show(ui);
            glyph_transition(ui, if open { "chevron-down" } else { "chevron" }, 10., MUTED);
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
        NavIcon::Duotone(duotone::folder(), Color::Accent)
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
                    for (i, group) in design.groups.iter().enumerate() {
                        column().key(std::mem::discriminant(group)).width_full().shrink(0.)
                            .padding_top(if i == 0 { 0. } else { design.group_gap as f32 })
                            .show(ui, |ui| match group {
                            NavGroup::Items(rows) => self.menu_group(ui, rows, false),
                            NavGroup::Folders => self.folder_group(ui),
                            NavGroup::Tools(rows) => self.menu_group(ui, rows, true),
                        });
                    }
                });
                column().width_full().shrink(0.).padding_x(padding).padding_bottom(padding).show(ui, |ui| {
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

    #[rustfmt::skip]
    #[component]
    fn folder_group(&mut self, ui: &mut Ui) {
        if sidebar_section(ui, "Folders", self.sections.folders) {
            self.navigate(ui, NavEvent::Folders);
        }

        let props = FolderGroup {
            folders: &self.session.folders,
            items: &self.session.items,
            closed: &mut self.session.sidebar_closed_folders,
            active: self.router.show(Page::Vault).then_some(self.session.filter.as_str()),
            open: self.sections.folders,
            blocked: self.busy || self.session.editor.is_some(),
            authenticated: self.session.authenticated,
        };
        match props.show(ui) {
            Some(FolderAction::Filter(label)) => self.set_filter(&label),
            Some(FolderAction::Manage) => self.session.folders_modal_open = true,
            None => {}
        }
    }

    #[rustfmt::skip]
    #[component]
    fn menu_group(&mut self, ui: &mut Ui, rows: &[MenuItem], tools: bool) {
        let (heading, event) = if tools { ("Utilities", NavEvent::Tools) } else { ("Items", NavEvent::Items) };
        let open = |w: &Warden| {
            if tools { w.sections.tools } else { w.sections.items }
        };
        if sidebar_section(ui, heading, open(self)) {
            self.navigate(ui, event);
        }
        if !open(self) {
            return;
        }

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
    let initial = account_initial(email).to_string();
    button_base(tr("Switch account")).width_full().padding(8.).gap(10.).radius(radius).border(0., EDGE)
        .background(Color::Rgba(0)).hover_background(Color::ControlHover).disabled(busy).show_children(ui, |ui| {
            avatar(&initial).size(32.).colors(Color::Selection, Color::Accent).show(ui);
            column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
                TextRole::Label.text(email).ellipsis(true).show(ui);
                TextRole::Subheadline.text(tr(status)).color(MUTED).show(ui);
            });
            glyph(ui, "chevron", 12., MUTED);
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
        let tint = Color::Literal(if ui.theme().is_dark() { entry.dark } else { entry.light });
        nav(ui, entry.icon, tint, label, count, selected, disabled).then_some(label)
    }
}

enum FolderAction {
    Filter(String),
    Manage,
}

struct FolderGroup<'a> {
    folders: &'a [plicowarden_sdk::service::VaultFolder],
    items: &'a [Item],
    closed: &'a mut std::collections::BTreeSet<String>,
    active: Option<&'a str>,
    open: bool,
    blocked: bool,
    authenticated: bool,
}

impl FolderGroup<'_> {
    #[rustfmt::skip]
    #[component]
    fn show(self, ui: &mut Ui) -> Option<FolderAction> {
        let mut action = None;
        let tree = folder_nodes(self.folders);
        let mut folder_rows = Vec::new();
        flatten_folders(&tree, 0, self.closed, self.folders, self.items, &mut folder_rows);
        let folders_height = (2 + folder_rows.len()) as f32 * radix::CONTROL;
        column().width_full().height(if self.open { folders_height } else { 0. }).shrink(0.).clip(true)
            .disabled(!self.open).show(ui, |ui| {
                let unfiled = self.items.iter().filter(|item| item.folder.is_none() && !item.deleted && !item.archived)
                    .count();
                if nav(ui, duotone::folder, Color::Accent, "No folder", Some(unfiled),
                    self.active == Some("No folder"), self.blocked) {
                    action = Some(FolderAction::Filter("No folder".into()));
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
                    action = Some(FolderAction::Filter(format!("path:{path}")));
                }
                if nav(ui, duotone::folder_open, MUTED, "Manage folders", None, false,
                    !self.authenticated || self.blocked) {
                    action = Some(FolderAction::Manage);
                }
            });
        action
    }
}
