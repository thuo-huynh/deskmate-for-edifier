//! ConneX protocol: pure logic, no I/O.
//!
//! Requests start with `AA EC`, replies with `BB EC` or `CC EC`, followed by an opcode, a 16-bit
//! big-endian payload length, the payload and a checksum (low byte of the sum of all bytes before it).
//! Facts come from the community reference at kralonur/edifier-speakers-ble.

mod frame;
mod message;
mod obfuscation;

pub use frame::{Frame, FrameError, Header, Reassembler, checksum};
pub use message::{BandRecord, CustomEq, Event, Opcode, Request, parse_event};
pub use obfuscation::{EDIFIER_COMPANY_ID, payload_key, xor_payload};
