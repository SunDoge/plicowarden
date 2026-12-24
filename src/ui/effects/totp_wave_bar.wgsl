fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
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
}
