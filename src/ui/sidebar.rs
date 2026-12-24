use super::*;
use crate::model::{Item, Page, Warden};
use crate::vault_schema::{Destination, MenuItem, NavEvent, NavGroup};
use plico_tree::prelude::*;

fn menu_button<'a>(
    label: &'a str,
    state: SelectionState,
    depth: usize,
) -> plico_tree::widgets::Button<'a> {
    let h = radix::CONTROL;
    plico_ui::sidebar_item(label, state, depth)
        .height(h)
        .min_height(h)
        .max_height(h)
}

struct NavItem<'a> {
    label: &'a str,
    accessible_name: &'a str,
    count: Option<usize>,
    depth: usize,
}

#[component]
fn nav_item(
    ui: &mut Ui,
    item: NavItem<'_>,
    selected: bool,
    disabled: bool,
    icon: impl FnOnce(&mut Ui, bool),
) -> bool {
    ui.local(
        || false,
        |focused, ui| {
            let active = selected && *focused;
            let state = SelectionState::new(selected, *focused);
            let button = menu_button(item.accessible_name, state, item.depth)
                .disabled(disabled)
                .opacity(if disabled { 0.45 } else { 1. });
            let response = effects::lit_button(ui, button, disabled, |ui| {
                icon(ui, active);
                TextRole::Body
                    .text(item.label)
                    .grow(1.)
                    .ellipsis(true)
                    .color(state.foreground(INK))
                    .weight(if selected { 500 } else { 400 })
                    .show(ui);
                if let Some(count) = item.count {
                    TextRole::Subheadline
                        .text(count.to_string())
                        .color(state.foreground(MUTED))
                        .show(ui);
                }
            });
            if *focused != response.focused() {
                *focused = response.focused();
                ui.request_rebuild();
            }
            response.clicked()
        },
    )
}

