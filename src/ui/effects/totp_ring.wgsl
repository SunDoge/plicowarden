fn ring_coverage(distance: f32, half_width: f32, aa: f32) -> f32 {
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
    if angle < 0.0 {
        angle += 2.0 * 3.141592653589793;
    }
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
}
