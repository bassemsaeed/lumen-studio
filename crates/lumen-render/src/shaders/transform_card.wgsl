// Unified Transform, 2.5D Perspective Tilt / Corner-Pin, Crop+Feather,
// Rounded Card Corners, Border Stroke, Soft Drop Shadow, and Shutter-Angle Motion Blur.

struct TransformUniform {
    // Inverse homography/affine mapping output UV -> clip local UV (rows packed as vec4s).
    inv_row0: vec4<f32>,
    inv_row1: vec4<f32>,
    inv_row2: vec4<f32>,
    // crop: left, top, right, bottom (0..0.5)
    crop: vec4<f32>,
    // radii: TL, TR, BR, BL in normalized clip-min-dim units
    corner_radii: vec4<f32>,
    // card_params: border_width_px, crop_feather_px, width_px, height_px
    card_params: vec4<f32>,
    border_color: vec4<f32>,
    shadow_color: vec4<f32>,
    // shadow_params: offset_x_px, offset_y_px, blur_px, shadow_enabled (0/1)
    shadow_params: vec4<f32>,
    // motion: vel_x_uv, vel_y_uv, samples (1..16), opacity
    motion: vec4<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> u: TransformUniform;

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

fn map_uv(uv: vec2<f32>) -> vec2<f32> {
    let p = vec3<f32>(uv.x, uv.y, 1.0);
    let x = dot(u.inv_row0.xyz, p);
    let y = dot(u.inv_row1.xyz, p);
    let w = dot(u.inv_row2.xyz, p);
    if (abs(w) < 1e-5) {
        return vec2<f32>(-10.0, -10.0);
    }
    return vec2<f32>(x / w, y / w);
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, r_tl_tr_br_bl: vec4<f32>) -> f32 {
    var r = r_tl_tr_br_bl.z;
    if (p.x < 0.0 && p.y < 0.0) {
        r = r_tl_tr_br_bl.x;
    } else if (p.x >= 0.0 && p.y < 0.0) {
        r = r_tl_tr_br_bl.y;
    } else if (p.x < 0.0 && p.y >= 0.0) {
        r = r_tl_tr_br_bl.w;
    }
    r = clamp(r, 0.0, min(half_size.x, half_size.y));
    let q = abs(p) - half_size + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn eval_sample(uv: vec2<f32>) -> vec4<f32> {
    let size = max(u.card_params.zw, vec2<f32>(1.0));
    let luv = map_uv(uv);
    let min_x = u.crop.x;
    let min_y = u.crop.y;
    let max_x = 1.0 - u.crop.z;
    let max_y = 1.0 - u.crop.w;
    let box_center = vec2<f32>((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
    let half_sz = max(vec2<f32>((max_x - min_x) * 0.5, (max_y - min_y) * 0.5) * size, vec2<f32>(1.0));
    let p_px = (luv - box_center) * size;

    let sdf = rounded_box_sdf(p_px, half_sz, u.corner_radii);
    let feather = max(1.0, u.card_params.y);
    let shape_a = 1.0 - smoothstep(-0.5, feather, sdf);

    // Optional soft drop shadow under the rounded card.
    var col = vec4<f32>(0.0);
    if (u.shadow_params.w > 0.5 && u.shadow_color.a > 0.001) {
        let sp = p_px - u.shadow_params.xy;
        let ssdf = rounded_box_sdf(sp, half_sz, u.corner_radii);
        let sblur = max(1.0, u.shadow_params.z);
        let sa = (1.0 - smoothstep(-sblur * 0.2, sblur, ssdf)) * u.shadow_color.a;
        col = vec4<f32>(u.shadow_color.rgb * sa, sa);
    }

    if (shape_a > 0.001 && luv.x >= -0.002 && luv.x <= 1.002 && luv.y >= -0.002 && luv.y <= 1.002) {
        var fg = textureSampleLevel(src_tex, samp, clamp(luv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
        // Native card border stroke.
        let bw = u.card_params.x;
        if (bw > 0.25 && u.border_color.a > 0.001) {
            let border_mask = smoothstep(-bw - 1.0, -bw, sdf);
            let bcol = u.border_color.rgb;
            fg = vec4<f32>(mix(fg.rgb, bcol, border_mask * u.border_color.a), max(fg.a, border_mask * u.border_color.a));
        }
        let fa = fg.a * shape_a;
        let fg_p = fg.rgb * fa;
        // Over shadow.
        col = vec4<f32>(fg_p + col.rgb * (1.0 - fa), fa + col.a * (1.0 - fa));
    }
    return col;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let samples = u32(clamp(u.motion.z, 1.0, 16.0));
    let vel = u.motion.xy;
    var acc = vec4<f32>(0.0);
    if (samples <= 1u || length(vel) < 0.0005) {
        acc = eval_sample(in.uv);
    } else {
        for (var i = 0u; i < samples; i = i + 1u) {
            let t = (f32(i) / f32(samples - 1u)) - 0.5;
            acc = acc + eval_sample(in.uv + vel * t);
        }
        acc = acc / f32(samples);
    }
    // Convert back to straight alpha with clip opacity applied.
    let a = clamp(acc.a * u.motion.w, 0.0, 1.0);
    let rgb = select(vec3<f32>(0.0), acc.rgb / max(acc.a, 1e-5), acc.a > 1e-5);
    return vec4<f32>(rgb, a);
}
