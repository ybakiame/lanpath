// The host supplies theme colors and pauses the clock for static surfaces.
struct Uniforms {
    primary: vec4f,
    accent: vec4f,
    params: vec4f,
}

fn shade(uv: vec2f) -> vec4f {
    let running = uniforms.params.x;
    let style = uniforms.params.y;
    let t = nsh.time * uniforms.params.z;
    let x = uv.x;
    let y = uv.y;
    let base = uniforms.primary.rgb;
    let tint = uniforms.accent.rgb;
    let strength = 0.58 + running * 0.42;
    if style > 1.5 {
        let path = 0.80 - 0.20 * smoothstep(0.53, 0.90, x);
        let line = 1.0 - smoothstep(0.002, 0.008, abs(y - path));
        let ends = smoothstep(0.45, 0.55, x) * (1.0 - smoothstep(0.89, 0.97, x));
        return vec4f(tint, line * ends * strength * 0.42);
    }
    if style > 0.5 {
        let phase = x * 6.283185;
        let back = y - 0.67 - 0.063 * sin(phase + t * 0.15);
        let mid = y - 0.74 - 0.058 * sin(phase - t * 0.196 + 1.6);
        let front = y - 0.83 - 0.048 * sin(phase + t * 0.116 + 3.0);
        let glow = exp(-back * back * 650.0);
        let water = 0.055 * smoothstep(-0.008, 0.008, back)
                  + 0.065 * smoothstep(-0.008, 0.008, mid)
                  + 0.085 * smoothstep(-0.008, 0.008, front);
        return vec4f(mix(base, tint, 0.34), (water + 0.038 * glow) * strength);
    }
    let fold = y - 0.70 - 0.11 * sin(x * 5.4 + t * 0.18) - 0.06 * cos(x * 9.0 - t * 0.13);
    let veil = exp(-fold * fold * 9.0);
    let edge = exp(-fold * fold * 160.0);
    return vec4f(mix(base, tint, smoothstep(0.12, 0.88, x)), (0.04 + 0.11 * veil + 0.035 * edge) * strength);
}
