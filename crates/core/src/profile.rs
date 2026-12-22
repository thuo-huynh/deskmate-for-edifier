/// What the app knows about one model.
#[derive(Debug, PartialEq)]
pub struct SpeakerProfile {
    pub model: &'static str,
    /// GATT control service.
    pub service: &'static str,
    /// False for a model built from community data that was never tested here (Unverified Model).
    pub verified: bool,
    pub band_frequencies: &'static [u16],
    /// Band gain range is `-max_gain_db..=max_gain_db`.
    pub max_gain_db: f32,
    pub gain_step_db: f32,
    /// Gain code that means 0 dB.
    pub zero_gain_code: u8,
    pub presets: &'static [(u8, &'static str)],
    /// The Preset under which the Custom EQ is heard.
    pub custom_preset: u8,
    pub input_group: u8,
    pub inputs: &'static [(u8, &'static str)],
    pub volume_max: u8,
    pub smart_light: bool,
}

pub const M60: SpeakerProfile = SpeakerProfile {
    model: "M60",
    service: "4809f601-1a48-11e9-ab14-d663bd873d93",
    verified: true,
    band_frequencies: &[62, 250, 1000, 4000, 8000, 16000],
    max_gain_db: 3.0,
    gain_step_db: 0.5,
    zero_gain_code: 6,
    presets: &[
        (0, "Music"),
        (1, "Monitor"),
        (2, "Game"),
        (3, "Movie"),
        (4, "Customized"),
    ],
    custom_preset: 4,
    input_group: 0x0F,
    inputs: &[(1, "Bluetooth"), (2, "USB"), (3, "AUX")],
    volume_max: 16,
    smart_light: true,
};

pub const M90: SpeakerProfile = SpeakerProfile {
    model: "M90",
    service: "48094503-1a48-11e9-ab14-d663bd873d93",
    verified: false,
    band_frequencies: &[62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    max_gain_db: 3.0,
    gain_step_db: 0.5,
    zero_gain_code: 6,
    presets: &[
        (0, "Classic"),
        (1, "Monitor"),
        (2, "Dynamic"),
        (3, "Custom"),
    ],
    custom_preset: 3,
    input_group: 0x1D,
    inputs: &[
        (1, "Bluetooth"),
        (2, "USB"),
        (3, "HDMI"),
        (4, "Optical"),
        (5, "AUX"),
    ],
    volume_max: 50,
    smart_light: false,
};

/// `None` for an Unknown Speaker.
pub fn profile_for_service(service: &str) -> Option<&'static SpeakerProfile> {
    [&M60, &M90]
        .into_iter()
        .find(|p| p.service.eq_ignore_ascii_case(service))
}

/// ConneX control services differ only in the last four digits of their first group.
pub fn is_connex_service(uuid: &str) -> bool {
    let uuid = uuid.to_ascii_lowercase();
    uuid.starts_with("4809") && uuid.ends_with("-1a48-11e9-ab14-d663bd873d93")
}

impl SpeakerProfile {
    pub fn gain_code(&self, gain_db: f32) -> u8 {
        let clamped = gain_db.clamp(-self.max_gain_db, self.max_gain_db);
        let steps = (clamped / self.gain_step_db).round();
        (f32::from(self.zero_gain_code) + steps) as u8
    }

    pub fn gain_db(&self, code: u8) -> f32 {
        (f32::from(code) - f32::from(self.zero_gain_code)) * self.gain_step_db
    }
}
