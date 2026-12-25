use crate::color::ColorGrade;
use crate::effects::EffectInstance;
use crate::text::RichTextClip;
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PresetPayload {
    Text(RichTextClip),
    ColorLook(ColorGrade),
    EffectChain(Vec<EffectInstance>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPreset {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub payload: PresetPayload,
}

/// User's personal preset & motion-rig library serialized as tiny JSON.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PresetLibrary {
    pub presets: Vec<SavedPreset>,
}

impl PresetLibrary {
    pub fn with_builtins() -> Self {
        let mut lib = Self::default();
        for (name, clip) in RichTextClip::builtin_presets() {
            lib.presets.push(SavedPreset {
                id: Uuid::new_v4(),
                name: name.to_string(),
                category: "Motion Text".to_string(),
                payload: PresetPayload::Text(clip),
            });
        }
        lib.presets.push(SavedPreset {
            id: Uuid::new_v4(),
            name: "Cinematic Teal & Orange".to_string(),
            category: "Color Looks".to_string(),
            payload: PresetPayload::ColorLook(ColorGrade::preset_cinematic_teal_orange()),
        });
        lib.presets.push(SavedPreset {
            id: Uuid::new_v4(),
            name: "Crisp Editorial".to_string(),
            category: "Color Looks".to_string(),
            payload: PresetPayload::ColorLook(ColorGrade::preset_crisp_editorial()),
        });
        lib.presets.push(SavedPreset {
            id: Uuid::new_v4(),
            name: "Moody Film".to_string(),
            category: "Color Looks".to_string(),
            payload: PresetPayload::ColorLook(ColorGrade::preset_moody_film()),
        });
        lib
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn load_from_file(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }
}
