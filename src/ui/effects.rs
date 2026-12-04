use super::*;
use plico::{
    OpticalSpring, ShaderAsset,
    prelude::*,
    widgets::{numeric_text, shader},
};
use std::cell::RefCell;

struct SpringSlot {
    spring: OpticalSpring,
    last: std::time::Duration,
}

fn sample_spring(ui: &mut UiContext, target: f32, omega: f32, damping: f32) -> (f32, bool) {
    let now = ui.now();
    let reduced_motion = ui.display_preferences().reduce_motion;
    let state = ui.state(|| {
        RefCell::new(SpringSlot {
            spring: OpticalSpring {
                x: target,
                ..Default::default()
            },
            last: now,
        })
    });
    let binding = state.read();
    let mut slot = binding.borrow_mut();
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
}

fn shader_color(theme: plico::Theme, color: Color) -> [f32; 4] {
    theme
        .resolve_rgba(color)
        .to_be_bytes()
        .map(|channel| f32::from(channel) / 255.)
}

/// Cryptographic precision background field for the login/lock brand pane:
/// soft radial ambient light, sub-pixel dot matrix, and delicate concentric
/// contour rings rendered in a single analytic WGSL pass.
static LOGIN_VAULT_FIELD: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let res = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let time = plico.resolution_time_scale.z;
        let scale = max(plico.resolution_time_scale.w, 0.001);
        let accent = vec3<f32>(plico.values[0].x, plico.values[0].y, plico.values[0].z);
        let is_dark = plico.values[0].w;

        let p = uv * res;
        let anchor = vec2<f32>(res.x * 0.24, res.y * 0.32);
        let delta = p - anchor;
        let min_side = min(res.x, res.y);
        let norm_dist = length(delta) / max(min_side, 1.0);

        // Soft radial ambient glow behind the shield mark.
        let breathe = 0.5 + 0.5 * sin(time * 0.75);
        let glow_strength = select(0.11, 0.16, is_dark > 0.5) + 0.025 * breathe;
        let glow = exp(-norm_dist * norm_dist * 3.2) * glow_strength;
        let secondary_anchor = vec2<f32>(res.x * 0.85, res.y * 0.88);
        let sec_dist = length(p - secondary_anchor) / max(min_side, 1.0);
        let sec_glow = exp(-sec_dist * sec_dist * 2.8) * select(0.06, 0.10, is_dark > 0.5);

        // Sub-pixel dot matrix masked by a smooth radial envelope.
        let spacing = 22.0 * scale;
        let cell = ((p + spacing * 0.5) % spacing) - spacing * 0.5;
        let dot_d = length(cell);
        let dot_r = 1.05 * scale;
        let dot_cov = 1.0 - smoothstep(dot_r - 0.55, dot_r + 0.55, dot_d);
        let dot_mask = exp(-norm_dist * norm_dist * 2.1);
        let dot_alpha = dot_cov * dot_mask * select(0.11, 0.16, is_dark > 0.5);

        // Two delicate concentric cryptographic contour rings.
        let r1 = min_side * (0.28 + 0.008 * sin(time * 0.6));
        let r2 = min_side * (0.48 + 0.010 * cos(time * 0.45));
        let ring_w = 0.85 * scale;
        let d1 = abs(length(delta) - r1);
        let d2 = abs(length(delta) - r2);
        let ring1 = (1.0 - smoothstep(ring_w * 0.4, ring_w + 0.65, d1)) * select(0.10, 0.15, is_dark > 0.5);
        let ring2 = (1.0 - smoothstep(ring_w * 0.4, ring_w + 0.65, d2)) * select(0.06, 0.10, is_dark > 0.5);

        // Combine premultiplied tint over the brand panel surface.
        let cool_tint = mix(accent, vec3<f32>(0.38, 0.58, 0.98), 0.35);
        let total_a = clamp(glow + sec_glow + dot_alpha + ring1 + ring2, 0.0, 0.45);
        let rgb = mix(cool_tint, accent, clamp(dot_alpha * 3.0 + ring1 * 4.0, 0.0, 1.0));
        return vec4<f32>(rgb * total_a, total_a);
    }"#,
);

