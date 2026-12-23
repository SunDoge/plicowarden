use super::*;
use crate::{
    icons,
    model::{Item, Page, Warden},
};
use plico_tree::prelude::*;

use crate::vault_schema::RowStyle;

/// Compact list-header icon toggle. Keeps the search input unclipped at the
/// 300 px compact list width and surfaces active sort/bulk state clearly.
#[component]
fn list_tool(ui: &mut Ui, name: &str, label: &str, active: bool, disabled: bool) -> bool {
    plico_ui::icon_button(ui.msg(label), ControlSize::Regular)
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
        .tooltip(ui.msg(label))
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

fn name_initial(name: &str) -> char {
    name.chars()
        .next()
        .and_then(|c| c.to_uppercase().next())
        .filter(|c| c.is_alphanumeric())
        .unwrap_or('#')
}

fn kind_group_label(kind: &str) -> &'static str {
    match kind {
        "login" => "Logins",
        "card" => "Cards",
        "identity" => "Identities",
        "note" => "Secure notes",
        "ssh-key" => "SSH keys",
        "bank-account" => "Bank accounts",
        "passport" => "Passports",
        "drivers-license" => "Driver’s licenses",
        _ => "Other",
    }
}

fn item_context_menu(ui: &Ui, item: &Item, can_act: bool) -> Vec<MenuItem<'static>> {
    let mut items = vec![
        MenuItem::new("open", ui.msg("Open")),
        MenuItem::new("copy-id", ui.msg("Copy item ID")),
    ];
    if !item.deleted && item.kind == "login" {
        items.push(MenuItem::separator());
        if !item.user.is_empty() {
            items.push(MenuItem::new("copy-username", ui.msg("Copy username")).disabled(!can_act));
        }
        items.push(MenuItem::new("copy-password", ui.msg("Copy password")).disabled(!can_act));
        if item.has_totp {
            items.push(
                MenuItem::new("copy-totp", ui.msg("Copy verification code")).disabled(!can_act),
            );
        }
    }
    if can_act {
        items.push(MenuItem::separator());
        if item.deleted {
            items.push(MenuItem::new("restore", ui.msg("Restore")));
            items.push(MenuItem::new("purge", ui.msg("Delete permanently…")));
        } else {
            items.push(MenuItem::new("edit", ui.msg("Edit")));
            items.push(MenuItem::new(
                if item.favorite {
                    "unfavorite"
                } else {
                    "favorite"
                },
                if item.favorite {
                    ui.msg("Remove from favorites")
                } else {
                    ui.msg("Add to favorites")
                },
            ));
            items.push(MenuItem::new("move", ui.msg("Move to folder…")));
            items.push(MenuItem::new("clone", ui.msg("Clone")));
            items.push(MenuItem::new(
                if item.archived {
                    "unarchive"
                } else {
                    "archive"
                },
                if item.archived {
                    ui.msg("Unarchive")
                } else {
                    ui.msg("Archive")
                },
            ));
            items.push(MenuItem::separator());
            items.push(MenuItem::new("trash", ui.msg("Move to trash…")));
        }
    }
    items
}

pub(crate) struct VisibleRow {
    pub(crate) index: usize,
    key: u64,
    heading: bool,
}

pub(crate) struct VisibleItems {
    rows: Vec<VisibleRow>,
    hints: Vec<(usize, f32)>,
    generation: u64,
}

impl std::ops::Deref for VisibleItems {
    type Target = [VisibleRow];
    fn deref(&self) -> &Self::Target {
        &self.rows
    }
}

fn item_height(style: RowStyle, ui: &Ui) -> f32 {
    if ui.viewport_size()[1] < 780. {
        style.compact_height as f32
    } else {
        style.height as f32
    }
}

impl Warden {
    #[component]
    pub(super) fn visible_items(&self, ui: &mut Ui) -> std::rc::Rc<VisibleItems> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        use std::rc::Rc;

