// Built-in Creative Transitions: CrossDissolve, DipToColor, WhipPan, CrossZoom,
// DirectionalPush, DirectionalBlurDissolve, SplitScreenReveal, Wipe, FilmBurnLightLeak, LumaMatte.

struct TransUniform {
    // kind_id, progress (0..1), angle_deg, param0
    header: vec4<f32>,
    // param1, width, height, time
    extra: vec4<f32>,
    tint: vec4<f32>,
};

@group(0) @binding(0) var tex_a: texture_2d<f32>;
@group(0) @binding(1) var tex_b: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> u: TransUniform;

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

fn sclamp(t: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(t, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let kind = u32(u.header.x + 0.5);
    let p = clamp(u.header.y, 0.0, 1.0);
    let ang = u.header.z * 0.0174532925;
    let dir = vec2<f32>(cos(ang), sin(ang));
    let bell = sin(p * 3.14159265);

    // 0: Cross Dissolve
    if (kind == 0u) {
        return mix(sclamp(tex_a, in.uv), sclamp(tex_b, in.uv), p);
    }
    // 1: Dip to Color
    if (kind == 1u) {
        if (p < 0.5) {
            return mix(sclamp(tex_a, in.uv), u.tint, p * 2.0);
        }
        return mix(u.tint, sclamp(tex_b, in.uv), (p - 0.5) * 2.0);
    }
    // 2: Whip Pan (fast motion-blurred directional slide)
    if (kind == 2u) {
        let offset_a = dir * p;
        let offset_b = dir * (p - 1.0);
        let blur = dir * bell * 0.06 * max(0.3, u.header.w);
        var acc = vec4<f32>(0.0);
        for (var i = -3; i <= 3; i = i + 1) {
            let b = blur * (f32(i) / 3.0);
            let uva = in.uv + offset_a + b;
            let uvb = in.uv + offset_b + b;
            let in_a = step(0.0, uva.x) * step(uva.x, 1.0) * step(0.0, uva.y) * step(uva.y, 1.0);
            acc = acc + mix(sclamp(tex_b, uvb), sclamp(tex_a, uva), in_a);
        }
        return acc / 7.0;
    }
    // 3: Cross Zoom with radial blur + subtle chromatic aberration
    if (kind == 3u) {
        let strength = max(0.2, u.header.w);
        let scale_a = 1.0 - p * 0.35 * strength;
        let scale_b = 1.0 + (1.0 - p) * 0.35 * strength;
        let uva = (in.uv - vec2<f32>(0.5)) * scale_a + vec2<f32>(0.5);
        let uvb = (in.uv - vec2<f32>(0.5)) * scale_b + vec2<f32>(0.5);
        let ca = (in.uv - vec2<f32>(0.5)) * bell * 0.03 * max(0.0, u.extra.x);
        var a = vec4<f32>(0.0);
        var b = vec4<f32>(0.0);
        for (var i = 0; i < 4; i = i + 1) {
            let s = 1.0 - f32(i) * 0.03 * bell * strength;
            a = a + sclamp(tex_a, (uva - vec2<f32>(0.5)) * s + vec2<f32>(0.5));
            b = b + sclamp(tex_b, (uvb - vec2<f32>(0.5)) * s + vec2<f32>(0.5));
        }
        a = a * 0.25;
        b = b * 0.25;
        a.r = sclamp(tex_a, uva + ca).r;
        b.b = sclamp(tex_b, uvb - ca).b;
        return mix(a, b, p);
    }
    // 4: Directional Push
    if (kind == 4u) {
        let uva = in.uv + dir * p;
        let uvb = in.uv + dir * (p - 1.0);
        let in_a = step(0.0, uva.x) * step(uva.x, 1.0) * step(0.0, uva.y) * step(uva.y, 1.0);
        return mix(sclamp(tex_b, uvb), sclamp(tex_a, uva), in_a);
    }
    // 5: Directional Blur Dissolve
    if (kind == 5u) {
        let blur = dir * bell * 0.05 * max(0.2, u.header.w);
        var a = vec4<f32>(0.0);
        var b = vec4<f32>(0.0);
        for (var i = -3; i <= 3; i = i + 1) {
            let d = blur * (f32(i) / 3.0);
            a = a + sclamp(tex_a, in.uv + d);
            b = b + sclamp(tex_b, in.uv + d);
        }
        return mix(a / 7.0, b / 7.0, p);
    }
    // 6: Split-Screen Reveal
    if (kind == 6u) {
        let d = abs(dot(in.uv - vec2<f32>(0.5), dir)) * 2.0;
        let soft = max(0.005, u.header.w);
        return mix(sclamp(tex_b, in.uv), sclamp(tex_a, in.uv), smoothstep(p - soft, p + soft, d));
    }
    // 7: Smooth Wipe
    if (kind == 7u) {
        let c = dot(in.uv - vec2<f32>(0.5), dir) + 0.5;
        let soft = max(0.005, u.header.w);
        let edge = p * (1.0 + soft * 2.0) - soft;
        return mix(sclamp(tex_b, in.uv), sclamp(tex_a, in.uv), smoothstep(edge - soft, edge + soft, c));
    }
    // 8: Film Burn / Light Leak
    if (kind == 8u) {
        let base = mix(sclamp(tex_a, in.uv), sclamp(tex_b, in.uv), smoothstep(0.25, 0.75, p));
        let flare = exp(-pow(distance(in.uv, vec2<f32>(0.2 + p * 0.6, 0.35)) * 2.2, 2.0)) * bell;
        let burn = u.tint.rgb * flare * max(0.4, u.header.w) * 1.4;
        return vec4<f32>(clamp(base.rgb + burn, vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
    }
    // 9: Luma Matte fallback (procedural diagonal organic wash)
    let lum = fract(sin(dot(in.uv * 4.0, vec2<f32>(12.9898, 78.233))) * 43758.5453) * 0.15 + in.uv.x * 0.85;
    let soft = max(0.02, u.header.w);
    return mix(sclamp(tex_b, in.uv), sclamp(tex_a, in.uv), smoothstep(p - soft, p + soft, lum));
}
