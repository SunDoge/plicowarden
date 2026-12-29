use super::*;
use plico::{OpticalSpring, ShaderAsset};

struct SpringSlot {
    spring: OpticalSpring,
    last: std::time::Duration,
}

fn sample_spring(ui: &mut Ui, target: f32, omega: f32, damping: f32) -> (f32, bool) {
    let now = ui.now();
    let reduced_motion = ui.display_preferences().reduce_motion;
    ui.local(
        || SpringSlot {
            spring: OpticalSpring {
                x: target,
                ..Default::default()
            },
            last: now,
        },
        |slot, ui| {
            if reduced_motion {
                slot.spring.x = target;
                slot.spring.velocity = 0.;
                slot.last = now;
                return (target, false);
            }
            let dt = now
                .saturating_sub(slot.last)
                .as_secs_f32()
                .clamp(1. / 240., 0.05);
            slot.last = now;
            let moving = slot.spring.step(target, omega, damping, dt);
            if moving {
                ui.request_animation_frame();
            }
            (slot.spring.x, moving)
        },
    )
}

fn shader_color(theme: plico::Theme, color: Color) -> [f32; 4] {
    theme
        .resolve_rgba(color)
        .to_be_bytes()
        .map(|channel| f32::from(channel) / 255.)
}

// Plico invalidates every pointer subscriber on a move. Only the hovered
// row and its tile should subscribe, even when hundreds of items are visible.
#[derive(Clone, Copy)]
struct RowLight;

pub(crate) fn lit_button(
    ui: &mut Ui,
    button: plico_tree::widgets::Button<'_>,
    disabled: bool,
    content: impl FnOnce(&mut Ui),
) -> Response {
    let prefs = ui.display_preferences();
    if disabled || prefs.high_contrast || prefs.reduce_transparency || prefs.reduce_motion {
        return button.show_children(ui, content).response;
    }
    ui.local(
        || false,
        |lit, ui| {
            let response = button
                .track_hover()
                .show_children(ui, |ui| {
                    if *lit {
                        ui.provide(RowLight, content);
                    } else {
                        content(ui);
                    }
                })
                .response;
            if *lit != response.hovered() {
                *lit = response.hovered();
                ui.request_rebuild();
            }
            response
        },
    )
}

// Both materials use a local pointer in logical pixels followed by their
// constants. Reserve the same two slots for an unlit, stationary surface.
fn material(ui: &mut Ui, asset: &'static ShaderAsset, radius: f32, values: &[f32], follows: bool) {
    let surface = shader(asset)
        .absolute(0., 0.)
        .size_full()
        .radius(radius)
        .clip(true)
        .corner_smoothing(1.)
        .animated(false);
    let surface = if follows {
        surface.pointer_uniforms().values(&values[2..])
    } else {
        surface.values(values)
    };
    let _ = surface.show(ui);
}

// Static, local to the navigation rail. The window material samples it
// before the foreground is painted. No frame clock or pointer tracking.
static SIDEBAR_WASH: ShaderAsset = ShaderAsset::new(include_str!("effects/sidebar_wash.wgsl"));

pub(crate) fn sidebar_wash(ui: &mut Ui, percent: u32) {
    if percent > 0 {
        material(ui, &SIDEBAR_WASH, 0., &[percent as f32 / 100., 0.], false);
    }
}

static TINT_FINISH: ShaderAsset = ShaderAsset::new(include_str!("effects/tint_finish.wgsl"));

#[component]
pub(crate) fn tint_finish(ui: &mut Ui, tint: Color, radius: f32, strength: f32) {
    let prefs = ui.display_preferences();
    if prefs.high_contrast || prefs.reduce_transparency {
        return;
    }
    let [r, g, b, _] = shader_color(*ui.theme(), tint);
    let [ar, ag, ab, _] = shader_color(*ui.theme(), Color::Accent);
    material(
        ui,
        &TINT_FINISH,
        radius,
        &[-1., -1., r, g, b, strength, 0., 0., ar, ag, ab],
        ui.env::<RowLight>().is_some(),
    );
}

pub(crate) fn row_finish(ui: &mut Ui, selected: bool, highlight: Color) {
    if selected {
        tint_finish(ui, highlight, plico_ui::CONTROL_RADIUS, 0.42);
    } else if ui.env::<RowLight>().is_some() {
        tint_finish(ui, Color::ControlHover, plico_ui::CONTROL_RADIUS, 0.);
    }
}

/// Deep midnight aurora & rotating cryptographic orbital field for the login/lock
/// brand hero pane: domain-warped plasma aurora, sub-pixel constellation grid,
/// and dual rotating precision orbital rings with specular arc highlights.
static LOGIN_VAULT_FIELD: ShaderAsset =
    ShaderAsset::new(include_str!("effects/login_vault_field.wgsl"));

