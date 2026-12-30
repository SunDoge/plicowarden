use super::*;

/// Item actions live in the window header, as in Triwarden, instead of
/// taking a row above the detail cards.
#[rustfmt::skip]
#[component]
pub(in crate::ui) fn item_actions(
    ui: &mut Ui,
    item: &Item,
    editable: bool,
    busy: bool,
) -> Option<ItemAction> {
    let tr = ui.translator();
    let mut selected = None;

    if item.organization.is_some() && item.deleted {
        text(tr("In Trash")).color(MUTED).show(ui);
        return None;
    }
    if item.deleted {
        column().max_width(90.).show(ui, |ui| {
            text(tr("In Trash")).color(MUTED).ellipsis(true).show(ui);
        });
        if detail_button(ui, tr("Restore item"), &lucide::UNDO, true, busy) {
            selected = Some(ItemAction::Restore);
        }
        if toolbar_tool(ui, &lucide::TRASH, "Delete permanently", busy) {
            selected = Some(ItemAction::Purge);
        }
        return selected;
    }
    if button_base(tr("Edit item")).height(shadcn::CONTROL).padding_x(12.).gap(6.).radius(RADIUS).border(1., EDGE)
        .background(Color::Panel).hover_background(Color::ControlHover).center().shrink(0.)
        .disabled(busy || !editable).show_children(ui, |ui| {
            line_icon(ui, &lucide::PENCIL, shadcn::ICON_SIZE, INK);
            TextRole::Label.text(tr("Edit")).color(INK).show(ui);
        }).response.clicked()
    {
        selected = Some(ItemAction::Edit);
    }
    if item.organization.is_some() {
        return selected;
    }
    row().height(shadcn::CONTROL).align(Align::Center).gap(1.).padding_x(2.).radius(RADIUS).background(Color::Control)
        .border(1., EDGE).show(ui, |ui| {
            for (artwork, label, active, action) in [
                (
                    &lucide::STAR,
                    if item.favorite { "Unfavorite" } else { "Favorite" },
                    item.favorite,
                    ItemAction::Favorite(!item.favorite),
                ),
                (&lucide::COPY, "Duplicate item", false, ItemAction::Duplicate),
                (
                    &lucide::ARCHIVE,
                    if item.archived { "Unarchive" } else { "Archive item" },
                    item.archived,
                    ItemAction::Archive(!item.archived),
                ),
                (&lucide::FOLDER, "Move to folder", false, ItemAction::Move),
                (&lucide::TRASH, "Move to trash", false, ItemAction::Trash),
            ] {
                if ui.keyed(std::mem::discriminant(&action), |ui| {
                    button_base(tr(label)).size(26., 26.).padding(0.).radius(5.).border(0., EDGE).center()
                        .background(Color::Rgba(0)).hover_background(Color::ControlHover).disabled(busy || !editable)
                        .tooltip(tr(label)).show_children(ui, |ui| {
                            line_icon(ui, artwork, shadcn::ICON_SIZE,
                                if active { Color::Literal(0xc39831) } else { MUTED });
                        }).response.clicked()
                }) {
                    selected = Some(action);
                }
            }
        });
    selected
}