        // Keep only the permutation and geometry, never copies of vault data.
        let mut hash = DefaultHasher::new();
        let style = vault_layout::style(ui).rows;
        let pitch = item_height(style, ui) + style.gap as f32;
        style.hash(&mut hash);
        (self.sort_by_type, self.ascending, pitch.to_bits()).hash(&mut hash);
        for i in self.matching_indices() {
            let item = &self.items[i];
            (i, &item.id, &item.kind, &item.name).hash(&mut hash);
        }
        let generation = hash.finish();
        ui.local(
            || None::<Rc<VisibleItems>>,
            |cached, _| {
                if let Some(rows) = cached.as_ref().filter(|v| v.generation == generation) {
                    return Rc::clone(rows);
                }
                let mut hints = Vec::new();
                let indices = self.sorted_indices();
                let rows = indices
                    .iter()
                    .enumerate()
                    .map(|(i, &index)| {
                        let item = &self.items[index];
                        let heading = i == 0 || {
                            let prev = &self.items[indices[i - 1]];
                            if self.sort_by_type {
                                prev.kind != item.kind
                            } else {
                                name_initial(&prev.name) != name_initial(&item.name)
                            }
                        };
                        if heading {
                            hints.push((i, pitch + style.heading as f32));
                        }
                        VisibleRow {
                            index,
                            key: crate::model::business_key(&item.id),
                            heading,
                        }
                    })
                    .collect();
                let rows = Rc::new(VisibleItems {
                    rows,
                    hints,
                    generation,
                });
                *cached = Some(Rc::clone(&rows));
                rows
            },
        )
    }

    #[component]
    pub(super) fn show_empty_vault(&mut self, ui: &mut Ui) {
        TextRole::Body
            .text(ui.msg("Your vault is empty"))
            .weight(650)
            .show(ui);
        if self.authenticated {
            TextRole::Callout
                .text(
                    ui.msg("Create your first item. It is encrypted before it leaves this device."),
                )
                .color(MUTED)
                .show(ui);
            if button(ui.msg("Add item"))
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
                    .size(38., 38.)
                    .radius(19.)
                    .background(Color::Control)
                    .border(1., EDGE)
                    .center()
                    .show(ui, |ui| {
                        glyph(ui, if has_query { "search" } else { "folder" }, 16., MUTED);
                    });
                TextRole::Label.text(&heading).color(INK).show(ui);
                TextRole::Callout
                    .text(if has_query {
                        ui.msg("Try a different keyword or clear the filter.")
                    } else {
                        ui.msg("Nothing saved in this category yet.")
                    })
                    .color(MUTED)
                    .show(ui);
                row()
                    .gap(8.)
                    .wrap(true)
                    .justify(Justify::Center)
                    .padding_top(4.)
                    .show(ui, |ui| {
                        if has_query
                            && button(ui.msg("Clear search"))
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
                            && button(ui.msg("Show all items"))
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
        visible: &VisibleItems,
        width: f32,
        hide_detail: bool,
    ) {
        column()
            .background(Color::Panel)
            .width(width)
            .shrink(0.)
            .height_full()
            .clip(true)
            .show(ui, |ui| {
                column()
                    .width_full()
                    .shrink(0.)
                    .min_height(vault_layout::style(ui).pane_header as f32)
                    .padding_x(10.)
                    .padding_top(8.)
                    .padding_bottom(6.)
                    .gap(6.)
                    .show(ui, |ui| {
                        let response = search_field(ui.msg("Search all vaults"), &mut self.query)
                            .placeholder(ui.msg("Filter items…"))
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
                                    if button_base(ui.msg("Clear filter"))
                                        .align(Align::Center)
                                        .height(radix::COMPACT)
                                        .padding_x(8.)
                                        .gap(5.)
                                        .radius(6.)
                                        .border(1., Color::Border)
                                        .background(Color::Control)
                                        .hover_background(Color::ControlHover)
                                        .justify(Justify::Start)
                                        .show_children(ui, |ui| {
                                            column().max_width(chip_text_max).show(ui, |ui| {
                                                TextRole::Section
                                                    .text(if self.filter.starts_with("path:") {
                                                        label.as_str()
                                                    } else {
                                                        ui.msg(&label)
                                                    })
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
                                    TextRole::Callout
                                        .text(if ui.chinese() {
                                            format!(
                                                "{} {}",
                                                visible.len(),
                                                if has_query {
                                                    "个匹配项"
                                                } else {
                                                    "个条目"
                                                }
                                            )
                                        } else {
                                            format!("{} {noun}", visible.len())
                                        })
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
                                        if button_base(ui.msg("Reverse sort"))
                                            .height(radix::COMPACT)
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
                                            .center()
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
                                                TextRole::Section
                                                    .text(ui.msg(sort_label))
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
                                            self.reveal_list_selection = true;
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
                                            self.reveal_list_selection = true;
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
                    column()
                        .width_full()
                        .height(0.)
                        .min_height(0.)
                        .grow(1.)
                        .clip(true)
                        .show(ui, |ui| self.show_item_rows(ui, visible));
                }
            });
    }

    #[component]
    fn show_item_rows(&mut self, ui: &mut Ui, visible: &VisibleItems) {
        let first_mount = ui.local(|| true, |first, _| std::mem::take(first));
        let reveal = (std::mem::take(&mut self.reveal_list_selection) || first_mount)
            .then(|| {
                visible
                    .iter()
                    .position(|row| self.items[row.index].id == self.selected)
            })
            .flatten();
        let sort_by_type = self.sort_by_type;
        let style = vault_layout::style(ui).rows;
        let row_height = item_height(style, ui);
        let rows = each(&visible.rows)
            .key(|row| row.key)
            .reveal(reveal)
            .estimated_item_height(row_height + style.gap as f32)
            .item_height_hints(&visible.hints)
            .generation(visible.generation);
        // Keep selection when focus moves to the detail pane or search field.
        // Only the active source list uses the accent (MyGO list_focus_look).
        ui.local(
            || false,
            |focus, ui| {
                let active = *focus;
                let mut focused_row = false;
                rows.show(ui, |ui, entry| {
                    let Some(item) = self.items.get(entry.index).cloned() else {
                        return;
                    };
                    if entry.heading {
                        let heading = if sort_by_type {
                            ui.msg(kind_group_label(&item.kind)).to_owned()
                        } else {
                            name_initial(&item.name).to_string()
                        };
                        // Variable-height groups need a shared root. Ordinary rows
                        // are already a single context-menu target.
                        column().width_full().shrink(0.).show(ui, |ui| {
                            row()
                                .width_full()
                                .height(style.heading as f32)
                                .shrink(0.)
                                .padding_x(14.)
                                .align(Align::Center)
                                .show(ui, |ui| {
                                    TextRole::Section.text(&heading).color(MUTED).show(ui);
                                });
                            focused_row |= self.show_item_row(ui, &item, row_height, active);
                        });
                    } else {
                        focused_row |= self.show_item_row(ui, &item, row_height, active);
                    }
                });
                if active != focused_row {
                    *focus = focused_row;
                    ui.request_rebuild();
                }
            },
        );
    }

    #[component]
    fn show_item_row(&mut self, ui: &mut Ui, item: &Item, row_height: f32, active: bool) -> bool {
        let selected = self.selected == item.id;
        let state = SelectionState::new(selected, active);
        let highlight = state.fill();
        let primary = state.foreground(INK);
        let secondary = state.foreground(MUTED);
        let quick_copy = selected
            && self.authenticated
            && !self.bulk_mode
            && !item.deleted
            && item.kind == "login";
        let actions = [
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
        ];
        let mut clicked = false;
        let mut focused = false;
        let can_act = self.authenticated && !self.busy && self.editor.is_none();
        let style = vault_layout::style(ui).rows;
        let menu_items = item_context_menu(ui, item, can_act);
        let (_, ctx_command) = context_menu(&item.name).focusable(false).show(
            ui,
            row()
                .width_full()
                .height(row_height + style.gap as f32)
                .padding_x(style.inset as f32)
                .shrink(0.)
                .gap(6.)
                .align(Align::Center),
            &menu_items,
            |ui| {
                if self.bulk_mode {
                    let checked = self.bulk_selected.contains(&item.id);
                    if button_base(format!("Toggle bulk selection for {}", item.name))
                        .size(22., 22.)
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
                let select_button = plico_ui::list_item(format!("Select {}", item.name), state)
                    .width(0.)
                    .grow(1.)
                    .min_width(0.)
                    .height(row_height)
                    .gap(style.icon_gap as f32)
                    .disabled(self.busy || self.editor.is_some());
                // Keep the selection full-width. Reserve text space for the
                // independently focusable controls painted above it.
                let select_button = if quick_copy {
                    let count = actions.iter().filter(|action| action.3).count();
                    select_button.padding_right(radix::CONTROL * count as f32 + 10.)
                } else {
                    select_button
                };
                let response = effects::lit_button(
                    ui,
                    select_button,
                    self.busy || self.editor.is_some(),
                    |ui| {
                        if !selected || active {
                            effects::row_finish(ui, selected, highlight);
                        }
                        brand(ui, item, row_height - 18.);
                        column()
                            .width(0.)
                            .grow(1.)
                            .min_width(0.)
                            .gap(2.)
                            .show(ui, |ui| {
                                TextRole::Label
                                    .text(&item.name)
                                    .font_size(style.title as f32)
                                    .line_height(style.title as f32 + 6.)
                                    .color(primary)
                                    .ellipsis(true)
                                    .show(ui);
                                if !item.user.is_empty() {
                                    TextRole::Callout
                                        .text(&item.user)
                                        .font_size(style.subtitle as f32)
                                        .line_height(style.subtitle as f32 + 4.)
                                        .color(secondary)
                                        .ellipsis(true)
                                        .show(ui);
                                }
                            });
                        if !quick_copy && (item.favorite || item.has_totp || item.has_passkey) {
                            row()
                                .shrink(0.)
                                .gap(4.)
                                .align(Align::Center)
                                .padding_x(2.)
                                .show(ui, |ui| {
                                    for (show, name, color) in [
                                        (
                                            item.favorite,
                                            "star",
                                            if selected {
                                                primary
                                            } else {
                                                Color::Literal(0xeda514)
                                            },
                                        ),
                                        (item.has_totp, "clock", secondary),
                                        (item.has_passkey, "key", secondary),
                                    ] {
                                        if show {
                                            ui.keyed(name, |ui| glyph(ui, name, 14., color));
                                        }
                                    }
                                });
                        }
                    },
                );
                clicked = response.clicked();
                focused = response.focused();
                if quick_copy {
                    row()
                        .absolute_right(style.inset as f32, style.gap as f32 * 0.5)
                        .height(row_height)
                        .align(Align::Center)
                        .gap(0.)
                        .show(ui, |ui| {
                            for (field, icon_name, label, available) in actions {
                                if available
                                    && ui.keyed(field, |ui| {
                                        let action = tool_response(
                                            ui,
                                            icon_name,
                                            label,
                                            !can_act,
                                            state.foreground(ICON),
                                        );
                                        focused |= action.focused();
                                        action.clicked()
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
            }
            // The previous and current rows may already have been declared.
            ui.request_rebuild();
        }
        if let Some(command) = ctx_command {
            self.apply_list_command(ui, item.id.clone(), command);
        }
        focused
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
