pub mod analysis;
pub mod dsp;
pub mod engine;
pub mod metering;
pub mod mixer;

pub use analysis::{detect_beats, detect_silences, extract_envelope, WaveformMipmap};
pub use dsp::{db_to_lin, lin_to_db, process_fx_chain, Biquad, DspNode, SAMPLE_RATE};
pub use engine::AudioEngine;
pub use metering::LoudnessMeter;
pub use mixer::{default_mixer, AudioMixer, DecodedAudio, MixerMetersSnapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_model::{AudioBusId, AudioEffectKind, Clip, ClipContent, MediaAsset, MediaKind, Project, TimeUs};
    use parking_lot::RwLock;
    use std::collections::HashMap;
    use std::sync::Arc;
    use uuid::Uuid;

    fn sine_stereo(freq: f32, amp: f32, secs: f32, sr: u32) -> Vec<f32> {
        let frames = (secs * sr as f32) as usize;
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = (2.0 * std::f32::consts::PI * freq * i as f32 / sr as f32).sin() * amp;
            out.push(v);
            out.push(v);
        }
        out
    }

    #[test]
    fn dsp_compressor_and_filters_stable() {
        let mut node = DspNode::new(48_000.0);
        let mut buf = sine_stereo(440.0, 0.9, 0.25, 48_000);
        let comp = AudioEffectKind::Compressor {
            threshold_db: -20.0,
            ratio: 4.0,
            attack_ms: 2.0,
            release_ms: 40.0,
            makeup_db: 0.0,
        };
        node.process(&comp, &mut buf);
        assert!(node.last_gain_reduction_db < -1.0);
        assert!(buf.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn lufs_measurement_on_minus_14_dbfs_sine() {
        let amp = db_to_lin(-14.0);
        let buf = sine_stereo(1000.0, amp, 1.0, 48_000);
        let mut meter = LoudnessMeter::new(48_000.0);
        meter.feed_stereo(&buf);
        // BS.1770 K-weighted 1kHz stereo sine wave should measure near -14 LUFS.
        assert!(
            meter.momentary_lufs > -16.5 && meter.momentary_lufs < -11.0,
            "unexpected LUFS: {}",
            meter.momentary_lufs
        );
    }

    #[test]
    fn beat_and_silence_detection() {
        let sr = 48_000_u32;
        let mut click = vec![0.0_f32; sr as usize * 3 * 2];
        for beat_i in 0..6 {
            let start = (beat_i as f32 * 0.5 * sr as f32) as usize;
            for k in 0..240 {
                let idx = (start + k) * 2;
                let v = (1.0 - k as f32 / 240.0) * 0.9;
                click[idx] = v;
                click[idx + 1] = v;
            }
        }
        let beats = detect_beats(&click, sr, 0.7);
        assert!(beats.len() >= 3, "expected >=3 beats, got {}", beats.len());

        // tone (0.5s) - silence (1.0s) - tone (0.5s)
        let mut s = sine_stereo(440.0, 0.5, 0.5, sr);
        s.extend(vec![0.0_f32; sr as usize * 2]);
        s.extend(sine_stereo(440.0, 0.5, 0.5, sr));
        let silences = detect_silences(&s, sr, -35.0, 300, 20);
        assert_eq!(silences.len(), 1);
    }

    #[test]
    fn sidechain_ducking_attenuates_music() {
        let sr = 48_000_u32;
        let dlg_id = Uuid::new_v4();
        let mus_id = Uuid::new_v4();
        let mut map = HashMap::new();
        map.insert(dlg_id, DecodedAudio { sample_rate: sr, samples: Arc::new(sine_stereo(300.0, 0.7, 1.0, sr)) });
        map.insert(mus_id, DecodedAudio { sample_rate: sr, samples: Arc::new(sine_stereo(880.0, 0.5, 1.0, sr)) });

        let mut proj = Project::default();
        let tr_a = proj.active_timeline().tracks[3].id;
        let tr_b = proj.active_timeline().tracks[4].id;
        proj.assets.push(MediaAsset {
            id: dlg_id, name: "dlg".into(), path: "dlg.wav".into(), proxy_path: None,
            kind: MediaKind::Audio, duration: TimeUs::from_secs_f64(1.0), width: 0, height: 0,
            fps: lumen_model::Fps::FPS_30, has_audio: true, audio_channels: 2, audio_sample_rate: sr,
            codec_name: "pcm".into(), file_size_bytes: 0, color_tag: None, beat_markers: Vec::new(),
        });
        let mut cd = Clip::new(tr_a, "VO", TimeUs::ZERO, TimeUs::from_secs_f64(1.0), ClipContent::Media { asset_id: dlg_id, source_in: TimeUs::ZERO });
        cd.audio_bus = AudioBusId::Dialogue;
        let mut cm = Clip::new(tr_b, "BG", TimeUs::ZERO, TimeUs::from_secs_f64(1.0), ClipContent::Media { asset_id: mus_id, source_in: TimeUs::ZERO });
        cm.audio_bus = AudioBusId::Music;
        proj.active_timeline_mut().add_clip(tr_a, cd);
        proj.active_timeline_mut().add_clip(tr_b, cm);

        let mut mixer = AudioMixer::new(sr as f32, Arc::new(RwLock::new(map)));
        let _out = mixer.render_offline_range(&proj, TimeUs::ZERO, TimeUs::from_secs_f64(0.5));
        assert!(mixer.last_duck_db < -2.0, "expected ducking attenuation, got {}", mixer.last_duck_db);
    }
}
