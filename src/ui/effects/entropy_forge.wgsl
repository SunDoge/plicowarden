fn hash21(p: vec2<f32>) -> f32 {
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
    let g1 = exp(
            -dot((uv - vec2<f32>(0.12, 0.18)) * vec2<f32>(1.3, 1.8), (uv - vec2<f32>(0.12, 0.18)) * vec2<f32>(1.3, 1.8))
            * 2.4,
        );
    let g2 = exp(
            -dot((uv - vec2<f32>(0.88, 0.85)) * vec2<f32>(1.4, 1.7), (uv - vec2<f32>(0.88, 0.85)) * vec2<f32>(1.4, 1.7))
            * 2.6,
        );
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
}
