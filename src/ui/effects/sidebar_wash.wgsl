fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let indigo = vec3f(0.36, 0.45, 0.97);
    let cyan = vec3f(0.22, 0.78, 0.89);
    let top = length((uv - vec2f(0.04, 0.0)) * vec2f(0.65, 2.8));
    let bottom = length((uv - vec2f(0.94, 1.0)) * vec2f(0.7, 3.2));
    let weight = vec2f(1.0) - smoothstep(vec2f(0.0), vec2f(1.0), vec2f(top, bottom));
    let alpha = plico.values[0].x * (weight.x + weight.y);
    return vec4f(mix(indigo, cyan, weight.y) * alpha, alpha);
}
