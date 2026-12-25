use crate::anim::AnimProp;
use crate::time::{ColorRgba, TimeUs};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextCase {
    #[default]
    Normal,
    AllCaps,
    SmallCaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AnimatorUnit {
    #[default]
    Character,
    Word,
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AnimatorOrder {
    #[default]
    Forward,
    Reverse,
    CenterOut,
    RandomSeeded(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum StrokePosition {
    Outer,
    Inner,
    Center,
}

/// Inline style override covering a byte range of the text string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InlineSpan {
    pub byte_start: usize,
    pub byte_end: usize,
    pub color: Option<ColorRgba>,
    pub font_weight: Option<u16>,
    pub italic: Option<bool>,
    pub size_scale: Option<f32>,
    pub highlight_bg: Option<ColorRgba>,
    pub underline: bool,
}

/// Stackable fill layer for rich typography.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FillLayer {
    Solid {
        color: ColorRgba,
        opacity: f32,
    },
    LinearGradient {
        start: ColorRgba,
        end: ColorRgba,
        angle_deg: f32,
        opacity: f32,
    },
    RadialGradient {
        inner: ColorRgba,
        outer: ColorRgba,
        center: [f32; 2],
        opacity: f32,
    },
    ClippedMedia {
        asset_id: Option<Uuid>,
        source_track_id: Option<Uuid>,
        opacity: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrokeLayer {
    pub enabled: bool,
    pub color: ColorRgba,
    pub width: f32,
    pub position: StrokePosition,
    pub opacity: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadowLayer {
    pub enabled: bool,
    pub color: ColorRgba,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub hard: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlowLayer {
    pub enabled: bool,
    pub color: ColorRgba,
    pub radius: f32,
    pub intensity: f32,
}

/// Auto-sizing pill or highlighter sweep background hugging text bounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PillBackground {
    pub enabled: bool,
    pub color: ColorRgba,
    pub border_color: ColorRgba,
    pub border_width: f32,
    pub padding_x: AnimProp,
    pub padding_y: AnimProp,
    pub corner_radius: AnimProp,
    /// 0..=1 animated horizontal sweep (for Highlighter Pen Sweep).
    pub sweep_progress: AnimProp,
    pub highlighter_mode: bool,
}

impl Default for PillBackground {
    fn default() -> Self {
        Self {
            enabled: false,
            color: ColorRgba::from_u8(20, 24, 34, 220),
            border_color: ColorRgba::from_u8(255, 255, 255, 36),
            border_width: 0.0,
            padding_x: AnimProp::constant(24.0),
            padding_y: AnimProp::constant(12.0),
            corner_radius: AnimProp::constant(14.0),
            sweep_progress: AnimProp::constant(1.0),
            highlighter_mode: false,
        }
    }
}

/// Optional cubic Bezier curve that text flows along.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextOnPath {
    pub enabled: bool,
    /// Control points `[start, c1, c2, end]` in normalized local coords around text origin.
    pub points: [[f32; 2]; 4],
    pub offset_pct: AnimProp,
    pub perpendicular_offset: f32,
    pub align_to_tangent: bool,
}

impl Default for TextOnPath {
    fn default() -> Self {
        Self {
            enabled: false,
            points: [[-360.0, 40.0], [-140.0, -80.0], [140.0, -80.0], [360.0, 40.0]],
            offset_pct: AnimProp::constant(0.0),
            perpendicular_offset: 0.0,
            align_to_tangent: true,
        }
    }
}

/// Per-character / per-word / per-line composable animator (non-slop motion text engine).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextAnimator {
    pub id: Uuid,
    pub name: String,
    pub enabled: bool,
    pub unit: AnimatorUnit,
    pub order: AnimatorOrder,
    pub start_pct: AnimProp,
    pub end_pct: AnimProp,
    pub offset_pct: AnimProp,
    pub stagger_ms: f32,
    pub ease: crate::anim::EasingCurve,
    // Deltas applied at weight=1.0 (resting state is 0/1).
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation_deg: f32,
    pub skew_deg: f32,
    pub opacity: f32,
    pub tracking_delta: f32,
    pub blur: f32,
    pub color_tint: Option<ColorRgba>,
    /// Clip each unit against its own line/mask box (for Editorial Mask Reveal).
    pub clip_to_line_box: bool,
    pub velocity_motion_blur: bool,
}

impl Default for TextAnimator {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "Animator".to_string(),
            enabled: true,
            unit: AnimatorUnit::Character,
            order: AnimatorOrder::Forward,
            start_pct: AnimProp::constant(0.0),
            end_pct: AnimProp::constant(100.0),
            offset_pct: AnimProp::constant(0.0),
            stagger_ms: 40.0,
            ease: crate::anim::EasingCurve::EASE_OUT_EXPO,
            offset_x: 0.0,
            offset_y: 40.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            skew_deg: 0.0,
            opacity: 0.0,
            tracking_delta: 0.0,
            blur: 0.0,
            color_tint: None,
            clip_to_line_box: false,
            velocity_motion_blur: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum SpecialTextMode {
    #[default]
    Normal,
    OdometerCounter {
        start: f64,
        end: f64,
        prefix: String,
        suffix: String,
        decimals: u8,
        thousands_sep: bool,
        progress: AnimProp,
    },
    Typewriter {
        cursor: String,
        blink_hz: f32,
        jitter_seed: u64,
        jitter_amount: f32,
        progress: AnimProp,
    },
    AutoCallout {
        accent_color: ColorRgba,
        bar_width: f32,
        dot_radius: f32,
        reveal_progress: AnimProp,
    },
}

/// Complete rich typography and motion-text clip payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RichTextClip {
    pub text: String,
    pub font_family: String,
    /// Variable font weight (100..=900).
    pub font_weight: u16,
    pub italic: bool,
    pub font_size: f32,
    pub tracking: f32,
    pub kerning: f32,
    pub leading: f32,
    pub baseline_shift: f32,
    pub text_case: TextCase,
    pub align: TextAlign,
    pub max_width: Option<f32>,
    pub spans: Vec<InlineSpan>,
    pub fills: Vec<FillLayer>,
    pub strokes: Vec<StrokeLayer>,
    pub shadows: Vec<ShadowLayer>,
    pub glows: Vec<GlowLayer>,
    pub pill: PillBackground,
    pub text_on_path: TextOnPath,
    pub animators: Vec<TextAnimator>,
    pub special_mode: SpecialTextMode,
    pub preset_tag: Option<String>,
}

impl Default for RichTextClip {
    fn default() -> Self {
        Self {
            text: "Your Title Here".to_string(),
            font_family: "sans-serif".to_string(),
            font_weight: 700,
            italic: false,
            font_size: 84.0,
            tracking: 0.0,
            kerning: 0.0,
            leading: 1.15,
            baseline_shift: 0.0,
            text_case: TextCase::Normal,
            align: TextAlign::Center,
            max_width: None,
            spans: Vec::new(),
            fills: vec![FillLayer::Solid {
                color: ColorRgba::WHITE,
                opacity: 1.0,
            }],
            strokes: Vec::new(),
            shadows: vec![ShadowLayer {
                enabled: true,
                color: ColorRgba::new(0.0, 0.0, 0.0, 0.45),
                offset_x: 0.0,
                offset_y: 6.0,
                blur: 18.0,
                hard: false,
            }],
            glows: Vec::new(),
            pill: PillBackground::default(),
            text_on_path: TextOnPath::default(),
            animators: Vec::new(),
            special_mode: SpecialTextMode::Normal,
            preset_tag: None,
        }
    }
}

impl RichTextClip {
    /// Apply text case transform for rendering.
    pub fn display_text(&self, local_time: TimeUs) -> String {
        let base = match &self.special_mode {
            SpecialTextMode::OdometerCounter {
                start,
                end,
                prefix,
                suffix,
                decimals,
                thousands_sep,
                progress,
            } => {
                let p = progress.eval(local_time).clamp(0.0, 1.0) as f64;
                let v = start + (end - start) * p;
                let formatted = format_number(v, *decimals, *thousands_sep);
                format!("{prefix}{formatted}{suffix}")
            }
            SpecialTextMode::Typewriter {
                cursor,
                blink_hz,
                jitter_seed,
                jitter_amount,
                progress,
            } => {
                let p = progress.eval(local_time).clamp(0.0, 1.0);
                let chars: Vec<char> = self.text.chars().collect();
                let n = chars.len();
                let jitter = if *jitter_amount > 0.0 {
                    crate::anim::smooth_noise_1d(p * 12.0, *jitter_seed) * jitter_amount * 0.08
                } else {
                    0.0
                };
                let count = (((p + jitter).clamp(0.0, 1.0)) * n as f32).round() as usize;
                let mut s: String = chars.into_iter().take(count.min(n)).collect();
                let phase = (local_time.as_secs_f64() * (*blink_hz as f64).max(0.5)).fract();
                if phase < 0.55 && !cursor.is_empty() {
                    s.push_str(cursor);
                }
                s
            }
            _ => self.text.clone(),
        };

        match self.text_case {
            TextCase::Normal => base,
            TextCase::AllCaps => base.to_uppercase(),
            TextCase::SmallCaps => base.to_uppercase(),
        }
    }

    // ---- Built-in Editable Creative Presets (zero black boxes!) ----

    pub fn preset_editorial_mask_reveal(text: &str) -> Self {
        let mut t = Self::default();
        t.text = text.to_string();
        t.font_size = 76.0;
        t.font_weight = 700;
        t.tracking = -1.5;
        t.preset_tag = Some("Editorial Mask Reveal".to_string());
        let mut prog = AnimProp::constant(0.0);
        prog.set_keyframe(TimeUs::ZERO, 0.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        prog.set_keyframe(TimeUs::from_millis(850), 100.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        t.animators.push(TextAnimator {
            name: "Editorial Rise".to_string(),
            unit: AnimatorUnit::Line,
            order: AnimatorOrder::Forward,
            start_pct: AnimProp::constant(0.0),
            end_pct: prog,
            stagger_ms: 90.0,
            ease: crate::anim::EasingCurve::EASE_OUT_EXPO,
            offset_y: 85.0,
            opacity: 0.0,
            clip_to_line_box: true,
            velocity_motion_blur: true,
            ..Default::default()
        });
        t
    }

    pub fn preset_kinetic_word_punch(text: &str) -> Self {
        let mut t = Self::default();
        t.text = text.to_string();
        t.font_size = 92.0;
        t.font_weight = 900;
        t.text_case = TextCase::AllCaps;
        t.tracking = 2.0;
        t.preset_tag = Some("Kinetic Word-Punch".to_string());
        t.fills = vec![FillLayer::LinearGradient {
            start: ColorRgba::WHITE,
            end: ColorRgba::from_u8(215, 228, 255, 255),
            angle_deg: 180.0,
            opacity: 1.0,
        }];
        let mut prog = AnimProp::constant(0.0);
        prog.set_keyframe(TimeUs::ZERO, 0.0, crate::anim::EasingCurve::SNAPPY_SPRING);
        prog.set_keyframe(TimeUs::from_millis(700), 100.0, crate::anim::EasingCurve::SNAPPY_SPRING);
        t.animators.push(TextAnimator {
            name: "Word Punch".to_string(),
            unit: AnimatorUnit::Word,
            order: AnimatorOrder::Forward,
            start_pct: AnimProp::constant(0.0),
            end_pct: prog,
            stagger_ms: 85.0,
            ease: crate::anim::EasingCurve::SNAPPY_SPRING,
            scale_x: 1.42,
            scale_y: 1.42,
            tracking_delta: 14.0,
            opacity: 0.0,
            blur: 5.0,
            velocity_motion_blur: true,
            ..Default::default()
        });
        t
    }

    pub fn preset_highlighter_sweep(text: &str) -> Self {
        let mut t = Self::default();
        t.text = text.to_string();
        t.font_size = 68.0;
        t.font_weight = 800;
        t.preset_tag = Some("Highlighter Pen Sweep".to_string());
        t.fills = vec![FillLayer::Solid {
            color: ColorRgba::from_u8(16, 18, 22, 255),
            opacity: 1.0,
        }];
        t.shadows.clear();
        let mut sweep = AnimProp::constant(0.0);
        sweep.set_keyframe(TimeUs::ZERO, 0.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        sweep.set_keyframe(TimeUs::from_millis(650), 1.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        t.pill = PillBackground {
            enabled: true,
            color: ColorRgba::from_u8(250, 204, 21, 245),
            border_color: ColorRgba::TRANSPARENT,
            border_width: 0.0,
            padding_x: AnimProp::constant(22.0),
            padding_y: AnimProp::constant(10.0),
            corner_radius: AnimProp::constant(8.0),
            sweep_progress: sweep,
            highlighter_mode: true,
        };
        t
    }

    pub fn preset_odometer_counter(start: f64, end: f64, prefix: &str, suffix: &str) -> Self {
        let mut t = Self::default();
        t.text = format!("{prefix}{end}{suffix}");
        t.font_size = 110.0;
        t.font_weight = 800;
        t.tracking = -2.0;
        t.preset_tag = Some("Odometer Counter".to_string());
        let mut prog = AnimProp::constant(0.0);
        prog.set_keyframe(TimeUs::ZERO, 0.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        prog.set_keyframe(TimeUs::from_millis(1600), 1.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        t.special_mode = SpecialTextMode::OdometerCounter {
            start,
            end,
            prefix: prefix.to_string(),
            suffix: suffix.to_string(),
            decimals: 0,
            thousands_sep: true,
            progress: prog,
        };
        t.glows.push(GlowLayer {
            enabled: true,
            color: ColorRgba::ACCENT_BLUE,
            radius: 18.0,
            intensity: 0.25,
        });
        t
    }

    pub fn preset_typewriter(text: &str) -> Self {
        let mut t = Self::default();
        t.text = text.to_string();
        t.font_family = "monospace".to_string();
        t.font_size = 56.0;
        t.font_weight = 600;
        t.align = TextAlign::Left;
        t.preset_tag = Some("Typewriter".to_string());
        let mut prog = AnimProp::constant(0.0);
        prog.set_keyframe(TimeUs::ZERO, 0.0, crate::anim::EasingCurve::Linear);
        prog.set_keyframe(TimeUs::from_millis(1800), 1.0, crate::anim::EasingCurve::Linear);
        t.special_mode = SpecialTextMode::Typewriter {
            cursor: "▌".to_string(),
            blink_hz: 2.0,
            jitter_seed: 42,
            jitter_amount: 0.35,
            progress: prog,
        };
        t
    }

    pub fn preset_lower_third_callout(text: &str) -> Self {
        let mut t = Self::default();
        t.text = text.to_string();
        t.font_size = 44.0;
        t.font_weight = 700;
        t.align = TextAlign::Left;
        t.preset_tag = Some("Auto-Sizing Lower-Third".to_string());
        t.pill = PillBackground {
            enabled: true,
            color: ColorRgba::from_u8(18, 22, 30, 232),
            border_color: ColorRgba::from_u8(59, 130, 246, 200),
            border_width: 2.0,
            padding_x: AnimProp::constant(28.0),
            padding_y: AnimProp::constant(14.0),
            corner_radius: AnimProp::constant(12.0),
            sweep_progress: AnimProp::constant(1.0),
            highlighter_mode: false,
        };
        let mut reveal = AnimProp::constant(0.0);
        reveal.set_keyframe(TimeUs::ZERO, 0.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        reveal.set_keyframe(TimeUs::from_millis(600), 1.0, crate::anim::EasingCurve::EASE_OUT_EXPO);
        t.special_mode = SpecialTextMode::AutoCallout {
            accent_color: ColorRgba::ACCENT_BLUE,
            bar_width: 5.0,
            dot_radius: 6.0,
            reveal_progress: reveal,
        };
        t
    }

    pub fn builtin_presets() -> Vec<(&'static str, RichTextClip)> {
        vec![
            ("Editorial Mask Reveal", Self::preset_editorial_mask_reveal("Editorial Motion\nMade Effortless")),
            ("Kinetic Word-Punch", Self::preset_kinetic_word_punch("MAKE IT HIT HARD")),
            ("Highlighter Pen Sweep", Self::preset_highlighter_sweep("Key Takeaway")),
            ("Odometer Counter", Self::preset_odometer_counter(0.0, 1_250_000.0, "", " views")),
            ("Typewriter", Self::preset_typewriter("const speed = \"blazing\";")),
            ("Auto-Sizing Lower-Third", Self::preset_lower_third_callout("Alex Rivera — Creator")),
        ]
    }
}

fn format_number(value: f64, decimals: u8, thousands: bool) -> String {
    let raw = format!("{value:.prec$}", prec = decimals as usize);
    if !thousands {
        return raw;
    }
    let (neg, body) = if let Some(rest) = raw.strip_prefix('-') {
        ("-", rest)
    } else {
        ("", raw.as_str())
    };
    let mut parts = body.splitn(2, '.');
    let int_part = parts.next().unwrap_or("");
    let frac = parts.next();
    let mut out = String::new();
    for (i, ch) in int_part.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let int_fmt: String = out.chars().rev().collect();
    if let Some(f) = frac {
        format!("{neg}{int_fmt}.{f}")
    } else {
        format!("{neg}{int_fmt}")
    }
}

/// Vector shape kinds supporting animated Trim Paths draw-on animations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VectorShapeKind {
    Rectangle {
        width: f32,
        height: f32,
        corner_radius: f32,
    },
    Ellipse {
        rx: f32,
        ry: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Arrow {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        head_size: f32,
    },
    Polygon {
        radius: f32,
        sides: u8,
    },
    Star {
        outer_radius: f32,
        inner_radius: f32,
        points: u8,
    },
    BezierPath {
        vertices: Vec<crate::mask::BezierVertex>,
        closed: bool,
    },
    SvgPath {
        d: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StrokeCap {
    Butt,
    #[default]
    Round,
    Square,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VectorShapeClip {
    pub kind: VectorShapeKind,
    pub fill_enabled: bool,
    pub fill_color: ColorRgba,
    pub stroke_enabled: bool,
    pub stroke_color: ColorRgba,
    pub stroke_width: AnimProp,
    pub stroke_cap: StrokeCap,
    pub dash_pattern: Vec<f32>,
    /// Trim Paths (0..=100%) for animated draw-on arrows, underlines, circles, and map routes.
    pub trim_start: AnimProp,
    pub trim_end: AnimProp,
    pub trim_offset: AnimProp,
}

impl Default for VectorShapeClip {
    fn default() -> Self {
        Self {
            kind: VectorShapeKind::Arrow {
                x1: -180.0,
                y1: 0.0,
                x2: 180.0,
                y2: 0.0,
                head_size: 32.0,
            },
            fill_enabled: false,
            fill_color: ColorRgba::ACCENT_BLUE,
            stroke_enabled: true,
            stroke_color: ColorRgba::GOLD,
            stroke_width: AnimProp::constant(10.0),
            stroke_cap: StrokeCap::Round,
            dash_pattern: Vec::new(),
            trim_start: AnimProp::constant(0.0),
            trim_end: AnimProp::constant(100.0),
            trim_offset: AnimProp::constant(0.0),
        }
    }
}
