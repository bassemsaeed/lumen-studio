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
        let f0 = te.render_text_clip(&text, TimeUs::from_millis(0), 640, 360, 1920);
        let f1 = te.render_text_clip(&text, TimeUs::from_millis(300), 640, 360, 1920);
        let f2 = te.render_text_clip(&text, TimeUs::from_millis(1000), 640, 360, 1920);
        let nz0 = f0.chunks_exact(4).filter(|p| p[3] > 20).count();
        let nz1 = f1.chunks_exact(4).filter(|p| p[3] > 20).count();
        let nz2 = f2.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(nz2 > 50, "expected settled text pixels, got {nz2}");
        assert!(nz1 > nz0, "expected mid-animation ({nz1}) > t=0 ({nz0})");
        assert!(f1 != f2, "expected mid-animation frame to differ from settled frame");

        // Verify double-X kerning bug is fixed: centered text spans compactly inside middle half of frame.
        let mut min_x = 640usize;
        let mut max_x = 0usize;
        for y in 0..360usize {
            for x in 0..640usize {
                if f2[(y * 640 + x) * 4 + 3] > 40 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        assert!(min_x > 80 && max_x < 560, "text should be centered without clipping: [{min_x}, {max_x}]");

        let mut shape = VectorShapeClip::default();
        shape.trim_end = lumen_model::AnimProp::constant(75.0);
        let s_rgba = rasterize_vector_shape(&shape, TimeUs::ZERO, 400, 200, 1920);
        let s_nz = s_rgba.chunks_exact(4).filter(|p| p[3] > 20).count();
        assert!(s_nz > 20, "expected vector arrow pixels, got {s_nz}");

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
