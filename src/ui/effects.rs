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

// Draw only under chrome. Keep alpha for the native compositor, and let the
// glass sample the gradient before the foreground controls are painted.
static CHROME_WASH: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let dark = plico.values[0].x > 0.5;
        let sidebar = plico.values[0].y > 0.5;
        let sky = select(vec3f(0.50, 0.76, 1.0), vec3f(0.10, 0.31, 0.53), dark);
        let iris = select(vec3f(0.73, 0.64, 1.0), vec3f(0.32, 0.20, 0.55), dark);
        let rose = select(vec3f(1.0, 0.72, 0.78), vec3f(0.49, 0.18, 0.34), dark);
        let t = select(uv.x + 0.09 * (uv.y - 0.5), uv.y + 0.18 * (uv.x - 0.5), sidebar);
        let base = mix(sky, iris, smoothstep(0.0, 0.48, t));
        let color = mix(base, rose, smoothstep(0.52, 1.0, t));
        let toolbar_alpha = mix(0.105, 0.025, smoothstep(0.0, 1.0, uv.y));
        let alpha = select(toolbar_alpha, 0.09, sidebar);
        return vec4f(color * alpha, alpha);
    }"#,
);

pub(crate) fn chrome_wash(ui: &mut Ui, sidebar: bool) {
    let values = [f32::from(ui.theme().is_dark()), f32::from(sidebar)];
    material(ui, &CHROME_WASH, 0., &values, false);
}

