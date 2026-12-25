use crate::context::RenderContext;
use crate::mask_raster::rasterize_mask_stack;
use crate::shader_watch::CustomShaderWatcher;
use crate::text_engine::TextEngine;
use crate::vector_engine::rasterize_vector_shape;
use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec3};
use lumen_media::MediaDecoder;
use lumen_model::{
    Clip, ClipContent, ColorGrade, EffectInstance, EffectKind, EvalContext, Lut3D, PreviewScale, Project,
    TimeUs, Timeline, TrackKind, TrackMatteMode, TransitionKind,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct TransformUniform {
    inv_row0: [f32; 4],
    inv_row1: [f32; 4],
    inv_row2: [f32; 4],
    crop: [f32; 4],
    corner_radii: [f32; 4],
    card_params: [f32; 4],
    border_color: [f32; 4],
    shadow_color: [f32; 4],
    shadow_params: [f32; 4],
    motion: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ColorUniform {
    basic1: [f32; 4],
    basic2: [f32; 4],
    basic3: [f32; 4],
    lift: [f32; 4],
    gamma: [f32; 4],
    gain: [f32; 4],
    hsl: [[f32; 4]; 8],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct FxUniform {
    header: [f32; 4],
    params: [f32; 4],
    color: [f32; 4],
    extra: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CompUniform {
    flags: [f32; 4],
    overlay: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct TransUniform {
    header: [f32; 4],
    extra: [f32; 4],
    tint: [f32; 4],
}

#[derive(Debug, Clone, Default)]
pub struct PreviewOverlays {
    pub ab_compare_enabled: bool,
    pub ab_wipe_pos: f32,
    pub onion_skin_enabled: bool,
    pub alpha_only_mask: bool,
}

/// Unified `wgpu` GPU compositor DAG used identically for live preview and headless export.
pub struct Compositor {
    pub ctx: RenderContext,
    pub text_engine: TextEngine,
    pub shader_watcher: CustomShaderWatcher,
    sampler: wgpu::Sampler,
    transform_pipe: wgpu::RenderPipeline,
    transform_bgl: wgpu::BindGroupLayout,
    color_pipe: wgpu::RenderPipeline,
    color_bgl: wgpu::BindGroupLayout,
    fx_pipe: wgpu::RenderPipeline,
    fx_bgl: wgpu::BindGroupLayout,
    comp_pipe: wgpu::RenderPipeline,
    comp_bgl: wgpu::BindGroupLayout,
    trans_pipe: wgpu::RenderPipeline,
    trans_bgl: wgpu::BindGroupLayout,
    identity_lut_tex: wgpu::Texture,
    white_tex: wgpu::Texture,
    lut_cache: HashMap<PathBuf, wgpu::Texture>,
}

impl Compositor {
    pub fn new(ctx: RenderContext, custom_shader_dir: Option<&Path>) -> Self {
        let dev = &ctx.device;
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lumen-linear-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let (transform_pipe, transform_bgl) = make_pipeline(
            dev,
            "transform_card",
            include_str!("shaders/transform_card.wgsl"),
            &[
                tex2d_entry(0),
                sampler_entry(1),
                uniform_entry(2),
            ],
        );
        let (color_pipe, color_bgl) = make_pipeline(
            dev,
            "color_grade",
            include_str!("shaders/color_grade.wgsl"),
            &[
                tex2d_entry(0),
                tex2d_entry(1),
                tex3d_entry(2),
                sampler_entry(3),
                uniform_entry(4),
            ],
        );
        let (fx_pipe, fx_bgl) = make_pipeline(
            dev,
            "effects",
            include_str!("shaders/effects.wgsl"),
            &[
                tex2d_entry(0),
                sampler_entry(1),
                uniform_entry(2),
            ],
        );
        let (comp_pipe, comp_bgl) = make_pipeline(
            dev,
            "composite",
            include_str!("shaders/composite.wgsl"),
            &[
                tex2d_entry(0),
                tex2d_entry(1),
                tex2d_entry(2),
                sampler_entry(3),
                uniform_entry(4),
            ],
        );
        let (trans_pipe, trans_bgl) = make_pipeline(
            dev,
            "transitions",
            include_str!("shaders/transitions.wgsl"),
            &[
                tex2d_entry(0),
                tex2d_entry(1),
                sampler_entry(2),
                uniform_entry(3),
            ],
        );

        let white_tex = ctx.create_rgba_texture(
            "lumen-white-1x1",
            1,
            1,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        ctx.upload_rgba(&white_tex, 1, 1, &[255, 255, 255, 255]);

        let id_lut = Lut3D::identity(2);
        let identity_lut_tex = upload_lut3d(&ctx, &id_lut);

        let shader_watcher = CustomShaderWatcher::new(trans_bgl.clone(), custom_shader_dir);

        Self {
            ctx,
            text_engine: TextEngine::new(),
            shader_watcher,
            sampler,
            transform_pipe,
            transform_bgl,
            color_pipe,
            color_bgl,
            fx_pipe,
            fx_bgl,
            comp_pipe,
            comp_bgl,
            trans_pipe,
            trans_bgl,
            identity_lut_tex,
            white_tex,
            lut_cache: HashMap::new(),
        }
    }

    /// Render a single composited frame to an RGBA8 `wgpu::Texture`.
    pub fn render_frame_texture(
        &mut self,
        project: &Project,
        timeline: &Timeline,
        decoder: &MediaDecoder,
        time: TimeUs,
        width: u32,
        height: u32,
        scale: PreviewScale,
        eval_ctx: &EvalContext,
        overlays: &PreviewOverlays,
    ) -> wgpu::Texture {
        let w = width.max(2);
        let h = height.max(2);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;

        let mut canvas = self.ctx.create_rgba_texture("lumen-canvas-a", w, h, usage);
        let mut temp = self.ctx.create_rgba_texture("lumen-canvas-b", w, h, usage);
        self.clear_texture(&canvas, [0.04, 0.045, 0.058, 1.0]);

        // Locate optional Camera2D transform to apply globally as subtle viewport camera.
        let camera_clip = timeline
            .tracks
            .iter()
            .filter(|t| t.visible && t.kind == TrackKind::Camera)
            .find_map(|t| t.active_clip_at(time))
            .cloned();

        for track in &timeline.tracks {
            if !track.visible || track.kind == TrackKind::Audio || track.kind == TrackKind::Null || track.kind == TrackKind::Camera {
                continue;
            }

            // Check if a transition is active on this track at `time`.
            if let Some(tr) = timeline.transitions.iter().find(|tr| tr.track_id == track.id && tr.progress_at(time).is_some()) {
                let p = tr.progress_at(time).unwrap_or(0.0);
                let tex_a = tr
                    .from_clip_id
                    .and_then(|id| timeline.find_clip(id))
                    .and_then(|c| self.render_clip_processed(project, timeline, c, decoder, time, w, h, scale, eval_ctx))
                    .unwrap_or_else(|| {
                        let t = self.ctx.create_rgba_texture("trans-empty-a", w, h, usage);
                        self.clear_texture(&t, [0.0, 0.0, 0.0, 0.0]);
                        t
                    });
                let tex_b = tr
                    .to_clip_id
                    .and_then(|id| timeline.find_clip(id))
                    .and_then(|c| self.render_clip_processed(project, timeline, c, decoder, time, w, h, scale, eval_ctx))
                    .unwrap_or_else(|| {
                        let t = self.ctx.create_rgba_texture("trans-empty-b", w, h, usage);
                        self.clear_texture(&t, [0.0, 0.0, 0.0, 0.0]);
                        t
                    });
                let blended = self.run_transition(&tex_a, &tex_b, &tr.kind, p, w, h, time.as_secs_f64() as f32);
                self.run_composite(&canvas, &blended, None, 0, 1.0, 0, &PreviewOverlays::default(), &temp);
                std::mem::swap(&mut canvas, &mut temp);
                continue;
            }

            let Some(clip) = track.active_clip_at(time) else {
                continue;
            };
            let local_t = time - clip.start;

            // Adjustment layers process everything already rendered below them!
            if matches!(clip.content, ClipContent::AdjustmentLayer) {
                let mut cur = canvas;
                if !clip.effects.is_empty() {
                    cur = self.apply_effects_chain(cur, &clip.effects, local_t, w, h);
                }
                if !clip.color_grade.is_neutral() {
                    cur = self.apply_color_grade(&cur, &clip.color_grade, w, h);
                }
                canvas = cur;
                continue;
            }

            let Some(mut layer_tex) = self.render_clip_raw(project, timeline, clip, decoder, time, w, h, scale) else {
                continue;
            };

            // Apply clip-local reorderable GPU Effects rack.
            if !clip.effects.is_empty() {
                layer_tex = self.apply_effects_chain(layer_tex, &clip.effects, local_t, w, h);
            }

            // Apply clip-local Color Grade (unless A/B compare wants left side ungraded).
            let graded_tex = if !clip.color_grade.is_neutral() && !overlays.ab_compare_enabled {
                self.apply_color_grade(&layer_tex, &clip.color_grade, w, h)
            } else {
                layer_tex
            };

            // Apply 2D/2.5D Transform, Anchor, Corner-Pin, Card Crop/Corners/Border/Shadow, Motion Blur.
            let transformed = self.apply_transform_card(
                timeline,
                clip,
                camera_clip.as_ref(),
                &graded_tex,
                local_t,
                w,
                h,
                eval_ctx,
            );

            // Rasterize multi-mask Boolean stack OR sample Track Matte source track.
            let (mask_tex_opt, matte_mode_id) = match clip.track_matte.mode {
                TrackMatteMode::None => {
                    let mt = rasterize_mask_stack(&clip.masks, &clip.motion_tracks, local_t, w, h).map(|rgba| {
                        let t = self.ctx.create_rgba_texture("lumen-mask", w, h, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
                        self.ctx.upload_rgba(&t, w, h, &rgba);
                        t
                    });
                    (mt, 0u32)
                }
                mode => {
                    let mt = clip.track_matte.source_track_id.and_then(|sid| {
                        let st = timeline.find_track(sid)?;
                        let sc = st.active_clip_at(time)?;
                        self.render_clip_processed(project, timeline, sc, decoder, time, w, h, scale, eval_ctx)
                    });
                    let mid = match mode {
                        TrackMatteMode::Alpha => 1,
                        TrackMatteMode::AlphaInverted => 2,
                        TrackMatteMode::Luma => 3,
                        TrackMatteMode::LumaInverted => 4,
                        TrackMatteMode::None => 0,
                    };
                    (mt, mid)
                }
            };

            // Composite onto accumulated canvas.
            let opacity = clip.transform.opacity.eval_with_context(local_t, eval_ctx).clamp(0.0, 1.0);
            self.run_composite(
                &canvas,
                &transformed,
                mask_tex_opt.as_ref(),
                clip.transform.blend_mode.index(),
                opacity,
                matte_mode_id,
                overlays,
                &temp,
            );
            std::mem::swap(&mut canvas, &mut temp);

            // A/B Compare Split-Screen preview across graded vs ungraded canvas.
            if overlays.ab_compare_enabled && !clip.color_grade.is_neutral() {
                let g = self.apply_color_grade(&canvas, &clip.color_grade, w, h);
                self.run_composite(&canvas, &g, None, 0, 1.0, 0, overlays, &temp);
                std::mem::swap(&mut canvas, &mut temp);
            }
        }

        canvas
    }

    /// Render a single frame and read back tight RGBA8 pixels (for export, thumbnails, and scopes).
    pub fn render_frame_rgba(
        &mut self,
        project: &Project,
        timeline: &Timeline,
        decoder: &MediaDecoder,
        time: TimeUs,
        width: u32,
        height: u32,
        scale: PreviewScale,
        eval_ctx: &EvalContext,
        overlays: &PreviewOverlays,
    ) -> Result<Vec<u8>> {
        let tex = self.render_frame_texture(project, timeline, decoder, time, width, height, scale, eval_ctx, overlays);
        self.ctx.readback_rgba(&tex, width.max(2), height.max(2))
    }

    fn render_clip_processed(
        &mut self,
        project: &Project,
        timeline: &Timeline,
        clip: &Clip,
        decoder: &MediaDecoder,
        time: TimeUs,
        w: u32,
        h: u32,
        scale: PreviewScale,
        eval_ctx: &EvalContext,
    ) -> Option<wgpu::Texture> {
        let local_t = time - clip.start;
        let mut tex = self.render_clip_raw(project, timeline, clip, decoder, time, w, h, scale)?;
        if !clip.effects.is_empty() {
            tex = self.apply_effects_chain(tex, &clip.effects, local_t, w, h);
        }
        if !clip.color_grade.is_neutral() {
            tex = self.apply_color_grade(&tex, &clip.color_grade, w, h);
        }
        Some(self.apply_transform_card(timeline, clip, None, &tex, local_t, w, h, eval_ctx))
    }

    fn render_clip_raw(
        &mut self,
        project: &Project,
        _timeline: &Timeline,
        clip: &Clip,
        decoder: &MediaDecoder,
        time: TimeUs,
        w: u32,
        h: u32,
    scale: PreviewScale,
    ) -> Option<wgpu::Texture> {
        let local_t = time - clip.start;
        let usage = wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::RENDER_ATTACHMENT;

        match &clip.content {
            ClipContent::Media { asset_id, source_in } => {
                let asset = project.find_asset(*asset_id)?;
                if asset.kind == lumen_model::MediaKind::Audio {
                    return None;
                }
                let mut src_t = clip.time_remap.timeline_to_source_time(local_t, *source_in, clip.duration);
                // Handle PosterizeTime effect (e.g., 12fps / 8fps stop-motion look).
                for fx in &clip.effects {
                    if fx.enabled {
                        if let EffectKind::PosterizeTime { fps } = fx.kind {
                            let step = (1_000_000.0 / fps.clamp(1.0, 60.0)) as i64;
                            src_t = TimeUs((src_t.0 / step) * step);
                        }
                    }
                }
                let frame = decoder.get_frame(asset, src_t, scale).ok()?;
                let tex = self.ctx.create_rgba_texture("lumen-media", frame.width, frame.height, usage);
                self.ctx.upload_rgba(&tex, frame.width, frame.height, &frame.rgba);
                Some(tex)
            }
            ClipContent::Text(tc) => {
                let rgba = self.text_engine.render_text_clip(tc, local_t, w, h, _timeline.width);
                let tex = self.ctx.create_rgba_texture("lumen-text", w, h, usage);
                self.ctx.upload_rgba(&tex, w, h, &rgba);
                Some(tex)
            }
            ClipContent::Shape(sc) => {
                let rgba = rasterize_vector_shape(sc, local_t, w, h, _timeline.width);
                let tex = self.ctx.create_rgba_texture("lumen-shape", w, h, usage);
                self.ctx.upload_rgba(&tex, w, h, &rgba);
                Some(tex)
            }
            ClipContent::Captions(cd) => {
                let rgba = self.text_engine.render_captions(cd, time, w, h, _timeline.width)?;
                let tex = self.ctx.create_rgba_texture("lumen-caption", w, h, usage);
                self.ctx.upload_rgba(&tex, w, h, &rgba);
                Some(tex)
            }
            ClipContent::SolidColor { color } => {
                let tex = self.ctx.create_rgba_texture("lumen-solid", w, h, usage);
                self.clear_texture(&tex, [color.r as f64, color.g as f64, color.b as f64, color.a as f64]);
                Some(tex)
            }
            ClipContent::Compound { nested_timeline } => {
                let tex = self.render_frame_texture(
                    project,
                    nested_timeline,
                    decoder,
                    local_t,
                    w,
                    h,
                    scale,
                    &EvalContext::default(),
                    &PreviewOverlays::default(),
                );
                Some(tex)
            }
            ClipContent::AdjustmentLayer | ClipContent::NullObject | ClipContent::Camera2D => None,
        }
    }

    fn apply_transform_card(
        &self,
        timeline: &Timeline,
        clip: &Clip,
        camera: Option<&Clip>,
        src: &wgpu::Texture,
        local_t: TimeUs,
        w: u32,
        h: u32,
        eval_ctx: &EvalContext,
    ) -> wgpu::Texture {
        let tf = &clip.transform;
        let mut px = tf.position_x.eval_with_context(local_t, eval_ctx);
        let mut py = tf.position_y.eval_with_context(local_t, eval_ctx);
        let mut sx = tf.scale_x.eval_with_context(local_t, eval_ctx).max(0.01);
        let mut sy = if tf.scale_linked { sx } else { tf.scale_y.eval_with_context(local_t, eval_ctx).max(0.01) };
        let mut rot = tf.rotation_deg.eval_with_context(local_t, eval_ctx);

        // Apply optional Null / Parent Clip transform.
        if let Some(pid) = tf.parent_clip_id {
            if let Some(parent) = timeline.find_clip(pid) {
                let pt = (clip.start + local_t) - parent.start;
                px += parent.transform.position_x.eval_with_context(pt, eval_ctx);
                py += parent.transform.position_y.eval_with_context(pt, eval_ctx);
                sx *= parent.transform.scale_x.eval_with_context(pt, eval_ctx).max(0.01);
                sy *= parent.transform.scale_y.eval_with_context(pt, eval_ctx).max(0.01);
                rot += parent.transform.rotation_deg.eval_with_context(pt, eval_ctx);
            }
        }
        // Apply optional virtual 2D Camera layer.
        if let Some(cam) = camera {
            let ct = (clip.start + local_t) - cam.start;
            px -= cam.transform.position_x.eval_with_context(ct, eval_ctx);
            py -= cam.transform.position_y.eval_with_context(ct, eval_ctx);
            let cz = cam.transform.scale_x.eval_with_context(ct, eval_ctx).max(0.1);
            sx *= cz;
            sy *= cz;
            rot -= cam.transform.rotation_deg.eval_with_context(ct, eval_ctx);
        }

        let ax = tf.anchor_x.eval_with_context(local_t, eval_ctx);
        let ay = tf.anchor_y.eval_with_context(local_t, eval_ctx);
        let skew_x = tf.skew_x_deg.eval_with_context(local_t, eval_ctx).to_radians().tan();
        let skew_y = tf.skew_y_deg.eval_with_context(local_t, eval_ctx).to_radians().tan();
        let tilt_x = tf.tilt_x_deg.eval_with_context(local_t, eval_ctx).to_radians();
        let tilt_y = tf.tilt_y_deg.eval_with_context(local_t, eval_ctx).to_radians();

        let ref_w = timeline.width.max(1) as f32;
        let ref_h = timeline.height.max(1) as f32;
        let res_scale = (w as f32 / ref_w).max(0.1);

        // Build forward transform matrix in normalized UV space.
        let to_origin = Mat3::from_cols(
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(-ax, -ay, 1.0),
        );
        let from_origin = Mat3::from_cols(
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(ax + px / ref_w, ay + py / ref_h, 1.0),
        );
        let scale_m = Mat3::from_cols(
            Vec3::new(sx, 0.0, 0.0),
            Vec3::new(0.0, sy, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        );
        let rad = rot.to_radians();
        let rot_m = Mat3::from_cols(
            Vec3::new(rad.cos(), rad.sin(), 0.0),
            Vec3::new(-rad.sin(), rad.cos(), 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        );
        let skew_m = Mat3::from_cols(
            Vec3::new(1.0, skew_y, 0.0),
            Vec3::new(skew_x, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        );
        // Subtle 2.5D perspective row factor.
        let persp_k = 1.0 / (tf.perspective / ref_w).max(0.5);
        let tilt_m = Mat3::from_cols(
            Vec3::new(tilt_y.cos(), 0.0, tilt_y.sin() * persp_k),
            Vec3::new(0.0, tilt_x.cos(), -tilt_x.sin() * persp_k),
            Vec3::new(0.0, 0.0, 1.0),
        );

        let fwd = from_origin * rot_m * skew_m * tilt_m * scale_m * to_origin;
        let inv = if fwd.determinant().abs() > 1e-6 { fwd.inverse() } else { Mat3::IDENTITY };
        let inv_t = inv.transpose();

        let card = &clip.card;
        let crop = if card.enabled {
            [
                card.crop_left.eval(local_t).clamp(0.0, 0.48),
                card.crop_top.eval(local_t).clamp(0.0, 0.48),
                card.crop_right.eval(local_t).clamp(0.0, 0.48),
                card.crop_bottom.eval(local_t).clamp(0.0, 0.48),
            ]
        } else {
            [0.0; 4]
        };

        let (vel_x, vel_y, samples) = if tf.motion_blur_enabled {
            let shutter = (tf.shutter_angle_deg / 360.0) / 30.0;
            let vx = (tf.position_x.velocity(local_t, eval_ctx) * shutter) / ref_w;
            let vy = (tf.position_y.velocity(local_t, eval_ctx) * shutter) / ref_h;
            (vx, vy, tf.motion_blur_samples.clamp(1, 16) as f32)
        } else {
            (0.0, 0.0, 1.0)
        };

        let uni = TransformUniform {
            inv_row0: [inv_t.x_axis.x, inv_t.x_axis.y, inv_t.x_axis.z, 0.0],
            inv_row1: [inv_t.y_axis.x, inv_t.y_axis.y, inv_t.y_axis.z, 0.0],
            inv_row2: [inv_t.z_axis.x, inv_t.z_axis.y, inv_t.z_axis.z, 0.0],
            crop,
            corner_radii: if card.enabled { card.corner_radii.map(|r| r * res_scale) } else { [0.0; 4] },
            card_params: [
                if card.enabled { card.border_width * res_scale } else { 0.0 },
                if card.enabled { (card.crop_feather * res_scale).max(1.0) } else { 1.0 },
                w as f32,
                h as f32,
            ],
            border_color: card.border_color.to_array(),
            shadow_color: card.shadow_color.to_array(),
            shadow_params: [
                card.shadow_offset_x * res_scale,
                card.shadow_offset_y * res_scale,
                (card.shadow_blur * res_scale).max(1.0),
                if card.enabled && card.shadow_enabled { 1.0 } else { 0.0 },
            ],
            motion: [vel_x, vel_y, samples, 1.0],
        };

        let out = self.ctx.create_rgba_texture(
            "lumen-transformed",
            w,
            h,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let ubuf = self.ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&uni),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = self.ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.transform_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&src.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: ubuf.as_entire_binding() },
            ],
        });
        self.draw_fullscreen(&self.transform_pipe, &bg, &out);
        out
    }

    fn apply_effects_chain(&self, mut tex: wgpu::Texture, effects: &[EffectInstance], local_t: TimeUs, w: u32, h: u32) -> wgpu::Texture {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC;
        let secs = local_t.as_secs_f64() as f32;
        for fx in effects {
            if !fx.enabled {
                continue;
            }
            let (id, p0, p1, p2, p3, p4, color) = match &fx.kind {
                EffectKind::GaussianBlur { radius } => (0.0, radius.eval(local_t), 0.0, 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::DirectionalBlur { angle_deg, amount } => (1.0, angle_deg.eval(local_t), amount.eval(local_t), 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::RadialBlur { center, amount } => (2.0, center[0], center[1], amount.eval(local_t), 0.0, 0.0, [1.0; 4]),
                EffectKind::LensBlur { radius, .. } => (0.0, radius.eval(local_t) * 1.25, 0.0, 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::GlowBloom { threshold, intensity, radius, tint } => (3.0, *threshold, intensity.eval(local_t), *radius, 0.0, 0.0, tint.to_array()),
                EffectKind::Halation { threshold, intensity, spread } => (3.0, *threshold, intensity.eval(local_t), *spread, 0.0, 0.0, [1.0, 0.35, 0.15, 1.0]),
                EffectKind::Sharpen { amount } => (4.0, amount.eval(local_t), 0.0, 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::FilmGrain { amount, size, colored } => (5.0, amount.eval(local_t), *size, if *colored { 1.0 } else { 0.0 }, 0.0, 0.0, [1.0; 4]),
                EffectKind::ChromaticAberration { amount, angle_deg } => (6.0, amount.eval(local_t), *angle_deg, 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::Vignette { amount, midpoint, feather } => (7.0, amount.eval(local_t), *midpoint, *feather, 0.0, 0.0, [1.0; 4]),
                EffectKind::DisplacementMap { amount, frequency, speed } => (8.0, amount.eval(local_t), *frequency, *speed, 0.0, 0.0, [1.0; 4]),
                EffectKind::ChromaKey { key_color, tolerance, softness, spill_suppression, edge_choke } => {
                    (9.0, *tolerance, *softness, *spill_suppression, *edge_choke, 0.0, key_color.to_array())
                }
                EffectKind::LumaKey { threshold, softness, invert } => (10.0, *threshold, *softness, if *invert { 1.0 } else { 0.0 }, 0.0, 0.0, [1.0; 4]),
                EffectKind::MosaicPixelate { block_size } => (11.0, block_size.eval(local_t), 0.0, 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::LensDistortion { k1, scale } => (12.0, k1.eval(local_t), *scale, 0.0, 0.0, 0.0, [1.0; 4]),
                EffectKind::PosterizeTime { .. } | EffectKind::EchoTrails { .. } => continue,
            };

            let uni = FxUniform {
                header: [id, p0, p1, p2],
                params: [p3, p4, w as f32, h as f32],
                color,
                extra: [secs, 0.0, 0.0, 0.0],
            };
            let out = self.ctx.create_rgba_texture("lumen-fx", w, h, usage);
            let ubuf = self.ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::bytes_of(&uni),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let bg = self.ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.fx_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: ubuf.as_entire_binding() },
                ],
            });
            self.draw_fullscreen(&self.fx_pipe, &bg, &out);
            tex = out;
        }
        tex
    }

    fn apply_color_grade(&mut self, src: &wgpu::Texture, g: &ColorGrade, w: u32, h: u32) -> wgpu::Texture {
        let mut has_lut = 0.0;
        let lut_tex = if let Some(ref p) = g.lut_path {
            if !self.lut_cache.contains_key(p) {
                if let Ok(lut) = Lut3D::from_file(p) {
                    self.lut_cache.insert(p.clone(), upload_lut3d(&self.ctx, &lut));
                }
            }
            if let Some(t) = self.lut_cache.get(p) {
                has_lut = 1.0;
                t
            } else {
                &self.identity_lut_tex
            }
        } else {
            &self.identity_lut_tex
        };

        // Bake 4 curves into 256x4 RGBA8 texture (row0=Luma, row1=R, row2=G, row3=B).
        let mut curves_rgba = vec![0u8; 256 * 4 * 4];
        let channels = [&g.curve_luma, &g.curve_red, &g.curve_green, &g.curve_blue];
        for (row, ch) in channels.iter().enumerate() {
            let lut = ch.bake_lut_256();
            for (x, &v) in lut.iter().enumerate() {
                let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                let idx = (row * 256 + x) * 4;
                curves_rgba[idx..idx + 4].copy_from_slice(&[b, b, b, 255]);
            }
        }
        let curves_tex = self.ctx.create_rgba_texture(
            "lumen-curves",
            256,
            4,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        self.ctx.upload_rgba(&curves_tex, 256, 4, &curves_rgba);

        let mut hsl = [[0.0_f32; 4]; 8];
        for (i, band) in g.hsl_bands.iter().enumerate() {
            hsl[i] = [band.hue_deg / 180.0, band.sat, band.lum, 0.0];
        }

        let uni = ColorUniform {
            basic1: [g.exposure, g.contrast, g.highlights, g.shadows],
            basic2: [g.whites, g.blacks, g.temperature, g.tint],
            basic3: [g.vibrance, g.saturation, g.lut_intensity, has_lut],
            lift: [g.lift.r, g.lift.g, g.lift.b, g.lift.master],
            gamma: [g.gamma.r, g.gamma.g, g.gamma.b, g.gamma.master],
            gain: [g.gain.r, g.gain.g, g.gain.b, g.gain.master],
            hsl,
        };

        let out = self.ctx.create_rgba_texture(
            "lumen-graded",
            w,
            h,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let ubuf = self.ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&uni),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = self.ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.color_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&src.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&curves_tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&lut_tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: ubuf.as_entire_binding() },
            ],
        });
        self.draw_fullscreen(&self.color_pipe, &bg, &out);
        out
    }

    fn run_transition(
        &self,
        tex_a: &wgpu::Texture,
        tex_b: &wgpu::Texture,
        kind: &TransitionKind,
        progress: f32,
        w: u32,
        h: u32,
        time_secs: f32,
    ) -> wgpu::Texture {
        let out = self.ctx.create_rgba_texture(
            "lumen-trans",
            w,
            h,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );

        let (pipe, uni) = match kind {
            TransitionKind::CustomWgsl { shader_path, direction, intensity, softness } => {
                let custom = self.shader_watcher.get_or_compile(&self.ctx.device, shader_path);
                let u = TransUniform {
                    header: [progress, *direction, *intensity, *softness],
                    extra: [w as f32, h as f32, time_secs, 0.0],
                    tint: [0.0; 4],
                };
                (custom.unwrap_or_else(|| self.trans_pipe.clone()), u)
            }
            _ => {
                let (ang, p0, p1, tint) = match kind {
                    TransitionKind::DipToColor { color } => (0.0, 0.0, 0.0, color.to_array()),
                    TransitionKind::WhipPan { angle_deg, blur_amount } => (*angle_deg, *blur_amount, 0.0, [0.0; 4]),
                    TransitionKind::CrossZoom { strength, chromatic_split } => (0.0, *strength, *chromatic_split, [0.0; 4]),
                    TransitionKind::DirectionalPush { angle_deg } => (*angle_deg, 0.0, 0.0, [0.0; 4]),
                    TransitionKind::DirectionalBlurDissolve { angle_deg, blur_amount } => (*angle_deg, *blur_amount, 0.0, [0.0; 4]),
                    TransitionKind::SplitScreenReveal { angle_deg, softness } => (*angle_deg, *softness, 0.0, [0.0; 4]),
                    TransitionKind::Wipe { angle_deg, softness } => (*angle_deg, *softness, 0.0, [0.0; 4]),
                    TransitionKind::FilmBurnLightLeak { tint, intensity } => (0.0, *intensity, 0.0, tint.to_array()),
                    TransitionKind::LumaMatte { softness, .. } => (0.0, *softness, 0.0, [0.0; 4]),
                    _ => (0.0, 0.0, 0.0, [0.0; 4]),
                };
                let u = TransUniform {
                    header: [kind.shader_id() as f32, progress, ang, p0],
                    extra: [p1, w as f32, h as f32, time_secs],
                    tint,
                };
                (self.trans_pipe.clone(), u)
            }
        };

        let ubuf = self.ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&uni),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = self.ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.trans_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&tex_a.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&tex_b.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: ubuf.as_entire_binding() },
            ],
        });
        self.draw_fullscreen(&pipe, &bg, &out);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn run_composite(
        &self,
        bg_tex: &wgpu::Texture,
        fg_tex: &wgpu::Texture,
        mask_tex: Option<&wgpu::Texture>,
        blend_mode_idx: u32,
        opacity: f32,
        matte_mode: u32,
        overlays: &PreviewOverlays,
        out_tex: &wgpu::Texture,
    ) {
        let uni = CompUniform {
            flags: [
                blend_mode_idx as f32,
                opacity,
                if mask_tex.is_some() { 1.0 } else { 0.0 },
                matte_mode as f32,
            ],
            overlay: [
                overlays.ab_wipe_pos,
                if overlays.ab_compare_enabled { 1.0 } else { 0.0 },
                if overlays.onion_skin_enabled { 1.0 } else { 0.0 },
                if overlays.alpha_only_mask && mask_tex.is_some() { 1.0 } else { 0.0 },
            ],
        };
        let ubuf = self.ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&uni),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let m_tex = mask_tex.unwrap_or(&self.white_tex);
        let bg = self.ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.comp_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&bg_tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&fg_tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&m_tex.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: ubuf.as_entire_binding() },
            ],
        });
        self.draw_fullscreen(&self.comp_pipe, &bg, out_tex);
    }

    fn draw_fullscreen(&self, pipeline: &wgpu::RenderPipeline, bind_group: &wgpu::BindGroup, target: &wgpu::Texture) {
        let view = target.create_view(&Default::default());
        let mut encoder = self.ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.ctx.queue.submit(Some(encoder.finish()));
    }

    fn clear_texture(&self, target: &wgpu::Texture, rgba: [f64; 4]) {
        let view = target.create_view(&Default::default());
        let mut encoder = self.ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: rgba[0],
                            g: rgba[1],
                            b: rgba[2],
                            a: rgba[3],
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }
        self.ctx.queue.submit(Some(encoder.finish()));
    }
}

fn upload_lut3d(ctx: &RenderContext, lut: &Lut3D) -> wgpu::Texture {
    let sz = lut.size.max(2) as u32;
    let tex = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lumen-lut3d"),
        size: wgpu::Extent3d {
            width: sz,
            height: sz,
            depth_or_array_layers: sz,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut bytes = Vec::with_capacity(lut.data_rgba.len());
    for &f in &lut.data_rgba {
        bytes.push((f.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    ctx.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(sz * 4),
            rows_per_image: Some(sz),
        },
        wgpu::Extent3d {
            width: sz,
            height: sz,
            depth_or_array_layers: sz,
        },
    );
    tex
}

fn make_pipeline(
    device: &wgpu::Device,
    label: &str,
    wgsl: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    (pipe, bgl)
}

fn tex2d_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn tex3d_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D3,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
