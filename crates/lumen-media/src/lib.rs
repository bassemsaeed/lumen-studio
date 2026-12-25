pub mod cache;
pub mod decoder;
pub mod exporter;
pub mod probe;
pub mod proxy;
pub mod tracker;
pub mod vaapi;

pub use cache::{FrameCache, FrameCacheKey};
pub use decoder::MediaDecoder;
pub use exporter::{export_still_image, ExportSession};
pub use probe::{load_still_rgba, probe_asset, DecodedFrame};
pub use proxy::generate_proxy;
pub use tracker::{track_point_klt, track_sequence, GrayImage};
pub use vaapi::HardwareCaps;

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_model::{PreviewScale, TimeUs};
    use std::process::Command;

    #[test]
    fn klt_tracker_follows_moving_square() {
        let w = 160usize;
        let h = 120usize;
        let make_frame = |cx: i32, cy: i32| -> GrayImage {
            let mut data = vec![0.1_f32; w * h];
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    if (x - cx).abs() <= 10 && (y - cy).abs() <= 10 {
                        data[y as usize * w + x as usize] = 0.95;
                    }
                }
            }
            GrayImage { width: w, height: h, data }
        };
        let seq = vec![
            (TimeUs::from_millis(0), make_frame(60, 60)),
            (TimeUs::from_millis(33), make_frame(64, 62)),
            (TimeUs::from_millis(66), make_frame(68, 64)),
        ];
        let track = track_sequence("Square", [60.0 / w as f32, 60.0 / h as f32], 14, &seq);
        let last = track.keyframes.last().unwrap();
        let dx_px = (last.pos[0] - 60.0 / w as f32) * w as f32;
        let dy_px = (last.pos[1] - 60.0 / h as f32) * h as f32;
        assert!(dx_px > 5.0 && dx_px < 11.0, "expected dx ~8, got {dx_px}");
        assert!(dy_px > 1.5 && dy_px < 6.5, "expected dy ~4, got {dy_px}");
    }

    #[test]
    fn ffmpeg_probe_decode_and_cache() {
        let caps = HardwareCaps::probe();
        if !caps.ffmpeg_available {
            return;
        }
        let tmp = std::env::temp_dir().join("lumen_media_test.mp4");
        let status = Command::new("ffmpeg")
            .args([
                "-y", "-v", "error",
                "-f", "lavfi", "-i", "testsrc=duration=1:size=320x180:rate=15",
                "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
                "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac",
            ])
            .arg(&tmp)
            .status()
            .unwrap();
        assert!(status.success());

        let asset = probe_asset(&tmp).unwrap();
        assert_eq!(asset.width, 320);
        assert_eq!(asset.height, 180);
        assert!(asset.has_audio);

        let dec = MediaDecoder::new(caps, 32);
        let f = dec.get_frame(&asset, TimeUs::from_millis(200), PreviewScale::Full).unwrap();
        assert_eq!(f.width, 320);
        assert_eq!(f.height, 180);
        assert_eq!(dec.cache.len(), 1);
        let audio = dec.decode_audio_48k(&tmp).unwrap();
        assert!(audio.frames() > 40_000);
        let _ = std::fs::remove_file(&tmp);
    }
}
