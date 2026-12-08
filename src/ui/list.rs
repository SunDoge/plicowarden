use super::*;
use crate::{
    icons,
    model::{Item, Page, Warden},
};
use plico_tree::prelude::*;

/// Compact list-header icon toggle. Keeps the search input unclipped at the
/// 300 px compact list width and surfaces active sort/bulk state clearly.
#[component]
fn list_tool(ui: &mut Ui, name: &str, label: &str, active: bool, disabled: bool) -> bool {
    button_base(label)
        .width(26.)
        .min_width(26.)
        .max_width(26.)
        .height(26.)
        .min_height(26.)
        .max_height(26.)
        .shrink(0.)
        .padding(5.)
        .radius(6.)
        .corner_smoothing(1.)
        .background(ui.theme().with_alpha(
            if active {
                Color::ControlPressed
            } else {
                Color::Panel
            },
            if active { 1. } else { 0. },
        ))
        .hover_background(if active {
            Color::ControlPressed
        } else {
            Color::ControlHover
        })
        .disabled(disabled)
        .tooltip(label)
        .show_children(ui, |ui| {
            glyph(ui, name, 15., if active { INK } else { ICON });
        })
        .response
        .clicked()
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

fn item_context_menu(item: &Item, can_act: bool) -> Vec<MenuItem<'static>> {
    let mut items = vec![
        MenuItem::new("open", "Open"),
        MenuItem::new("copy-id", "Copy item ID"),
    ];
    if !item.deleted && item.kind == "login" {
        items.push(MenuItem::separator());
        if !item.user.is_empty() {
            items.push(MenuItem::new("copy-username", "Copy username").disabled(!can_act));
        }
        items.push(MenuItem::new("copy-password", "Copy password").disabled(!can_act));
        if item.has_totp {
            items.push(MenuItem::new("copy-totp", "Copy verification code").disabled(!can_act));
        }
    }
    if can_act {
        items.push(MenuItem::separator());
        if item.deleted {
            items.push(MenuItem::new("restore", "Restore"));
            items.push(MenuItem::new("purge", "Delete permanently…"));
        } else {
            items.push(MenuItem::new("edit", "Edit"));
            items.push(MenuItem::new(
                if item.favorite {
                    "unfavorite"
                } else {
                    "favorite"
                },
                if item.favorite {
                    "Remove from favorites"
                } else {
                    "Add to favorites"
                },
            ));
            items.push(MenuItem::new("move", "Move to folder…"));
            items.push(MenuItem::new("clone", "Clone"));
            items.push(MenuItem::new(
                if item.archived {
                    "unarchive"
                } else {
                    "archive"
                },
                if item.archived {
                    "Unarchive"
                } else {
                    "Archive"
                },
            ));
            items.push(MenuItem::separator());
            items.push(MenuItem::new("trash", "Move to trash…"));
        }
    }
    items
}

impl Warden {
    #[component]
    pub(super) fn show_empty_vault(&mut self, ui: &mut Ui) {
        text("Your vault is empty")
            .font_size(16.)
            .weight(650)
            .show(ui);
        if self.authenticated {
            text("Create your first item. It is encrypted before it leaves this device.")
                .font_size(12.)
                .color(MUTED)
                .show(ui);
            if button("Add item")
                .icon(icons::get("plus"))
                .primary()
                .disabled(self.busy)
                .show(ui)
                .clicked()
            {
                self.editor = Some(crate::model::Editor::new());
                ui.request_rebuild();
            }
        }
    }

