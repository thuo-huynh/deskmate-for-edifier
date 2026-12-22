//! What the window gets: the core [`Snapshot`] plus what only the platform knows.

use deskmate_core::{Language, Snapshot};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct View {
    #[serde(flatten)]
    pub snapshot: Snapshot,
    /// The language to show: the chosen one, or the system's.
    pub shown_language: Language,
    pub autostart: bool,
    /// A Hotkey the system refused to register.
    pub hotkey_unavailable: bool,
    pub demo: bool,
    pub version: &'static str,
}

/// What the platform knows.
#[derive(Debug, Clone, Copy)]
pub struct Platform {
    pub system_language: Language,
    pub autostart: bool,
    pub hotkey_unavailable: bool,
    pub demo: bool,
}

pub fn view(snapshot: Snapshot, platform: Platform) -> View {
    View {
        shown_language: snapshot.language.unwrap_or(platform.system_language),
        autostart: platform.autostart,
        hotkey_unavailable: platform.hotkey_unavailable,
        demo: platform.demo,
        version: env!("CARGO_PKG_VERSION"),
        snapshot,
    }
}