static TINT_FINISH: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let size = plico.resolution_time_scale.xy / max(plico.resolution_time_scale.w, 0.001);
        let cursor = plico.values[0].xy;
        let tint = vec3<f32>(plico.values[0].zw, plico.values[1].x);
        let strength = plico.values[1].y;
        let y = clamp(0.84 * uv.y + 0.16 * uv.x, 0.0, 1.0);
        let rim = 1.0 - smoothstep(0.0, 1.5, uv.y * size.y);
        let light = 0.24 * (1.0 - smoothstep(0.0, 0.68, y)) + 0.18 * rim;
        let shade = 0.21 * smoothstep(0.28, 1.0, y);
        var rgb = mix(tint, vec3<f32>(1.0), light * strength) * (1.0 - shade * strength);
        if any(cursor != vec2<f32>(-1.0)) {
            let tile = size.x < size.y * 1.5;
            let center = select(cursor, clamp(cursor, vec2<f32>(0.0), size), tile);
            let delta = (uv * size - center) / select(90.0, size.y * 0.62, tile);
            let spot = exp(-dot(delta, delta) * 1.6);
            let reflection = select(plico.values[2].xyz, vec3<f32>(1.0), strength > 0.0);
            rgb = mix(rgb, reflection, spot * select(0.12, 0.26, tile));
        }
        return vec4<f32>(rgb, 1.0);
    }"#,
);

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
static LOGIN_VAULT_FIELD: ShaderAsset = ShaderAsset::new(
    r#"fn hash21(p: vec2<f32>) -> f32 {
        let q = fract(p * vec2<f32>(123.34, 456.21));
        return fract(dot(q, q + 45.32));
    }

    fn noise2(p: vec2<f32>) -> f32 {
        let i = floor(p);
        let f = fract(p);
        let u = f * f * (3.0 - 2.0 * f);
        let a = hash21(i);
        let b = hash21(i + vec2<f32>(1.0, 0.0));
        let c = hash21(i + vec2<f32>(0.0, 1.0));
        let d = hash21(i + vec2<f32>(1.0, 1.0));
        return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let res = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let time = plico.resolution_time_scale.z;
        let scale = max(plico.resolution_time_scale.w, 0.001);

        // Deep obsidian-midnight base with subtle vertical vignette.
        let base_top = vec3<f32>(0.035, 0.055, 0.125);
        let base_bot = vec3<f32>(0.020, 0.032, 0.075);
        var col = mix(base_top, base_bot, uv.y);

        // Domain-warped flowing GPU aurora ribbons.
        let aspect = res.x / res.y;
        let st = vec2<f32>(uv.x * aspect, uv.y);
        let w1 = noise2(st * 2.4 + vec2<f32>(time * 0.14, -time * 0.09));
        let w2 = noise2(st * 3.8 + vec2<f32>(-time * 0.11, time * 0.13) + vec2<f32>(w1 * 1.4));
        let ribbon1 = exp(-pow((uv.y - 0.28 + 0.14 * sin(uv.x * 3.6 + time * 0.55 + w1 * 2.2)) * 4.2, 2.0));
        let ribbon2 = exp(-pow((uv.y - 0.68 + 0.16 * cos(uv.x * 2.8 - time * 0.42 + w2 * 2.0)) * 3.6, 2.0));
        let ribbon3 = exp(-pow((uv.x - 0.72 + 0.18 * sin(uv.y * 3.1 + time * 0.35)) * 3.2, 2.0));

        let c_cobalt = vec3<f32>(0.15, 0.42, 0.98);
        let c_cyan = vec3<f32>(0.06, 0.76, 0.88);
        let c_violet = vec3<f32>(0.48, 0.28, 0.96);

        col += c_cobalt * ribbon1 * (0.42 + 0.18 * w2);
        col += c_cyan * ribbon2 * (0.28 + 0.16 * w1);
        col += c_violet * ribbon3 * (0.24 + 0.14 * w2);

        // Anchor behind the shield badge.
        let p = uv * res;
        let anchor = vec2<f32>(res.x * 0.22, res.y * 0.33);
        let delta = p - anchor;
        let min_side = min(res.x, res.y);
        let dist = length(delta);
        let norm_dist = dist / max(min_side, 1.0);

        // Soft radial shield bloom.
        let bloom = exp(-norm_dist * norm_dist * 4.5) * (0.34 + 0.06 * sin(time * 1.2));
        col += mix(c_cobalt, c_cyan, 0.45) * bloom;

        // Crisp sub-pixel precision dot-matrix constellation.
        let spacing = 22.0 * scale;
        let cell = ((p + spacing * 0.5) % spacing) - spacing * 0.5;
        let dot_cov = 1.0 - smoothstep(0.65 * scale, 1.35 * scale, length(cell));
        let dot_mask = exp(-norm_dist * norm_dist * 1.6) * 0.26;
        col += vec3<f32>(0.65, 0.84, 1.0) * dot_cov * dot_mask;

        // Dual rotating cryptographic orbital rings with bright comet arcs.
        let ang = atan2(delta.y, delta.x);
        let r1 = min_side * 0.30;
        let r2 = min_side * 0.50;
        let ring_w = 0.95 * scale;
        let d1 = abs(dist - r1);
        let d2 = abs(dist - r2);
        let ring1_base = 1.0 - smoothstep(ring_w * 0.35, ring_w + 0.7, d1);
        let ring2_base = 1.0 - smoothstep(ring_w * 0.35, ring_w + 0.7, d2);

        // Specular comet highlight sweeping along ring 1 & dashed ticks on ring 2.
        let comet1 = pow(0.5 + 0.5 * cos(ang - time * 0.85), 10.0);
        let comet2 = pow(0.5 + 0.5 * cos(ang + time * 0.55 + 1.8), 12.0);
        let dashes = smoothstep(0.15, 0.35, sin(ang * 24.0 + time * 0.25));

        col += vec3<f32>(0.42, 0.78, 1.0) * ring1_base * (0.14 + 0.75 * comet1);
        col += vec3<f32>(0.62, 0.52, 1.0) * ring2_base * (0.08 * dashes + 0.58 * comet2);

        // Soft edge glow along the comet arc itself.
        let arc_glow = exp(-d1 / max(9.0 * scale, 1.0)) * comet1 * 0.22;
        col += vec3<f32>(0.25, 0.75, 1.0) * arc_glow;

        // Subtle right-edge luminous divider hairline.
        let edge_d = abs(res.x - p.x);
        let edge_line = (1.0 - smoothstep(0.0, 1.5 * scale, edge_d)) * 0.18;
        col += vec3<f32>(0.55, 0.76, 1.0) * edge_line;

        return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }"#,
);

