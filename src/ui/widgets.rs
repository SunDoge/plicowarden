use crate::i18n::Messages;
use crate::{icons, model::Item};
use plico::BoxShadow;
use plico_tree::prelude::*;
use plico_tree::widgets::{Button, Flex};

pub(crate) const RADIUS: f32 = crate::display::CORNER_RADIUS as f32;
// Desktop type roles are in logical points, independent of display scale.
pub(crate) mod type_size {
    pub const CAPTION: f32 = 11.;
    pub const SECONDARY: f32 = 12.;
    pub const BODY: f32 = 13.;
    pub const TITLE: f32 = 22.;
}

/// MyGO's list and sidebar keep their selection when focus leaves the pane.
/// The inactive fill stays neutral so only one region claims keyboard focus.
#[derive(Clone, Copy)]
pub(crate) struct SelectionInk {
    pub fill: Color,
    pub title: Color,
    pub subtitle: Color,
}

impl SelectionInk {
    pub fn new(ui: &Ui, active: bool) -> Self {
        if active {
            Self {
                fill: if ui.theme().is_dark() {
                    Color::Literal(0x3065cc)
                } else {
                    Color::Accent
                },
                title: Color::Literal(0xffffff),
                subtitle: Color::Literal(0xf4f7ff),
            }
        } else {
            Self {
                fill: Color::Selection,
                title: INK,
                subtitle: MUTED,
            }
        }
    }
}

pub(crate) const VAULT_EDGE_INSET: f32 = 8.;
pub(crate) const REVEAL_INPUT_PADDING: plico::Edges<f32> = plico::Edges::new(6., 42., 6., 10.);

pub const INK: Color = Color::Foreground;
pub const MUTED: Color = Color::Muted;
pub const EDGE: Color = Color::Border;
pub const ICON: Color = Color::Muted;

pub(crate) fn account_initial(email: &str) -> char {
    email
        .trim()
        .chars()
        .next()
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('A')
}

pub(crate) fn unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

pub(crate) fn relative_time(now: i64, at: i64) -> String {
    let seconds = (now - at).max(0);
    match seconds {
        0..=59 => "Just now".into(),
        60..=3599 => format!("{} min", seconds / 60),
        3600..=86399 => format!("{} hr", seconds / 3600),
        _ => format!("{} d", seconds / 86400),
    }
}

pub(crate) fn labeled_entries(ui: &Ui, values: &[(&str, &str)]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|(a, b)| ((*a).to_owned(), ui.msg(b).to_owned()))
        .collect()
}

/// Render a model-backed editor buffer with the native retained input controls.
#[component]
pub(crate) fn buffer_input(
    ui: &mut Ui<'_>,
    label: &str,
    buffer: &plico::TextBuffer,
    style: impl for<'a> FnOnce(plico_tree::widgets::TextInput<'a>) -> plico_tree::widgets::TextInput<'a>,
) -> TextInputResponse {
    if buffer.is_secret() {
        return style(password_input(ui.msg(label), buffer).multiline(buffer.is_multiline()))
            .show(ui);
    }
    let mut value = buffer.with_value(str::to_owned);
    let response =
        style(text_input(ui.msg(label), &mut value).multiline(buffer.is_multiline())).show(ui);
    if response.changed() {
        buffer.set(zeroize::Zeroizing::new(value));
    }
    response
}

#[component]
pub(crate) fn loop_progress(
    ui: &mut Ui<'_>,
    _: &str,
    period: std::time::Duration,
    ease: Easing,
) -> f32 {
    if ui.display_preferences().reduce_motion {
        return 0.5;
    }
    let now = ui.now();
    ui.local(
        || now,
        |started, ui| {
            ui.request_animation_frame();
            let elapsed = now.saturating_sub(*started);
            ease.sample((elapsed.as_secs_f64() / period.as_secs_f64()).fract()) as f32
        },
    )
}

#[track_caller]
pub(crate) fn quiet_nav<'t>(
    label: impl Into<std::borrow::Cow<'t, str>>,
    selected: bool,
) -> Button<'t> {
    button(label)
        .width_full()
        .align(Align::Center)
        .focus_ring_offset(-2.)
        .selected(selected)
        .background(if selected {
            Color::Selection
        } else {
            Color::Rgba(0)
        })
        .hover_background(if selected {
            Color::Selection
        } else {
            Color::ControlHover
        })
        .text_color(if selected { Color::Accent } else { INK })
}

/// Primary content surfaces use a soft shadow and hairline border.
#[track_caller]
pub fn surface() -> Flex {
    column()
        .width_full()
        .shrink(0.)
        .radius(RADIUS)
        .border(1., EDGE)
        .background(Color::Panel)
        .elevation(Elevation {
            contact: Some(BoxShadow {
                offset_x: 0.,
                offset_y: 4.,
                blur: 14.,
                spread: -2.,
                color: Color::Literal(0x0f172a),
                opacity: 0.08,
            }),
            ambient: None,
        })
}

