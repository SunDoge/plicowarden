use super::*;
pub(crate) mod quick;
use crate::model::{Item, PaletteState};
use crate::vault_schema::{DialogStyle, PaletteCommand};

pub(super) enum Selection {
    Command(PaletteCommand),
    Item(String),
}

pub(super) struct Props<'a> {
    pub items: &'a [Item],
    pub folders: &'a [plicowarden_sdk::service::VaultFolder],
    pub commands: &'a [PaletteCommand],
    pub show_item_id: bool,
}

enum PaletteEntry {
    Command(PaletteCommand),
    Item(usize),
}

#[track_caller]
fn palette_row(label: &str, selected: bool, height: u32) -> plico_tree::widgets::Button<'_> {
    quiet_nav(label, selected)
        .height(height as f32)
        .shrink(0.)
        .padding_x(8.)
        .padding_y(0.)
        .gap(8.)
        .radius(RADIUS)
        .border(0., EDGE)
        .justify(Justify::Start)
}

impl PaletteState {
    pub(crate) fn open(&mut self) {
        self.modal_open = true;
        self.query.clear();
        self.index = 0;
    }

    /// Arrow keys move the highlight. Enter returns a command or stable item id.
    #[rustfmt::skip]
    #[component]
    pub(super) fn show(&mut self, ui: &mut Ui, props: Props<'_>) -> Option<Selection> {
        let tr = ui.translator();
        let dialog = vault_style::dialog(ui, tr("Search"), self.modal_open, vault_style::Dialog::Panel);
        // Keep one mount site across open and closed frames so Tree can
        // retain the outgoing panel without filtering the vault again.
        let response = dialog.show(ui, |ui| {
            let style = vault_style::dialog_style(ui);
            let results = Results::filter(ui, &self.query, props, style);
            self.index = self.index.min(results.entries.len().saturating_sub(1));
            let mut input = SearchInput::default();
            column().width_full().gap(10.).show(ui, |ui| {
                input = self.search(ui, &results, false);
                if let Some(index) = results.show(ui, self.index, input.scroll_to) {
                    self.index = index;
                    input.activate = true;
                }
            });
            if input.cancel {
                self.modal_open = false;
            }
            if !input.activate {
                return None;
            }
            let entry = results.entries.get(self.index)?;
            self.modal_open = false;
            ui.request_rebuild();
            Some(match entry {
                PaletteEntry::Command(command) => Selection::Command(*command),
                PaletteEntry::Item(index) => Selection::Item(results.items[*index].id.clone()),
            })
        });
        if response.dismissed() {
            self.modal_open = false;
        }
        response.inner.flatten()
    }

    #[rustfmt::skip]
    #[component]
    fn search(&mut self, ui: &mut Ui, results: &Results<'_>, quick: bool) -> SearchInput {
        let tr = ui.translator();
        let mut input = SearchInput::default();
        let label = tr(if quick { "Quick Access" } else { "Search vault or commands" });
        let placeholder = tr(if quick { "Search logins…" } else { "Search items or commands" });
        let response = shadcn::field(text_input(label, &mut self.query)).navigation(true).autofocus(true).width_full()
            .placeholder(placeholder).show(ui);
        if response.changed() {
            self.index = 0;
            input.scroll_to = Some(0.);
        }
        if let Some(navigation) = response.navigation() {
            let step = match navigation {
                InputNavigation::Previous => -1,
                InputNavigation::Next => 1,
                InputNavigation::PageUp => -5,
                InputNavigation::PageDown => 5,
                InputNavigation::Cancel | InputNavigation::EmptyBackspace => 0,
            };
            if matches!(navigation, InputNavigation::Cancel) {
                input.cancel = true;
            } else if step != 0 {
                self.index = (self.index as i32 + step).clamp(0, results.entries.len().saturating_sub(1) as i32)
                    as usize;

                input.scroll_to = Some(results.offset(self.index));
            }
        }
        input.activate = response.submitted() && !response.changed();
        input
    }
}

#[derive(Default)]
struct SearchInput {
    scroll_to: Option<f32>,
    activate: bool,
    cancel: bool,
}

struct Results<'a> {
    items: &'a [Item],
    entries: Vec<PaletteEntry>,
    command_count: usize,
    style: DialogStyle,
    show_item_id: bool,
}

impl<'a> Results<'a> {
    fn filter(ui: &Ui, query: &str, props: Props<'a>, style: DialogStyle) -> Self {
        let tr = ui.translator();
        let Props {
            folders,
            items,
            commands,
            show_item_id,
        } = props;
        let query = query.trim().to_lowercase();
        let mut entries: Vec<_> = commands
            .iter()
            .copied()
            .filter(|command| {
                let (_, label) = command.presentation(show_item_id);
                query.is_empty()
                    || label.to_lowercase().contains(&query)
                    || tr(label).contains(&query)
            })
            .map(PaletteEntry::Command)
            .collect();
        let command_count = entries.len();
        let parsed = crate::model::VaultQuery::parse(&query);
        entries.extend(
            items
                .iter()
                .enumerate()
                .filter(|(_, item)| !item.deleted && !item.archived)
                .filter(|(_, item)| {
                    parsed.matches_filters(item, folders) && parsed.matches_summary(item)
                })
                .take(style.result_limit as usize)
                .map(|(index, _)| PaletteEntry::Item(index)),
        );

        Self {
            items,
            entries,
            command_count,
            style,
            show_item_id,
        }
    }
    fn offset(&self, index: usize) -> f32 {
        let style = self.style;
        let command_count = self.command_count;
        // Match the actual row and section pitches, including filtered lists.
        let section = (style.section_row + style.row_gap) as f32;
        let command = (style.command_row + style.row_gap) as f32;
        let item = (style.item_row + style.row_gap) as f32;
        let mut top = section + command * index.min(command_count) as f32;
        if index >= command_count {
            if command_count > 0 {
                top += section;
            }
            top += item * (index - command_count) as f32;
        }

        (top - section).max(0.)
    }