/// Single-pass analytic WGSL password strength bar with 5 rounded segments,
/// continuous spectral color interpolation, and subtle moving sheen while animating.
static STRENGTH_METER: ShaderAsset = ShaderAsset::new(
    r#"fn sd_round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
        let q = abs(p) - b + vec2<f32>(r);
        return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    }

    fn spectrum_color(t: f32) -> vec3<f32> {
        let c_weak = vec3<f32>(0.88, 0.24, 0.26);
        let c_fair = vec3<f32>(0.93, 0.56, 0.14);
        let c_good = vec3<f32>(0.16, 0.72, 0.44);
        let c_strong = vec3<f32>(0.07, 0.62, 0.50);
        if t < 0.45 {
            return mix(c_weak, c_fair, clamp(t / 0.45, 0.0, 1.0));
        }
        if t < 0.78 {
            return mix(c_fair, c_good, clamp((t - 0.45) / 0.33, 0.0, 1.0));
        }
        return mix(c_good, c_strong, clamp((t - 0.78) / 0.22, 0.0, 1.0));
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let res = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let time = plico.resolution_time_scale.z;
        let scale = max(plico.resolution_time_scale.w, 0.001);
        let level = clamp(plico.values[0].x, 0.0, 1.0);
        let sheen_active = clamp(plico.values[0].y, 0.0, 1.0);
        let track_color = vec4<f32>(plico.values[0].zw, plico.values[1].xy);

        let seg_count = 5.0;
        let gap = 4.0 * scale;
        let seg_w = max((res.x - gap * (seg_count - 1.0)) / seg_count, 2.0);
        let p = uv * res;
        let seg_idx = clamp(floor(p.x / (seg_w + gap)), 0.0, seg_count - 1.0);
        let local_x = p.x - seg_idx * (seg_w + gap);
        let center = vec2<f32>(seg_w * 0.5, res.y * 0.5);
        let half_box = vec2<f32>(seg_w * 0.5, res.y * 0.5);
        let radius = min(half_box.x, half_box.y);
        let d = sd_round_rect(vec2<f32>(local_x, p.y) - center, half_box, radius);
        let seg_cov = 1.0 - smoothstep(-0.6, 0.6, d);

        let fill_x = level * res.x;
        let fill_cov = 1.0 - smoothstep(fill_x - 0.75, fill_x + 0.75, p.x);
        let active_cov = seg_cov * fill_cov;

        let base_rgb = spectrum_color(level);
        let grad_rgb = mix(base_rgb * 0.92, min(base_rgb * 1.12, vec3<f32>(1.0)), uv.x);
        let sweep = fract(time * 0.85);
        let glint = exp(-pow((uv.x - sweep) * 8.0, 2.0)) * 0.28 * sheen_active;
        let active_rgb = min(grad_rgb + vec3<f32>(glint), vec3<f32>(1.0));

        let track_pre = vec4<f32>(track_color.rgb * track_color.a, track_color.a) * seg_cov;
        let active_pre = vec4<f32>(active_rgb, 1.0) * active_cov;
        return active_pre + track_pre * (1.0 - active_pre.a);
    }"#,
);

/// Enhanced single-pass analytic WGSL TOTP countdown ring with round caps,
/// a subtle glowing leading tip, and gentle urgency pulse in the final 5 seconds.
static TOTP_RING: ShaderAsset = ShaderAsset::new(
    r#"fn ring_coverage(distance: f32, half_width: f32, aa: f32) -> f32 {
        return 1.0 - smoothstep(half_width - aa, half_width + aa, abs(distance));
    }

    fn circle_coverage(distance: f32, radius: f32, aa: f32) -> f32 {
        return 1.0 - smoothstep(radius - aa, radius + aa, distance);
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let resolution = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let time = plico.resolution_time_scale.z;
        let scale = max(plico.resolution_time_scale.w, 0.001);
        let fraction = clamp(plico.values[0].x, 0.0, 1.0);
        let stroke = max(plico.values[0].y * scale, 1.0);
        let urgent = clamp(plico.values[0].z, 0.0, 1.0);
        let active_color = vec4<f32>(plico.values[0].w, plico.values[1].xyz);
        let track_color = vec4<f32>(plico.values[1].w, plico.values[2].xyz);

        let center = resolution * 0.5;
        let point = uv * resolution - center;
        let half_width = stroke * 0.5;
        let radius = max(min(resolution.x, resolution.y) * 0.5 - half_width - 2.0 * scale, half_width);
        let distance = length(point);
        let aa = max(fwidth(distance), 0.75);
        let track_alpha = ring_coverage(distance - radius, half_width, aa);

        var angle = atan2(point.y, point.x) + 0.5 * 3.141592653589793;
        if angle < 0.0 { angle += 2.0 * 3.141592653589793; }
        let sweep = fraction * 2.0 * 3.141592653589793;
        var active_alpha = select(0.0, track_alpha, angle <= sweep || fraction >= 0.9999);

        var tip_glow = 0.0;
        if fraction > 0.0 && fraction < 0.9999 {
            let start = vec2<f32>(0.0, -radius);
            let end = vec2<f32>(sin(sweep) * radius, -cos(sweep) * radius);
            active_alpha = max(active_alpha, circle_coverage(length(point - start), half_width, aa));
            active_alpha = max(active_alpha, circle_coverage(length(point - end), half_width, aa));
            let tip_d = length(point - end) / max(stroke * 2.1, 1.0);
            tip_glow = exp(-tip_d * tip_d * 2.4) * (0.28 + 0.16 * urgent);
        }

        let pulse = 1.0 + urgent * 0.12 * (0.5 + 0.5 * sin(time * 7.0));
        let boosted_rgb = min(active_color.rgb * pulse + vec3<f32>(tip_glow * 0.35), vec3<f32>(1.0));
        let track_pre = vec4<f32>(track_color.rgb * track_color.a, track_color.a) * track_alpha;
        let active_a = clamp(active_alpha * active_color.a, 0.0, 1.0);
        let active_pre = vec4<f32>(boosted_rgb * active_a, active_a);
        let glow_a = clamp(tip_glow * active_color.a, 0.0, 0.45);
        let glow_pre = vec4<f32>(active_color.rgb * glow_a, glow_a);

        let combined = active_pre + glow_pre * (1.0 - active_pre.a);
        return combined + track_pre * (1.0 - combined.a);
    }"#,
);

