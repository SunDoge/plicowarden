use super::*;

/// Item actions live in the window header, as in Triwarden, instead of
/// taking a row above the detail cards.
#[rustfmt::skip]
#[component]
pub(super) fn item_actions(
    ui: &mut Ui,
    item: &Item,
    editable: bool,
    busy: bool,
) -> Option<ItemAction> {
    let tr = ui.translator();
    let mut selected = None;

    if item.deleted {
        column().max_width(90.).show(ui, |ui| {
            text(tr("In Trash")).color(MUTED).ellipsis(true).show(ui);
        });
        if radix::form_button(tr("Restore item")).icon(icons::get("restore")).primary().disabled(busy).show(ui)
            .clicked()
        {
            selected = Some(ItemAction::Restore);
        }
        if toolbar_tool(ui, "trash", "Delete permanently", busy) {
            selected = Some(ItemAction::Purge);
        }
        return selected;
    }
    if button_base(tr("Edit item")).height(radix::CONTROL).padding_x(12.).gap(6.).radius(RADIUS).border(1., EDGE)
        .background(Color::Panel).hover_background(Color::ControlHover).center().shrink(0.)
        .disabled(busy || !editable).show_children(ui, |ui| {
            glyph(ui, "edit", radix::ICON_SIZE, INK);
            TextRole::Label.text(tr("Edit")).color(INK).show(ui);
        }).response.clicked()
    {
        selected = Some(ItemAction::Edit);
    }
    row().height(radix::CONTROL).align(Align::Center).gap(1.).padding_x(2.).radius(RADIUS).background(Color::Control)
        .border(1., EDGE).show(ui, |ui| {
            for (icon_name, label, active, action) in [
                (
                    "star",
                    if item.favorite { "Unfavorite" } else { "Favorite" },
                    item.favorite,
                    ItemAction::Favorite(!item.favorite),
                ),
                ("copy", "Duplicate item", false, ItemAction::Duplicate),
                (
                    "archive",
                    if item.archived { "Unarchive" } else { "Archive item" },
                    item.archived,
                    ItemAction::Archive(!item.archived),
                ),
                ("folder", "Move to folder", false, ItemAction::Move),
                ("trash", "Move to trash", false, ItemAction::Trash),
            ] {
                if ui.keyed(icon_name, |ui| {
                    button_base(tr(label)).size(26., 26.).padding(0.).radius(5.).border(0., EDGE).center()
                        .background(Color::Rgba(0)).hover_background(Color::ControlHover).disabled(busy || !editable)
                        .tooltip(tr(label)).show_children(ui, |ui| {
                            glyph(ui, icon_name, 14., if active { Color::Literal(0xc39831) } else { MUTED });
                        }).response.clicked()
                }) {
                    selected = Some(action);
                }
            }
        });
    selected
}
