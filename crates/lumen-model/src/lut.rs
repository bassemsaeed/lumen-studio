use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LutError {
    #[error("I/O error reading LUT: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid .cube LUT: {0}")]
    Invalid(String),
}

/// Parsed 3D `.cube` Lookup Table with RGB float triplets ordered with R varying fastest.
#[derive(Debug, Clone)]
pub struct Lut3D {
    pub title: String,
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    /// Flat RGBA floats (size * size * size * 4) ready for GPU `Rgba32Float` 3D texture upload.
    pub data_rgba: Vec<f32>,
}

impl Lut3D {
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, LutError> {
        let text = std::fs::read_to_string(path)?;
        Self::parse_cube(&text)
    }

    pub fn parse_cube(text: &str) -> Result<Self, LutError> {
        let mut title = String::from("Untitled LUT");
        let mut size: Option<usize> = None;
        let mut domain_min = [0.0_f32; 3];
        let mut domain_max = [1.0_f32; 3];
        let mut data_rgba = Vec::new();

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("TITLE") {
                title = rest.trim().trim_matches('"').to_string();
                continue;
            }
            if let Some(rest) = line.strip_prefix("LUT_3D_SIZE") {
                let n: usize = rest
                    .trim()
                    .parse()
                    .map_err(|_| LutError::Invalid(format!("bad LUT_3D_SIZE: {rest}")))?;
                if !(2..=129).contains(&n) {
                    return Err(LutError::Invalid(format!("LUT_3D_SIZE out of range: {n}")));
                }
                size = Some(n);
                data_rgba.reserve(n * n * n * 4);
                continue;
            }
            if let Some(rest) = line.strip_prefix("DOMAIN_MIN") {
                domain_min = parse_vec3(rest)?;
                continue;
            }
            if let Some(rest) = line.strip_prefix("DOMAIN_MAX") {
                domain_max = parse_vec3(rest)?;
                continue;
            }
            if line.starts_with("LUT_1D_SIZE") || line.starts_with("LUT_3D_INPUT_RANGE") {
                continue;
            }
            let vals: Vec<&str> = line.split_whitespace().collect();
            if vals.len() == 3 {
                let r: f32 = vals[0].parse().map_err(|_| LutError::Invalid(format!("bad float: {line}")))?;
                let g: f32 = vals[1].parse().map_err(|_| LutError::Invalid(format!("bad float: {line}")))?;
                let b: f32 = vals[2].parse().map_err(|_| LutError::Invalid(format!("bad float: {line}")))?;
                data_rgba.extend_from_slice(&[r, g, b, 1.0]);
            }
        }

        let size = size.ok_or_else(|| LutError::Invalid("missing LUT_3D_SIZE".to_string()))?;
        let expected = size * size * size * 4;
        if data_rgba.len() != expected {
            return Err(LutError::Invalid(format!(
                "expected {} entries ({}^3), got {}",
                size * size * size,
                size,
                data_rgba.len() / 4
            )));
        }

        Ok(Self {
            title,
            size,
            domain_min,
            domain_max,
            data_rgba,
        })
    }

    pub fn identity(size: usize) -> Self {
        let mut data_rgba = Vec::with_capacity(size * size * size * 4);
        let denom = (size - 1).max(1) as f32;
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    data_rgba.push(r as f32 / denom);
                    data_rgba.push(g as f32 / denom);
                    data_rgba.push(b as f32 / denom);
                    data_rgba.push(1.0);
                }
            }
        }
        Self {
            title: "Identity".to_string(),
            size,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            data_rgba,
        }
    }

    /// CPU trilinear sample for verification and previews.
    pub fn sample(&self, rgb: [f32; 3]) -> [f32; 3] {
        let max_idx = (self.size - 1) as f32;
        let norm = |v: f32, idx: usize| -> f32 {
            let span = (self.domain_max[idx] - self.domain_min[idx]).max(1e-5);
            ((v - self.domain_min[idx]) / span).clamp(0.0, 1.0) * max_idx
        };
        let rx = norm(rgb[0], 0);
        let gx = norm(rgb[1], 1);
        let bx = norm(rgb[2], 2);

        let r0 = rx.floor() as usize;
        let g0 = gx.floor() as usize;
        let b0 = bx.floor() as usize;
        let r1 = (r0 + 1).min(self.size - 1);
        let g1 = (g0 + 1).min(self.size - 1);
        let b1 = (b0 + 1).min(self.size - 1);
        let rf = rx - r0 as f32;
        let gf = gx - g0 as f32;
        let bf = bx - b0 as f32;

        let fetch = |r: usize, g: usize, b: usize| -> [f32; 3] {
            let i = ((b * self.size + g) * self.size + r) * 4;
            [self.data_rgba[i], self.data_rgba[i + 1], self.data_rgba[i + 2]]
        };
        let lerp3 = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
        };

        let c000 = fetch(r0, g0, b0);
        let c100 = fetch(r1, g0, b0);
        let c010 = fetch(r0, g1, b0);
        let c110 = fetch(r1, g1, b0);
        let c001 = fetch(r0, g0, b1);
        let c101 = fetch(r1, g0, b1);
        let c011 = fetch(r0, g1, b1);
        let c111 = fetch(r1, g1, b1);

        let c00 = lerp3(c000, c100, rf);
        let c10 = lerp3(c010, c110, rf);
        let c01 = lerp3(c001, c101, rf);
        let c11 = lerp3(c011, c111, rf);
        let c0 = lerp3(c00, c10, gf);
        let c1 = lerp3(c01, c11, gf);
        lerp3(c0, c1, bf)
    }
}

fn parse_vec3(s: &str) -> Result<[f32; 3], LutError> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(LutError::Invalid(format!("expected 3 floats: {s}")));
    }
    Ok([
        parts[0].parse().map_err(|_| LutError::Invalid(format!("bad float: {s}")))?,
        parts[1].parse().map_err(|_| LutError::Invalid(format!("bad float: {s}")))?,
        parts[2].parse().map_err(|_| LutError::Invalid(format!("bad float: {s}")))?,
    ])
}
