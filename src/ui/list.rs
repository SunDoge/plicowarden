use super::*;
use crate::model::{Item, Page, Warden};
use plico::prelude::*;

/// Compact list-header icon toggle. Keeps the search input unclipped at the
/// 300 px compact list width and surfaces active sort/bulk state clearly.
#[component]
#[rustfmt::skip]
fn list_tool(ui: &mut UiContext, name: &str, label: &str, active: bool, disabled: bool) -> bool {
    tooltip(ui, label).children(|ui| {
        (button_base(ui, label).width(28.).min_width(28.).max_width(28.).height(28.).min_height(28.).max_height(28.)
            .shrink(0.).padding(6.).radius(RADIUS).corner_smoothing(1.)
            .background(if active { Color::ControlPressed } else { Color::Panel })
            .background_alpha(if active { 1. } else { 0. })
            .hover_background(if active { Color::ControlPressed } else { Color::ControlHover })
            .disabled(disabled) + |ui|
        {
            glyph(ui, name, 15., if active { INK } else { ICON });
        }).response.clicked()
    }).inner
}
fn display_filter_label(filter: &str) -> String {
    filter
        .strip_prefix("path:")
        .unwrap_or(filter)
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" › ")
}
fn kind_group_label(kind: &str) -> &'static str {
    match kind {
        "login" => "Logins",
        "card" => "Cards",
        "identity" => "Identities",
        "note" => "Secure notes",
        "ssh-key" => "SSH keys",
        _ => "Other",
    }
}

fn item_group_label(item: &Item, sort_by_type: bool) -> String {
    if sort_by_type {
        kind_group_label(&item.kind).to_owned()
    } else {
        item.name
            .chars()
            .next()
            .map(|character| character.to_uppercase().next().unwrap_or(character))
            .filter(|character| character.is_alphanumeric())
            .unwrap_or('#')
            .to_string()
    }
}

