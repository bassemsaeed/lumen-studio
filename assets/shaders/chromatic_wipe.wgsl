// Lumen Studio Custom Transition Shader: Chromatic Wipe
// Hot-reloaded live when saved. Keep the standard bindings below intact.

struct Params {
    progress: f32,
    direction: f32,
    intensity: f32,
    softness: f32,
    width: f32,
    height: f32,
    time: f32,
    _pad: f32,
};

@group(0) @binding(0) var tex_a: texture_2d<f32>;
@group(0) @binding(1) var tex_b: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> params: Params;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(3.0, 1.0)
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = clamp(params.progress, 0.0, 1.0);
    let angle = params.direction * 0.0174532925;
    let dir = vec2<f32>(cos(angle), sin(angle));
    let coord = dot(in.uv - vec2<f32>(0.5), dir) + 0.5;
    let edge = p * 1.4 - 0.2;
    let soft = max(0.01, params.softness * 0.35);
    let band = exp(-pow((coord - edge) / soft, 2.0));
    let shift = dir * band * 0.025 * max(0.2, params.intensity);

    let a_r = textureSampleLevel(tex_a, samp, clamp(in.uv + shift, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
    let a_g = textureSampleLevel(tex_a, samp, in.uv, 0.0).g;
    let a_b = textureSampleLevel(tex_a, samp, clamp(in.uv - shift, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b;
    let a_a = textureSampleLevel(tex_a, samp, in.uv, 0.0).a;
    let col_a = vec4<f32>(a_r, a_g, a_b, a_a);

    let b_r = textureSampleLevel(tex_b, samp, clamp(in.uv - shift, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
    let b_g = textureSampleLevel(tex_b, samp, in.uv, 0.0).g;
    let b_b = textureSampleLevel(tex_b, samp, clamp(in.uv + shift, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b;
    let b_a = textureSampleLevel(tex_b, samp, in.uv, 0.0).a;
    let col_b = vec4<f32>(b_r, b_g, b_b, b_a);

    let mask = smoothstep(edge - soft, edge + soft, coord);
    let out_col = mix(col_b, col_a, mask);
    let glow = band * 0.14 * max(0.0, params.intensity);
    return vec4<f32>(clamp(out_col.rgb + vec3<f32>(glow * 0.6, glow * 0.8, glow * 1.2), vec3<f32>(0.0), vec3<f32>(1.0)), out_col.a);
}
