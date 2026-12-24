fn sd_round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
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
}
