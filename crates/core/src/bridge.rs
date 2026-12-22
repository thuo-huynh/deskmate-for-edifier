//! All the window ever sees (a [`Snapshot`]) and may ask for (an [`Action`]).

use serde::{Deserialize, Serialize};

use crate::store::{Hotkeys, Language, Theme};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    #[default]
    Searching,
    Linked,
    Reconnecting,
    Released,
    /// Tell the user to turn the Speaker on, play something, and close ConneX on the phone.
    NotFound,
}

/// A value on the Speaker. `pending` means it was asked for and not yet read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Setting<T> {
    pub value: T,
    pub pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: u8,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BandView {
    pub frequency: u16,
    pub gain_db: f32,
    pub pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SmartLightValue {
    /// 0: 5 s, 1: 10 s, 2: 20 s, 3: always.
    pub timer: u8,
    /// 0: high, 1: normal, 2: low.
    pub sensitivity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SpeakerInfo {
    /// Model of the Speaker Profile; `None` for an Unknown Speaker.
    pub model: Option<&'static str>,
    pub name: Option<String>,
    pub firmware: Option<String>,
    pub verified: bool,
}

/// A short message for the user. The window translates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Message {
    PresetFailed,
    BandFailed,
    VolumeFailed,
    InputFailed,
    SmartLightFailed,
    CurveNameEmpty,
    CurveNameTaken,
    HotkeyClash,
    SaveFailed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub link: LinkState,
    pub speaker: Option<SpeakerInfo>,
    pub presets: Vec<Choice>,
    pub preset: Option<Setting<u8>>,
    pub bands: Vec<BandView>,
    pub max_gain_db: f32,
    pub gain_step_db: f32,
    pub volume: Option<Setting<u8>>,
    pub volume_max: u8,
    pub inputs: Vec<Choice>,
    pub input: Option<Setting<u8>>,
    /// `None` when the model has no Smart Light or it has not been read yet.
    pub smart_light: Option<Setting<SmartLightValue>>,
    /// Saved Curves of this model only.
    pub saved_curves: Vec<String>,
    pub hotkeys: Hotkeys,
    /// `None` follows the system's language.
    pub language: Option<Language>,
    pub theme: Theme,
    pub message: Option<Message>,
    /// Text to copy, for an Unknown Speaker only.
    pub report: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    SetPreset { preset: u8 },
    SetBandGain { index: usize, gain_db: f32 },
    ResetEq,
    SetVolume { volume: u8 },
    SetInput { source: u8 },
    SetSmartLight { timer: u8, sensitivity: u8 },
    SaveCurve { name: String },
    ApplyCurve { name: String },
    RenameCurve { name: String, new_name: String },
    DeleteCurve { name: String },
    Release,
    TakeBack,
    CyclePreset,
    CycleInput,
    SetHotkeys { preset: String, input: String },
    DismissMessage,
    SetLanguage { language: Language },
    SetTheme { theme: Theme },
}
