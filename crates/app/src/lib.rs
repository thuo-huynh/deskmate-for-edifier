//! The platform layer, shared by the app and the probe.

mod ble;
pub mod probe;

pub use ble::BleLink;
