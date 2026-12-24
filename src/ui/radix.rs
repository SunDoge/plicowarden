//! Vault-specific layout around Plico's Nova components.
use plico_tree::prelude::{Align, Ui, column, row};
pub(crate) use plico_ui::nova::{
    COMPACT, CONTROL, ICON_SIZE, TextRole, button as form_button, field as form_field,
};

pub(crate) fn theme(dark: bool) -> plico::Theme {
    plico::Theme {
        metrics: plico_ui::nova::theme(dark).metrics,
        ..plico_ui::desktop_theme(dark)
    }
}

pub(crate) enum Dialog {
    Prompt,
    Panel,
}

pub(crate) fn dialog_style(ui: &plico_tree::prelude::Ui) -> crate::vault_schema::DialogStyle {
    let style = super::vault_layout::style(ui);
    let [width, height] = ui.viewport_size();
    if width < 560. || height < 540. {
        style.compact_dialogs
    } else {
        style.dialogs
    }
}

#[track_caller]
pub(crate) fn dialog<'a>(
    ui: &plico_tree::prelude::Ui,
    title: &'a str,
    open: bool,
    kind: Dialog,
) -> plico_tree::widgets::Modal<'a> {
    let style = dialog_style(ui);
    let width = match kind {
        Dialog::Prompt => style.prompt_width,
        Dialog::Panel => style.panel_width,
    };
    plico_ui::nova::dialog(title, open)
        .width((width as f32).min((ui.viewport_width() - 32.).max(1.)))
        .padding(style.inset as f32)
        .gap(style.gap as f32)
}

// Shared metrics for vault details and scrollable tool pages.
pub(super) const PAGE_TOP: f32 = 12.;
pub(super) fn page_gap(ui: &Ui, compact: bool) -> f32 {
    let d = super::vault_layout::style(ui).detail;
    if compact {
        d.compact_gap as f32
    } else {
        d.gap as f32
    }
}

#[track_caller]
pub(super) fn page(ui: &Ui, compact: bool) -> plico_tree::widgets::Flex {
    let d = super::vault_layout::style(ui).detail;
    column()
        .width_full()
        .shrink(0.)
        .position(plico::Position::Relative)
        .padding_x(if compact {
            d.compact_inset as f32
        } else {
            d.inset as f32
        })
        .padding_top(PAGE_TOP)
        .padding_bottom(if compact { 16. } else { 24. })
        .gap(page_gap(ui, compact))
}

#[track_caller]
pub(super) fn card(ui: &Ui) -> plico_tree::widgets::Flex {
    let d = super::vault_layout::style(ui).detail;
    plico_ui::nova::card()
        .width_full()
        .padding(d.card_inset as f32)
        .gap(d.card_gap as f32)
}

#[track_caller]
pub(super) fn actions() -> plico_tree::widgets::Flex {
    row().width_full().align(Align::Center).gap(8.).wrap(true)
}
