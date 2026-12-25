use crate::mixer::{AudioMixer, DecodedAudio, MixerMetersSnapshot};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lumen_model::{Project, TimeUs};
use parking_lot::{Mutex, RwLock};
use rtrb::RingBuffer;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Lock-free real-time audio engine with `cpal` output and monotonic clock fallback (headless safe).
pub struct AudioEngine {
    pub sample_rate: u32,
    pub assets: Arc<RwLock<HashMap<Uuid, DecodedAudio>>>,
    pub meters: Arc<RwLock<MixerMetersSnapshot>>,
    playing: Arc<AtomicBool>,
    shuttle_rate_milli: Arc<AtomicI64>,
    playhead_us: Arc<AtomicI64>,
    latest_project: Arc<RwLock<Project>>,
    _stream: Option<cpal::Stream>,
    worker_stop: Arc<AtomicBool>,
    _mixer_handle: Option<std::thread::JoinHandle<()>>,
    pub has_hardware_output: bool,
    last_wall_tick: Mutex<Option<Instant>>,
}

impl AudioEngine {
    pub fn new(initial_project: Project) -> Self {
        let sample_rate = 48_000_u32;
        let assets = Arc::new(RwLock::new(HashMap::new()));
        let meters = Arc::new(RwLock::new(MixerMetersSnapshot::default()));
        let playing = Arc::new(AtomicBool::new(false));
        let shuttle_rate_milli = Arc::new(AtomicI64::new(1000));
        let playhead_us = Arc::new(AtomicI64::new(0));
        let latest_project = Arc::new(RwLock::new(initial_project));
        let worker_stop = Arc::new(AtomicBool::new(false));

        let (mut prod, mut cons) = RingBuffer::<f32>::new(16_384);

        let stream = cpal::default_host().default_output_device().and_then(|device| {
            let config = cpal::StreamConfig {
                channels: 2,
                sample_rate: cpal::SampleRate(sample_rate),
                buffer_size: cpal::BufferSize::Default,
            };
            let s = device
                .build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        for sample in data.iter_mut() {
                            *sample = cons.pop().unwrap_or(0.0);
                        }
                    },
                    |err| tracing::warn!("audio stream error: {err}"),
                    None,
                )
                .ok()?;
            s.play().ok()?;
            Some(s)
        });
        let has_hardware_output = stream.is_some();

        let mix_assets = assets.clone();
        let mix_meters = meters.clone();
        let mix_playing = playing.clone();
        let mix_rate = shuttle_rate_milli.clone();
        let mix_playhead = playhead_us.clone();
        let mix_project = latest_project.clone();
        let mix_stop = worker_stop.clone();

        let handle = std::thread::Builder::new()
            .name("lumen-audio-mix".to_string())
            .spawn(move || {
                let mut mixer = AudioMixer::new(sample_rate as f32, mix_assets);
                let block_frames = 512;
                let mut buf = vec![0.0_f32; block_frames * 2];
                while !mix_stop.load(Ordering::Relaxed) {
                    if !mix_playing.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(8));
                        continue;
                    }
                    if prod.slots() < block_frames * 2 {
                        std::thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    let rate = mix_rate.load(Ordering::Relaxed) as f64 / 1000.0;
                    let cur_us = mix_playhead.load(Ordering::Relaxed);
                    let proj = mix_project.read().clone();
                    if (rate - 1.0).abs() < 0.01 {
                        mixer.mix_block(&proj, TimeUs(cur_us), block_frames, &mut buf);
                        for &s in &buf {
                            let _ = prod.push(s);
                        }
                        *mix_meters.write() = mixer.meter_snapshot();
                    }
                    let delta_us = ((block_frames as f64 / sample_rate as f64) * 1_000_000.0 * rate).round() as i64;
                    let next_us = (cur_us + delta_us).max(0);
                    mix_playhead.store(next_us, Ordering::Relaxed);
                    if !has_hardware_output {
                        std::thread::sleep(Duration::from_micros(
                            ((block_frames as f64 / sample_rate as f64) * 1_000_000.0) as u64,
                        ));
                    }
                }
            })
            .ok();

        Self {
            sample_rate,
            assets,
            meters,
            playing,
            shuttle_rate_milli,
            playhead_us,
            latest_project,
            _stream: stream,
            worker_stop,
            _mixer_handle: handle,
            has_hardware_output,
            last_wall_tick: Mutex::new(None),
        }
    }

    pub fn sync_project(&self, project: &Project) {
        *self.latest_project.write() = project.clone();
    }

    pub fn insert_audio(&self, asset_id: Uuid, audio: DecodedAudio) {
        self.assets.write().insert(asset_id, audio);
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Relaxed);
        if playing {
            *self.last_wall_tick.lock() = Some(Instant::now());
        } else {
            *self.last_wall_tick.lock() = None;
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub fn set_shuttle_rate(&self, rate: f64) {
        self.shuttle_rate_milli.store((rate * 1000.0).round() as i64, Ordering::Relaxed);
    }

    pub fn shuttle_rate(&self) -> f64 {
        self.shuttle_rate_milli.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub fn seek(&self, t: TimeUs) {
        self.playhead_us.store(t.0.max(0), Ordering::Relaxed);
    }

    pub fn playhead(&self) -> TimeUs {
        TimeUs(self.playhead_us.load(Ordering::Relaxed))
    }

    pub fn meter_snapshot(&self) -> MixerMetersSnapshot {
        self.meters.read().clone()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.worker_stop.store(true, Ordering::Relaxed);
    }
}