    #[rustfmt::skip]
    #[component]
    fn show(&self, ui: &mut Ui, highlighted: usize, scroll_to: Option<f32>) -> Option<usize> {
        let tr = ui.translator();
        let style = self.style;
        let mut clicked = None;
        scroll().width_full().max_height((style.list_height as f32).min((ui.viewport_size()[1] - 132.).max(80.)))
            .gap(style.row_gap as f32).show(ui, |ui| {
                if let Some(offset) = scroll_to {
                    ui.scroll_content_to(offset);
                }

                for (index, entry) in self.entries.iter().enumerate() {
                    if index == 0 && self.command_count > 0 {
                        section(ui, style, tr("COMMANDS"));
                    }
                    if index == self.command_count {
                        section(ui, style, tr("ITEMS"));
                    }
                    let selected = index == highlighted;
                    let activate = match entry {
                        PaletteEntry::Command(command) => ui.keyed(("command", *command), |ui| {
                            command_row(ui, *command, self.show_item_id, style, selected)
                        }),
                        PaletteEntry::Item(i) => {
                            let item = &self.items[*i];
                            ui.keyed(("palette-item", &item.id), |ui| {
                                item_row(ui, item, style, selected)
                            })
                        }
                    };
                    if activate {
                        clicked = Some(index);
                    }
                }
                if self.entries.is_empty() {
                    column().padding(12.).width_full().show(ui, |ui| {
                        TextRole::Body.text(tr("No matches")).color(MUTED).show(ui);
                    });
                }
            });

        clicked
    }
}

#[rustfmt::skip]
#[component]
fn section(ui: &mut Ui, style: DialogStyle, label: &str) {
    column().padding_x(8.).height(style.section_row as f32).shrink(0.).justify(Justify::Center)
        .width_full().show(ui, |ui| {
            TextRole::Caption.text(label).weight(650).color(MUTED).show(ui);
        });
}
#[rustfmt::skip]
#[component]
fn command_row(
    ui: &mut Ui,
    command: PaletteCommand,
    show_item_id: bool,
    style: DialogStyle,
    selected: bool,
) -> bool {
    let tr = ui.translator();
    let (icon, label) = command.presentation(show_item_id);
    palette_row(tr(label), selected, style.command_row).show_children(ui, |ui| {
        glyph(ui, icon, 15., if selected { Color::Accent } else { MUTED });
        column().width(0.).grow(1.).min_width(0.).show(ui, |ui| {
            TextRole::Body.text(tr(label)).color(if selected { Color::Accent } else { INK })
                .weight(if selected { 600 } else { 400 }).ellipsis(true).show(ui);
        });
        if cfg!(target_os = "macos") && let Some(keys) = command.mac_shortcut() {
            TextRole::Body.text(keys).color(if selected { Color::Accent } else { MUTED }).show(ui);
        }
    }).response.clicked()
}

#[rustfmt::skip]
#[component]
fn item_row(ui: &mut Ui, item: &Item, style: DialogStyle, selected: bool) -> bool {
    let label = format!("Open {}", item.name);
    palette_row(&label, selected, style.item_row).show_children(ui, |ui| {
        item_identity(ui, item, IdentityStyle::Compact);
    }).response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_palette_returns_an_id_and_resets_on_reopen() {
        struct Harness {
            palette: PaletteState,
            items: Vec<Item>,
            picked: Option<Selection>,
        }
        impl TreeView for Harness {
            fn show(&mut self, ui: &mut Ui) {
                ui.provide(vault_layout::layout().style, |ui| {
                    if let Some(selection) = self.palette.show(
                        ui,
                        Props {
                            folders: &[],
                            items: &self.items,
                            commands: &[],
                            show_item_id: false,
                        },
                    ) {
                        self.picked = Some(selection);
                    }
                });
            }
        }
        let mut palette = PaletteState::default();
        palette.open();
        let mut t = plico_tree::TreeTester::new(Harness {
            palette,
            items: crate::model::demo_items(),
            picked: None,
        });
        t.type_text("github");
        t.press_key("Enter");
        let view = t.view_mut();
        assert!(matches!(&view.picked,Some(Selection::Item(id)) if id=="github"));
        assert!(!view.palette.modal_open);
        view.palette.open();
        assert_eq!(view.palette.index, 0);
        assert!(view.palette.query.is_empty());
    }
}