/// Full-bleed precision cryptographic light field for the login/lock brand pane.
#[component]
#[rustfmt::skip]
pub(crate) fn login_vault_field(ui: &mut UiContext) {
    let theme = ui.theme();
    let accent = shader_color(theme, Color::Accent);
    let bg = shader_color(theme, Color::Panel);
    let is_dark = if (bg[0] + bg[1] + bg[2]) / 3. < 0.4 { 1. } else { 0. };
    let reduced_motion = ui.display_preferences().reduce_motion;
    shader(ui, &LOGIN_VAULT_FIELD)
        .absolute(0., 0.)
        .width_percent(100.)
        .height_percent(100.)
        .values(&[accent[0], accent[1], accent[2], is_dark])
        .animated(!reduced_motion);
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
#[rustfmt::skip]
pub(crate) fn strength_meter(ui: &mut UiContext, bits: f32, subtitle: &str) {
    let target = (bits / 112.).clamp(0.06, 1.);
    let reduced_motion = ui.display_preferences().reduce_motion;
    let (level, moving) = sample_spring(ui, target, 18., 0.88);
    let track = shader_color(ui.theme(), Color::Border);
    let (_, tone) = strength_meta(bits);
    column(ui).width_percent(100.).gap(6.) + |ui| {
        shader(ui, &STRENGTH_METER)
            .width_percent(100.)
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
            .animated(moving && !reduced_motion);
        row(ui).width_percent(100.).align(Align::Center).justify(Justify::SpaceBetween) + |ui| {
            text(ui, subtitle).font_size(12).weight(600).color(tone);
            text!(ui, "{} bits", bits.round() as u32)
                .font_size(11)
                .font_family(plico::FontFamily::Monospace)
                .color(MUTED);
        };
    };
}

/// Upgraded single-surface analytic WGSL TOTP countdown ring with rolling numeric seconds.
#[component]
#[rustfmt::skip]
pub(crate) fn totp_ring(ui: &mut UiContext, remaining: u32, fraction: f32) {
    let size = 38.;
    let urgent = remaining <= 5;
    let color = if urgent { Color::Warning } else { Color::Accent };
    let active = shader_color(ui.theme(), color);
    let track = shader_color(ui.theme(), EDGE);
    let reduced_motion = ui.display_preferences().reduce_motion;
    let clamped = if fraction.is_finite() { fraction.clamp(0., 1.) } else { 0. };
    column(ui).width(size).height(size).shrink(0.)
        .position(plico::Position::Relative) + |ui|
    {
        shader(ui, &TOTP_RING)
            .width(size)
            .height(size)
            .shrink(0.)
            .radius(size * 0.5)
            .values(&[
                clamped,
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
            ])
            .animated(urgent && !reduced_motion);
        column(ui).absolute(0., 0.).width(size).height(size)
            .align(Align::Center).justify(Justify::Center)
            .font_size(11).font_weight(650)
            .font_family(plico::FontFamily::Monospace) + |ui| {
            let label = remaining.to_string();
            numeric_text(ui, &label, true);
        };
    };
}

const COPY_FEEDBACK_WINDOW: std::time::Duration = std::time::Duration::from_millis(1250);

/// Returns true while copy-success feedback is active for `key`, and schedules a
/// single rebuild when the feedback window ends so no idle frames are spent.
pub(crate) fn is_copied(
    ui: &mut UiContext,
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
#[rustfmt::skip]
pub(crate) fn copy_tool(ui: &mut UiContext, label: &str, copied: bool, disabled: bool) -> bool {
    let target = if copied { 1. } else { 0. };
    let (pop, _) = sample_spring(ui, target, 26., 0.72);
    let scale = 1. + 0.10 * pop.clamp(0., 1.2) * (1. - pop.clamp(0., 1.));
    (button_base(ui, label).width(32.).height(32.).padding(0.).radius(RADIUS)
        .border(if copied { 1. } else { 0. }, Color::Literal(0x86efac))
        .background(if copied { Color::Literal(0xdcfce7) } else { Color::Panel })
        .background_alpha(if copied { 1. } else { 0. })
        .hover_background(if copied { Color::Literal(0xdcfce7) } else { Color::ControlHover })
        .scale(scale, scale)
        .align(Align::Center).justify(Justify::Center).disabled(disabled) + |ui| {
        glyph(
            ui,
            if copied { "check" } else { "copy" },
            15.,
            if copied { Color::Success } else { MUTED },
        );
    }).response.clicked()
}