    #[component]
    fn show_empty_item_list(&mut self, ui: &mut Ui, has_query: bool, has_filter: bool) {
        let heading = if has_query || !has_filter {
            "No matching items".to_owned()
        } else {
            format!("No items in {}", display_filter_label(&self.filter))
        };
        column()
            .width_full()
            .padding_y(28.)
            .padding_x(8.)
            .align(Align::Center)
            .gap(10.)
            .show(ui, |ui| {
                column()
                    .width(38.)
                    .height(38.)
                    .radius(19.)
                    .background(Color::Control)
                    .border(1., EDGE)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .show(ui, |ui| {
                        glyph(ui, if has_query { "search" } else { "folder" }, 16., MUTED);
                    });
                text(&heading)
                    .font_size(13.)
                    .weight(600)
                    .color(INK)
                    .show(ui);
                text(if has_query {
                    "Try a different keyword or clear the filter."
                } else {
                    "Nothing saved in this category yet."
                })
                .font_size(12.)
                .color(MUTED)
                .show(ui);
                row()
                    .gap(8.)
                    .wrap(true)
                    .justify(Justify::Center)
                    .padding_top(4.)
                    .show(ui, |ui| {
                        if has_query
                            && button("Clear search")
                                .height(28.)
                                .radius(RADIUS)
                                .background(Color::Control)
                                .border(1., EDGE)
                                .show(ui)
                                .clicked()
                        {
                            self.clear_search();
                            ui.request_rebuild();
                        }
                        if has_filter
                            && button("Show all items")
                                .height(28.)
                                .radius(RADIUS)
                                .background(Color::Control)
                                .border(1., EDGE)
                                .show(ui)
                                .clicked()
                        {
                            self.set_filter("All Items");
                            ui.request_rebuild();
                        }
                    });
            });
    }

