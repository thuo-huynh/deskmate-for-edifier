//! A pretend Speaker: demo mode, and the stand-in for Bluetooth in tests.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use deskmate_protocol::{Frame, Header, Opcode, Reassembler, parse_event};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::link::{LinkError, OpenedLink, SpeakerLink};
use crate::profile::{M60, M90};
use crate::recording::{self, Direction};

#[derive(Debug, Default)]
struct State {
    service: String,
    /// Reply payload for each query opcode.
    replies: std::collections::BTreeMap<u8, Vec<u8>>,
    received: Vec<Vec<u8>>,
    notifications: Option<mpsc::Sender<Vec<u8>>>,
    absent: bool,
    ignore_writes: bool,
    lose_reply: Option<u8>,
    input_delay: Duration,
    switching: Option<(Instant, Vec<u8>)>,
}

impl State {
    fn reply(&mut self, opcode: u8, payload: Vec<u8>) {
        if self.lose_reply.take_if(|lost| *lost == opcode).is_some() {
            return;
        }
        let frame = Frame {
            header: Header::Reply,
            opcode,
            payload,
        };
        if let Some(sender) = &self.notifications {
            // A full channel loses the reply, as Bluetooth may.
            let _ = sender.try_send(frame.encode());
        }
    }

    fn receive(&mut self, bytes: &[u8]) {
        self.received.push(bytes.to_vec());
        // Requests start with AA; `Frame::decode` accepts them as they are.
        let Ok(frame) = Frame::decode(bytes) else {
            return;
        };
        if let Some((at, payload)) = self.switching.take() {
            if Instant::now() >= at {
                self.replies.insert(Opcode::QUERY_INPUT, payload);
            } else {
                self.switching = Some((at, payload));
            }
        }
        let p = frame.payload;
        match frame.opcode {
            Opcode::SET_PRESET => self.set(Opcode::SET_PRESET, Opcode::QUERY_PRESET, p),
            Opcode::SET_VOLUME => {
                let maximum = self.replies.get(&Opcode::QUERY_VOLUME).map(|r| r[0]);
                if let Some(maximum) = maximum {
                    let payload = [vec![maximum], p].concat();
                    self.set(Opcode::SET_VOLUME, Opcode::QUERY_VOLUME, payload);
                }
            }
            Opcode::SET_INPUT => {
                if !self.ignore_writes {
                    self.switching = Some((Instant::now() + self.input_delay, p));
                }
                self.reply(Opcode::SET_INPUT, vec![1]);
            }
            Opcode::SET_SMART_LIGHT => {
                self.set(Opcode::SET_SMART_LIGHT, Opcode::QUERY_SMART_LIGHT, p);
            }
            Opcode::SET_BAND => {
                if !self.ignore_writes
                    && let Some(eq) = self.replies.get_mut(&Opcode::QUERY_EQ)
                {
                    let size = p.len();
                    let at = 2 + usize::from(p[0]) * size;
                    if let Some(record) = eq.get_mut(at..at + size) {
                        record.copy_from_slice(&p);
                    }
                }
                self.reply(Opcode::SET_BAND, vec![1]);
            }
            query => {
                if let Some(payload) = self.replies.get(&query).cloned() {
                    self.reply(query, payload);
                }
            }
        }
    }

    fn set(&mut self, setter: u8, query: u8, payload: Vec<u8>) {
        if !self.ignore_writes {
            self.replies.insert(query, payload);
        }
        self.reply(setter, vec![1]);
    }
}

/// A [`SpeakerLink`] to a Speaker that exists only in memory.
#[derive(Debug, Clone)]
pub struct FakeSpeaker {
    state: Arc<Mutex<State>>,
}

/// Lets a test or the demo act on the Speaker: turn its knob, unplug it, look at what it received.
#[derive(Debug, Clone)]
pub struct FakeHandle {
    state: Arc<Mutex<State>>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().expect("fake speaker lock")
}

impl FakeSpeaker {
    fn new(service: &str, replies: Vec<(u8, Vec<u8>)>) -> Self {
        let state = State {
            service: service.to_string(),
            replies: replies.into_iter().collect(),
            ..State::default()
        };
        FakeSpeaker {
            state: Arc::new(Mutex::new(state)),
        }
    }

    /// Answers as the Speaker in a recording did: the last reply to each query wins.
    pub fn from_recording(service: &str, text: &str) -> Self {
        let mut frames = Reassembler::default();
        let replies = recording::parse(text)
            .iter()
            .filter(|r| r.dir == Direction::Rx)
            .filter_map(|r| r.bytes())
            .flat_map(|bytes| frames.feed(&bytes))
            .filter(|frame| parse_event(frame).is_some())
            .map(|frame| (frame.opcode, frame.payload))
            .collect();
        FakeSpeaker::new(service, replies)
    }

