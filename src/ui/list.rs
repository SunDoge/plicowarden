use super::item_action::ItemAction;
mod header;
use super::*;
mod item_row;
use crate::{
    icons,
    model::{Item, Page, Warden},
};
use plico_tree::prelude::*;

use crate::vault_schema::RowStyle;

/// Compact list-header icon toggle. Keeps the search input unclipped at the
/// 300 px compact list width and surfaces active sort/bulk state clearly.
#[rustfmt::skip]
#[component]
fn list_tool(ui: &mut Ui, name: &str, label: &str, active: bool, disabled: bool) -> bool {
    let tr = ui.translator();
    plico_ui::icon_button(tr(label), ControlSize::Regular).radius(16.).background(
        if active { Color::Selection } else { vault_style::sheet(ui) }
    ).hover_background(if active { Color::ControlPressed } else { Color::ControlHover }).disabled(disabled)
        .tooltip(tr(label)).show_children(ui, |ui| {
            glyph(ui, name, 15., if active { INK } else { ICON });
        }).response.clicked()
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
    let tr = ui.translator();
    let mut items = vec![
        MenuItem::new("open", tr("Open")),
        MenuItem::new("copy-id", tr("Copy item ID")),
    ];
    if !item.deleted && item.kind == "login" {
        items.push(MenuItem::separator());
        if !item.user.is_empty() {
            items.push(MenuItem::new("copy-username", tr("Copy username")).disabled(!can_act));
        }
        items.push(MenuItem::new("copy-password", tr("Copy password")).disabled(!can_act));
        if item.has_totp {
            items.push(MenuItem::new("copy-totp", tr("Copy verification code")).disabled(!can_act));
        }
    }
    if item.organization.is_some() {
        if can_act && !item.deleted && item.organization.as_ref().is_some_and(|org| org.editable) {
            items.push(MenuItem::separator());
            items.push(MenuItem::new("edit", tr("Edit")));
        }
        return items;
    }
    if can_act {
        items.push(MenuItem::separator());
        if item.deleted {
            items.push(MenuItem::new("restore", tr("Restore")));
            items.push(MenuItem::new("purge", tr("Delete permanently…")));
        } else {
            items.push(MenuItem::new("edit", tr("Edit")));
            items.push(MenuItem::new(
                if item.favorite {
                    "unfavorite"
                } else {
                    "favorite"
                },
                if item.favorite {
                    tr("Remove from favorites")
                } else {
                    tr("Add to favorites")
                },
            ));
            items.push(MenuItem::new("move", tr("Move to folder…")));
            items.push(MenuItem::new("clone", tr("Clone")));
            items.push(MenuItem::new(
                if item.archived {
                    "unarchive"
                } else {
                    "archive"
                },
                if item.archived {
                    tr("Unarchive")
                } else {
                    tr("Archive")
                },
            ));
            items.push(MenuItem::separator());
            items.push(MenuItem::new("trash", tr("Move to trash…")));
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
    #[rustfmt::skip]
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
            let item = &self.session.items[i];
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
                let rows = indices.iter().enumerate().map(|(i, &index)| {
                    let item = &self.session.items[index];
                    let heading = i == 0 || {
                        let prev = &self.session.items[indices[i - 1]];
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
                }).collect();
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

    #[rustfmt::skip]
    #[component]
    pub(super) fn show_empty_vault(&mut self, ui: &mut Ui) {
        let tr = ui.translator();
        TextRole::Body.text(tr("Your vault is empty")).weight(650).show(ui);
        if self.session.authenticated {
            TextRole::Callout.text(tr(
                "Create your first item. It is encrypted before it leaves this device.",
            )).color(MUTED).show(ui);
            if shadcn::button(tr("Add item")).icon(icons::get("plus")).primary().disabled(self.busy).show(ui).clicked()
            {
                self.session.editor = Some(crate::model::Editor::new());
                ui.request_rebuild();
            }
        }
    }

    fn apply_list_action(&mut self, ui: &mut Ui, action: header::Action) {
        use header::Action;
        match action {
            Action::ClearSearch => {
                self.clear_search();
                ui.request_rebuild();
            }
            Action::ClearFilter => {
                self.set_filter("All Items");
                ui.request_rebuild();
            }
            Action::Reverse => {
                self.ascending = !self.ascending;
                self.session.reveal_list_selection = true;
            }
            Action::Group => {
                self.sort_by_type = !self.sort_by_type;
                self.session.reveal_list_selection = true;
            }
            Action::ToggleBulk => {
                self.session.bulk.mode = !self.session.bulk.mode;
                self.session.bulk.selected.clear();
            }
        }
    }

    #[rustfmt::skip]
    #[component]
    pub(super) fn show_item_list(
        &mut self,
        ui: &mut Ui,
        visible: &VisibleItems,
        width: f32,
        hide_detail: bool,
    ) {
        column().padding_left(12.).padding_bottom(10.).width(width).shrink(0.).height_full().clip(true).show(ui, |ui| {
            let scope = self.session.scopes.iter()
                .find(|(id, _, _)| id == &self.session.filter && id != "Personal vault")
                .map(|(_, label, _)| format!("path:{label}"));
            let controls = header::Controls {
                width: width - 12.,
                count: visible.len(),
                filter: scope.as_deref().unwrap_or(&self.session.filter),
                ascending: self.ascending,
                by_type: self.sort_by_type,
                bulk: self.session.bulk.mode,
                blocked: self.busy || self.session.editor.is_some(),
            };

            if let Some(action) = controls.show(ui, &mut self.session.search.query) {
                self.apply_list_action(ui, action);
            }
            let has_filter = self.session.filter != "All Items";
            let has_query = !self.session.search.query.trim().is_empty();
            if visible.is_empty()
                && self.session.editor.is_none()
                && self.router.show(Page::Vault)
            {
                if !self.session.items.is_empty() || hide_detail {
                    scroll().width_full().height(0.).grow(1.).padding_x(14.).padding_top(12.).padding_bottom(48.)
                        .gap(4.).show(ui, |ui| {
                            if self.session.items.is_empty() {
                                self.show_empty_vault(ui);
                            } else if let Some(action) =
                                empty_list(ui, &self.session.filter, has_query, has_filter)
                            {
                                self.apply_list_action(ui, action);
                            }
                        });
                }
            } else {
                column().width_full().height(0.).min_height(0.).grow(1.).radius(16.).background(vault_style::sheet(ui)).clip(true)
                    .show(ui, |ui| self.show_item_rows(ui, visible));
            }
        });
    }

    #[rustfmt::skip]
    #[component]
    fn show_item_rows(&mut self, ui: &mut Ui, visible: &VisibleItems) {
        let tr = ui.translator();
        let first_mount = ui.local(|| true, |first, _| std::mem::take(first));
        let reveal = (std::mem::take(&mut self.session.reveal_list_selection) || first_mount).then(|| {
            visible.iter().position(|row| self.session.items[row.index].id == self.session.selected)
        }).flatten();
        let sort_by_type = self.sort_by_type;
        let style = vault_layout::style(ui).rows;
        let row_height = item_height(style, ui);
        let rows = each(&visible.rows).key(|row| row.key).reveal(reveal)
            .estimated_item_height(row_height + style.gap as f32).item_height_hints(&visible.hints)
            .generation(visible.generation);
        // Keep selection when focus moves to the detail pane or search field.
        // Only the active source list uses the accent (MyGO list_focus_look).
        ui.local(
            || false,
            |focus, ui| {
                let active = *focus;
                let mut focused_row = false;
                rows.show(ui, |ui, entry| {
                    let Some(item) = self.session.items.get(entry.index) else {
                        return;
                    };

                    let mut entry_row = item_row::ItemRow {
                        item,
                        row_height,
                        active,
                        selected: self.session.selected == item.id,
                        authenticated: self.session.authenticated,
                        busy: self.busy,
                        editing: self.session.editor.is_some(),
                        bulk: &mut self.session.bulk,
                    };
                    let response = if entry.heading {
                        let heading = if sort_by_type {
                            tr(kind_group_label(&item.kind)).to_owned()
                        } else {
                            name_initial(&item.name).to_string()
                        };
                        // Variable-height groups need a shared root. Ordinary rows
                        // are already a single context-menu target.
                        column().width_full().shrink(0.).show(ui, |ui| {
                            row().width_full().height(style.heading as f32).shrink(0.).padding_x(14.)
                                .align(Align::Center).show(ui, |ui| {
                                    TextRole::Section.text(&heading).color(MUTED).show(ui);
                                });

                            entry_row.show(ui)
                        }).inner
                    } else {
                        entry_row.show(ui)
                    };
                    focused_row |= response.focused;
                    if let Some(command) = response.command {
                        self.apply_item_action(ui, item.id.clone(), command);
                    } else if let Some(field) = response.quick_copy {
                        self.copy_selected_login_field(field);
                    }
                });
                if active != focused_row {
                    *focus = focused_row;
                    ui.request_rebuild();
                }
            },
        );
    }
}

#[rustfmt::skip]
#[component]
fn empty_list(
    ui: &mut Ui,
    filter: &str,
    has_query: bool,
    has_filter: bool,
) -> Option<header::Action> {
    let tr = ui.translator();
    let mut action = None;
    let heading = if has_query || !has_filter {
        "No matching items".to_owned()
    } else {
        format!("No items in {}", display_filter_label(filter))
    };
    column().width_full().padding_y(28.).padding_x(8.).align(Align::Center).gap(10.).show(ui, |ui| {
        column().size(38., 38.).radius(19.).background(Color::Control).border(1., EDGE).center().show(ui, |ui| {
            glyph(ui, if has_query { "search" } else { "folder" }, 16., MUTED);
        });
        TextRole::Label.text(&heading).color(INK).show(ui);
        TextRole::Callout.text(if has_query {
            tr("Try a different keyword or clear the filter.")
        } else {
            tr("Nothing saved in this category yet.")
        }).color(MUTED).show(ui);
        row().gap(8.).wrap(true).justify(Justify::Center).padding_top(4.).show(ui, |ui| {
            if has_query
                && shadcn::button(tr("Clear search")).height(28.).radius(RADIUS).background(Color::Control)
                    .border(1., EDGE).show(ui).clicked()
            {
                action = Some(header::Action::ClearSearch);
            }
            if has_filter
                && shadcn::button(tr("Show all items")).height(28.).radius(RADIUS).background(Color::Control)
                    .border(1., EDGE).show(ui).clicked()
            {
                action = Some(header::Action::ClearFilter);
            }
        });
    });
    action
}