/// Brushed metal with a pointer-driven foil band and gold chip.
static PAYMENT_CARD_SURFACE: ShaderAsset =
    ShaderAsset::new(include_str!("effects/payment_card_surface.wgsl"));

/// Full-width live WGSL plasma countdown bar for the One-time Codes header,
/// featuring a luminous comet head and cyan→indigo→amber urgency shift.
static TOTP_WAVE_BAR: ShaderAsset = ShaderAsset::new(include_str!("effects/totp_wave_bar.wgsl"));

/// Single-pass analytic WGSL password strength bar with 5 rounded segments,
/// continuous spectral color interpolation, and subtle moving sheen while animating.
static STRENGTH_METER: ShaderAsset = ShaderAsset::new(include_str!("effects/strength_meter.wgsl"));

/// Enhanced single-pass analytic WGSL TOTP countdown ring with round caps,
/// a subtle glowing leading tip, and gentle urgency pulse in the final 5 seconds.
static TOTP_RING: ShaderAsset = ShaderAsset::new(include_str!("effects/totp_ring.wgsl"));

/// Quantum entropy forge backdrop for the generator result card:
/// subtle strength-tinted ambient wash plus a one-shot luminous sweep on each generation.
static ENTROPY_FORGE: ShaderAsset = ShaderAsset::new(include_str!("effects/entropy_forge.wgsl"));

static UNLOCK_FIELD: ShaderAsset = ShaderAsset::new(include_str!("effects/unlock.wgsl"));

#[component]
pub(crate) fn unlock_field(ui: &mut Ui) {
    let prefs = ui.display_preferences();
    if prefs.high_contrast || prefs.reduce_transparency {
        return;
    }
    let _ = shader(&UNLOCK_FIELD)
        .absolute(0., 0.)
        .size_full()
        .values(&[f32::from(ui.theme().is_dark())])
        .animated(!prefs.reduce_motion)
        .show(ui);
}

/// Full-bleed midnight aurora & cryptographic orbital field for the login brand pane.
#[component]
pub(crate) fn login_vault_field(ui: &mut Ui) {
    let reduced_motion = ui.display_preferences().reduce_motion;
    let _ = shader(&LOGIN_VAULT_FIELD)
        .absolute(0., 0.)
        .size_full()
        .animated(!reduced_motion)
        .show(ui);
}

// Match ShaderWidget's elapsed-time clock so a declaration can set a new
// fraction without restarting the shader or stepping between integer labels.
#[derive(Default)]
struct CountdownPaintClock {
    started: Option<std::time::Duration>,
    elapsed: std::time::Duration,
}

fn countdown_uniforms(
    ui: &mut Ui,
    countdown: super::detail::Countdown,
    running: bool,
) -> (f32, f32) {
    let now = ui.now();
    let elapsed = ui.local(CountdownPaintClock::default, |clock, _| {
        if running {
            clock.elapsed + now.saturating_sub(*clock.started.get_or_insert(now))
        } else {
            if let Some(start) = clock.started.take() {
                clock.elapsed += now.saturating_sub(start);
            }
            clock.elapsed
        }
    });
    let rate = if running && countdown.seconds > 0 {
        1. / countdown.period as f32
    } else {
        0.
    };
    (countdown.fraction + elapsed.as_secs_f32() * rate, rate)
}

/// Live WGSL plasma countdown bar for the One-time Codes header.
#[component]
pub(crate) fn totp_wave_bar(ui: &mut Ui, countdown: super::detail::Countdown) {
    let urgent = countdown.seconds <= 5;
    let track = shader_color(*ui.theme(), EDGE);
    let running = !ui.display_preferences().reduce_motion;
    let (fraction, rate) = countdown_uniforms(ui, countdown, running);
    let _ = shader(&TOTP_WAVE_BAR)
        .width_full()
        .height(4.)
        .radius(2.)
        .values(&[
            fraction,
            if urgent { 1. } else { 0. },
            track[0],
            track[1],
            track[2],
            track[3],
            rate,
        ])
        .animated(running)
        .show(ui);
}