/// Brushed metal with a pointer-driven foil band and gold chip.
static PAYMENT_CARD_SURFACE: ShaderAsset = ShaderAsset::new(
    r#"fn sd_round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
        let q = abs(p) - b + vec2<f32>(r);
        return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    }

    fn irid_palette(t: f32) -> vec3<f32> {
        return 0.55 + 0.45 * cos(6.28318 * (vec3<f32>(t) + vec3<f32>(0.00, 0.33, 0.67)));
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let res = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let scale = max(plico.resolution_time_scale.w, 0.001);
        let cursor = plico.values[0].xy * scale / res;
        let primary = vec3<f32>(plico.values[0].zw, plico.values[1].x);
        let secondary = plico.values[1].yzw;
        let edges = min(cursor, 1.0 - cursor);
        let inside = smoothstep(0.0, 0.12, min(edges.x, edges.y));
        let tilt = mix(vec2<f32>(0.71,0.36), cursor, inside);

        // Rich metallic base gradient.
        let diag = clamp(uv.x * 0.72 + uv.y * 0.55, 0.0, 1.0);
        var col = mix(primary, secondary, diag);

        // Anisotropic horizontal brushed-metal micro-grain.
        let brush = sin(uv.y * res.y * 0.85 + sin(uv.x * 14.0) * 1.5) * 0.5 + 0.5;
        col *= 0.94 + 0.08 * brush;

        // Subtle curved security guilloche arcs in the top-right corner.
        let p = uv * res;
        let g_center = vec2<f32>(res.x * 0.92, res.y * 0.14);
        let g_dist = length(p - g_center);
        let wave = 0.5 + 0.5 * sin(g_dist / max(9.0 * scale, 1.0));
        let g_mask = exp(-g_dist * g_dist / max(res.x * res.x * 0.22, 1.0));
        col += vec3<f32>(0.65, 0.80, 1.0) * pow(wave, 8.0) * g_mask * 0.14;

        // Confine the brightest diffraction to the strip between the
        // brand and the number. The foil stays visible at rest.
        let band_d = uv.x - tilt.x + (uv.y - 0.43) * (0.36 + 0.45 * tilt.y);
        let strip = smoothstep(0.16, 0.32, uv.y) * (1.0 - smoothstep(0.48, 0.63, uv.y));
        let holo_env = exp(-band_d * band_d * 36.0);
        let holo_rgb = irid_palette(band_d * 1.65 + tilt.x * 0.65 - tilt.y * 0.45);
        col += holo_rgb * holo_env * (0.06 + strip * (0.21 + inside * 0.21));
        col += vec3<f32>(0.8, 0.94, 1.0) * exp(-band_d * band_d * 430.0) * strip * 0.15;
        col *= 0.82 + 0.18 * strip;

        // Permanent soft top-left rim sheen for physical thickness.
        let rim = exp(-pow(uv.x * 0.55 + uv.y * 0.95, 2.0) * 4.5) * 0.18;
        col += vec3<f32>(0.90, 0.95, 1.0) * rim;

        // Analytic gold EMV chip on the left side.
        let chip_center = vec2<f32>(res.x * 0.135, res.y * 0.43);
        let chip_half = vec2<f32>(20.0 * scale, 14.5 * scale);
        let chip_d = sd_round_rect(p - chip_center, chip_half, 4.0 * scale);
        let chip_cov = 1.0 - smoothstep(-0.6, 0.6, chip_d);
        if chip_cov > 0.001 {
            let local = (p - chip_center) / chip_half;
            let gold_grad = mix(
                vec3<f32>(0.95, 0.82, 0.48),
                vec3<f32>(0.76, 0.58, 0.24),
                clamp(local.x * 0.4 + local.y * 0.4 + 0.5, 0.0, 1.0),
            );
            let h_line1 = 1.0 - smoothstep(0.03, 0.09, abs(local.y - 0.34));
            let h_line2 = 1.0 - smoothstep(0.03, 0.09, abs(local.y + 0.34));
            let v_line1 = 1.0 - smoothstep(0.03, 0.08, abs(local.x - 0.36));
            let v_line2 = 1.0 - smoothstep(0.03, 0.08, abs(local.x + 0.36));
            let grooves = clamp(max(max(h_line1, h_line2), max(v_line1, v_line2)), 0.0, 1.0);
            let chip_rgb = mix(gold_grad + vec3<f32>(0.16,0.16,0.12) * holo_env, vec3<f32>(0.42, 0.30, 0.10), grooves * 0.65);
            col = mix(col, chip_rgb, chip_cov);
        }

        // Crisp metallic bevel border along the card perimeter.
        let border_d = sd_round_rect(p - res * 0.5, res * 0.5 - vec2<f32>(0.75 * scale), 14.0 * scale);
        let bevel = 1.0 - smoothstep(0.0, 1.2 * scale, abs(border_d));
        let bevel_tint = mix(vec3<f32>(1.0, 1.0, 1.0), holo_rgb, 0.35);
        col += bevel_tint * bevel * (0.28 + 0.22 * holo_env);

        return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }"#,
);

