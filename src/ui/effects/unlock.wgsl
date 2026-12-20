// Soft, overlapping glass folds. Fade towards the centre where the account
// identity and switch-account action sit directly on the background.
fn fold(d: f32, width: f32) -> vec2<f32> {
    let pixel = 1.0 / max(plico.resolution_time_scale.y, 1.0);
    let edge = smoothstep(-pixel, pixel, d);
    let body = edge * exp(-abs(d) / width);
    let glint = 1.0 - smoothstep(0.0, 1.8 * pixel, abs(d));
    return vec2<f32>(body, glint + 0.3 * exp(-abs(d) * 90.0));
}

fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let dark = plico.values[0].x > 0.5;
    let x = uv.x;
    let y = uv.y;
    let side = smoothstep(0.02, 0.58, abs(x - 0.5));
    let base = select(vec3<f32>(0.975, 0.982, 1.0), vec3<f32>(0.046, 0.065, 0.12), dark);
    let blue = select(vec3<f32>(0.40, 0.65, 1.0), vec3<f32>(0.08, 0.30, 0.68), dark);
    let violet = select(vec3<f32>(0.72, 0.62, 1.0), vec3<f32>(0.32, 0.20, 0.65), dark);
    let ice = select(vec3<f32>(0.68, 0.94, 1.0), vec3<f32>(0.05, 0.52, 0.64), dark);
    let sky = mix(ice, violet, smoothstep(0.0, 1.0, x));
    var color = mix(base, sky, side * (0.38 - 0.24 * y));
    // Offset the crests independently so the folds slide past one another.
    let t = plico.resolution_time_scale.z;
    let drift = 0.48 * sin(t * 0.37);
    let swell = 0.035 * sin(t * 0.55);
    let a = fold(y - 0.54 - (0.19 + swell) * sin(4.9 * x - 0.6 + drift), 0.21);
    let b = fold(y - 0.64 - 0.21 * sin(5.3 * x - 1.1 + 0.42 * sin(t * 0.48 - 0.65)), 0.14);
    let c = fold(y - 0.79 + (0.14 - swell) * sin(5.9 * x + 0.5 - drift), 0.18);
    color = mix(color, mix(blue, violet, x), 0.72 * a.x);
    color = mix(color, mix(ice, blue, x), 0.84 * b.x);
    color = mix(color, mix(violet, ice, x), 0.73 * c.x);
    let shine = select(vec3<f32>(1.0), vec3<f32>(0.48, 0.77, 1.0), dark);
    color = mix(color, shine, min(0.75, 0.55 * (a.y + b.y + c.y)));
    let strength = max(side, smoothstep(0.75, 1.1, y));
    return vec4<f32>(mix(base, color, strength), 1.0);
}
