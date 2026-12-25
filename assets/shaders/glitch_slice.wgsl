// Lumen Studio Custom Transition Shader: Glitch Slice
// Demonstrates hot-reloadable WGSL transitions with temporal RGB separation.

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

fn hash(n: f32) -> f32 {
    return fract(sin(n * 127.1 + 311.7) * 43758.5453123);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = clamp(params.progress, 0.0, 1.0);
    let bell = sin(p * 3.14159265);
    let slices = max(8.0, 22.0 + params.softness * 18.0);
    let row = floor(in.uv.y * slices);
    let step_t = floor(params.time * 18.0 + p * 10.0);
    let rnd = hash(row + step_t * 17.0) * 2.0 - 1.0;
    let disp = rnd * bell * 0.08 * max(0.3, params.intensity);
    let uv_d = vec2<f32>(fract(in.uv.x + disp), in.uv.y);
    let split = vec2<f32>(0.015 * bell * max(0.3, params.intensity), 0.0);

    let use_b = step(hash(row * 3.1 + 5.7), p * 1.15 - 0.075);
    let a = vec4<f32>(
        textureSampleLevel(tex_a, samp, clamp(uv_d + split, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r,
        textureSampleLevel(tex_a, samp, uv_d, 0.0).g,
        textureSampleLevel(tex_a, samp, clamp(uv_d - split, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b,
        textureSampleLevel(tex_a, samp, uv_d, 0.0).a
    );
    let b = vec4<f32>(
        textureSampleLevel(tex_b, samp, clamp(uv_d - split, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r,
        textureSampleLevel(tex_b, samp, uv_d, 0.0).g,
        textureSampleLevel(tex_b, samp, clamp(uv_d + split, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b,
        textureSampleLevel(tex_b, samp, uv_d, 0.0).a
    );
    return mix(a, b, use_b);
}