/// Interactive-grade brushed-metal & holographic WGSL credit card preview for Card items.
#[component]
pub(crate) fn payment_card_visual(
    ui: &mut Ui,
    brand_label: &str,
    number_display: &str,
    holder: &str,
    expiry: &str,
) {
    let tr = ui.translator();
    let prefs = ui.display_preferences();
    let lower = brand_label.to_lowercase();
    let (primary, secondary) = if lower.contains("amex") || lower.contains("american") {
        ([0.08f32, 0.14, 0.24], [0.16, 0.28, 0.42])
    } else if lower.contains("visa") {
        ([0.09f32, 0.16, 0.38], [0.14, 0.34, 0.62])
    } else if lower.contains("master") {
        ([0.16f32, 0.11, 0.16], [0.34, 0.17, 0.14])
    } else {
        ([0.10f32, 0.13, 0.22], [0.20, 0.24, 0.36])
    };
    column()
        .width_full()
        .max_width(344.)
        .background(Color::Literal(0x122543))
        .min_height(216.)
        .shrink(0.)
        .radius(14.)
        .corner_smoothing(1.)
        .position(plico::Position::Relative)
        .elevation(Elevation {
            contact: Some(plico::BoxShadow {
                offset_x: 0.,
                offset_y: 10.,
                blur: 24.,
                spread: -4.,
                color: Color::Literal(0x0b152a),
                opacity: 0.26,
            }),
            ambient: None,
        })
        .show(ui, |ui| {
            if !prefs.high_contrast && !prefs.reduce_transparency {
                material(
                    ui,
                    &PAYMENT_CARD_SURFACE,
                    14.,
                    &[
                        -1.,
                        -1.,
                        primary[0],
                        primary[1],
                        primary[2],
                        secondary[0],
                        secondary[1],
                        secondary[2],
                    ],
                    !prefs.reduce_motion,
                );
            }
            column()
                .size_full()
                .padding(20.)
                .justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    row()
                        .width_full()
                        .align(Align::Center)
                        .justify(Justify::SpaceBetween)
                        .show(ui, |ui| {
                            TextRole::Callout
                                .text(if brand_label.is_empty() {
                                    "PAYMENT CARD"
                                } else {
                                    brand_label
                                })
                                .weight(700)
                                .color(Color::Literal(0xe2ecff))
                                .show(ui);
                            TextRole::Caption
                                .text(tr("VIRTUAL VAULT"))
                                .weight(600)
                                .color(Color::Literal(0x94b2df))
                                .show(ui);
                        });
                    column().width_full().gap(12.).show(ui, |ui| {
                        column().width_full().show(ui, |ui| {
                            text(number_display)
                                .font_size(19.)
                                .weight(650)
                                .font_family("monospace")
                                .color(Color::Literal(0xf8fbff))
                                .ellipsis(true)
                                .show(ui);
                        });
                        row()
                            .width_full()
                            .align(Align::End)
                            .justify(Justify::SpaceBetween)
                            .show(ui, |ui| {
                                column()
                                    .width(0.)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(2.)
                                    .show(ui, |ui| {
                                        TextRole::Caption
                                            .text(tr("CARDHOLDER"))
                                            .weight(600)
                                            .color(Color::Literal(0x94b2df))
                                            .show(ui);
                                        column().width_full().show(ui, |ui| {
                                            TextRole::Label
                                                .text(if holder.is_empty() {
                                                    "—"
                                                } else {
                                                    holder
                                                })
                                                .color(Color::Literal(0xf1f5ff))
                                                .ellipsis(true)
                                                .show(ui);
                                        });
                                    });
                                column()
                                    .align(Align::End)
                                    .gap(2.)
                                    .shrink(0.)
                                    .show(ui, |ui| {
                                        TextRole::Caption
                                            .text(tr("EXPIRES"))
                                            .weight(600)
                                            .color(Color::Literal(0x94b2df))
                                            .show(ui);
                                        TextRole::Label
                                            .text(if expiry.is_empty() {
                                                "••/••"
                                            } else {
                                                expiry
                                            })
                                            .font_family("monospace")
                                            .color(Color::Literal(0xf1f5ff))
                                            .show(ui);
                                    });
                            });
                    });
                });
        });
}

/// Estimate password entropy in bits from character classes and length.
pub(crate) fn password_entropy_bits(value: &str) -> f32 {
    if value.is_empty() {
        return 0.;
    }
    let mut has_lower = false;
    let mut has_upper = false;
    let mut has_digit = false;
    let mut has_symbol = false;
    for ch in value.chars() {
        if ch.is_ascii_lowercase() {
            has_lower = true;
        } else if ch.is_ascii_uppercase() {
            has_upper = true;
        } else if ch.is_ascii_digit() {
            has_digit = true;
        } else {
            has_symbol = true;
        }
    }
    let pool = (if has_lower { 26. } else { 0. })
        + (if has_upper { 26. } else { 0. })
        + (if has_digit { 10. } else { 0. })
        + (if has_symbol { 32. } else { 0. });
    let pool: f32 = if pool > 1. { pool } else { 26. };
    (value.chars().count() as f32) * pool.log2()
}

