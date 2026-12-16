use serde::{Deserialize, Serialize};

/// A value type, not a settings store. Missing fields deserialize to OFF;
/// malformed values and unknown keys are rejected by the deserializer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceConfig {
    pub enabled: bool,
    pub tts_enabled: bool,
    pub stt_enabled: bool,
}

impl VoiceConfig {
    pub const fn tts_active(self) -> bool {
        self.enabled && self.tts_enabled
    }

    pub const fn stt_active(self) -> bool {
        self.enabled && self.stt_enabled
    }
}
