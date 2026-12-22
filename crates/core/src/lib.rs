//! What the app knows and does about a Speaker. No Bluetooth and no window here: the platform
//! implements [`SpeakerLink`], the window reads a [`Snapshot`] and sends [`Action`]s.

mod bridge;
mod controller;
mod fake;
mod link;
mod profile;
pub mod recording;
mod runner;
mod store;

pub use bridge::{
    Action, BandView, Choice, LinkState, Message, Setting, SmartLightValue, Snapshot, SpeakerInfo,
};
pub use controller::Controller;
pub use fake::{FakeHandle, FakeSpeaker};
pub use link::{LinkError, OpenedLink, SpeakerLink};
pub use profile::{M60, M90, SpeakerProfile, is_connex_service, profile_for_service};
pub use runner::run;
pub use store::{Hotkeys, Language, SavedCurve, Store, Theme};