/// Human-readable strength label and accent color for an entropy score in bits.
pub(crate) fn strength_meta(bits: f32) -> (&'static str, Color) {
    if bits < 40. {
        ("Weak", Color::Danger)
    } else if bits < 64. {
        ("Fair", Color::Warning)
    } else if bits < 88. {
        ("Strong", Color::Success)
    } else {
        ("Excellent", Color::Success)
    }
}

/// Spring-animated analytic WGSL password strength bar.
#[component]
pub(crate) fn strength_meter(ui: &mut Ui, bits: f32, subtitle: &str) {
    let tr = ui.translator();
    let target = (bits / 112.).clamp(0.06, 1.);
    let reduced_motion = ui.display_preferences().reduce_motion;
    let (level, moving) = sample_spring(ui, target, 18., 0.88);
    let track = shader_color(*ui.theme(), Color::Border);
    let (_, tone) = strength_meta(bits);
    column().width_full().gap(6.).show(ui, |ui| {
        let _ = shader(&STRENGTH_METER)
            .width_full()
            .height(6.)
            .radius(3.)
            .values(&[
                level.clamp(0., 1.),
                if moving && !reduced_motion { 1. } else { 0. },
                track[0],
                track[1],
                track[2],
                track[3],
            ])
            .animated(moving && !reduced_motion)
            .show(ui);
        row()
            .width_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .show(ui, |ui| {
                TextRole::Section.text(tr(subtitle)).color(tone).show(ui);
                TextRole::Subheadline
                    .text(format!("{} bits", bits.round() as u32))
                    .font_family("monospace")
                    .color(MUTED)
                    .show(ui);
            });
    });
}

/// Upgraded single-surface analytic WGSL TOTP countdown ring with rolling numeric seconds.
#[component]
pub(crate) fn totp_ring(ui: &mut Ui, countdown: super::detail::Countdown) {
    let remaining = countdown.seconds;
    let size = 34.;
    let urgent = remaining <= 5;
    let color = if urgent {
        Color::Warning
    } else {
        Color::Accent
    };
    let active = shader_color(*ui.theme(), color);
    let track = shader_color(*ui.theme(), EDGE);
    let running = remaining > 0 && !ui.display_preferences().reduce_motion;
    let (fraction, rate) = countdown_uniforms(ui, countdown, running);
    column()
        .size(size, size)
        .shrink(0.)
        .position(plico::Position::Relative)
        .show(ui, |ui| {
            let _ = shader(&TOTP_RING)
                .size(size, size)
                .shrink(0.)
                .radius(size * 0.5)
                .values(&[
                    fraction,
                    2.5,
                    if urgent { 1. } else { 0. },
                    active[0],
                    active[1],
                    active[2],
                    active[3],
                    track[0],
                    track[1],
                    track[2],
                    track[3],
                    rate,
                ])
                .animated(running)
                .show(ui);
            column()
                .absolute(0., 0.)
                .size(size, size)
                .center()
                .font_size(11.)
                .show(ui, |ui| {
                    let label = remaining.to_string();
                    numeric_text(&label, true).show(ui);
                });
        });
}

const COPY_FEEDBACK_WINDOW: std::time::Duration = std::time::Duration::from_millis(1250);

/// Returns true while copy-success feedback is active for `key`, and schedules a
/// single rebuild when the feedback window ends so no idle frames are spent.
pub(crate) fn is_copied(
    ui: &mut Ui,
    copied: Option<&(String, std::time::Duration)>,
    key: &str,
) -> bool {
    let Some((active_key, at)) = copied else {
        return false;
    };
    if active_key != key {
        return false;
    }
    let expires = *at + COPY_FEEDBACK_WINDOW;
    if ui.now() < expires {
        ui.request_rebuild_at(expires);
        true
    } else {
        false
    }
}

/// Icon-only copy button that morphs into a green check mark with spring pop when copied.
#[component]
pub(crate) fn copy_tool(ui: &mut Ui, label: &str, copied: bool, disabled: bool) -> bool {
    let tr = ui.translator();
    let target = if copied { 1. } else { 0. };
    let (pop, _) = sample_spring(ui, target, 26., 0.72);
    let scale = 1. + 0.10 * pop.clamp(0., 1.2) * (1. - pop.clamp(0., 1.));
    shadcn::icon_button(tr(label))
        .border(if copied { 1. } else { 0. }, Color::Literal(0x86efac))
        .background(ui.theme().with_alpha(
            if copied {
                Color::Literal(0xdcfce7)
            } else {
                Color::Panel
            },
            if copied { 1. } else { 0. },
        ))
        .hover_background(if copied {
            Color::Literal(0xdcfce7)
        } else {
            Color::ControlHover
        })
        .center()
        .disabled(disabled)
        .show_children(ui, |ui| {
            use crate::lucide_icons as lucide;
            line_icon(
                ui,
                if copied {
                    &lucide::CHECK
                } else {
                    &lucide::COPY
                },
                16. * scale,
                if copied { Color::Success } else { MUTED },
            );
        })
        .response
        .clicked()
}

