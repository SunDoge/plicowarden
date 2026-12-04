use super::*;
use crate::model::{Item, Page, Warden};
use plico::prelude::*;

#[component]
#[rustfmt::skip]
fn nav(
    ui: &mut UiContext,
    name: &str,
    label: &str,
    count: Option<usize>,
    selected: bool,
    disabled: bool,
    tint: Color,
) -> bool {
    (quiet_nav(ui, label, selected).height(28.).min_height(28.).max_height(28.)
        .padding_x(8.).padding_y(3.).gap(8.).radius(RADIUS)
        .border(0., EDGE).justify(Justify::Start).disabled(disabled).opacity(if disabled { 0.45 } else { 1. })
        .transition(160) + |ui|
    {
        glyph(ui, name, 15., if selected { Color::Accent } else { tint });
        text(ui, label).width(0.).grow(1.).min_width(0.).ellipsis(true)
            .color(if selected { Color::Accent } else { INK })
            .weight(if selected { 600 } else { 400 });
        if let Some(count) = count {
            let label_size = ui.theme().metrics.label_size;
            text!(ui, "{count}").font_size(label_size)
                .color(if selected { Color::Accent } else { MUTED })
                .weight(if selected { 600 } else { 400 });
        }
    }).response.clicked()
}
/// A collapsible sidebar section heading: a chevron and the quiet title.
#[component]
#[rustfmt::skip]
fn sidebar_section(ui: &mut UiContext, label: &str, open: bool) -> bool {
    (button_base(ui, label).width_percent(100.).height(28.).min_height(28.).max_height(28.)
        .padding_x(10.).padding_y(3.)
        .gap(6.).radius(RADIUS).justify(Justify::Start).border(0., EDGE)
        .hover_background(Color::ControlHover) + |ui| {
        glyph(ui, if open { "chevron-down" } else { "chevron" }, 10., MUTED);
        let label_size = ui.theme().metrics.label_size;
        text(ui, label).font_size(label_size).weight(600).color(MUTED);
    }).response.clicked()
}
fn sidebar_rows_height(rows: usize) -> f32 {
    if rows == 0 {
        0.
    } else {
        rows as f32 * 28. + (rows as f32 - 1.) * 4.
    }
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
#[component]
#[rustfmt::skip]
fn folder_row(ui: &mut UiContext, row: &FolderRow, selected: bool, disabled: bool) -> bool {
    (quiet_nav(ui, row.path.as_str(), selected).height(28.)
        .min_height(28.).max_height(28.)
        .padding_left(8. + row.depth as f32 * 14.).padding_right(8.).padding_y(3.)
        .gap(7.).radius(RADIUS).border(0., EDGE).justify(Justify::Start).disabled(disabled)
        .transition(160) + |ui| {
        // Keep one leading icon lane. A disclosure chevron replaces
        // the folder glyph for branches instead of inserting a second lane
        // that indents every real folder relative to "No folder".
        column(ui).width(16.).height(16.).shrink(0.)
            .align(Align::Center).justify(Justify::Center) + |ui| {
            if row.has_children {
                glyph(ui, if row.open { "chevron-down" } else { "chevron" }, 10., if selected { Color::Accent } else { MUTED });
            } else {
                glyph(ui, "folder", 14., if selected { Color::Accent } else { MUTED });
            }
        };
        text(ui, &row.name).grow(1.)
            .color(if selected { Color::Accent } else { INK })
            .weight(if selected { 600 } else { 400 }).width(0.).min_width(0.).ellipsis(true);
        if row.count > 0 {
            let label_size = ui.theme().metrics.label_size;
            text!(ui, "{}", row.count).font_size(label_size)
                .color(if selected { Color::Accent } else { MUTED })
                .weight(if selected { 600 } else { 400 });
        }
    }).response.clicked()
}

impl Warden {
    #[component]
    #[rustfmt::skip]
    pub(super) fn sidebar_ui(&mut self, ui: &mut UiContext, width: f32, interactive: bool,
        top_reserved: bool, overlay: bool, visibility: f32) {
        let mut panel = column(ui).position(plico::Position::Relative).width(width).shrink(0.)
            .height_percent(100.).padding(0.).gap(0)
            .radius(RADIUS).corner_smoothing(1.).clip(true).opacity(visibility)
            .translate(-16. * (1. - visibility), 0.)
            .disabled(!interactive)
            .border(1., EDGE)
            .background(if overlay { Color::Panel } else { Color::Control });
        if overlay {
            panel = panel.absolute(0., 0.).elevation(Elevation::OVERLAY);
        }
        panel + |ui| {
            if top_reserved {
                row(ui).width_percent(100.)
                    .height(if self.custom_titlebar { 44_f32.max((50. / self.zoom.factor()) as f32) } else { 40. })
                    .shrink(0.).align(Align::Center).gap(10).padding_x(20) + |ui|
                {
                    if !self.custom_titlebar {
                        glyph(ui, "shield", 22., Color::Accent);
                        text(ui, "My workspace").weight(650);
                    }
                };
            }
            // The scroll port reaches the panel edge while its content keeps
            // a 10-DIP inset. The overlay thumb therefore occupies the
            // quiet outer lane instead of cutting through labels and counts.
            column(ui).width_percent(100.).height(0.).min_height(0.).grow(1.).shrink(1.)
                .scroll_y(true).padding(10.).gap(4) + |ui| {
                let items_height = sidebar_rows_height(7);
                if sidebar_section(ui, "Items", self.sidebar_items_open) {
                    self.sidebar_items_open = !self.sidebar_items_open;
                    ui.request_rebuild();
                }
                column(ui).width_percent(100.).height(if self.sidebar_items_open { items_height } else { 0. })
                    .shrink(0.).clip(true).disabled(!self.sidebar_items_open).gap(4.) + |ui| {
                    for (icon, label, kind, tint) in [
                        ("grid", "All Items", "", Color::Accent),
                        ("star", "Favorites", "*", Color::Literal(0xd97706)),
                        ("key", "Logins", "login", Color::Literal(0x0284c7)),
                        ("card", "Cards", "card", Color::Literal(0x059669)),
                        ("person", "Identities", "identity", Color::Literal(0x6366f1)),
                        ("note", "Secure Notes", "note", Color::Literal(0xea580c)),
                        ("terminal", "SSH Keys", "ssh-key", Color::Literal(0x0d9488)),
                    ] {
                        let count = self.items.iter().filter(|item| {
                            !item.deleted && !item.archived && (kind.is_empty()
                                || if kind == "*" { item.favorite } else { item.kind == kind })
                        }).count();
                        ui.keyed(label, |ui| {
                            if nav(ui, icon, label, Some(count),
                                self.router.show(Page::Vault) && self.filter == label,
                                self.busy || self.editor.is_some(), tint) {
                                self.set_filter(label);
                            }
                        });
                    }
                };
                if self.authenticated {
                    for (icon, label, archived, tint) in [
                        ("note", "Archive", true, MUTED),
                        ("folder", "Trash", false, Color::Danger),
                    ] {
                        let count = self.items.iter().filter(|i| {
                            if archived { i.archived && !i.deleted } else { i.deleted }
                        }).count();
                        ui.keyed(label, |ui| {
                            if nav(ui, icon, label, Some(count),
                                self.router.show(Page::Vault) && self.filter == label,
                                self.busy || self.editor.is_some(), tint) {
                                self.set_filter(label);
                            }
                        });
                    }
                }
                let tree = folder_nodes(&self.folders);
                let mut folder_rows = Vec::new();
                flatten_folders(&tree, 0, &self.sidebar_closed_folders, &self.folders,
                    &self.items, &mut folder_rows);
                let folders_height = sidebar_rows_height(1 + folder_rows.len() + 1);
                if sidebar_section(ui, "Folders", self.sidebar_folders_open) {
                    self.sidebar_folders_open = !self.sidebar_folders_open;
                    ui.request_rebuild();
                }
                column(ui).width_percent(100.).height(if self.sidebar_folders_open { folders_height } else { 0. })
                    .shrink(0.).clip(true).disabled(!self.sidebar_folders_open).gap(4.) + |ui| {
                    let unfiled = self.items.iter()
                        .filter(|item| item.folder.is_none() && !item.deleted && !item.archived).count();
                    if nav(ui, "folder", "No folder", Some(unfiled),
                        self.router.show(Page::Vault) && self.filter == "No folder",
                        self.busy || self.editor.is_some(), Color::Literal(0x475569)) {
                        self.set_filter("No folder");
                    }
                    let mut toggle = None;
                    let mut choose = None;
                    for row in &folder_rows {
                        let selected = self.router.show(Page::Vault)
                            && self.filter == format!("path:{}", row.path);
                        ui.keyed(crate::model::business_key(&row.path), |ui| {
                            if folder_row(ui, row, selected, self.busy || self.editor.is_some()) {
                                choose = Some(row.path.clone());
                                if row.has_children {
                                    toggle = Some(row.path.clone());
                                }
                            }
                        });
                    }
                    if let Some(path) = toggle {
                        if !self.sidebar_closed_folders.remove(&path) {
                            self.sidebar_closed_folders.insert(path);
                        }
                        ui.request_rebuild();
                    }
                    if let Some(path) = choose {
                        self.set_filter(&format!("path:{path}"));
                    }
                    if (button_base(ui, "Manage folders").width_percent(100.).height(28.)
                        .min_height(28.).max_height(28.).padding_x(10.).padding_y(3.).gap(8.)
                        .radius(RADIUS).justify(Justify::Start).border(0., EDGE)
                        .hover_background(Color::ControlHover)
                        .disabled(!self.authenticated || self.busy || self.editor.is_some()) + |ui| {
                        glyph(ui, "folder", 14., MUTED);
                        text(ui, "Manage folders").color(MUTED).grow(1.);
                    }).response.clicked()
                    {
                        self.folders_modal.open();
                    }
                };
                let utilities_height = sidebar_rows_height(4);
                if sidebar_section(ui, "Utilities", self.sidebar_utilities_open) {
                    self.sidebar_utilities_open = !self.sidebar_utilities_open;
                    ui.request_rebuild();
                }
                column(ui).width_percent(100.).height(if self.sidebar_utilities_open { utilities_height } else { 0. })
                    .shrink(0.).clip(true).disabled(!self.sidebar_utilities_open).gap(4.) + |ui| {
                    if nav(ui, "sync", "Import / Export", None, self.filter == "Import / Export",
                        self.busy || self.editor.is_some(), Color::Literal(0x0891b2)) {
                        self.transfer_modal.open();
                    }
                    let totp_count = self.items.iter()
                        .filter(|item| !item.deleted && !item.archived && item.has_totp).count();
                    if nav(ui, "clock", "One-time Codes", Some(totp_count),
                        self.router.show(Page::Totp),
                        self.busy || self.editor.is_some(), Color::Literal(0x0284c7)) {
                        self.open_totp();
                    }
                    if nav(ui, "key", "Passkeys", None,
                        self.router.show(Page::Vault) && self.filter == "Passkeys",
                        !self.authenticated || self.busy || self.editor.is_some(), Color::Literal(0x6366f1)) {
                        self.set_filter("Passkeys");
                    }
                    if nav(ui, "sliders", "Generator", None, self.router.show(Page::Generator),
                        self.busy || self.editor.is_some(), Color::Literal(0x7c3aed)) {
                        self.open_generator();
                    }
                };
            };
            column(ui).width_percent(100.).shrink(0.).padding_x(10.).padding_bottom(10.) + |ui| {
                let email = if self.authenticated { self.account_email.as_str() } else { "hello@example.com" };
                let initial = account_initial(email).to_string();
                if (button_base(ui, "Switch account").width_percent(100.).padding(8.).gap(10.)
                    .radius(RADIUS).corner_smoothing(1.).border(1., EDGE)
                    .background(Color::Panel).hover_background(Color::ControlHover)
                    .disabled(self.busy) + |ui| {
                    avatar(ui).fallback(&initial).size(32.).font_size(13).background(Color::Selection)
                        .color(Color::Accent);
                    column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
                        text(ui, email).font_size(12).weight(600).width_percent(100.).ellipsis(true);
                        let status = if self.offline {
                            "Cached vault".to_owned()
                        } else if let Some(synced) = self.last_sync_at {
                            format!("Synced {}", relative_time(unix_seconds(), synced))
                        } else if self.authenticated {
                            "Encrypted vault".to_owned()
                        } else {
                            "Demo vault".to_owned()
                        };
                        text(ui, &status).font_size(11).color(MUTED).width_percent(100.);
                    };
                    glyph(ui, "chevron", 12., MUTED);
                }).response.clicked()
                {
                    self.accounts_modal.open();
                }
            };
        };
    }
}
