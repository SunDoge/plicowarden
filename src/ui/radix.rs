//! Radix Themes logical sizes. Native font fallback and platform caption
//! geometry stay with Plico. See https://www.radix-ui.com/themes/docs/theme/typography
use plico_tree::prelude::{Align, Ui, column, row};
use plico_tree::widgets::{Button, Text, TextInput};
use plico_ui::{ControlSize, TypeStyle};
use std::borrow::Cow;

pub(crate) const CONTROL: f32 = 32.;
pub(crate) const COMPACT: f32 = 24.;
pub(crate) const ICON_SIZE: f32 = 16.;

#[derive(Clone, Copy)]
pub(crate) enum TextRole {
    Caption,
    Subheadline,
    Callout,
    Section,
    Body,
    Label,
    Headline,
    Title3,
    Title2,
    Title1,
    LargeTitle,
}

impl TextRole {
    pub const fn style(self) -> TypeStyle {
        let (size, line_height, weight) = match self {
            Self::Caption | Self::Subheadline | Self::Callout => (12., 16., 400),
            Self::Section => (12., 16., 600),
            Self::Body => (14., 20., 400),
            Self::Label => (14., 20., 500),
            Self::Headline => (14., 20., 600),
            Self::Title3 => (16., 24., 400),
            Self::Title2 => (18., 26., 400),
            Self::Title1 => (20., 28., 400),
            Self::LargeTitle => (24., 30., 400),
        };
        TypeStyle {
            size,
            line_height,
            weight,
        }
    }

    pub const fn emphasized(self) -> TypeStyle {
        TypeStyle {
            weight: if matches!(self, Self::Title1 | Self::LargeTitle) {
                700
            } else {
                600
            },
            ..self.style()
        }
    }

    pub fn text<'a>(self, value: impl Into<Cow<'a, str>>) -> Text<'a> {
        self.style().text(value)
    }
}

pub(crate) fn theme(dark: bool) -> plico::Theme {
    let mut theme = plico_ui::desktop_theme(dark);
    theme.metrics.font_size = TextRole::Body.style().size as u16;
    theme.metrics.label_size = TextRole::Callout.style().size as u16;
    theme.metrics.title_size = TextRole::Title1.style().size as u16;
    theme.metrics.control_height = CONTROL as u16;
    theme
}

pub(crate) fn form_button<'a>(label: impl Into<Cow<'a, str>>) -> Button<'a> {
    ControlSize::Large
        .button(label)
        .height(CONTROL)
        .font_size(TextRole::Body.style().size)
        .padding_x(12.)
}
pub(crate) fn form_field(input: TextInput<'_>) -> TextInput<'_> {
    ControlSize::Large
        .field(input)
        .height(CONTROL)
        .font_size(TextRole::Body.style().size)
        .padding_x(8.)
}
pub(crate) fn regular_button(button: Button<'_>) -> Button<'_> {
    button
        .height(CONTROL)
        .min_height(CONTROL)
        .max_height(CONTROL)
        .font_size(TextRole::Body.style().size)
}
pub(crate) fn regular_icon(button: Button<'_>) -> Button<'_> {
    regular_button(button)
        .width(CONTROL)
        .min_width(CONTROL)
        .max_width(CONTROL)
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

// The pinned Modal clips its body at the content edge. Reserve the outer
// ring inside that scrollport until Modal provides its own focus gutter.
pub(crate) struct DialogSurface<'a> {
    modal: plico_tree::widgets::Modal<'a>,
    gutter: f32,
    gap: f32,
}

impl DialogSurface<'_> {
    pub(crate) fn dismiss_on_escape(mut self, value: bool) -> Self {
        self.modal = self.modal.dismiss_on_escape(value);
        self
    }

    pub(crate) fn dismiss_on_backdrop(mut self, value: bool) -> Self {
        self.modal = self.modal.dismiss_on_backdrop(value);
        self
    }

    pub(crate) fn motion(mut self, motion: plico::Motion) -> Self {
        self.modal = self.modal.motion(motion);
        self
    }

    pub(crate) fn show(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>),
    ) -> plico_tree::widgets::overlay::ModalResponse<()> {
        self.modal.show(ui, |ui| {
            column()
                .width_full()
                .shrink(0.)
                .padding(self.gutter)
                .gap(self.gap)
                .show(ui, children);
        })
    }
}

#[track_caller]
pub(crate) fn dialog<'a>(
    ui: &plico_tree::prelude::Ui,
    title: &'a str,
    open: bool,
    kind: Dialog,
) -> DialogSurface<'a> {
    let style = dialog_style(ui);
    let width = match kind {
        Dialog::Prompt => style.prompt_width,
        Dialog::Panel => style.panel_width,
    };
    let gutter = ui
        .theme()
        .metrics
        .resolved_focus_ring_width()
        .ceil()
        .min(style.inset as f32);
    DialogSurface {
        gutter,
        gap: style.gap as f32,
        modal: plico_tree::widgets::modal(title, open)
            .width((width as f32).min((ui.viewport_width() - 24.).max(1.)))
            .padding(style.inset as f32 - gutter),
    }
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
    super::surface()
        .width_full()
        .padding(d.card_inset as f32)
        .gap(d.card_gap as f32)
}

