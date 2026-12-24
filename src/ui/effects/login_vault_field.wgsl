fn hash21(p: vec2<f32>) -> f32 {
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
}
