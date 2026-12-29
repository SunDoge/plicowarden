fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
    let indigo = vec3f(0.36, 0.45, 0.97);
    let cyan = vec3f(0.16, 0.53, 0.66);
    let left = length((uv - vec2f(0.01, 0.92)) * vec2f(1.2, 1.1));
    let bottom = length((uv - vec2f(0.74, 0.88)) * vec2f(1.45, 1.8));
    let weight = vec2f(1.0) - smoothstep(vec2f(0.0), vec2f(1.0), vec2f(left, bottom));
    let alpha = plico.values[0].x * (weight.x + weight.y);
    return vec4f(mix(indigo, cyan, weight.y) * alpha, alpha);
}