/// Inset grouping surface used inside an already-white sheet or modal,
/// preventing white-on-white double-card noise.
#[track_caller]
pub fn inset_card() -> Flex {
    column()
        .width_full()
        .shrink(0.)
        .radius(RADIUS)
        .border(1., EDGE)
        .background(Color::Control)
}

#[component]
pub(crate) fn hairline_divider(ui: &mut Ui) {
    column()
        .width_full()
        .height(1.)
        .shrink(0.)
        .background(EDGE)
        .show(ui, |_| {});
}

#[component]
pub(crate) fn vertical_divider(ui: &mut Ui, height: f32) {
    column()
        .width(1.)
        .height(height)
        .shrink(0.)
        .background(EDGE)
        .show(ui, |_| {});
}

#[component]
pub fn picker(ui: &mut Ui, label: &str, value: &mut String, entries: &[(String, String)]) {
    let options: Vec<_> = entries
        .iter()
        .map(|(value, label)| {
            SelectOption::new(
                crate::model::business_key(value),
                value.clone(),
                label.as_str(),
            )
        })
        .collect();
    select(ui.msg(label), value, &options).width(260.).show(ui);
}

/// Ordinary diagnostics use the native host clipboard, independently of the
/// account worker, so copying never clears an error or starts an SDK session.
#[component]
pub fn copyable_error(ui: &mut Ui, message: &str) -> bool {
    if message.is_empty() {
        return false;
    }
    let mut copied = false;
    column().width_full().gap(6.).show(ui, |ui| {
        column().width_full().selectable(true).show(ui, |ui| {
            text(ui.msg(message)).color(Color::Danger).show(ui);
        });
        copied = button(ui.msg("Copy error"))
            .icon(icons::get("copy"))
            .radius(RADIUS)
            .font_size(13.)
            .show(ui)
            .clicked();
    });
    copied
}

#[component]
pub fn glyph(ui: &mut Ui, name: &str, size: f32, color: Color) {
    icon(icons::get(name))
        .size(size, size)
        .color(color)
        .show(ui);
}

/// Icon with Plico's native paint-only scale/crossfade transition when its
/// artwork changes at the same declaration site.
#[component]
pub fn glyph_transition(ui: &mut Ui, name: &str, size: f32, color: Color) {
    icon(icons::get(name))
        .size(size, size)
        .color(color)
        .content_transition()
        .show(ui);
}

#[component]
pub fn tool(ui: &mut Ui, name: &str, label: &str, disabled: bool) -> bool {
    button_base(ui.msg(label))
        .width(32.)
        .min_width(32.)
        .max_width(32.)
        .height(32.)
        .min_height(32.)
        .max_height(32.)
        .shrink(0.)
        .padding(7.)
        .radius(RADIUS)
        .corner_smoothing(1.)
        .disabled(disabled)
        .tooltip(ui.msg(label))
        .show_children(ui, |ui| {
            glyph(ui, name, 16., ICON);
        })
        .response
        .clicked()
}

/// Scope the interactive material to window chrome. A tool reused inside
/// a document keeps its quiet face without a backdrop pass per row.
pub(super) struct ToolbarGlass(pub LiquidGlass);

pub(super) fn toolbar_button<'a>(ui: &Ui, label: &'a str, height: f32) -> Button<'a> {
    let base = button_base(ui.msg(label)).height(height).radius(RADIUS);
    match ui.env::<ToolbarGlass>() {
        Some(ToolbarGlass(glass)) if glass.enabled => base.radius(height * 0.5).material(*glass),
        _ => base,
    }
}

/// A labeled action with the same height as icon-only toolbar controls.
#[component]
pub fn toolbar_action(
    ui: &mut Ui,
    icon_name: &str,
    text_label: &str,
    aria: &str,
    primary: bool,
    disabled: bool,
) -> bool {
    let bg = if primary {
        Color::Accent
    } else {
        Color::Rgba(0)
    };
    let hover = if primary {
        Color::AccentHover
    } else {
        Color::ControlHover
    };
    let fg = if primary { Color::OnAccent } else { INK };
    let icon_color = if primary { Color::OnAccent } else { MUTED };

    toolbar_button(ui, aria, 28.)
        .min_height(28.)
        .max_height(28.)
        .padding_x(10.)
        .gap(6.)
        .corner_smoothing(1.)
        .border(0., EDGE)
        .background(bg)
        .hover_background(hover)
        .align(Align::Center)
        .justify(Justify::Center)
        .shrink(0.)
        .disabled(disabled)
        .show_children(ui, |ui| {
            glyph(ui, icon_name, 14., icon_color);
            text(ui.msg(text_label))
                .font_size(type_size::BODY)
                .weight(500)
                .color(fg)
                .show(ui);
        })
        .response
        .clicked()
}

