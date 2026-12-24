use super::radix;
use crate::i18n::Messages;
use crate::i18n::interpolate;
use crate::{icons, model::Item};
use plico::BoxShadow;
use plico_tree::prelude::*;
use plico_tree::widgets::{Button, Flex};

pub(crate) const RADIUS: f32 = 8.;
pub(crate) use super::radix::TextRole;
pub(crate) use plico_ui::{ControlSize, SelectionState};

pub(crate) const VAULT_EDGE_INSET: f32 = 8.;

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

pub(crate) fn minutes_label(ui: &Ui, value: u32) -> String {
    let tr = ui.translator();
    if value == 1 {
        tr("1 minute").into()
    } else {
        interpolate(tr("{value} minutes"), &[("value", &value)])
    }
}

pub(crate) fn idle_lock_label(ui: &Ui, minutes: u32) -> String {
    let tr = ui.translator();
    let duration = minutes_label(ui, minutes);
    interpolate(
        tr("Auto-lock after {duration} of inactivity"),
        &[("duration", &duration)],
    )
}

pub(crate) fn synced_label(ui: &Ui, at: i64) -> String {
    let tr = ui.translator();
    let time = relative_time(ui, unix_seconds(), at);
    interpolate(tr("Synced {time}"), &[("time", &time)])
}

pub(crate) fn relative_time(ui: &Ui, now: i64, at: i64) -> String {
    let tr = ui.translator();
    let seconds = now.saturating_sub(at).max(0);
    let (template, count) = match seconds {
        0..=59 => return tr("Just now").into(),
        60..=3599 => (tr("{count} min"), seconds / 60),
        3600..=86399 => (tr("{count} hr"), seconds / 3600),
        _ => (tr("{count} d"), seconds / 86400),
    };
    interpolate(template, &[("count", &count)])
}

pub(crate) fn labeled_entries(ui: &Ui, values: &[(&str, &str)]) -> Vec<(String, String)> {
    let tr = ui.translator();
    values
        .iter()
        .map(|(a, b)| ((*a).to_owned(), tr(b).to_owned()))
        .collect()
}

/// Render a model-backed editor buffer with the native retained input controls.
#[rustfmt::skip]
#[component]
pub(crate) fn buffer_input(
    ui: &mut Ui<'_>,
    label: &str,
    buffer: &plico::TextBuffer,
    style: impl for<'a> FnOnce(plico_tree::widgets::TextInput<'a>) -> plico_tree::widgets::TextInput<'a>,
) -> TextInputResponse {
    let tr = ui.translator();
    if buffer.is_secret() {
        return style(password_input(tr(label), buffer).multiline(buffer.is_multiline())).show(ui);
    }
    let mut value = buffer.with_value(str::to_owned);
    let response =
        style(text_input(tr(label), &mut value).multiline(buffer.is_multiline())).show(ui);
    if response.changed() {
        buffer.set(zeroize::Zeroizing::new(value));
    }
    response
}

#[rustfmt::skip]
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

pub(crate) fn accent_soft(ui: &Ui) -> Color {
    Color::Literal(if ui.theme().is_dark() {
        0x0d2847
    } else {
        0xe6f4fe
    })
}