struct ForgePulseState {
    last_fingerprint: u64,
    started_at: Option<std::time::Duration>,
    generation: u32,
}

fn quick_fingerprint(value: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Strength-tinted WGSL backdrop with a one-shot luminous sweep whenever a new secret is generated.
#[component]
pub(crate) fn entropy_forge_backdrop(ui: &mut Ui, bits: f32, value: &str) {
    let fp = quick_fingerprint(value);
    let now = ui.now();
    let reduced_motion = ui.display_preferences().reduce_motion;
    let (_, tone) = strength_meta(bits);
    let accent = shader_color(*ui.theme(), tone);
    let strength = (bits / 112.).clamp(0.08, 1.);
    let (pulse, seed) = ui.local(
        || ForgePulseState {
            last_fingerprint: fp,
            started_at: None,
            generation: 1,
        },
        |state, ui| {
            if state.last_fingerprint != fp {
                state.last_fingerprint = fp;
                state.generation = state.generation.wrapping_add(1);
                state.started_at = (!reduced_motion).then_some(now);
            }
            if reduced_motion {
                state.started_at = None;
                return (0., state.generation as f32);
            }
            let Some(started) = state.started_at else {
                return (0., state.generation as f32);
            };
            let raw = now.saturating_sub(started).as_secs_f32() / 0.62;
            if raw >= 1. {
                state.started_at = None;
                (0., state.generation as f32)
            } else {
                ui.request_animation_frame();
                (
                    Easing::EaseOut.sample(f64::from(raw)) as f32,
                    state.generation as f32,
                )
            }
        },
    );
    let _ = shader(&ENTROPY_FORGE)
        .absolute(0., 0.)
        .size_full()
        .radius(RADIUS)
        .values(&[accent[0], accent[1], accent[2], pulse, strength, seed])
        .animated(false)
        .show(ui);
}

struct ScrambleState {
    last_fingerprint: u64,
    was_active: bool,
    started_at: Option<std::time::Duration>,
}

const SCRAMBLE_ALPHABET: &[u8] = b"#%&*@+=?!0123456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Decrypt-style left-to-right glyph scramble whenever a revealed secret changes
/// or transitions from masked to visible. Settled frames spend zero animation work.
#[component]
pub(crate) fn cipher_scramble(ui: &mut Ui, value: &str, active: bool) -> String {
    let fp = quick_fingerprint(value);
    let now = ui.now();
    let reduced_motion = ui.display_preferences().reduce_motion;
    let progress = ui.local(
        || ScrambleState {
            last_fingerprint: fp,
            was_active: active,
            started_at: None,
        },
        |state, ui| {
            let became_active = active && !state.was_active;
            let changed_while_active = active && state.last_fingerprint != fp;
            state.was_active = active;
            state.last_fingerprint = fp;
            if !active || reduced_motion {
                state.started_at = None;
                return 1.;
            }
            if became_active || changed_while_active {
                state.started_at = Some(now);
            }
            let Some(started) = state.started_at else {
                return 1.;
            };
            let raw = now.saturating_sub(started).as_secs_f32() / 0.26;
            if raw >= 1. {
                state.started_at = None;
                1.
            } else {
                ui.request_animation_frame();
                raw
            }
        },
    );
    if !active || progress >= 1. || value.is_empty() {
        return value.to_owned();
    }
    let chars: Vec<char> = value.chars().collect();
    let total = chars.len().max(1);
    let locked = ((progress * total as f32).floor() as usize).min(total);
    let tick = (now.as_millis() / 28) as usize;
    let mut out = String::with_capacity(value.len());
    for (index, ch) in chars.into_iter().enumerate() {
        if index < locked || ch.is_whitespace() || ch == '-' {
            out.push(ch);
        } else {
            let mix = tick
                .wrapping_mul(17)
                .wrapping_add(index.wrapping_mul(31))
                .wrapping_add((fp as usize) & 0xff);
            out.push(SCRAMBLE_ALPHABET[mix % SCRAMBLE_ALPHABET.len()] as char);
        }
    }
    out
}
