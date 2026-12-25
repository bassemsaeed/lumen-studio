// Composite shader: 15 Blend Modes + Track Matte / Masking + A/B Compare Wipe + Match-Cut Onion Skin.

struct CompUniform {
    // blend_mode (0..14), opacity, use_mask (0/1), matte_mode (0=none,1=alpha,2=alpha_inv,3=luma,4=luma_inv)
    flags: vec4<f32>,
    // ab_wipe_pos (0..1), ab_enabled (0/1), onion_skin_enabled (0/1), alpha_only_preview (0/1)
    overlay: vec4<f32>,
};

@group(0) @binding(0) var bg_tex: texture_2d<f32>;
@group(0) @binding(1) var fg_tex: texture_2d<f32>;
@group(0) @binding(2) var mask_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<uniform> u: CompUniform;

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

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn apply_blend(b: vec3<f32>, s: vec3<f32>, mode: u32) -> vec3<f32> {
    if (mode == 1u) { return b * s; } // Multiply
    if (mode == 2u) { return vec3<f32>(1.0) - (vec3<f32>(1.0) - b) * (vec3<f32>(1.0) - s); } // Screen
    if (mode == 3u) { // Overlay
        return select(
            vec3<f32>(1.0) - 2.0 * (vec3<f32>(1.0) - b) * (vec3<f32>(1.0) - s),
            2.0 * b * s,
            b < vec3<f32>(0.5)
        );
    }
    if (mode == 4u) { // SoftLight
        return (vec3<f32>(1.0) - 2.0 * s) * b * b + 2.0 * s * b;
    }
    if (mode == 5u) { // HardLight
        return select(
            vec3<f32>(1.0) - 2.0 * (vec3<f32>(1.0) - b) * (vec3<f32>(1.0) - s),
            2.0 * b * s,
            s < vec3<f32>(0.5)
        );
    }
    if (mode == 6u) { return min(vec3<f32>(1.0), b + s); } // Add
    if (mode == 7u) { return min(vec3<f32>(1.0), b / max(vec3<f32>(0.001), vec3<f32>(1.0) - s)); } // ColorDodge
    if (mode == 8u) { return vec3<f32>(1.0) - min(vec3<f32>(1.0), (vec3<f32>(1.0) - b) / max(vec3<f32>(0.001), s)); } // ColorBurn
    if (mode == 9u) { return abs(b - s); } // Difference
    if (mode == 10u) { return b + s - 2.0 * b * s; } // Exclusion
    if (mode == 11u || mode == 13u) { // Hue / Color approximations
        let bl = luma(b);
        let sl = max(0.001, luma(s));
        return clamp(s * (bl / sl), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (mode == 12u) { // Saturation
        let bl = luma(b);
        let sat = length(s - vec3<f32>(luma(s)));
        return clamp(mix(vec3<f32>(bl), b, 1.0 + sat - length(b - vec3<f32>(bl))), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    if (mode == 14u) { // Luminosity
        let d = luma(s) - luma(b);
        return clamp(b + vec3<f32>(d), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return s; // Normal
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let bg = textureSampleLevel(bg_tex, samp, in.uv, 0.0);
    let fg = textureSampleLevel(fg_tex, samp, in.uv, 0.0);

    var mask_v = 1.0;
    let use_mask = u.flags.z > 0.5;
    let matte_mode = u32(u.flags.w + 0.5);
    if (use_mask || matte_mode > 0u) {
        let m = textureSampleLevel(mask_tex, samp, in.uv, 0.0);
        if (matte_mode == 1u) { mask_v = m.a; }
        else if (matte_mode == 2u) { mask_v = 1.0 - m.a; }
        else if (matte_mode == 3u) { mask_v = luma(m.rgb); }
        else if (matte_mode == 4u) { mask_v = 1.0 - luma(m.rgb); }
        else { mask_v = m.r; }
    }

    if (u.overlay.w > 0.5) {
        return vec4<f32>(vec3<f32>(mask_v), 1.0);
    }

    if (u.overlay.y > 0.5) {
        // A/B Compare Wipe: left = bg (original), right = fg (graded).
        let wipe = u.overlay.x;
        if (abs(in.uv.x - wipe) < 0.002) {
            return vec4<f32>(0.96, 0.62, 0.04, 1.0);
        }
        return select(fg, bg, in.uv.x < wipe);
    }

    if (u.overlay.z > 0.5) {
        // Match-Cut Onion Skinning: 50/50 overlay.
        return mix(bg, fg, 0.5);
    }

    let mode = u32(u.flags.x + 0.5);
    let sa = clamp(fg.a * u.flags.y * mask_v, 0.0, 1.0);
    let blended = apply_blend(bg.rgb, fg.rgb, mode);
    let out_rgb = mix(bg.rgb, blended, sa);
    let out_a = clamp(sa + bg.a * (1.0 - sa), 0.0, 1.0);
    return vec4<f32>(out_rgb, out_a);
}
