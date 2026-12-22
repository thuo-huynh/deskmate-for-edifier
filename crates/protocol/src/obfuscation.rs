//! Some Speakers XOR every payload with a fixed byte. They say so in their advertisement: the
//! manufacturer data (company 0x07E0) ends in `10`. Seen in Droid567492/EdifierDesktop.

use crate::frame::Frame;

pub const EDIFIER_COMPANY_ID: u16 = 0x07E0;

pub fn payload_key(manufacturer_data: &[u8]) -> Option<u8> {
    (manufacturer_data.len() >= 2 && manufacturer_data.ends_with(&[0x10])).then_some(0xA5)
}

/// Applying the same key twice gives the frame back.
pub fn xor_payload(mut frame: Frame, key: u8) -> Frame {
    frame.payload.iter_mut().for_each(|b| *b ^= key);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Request;

    #[test]
    fn xors_the_payload_and_the_checksum_follows() {
        let key = payload_key(&[1, 2, 0x10]).unwrap();
        let plain = Request::SetPreset(4).frame();
        let wire = xor_payload(plain.clone(), key).encode();
        assert_eq!(wire, [0xAA, 0xEC, 0xC4, 0, 1, 0xA1, 0xFC]);
        assert_eq!(xor_payload(Frame::decode(&wire).unwrap(), key), plain);
        assert_eq!(payload_key(&[0x10, 0x00]), None);
    }
}
