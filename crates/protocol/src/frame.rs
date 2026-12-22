const MAGIC: u8 = 0xEC;
const OVERHEAD: usize = 6;
/// Longer than any reply the reference shows; a bigger length means we lost sync.
const MAX_PAYLOAD: usize = 1024;

/// First byte of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Header {
    /// `AA`: sent by the app.
    Request,
    /// `BB`: the Speaker's reply.
    Reply,
    /// `CC`: the acknowledgement some setters use instead of `BB`.
    Ack,
}

impl Header {
    fn byte(self) -> u8 {
        match self {
            Header::Request => 0xAA,
            Header::Reply => 0xBB,
            Header::Ack => 0xCC,
        }
    }

    fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0xAA => Some(Header::Request),
            0xBB => Some(Header::Reply),
            0xCC => Some(Header::Ack),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub header: Header,
    pub opcode: u8,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    TooShort,
    BadHeader,
    BadLength,
    BadChecksum,
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FrameError::TooShort => "frame too short",
            FrameError::BadHeader => "not a ConneX header",
            FrameError::BadLength => "length does not match",
            FrameError::BadChecksum => "checksum does not match",
        })
    }
}

impl std::error::Error for FrameError {}

pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}

impl Frame {
    pub fn encode(&self) -> Vec<u8> {
        let len = u16::try_from(self.payload.len()).expect("payload fits in 16 bits");
        let mut out = vec![self.header.byte(), MAGIC, self.opcode];
        out.extend(len.to_be_bytes());
        out.extend(&self.payload);
        out.push(checksum(&out));
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        if bytes.len() < OVERHEAD {
            return Err(FrameError::TooShort);
        }
        let header = Header::from_byte(bytes[0]).ok_or(FrameError::BadHeader)?;
        if bytes[1] != MAGIC {
            return Err(FrameError::BadHeader);
        }
        let len = usize::from(u16::from_be_bytes([bytes[3], bytes[4]]));
        if bytes.len() != len + OVERHEAD {
            return Err(FrameError::BadLength);
        }
        if checksum(&bytes[..bytes.len() - 1]) != bytes[bytes.len() - 1] {
            return Err(FrameError::BadChecksum);
        }
        Ok(Frame {
            header,
            opcode: bytes[2],
            payload: bytes[5..bytes.len() - 1].to_vec(),
        })
    }
}

/// Turns notification chunks into whole frames from the Speaker, skipping anything corrupt.
#[derive(Debug, Default)]
pub struct Reassembler {
    buffer: Vec<u8>,
}

impl Reassembler {
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<Frame> {
        self.buffer.extend_from_slice(chunk);
        let mut frames = Vec::new();
        let mut start = 0;
        loop {
            let rest = &self.buffer[start..];
            if rest.is_empty() {
                break;
            }
            let from_speaker = matches!(rest[0], 0xBB | 0xCC);
            if !from_speaker || rest.get(1).is_some_and(|b| *b != MAGIC) {
                start += 1;
                continue;
            }
            if rest.len() < OVERHEAD {
                break;
            }
            let len = usize::from(u16::from_be_bytes([rest[3], rest[4]]));
            if len > MAX_PAYLOAD {
                start += 1;
                continue;
            }
            if rest.len() < len + OVERHEAD {
                break;
            }
            match Frame::decode(&rest[..len + OVERHEAD]) {
                Ok(frame) => {
                    frames.push(frame);
                    start += len + OVERHEAD;
                }
                Err(_) => start += 1,
            }
        }
        self.buffer.drain(..start);
        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME_REPLY: [u8; 17] = [
        0xBB, 0xEC, 0xC9, 0x00, 0x0B, b'E', b'D', b'I', b'F', b'I', b'E', b'R', b' ', b'M', b'6',
        b'0', 0x46,
    ];

    #[test]
    fn decodes_and_rejects() {
        assert_eq!(Frame::decode(&NAME_REPLY).unwrap().payload, b"EDIFIER M60");
        let mut bad = NAME_REPLY;
        bad[16] ^= 1;
        assert_eq!(Frame::decode(&bad), Err(FrameError::BadChecksum));
        assert_eq!(Frame::decode(&NAME_REPLY[..8]), Err(FrameError::BadLength));
        assert_eq!(Frame::decode(&[0xBB]), Err(FrameError::TooShort));
    }

    #[test]
    fn reassembles_split_and_joined_chunks() {
        let mut r = Reassembler::default();
        assert!(r.feed(&[0x00, 0x13]).is_empty());
        assert!(r.feed(&NAME_REPLY[..7]).is_empty());
        let mut rest = NAME_REPLY[7..].to_vec();
        rest.extend(NAME_REPLY);
        assert_eq!(r.feed(&rest).len(), 2);
    }

    #[test]
    fn resyncs_after_a_corrupt_frame() {
        let mut bytes = NAME_REPLY.to_vec();
        bytes[16] ^= 1;
        bytes.extend(NAME_REPLY);
        assert_eq!(Reassembler::default().feed(&bytes).len(), 1);
    }
}