#[track_caller]
pub(super) fn actions() -> plico_tree::widgets::Flex {
    row().width_full().align(Align::Center).gap(8.).wrap(true)
}

#[rustfmt::skip]
#[plico_tree::component]
pub(super) fn toast_region(ui: &mut Ui, next: Option<plico::widgets::Toast>) {
    use plico::widgets::ToastHost;
    ui.local(
        || (0u64, None::<ToastHost>),
        |(serial, slot), ui| {
            // One notification at a time. A fresh mount replays both entry and
            // the live announcement even when the previous message was identical.
            if let Some(toast) = next {
                *serial = serial.wrapping_add(1);
                slot.insert(ToastHost::default()).add(toast);
            }
            if let Some(host) = slot
                && !toast_card(ui, host, *serial)
            {
                *slot = None;
            }
        },
    );
}

// Desktop geometry and motion follow shadcn/ui toast.tsx (shadcn@2.3.0)
// and Radix Toast's pause/resume and dismissal behavior.
#[rustfmt::skip]
#[plico_tree::component]
fn toast_card(ui: &mut Ui, host: &mut plico::widgets::ToastHost, serial: u64) -> bool {
    use super::Messages;
    use plico_tree::prelude::*;
    let now = ui.now();
    let duration = if ui.display_preferences().reduce_motion { 0 } else { 200 };
    let (frames, _) = host.step_frame(now, duration);
    let Some(frame) = frames.first() else {
        return false;
    };
    let width = (ui.viewport_width() - 32.).clamp(0., 388.);
    let offset = 1. - frame.value;
    let (right, bottom) = if frame.exiting { (16. - (width + 16.) * offset, 16.) } else { (16., 16. - 112. * offset) };
    let mut close = false;
    let mut action = false;
    let mut held = false;
    let tr = ui.translator();
    column().key(serial).absolute_bottom_right(right, bottom).width(width).track_hover().radius(8.)
        .background(Color::Panel).border(1., Color::Border).padding(24.).padding_right(36.).gap(4.)
        .aria_log("Toasts").show(ui, |ui| {
            held = ui.hover_within();
            TextRole::Headline.text(frame.title.as_str()).color(frame.accent).show(ui);
            if let Some(description) = &frame.description {
                TextRole::Body.text(description.as_str()).color(Color::Muted).show(ui);
            }
            if let Some(label) = &frame.action {
                action = button(label.as_str()).show(ui).clicked();
            }
            let response = button_base(tr("Close toast")).absolute_right(8., 8.).size(24., 24.).radius(4.).center()
                .hover_background(Color::Control).show_children(ui, |ui| {
                    icon(crate::icons::get("close")).size(16., 16.).color(Color::Muted).show(ui);
                });
            close = response.clicked();
            held |= response.focused();
        });
    let ids = std::slice::from_ref(&frame.id);
    let result = host.finish_frame(now, held, if action { ids } else { &[] }, if close { ids } else { &[] });
    if result.state_changed {
        ui.request_rebuild();
    }
    if result.animating {
        ui.request_animation_frame();
    } else if let Some(at) = result.next_expiry {
        ui.request_rebuild_at(at);
    }
    result.has_visible
}
