// Reorderable GPU Effects Shader covering all effects in the Lumen Effects Rack.

struct FxUniform {
    // fx_id, p0, p1, p2
    header: vec4<f32>,
    // p3, p4, width_px, height_px
    params: vec4<f32>,
    // color parameter (used by Glow tint, ChromaKey key_color)
    color: vec4<f32>,
    // time_secs, extra0, extra1, extra2
    extra: vec4<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> u: FxUniform;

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

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    return fract(q.x * q.y * 43758.5453);
}

fn sample_clamp(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(src_tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let fx_id = u32(u.header.x + 0.5);
    let p0 = u.header.y;
    let p1 = u.header.z;
    let p2 = u.header.w;
    let p3 = u.params.x;
    let p4 = u.params.y;
    let res = max(u.params.zw, vec2<f32>(1.0));
    let px = 1.0 / res;

    // 0: Gaussian Blur (fast 13-tap Poisson-ish disc)
    if (fx_id == 0u) {
        let r = p0 * px;
        var sum = sample_clamp(in.uv) * 0.2;
        sum = sum + sample_clamp(in.uv + vec2<f32>(r.x, 0.0)) * 0.1;
        sum = sum + sample_clamp(in.uv - vec2<f32>(r.x, 0.0)) * 0.1;
        sum = sum + sample_clamp(in.uv + vec2<f32>(0.0, r.y)) * 0.1;
        sum = sum + sample_clamp(in.uv - vec2<f32>(0.0, r.y)) * 0.1;
        sum = sum + sample_clamp(in.uv + vec2<f32>(r.x, r.y) * 0.7) * 0.1;
        sum = sum + sample_clamp(in.uv + vec2<f32>(-r.x, r.y) * 0.7) * 0.1;
        sum = sum + sample_clamp(in.uv + vec2<f32>(r.x, -r.y) * 0.7) * 0.1;
        sum = sum + sample_clamp(in.uv + vec2<f32>(-r.x, -r.y) * 0.7) * 0.1;
        return sum;
    }
    // 1: Directional Blur
    if (fx_id == 1u) {
        let ang = p0 * 0.0174532925;
        let dir = vec2<f32>(cos(ang), sin(ang)) * p1 * px;
        var acc = vec4<f32>(0.0);
        for (var i = -4; i <= 4; i = i + 1) {
            acc = acc + sample_clamp(in.uv + dir * (f32(i) / 4.0));
        }
        return acc / 9.0;
    }
    // 2: Radial Blur
    if (fx_id == 2u) {
        let center = vec2<f32>(p0, p1);
        let d = (in.uv - center) * p2 * 0.12;
        var acc = vec4<f32>(0.0);
        for (var i = 0; i < 8; i = i + 1) {
            let t = f32(i) / 7.0;
            acc = acc + sample_clamp(in.uv - d * t);
        }
        return acc / 8.0;
    }
    // 3: Glow / Bloom / Halation
    if (fx_id == 3u) {
        let base = sample_clamp(in.uv);
        let thresh = p0;
        let intensity = p1;
        let rad = p2 * px;
        var bloom = vec3<f32>(0.0);
        for (var i = 0; i < 8; i = i + 1) {
            let a = f32(i) * 0.78539816;
            let s = sample_clamp(in.uv + vec2<f32>(cos(a), sin(a)) * rad).rgb;
            let lum = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
            bloom = bloom + s * smoothstep(thresh, thresh + 0.25, lum);
        }
        bloom = (bloom / 8.0) * intensity * u.color.rgb;
        return vec4<f32>(clamp(base.rgb + bloom, vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
    }
    // 4: Sharpen
    if (fx_id == 4u) {
        let c = sample_clamp(in.uv);
        let blur = (
            sample_clamp(in.uv + vec2<f32>(px.x, 0.0)) +
            sample_clamp(in.uv - vec2<f32>(px.x, 0.0)) +
            sample_clamp(in.uv + vec2<f32>(0.0, px.y)) +
            sample_clamp(in.uv - vec2<f32>(0.0, px.y))
        ) * 0.25;
        return vec4<f32>(clamp(c.rgb + (c.rgb - blur.rgb) * p0 * 2.0, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
    }
    // 5: Film Grain
    if (fx_id == 5u) {
        let c = sample_clamp(in.uv);
        let cell = floor(in.uv * res / max(0.5, p1)) + vec2<f32>(u.extra.x * 137.0);
        let n = hash21(cell) - 0.5;
        var g = vec3<f32>(n);
        if (p2 > 0.5) {
            g = vec3<f32>(n, hash21(cell + 17.3) - 0.5, hash21(cell + 41.7) - 0.5);
        }
        return vec4<f32>(clamp(c.rgb + g * p0, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
    }
    // 6: Chromatic Aberration
    if (fx_id == 6u) {
        let ang = p1 * 0.0174532925;
        let dir = vec2<f32>(cos(ang), sin(ang)) * p0 * 0.015;
        let r = sample_clamp(in.uv + dir).r;
        let g = sample_clamp(in.uv);
        let b = sample_clamp(in.uv - dir).b;
        return vec4<f32>(r, g.g, b, g.a);
    }
    // 7: Vignette
    if (fx_id == 7u) {
        let c = sample_clamp(in.uv);
        let d = length((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.25, 1.0));
        let v = smoothstep(p1, p1 + max(0.05, p2), d) * p0;
        return vec4<f32>(c.rgb * (1.0 - clamp(v, 0.0, 0.98)), c.a);
    }
    // 8: Displacement Map (liquid/heat/glitch)
    if (fx_id == 8u) {
        let disp_x = sin(in.uv.y * p1 + u.extra.x * p2 * 4.0) * p0 * 0.04;
        let disp_y = cos(in.uv.x * p1 + u.extra.x * p2 * 3.1) * p0 * 0.025;
        return sample_clamp(in.uv + vec2<f32>(disp_x, disp_y));
    }
    // 9: Chroma Key with Spill Suppression & Edge Choke
    if (fx_id == 9u) {
        var c = sample_clamp(in.uv);
        let key = u.color.rgb;
        let dist = distance(c.rgb, key);
        let tol = p0;
        let soft = max(0.01, p1);
        var alpha = smoothstep(tol - p3 * 0.2, tol + soft - p3 * 0.2, dist);
        // Spill suppression pushes excess green/blue back toward luma.
        let spill = p2;
        if (spill > 0.001) {
            let avg_rb = (c.r + c.b) * 0.5;
            if (key.g > key.r && key.g > key.b && c.g > avg_rb) {
                c.g = mix(c.g, avg_rb, spill * (1.0 - alpha * 0.6));
            }
        }
        return vec4<f32>(c.rgb, c.a * alpha);
    }
    // 10: Luma Key
    if (fx_id == 10u) {
        let c = sample_clamp(in.uv);
        let lum = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
        var a = smoothstep(p0 - max(0.01, p1), p0 + max(0.01, p1), lum);
        if (p2 > 0.5) { a = 1.0 - a; }
        return vec4<f32>(c.rgb, c.a * a);
    }
    // 11: Mosaic / Pixelate
    if (fx_id == 11u) {
        let bs = max(2.0, p0);
        let uv_p = (floor(in.uv * res / bs) + vec2<f32>(0.5)) * bs / res;
        return sample_clamp(uv_p);
    }
    // 12: Lens Distortion
    if (fx_id == 12u) {
        let centered = (in.uv - vec2<f32>(0.5)) / max(0.2, p1);
        let r2 = dot(centered, centered);
        let warped = centered * (1.0 + p0 * r2) + vec2<f32>(0.5);
        return sample_clamp(warped);
    }
    return sample_clamp(in.uv);
}