    /// An M60 on Customized with a flat curve.
    pub fn m60() -> Self {
        let mut eq = vec![3, 6];
        for (i, f) in M60.band_frequencies.iter().enumerate() {
            let [hi, lo] = f.to_be_bytes();
            eq.extend([i as u8, 0, hi, lo, 6, 7]);
        }
        FakeSpeaker::new(
            M60.service,
            vec![
                (Opcode::NAME, b"EDIFIER M60".to_vec()),
                (Opcode::FIRMWARE, vec![2, 4, 1]),
                (Opcode::QUERY_PRESET, vec![4]),
                (Opcode::QUERY_EQ, eq),
                (Opcode::QUERY_VOLUME, vec![16, 8]),
                (Opcode::QUERY_INPUT, vec![M60.input_group, 1]),
                (Opcode::QUERY_SMART_LIGHT, vec![3, 1, 1]),
            ],
        )
    }

    /// An M90 on its Classic Preset with a flat curve.
    pub fn m90() -> Self {
        let mut eq = vec![0x10, 9];
        for (i, f) in M90.band_frequencies.iter().enumerate() {
            let [hi, lo] = f.to_be_bytes();
            eq.extend([i as u8, hi, lo, 6]);
        }
        FakeSpeaker::new(
            M90.service,
            vec![
                (Opcode::NAME, b"EDIFIER M90".to_vec()),
                (Opcode::FIRMWARE, vec![2, 5, 1]),
                (Opcode::QUERY_PRESET, vec![0]),
                (Opcode::QUERY_EQ, eq),
                (Opcode::QUERY_VOLUME, vec![50, 8]),
                (Opcode::QUERY_INPUT, vec![M90.input_group, 1]),
            ],
        )
    }

    /// The same Speaker behind another control service, as an Unknown Speaker.
    pub fn with_service(self, service: &str) -> Self {
        self.lock().service = service.to_string();
        self
    }

    pub fn handle(&self) -> FakeHandle {
        FakeHandle {
            state: Arc::clone(&self.state),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }
}

impl FakeHandle {
    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// Every frame the app sent, oldest first.
    pub fn received(&self) -> Vec<Vec<u8>> {
        self.lock().received.clone()
    }

    pub fn clear_received(&self) {
        self.lock().received.clear();
    }

    /// Turns the knob: the Speaker reports the new volume on its own.
    pub fn turn_knob(&self, volume: u8) {
        let mut state = self.lock();
        if let Some(reply) = state.replies.get_mut(&Opcode::QUERY_VOLUME) {
            reply[1] = volume;
            let payload = reply.clone();
            state.reply(Opcode::QUERY_VOLUME, payload);
        }
    }

    /// Turns the Speaker off (the link drops and cannot reopen) or back on.
    pub fn set_powered(&self, powered: bool) {
        let mut state = self.lock();
        state.absent = !powered;
        if !powered {
            state.notifications = None;
        }
    }

    /// Acknowledge writes without applying them.
    pub fn ignore_writes(&self, ignore: bool) {
        self.lock().ignore_writes = ignore;
    }

    /// The next reply with this opcode never arrives.
    pub fn lose_next_reply(&self, opcode: u8) {
        self.lock().lose_reply = Some(opcode);
    }

    /// How long an Input Source takes to read back.
    pub fn set_input_delay(&self, delay: Duration) {
        self.lock().input_delay = delay;
    }

    pub fn is_linked(&self) -> bool {
        self.lock()
            .notifications
            .as_ref()
            .is_some_and(|s| !s.is_closed())
    }
}

impl SpeakerLink for FakeSpeaker {
    async fn open(&mut self) -> Result<OpenedLink, LinkError> {
        let mut state = self.lock();
        if state.absent {
            return Err(LinkError::NotFound);
        }
        let (sender, notifications) = mpsc::channel(64);
        state.notifications = Some(sender);
        Ok(OpenedLink {
            service: state.service.clone(),
            notifications,
        })
    }

    async fn send(&mut self, frame: &[u8]) -> Result<(), LinkError> {
        let mut state = self.lock();
        if state.notifications.is_none() {
            return Err(LinkError::Failed("not linked".into()));
        }
        state.receive(frame);
        Ok(())
    }

    async fn close(&mut self) {
        self.lock().notifications = None;
    }
}
