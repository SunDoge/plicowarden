use super::*;
use crate::model::{Item, Page, Warden};
use plico_tree::prelude::*;

const ROW: f32 = 30.;
const GAP: f32 = 2.;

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
            let ink = SelectionInk::new(ui, active);
            let mut button = quiet_nav(item.accessible_name, selected)
                .height(ROW)
                .min_height(ROW)
                .max_height(ROW)
                .padding_left(8. + item.depth as f32 * 14.)
                .padding_right(8.)
                .padding_y(3.)
                .gap(8.)
                .radius(RADIUS)
                .border(0., EDGE)
                .justify(Justify::Start)
                .disabled(disabled)
                .opacity(if disabled { 0.45 } else { 1. });
            if selected {
                button = button.background(ink.fill).hover_background(ink.fill);
            }
            let response = effects::lit_button(ui, button, disabled, |ui| {
                icon(ui, active);
                text(item.label)
                    .grow(1.)
                    .font_size(type_size::BODY)
                    .ellipsis(true)
                    .color(ink.title)
                    .weight(if selected { 600 } else { 400 })
                    .show(ui);
                if let Some(count) = item.count {
                    text(format!("{count}"))
                        .font_size(type_size::CAPTION)
                        .color(ink.subtitle)
                        .weight(if selected { 600 } else { 400 })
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
    label: &str,
    count: Option<usize>,
    selected: bool,
    disabled: bool,
    tint: Color,
) -> bool {
    let label = ui.msg(label);
    let item = NavItem {
        label,
        accessible_name: label,
        count,
        depth: 0,
    };
    nav_item(ui, item, selected, disabled, |ui, active| {
        column()
            .width(20.)
            .height(20.)
            .shrink(0.)
            .position(plico::Position::Relative)
            .radius(6.)
            .align(Align::Center)
            .justify(Justify::Center)
            .background(if name == "folder" {
                Color::Rgba(0)
            } else {
                tint
            })
            .show(ui, |ui| {
                if name == "folder" {
                    glyph(
                        ui,
                        name,
                        18.,
                        if active {
                            Color::Literal(0xffffff)
                        } else {
                            tint
                        },
                    );
                } else {
                    effects::tint_finish(ui, tint, 6., 0.8);
                    glyph(ui, name, 14., Color::Literal(0xffffff));
                }
            });
    })
}
/// A collapsible sidebar section heading: a chevron and the quiet title.
#[component]
fn sidebar_section(ui: &mut Ui, label: &str, open: bool) -> bool {
    button_base(ui.msg(label))
        .width_full()
        .height(ROW)
        .min_height(ROW)
        .max_height(ROW)
        .padding_x(10.)
        .padding_y(3.)
        .gap(6.)
        .radius(RADIUS)
        .align(Align::Center)
        .justify(Justify::Start)
        .border(0., EDGE)
        .hover_background(Color::ControlHover)
        .show_children(ui, |ui| {
            glyph_transition(
                ui,
                if open { "chevron-down" } else { "chevron" },
                10.,
                MUTED,
            );

            text(ui.msg(label))
                .font_size(type_size::CAPTION)
                .weight(600)
                .color(MUTED)
                .show(ui);
        })
        .response
        .clicked()
}
fn sidebar_rows_height(rows: usize) -> f32 {
    if rows == 0 {
        0.
    } else {
        rows as f32 * ROW + (rows as f32 - 1.) * GAP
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
            .width(20.)
            .height(20.)
            .shrink(0.)
            .align(Align::Center)
            .justify(Justify::Center)
            .show(ui, |ui| {
                let ink = if active {
                    Color::Literal(0xffffff)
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
                    glyph(ui, "folder", 18., ink);
                }
            });
    })
}

impl Warden {
    #[component]
    pub(super) fn show_sidebar(
        &mut self,
        ui: &mut Ui,
        width: f32,
        interactive: bool,
        top_reserved: bool,
        overlay: bool,
        visibility: f32,
    ) {
        let mut panel = column()
            .position(plico::Position::Relative)
            .width(width)
            .shrink(0.)
            .height_full()
            .padding(0.)
            .gap(0.)
            .radius(if overlay { RADIUS } else { 0. })
            .clip(true)
            .opacity(visibility)
            .translate(-16. * (1. - visibility), 0.)
            .disabled(!interactive)
            .border(if overlay { 1. } else { 0. }, EDGE)
            .background(if overlay {
                Color::Panel
            } else {
                Color::Surface
            });
        if overlay {
            panel = panel.absolute(0., 0.).elevation(Elevation::OVERLAY);
        } else if self.glass_chrome(ui) {
            panel = panel.material(self.window_material(ui, false));
        }
        panel.show(ui, |ui| {
            if top_reserved {
                row()
                    .width_full()
                    .height(if self.custom_titlebar {
                        44_f32.max((50. / self.zoom.factor()) as f32)
                    } else {
                        40.
                    })
                    .shrink(0.)
                    .align(Align::Center)
                    .gap(10.)
                    .padding_x(20.)
                    .show(ui, |ui| {
                        if !self.custom_titlebar {
                            glyph(ui, "shield", 22., Color::Accent);
                            text(ui.msg("My workspace")).weight(650).show(ui);
                        }
                    });
            }
            // The scroll port reaches the panel edge while its content keeps
            // a 10-DIP inset. The overlay thumb therefore occupies the
            // quiet outer lane instead of cutting through labels and counts.
            scroll()
                .width_full()
                .height(0.)
                .min_height(0.)
                .grow(1.)
                .shrink(1.)
                .padding(10.)
                .gap(GAP)
                .show(ui, |ui| {
                    let extra = [
                        (
                            "card",
                            "Bank accounts",
                            "bank-account",
                            Color::Literal(0x24866c),
                        ),
                        ("note", "Passports", "passport", Color::Literal(0x4a71bc)),
                        (
                            "person",
                            "Driver’s licenses",
                            "drivers-license",
                            Color::Literal(0x7d62bc),
                        ),
                    ]
                    .into_iter()
                    .filter(|(_, label, kind, _)| {
                        self.filter == *label
                            || self
                                .items
                                .iter()
                                .any(|i| !i.deleted && !i.archived && i.kind == *kind)
                    })
                    .collect::<Vec<_>>();
                    let items_height = sidebar_rows_height(7 + extra.len());
                    if sidebar_section(ui, "Items", self.sidebar_items_open) {
                        self.sidebar_items_open = !self.sidebar_items_open;
                        ui.request_rebuild();
                    }
                    column()
                        .width_full()
                        .height(if self.sidebar_items_open {
                            items_height
                        } else {
                            0.
                        })
                        .shrink(0.)
                        .clip(true)
                        .disabled(!self.sidebar_items_open)
                        .gap(GAP)
                        .show(ui, |ui| {
                            for (icon, label, kind, tint) in [
                                ("grid", "All Items", "", Color::Literal(0x3676e8)),
                                ("star", "Favorites", "*", Color::Literal(0xe99505)),
                                ("key", "Logins", "login", Color::Literal(0x217de5)),
                                ("card", "Cards", "card", Color::Literal(0x24a45a)),
                                ("person", "Identities", "identity", Color::Literal(0x9254d9)),
                                ("note", "Secure Notes", "note", Color::Literal(0xe47714)),
                                ("terminal", "SSH Keys", "ssh-key", Color::Literal(0x687b90)),
                            ]
                            .into_iter()
                            .chain(extra)
                            {
                                let count = self
                                    .items
                                    .iter()
                                    .filter(|item| {
                                        !item.deleted
                                            && !item.archived
                                            && (kind.is_empty()
                                                || if kind == "*" {
                                                    item.favorite
                                                } else {
                                                    item.kind == kind
                                                })
                                    })
                                    .count();
                                ui.keyed(label, |ui| {
                                    if nav(
                                        ui,
                                        icon,
                                        label,
                                        Some(count),
                                        self.router.show(Page::Vault) && self.filter == label,
                                        self.busy || self.editor.is_some(),
                                        tint,
                                    ) {
                                        self.set_filter(label);
                                    }
                                });
                            }
                        });
                    if self.authenticated {
                        for (icon, label, archived, tint) in [
                            ("archive", "Archive", true, Color::Literal(0x70717a)),
                            ("trash", "Trash", false, Color::Literal(0xd53b46)),
                        ] {
                            let count = self
                                .items
                                .iter()
                                .filter(|i| {
                                    if archived {
                                        i.archived && !i.deleted
                                    } else {
                                        i.deleted
                                    }
                                })
                                .count();
                            ui.keyed(label, |ui| {
                                if nav(
                                    ui,
                                    icon,
                                    label,
                                    Some(count),
                                    self.router.show(Page::Vault) && self.filter == label,
                                    self.busy || self.editor.is_some(),
                                    tint,
                                ) {
                                    self.set_filter(label);
                                }
                            });
                        }
                    }
                    let tree = folder_nodes(&self.folders);
                    let mut folder_rows = Vec::new();
                    flatten_folders(
                        &tree,
                        0,
                        &self.sidebar_closed_folders,
                        &self.folders,
                        &self.items,
                        &mut folder_rows,
                    );
                    let folders_height = sidebar_rows_height(1 + folder_rows.len() + 1);
                    if sidebar_section(ui, "Folders", self.sidebar_folders_open) {
                        self.sidebar_folders_open = !self.sidebar_folders_open;
                        ui.request_rebuild();
                    }
                    column()
                        .width_full()
                        .height(if self.sidebar_folders_open {
                            folders_height
                        } else {
                            0.
                        })
                        .shrink(0.)
                        .clip(true)
                        .disabled(!self.sidebar_folders_open)
                        .gap(GAP)
                        .show(ui, |ui| {
                            let unfiled = self
                                .items
                                .iter()
                                .filter(|item| {
                                    item.folder.is_none() && !item.deleted && !item.archived
                                })
                                .count();
                            if nav(
                                ui,
                                "folder",
                                "No folder",
                                Some(unfiled),
                                self.router.show(Page::Vault) && self.filter == "No folder",
                                self.busy || self.editor.is_some(),
                                Color::Accent,
                            ) {
                                self.set_filter("No folder");
                            }
                            let mut toggle = None;
                            let mut choose = None;
                            for row in &folder_rows {
                                let selected = self.router.show(Page::Vault)
                                    && self.filter == format!("path:{}", row.path);
                                ui.keyed(crate::model::business_key(&row.path), |ui| {
                                    if folder_row(
                                        ui,
                                        row,
                                        selected,
                                        self.busy || self.editor.is_some(),
                                    ) {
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
                            if button_base(ui.msg("Manage folders"))
                                .width_full()
                                .height(ROW)
                                .min_height(ROW)
                                .max_height(ROW)
                                .padding_x(10.)
                                .padding_y(3.)
                                .gap(8.)
                                .radius(RADIUS)
                                .align(Align::Center)
                                .justify(Justify::Start)
                                .border(0., EDGE)
                                .hover_background(Color::ControlHover)
                                .disabled(!self.authenticated || self.busy || self.editor.is_some())
                                .show_children(ui, |ui| {
                                    glyph(ui, "folder", 14., MUTED);
                                    column().grow(1.).show(ui, |ui| {
                                        text(ui.msg("Manage folders"))
                                            .font_size(type_size::BODY)
                                            .color(MUTED)
                                            .show(ui);
                                    });
                                })
                                .response
                                .clicked()
                            {
                                self.folders_modal_open = true;
                            }
                        });
                    let utilities_height = sidebar_rows_height(6);
                    if sidebar_section(ui, "Utilities", self.sidebar_utilities_open) {
                        self.sidebar_utilities_open = !self.sidebar_utilities_open;
                        ui.request_rebuild();
                    }
                    column()
                        .width_full()
                        .height(if self.sidebar_utilities_open {
                            utilities_height
                        } else {
                            0.
                        })
                        .shrink(0.)
                        .clip(true)
                        .disabled(!self.sidebar_utilities_open)
                        .gap(GAP)
                        .show(ui, |ui| {
                            if nav(
                                ui,
                                "sync",
                                "Import / Export",
                                None,
                                self.filter == "Import / Export",
                                self.busy || self.editor.is_some(),
                                Color::Literal(0x0891b2),
                            ) {
                                self.transfer_modal_open = true;
                            }
                            if nav(
                                ui,
                                "mail",
                                "Send",
                                None,
                                self.router.show(Page::Send),
                                self.busy || self.editor.is_some() || self.transfer_dialog,
                                Color::Literal(0x217de5),
                            ) {
                                self.open_sends();
                            }
                            if nav(
                                ui,
                                "shield",
                                "Vault health",
                                None,
                                self.router.show(Page::Health),
                                self.busy || self.editor.is_some(),
                                Color::Literal(0xdb4759),
                            ) {
                                self.open_health();
                            }
                            let totp_count = self
                                .items
                                .iter()
                                .filter(|item| !item.deleted && !item.archived && item.has_totp)
                                .count();
                            if nav(
                                ui,
                                "clock",
                                "One-time Codes",
                                Some(totp_count),
                                self.router.show(Page::Totp),
                                self.busy || self.editor.is_some(),
                                Color::Literal(0x217de5),
                            ) {
                                self.open_totp();
                            }
                            if nav(
                                ui,
                                "key",
                                "Passkeys",
                                None,
                                self.router.show(Page::Vault) && self.filter == "Passkeys",
                                !self.authenticated || self.busy || self.editor.is_some(),
                                Color::Literal(0x9254d9),
                            ) {
                                self.set_filter("Passkeys");
                            }
                            if nav(
                                ui,
                                "sliders",
                                "Generator",
                                None,
                                self.router.show(Page::Generator),
                                self.busy || self.editor.is_some(),
                                Color::Literal(0x078fa6),
                            ) {
                                self.open_generator();
                            }
                        });
                });
            column()
                .width_full()
                .shrink(0.)
                .padding_x(10.)
                .padding_bottom(10.)
                .show(ui, |ui| {
                    let email = if self.authenticated {
                        self.account_email.as_str()
                    } else {
                        "hello@example.com"
                    };
                    let initial = account_initial(email).to_string();
                    if button_base(ui.msg("Switch account"))
                        .width_full()
                        .padding(8.)
                        .gap(10.)
                        .radius(RADIUS)
                        .corner_smoothing(1.)
                        .border(0., EDGE)
                        .background(Color::Rgba(0))
                        .hover_background(Color::ControlHover)
                        .disabled(self.busy)
                        .show_children(ui, |ui| {
                            avatar(&initial)
                                .size(30.)
                                .colors(Color::Selection, Color::Accent)
                                .show(ui);
                            column()
                                .width(0.)
                                .grow(1.)
                                .min_width(0.)
                                .gap(2.)
                                .show(ui, |ui| {
                                    text(email)
                                        .font_size(type_size::BODY)
                                        .weight(600)
                                        .ellipsis(true)
                                        .show(ui);
                                    let status = if self.offline {
                                        "Cached vault".to_owned()
                                    } else if let Some(synced) = self.last_sync_at {
                                        format!("Synced {}", relative_time(unix_seconds(), synced))
                                    } else if self.authenticated {
                                        "Encrypted vault".to_owned()
                                    } else {
                                        "Demo vault".to_owned()
                                    };
                                    text(ui.msg(&status))
                                        .font_size(type_size::CAPTION)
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
        });
    }
}