/// Full-width live WGSL plasma countdown bar for the One-time Codes header,
/// featuring a luminous comet head and cyan→indigo→amber urgency shift.
static TOTP_WAVE_BAR: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let res = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let time = plico.resolution_time_scale.z;
        let fraction = clamp(plico.values[0].x - time * plico.values[1].z, 0.0, 1.0);
        let urgent = clamp(plico.values[0].y, 0.0, 1.0);
        let track = vec4<f32>(plico.values[0].zw, plico.values[1].xy);

        let fill_cov = 1.0 - smoothstep(fraction - 0.004, fraction + 0.004, uv.x);
        let c_normal_l = vec3<f32>(0.14, 0.45, 0.98);
        let c_normal_r = vec3<f32>(0.06, 0.78, 0.90);
        let c_urgent_l = vec3<f32>(0.92, 0.34, 0.14);
        let c_urgent_r = vec3<f32>(0.98, 0.64, 0.12);
        let left_c = mix(c_normal_l, c_urgent_l, urgent);
        let right_c = mix(c_normal_r, c_urgent_r, urgent);

        var fill_rgb = mix(left_c, right_c, clamp(uv.x / max(fraction, 0.01), 0.0, 1.0));
        let flow = 0.5 + 0.5 * sin(uv.x * 18.0 - time * 4.5);
        fill_rgb += vec3<f32>(0.16, 0.24, 0.32) * flow * 0.35;

        // Bright comet head at the draining edge.
        let head_d = abs(uv.x - fraction);
        let head_glow = exp(-head_d * head_d * 420.0);
        fill_rgb = min(fill_rgb + vec3<f32>(0.65, 0.85, 1.0) * head_glow * 0.85, vec3<f32>(1.0));

        let track_pre = vec4<f32>(track.rgb * track.a, track.a);
        let active_a = clamp(fill_cov + head_glow * 0.45, 0.0, 1.0);
        let active_pre = vec4<f32>(fill_rgb * active_a, active_a);
        return active_pre + track_pre * (1.0 - active_pre.a);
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
        let fraction = clamp(plico.values[0].x - time * plico.values[2].w, 0.0, 1.0);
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

/// Quantum entropy forge backdrop for the generator result card:
/// subtle strength-tinted ambient wash plus a one-shot luminous sweep on each generation.
static ENTROPY_FORGE: ShaderAsset = ShaderAsset::new(
    r#"fn hash21(p: vec2<f32>) -> f32 {
        let q = fract(p * vec2<f32>(127.1, 311.7));
        return fract(dot(q, q + 34.5));
    }

    fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let res = max(plico.resolution_time_scale.xy, vec2<f32>(1.0));
        let accent = clamp(plico.values[0].xyz, vec3<f32>(0.0), vec3<f32>(1.0));
        let pulse = clamp(plico.values[0].w, 0.0, 1.0);
        let strength = clamp(plico.values[1].x, 0.0, 1.0);
        let seed = plico.values[1].y;

        // Subtle ambient corner glow scaled by password entropy.
        let g1 = exp(-dot((uv - vec2<f32>(0.12, 0.18)) * vec2<f32>(1.3, 1.8), (uv - vec2<f32>(0.12, 0.18)) * vec2<f32>(1.3, 1.8)) * 2.4);
        let g2 = exp(-dot((uv - vec2<f32>(0.88, 0.85)) * vec2<f32>(1.4, 1.7), (uv - vec2<f32>(0.88, 0.85)) * vec2<f32>(1.4, 1.7)) * 2.6);
        let ambient = (g1 * 0.075 + g2 * 0.055) * (0.45 + 0.55 * strength);

        // One-shot forge sweep from left to right when a new secret is generated.
        let envelope = sin(pulse * 3.14159265);
        let front = mix(-0.22, 1.22, pulse);
        let dist = (uv.x - uv.y * 0.16) - front;
        let beam = exp(-dist * dist * 58.0) * envelope;
        let trail = exp(-max(0.0, -dist) * 8.5) * smoothstep(0.08, -0.02, dist) * envelope * 0.45;

        // Crisp micro-sparks illuminated only as the forge wave passes over them.
        let cell = floor(uv * (res / 18.0));
        let local_uv = fract(uv * (res / 18.0)) - 0.5;
        let h = hash21(cell + vec2<f32>(seed * 13.7, seed * 7.3));
        let spark_mask = step(0.84, h);
        let diamond = max(abs(local_uv.x) + abs(local_uv.y), 0.0001);
        let spark = smoothstep(0.24, 0.03, diamond) * spark_mask * (beam * 0.95 + trail * 0.45);

        let alpha = clamp(ambient + beam * 0.18 + trail * 0.08 + spark * 0.28, 0.0, 0.34);
        let col = mix(accent, vec3<f32>(1.0), clamp(beam * 0.55 + spark * 0.85, 0.0, 0.9));
        return vec4<f32>(col * alpha, alpha);
    }"#,
);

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
                                .text(ui.msg("VIRTUAL VAULT"))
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
                                            .text(ui.msg("CARDHOLDER"))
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
                                            .text(ui.msg("EXPIRES"))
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
                TextRole::Section
                    .text(ui.msg(subtitle))
                    .color(tone)
                    .show(ui);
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
    let target = if copied { 1. } else { 0. };
    let (pop, _) = sample_spring(ui, target, 26., 0.72);
    let scale = 1. + 0.10 * pop.clamp(0., 1.2) * (1. - pop.clamp(0., 1.));
    plico_ui::icon_button(ui.msg(label), plico_ui::ControlSize::Large)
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
            glyph_transition(
                ui,
                if copied { "check" } else { "copy" },
                15. * scale,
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
