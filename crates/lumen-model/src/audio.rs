use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AudioBusId {
    #[default]
    Dialogue,
    Music,
    Sfx,
    Master,
}

impl AudioBusId {
    pub const ALL: [Self; 4] = [Self::Dialogue, Self::Music, Self::Sfx, Self::Master];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dialogue => "Dialogue",
            Self::Music => "Music",
            Self::Sfx => "SFX",
            Self::Master => "Master",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FadeCurve {
    Linear,
    #[default]
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqBand {
    pub enabled: bool,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub kind: EqBandKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqBandKind {
    LowShelf,
    Bell,
    HighShelf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AudioEffectKind {
    HighPassVoiceClarity {
        cutoff_hz: f32,
        clarity_boost_db: f32,
    },
    ParametricEq {
        bands: Vec<EqBand>,
    },
    Compressor {
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
    },
    DeEsser {
        freq_hz: f32,
        threshold_db: f32,
        reduction_db: f32,
    },
    NoiseGate {
        threshold_db: f32,
        attack_ms: f32,
        release_ms: f32,
        floor_db: f32,
    },
    Limiter {
        ceiling_db: f32,
        release_ms: f32,
    },
    Reverb {
        room_size: f32,
        damping: f32,
        wet: f32,
    },
    Delay {
        time_ms: f32,
        feedback: f32,
        wet: f32,
        ping_pong: bool,
    },
    PitchShift {
        semitones: f32,
        mix: f32,
    },
}

impl AudioEffectKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::HighPassVoiceClarity { .. } => "High-Pass / Voice Clarity",
            Self::ParametricEq { .. } => "Parametric EQ",
            Self::Compressor { .. } => "Compressor",
            Self::DeEsser { .. } => "De-Esser",
            Self::NoiseGate { .. } => "Noise Gate",
            Self::Limiter { .. } => "Limiter",
            Self::Reverb { .. } => "Reverb",
            Self::Delay { .. } => "Delay",
            Self::PitchShift { .. } => "Pitch Shift",
        }
    }

    pub fn default_eq() -> Self {
        Self::ParametricEq {
            bands: vec![
                EqBand { enabled: true, freq_hz: 120.0, gain_db: 0.0, q: 0.7, kind: EqBandKind::LowShelf },
                EqBand { enabled: true, freq_hz: 500.0, gain_db: 0.0, q: 1.0, kind: EqBandKind::Bell },
                EqBand { enabled: true, freq_hz: 2800.0, gain_db: 0.0, q: 1.2, kind: EqBandKind::Bell },
                EqBand { enabled: true, freq_hz: 8500.0, gain_db: 0.0, q: 0.7, kind: EqBandKind::HighShelf },
            ],
        }
    }

    pub fn catalog() -> Vec<(&'static str, AudioEffectKind)> {
        vec![
            ("High-Pass / Voice Clarity", Self::HighPassVoiceClarity { cutoff_hz: 85.0, clarity_boost_db: 2.5 }),
            ("Parametric EQ", Self::default_eq()),
            ("Compressor", Self::Compressor { threshold_db: -18.0, ratio: 3.5, attack_ms: 8.0, release_ms: 120.0, makeup_db: 2.0 }),
            ("De-Esser", Self::DeEsser { freq_hz: 6800.0, threshold_db: -22.0, reduction_db: 6.0 }),
            ("Noise Gate", Self::NoiseGate { threshold_db: -42.0, attack_ms: 4.0, release_ms: 90.0, floor_db: -60.0 }),
            ("Limiter", Self::Limiter { ceiling_db: -1.0, release_ms: 60.0 }),
            ("Reverb", Self::Reverb { room_size: 0.45, damping: 0.5, wet: 0.18 }),
            ("Delay", Self::Delay { time_ms: 280.0, feedback: 0.35, wet: 0.2, ping_pong: true }),
            ("Pitch Shift", Self::PitchShift { semitones: 0.0, mix: 1.0 }),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioEffectInstance {
    pub id: Uuid,
    pub enabled: bool,
    pub kind: AudioEffectKind,
}

impl AudioEffectInstance {
    pub fn new(kind: AudioEffectKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            enabled: true,
            kind,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidechainDucking {
    pub enabled: bool,
    pub trigger_bus: AudioBusId,
    pub threshold_db: f32,
    pub duck_amount_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

impl Default for SidechainDucking {
    fn default() -> Self {
        Self {
            enabled: false,
            trigger_bus: AudioBusId::Dialogue,
            threshold_db: -28.0,
            duck_amount_db: -12.0,
            attack_ms: 40.0,
            release_ms: 320.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioBusConfig {
    pub id: AudioBusId,
    pub gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub effects: Vec<AudioEffectInstance>,
    pub ducking: SidechainDucking,
}

impl AudioBusConfig {
    pub fn new(id: AudioBusId) -> Self {
        let mut effects = Vec::new();
        let mut ducking = SidechainDucking::default();
        if id == AudioBusId::Master {
            effects.push(AudioEffectInstance::new(AudioEffectKind::Limiter {
                ceiling_db: -1.0,
                release_ms: 50.0,
            }));
        }
        if id == AudioBusId::Music {
            ducking.enabled = true;
            ducking.trigger_bus = AudioBusId::Dialogue;
            ducking.duck_amount_db = -10.0;
        }
        Self {
            id,
            gain_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: false,
            effects,
            ducking,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioMixerConfig {
    pub dialogue: AudioBusConfig,
    pub music: AudioBusConfig,
    pub sfx: AudioBusConfig,
    pub master: AudioBusConfig,
    /// Loudness target for YouTube (-14.0 LUFS).
    pub target_lufs: f32,
}

impl Default for AudioMixerConfig {
    fn default() -> Self {
        Self {
            dialogue: AudioBusConfig::new(AudioBusId::Dialogue),
            music: AudioBusConfig::new(AudioBusId::Music),
            sfx: AudioBusConfig::new(AudioBusId::Sfx),
            master: AudioBusConfig::new(AudioBusId::Master),
            target_lufs: -14.0,
        }
    }
}

impl AudioMixerConfig {
    pub fn bus(&self, id: AudioBusId) -> &AudioBusConfig {
        match id {
            AudioBusId::Dialogue => &self.dialogue,
            AudioBusId::Music => &self.music,
            AudioBusId::Sfx => &self.sfx,
            AudioBusId::Master => &self.master,
        }
    }

    pub fn bus_mut(&mut self, id: AudioBusId) -> &mut AudioBusConfig {
        match id {
            AudioBusId::Dialogue => &mut self.dialogue,
            AudioBusId::Music => &mut self.music,
            AudioBusId::Sfx => &mut self.sfx,
            AudioBusId::Master => &mut self.master,
        }
    }
}
