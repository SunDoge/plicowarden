use super::*;

pub(super) struct ItemRow<'a> {
    pub item: &'a Item,
    pub row_height: f32,
    pub active: bool,
    pub selected: bool,
    pub authenticated: bool,
    pub busy: bool,
    pub editing: bool,
    pub bulk: &'a mut crate::model::BulkState,
}

pub(super) struct RowResponse {
    pub focused: bool,
    pub command: Option<ItemAction>,
    pub quick_copy: Option<&'static str>,
}

impl ItemRow<'_> {
    #[rustfmt::skip]
    #[component]
    pub(super) fn show(&mut self, ui: &mut Ui) -> RowResponse {
        let item = self.item;
        let row_height = self.row_height;
        let active = self.active;
        let selected = self.selected;
        let mut quick_field = None;
        let state = SelectionState::new(selected, active);
        let highlight = state.fill();
        let quick_copy = selected
            && self.authenticated
            && !self.bulk.mode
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
        let can_act = self.authenticated && !self.busy && !self.editing;
        let style = vault_layout::style(ui).rows;
        let menu_items = item_context_menu(ui, item, can_act);
        let (_, ctx_command) = context_menu(&item.name).focusable(false).show(
            ui,
            row().width_full().height(row_height + style.gap as f32).padding_x(style.inset as f32).shrink(0.).gap(6.)
                .align(Align::Center),
            &menu_items,
            |ui| {
                if self.bulk.mode {
                    bulk_toggle(ui, item, self.bulk, self.busy);
                }
                let select_button = plico_ui::list_item(format!("Select {}", item.name), state).width(0.).grow(1.)
                    .min_width(0.).height(row_height).gap(style.icon_gap as f32).disabled(self.busy || self.editing);
                // Keep the selection full-width. Reserve text space for the
                // independently focusable controls painted above it.
                let select_button = if quick_copy {
                    select_button.padding_right(shadcn::CONTROL * actions.len() as f32 + 10.)
                } else {
                    select_button
                };
                let response =
                    effects::lit_button(ui, select_button, self.busy || self.editing, |ui| {
                        if !selected || active {
                            effects::row_finish(ui, selected, highlight);
                        }

                        summary(ui, item, row_height, state, quick_copy);
                    });
                clicked = response.clicked();
                focused = response.focused();
                if quick_copy {
                    row().absolute_right(style.inset as f32, style.gap as f32 * 0.5).height(row_height)
                        .align(Align::Center).gap(0.).show(ui, |ui| {
                            for (field, icon_name, label, available) in actions {
                                if ui.keyed(field, |ui| {
                                    if !available {
                                        box_().width(shadcn::CONTROL).show(ui);
                                        return false;
                                    }
                                    let action = tool_response(ui, icon_name, label, !can_act,
                                        state.foreground(ICON));
                                    focused |= action.focused();
                                    action.clicked()
                                }) {
                                    quick_field = Some(field);
                                }
                            }
                        });
                }
            },
        );

        RowResponse {
            focused,
            command: ctx_command.and_then(ItemAction::from_menu).or_else(|| clicked.then_some(ItemAction::Open)),
            quick_copy: quick_field,
        }
    }
}

#[rustfmt::skip]
#[component]
fn bulk_toggle(ui: &mut Ui, item: &Item, bulk: &mut crate::model::BulkState, busy: bool) {
    let checked = bulk.selected.contains(&item.id);
    if button_base(format!("Toggle bulk selection for {}", item.name)).size(22., 22.).radius(RADIUS).padding(2.)
        .border(1., Color::Border).selected(checked).background(if checked { Color::Accent } else { Color::Control })
        .disabled(busy).show_children(ui, |ui| {
            if checked {
                glyph(ui, "check", 16., Color::OnAccent);
            }
        }).response.clicked()
    {
        if checked {
            bulk.selected.remove(&item.id);
        } else if bulk.selected.len() < 500 {
            bulk.selected.insert(item.id.clone());
        }
    }
}

#[rustfmt::skip]
#[component]
fn summary(ui: &mut Ui, item: &Item, row_height: f32, state: SelectionState, quick_copy: bool) {
    let style = vault_layout::style(ui).rows;
    let primary = state.foreground(INK);
    let secondary = state.foreground(MUTED);
    brand(ui, item, (row_height - 16.).min(38.));
    column().width(0.).grow(1.).min_width(0.).gap(2.).show(ui, |ui| {
        TextRole::Label.text(&item.name).weight(650).font_size(style.title as f32).line_height(style.title as f32 + 6.)
            .color(primary).ellipsis(true).show(ui);
        if !item.user.is_empty() {
            TextRole::Callout.text(&item.user).font_size(style.subtitle as f32)
                .line_height(style.subtitle as f32 + 4.).color(secondary).ellipsis(true).show(ui);
        }
    });
    if !quick_copy && (item.favorite || item.has_totp || item.has_passkey) {
        row().shrink(0.).gap(4.).align(Align::Center).padding_x(2.).show(ui, |ui| {
            let icons = [
                ("star", item.favorite, vault_layout::FAVORITE),
                ("clock", item.has_totp, vault_layout::CODE),
                ("key", item.has_passkey, vault_layout::PASSKEY),
            ];
            for (slot, show, artwork) in icons {
                ui.keyed(slot, |ui| {
                    if show {
                        menu_icon(ui, artwork, 16.);
                    } else {
                        box_().width(16.).show(ui);
                    }
                });
            }
        });
    }
}