#[component]
pub fn toolbar_tool(ui: &mut Ui, name: &str, label: &str, disabled: bool) -> bool {
    toolbar_button(ui, label, 28.)
        .width(32.)
        .min_width(32.)
        .max_width(32.)
        .min_height(28.)
        .max_height(28.)
        .shrink(0.)
        .padding(6.)
        .corner_smoothing(1.)
        .disabled(disabled)
        .tooltip(ui.msg(label))
        .show_children(ui, |ui| {
            glyph_transition(ui, name, 16., ICON);
        })
        .response
        .clicked()
}

#[component]
pub(crate) fn vault_tool(ui: &mut Ui, name: &str, label: &str, disabled: bool) -> bool {
    toolbar_button(ui, label, 26.)
        .width(26.)
        .min_width(26.)
        .min_height(26.)
        .max_width(26.)
        .max_height(26.)
        .shrink(0.)
        .padding(6.)
        .corner_smoothing(1.)
        .border(0., EDGE)
        .disabled(disabled)
        .tooltip(ui.msg(label))
        .show_children(ui, |ui| {
            glyph(ui, name, 14., ICON);
        })
        .response
        .clicked()
}

/// Password input paired with an overlaid eye visibility toggle button.
#[component]
pub(crate) fn reveal_password_input(
    ui: &mut Ui,
    aria: &str,
    buffer: &plico::TextBuffer,
    visible: &mut bool,
    toggle_labels: (&str, &str),
    disabled: bool,
    style: impl for<'a> FnOnce(plico_tree::widgets::TextInput<'a>) -> plico_tree::widgets::TextInput<'a>,
) -> TextInputResponse {
    let mut response = None;
    let mut toggled = false;
    let (show_label, hide_label) = toggle_labels;
    column()
        .position(plico::Position::Relative)
        .width_full()
        .show(ui, |ui| {
            let is_visible = *visible;
            response = Some(buffer_input(ui, aria, buffer, |input| {
                style(
                    input
                        .width_full()
                        .padding_edges(REVEAL_INPUT_PADDING)
                        .password_visible(is_visible)
                        .disabled(disabled),
                )
            }));
            let action = ui.msg(if is_visible { hide_label } else { show_label });
            toggled = button_base(action)
                .absolute_right(4., 4.)
                .width(28.)
                .height(28.)
                .padding(6.)
                .radius(RADIUS)
                .background(Color::Rgba(0))
                .hover_background(Color::ControlHover)
                .disabled(disabled)
                .show_children(ui, |ui| {
                    glyph_transition(ui, if is_visible { "eye-off" } else { "eye" }, 16., MUTED);
                })
                .response
                .clicked();
        });
    if toggled {
        *visible = !*visible;
        ui.request_rebuild();
    }
    response.expect("reveal password input renders once")
}

#[component]
pub fn brand(ui: &mut Ui, item: &Item, size: f32) {
    let white = Color::Literal(0xffffff);
    let tile = if item.icon.is_some() {
        white
    } else {
        Color::Literal(item.color)
    };
    let initial = item
        .name
        .trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .and_then(|c| c.to_uppercase().next());
    let radius = (size * 0.26).round();
    column()
        .position(plico::Position::Relative)
        .width(size)
        .height(size)
        .shrink(0.)
        .radius(radius)
        .corner_smoothing(1.)
        .background(tile)
        .border(
            if item.icon.is_some() { 1. } else { 0. },
            ui.theme().with_alpha(INK, 0.12),
        )
        .align(Align::Center)
        .justify(Justify::Center)
        .show(ui, |ui| {
            if item.icon.is_none() {
                super::effects::tint_finish(ui, tile, radius, 1.);
            }
            if let Some(icon) = &item.icon {
                image(icon).size(size * 0.68, size * 0.68).show(ui);
            } else if item.kind == "login"
                && let Some(letter) = initial
            {
                text(format!("{letter}"))
                    .font_size((size * 0.49).round())
                    .weight(700)
                    .color(white)
                    .show(ui);
            } else {
                let fallback = match item.kind.as_str() {
                    "login" => "globe",
                    "card" | "bank-account" => "card",
                    "identity" | "drivers-license" => "person",
                    "note" | "passport" => "note",
                    "ssh-key" => "terminal",
                    _ => "key",
                };
                glyph(ui, fallback, size * 0.5, white);
            }
        });
}
