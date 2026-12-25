// Full real-time GPU color grading: Exposure, Contrast, Highlights/Shadows/Whites/Blacks,
// Temp/Tint, Vibrance/Sat, 3-Way Lift/Gamma/Gain Wheels, RGB+Luma Curves LUT, 8-Band HSL, 3D .cube LUT.

struct ColorUniform {
    // exposure, contrast, highlights, shadows
    basic1: vec4<f32>,
    // whites, blacks, temperature, tint
    basic2: vec4<f32>,
    // vibrance, saturation, lut_intensity, has_lut (0/1)
    basic3: vec4<f32>,
    lift: vec4<f32>,
    gamma: vec4<f32>,
    gain: vec4<f32>,
    // 8 HSL bands packed as (hue_deg/180, sat, lum, 0)
    hsl: array<vec4<f32>, 8>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var curves_tex: texture_2d<f32>;
@group(0) @binding(2) var lut3d_tex: texture_3d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<uniform> u: ColorUniform;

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

fn rgb_to_hsl(c: vec3<f32>) -> vec3<f32> {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let l = (mx + mn) * 0.5;
    let d = mx - mn;
    if (d < 1e-5) {
        return vec3<f32>(0.0, 0.0, l);
    }
    let s = select(d / (2.0 - mx - mn + 1e-5), d / (mx + mn + 1e-5), l < 0.5);
    var h = 0.0;
    if (mx == c.r) {
        h = (c.g - c.b) / d + select(0.0, 6.0, c.g < c.b);
    } else if (mx == c.g) {
        h = (c.b - c.r) / d + 2.0;
    } else {
        h = (c.r - c.g) / d + 4.0;
    }
    return vec3<f32>(h / 6.0, s, l);
}

fn hue_to_rgb(p: f32, q: f32, t_in: f32) -> f32 {
    var t = fract(t_in);
    if (t < 1.0 / 6.0) { return p + (q - p) * 6.0 * t; }
    if (t < 0.5) { return q; }
    if (t < 2.0 / 3.0) { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
    return p;
}

fn hsl_to_rgb(hsl: vec3<f32>) -> vec3<f32> {
    if (hsl.y < 1e-5) {
        return vec3<f32>(hsl.z);
    }
    let q = select(hsl.z + hsl.y - hsl.z * hsl.y, hsl.z * (1.0 + hsl.y), hsl.z < 0.5);
    let p = 2.0 * hsl.z - q;
    return vec3<f32>(
        hue_to_rgb(p, q, hsl.x + 1.0 / 3.0),
        hue_to_rgb(p, q, hsl.x),
        hue_to_rgb(p, q, hsl.x - 1.0 / 3.0)
    );
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let raw = textureSampleLevel(src_tex, samp, in.uv, 0.0);
    var c = raw.rgb;

    // 1. Exposure (EV stops).
    c = c * pow(2.0, u.basic1.x);

    // 2. White balance (Temperature & Tint).
    let temp = u.basic2.z;
    let tint = u.basic2.w;
    c.r = c.r * (1.0 + temp * 0.25 + tint * 0.1);
    c.g = c.g * (1.0 - tint * 0.18);
    c.b = c.b * (1.0 - temp * 0.25 + tint * 0.1);

    // 3. Contrast around 0.5 pivot.
    let con = 1.0 + u.basic1.y;
    c = (c - vec3<f32>(0.5)) * con + vec3<f32>(0.5);

    // 4. Highlights / Shadows / Whites / Blacks.
    let luma = dot(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.2126, 0.7152, 0.0722));
    let hi_w = smoothstep(0.4, 1.0, luma);
    let sh_w = 1.0 - smoothstep(0.0, 0.6, luma);
    let wh_w = smoothstep(0.7, 1.0, luma);
    let bl_w = 1.0 - smoothstep(0.0, 0.3, luma);
    c = c + vec3<f32>(u.basic1.z * hi_w * 0.35 + u.basic1.w * sh_w * 0.35 + u.basic2.x * wh_w * 0.25 + u.basic2.y * bl_w * 0.25);

    // 5. 3-Way Color Wheels (Lift / Gamma / Gain).
    let lift_v = u.lift.rgb + vec3<f32>(u.lift.w);
    let gain_v = vec3<f32>(1.0) + u.gain.rgb + vec3<f32>(u.gain.w);
    let gamma_v = max(vec3<f32>(0.25), vec3<f32>(1.0) - (u.gamma.rgb + vec3<f32>(u.gamma.w)) * 0.75);
    c = max(vec3<f32>(0.0), c * gain_v + lift_v * (vec3<f32>(1.0) - clamp(c, vec3<f32>(0.0), vec3<f32>(1.0))));
    c = pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), gamma_v);

    // 6. RGB + Luma Curves LUT (1D rows inside 256x4 texture: 0=Luma,1=R,2=G,3=B).
    let lr = textureSampleLevel(curves_tex, samp, vec2<f32>(c.r, 0.125), 0.0).r;
    let lg = textureSampleLevel(curves_tex, samp, vec2<f32>(c.g, 0.125), 0.0).r;
    let lb = textureSampleLevel(curves_tex, samp, vec2<f32>(c.b, 0.125), 0.0).r;
    c.r = textureSampleLevel(curves_tex, samp, vec2<f32>(lr, 0.375), 0.0).r;
    c.g = textureSampleLevel(curves_tex, samp, vec2<f32>(lg, 0.625), 0.0).r;
    c.b = textureSampleLevel(curves_tex, samp, vec2<f32>(lb, 0.875), 0.0).r;

    // 7. 8-Band HSL Qualifier.
    var hsl = rgb_to_hsl(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    let centers = array<f32, 8>(0.0, 0.083, 0.166, 0.333, 0.5, 0.666, 0.777, 0.888);
    var dh = 0.0;
    var ds = 0.0;
    var dl = 0.0;
    for (var i = 0u; i < 8u; i = i + 1u) {
        var dist = abs(hsl.x - centers[i]);
        dist = min(dist, 1.0 - dist);
        let w = smoothstep(0.12, 0.0, dist);
        dh = dh + u.hsl[i].x * 0.5 * w;
        ds = ds + u.hsl[i].y * w;
        dl = dl + u.hsl[i].z * 0.35 * w;
    }
    hsl.x = fract(hsl.x + dh);
    hsl.y = clamp(hsl.y * (1.0 + ds), 0.0, 1.0);
    hsl.z = clamp(hsl.z + dl, 0.0, 1.0);
    c = hsl_to_rgb(hsl);

    // 8. Vibrance & Saturation.
    let g2 = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let cur_sat = length(c - vec3<f32>(g2));
    let vib = u.basic3.x * (1.0 - clamp(cur_sat, 0.0, 1.0));
    let sat = max(0.0, u.basic3.y + vib);
    c = mix(vec3<f32>(g2), c, sat);

    // 9. Optional 3D .cube LUT blend.
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    if (u.basic3.w > 0.5 && u.basic3.z > 0.001) {
        let lut_col = textureSampleLevel(lut3d_tex, samp, c, 0.0).rgb;
        c = mix(c, lut_col, clamp(u.basic3.z, 0.0, 1.0));
    }

    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), raw.a);
}
