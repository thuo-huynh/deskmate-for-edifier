use crate::frame::{Frame, Header};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opcode;

impl Opcode {
    pub const QUERY_EQ: u8 = 0x43;
    pub const SET_BAND: u8 = 0x44;
    pub const QUERY_INPUT: u8 = 0x61;
    pub const SET_INPUT: u8 = 0x62;
    pub const QUERY_VOLUME: u8 = 0x66;
    pub const SET_VOLUME: u8 = 0x67;
    pub const QUERY_SMART_LIGHT: u8 = 0x84;
    pub const SET_SMART_LIGHT: u8 = 0x85;
    pub const SET_PRESET: u8 = 0xC4;
    pub const FIRMWARE: u8 = 0xC6;
    pub const NAME: u8 = 0xC9;
    pub const QUERY_PRESET: u8 = 0xD5;
    pub const CAPABILITIES: u8 = 0xD8;
}

/// One Band of the Custom EQ as the Speaker stores it. `filter` and `q` exist only in the 6-byte
/// layout (M60); they and the frequency are written back exactly as read (ADR 0003).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandRecord {
    pub index: u8,
    pub filter: Option<u8>,
    pub frequency: u16,
    pub gain: u8,
    pub q: Option<u8>,
}

impl BandRecord {
    fn encode(&self) -> Vec<u8> {
        let [hi, lo] = self.frequency.to_be_bytes();
        match (self.filter, self.q) {
            (Some(filter), Some(q)) => vec![self.index, filter, hi, lo, self.gain, q],
            _ => vec![self.index, hi, lo, self.gain],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomEq {
    pub format: u8,
    pub bands: Vec<BandRecord>,
}

/// Everything the app may ask a Speaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Name,
    Firmware,
    Capabilities,
    Preset,
    SetPreset(u8),
    CustomEq,
    SetBand(BandRecord),
    Volume,
    SetVolume(u8),
    Input,
    SetInput {
        group: u8,
        source: u8,
    },
    SmartLight,
    SetSmartLight {
        index: u8,
        timer: u8,
        sensitivity: u8,
    },
}

impl Request {
    /// Queries read state; every other request changes the Speaker.
    pub fn is_query(&self) -> bool {
        matches!(
            self,
            Request::Name
                | Request::Firmware
                | Request::Capabilities
                | Request::Preset
                | Request::CustomEq
                | Request::Volume
                | Request::Input
                | Request::SmartLight
        )
    }

    pub fn frame(&self) -> Frame {
        let (opcode, payload) = match *self {
            Request::Name => (Opcode::NAME, vec![]),
            Request::Firmware => (Opcode::FIRMWARE, vec![]),
            Request::Capabilities => (Opcode::CAPABILITIES, vec![]),
            Request::Preset => (Opcode::QUERY_PRESET, vec![]),
            Request::SetPreset(value) => (Opcode::SET_PRESET, vec![value]),
            Request::CustomEq => (Opcode::QUERY_EQ, vec![]),
            Request::SetBand(band) => (Opcode::SET_BAND, band.encode()),
            Request::Volume => (Opcode::QUERY_VOLUME, vec![]),
            Request::SetVolume(value) => (Opcode::SET_VOLUME, vec![value]),
            Request::Input => (Opcode::QUERY_INPUT, vec![]),
            Request::SetInput { group, source } => (Opcode::SET_INPUT, vec![group, source]),
            Request::SmartLight => (Opcode::QUERY_SMART_LIGHT, vec![]),
            Request::SetSmartLight {
                index,
                timer,
                sensitivity,
            } => (Opcode::SET_SMART_LIGHT, vec![index, timer, sensitivity]),
        };
        Frame {
            header: Header::Request,
            opcode,
            payload,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        self.frame().encode()
    }
}

/// State the Speaker reports, as an answer to a query or on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Name(String),
    Firmware(String),
    Capabilities(Vec<u8>),
    Preset(u8),
    CustomEq(CustomEq),
    Volume {
        maximum: u8,
        current: u8,
    },
    Input {
        group: u8,
        source: u8,
    },
    SmartLight {
        index: u8,
        timer: u8,
        sensitivity: u8,
    },
}

/// `None` for setter acknowledgements (an ACK is no proof of a change) and anything unrecognised.
pub fn parse_event(frame: &Frame) -> Option<Event> {
    if frame.header != Header::Reply {
        return None;
    }
    let p = frame.payload.as_slice();
    match (frame.opcode, p) {
        (Opcode::NAME, _) => Some(Event::Name(
            String::from_utf8_lossy(p)
                .trim_end_matches('\0')
                .to_string(),
        )),
        (Opcode::FIRMWARE, [a, b, c]) => Some(Event::Firmware(format!("{a}.{b}.{c}"))),
        (Opcode::CAPABILITIES, _) => Some(Event::Capabilities(p.to_vec())),
        (Opcode::QUERY_PRESET, [value]) => Some(Event::Preset(*value)),
        (Opcode::QUERY_EQ, _) => parse_custom_eq(p).map(Event::CustomEq),
        (Opcode::QUERY_VOLUME, [maximum, current]) => Some(Event::Volume {
            maximum: *maximum,
            current: *current,
        }),
        (Opcode::QUERY_INPUT, [group, source]) => Some(Event::Input {
            group: *group,
            source: *source,
        }),
        (Opcode::QUERY_SMART_LIGHT, [index, timer, sensitivity]) => Some(Event::SmartLight {
            index: *index,
            timer: *timer,
            sensitivity: *sensitivity,
        }),
        _ => None,
    }
}

/// `<format> <count> <records…> [<date> [<name>]]`. Format `10` has 4-byte records (M90), format
/// `03` 6-byte records (M60).
fn parse_custom_eq(p: &[u8]) -> Option<CustomEq> {
    let (&format, rest) = p.split_first()?;
    let (&count, rest) = rest.split_first()?;
    let size = match format {
        0x03 => 6,
        0x10 => 4,
        _ => return None,
    };
    let records = rest.get(..usize::from(count) * size)?;
    let bands = records
        .chunks_exact(size)
        .map(|r| match *r {
            [index, filter, hi, lo, gain, q] => BandRecord {
                index,
                filter: Some(filter),
                frequency: u16::from_be_bytes([hi, lo]),
                gain,
                q: Some(q),
            },
            [index, hi, lo, gain] => BandRecord {
                index,
                filter: None,
                frequency: u16::from_be_bytes([hi, lo]),
                gain,
                q: None,
            },
            _ => unreachable!("chunks are 4 or 6 bytes"),
        })
        .collect();
    Some(CustomEq { format, bands })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Request frames copied from the community M60 and M90 references.
    #[test]
    fn requests_match_the_reference_frames() {
        let band = |gain| BandRecord {
            index: 0,
            filter: Some(0),
            frequency: 62,
            gain,
            q: Some(7),
        };
        let m90_band = BandRecord {
            index: 0,
            filter: None,
            frequency: 62,
            gain: 7,
            q: None,
        };
        let cases: [(Request, &str); 14] = [
            (Request::Capabilities, "AAECD800006E"),
            (Request::Name, "AAECC900005F"),
            (Request::Firmware, "AAECC600005C"),
            (Request::Preset, "AAECD500006B"),
            (Request::CustomEq, "AAEC430000D9"),
            (Request::Volume, "AAEC660000FC"),
            (Request::SmartLight, "AAEC8400001A"),
            (Request::SetPreset(4), "AAECC40001045F"),
            (Request::SetVolume(0), "AAEC67000100FE"),
            (
                Request::SetInput {
                    group: 0x0F,
                    source: 2,
                },
                "AAEC6200020F020B",
            ),
            (
                Request::SetInput {
                    group: 0x1D,
                    source: 5,
                },
                "AAEC6200021D051C",
            ),
            (
                Request::SetSmartLight {
                    index: 3,
                    timer: 1,
                    sensitivity: 1,
                },
                "AAEC85000303010123",
            ),
            (Request::SetBand(band(7)), "AAEC4400060000003E07072C"),
            (Request::SetBand(m90_band), "AAEC44000400003E0723"),
        ];
        for (request, expected) in cases {
            let hex: String = request
                .encode()
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect();
            assert_eq!(hex, expected, "{request:?}");
        }
    }

    fn event(header: Header, opcode: u8, payload: &[u8]) -> Option<Event> {
        let bytes = Frame {
            header,
            opcode,
            payload: payload.to_vec(),
        }
        .encode();
        parse_event(&Frame::decode(&bytes).unwrap())
    }

    #[test]
    fn parses_replies() {
        assert_eq!(
            event(Header::Reply, 0xC6, &[2, 4, 1]),
            Some(Event::Firmware("2.4.1".into()))
        );
        assert_eq!(
            event(Header::Reply, 0x66, &[16, 1]),
            Some(Event::Volume {
                maximum: 16,
                current: 1
            })
        );
        assert_eq!(event(Header::Reply, 0x62, &[1]), None, "ACK");
        assert_eq!(event(Header::Ack, 0xC9, b"x"), None);
    }

    #[test]
    fn parses_both_eq_layouts_and_ignores_the_suffix() {
        let m60 = [3, 1, 0, 0, 0, 62, 6, 7, 1, 2, 3, 4, b'x'];
        let m90 = [0x10, 1, 0, 0, 62, 6, 1, 2, 3, 4];
        for payload in [&m60[..], &m90[..]] {
            let Some(Event::CustomEq(eq)) = event(Header::Reply, 0x43, payload) else {
                panic!("no EQ");
            };
            assert_eq!((eq.bands[0].frequency, eq.bands[0].gain), (62, 6));
        }
        assert_eq!(event(Header::Reply, 0x43, &[3, 6, 0]), None, "truncated");
    }
}
