pub mod anim;
pub mod audio;
pub mod captions;
pub mod color;
pub mod effects;
pub mod history;
pub mod lut;
pub mod mask;
pub mod presets;
pub mod project;
pub mod text;
pub mod time;
pub mod timeline;
pub mod transition;

pub use anim::{AnimProp, EasingCurve, EvalContext, Keyframe, LoopMode, PropModifier};
pub use audio::{AudioBusConfig, AudioBusId, AudioEffectInstance, AudioEffectKind, AudioMixerConfig, EqBand, EqBandKind, FadeCurve, SidechainDucking};
pub use captions::{CaptionCue, CaptionStyle, CaptionTrackData, CaptionWord};
pub use color::{ColorGrade, ColorWheel, CurveChannel, CurvePoint, HslShift, HSL_BAND_NAMES};
pub use effects::{BlendMode, CardStyle, EffectInstance, EffectKind, Transform2D};
pub use history::UndoHistory;
pub use lut::Lut3D;
pub use mask::{BezierVertex, HandleMode, MaskBooleanOp, MaskLayer, MaskOverlayMode, MaskShape, MaskStack, MotionTrackData, PathKeyframe, TrackKeyframe, TrackMatteConfig, TrackMatteMode};
pub use presets::{PresetLibrary, PresetPayload, SavedPreset};
pub use project::{ExportCodec, ExportSettings, PreviewScale, Project};
pub use text::{AnimatorOrder, AnimatorUnit, FillLayer, GlowLayer, InlineSpan, PillBackground, RichTextClip, ShadowLayer, SpecialTextMode, StrokeCap, StrokeLayer, StrokePosition, TextAlign, TextAnimator, TextCase, TextOnPath, VectorShapeClip, VectorShapeKind};
pub use time::{ColorRgba, Fps, TimeUs};
pub use timeline::{Clip, ClipContent, MarkerKind, MediaAsset, MediaKind, TimeRemap, Timeline, TimelineMarker, Track, TrackKind};
pub use transition::{Transition, TransitionAlign, TransitionKind};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_spring_and_wiggle_evaluation() {
        let mut p = AnimProp::constant(0.0);
        p.set_keyframe(TimeUs::ZERO, 0.0, EasingCurve::EASE_OUT_EXPO);
        p.set_keyframe(TimeUs::from_millis(1000), 100.0, EasingCurve::Linear);
        assert!((p.eval(TimeUs::ZERO) - 0.0).abs() < 1e-3);
        assert!((p.eval(TimeUs::from_millis(1000)) - 100.0).abs() < 1e-3);
        assert!(p.eval(TimeUs::from_millis(250)) > 50.0, "ease-out-expo should jump fast");

        let mut sp = AnimProp::constant(0.0);
        sp.set_keyframe(TimeUs::ZERO, 0.0, EasingCurve::SNAPPY_SPRING);
        sp.set_keyframe(TimeUs::from_millis(1000), 1.0, EasingCurve::Linear);
        let mid = sp.eval(TimeUs::from_millis(220));
        assert!(mid > 0.7 && mid < 1.35, "spring mid-value out of range: {mid}");

        let mut wig = AnimProp::constant(10.0);
        wig.modifiers.push(PropModifier::Wiggle {
            frequency_hz: 3.0,
            amplitude: 5.0,
            octaves: 2,
            seed: 42,
        });
        let w1 = wig.eval(TimeUs::from_millis(100));
        let w2 = wig.eval(TimeUs::from_millis(450));
        assert!((w1 - w2).abs() > 1e-4);
        assert!((w1 - 10.0).abs() <= 5.01);
    }

    #[test]
    fn speed_ramp_integration() {
        let mut remap = TimeRemap::default();
        let mut curve = AnimProp::constant(2.0);
        curve.set_keyframe(TimeUs::ZERO, 1.0, EasingCurve::Linear);
        curve.set_keyframe(TimeUs::from_secs_f64(2.0), 3.0, EasingCurve::Linear);
        remap.speed_curve = Some(curve);
        // Integral of 1 + t from 0 to 2 is 2 + 2 = 4s
        let src = remap.timeline_to_source_time(TimeUs::from_secs_f64(2.0), TimeUs::ZERO, TimeUs::from_secs_f64(2.0));
        assert!((src.as_secs_f64() - 4.0).abs() < 0.08, "expected ~4.0s, got {}", src.as_secs_f64());
    }

    #[test]
    fn cube_lut_parse_and_sample() {
        let cube = "\
TITLE \"Test\"\n\
LUT_3D_SIZE 2\n\
0 0 0\n\
1 0 0\n\
0 1 0\n\
1 1 0\n\
0 0 1\n\
1 0 1\n\
0 1 1\n\
1 1 1\n";
        let lut = Lut3D::parse_cube(cube).unwrap();
        assert_eq!(lut.size, 2);
        let s = lut.sample([0.25, 0.5, 0.75]);
        assert!((s[0] - 0.25).abs() < 1e-4);
        assert!((s[1] - 0.5).abs() < 1e-4);
        assert!((s[2] - 0.75).abs() < 1e-4);
    }

    #[test]
    fn srt_vtt_roundtrip() {
        let srt = "1\n00:00:01,250 --> 00:00:03,500\nHello world from Lumen\n\n2\n00:00:04,000 --> 00:00:06,200\nSecond cue\n";
        let cues = CaptionTrackData::parse_srt(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].words.len(), 4);
        let exported_vtt = CaptionTrackData::export_vtt(&cues);
        let reparsed = CaptionTrackData::parse_vtt(&exported_vtt);
        assert_eq!(reparsed.len(), 2);
        assert_eq!(reparsed[1].text, "Second cue");
    }

    #[test]
    fn timeline_split_ripple_undo_and_json_roundtrip() {
        let mut proj = Project::default();
        let mut hist = UndoHistory::default();
        let tr_id = proj.active_timeline().tracks[0].id;
        let clip = Clip::new(
            tr_id,
            "Title",
            TimeUs::from_secs_f64(1.0),
            TimeUs::from_secs_f64(4.0),
            ClipContent::Text(RichTextClip::preset_editorial_mask_reveal("Hello")),
        );
        let cid = proj.active_timeline_mut().add_clip(tr_id, clip).unwrap();
        hist.push("Split", &proj);
        let right_id = proj.active_timeline_mut().split_clip(cid, TimeUs::from_secs_f64(2.5)).unwrap();
        assert_eq!(proj.active_timeline().tracks[0].clips.len(), 2);
        proj.active_timeline_mut().delete_clips(&[cid], true);
        let right = proj.active_timeline().find_clip(right_id).unwrap();
        assert_eq!(right.start, TimeUs::from_secs_f64(1.0));

        // Undo restores original unsplit clip.
        let (_, prev) = hist.undo(&proj).unwrap();
        assert_eq!(prev.active_timeline().tracks[0].clips.len(), 1);

        // Full JSON round-trip.
        let json = serde_json::to_string(&proj).unwrap();
        let decoded: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.active_timeline().tracks[0].clips.len(), 1);
    }

    #[test]
    fn odometer_and_typewriter_modes() {
        let odo = RichTextClip::preset_odometer_counter(0.0, 1000.0, "$", "");
        let mid = odo.display_text(TimeUs::from_millis(800));
        assert!(mid.starts_with('$'));
        let tw = RichTextClip::preset_typewriter("Lumen");
        let early = tw.display_text(TimeUs::from_millis(200));
        assert!(early.len() <= "Lumen▌".len() + 4);
    }

    #[test]
    fn timeline_stacking_and_track_reorder() {
        let mut tl = Timeline::default();
        let v1 = tl.tracks[0].id;
        let v2 = tl.tracks[1].id;
        let clip_a = Clip::new(
            v1,
            "Clip A",
            TimeUs::ZERO,
            TimeUs::from_secs_f64(2.0),
            ClipContent::SolidColor { color: ColorRgba::WHITE },
        );
        let a_id = tl.add_clip(v1, clip_a).unwrap();
        assert!(!tl.is_range_free(v1, TimeUs::from_secs_f64(0.5), TimeUs::from_secs_f64(1.0), None));
        assert!(tl.is_range_free(v1, TimeUs::from_secs_f64(2.0), TimeUs::from_secs_f64(1.0), None));

        // Move Clip A from V1 onto V2 at 1.0s.
        assert!(tl.move_clip_to_track(a_id, v2, TimeUs::from_secs_f64(1.0)));
        assert_eq!(tl.find_track(v1).unwrap().clips.len(), 0);
        assert_eq!(tl.find_track(v2).unwrap().clips.len(), 1);
        assert_eq!(tl.find_clip(a_id).unwrap().start, TimeUs::from_secs_f64(1.0));

        // Reorder V1 and V2.
        assert!(tl.move_track(v1, 1));
        assert_eq!(tl.tracks[1].id, v1);

        // Auto-stacking finds a free track instead of overlapping.
        let free1 = tl.find_free_track_or_create(TrackKind::Video, TimeUs::from_secs_f64(1.0), TimeUs::from_secs_f64(1.0));
        assert_ne!(free1, v2);

        // Duplicating Clip A creates a copy on a free stacked track.
        let dup_id = tl.duplicate_clip(a_id).unwrap();
        assert_ne!(dup_id, a_id);
        assert_ne!(tl.find_clip(dup_id).unwrap().track_id, v2);
    }
}
