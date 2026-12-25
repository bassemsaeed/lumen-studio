use crate::time::{ColorRgba, TimeUs};
use serde::{Deserialize, Serialize};

/// Timed word inside a caption cue for word-level active-word highlighting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionWord {
    pub text: String,
    pub start: TimeUs,
    pub end: TimeUs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionCue {
    pub start: TimeUs,
    pub end: TimeUs,
    pub text: String,
    pub words: Vec<CaptionWord>,
}

impl CaptionCue {
    /// Populate evenly spaced word timestamps if none were provided.
    pub fn auto_time_words(start: TimeUs, end: TimeUs, text: &str) -> Vec<CaptionWord> {
        let toks: Vec<&str> = text.split_whitespace().collect();
        if toks.is_empty() {
            return Vec::new();
        }
        let dur = (end.0 - start.0).max(1);
        let step = dur / toks.len() as i64;
        toks.iter()
            .enumerate()
            .map(|(i, w)| CaptionWord {
                text: (*w).to_string(),
                start: TimeUs(start.0 + step * i as i64),
                end: TimeUs(if i + 1 == toks.len() { end.0 } else { start.0 + step * (i + 1) as i64 }),
            })
            .collect()
    }
}

/// Global caption styling synced across all caption cues.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaptionStyle {
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: u16,
    pub text_color: ColorRgba,
    pub active_word_color: ColorRgba,
    pub active_word_scale: f32,
    pub active_word_glow: bool,
    pub active_pill_bg: Option<ColorRgba>,
    pub outline_color: ColorRgba,
    pub outline_width: f32,
    pub y_position_pct: f32,
    pub pill_bg: Option<ColorRgba>,
}

impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            font_family: "sans-serif".to_string(),
            font_size: 52.0,
            font_weight: 800,
            text_color: ColorRgba::WHITE,
            active_word_color: ColorRgba::from_u8(250, 204, 21, 255),
            active_word_scale: 1.08,
            active_word_glow: true,
            active_pill_bg: Some(ColorRgba::from_u8(59, 130, 246, 220)),
            outline_color: ColorRgba::from_u8(0, 0, 0, 235),
            outline_width: 4.0,
            y_position_pct: 0.84,
            pill_bg: Some(ColorRgba::from_u8(12, 14, 18, 180)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CaptionTrackData {
    pub cues: Vec<CaptionCue>,
    pub style: CaptionStyle,
}

impl CaptionTrackData {
    pub fn cue_at(&self, t: TimeUs) -> Option<&CaptionCue> {
        self.cues.iter().find(|c| t >= c.start && t <= c.end)
    }

    pub fn parse_srt(input: &str) -> Vec<CaptionCue> {
        let normalized = input.replace("\r\n", "\n");
        let mut cues = Vec::new();
        for block in normalized.split("\n\n") {
            let lines: Vec<&str> = block.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
            if lines.is_empty() {
                continue;
            }
            let time_idx = if lines[0].contains("-->") {
                0
            } else if lines.len() > 1 && lines[1].contains("-->") {
                1
            } else {
                continue;
            };
            if let Some((start, end)) = parse_time_range(lines[time_idx]) {
                let text = lines[time_idx + 1..].join("\n");
                let words = CaptionCue::auto_time_words(start, end, &text);
                cues.push(CaptionCue { start, end, text, words });
            }
        }
        cues
    }

    pub fn export_srt(cues: &[CaptionCue]) -> String {
        let mut out = String::new();
        for (i, c) in cues.iter().enumerate() {
            out.push_str(&format!("{}\n{} --> {}\n{}\n\n", i + 1, c.start.format_srt(), c.end.format_srt(), c.text));
        }
        out
    }

    pub fn parse_vtt(input: &str) -> Vec<CaptionCue> {
        let normalized = input.replace("\r\n", "\n");
        let body = normalized
            .strip_prefix("WEBVTT")
            .unwrap_or(&normalized);
        Self::parse_srt(body)
    }

    pub fn export_vtt(cues: &[CaptionCue]) -> String {
        let mut out = String::from("WEBVTT\n\n");
        for c in cues {
            out.push_str(&format!("{} --> {}\n{}\n\n", c.start.format_vtt(), c.end.format_vtt(), c.text));
        }
        out
    }
}

fn parse_time_range(line: &str) -> Option<(TimeUs, TimeUs)> {
    let mut parts = line.split("-->");
    let a = parse_timestamp(parts.next()?.trim())?;
    let b_raw = parts.next()?.trim().split_whitespace().next()?;
    let b = parse_timestamp(b_raw)?;
    Some((a, b))
}

fn parse_timestamp(s: &str) -> Option<TimeUs> {
    let normalized = s.replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    let (h, m, sec_ms): (i64, i64, &str) = match parts.len() {
        3 => (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2]),
        2 => (0, parts[0].parse().ok()?, parts[1]),
        _ => return None,
    };
    let mut sm = sec_ms.split('.');
    let sec: i64 = sm.next()?.parse().ok()?;
    let ms_str = sm.next().unwrap_or("0");
    let ms_padded = format!("{ms_str:0<3}");
    let ms: i64 = ms_padded[..3].parse().ok()?;
    let total_ms = ((h * 60 + m) * 60 + sec) * 1000 + ms;
    Some(TimeUs::from_millis(total_ms))
}