#[component]
fn nav(
    ui: &mut Ui,
    name: &str,
    tint: Color,
    label: &str,
    count: Option<usize>,
    selected: bool,
    disabled: bool,
) -> bool {
    let label = ui.msg(label);
    let item = NavItem {
        label,
        accessible_name: label,
        count,
        depth: 0,
    };
    nav_item(ui, item, selected, disabled, |ui, active| {
        let ink = if active {
            Color::OnAccent
        } else if ui.display_preferences().high_contrast {
            INK
        } else {
            tint
        };
        glyph(ui, name, radix::ICON_SIZE, ink);
    })
}
/// A collapsible sidebar section heading: a chevron and the quiet title.
#[component]
fn sidebar_section(ui: &mut Ui, label: &str, open: bool) -> bool {
    plico_ui::sidebar_header(ui.msg(label))
        .height(radix::CONTROL)
        .min_height(radix::CONTROL)
        .max_height(radix::CONTROL)
        .show_children(ui, |ui| {
            TextRole::Subheadline
                .text(ui.msg(label))
                .weight(500)
                .color(MUTED)
                .show(ui);
            spacer().show(ui);
            glyph_transition(
                ui,
                if open { "chevron-down" } else { "chevron" },
                10.,
                MUTED,
            );
        })
        .response
        .clicked()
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
fn folder_row(ui: &mut Ui, row: &FolderRow, selected: bool, disabled: bool) -> bool {
    let item = NavItem {
        label: &row.name,
        accessible_name: &row.path,
        count: (row.count > 0).then_some(row.count),
        depth: row.depth,
    };
    nav_item(ui, item, selected, disabled, |ui, active| {
        // Branches replace the folder with a disclosure in the same lane.
        column()
            .size(radix::ICON_SIZE, radix::ICON_SIZE)
            .shrink(0.)
            .center()
            .show(ui, |ui| {
                let ink = if active {
                    Color::OnAccent
                } else {
                    Color::Accent
                };
                if row.has_children {
                    glyph_transition(
                        ui,
                        if row.open { "chevron-down" } else { "chevron" },
                        10.,
                        if selected { ink } else { MUTED },
                    );
                } else {
                    glyph(ui, "folder", radix::ICON_SIZE, ink);
                }
            });
    })
}

impl Warden {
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
                scroll()
                    .width_full()
                    .height(0.)
                    .min_height(0.)
                    .grow(1.)
                    .shrink(1.)
                    .padding(padding)
                    .show(ui, |ui| {
                        for (i, group) in design.groups.iter().enumerate() {
                            column()
                                .key(std::mem::discriminant(group))
                                .width_full()
                                .shrink(0.)
                                .padding_top(if i == 0 { 0. } else { design.group_gap as f32 })
                                .show(ui, |ui| match group {
                                    NavGroup::Items(rows) => self.menu_group(ui, rows, false),
                                    NavGroup::Folders => self.folder_group(ui),
                                    NavGroup::Tools(rows) => self.menu_group(ui, rows, true),
                                });
                        }
                    });
                column()
                    .width_full()
                    .shrink(0.)
                    .padding_x(padding)
                    .padding_bottom(padding)
                    .show(ui, |ui| {
                        let email = if self.session.authenticated {
                            self.session.account_email.as_str()
                        } else {
                            "hello@example.com"
                        };
                        let initial = account_initial(email).to_string();
                        if button_base(ui.msg("Switch account"))
                            .width_full()
                            .padding(8.)
                            .gap(10.)
                            .radius(design.radius as f32)
                            .border(0., EDGE)
                            .background(Color::Rgba(0))
                            .hover_background(Color::ControlHover)
                            .disabled(self.busy)
                            .show_children(ui, |ui| {
                                avatar(&initial)
                                    .size(32.)
                                    .colors(Color::Selection, Color::Accent)
                                    .show(ui);
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(2.)
                                    .show(ui, |ui| {
                                        TextRole::Label.text(email).ellipsis(true).show(ui);
                                        let status = if self.session.offline {
                                            "Cached vault".to_owned()
                                        } else if let Some(synced) = self.session.last_sync_at {
                                            synced_label(ui, synced)
                                        } else if self.session.authenticated {
                                            "Encrypted vault".to_owned()
                                        } else {
                                            "Demo vault".to_owned()
                                        };
                                        TextRole::Subheadline
                                            .text(ui.msg(&status))
                                            .color(MUTED)
                                            .show(ui);
                                    });
                                glyph(ui, "chevron", 12., MUTED);
                            })
                            .response
                            .clicked()
                        {
                            self.accounts_modal_open = true;
                        }
                    });
            })
        });
    }

    #[component]
    fn folder_group(&mut self, ui: &mut Ui) {
        let tree = folder_nodes(&self.session.folders);
        let mut folder_rows = Vec::new();
        flatten_folders(
            &tree,
            0,
            &self.session.sidebar_closed_folders,
            &self.session.folders,
            &self.session.items,
            &mut folder_rows,
        );
        let folders_height = (2 + folder_rows.len()) as f32 * radix::CONTROL;
        if sidebar_section(ui, "Folders", self.sections.folders) {
            self.navigate(ui, NavEvent::Folders);
        }
        column()
            .width_full()
            .height(if self.sections.folders {
                folders_height
            } else {
                0.
            })
            .shrink(0.)
            .clip(true)
            .disabled(!self.sections.folders)
            .show(ui, |ui| {
                let unfiled = self
                    .session
                    .items
                    .iter()
                    .filter(|item| item.folder.is_none() && !item.deleted && !item.archived)
                    .count();
                if nav(
                    ui,
                    "folder",
                    Color::Accent,
                    "No folder",
                    Some(unfiled),
                    self.router.show(Page::Vault) && self.session.filter == "No folder",
                    self.busy || self.session.editor.is_some(),
                ) {
                    self.set_filter("No folder");
                }
                let mut toggle = None;
                let mut choose = None;
                for row in &folder_rows {
                    let selected = self.router.show(Page::Vault)
                        && self.session.filter == format!("path:{}", row.path);
                    ui.keyed(crate::model::business_key(&row.path), |ui| {
                        if folder_row(
                            ui,
                            row,
                            selected,
                            self.busy || self.session.editor.is_some(),
                        ) {
                            choose = Some(row.path.clone());
                            if row.has_children {
                                toggle = Some(row.path.clone());
                            }
                        }
                    });
                }
                if let Some(path) = toggle {
                    if !self.session.sidebar_closed_folders.remove(&path) {
                        self.session.sidebar_closed_folders.insert(path);
                    }
                    ui.request_rebuild();
                }
                if let Some(path) = choose {
                    self.set_filter(&format!("path:{path}"));
                }
                if menu_button(ui.msg("Manage folders"), SelectionState::Idle, 0)
                    .disabled(
                        !self.session.authenticated || self.busy || self.session.editor.is_some(),
                    )
                    .show_children(ui, |ui| {
                        let size = radix::ICON_SIZE;
                        glyph(ui, "folder", size, MUTED);
                        column().grow(1.).show(ui, |ui| {
                            TextRole::Body
                                .text(ui.msg("Manage folders"))
                                .color(MUTED)
                                .show(ui);
                        });
                    })
                    .response
                    .clicked()
                {
                    self.session.folders_modal_open = true;
                }
            });
    }

    #[component]
    fn menu_group(&mut self, ui: &mut Ui, rows: &[MenuItem], tools: bool) {
        let (heading, event) = if tools {
            ("Utilities", NavEvent::Tools)
        } else {
            ("Items", NavEvent::Items)
        };
        let open = |w: &Warden| {
            if tools {
                w.sections.tools
            } else {
                w.sections.items
            }
        };
        if sidebar_section(ui, heading, open(self)) {
            self.navigate(ui, event);
        }
        if !open(self) {
            return;
        }
        for item in rows {
            ui.keyed(item.target, |ui| self.menu_entry(ui, item));
        }
    }

    #[component]
    fn menu_entry(&mut self, ui: &mut Ui, entry: &MenuItem) {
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
        if matches!(target, Archive | Trash) && !self.session.authenticated {
            return;
        }
        let count = match target {
            Transfer | Send | Health | Passkeys | Generator => None,
            _ => Some(
                self.session
                    .items
                    .iter()
                    .filter(|i| match target {
                        Archive => i.archived && !i.deleted,
                        Trash => i.deleted,
                        _ if i.deleted || i.archived => false,
                        Codes => i.has_totp,
                        Favorites => i.favorite,
                        _ => kind.is_empty() || i.kind == kind,
                    })
                    .count(),
            ),
        };
        if matches!(target, Banks | Passports | Licenses)
            && self.session.filter != label
            && count == Some(0)
        {
            return;
        }
        let selected = match target {
            Send => self.router.show(Page::Send),
            Health => self.router.show(Page::Health),
            Codes => self.router.show(Page::Totp),
            Generator => self.router.show(Page::Generator),
            Transfer => self.session.transfer_modal_open,
            _ => self.router.show(Page::Vault) && self.session.filter == label,
        };
        let disabled = self.busy
            || self.session.editor.is_some()
            || (target == Passkeys && !self.session.authenticated)
            || (target == Send && self.session.transfer_dialog);
        let tint = Color::Literal(if ui.theme().is_dark() {
            entry.dark
        } else {
            entry.light
        });
        if nav(
            ui,
            entry.icon.name(),
            tint,
            label,
            count,
            selected,
            disabled,
        ) {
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
