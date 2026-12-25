pub mod compositor;
pub mod context;
pub mod mask_raster;
pub mod scopes;
pub mod shader_watch;
pub mod text_engine;
pub mod vector_engine;

pub use compositor::{Compositor, PreviewOverlays};
pub use context::RenderContext;
pub use mask_raster::rasterize_mask_stack;
pub use scopes::VideoScopes;
pub use shader_watch::CustomShaderWatcher;
pub use text_engine::TextEngine;
pub use vector_engine::rasterize_vector_shape;

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_media::{HardwareCaps, MediaDecoder};
    use lumen_model::{
        Clip, ClipContent, MaskLayer, MaskShape, PreviewScale, Project, RichTextClip, TimeUs, VectorShapeClip,
    };

    #[test]
    fn text_vector_and_mask_rasterize_non_empty() {
        let te = TextEngine::new();
        let text = RichTextClip::preset_editorial_mask_reveal("Lumen Studio");
        let rgba = te.render_text_clip(&text, TimeUs::from_millis(900), 640, 360);
        let non_zero = rgba.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(non_zero > 50, "expected rendered text pixels, got {non_zero}");

        let mut shape = VectorShapeClip::default();
        shape.trim_end = lumen_model::AnimProp::constant(75.0);
        let s_rgba = rasterize_vector_shape(&shape, TimeUs::ZERO, 400, 200);
        let s_nz = s_rgba.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(s_nz > 50, "expected vector arrow pixels, got {s_nz}");

        let mut stack = lumen_model::MaskStack::default();
        stack.layers.push(MaskLayer::new("Ellipse", MaskShape::default_ellipse()));
        let m_rgba = rasterize_mask_stack(&stack, &[], TimeUs::ZERO, 160, 120).unwrap();
        let center_idx = (60 * 160 + 80) * 4;
        assert!(m_rgba[center_idx] > 200);
        assert!(m_rgba[0] < 10);
    }

    #[test]
    fn headless_wgpu_compositor_renders_frame() {
        let Ok(ctx) = RenderContext::new_headless() else {
            eprintln!("skipping headless wgpu test: no adapter");
            return;
        };
        let mut comp = Compositor::new(ctx, None);
        let mut proj = Project::default();
        let tr_id = proj.active_timeline().tracks[2].id;
        let clip = Clip::new(
            tr_id,
            "Title",
            TimeUs::ZERO,
            TimeUs::from_secs_f64(4.0),
            ClipContent::Text(RichTextClip::preset_highlighter_sweep("FAST RUST NLE")),
        );
        proj.active_timeline_mut().add_clip(tr_id, clip);

        let dec = MediaDecoder::new(HardwareCaps::probe(), 32);
        let tl = proj.active_timeline().clone();
        let rgba = comp
            .render_frame_rgba(
                &proj,
                &tl,
                &dec,
                TimeUs::from_millis(700),
                320,
                180,
                PreviewScale::Half,
                &lumen_model::EvalContext::default(),
                &PreviewOverlays::default(),
            )
            .unwrap();
        assert_eq!(rgba.len(), 320 * 180 * 4);
        let bright = rgba.chunks_exact(4).filter(|p| p[0] > 180 && p[1] > 150).count();
        assert!(bright > 20, "expected bright highlighter pixels, got {bright}");
    }
}
