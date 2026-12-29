use super::*;
use crate::i18n::interpolate;

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    ClearSearch,
    ClearFilter,
    Reverse,
    Group,
    ToggleBulk,
}

pub(super) struct Controls<'a> {
    pub width: f32,
    pub count: usize,
    pub filter: &'a str,
    pub ascending: bool,
    pub by_type: bool,
    pub bulk: bool,
    pub blocked: bool,
}

impl Controls<'_> {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show(&self, ui: &mut Ui, query: &mut String) -> Option<Action> {
        let tr = ui.translator();
        let mut action = None;
        column().width_full().shrink(0.).min_height(vault_layout::style(ui).pane_header as f32)
            .padding_y(10.).gap(6.).show(ui, |ui| {
                row().width_full().align(Align::Center).gap(6.).show(ui, |ui| {
                    column().width(0.).min_width(0.).grow(1.).show(ui, |ui| {
                        let response = search_field(tr("Search all vaults"), query).placeholder(tr("Search vault…")).show(ui);
                        if response.changed() && query.is_empty() {
                            action = Some(Action::ClearSearch);
                        }
                    });
                    if let Some(clicked) = self.sort_tools(ui) {
                        action = Some(clicked);
                    }
                });
                let has_query = !query.trim().is_empty();
                if !has_query && self.filter == "All Items" {
                    return;
                }
                row().width_full().height(28.).align(Align::Center).gap(6.).show(ui, |ui| {
                    if self.filter != "All Items" && self.filter_chip(ui) {
                        action = Some(Action::ClearFilter);
                    }
                    column().shrink(0.).show(ui, |ui| {
                        let template = match (has_query, self.count) {
                            (true, 1) => tr("{count} match"),
                            (true, _) => tr("{count} matches"),
                            (false, 1) => tr("{count} item"),
                            (false, _) => tr("{count} items"),
                        };
                        TextRole::Callout.text(interpolate(template, &[("count", &self.count)])).color(MUTED)
                            .show(ui);
                    });
                });
            });
        action
    }

    #[rustfmt::skip]
    #[component]
    fn filter_chip(&self, ui: &mut Ui) -> bool {
        let tr = ui.translator();
        let label = display_filter_label(self.filter);
        let chip_text_max = (self.width - 130.).max(56.);
        button_base(tr("Clear filter")).align(Align::Center).height(shadcn::COMPACT).padding_x(8.).gap(5.).radius(6.)
            .border(1., Color::Border).background(Color::Control).hover_background(Color::ControlHover)
            .justify(Justify::Start).show_children(ui, |ui| {
                column().max_width(chip_text_max).show(ui, |ui| {
                    TextRole::Section.text(if self.filter.starts_with("path:") { label.as_str() } else { tr(&label) })
                        .ellipsis(true).show(ui);
                });
                glyph(ui, "close", 9., MUTED);
            }).response.clicked()
    }

    #[rustfmt::skip]
    #[component]
    fn sort_tools(&self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        row().shrink(0.).align(Align::Center).gap(4.).show(ui, |ui| {
            if list_tool(ui, "sort", "Reverse sort", !self.ascending, false) {
                action = Some(Action::Reverse);
            }
            if list_tool(ui, "sliders", if self.by_type { "Sort by name" } else { "Sort by type" }, self.by_type,
                false) {
                action = Some(Action::Group);
            }
            if list_tool(ui, "check", "Bulk selection", self.bulk, self.blocked) {
                action = Some(Action::ToggleBulk);
            }
        });
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Harness {
        query: String,
        events: Vec<Action>,
    }

    impl TreeView for Harness {
        fn show(&mut self, ui: &mut Ui) {
            ui.provide(vault_layout::layout().style, |ui| {
                let controls = Controls {
                    width: 600.,
                    count: 2,
                    filter: "Favorites",
                    ascending: true,
                    by_type: false,
                    bulk: false,
                    blocked: false,
                };
                if let Some(action) = controls.show(ui, &mut self.query) {
                    self.events.push(action);
                }
            });
        }
    }

    #[test]
    fn list_header_reports_actions_without_mutating_the_host() {
        let mut t = plico_tree::TreeTester::new(Harness {
            query: "fixture".into(),
            ..Default::default()
        });
        t.click("Reverse sort");
        t.click("Sort by type");
        t.click("Bulk selection");
        t.click("Clear filter");
        assert_eq!(
            t.view().events,
            [
                Action::Reverse,
                Action::Group,
                Action::ToggleBulk,
                Action::ClearFilter
            ]
        );
        assert_eq!(t.view().query, "fixture");
    }
}
