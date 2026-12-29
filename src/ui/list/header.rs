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
        column().width_full().shrink(0.).min_height(vault_layout::style(ui).pane_header as f32).padding_x(10.)
            .padding_top(8.).padding_bottom(6.).gap(6.).show(ui, |ui| {
                let response = search_field(tr("Search all vaults"), query).placeholder(tr("Filter items…")).show(ui);
                if response.changed() && query.is_empty() {
                    action = Some(Action::ClearSearch);
                }

                let has_query = !query.trim().is_empty();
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
                    spacer().show(ui);
                    if let Some(clicked) = self.sort_tools(ui) {
                        action = Some(clicked);
                    }
                });
            });
        action
    }

    #[rustfmt::skip]
    #[component]
    fn filter_chip(&self, ui: &mut Ui) -> bool {
        let tr = ui.translator();
        let label = display_filter_label(self.filter);
        let chip_text_max = (self.width - 176.).max(56.);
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
        let tr = ui.translator();
        let mut action = None;
        row().shrink(0.).align(Align::Center).gap(4.).show(ui, |ui| {
            let sort_label = if self.by_type {
                "Type"
            } else if self.ascending { "A–Z" } else { "Z–A" };
            if button_base(tr("Reverse sort")).height(shadcn::COMPACT).padding_x(8.).gap(4.).radius(6.)
                .border(1., EDGE).background(if !self.ascending { Color::Selection } else { Color::Control })
                .hover_background(Color::ControlHover).center().show_children(ui, |ui| {
                    glyph(ui, "sort", 12., if !self.ascending { Color::Accent } else { MUTED });
                    TextRole::Section.text(tr(sort_label))
                        .color(if !self.ascending { Color::Accent } else { MUTED }).show(ui);
                }).response.clicked()
            {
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