/// Primary content surfaces use a soft shadow and hairline border.
#[track_caller]
pub fn surface() -> Flex {
    plico_ui::group().elevation(Elevation {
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
    plico_ui::group().background(Color::Control)
}

#[rustfmt::skip]
#[component]
pub(crate) fn hairline_divider(ui: &mut Ui) {
    column().width_full().height(1.).shrink(0.).background(EDGE).show(ui, |_| {});
}

#[rustfmt::skip]
#[component]
pub(crate) fn vertical_divider(ui: &mut Ui, height: f32) {
    column().size(1., height).shrink(0.).background(EDGE).show(ui, |_| {});
}

#[rustfmt::skip]
#[component]
pub fn picker(ui: &mut Ui, label: &str, value: &mut String, entries: &[(String, String)]) {
    let tr = ui.translator();
    let options: Vec<_> = entries.iter().map(|(value, label)| {
        SelectOption::new(crate::model::business_key(value), value.clone(), label.as_str())
    }).collect();
    select(tr(label), value, &options).width(260.).show(ui);
}

/// Ordinary diagnostics use the native host clipboard, independently of the
/// account worker, so copying never clears an error or starts an SDK session.
#[rustfmt::skip]
#[component]
pub fn copyable_error(ui: &mut Ui, message: &str) -> bool {
    let tr = ui.translator();
    if message.is_empty() {
        return false;
    }
    let mut copied = false;
    column().width_full().gap(6.).show(ui, |ui| {
        column().width_full().selectable(true).show(ui, |ui| {
            text(tr(message)).color(Color::Danger).show(ui);
        });
        copied = button(tr("Copy error")).icon(icons::get("copy")).radius(RADIUS).font_size(TextRole::Body.style().size)
            .show(ui).clicked();
    });
    copied
}

#[rustfmt::skip]
#[component]
pub fn glyph(ui: &mut Ui, name: &str, size: f32, color: Color) {
    icon(icons::get(name)).size(size, size).color(color).show(ui);
}

/// Icon with Plico's native paint-only scale/crossfade transition when its
/// artwork changes at the same declaration site.
#[rustfmt::skip]
#[component]
pub fn glyph_transition(ui: &mut Ui, name: &str, size: f32, color: Color) {
    icon(icons::get(name)).size(size, size).color(color).content_transition().show(ui);
}

#[rustfmt::skip]
#[component]
pub fn tool(ui: &mut Ui, name: &str, label: &str, disabled: bool) -> bool {
    tool_response(ui, name, label, disabled, ICON).clicked()
}

#[rustfmt::skip]
#[component]
pub(super) fn tool_response(
    ui: &mut Ui,
    name: &str,
    label: &str,
    disabled: bool,
    ink: Color,
) -> Response {
    let tr = ui.translator();
    radix::regular_icon(plico_ui::icon_button(tr(label), ControlSize::Large)).disabled(disabled)
        .tooltip(tr(label)).show_children(ui, |ui| {
            glyph(ui, name, 16., ink);
        }).response
}

pub(super) fn toolbar_button<'a>(ui: &Ui, label: &'a str) -> Button<'a> {
    let tr = ui.translator();
    let size = ControlSize::Regular;
    radix::regular_button(plico_ui::action_style(
        ui,
        plico_ui::toolbar_button(tr(label), size),
        size,
    ))
    .radius(6.)
}

pub(super) fn toolbar_icon<'a>(ui: &Ui, label: &'a str) -> Button<'a> {
    let tr = ui.translator();
    let size = ControlSize::Regular;
    radix::regular_icon(plico_ui::action_style(
        ui,
        plico_ui::icon_button(tr(label), size),
        size,
    ))
    .radius(6.)
}

/// A labeled action with the same height as icon-only toolbar controls.
#[rustfmt::skip]
#[component]
pub fn toolbar_action(
    ui: &mut Ui,
    icon_name: &str,
    text_label: &str,
    aria: &str,
    primary: bool,
    disabled: bool,
) -> bool {
    let tr = ui.translator();
    let fg = if primary { Color::OnAccent } else { INK };
    let icon_color = if primary { Color::OnAccent } else { MUTED };
    let action = toolbar_button(ui, aria);
    let action = if primary {
        action.background(Color::Accent).hover_background(Color::AccentHover).pressed_background(Color::AccentPressed)
    } else {
        action
    };
    action.disabled(disabled).show_children(ui, |ui| {
        glyph(ui, icon_name, radix::ICON_SIZE, icon_color);
        TextRole::Label.text(tr(text_label)).color(fg).show(ui);
    }).response.clicked()
}

#[rustfmt::skip]
#[component]
pub fn toolbar_tool(ui: &mut Ui, name: &str, label: &str, disabled: bool) -> bool {
    let tr = ui.translator();
    toolbar_icon(ui, label).disabled(disabled).tooltip(tr(label)).show_children(ui, |ui| {
        glyph_transition(ui, name, radix::ICON_SIZE, ICON);
    }).response.clicked()
}

