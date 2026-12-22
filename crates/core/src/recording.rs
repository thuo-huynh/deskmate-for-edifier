//! A recording of the frames exchanged with a Speaker, one JSON object per line. The probe writes
//! it and [`crate::FakeSpeaker`] replays it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// To the Speaker.
    Tx,
    /// From the Speaker.
    Rx,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Milliseconds since the recording started.
    pub t_ms: u64,
    pub dir: Direction,
    pub hex: String,
}

impl Record {
    pub fn new(t_ms: u64, dir: Direction, bytes: &[u8]) -> Self {
        let hex = bytes.iter().map(|b| format!("{b:02X}")).collect();
        Record { t_ms, dir, hex }
    }

    pub fn bytes(&self) -> Option<Vec<u8>> {
        if !self.hex.is_ascii() || !self.hex.len().is_multiple_of(2) {
            return None;
        }
        (0..self.hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&self.hex[i..i + 2], 16).ok())
            .collect()
    }
}

/// Lines that are not a record are skipped.
pub fn parse(text: &str) -> Vec<Record> {
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}
