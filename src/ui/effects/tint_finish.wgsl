fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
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
}