#[rustfmt::skip]
#[component]
pub(crate) fn vault_tool(ui: &mut Ui, name: &str, label: &str, disabled: bool) -> bool {
    let tr = ui.translator();
    toolbar_icon(ui, label).disabled(disabled).tooltip(tr(label)).show_children(ui, |ui| {
        glyph(ui, name, radix::ICON_SIZE, ICON);
    }).response.clicked()
}

/// Password input paired with an overlaid eye visibility toggle button.
#[rustfmt::skip]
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
    let tr = ui.translator();
    let eye = radix::COMPACT;
    let inset = (radix::CONTROL - eye) * 0.5;
    let mut response = None;
    let mut toggled = false;
    let (show_label, hide_label) = toggle_labels;
    column().position(plico::Position::Relative).width_full().show(ui, |ui| {
        let is_visible = *visible;
        response = Some(buffer_input(ui, aria, buffer, |input| {
            style(
                radix::form_field(input).width_full().padding_right(eye + inset * 2.).password_visible(is_visible)
                    .disabled(disabled),
            )
        }));
        let action = tr(if is_visible { hide_label } else { show_label });
        toggled = button_base(action).absolute_right(inset, inset).size(eye, eye).padding(4.)
            .radius(plico_ui::CONTROL_RADIUS).background(Color::Rgba(0)).hover_background(Color::ControlHover)
            .disabled(disabled).show_children(ui, |ui| {
                glyph_transition(ui, if is_visible { "eye-off" } else { "eye" }, 16., MUTED);
            }).response.clicked();
    });
    if toggled {
        *visible = !*visible;
        ui.request_rebuild();
    }
    response.expect("reveal password input renders once")
}

#[rustfmt::skip]
#[component]
pub fn brand(ui: &mut Ui, item: &Item, size: f32) {
    let white = Color::Literal(0xffffff);
    let tile = if item.icon.is_some() { white } else { Color::Literal(item.color) };
    let initial = item.name.trim().chars().find(|c| c.is_alphanumeric()).and_then(|c| c.to_uppercase().next());
    let radius = (size * 0.26).round();
    column().position(plico::Position::Relative).size(size, size).shrink(0.).radius(radius).corner_smoothing(1.)
        .background(tile).border(
        if item.icon.is_some() { 1. } else { 0. },
        ui.theme().with_alpha(INK, 0.12),
    ).center().show(ui, |ui| {
        if item.icon.is_none() {
            super::effects::tint_finish(ui, tile, radius, 0.38);
        }
        if let Some(icon) = &item.icon {
            image(icon).size(size * 0.68, size * 0.68).show(ui);
        } else if item.kind == "login"
            && let Some(letter) = initial
        {
            text(format!("{letter}")).font_size((size * 0.49).round()).weight(700).color(white).show(ui);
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

pub(super) enum IdentityStyle {
    Compact,
    Card,
}

/// Logo and two shrinking text lines. The parent row owns spacing and trailing actions.
#[rustfmt::skip]
#[component]
pub(super) fn item_identity(ui: &mut Ui, item: &Item, style: IdentityStyle) {
    let (size, gap) = match style {
        IdentityStyle::Compact => (30., 1.),
        IdentityStyle::Card => (36., 2.),
    };
    brand(ui, item, size);
    column().width(0.).grow(1.).min_width(0.).gap(gap).show(ui, |ui| {
        let (title, subtitle) = match style {
            IdentityStyle::Compact => (TextRole::Label.text(&item.name), TextRole::Subheadline),
            IdentityStyle::Card => (
                TextRole::Body.text(&item.name).weight(650).color(INK),
                TextRole::Callout,
            ),
        };
        title.ellipsis(true).show(ui);
        subtitle.text(&item.user).color(MUTED).ellipsis(true).show(ui);
    });
}
