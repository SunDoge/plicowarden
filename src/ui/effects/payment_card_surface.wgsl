fn sd_round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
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
    let tilt = mix(vec2<f32>(0.71, 0.36), cursor, inside);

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
        let chip_rgb = mix(
                gold_grad + vec3<f32>(0.16, 0.16, 0.12) * holo_env,
                vec3<f32>(0.42, 0.30, 0.10),
                grooves * 0.65,
            );
        col = mix(col, chip_rgb, chip_cov);
    }

    // Crisp metallic bevel border along the card perimeter.
    let border_d = sd_round_rect(p - res * 0.5, res * 0.5 - vec2<f32>(0.75 * scale), 14.0 * scale);
    let bevel = 1.0 - smoothstep(0.0, 1.2 * scale, abs(border_d));
    let bevel_tint = mix(vec3<f32>(1.0, 1.0, 1.0), holo_rgb, 0.35);
    col += bevel_tint * bevel * (0.28 + 0.22 * holo_env);

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