impl Warden {
    #[component]
    #[rustfmt::skip]
    pub(super) fn empty_vault(&mut self, ui: &mut UiContext) {
        text(ui, "Your vault is empty").font_size(16).weight(650);
        if self.authenticated {
            text(ui, "Create your first item. It is encrypted before it leaves this device.")
                .font_size(12).color(MUTED).width_percent(100.);
            if button(ui).icon(crate::icons::get("plus")).text("Add item")
                .primary().disabled(self.busy).clicked()
            {
                self.editor = Some(crate::model::Editor::new());
                ui.request_rebuild();
            }
        }
    }
    #[component]
    #[rustfmt::skip]
    fn empty_item_list(&mut self, ui: &mut UiContext, has_query: bool, has_filter: bool) {
        let heading = if has_query || !has_filter {
            "No matching items".to_owned()
        } else {
            format!("No items in {}", display_filter_label(&self.filter))
        };
        column(ui).width_percent(100.).padding_y(28.).padding_x(8.)
            .align(Align::Center).gap(10.) + |ui| {
            column(ui).width(38.).height(38.).radius(19.)
                .background(Color::Control).border(1., EDGE)
                .align(Align::Center).justify(Justify::Center) + |ui| {
                glyph(ui, if has_query { "search" } else { "folder" }, 16., MUTED);
            };
            text(ui, &heading).font_size(13).weight(600).color(INK);
            text(
                ui,
                if has_query {
                    "Try a different keyword or clear the filter."
                } else {
                    "Nothing saved in this category yet."
                },
            ).font_size(12).color(MUTED);
            row(ui).gap(8.).wrap(true).justify(Justify::Center).padding_top(4.) + |ui| {
                if has_query
                    && button(ui).text("Clear search").height(28.).radius(RADIUS)
                        .background(Color::Control).border(1., EDGE).clicked()
                {
                    self.clear_search();
                    ui.request_rebuild();
                }
                if has_filter
                    && button(ui).text("Show all items").height(28.).radius(RADIUS)
                        .background(Color::Control).border(1., EDGE).clicked()
                {
                    self.set_filter("All Items");
                    ui.request_rebuild();
                }
            };
        };
    }
    #[component]
    #[rustfmt::skip]
    pub(super) fn item_list(&mut self, ui: &mut UiContext, visible: &[Item], width: f32, hide_detail: bool) {
        list_surface(ui).width(width).shrink(0.).height_percent(100.).clip(true) + |ui| {
            column(ui).width_percent(100.).shrink(0.).padding_x(10.).padding_top(10.).padding_bottom(6.).gap(6.) + |ui| {
                let placeholder = "Filter items…";
                let mut search_cleared = false;
                column(ui).width_percent(100.) + |ui| {
                    let response = search_field(ui, "Search all vaults", placeholder, &mut self.query);
                    if response.changed() && self.query.is_empty() {
                        search_cleared = true;
                    }
                };
                if search_cleared {
                    self.clear_search();
                    ui.request_rebuild();
                }
                let has_filter = self.filter != "All Items";
                let has_query = !self.query.trim().is_empty();
                let label = display_filter_label(&self.filter);
                let noun = match (has_query, visible.len()) {
                    (true, 1) => "match",
                    (true, _) => "matches",
                    (false, 1) => "item",
                    (false, _) => "items",
                };
                row(ui).width_percent(100.).height(28.).align(Align::Center).gap(6.) + |ui| {
                    if has_filter {
                        let chip_text_max = (width - 176.).max(56.);
                        if (button_base(ui, "Clear filter").height(22.)
                            .padding_x(8.).gap(5.).radius(RADIUS).border(1., Color::Border)
                            .background(Color::Control).hover_background(Color::ControlHover)
                            .justify(Justify::Start) + |ui| {
                            text(ui, &label).font_size(11).weight(600)
                                .max_width(chip_text_max).ellipsis(true);
                            glyph(ui, "close", 9., MUTED);
                        }).response.clicked()
                        {
                            self.set_filter("All Items");
                            ui.request_rebuild();
                        }
                    }
                    text(ui, format!("{} {noun}", visible.len())).font_size(11).color(MUTED).shrink(0.);
                    column(ui).width(0.).grow(1.).end();
                    row(ui).shrink(0.).align(Align::Center).gap(4.) + |ui| {
                        let sort_label = if self.sort_by_type {
                            "Type"
                        } else if self.ascending {
                            "A–Z"
                        } else {
                            "Z–A"
                        };
                        if (button_base(ui, "Reverse sort").height(24.).padding_x(7.).gap(4.)
                            .radius(6.).border(1., EDGE)
                            .background(if !self.ascending { Color::Selection } else { Color::Control })
                            .hover_background(Color::ControlHover)
                            .align(Align::Center).justify(Justify::Center) + |ui| {
                            glyph(ui, "sort", 12., if !self.ascending { Color::Accent } else { MUTED });
                            text(ui, sort_label).font_size(11).weight(600)
                                .color(if !self.ascending { Color::Accent } else { MUTED });
                        }).response.clicked()
                        {
                            self.ascending = !self.ascending;
                        }
                        if list_tool(ui, "sliders", if self.sort_by_type {
                            "Sort by name"
                        } else {
                            "Sort by type"
                        }, self.sort_by_type, false) {
                            self.sort_by_type = !self.sort_by_type;
                        }
                        if list_tool(ui, "check", "Bulk selection", self.bulk_mode, self.busy || self.editor.is_some()) {
                            self.bulk_mode = !self.bulk_mode;
                            self.bulk_selected.clear();
                        }
                    };
                };
            };
            column(ui).width_percent(100.).height(1.).shrink(0.).background(EDGE).end();
            let has_filter = self.filter != "All Items";
            let has_query = !self.query.trim().is_empty();
            if visible.is_empty() && self.editor.is_none() && self.router.show(Page::Vault) {
                if !self.items.is_empty() || hide_detail {
                    column(ui).width_percent(100.).height(0.).grow(1.)
                        .scroll_y(true).padding_x(14.).padding_top(12.).padding_bottom(48.).gap(4.) + |ui| {
                        if self.items.is_empty() {
                            self.empty_vault(ui);
                        } else {
                            self.empty_item_list(ui, has_query, has_filter);
                        }
                    };
                }
            } else {
                self.item_rows(ui, visible);
            }
            };
    }
    #[component]
    #[rustfmt::skip]
    fn item_rows(&mut self, ui: &mut UiContext, visible: &[Item]) {
        let mounted = ui.state(|| false);
        let reveal = (std::mem::take(&mut self.reveal_list_selection) || !mounted.get())
            .then(|| visible.iter().position(|item| item.id == self.selected))
            .flatten();
        mounted.set(true);
        let sort_by_type = self.sort_by_type;
        variable_virtual_list(ui, visible.len(), 70.)
            .key(crate::model::business_key(&format!("list:{}", self.filter)))
            .width_percent(100.).height(700.).fill().overscan(2).reveal(reveal).rows(
                        |index| crate::model::business_key(&visible[index].id),
                        |ui, index| {
                            let item = &visible[index];
                            let group_label = item_group_label(item, sort_by_type);
                            let group_start = index == 0
                                || item_group_label(&visible[index - 1], sort_by_type) != group_label;
                            column(ui).width_percent(100.).shrink(0.).padding_x(6) + |ui| {
                                if group_start {
                                    row(ui).width_percent(100.).height(26.).shrink(0.).padding_x(8)
                                        .align(Align::Center) + |ui| {
                                        let label_size = ui.theme().metrics.label_size;
                                        text(ui, &group_label).font_size(label_size).weight(600).color(MUTED);
                                    };
                                }
                            let selected = self.selected == item.id;
                            let mut clicked = false;
                            let mut ctx_command: Option<String> = None;
                            row(ui).width_percent(100.).height(64.).shrink(0.).gap(6).align(Align::Start) + |ui| {
                                if self.bulk_mode {
                                    let checked = self.bulk_selected.contains(&item.id);
                                    if (button_base(
                                        ui,
                                        format!("Toggle bulk selection for {}", item.name),
                                    ).width(22.).height(22.).radius(RADIUS).padding(2).border(1., Color::Border)
                                        .selected(checked)
                                        .background(if checked { Color::Accent } else { Color::Control })
                                        .disabled(self.busy) + |ui|
                                    {
                                        if checked {
                                            glyph(ui, "check", 16., Color::OnAccent);
                                        }
                                    }).response.clicked()
                                    {
                                        if checked {
                                            self.bulk_selected.remove(&item.id);
                                        } else if self.bulk_selected.len() < 500 {
                                            self.bulk_selected.insert(item.id.clone());
                                        }
                                    }
                                }
                                clicked =
                                    (button_base(ui, format!("Select {}", item.name)).width(0.).grow(1.)
                                        .min_width(0.).height(56.).padding(9.).gap(12.).justify(Justify::Start)
                                        .radius(RADIUS).corner_smoothing(1.)
                                        .border(if selected { 1. } else { 0. }, Color::Literal(0xc7dbfb))
                                        .background(Color::Selection)
                                        .background_alpha(if selected { 1. } else { 0. })
                                        .hover_background(if selected { Color::Selection } else { Color::ControlHover })
                                        .disabled(self.busy || self.editor.is_some()) + |ui|
                                    {
                                        let can_act = self.authenticated && !self.busy && self.editor.is_none();
                                        if let Some(choice) = ui.context_menu(|| {
                                            let mut items = Vec::new();
                                            items.push(plico::ContextMenuItem::Item {
                                                id: "open".into(),
                                                label: "Open".into(),
                                                enabled: true,
                                                checked: false,
                                            });
                                            items.push(plico::ContextMenuItem::Item {
                                                id: "copy-id".into(),
                                                label: "Copy item ID".into(),
                                                enabled: true,
                                                checked: false,
                                            });
                                            if !item.deleted && item.kind == "login" {
                                                items.push(plico::ContextMenuItem::Separator);
                                                if !item.user.is_empty() {
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "copy-username".into(),
                                                        label: "Copy username".into(),
                                                        enabled: can_act,
                                                        checked: false,
                                                    });
                                                }
                                                items.push(plico::ContextMenuItem::Item {
                                                    id: "copy-password".into(),
                                                    label: "Copy password".into(),
                                                    enabled: can_act,
                                                    checked: false,
                                                });
                                                if item.has_totp {
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "copy-totp".into(),
                                                        label: "Copy verification code".into(),
                                                        enabled: can_act,
                                                        checked: false,
                                                    });
                                                }
                                            }
                                            if can_act {
                                                items.push(plico::ContextMenuItem::Separator);
                                                if item.deleted {
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "restore".into(),
                                                        label: "Restore".into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "purge".into(),
                                                        label: "Delete permanently…".into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                } else {
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "edit".into(),
                                                        label: "Edit".into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: if item.favorite { "unfavorite" } else { "favorite" }.into(),
                                                        label: if item.favorite {
                                                            "Remove from favorites"
                                                        } else {
                                                            "Add to favorites"
                                                        }.into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "move".into(),
                                                        label: "Move to folder…".into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "clone".into(),
                                                        label: "Clone".into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: if item.archived { "unarchive" } else { "archive" }.into(),
                                                        label: if item.archived { "Unarchive" } else { "Archive" }.into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                    items.push(plico::ContextMenuItem::Separator);
                                                    items.push(plico::ContextMenuItem::Item {
                                                        id: "trash".into(),
                                                        label: "Move to trash…".into(),
                                                        enabled: true,
                                                        checked: false,
                                                    });
                                                }
                                            }
                                            items
                                        }) {
                                            ctx_command = Some(choice.command);
                                        }
                                        brand(ui, item, 36.);
                                        column(ui).width(0.).grow(1.).min_width(0.).gap(2) + |ui| {
                                            let label_size = ui.theme().metrics.label_size;
                                            text(ui, &item.name).weight(if selected { 600 } else { 500 })
                                                .color(INK)
                                                .width_percent(100.).ellipsis(true);
                                            text(ui, &item.user).font_size(label_size).color(MUTED)
                                                .width_percent(100.).ellipsis(true);
                                        };
                                        if item.favorite || item.has_totp || item.has_passkey {
                                            row(ui).shrink(0.).gap(4.).align(Align::Center).padding_x(2.) + |ui| {
                                                if item.favorite {
                                                    glyph(ui, "star", 12., Color::Literal(0xc39831));
                                                }
                                                if item.has_totp {
                                                    glyph(ui, "clock", 12., MUTED);
                                                }
                                                if item.has_passkey {
                                                    glyph(ui, "key", 12., MUTED);
                                                }
                                            };
                                        }
                                    }).response.clicked();
                                if selected && self.authenticated && !self.bulk_mode
                                    && !item.deleted && item.kind == "login"
                                {
                                    row(ui).height(56.).align(Align::Center).gap(0.) + |ui| {
                                        for (field, icon, label, available) in [
                                            ("username", "person", "Copy selected username", !item.user.is_empty()),
                                            ("password", "key", "Copy selected password", true),
                                            ("totp", "clock", "Copy selected verification code", item.has_totp),
                                        ] {
                                            if available && ui.keyed(field, |ui| {
                                                tool(ui, icon, label, self.busy || self.editor.is_some())
                                            }) {
                                                self.copy_selected_login_field(field);
                                            }
                                        }
                                    };
                                }
                            };
                            if clicked {
                                self.select(&item.id);
                                if ui.viewport_width() < 640. {
                                    self.compact_detail = true;
                                    ui.request_rebuild();
                                }
                            }
                            if let Some(command) = ctx_command {
                                let id = item.id.clone();
                                match command.as_str() {
                                    "open" => {
                                        self.select(&id);
                                        if ui.viewport_width() < 640. {
                                            self.compact_detail = true;
                                        }
                                        ui.request_rebuild();
                                    }
                                    "copy-id" => self.copy_item_id(&id),
                                    "copy-username" => self.request(plicowarden_sdk::Request::CopyField {
                                        id,
                                        field: "username".into(),
                                    }),
                                    "copy-password" => self.request(plicowarden_sdk::Request::CopyField {
                                        id,
                                        field: "password".into(),
                                    }),
                                    "copy-totp" => self.request(plicowarden_sdk::Request::CopyField {
                                        id,
                                        field: "totp".into(),
                                    }),
                                    "edit" => self.request(plicowarden_sdk::Request::Edit(id)),
                                    "favorite" => self.action(&id, "favorite"),
                                    "unfavorite" => self.action(&id, "unfavorite"),
                                    "move" => self.open_move_dialog(vec![id]),
                                    "clone" => self.action(&id, "clone"),
                                    "archive" => self.action(&id, "archive"),
                                    "unarchive" => self.action(&id, "unarchive"),
                                    "restore" => self.action(&id, "restore"),
                                    "trash" => self.ask(&id, "trash"),
                                    "purge" => self.ask(&id, "purge"),
                                    _ => {}
                                }
                            }
                            };
                        },
            );
    }
}