    #[component]
    pub(super) fn show_item_list(
        &mut self,
        ui: &mut Ui,
        visible: &[Item],
        width: f32,
        hide_detail: bool,
    ) {
        list_surface()
            .width(width)
            .shrink(0.)
            .height_full()
            .clip(true)
            .show(ui, |ui| {
                column()
                    .width_full()
                    .shrink(0.)
                    .padding_x(10.)
                    .padding_top(10.)
                    .padding_bottom(6.)
                    .gap(6.)
                    .show(ui, |ui| {
                        let response = search_field("Search all vaults", &mut self.query)
                            .placeholder("Filter items…")
                            .show(ui);
                        if response.changed() && self.query.is_empty() {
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
                        row()
                            .width_full()
                            .height(28.)
                            .align(Align::Center)
                            .gap(6.)
                            .show(ui, |ui| {
                                if has_filter {
                                    let chip_text_max = (width - 176.).max(56.);
                                    if button_base("Clear filter")
                                        .height(26.)
                                        .padding_x(8.)
                                        .gap(5.)
                                        .radius(6.)
                                        .border(1., Color::Border)
                                        .background(Color::Control)
                                        .hover_background(Color::ControlHover)
                                        .justify(Justify::Start)
                                        .show_children(ui, |ui| {
                                            column().max_width(chip_text_max).show(ui, |ui| {
                                                text(&label)
                                                    .font_size(11.)
                                                    .weight(600)
                                                    .ellipsis(true)
                                                    .show(ui);
                                            });
                                            glyph(ui, "close", 9., MUTED);
                                        })
                                        .response
                                        .clicked()
                                    {
                                        self.set_filter("All Items");
                                        ui.request_rebuild();
                                    }
                                }
                                column().shrink(0.).show(ui, |ui| {
                                    text(format!("{} {noun}", visible.len()))
                                        .font_size(11.)
                                        .color(MUTED)
                                        .show(ui);
                                });
                                spacer().show(ui);
                                row()
                                    .shrink(0.)
                                    .align(Align::Center)
                                    .gap(4.)
                                    .show(ui, |ui| {
                                        let sort_label = if self.sort_by_type {
                                            "Type"
                                        } else if self.ascending {
                                            "A–Z"
                                        } else {
                                            "Z–A"
                                        };
                                        if button_base("Reverse sort")
                                            .height(26.)
                                            .padding_x(8.)
                                            .gap(4.)
                                            .radius(6.)
                                            .border(1., EDGE)
                                            .background(if !self.ascending {
                                                Color::Selection
                                            } else {
                                                Color::Control
                                            })
                                            .hover_background(Color::ControlHover)
                                            .align(Align::Center)
                                            .justify(Justify::Center)
                                            .show_children(ui, |ui| {
                                                glyph(
                                                    ui,
                                                    "sort",
                                                    12.,
                                                    if !self.ascending {
                                                        Color::Accent
                                                    } else {
                                                        MUTED
                                                    },
                                                );
                                                text(sort_label)
                                                    .font_size(11.)
                                                    .weight(600)
                                                    .color(if !self.ascending {
                                                        Color::Accent
                                                    } else {
                                                        MUTED
                                                    })
                                                    .show(ui);
                                            })
                                            .response
                                            .clicked()
                                        {
                                            self.ascending = !self.ascending;
                                        }
                                        if list_tool(
                                            ui,
                                            "sliders",
                                            if self.sort_by_type {
                                                "Sort by name"
                                            } else {
                                                "Sort by type"
                                            },
                                            self.sort_by_type,
                                            false,
                                        ) {
                                            self.sort_by_type = !self.sort_by_type;
                                        }
                                        if list_tool(
                                            ui,
                                            "check",
                                            "Bulk selection",
                                            self.bulk_mode,
                                            self.busy || self.editor.is_some(),
                                        ) {
                                            self.bulk_mode = !self.bulk_mode;
                                            self.bulk_selected.clear();
                                        }
                                    });
                            });
                    });
                hairline_divider(ui);
                let has_filter = self.filter != "All Items";
                let has_query = !self.query.trim().is_empty();
                if visible.is_empty() && self.editor.is_none() && self.router.show(Page::Vault) {
                    if !self.items.is_empty() || hide_detail {
                        scroll()
                            .width_full()
                            .height(0.)
                            .grow(1.)
                            .padding_x(14.)
                            .padding_top(12.)
                            .padding_bottom(48.)
                            .gap(4.)
                            .show(ui, |ui| {
                                if self.items.is_empty() {
                                    self.show_empty_vault(ui);
                                } else {
                                    self.show_empty_item_list(ui, has_query, has_filter);
                                }
                            });
                    }
                } else {
                    ui.local(
                        || std::rc::Rc::new(std::cell::Cell::new(0.)),
                        |height, ui| {
                            let fallback = (ui.viewport_size()[1] - 128.).max(70.);
                            let viewport = if height.get() > 0. {
                                height.get()
                            } else {
                                fallback
                            };
                            let (node, _) = column()
                                .width_full()
                                .height(0.)
                                .min_height(0.)
                                .grow(1.)
                                .clip(true)
                                .show_id(ui, |ui| {
                                    self.show_item_rows(ui, visible, viewport);
                                });
                            let height = height.clone();
                            ui.observe_layout(move |rect_of| {
                                let Some(rect) = rect_of(node) else {
                                    return false;
                                };
                                let next = rect.height().max(0.) as f32;
                                (height.replace(next) - next).abs() > 0.5
                            });
                        },
                    );
                }
            });
    }

    #[component]
    fn show_item_rows(&mut self, ui: &mut Ui, visible: &[Item], viewport_height: f32) {
        let first_mount = ui.local(|| true, |first, _| std::mem::take(first));
        let reveal = (std::mem::take(&mut self.reveal_list_selection) || first_mount)
            .then(|| visible.iter().position(|item| item.id == self.selected))
            .flatten();
        let sort_by_type = self.sort_by_type;
        let generation = crate::model::business_key(&self.filter);
        variable_virtual_list_with_options(
            ui,
            visible.len(),
            70.,
            viewport_height,
            |index| crate::model::business_key(&visible[index].id),
            VariableVirtualListOptions {
                reveal,
                generation,
                ..Default::default()
            },
            |ui: &mut Ui<'_>, index| {
                let item = &visible[index];
                let group_label = item_group_label(item, sort_by_type);
                let group_start = index == 0
                    || item_group_label(&visible[index - 1], sort_by_type) != group_label;
                column()
                    .width_full()
                    .shrink(0.)
                    .padding_x(6.)
                    .show(ui, |ui| {
                        if group_start {
                            row()
                                .width_full()
                                .height(26.)
                                .shrink(0.)
                                .padding_x(8.)
                                .align(Align::Center)
                                .show(ui, |ui| {
                                    let label_size = ui.theme().metrics.label_size;
                                    text(&group_label)
                                        .font_size(f32::from(label_size))
                                        .weight(600)
                                        .color(MUTED)
                                        .show(ui);
                                });
                        }
                        let selected = self.selected == item.id;
                        let mut clicked = false;
                        let can_act = self.authenticated && !self.busy && self.editor.is_none();
                        let menu_items = item_context_menu(item, can_act);
                        let (_, ctx_command) = context_menu(&item.name).focusable(false).show(
                            ui,
                            row()
                                .width_full()
                                .height(64.)
                                .shrink(0.)
                                .gap(6.)
                                .align(Align::Start),
                            &menu_items,
                            |ui| {
                                if self.bulk_mode {
                                    let checked = self.bulk_selected.contains(&item.id);
                                    if button_base(format!(
                                        "Toggle bulk selection for {}",
                                        item.name
                                    ))
                                    .width(22.)
                                    .height(22.)
                                    .radius(RADIUS)
                                    .padding(2.)
                                    .border(1., Color::Border)
                                    .selected(checked)
                                    .background(if checked {
                                        Color::Accent
                                    } else {
                                        Color::Control
                                    })
                                    .disabled(self.busy)
                                    .show_children(ui, |ui| {
                                        if checked {
                                            glyph(ui, "check", 16., Color::OnAccent);
                                        }
                                    })
                                    .response
                                    .clicked()
                                    {
                                        if checked {
                                            self.bulk_selected.remove(&item.id);
                                        } else if self.bulk_selected.len() < 500 {
                                            self.bulk_selected.insert(item.id.clone());
                                        }
                                    }
                                }
                                clicked = button(format!("Select {}", item.name))
                                    .focus_ring_offset(-2.)
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .height(56.)
                                    .padding(9.)
                                    .gap(12.)
                                    .align(Align::Center)
                                    .justify(Justify::Start)
                                    .radius(RADIUS)
                                    .corner_smoothing(1.)
                                    .border(
                                        1.,
                                        if selected {
                                            Color::Literal(0xc7dbfb)
                                        } else {
                                            Color::Rgba(0)
                                        },
                                    )
                                    .background(ui.theme().with_alpha(
                                        Color::Selection,
                                        if selected { 1. } else { 0. },
                                    ))
                                    .hover_background(if selected {
                                        Color::Selection
                                    } else {
                                        Color::ControlHover
                                    })
                                    .disabled(self.busy || self.editor.is_some())
                                    .show_children(ui, |ui| {
                                        brand(ui, item, 36.);
                                        column().width(0.).grow(1.).min_width(0.).gap(2.).show(
                                            ui,
                                            |ui| {
                                                let label_size = ui.theme().metrics.label_size;
                                                text(&item.name)
                                                    .weight(if selected { 600 } else { 500 })
                                                    .color(INK)
                                                    .ellipsis(true)
                                                    .show(ui);
                                                text(&item.user)
                                                    .font_size(f32::from(label_size))
                                                    .color(MUTED)
                                                    .ellipsis(true)
                                                    .show(ui);
                                            },
                                        );
                                        if item.favorite || item.has_totp || item.has_passkey {
                                            row()
                                                .shrink(0.)
                                                .gap(4.)
                                                .align(Align::Center)
                                                .padding_x(2.)
                                                .show(ui, |ui| {
                                                    if item.favorite {
                                                        glyph(
                                                            ui,
                                                            "star",
                                                            12.,
                                                            Color::Literal(0xc39831),
                                                        );
                                                    }
                                                    if item.has_totp {
                                                        glyph(ui, "clock", 12., MUTED);
                                                    }
                                                    if item.has_passkey {
                                                        glyph(ui, "key", 12., MUTED);
                                                    }
                                                });
                                        }
                                    })
                                    .response
                                    .clicked();
                                if selected
                                    && self.authenticated
                                    && !self.bulk_mode
                                    && !item.deleted
                                    && item.kind == "login"
                                {
                                    row()
                                        .height(56.)
                                        .align(Align::Center)
                                        .gap(0.)
                                        .show(ui, |ui| {
                                            for (field, icon_name, label, available) in [
                                                (
                                                    "username",
                                                    "person",
                                                    "Copy selected username",
                                                    !item.user.is_empty(),
                                                ),
                                                ("password", "key", "Copy selected password", true),
                                                (
                                                    "totp",
                                                    "clock",
                                                    "Copy selected verification code",
                                                    item.has_totp,
                                                ),
                                            ] {
                                                if available
                                                    && ui.keyed(field, |ui| {
                                                        tool(
                                                            ui,
                                                            icon_name,
                                                            label,
                                                            self.busy || self.editor.is_some(),
                                                        )
                                                    })
                                                {
                                                    self.copy_selected_login_field(field);
                                                }
                                            }
                                        });
                                }
                            },
                        );
                        if clicked {
                            self.select(&item.id);
                            if ui.viewport_width() < 640. {
                                self.compact_detail = true;
                                ui.request_rebuild();
                            }
                        }
                        if let Some(command) = ctx_command {
                            self.apply_list_command(ui, item.id.clone(), command);
                        }
                    });
            },
        );
    }

    fn apply_list_command(&mut self, ui: &mut Ui, id: String, command: &str) {
        match command {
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
}
