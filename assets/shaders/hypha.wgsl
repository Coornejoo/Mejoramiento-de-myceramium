// Shader WGSL para hifas bioluminiscentes con pulsos HDR y bordes suaves SDF.

struct HyphaUniform {
    color: vec4<f32>,
    // x = flow_speed (con signo segun direccion), y = time, z = hibernated (0 o 1), w = pulse_density
    params: vec4<f32>,
};

@group(2) @binding(0) var<uniform> material: HyphaUniform;

@fragment
fn fragment(
    @location(2) uv: vec2<f32>,
) -> @location(0) vec4<f32> {
    // Distancia normalizada desde el centro de la hifa [0 en el nucleo, 1 en el borde]
    let dist = abs(uv.y - 0.5) * 2.0;

    // Borde suave SDF anti-aliased
    let edge_alpha = 1.0 - smoothstep(0.62, 1.0, dist);
    if edge_alpha <= 0.005 {
        discard;
    }

    let core = exp(-dist * dist * 4.2);
    let membrane = smoothstep(0.38, 0.72, dist) * (1.0 - smoothstep(0.72, 0.98, dist));

    let flow = material.params.x;
    let time = material.params.y;
    let hibernated = material.params.z;
    let density = material.params.w;

    // Rama hibernada: gris opaco apagado, flujo 0 (sin game over)
    if hibernated > 0.5 {
        let gray = vec3<f32>(0.18, 0.19, 0.21) * (0.65 + 0.40 * core + 0.18 * membrane);
        return vec4<f32>(gray, edge_alpha * 0.76);
    }

    // Animacion en GPU de paquetes luminosos por flujo
    let speed = clamp(flow * 0.42, -5.5, 5.5);
    let activity = clamp(abs(flow) * 0.35, 0.0, 1.0);

    let p1 = fract(uv.x * density - time * speed);
    let p2 = fract(uv.x * (density * 1.65) - time * (speed * 1.32) + 0.41);

    let pulse1 = exp(-pow((p1 - 0.5) * 4.4, 2.0));
    let pulse2 = exp(-pow((p2 - 0.5) * 5.6, 2.0)) * 0.55;
    let pulses = (pulse1 + pulse2) * (0.14 + 0.95 * activity);

    // Base organica translúcida + nucleo vivo + paquetes HDR (> 1.0 activan Bloom)
    let base_rgb = material.color.rgb * (0.24 + 0.42 * core + 0.22 * membrane);
    let pulse_rgb = (material.color.rgb * 1.35 + vec3<f32>(0.22, 0.22, 0.22)) * pulses * (0.45 + 0.85 * core);

    let final_rgb = base_rgb + pulse_rgb;
    let final_alpha = edge_alpha * clamp(0.78 + 0.22 * core + 0.20 * pulses, 0.0, 1.0);
    return vec4<f32>(final_rgb, final_alpha);
}
