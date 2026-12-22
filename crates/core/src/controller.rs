//! The Speaker's state and the writes waiting to be read back. No I/O: the runner feeds it events
//! and the time, and sends whatever it puts in the outbox.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use deskmate_protocol::{BandRecord, CustomEq, Event, Frame, Opcode, Request, parse_event};
use tokio::time::Instant;

use crate::bridge::{
    Action, BandView, Choice, LinkState, Message, Setting, SmartLightValue, Snapshot, SpeakerInfo,
};
use crate::profile::{SpeakerProfile, profile_for_service};
use crate::store::{SavedCurve, Store};

const CONFIRM_TIMEOUT: Duration = Duration::from_secs(2);
const REQUERY_EVERY: Duration = Duration::from_millis(500);
/// The Speaker needs about 3 seconds before an Input Source reads back.
const INPUT_TIMEOUT: Duration = Duration::from_millis(3500);
const INPUT_REQUERY_EVERY: Duration = Duration::from_secs(1);
/// Bluetooth may lose a reply, so anything still unread after connecting is asked for again.
const RETRY_UNREAD_AFTER: Duration = Duration::from_secs(2);
const UNREAD_RETRIES: u8 = 3;
/// The last read-back after a write timed out gets this long to arrive.
const LAST_CHANCE: Duration = Duration::from_millis(500);
const SMART_LIGHT_INDEX: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Write {
    Preset(u8),
    Band { index: usize, gain: u8 },
    Volume(u8),
    Input(u8),
    SmartLight(SmartLightValue),
}

impl Write {
    /// A newer write with the same target replaces the older one.
    fn same_target(&self, other: &Write) -> bool {
        match (self, other) {
            (Write::Band { index: a, .. }, Write::Band { index: b, .. }) => a == b,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }

    fn query(&self) -> Request {
        match self {
            Write::Preset(_) => Request::Preset,
            Write::Band { .. } => Request::CustomEq,
            Write::Volume(_) => Request::Volume,
            Write::Input(_) => Request::Input,
            Write::SmartLight(_) => Request::SmartLight,
        }
    }

    fn timing(&self) -> (Duration, Duration) {
        match self {
            Write::Input(_) => (INPUT_TIMEOUT, INPUT_REQUERY_EVERY),
            _ => (CONFIRM_TIMEOUT, REQUERY_EVERY),
        }
    }

    fn failure(&self) -> Message {
        match self {
            Write::Preset(_) => Message::PresetFailed,
            Write::Band { .. } => Message::BandFailed,
            Write::Volume(_) => Message::VolumeFailed,
            Write::Input(_) => Message::InputFailed,
            Write::SmartLight(_) => Message::SmartLightFailed,
        }
    }
}

#[derive(Debug)]
struct Pending {
    write: Write,
    deadline: Instant,
    requery_at: Instant,
    last_chance: bool,
}

/// What the Speaker last reported.
#[derive(Debug, Default)]
struct Reported {
    name: Option<String>,
    firmware: Option<String>,
    capabilities: Option<Vec<u8>>,
    preset: Option<u8>,
    eq: Option<CustomEq>,
    volume: Option<u8>,
    input: Option<u8>,
    smart_light: Option<SmartLightValue>,
}

#[derive(Debug)]
pub struct Controller {
    store: Store,
    link: LinkState,
    /// `None` while linked means an Unknown Speaker.
    profile: Option<&'static SpeakerProfile>,
    reported: Reported,
    pending: Vec<Pending>,
    outbox: VecDeque<Request>,
    /// When to ask again for what has not been read, and how often that is left.
    unread: Option<(Instant, u8)>,
    /// Payload of each reply as received, for an Unknown Speaker's report.
    replies: BTreeMap<u8, Vec<u8>>,
    message: Option<Message>,
}

impl Controller {
    pub fn new(store: Store) -> Self {
        Controller {
            store,
            link: LinkState::Searching,
            profile: None,
            reported: Reported::default(),
            pending: Vec::new(),
            outbox: VecDeque::new(),
            unread: None,
            replies: BTreeMap::new(),
            message: None,
        }
    }

    pub fn link_state(&self) -> LinkState {
        self.link
    }

    pub(crate) fn linked(&mut self, service: &str, now: Instant) {
        self.forget_speaker();
        self.link = LinkState::Linked;
        self.profile = profile_for_service(service);
        self.ask_unread();
        self.unread = Some((now + RETRY_UNREAD_AFTER, UNREAD_RETRIES));
    }

    fn ask_unread(&mut self) {
        let r = &self.reported;
        let mut queries = vec![
            (r.name.is_none(), Request::Name),
            (r.firmware.is_none(), Request::Firmware),
            (r.capabilities.is_none(), Request::Capabilities),
            (r.preset.is_none(), Request::Preset),
            (r.eq.is_none(), Request::CustomEq),
        ];
        if let Some(profile) = self.profile {
            queries.push((r.volume.is_none(), Request::Volume));
            queries.push((r.input.is_none(), Request::Input));
            if profile.smart_light {
                queries.push((r.smart_light.is_none(), Request::SmartLight));
            }
        }
        for (unread, query) in queries {
            if unread {
                self.send(query);
            }
        }
    }

    /// The link is not open: after a failed attempt, a drop or a Release.
    pub(crate) fn unlinked(&mut self, state: LinkState) {
        self.forget_speaker();
        self.link = state;
    }

    fn forget_speaker(&mut self) {
        self.profile = None;
        self.reported = Reported::default();
        self.pending.clear();
        self.outbox.clear();
        self.unread = None;
        self.replies.clear();
    }

    /// The only way anything reaches the Speaker. An Unknown Speaker gets queries only (ADR 0005).
    fn send(&mut self, request: Request) {
        if request.is_query() || self.profile.is_some() {
            // A newer write or a repeated query supersedes the one still waiting, so dragging a
            // fader cannot build a backlog.
            self.outbox.retain(|queued| !supersedes(&request, queued));
            self.outbox.push_back(request);
        }
    }

    pub(crate) fn next_request(&mut self) -> Option<Request> {
        self.outbox.pop_front()
    }

    pub(crate) fn has_requests(&self) -> bool {
        !self.outbox.is_empty()
    }

    pub(crate) fn frame(&mut self, frame: &Frame) {
        const REPORTED: [u8; 5] = [
            Opcode::NAME,
            Opcode::FIRMWARE,
            Opcode::CAPABILITIES,
            Opcode::QUERY_PRESET,
            Opcode::QUERY_EQ,
        ];
        if self.link != LinkState::Linked {
            return;
        }
        // Only what was asked for: other notifications can name the owner's phone.
        if REPORTED.contains(&frame.opcode) {
            self.replies.insert(frame.opcode, frame.payload.clone());
        }
        if let Some(event) = parse_event(frame) {
            self.event(event);
        }
    }

    fn event(&mut self, event: Event) {
        let answered = match event {
            Event::Name(name) => {
                self.reported.name = Some(name);
                return;
            }
            Event::Firmware(firmware) => {
                self.reported.firmware = Some(firmware);
                return;
            }
            Event::Capabilities(bytes) => {
                self.reported.capabilities = Some(bytes);
                return;
            }
            Event::Preset(preset) => {
                self.reported.preset = Some(preset);
                Request::Preset
            }
            Event::CustomEq(eq) => {
                self.reported.eq = Some(eq);
                Request::CustomEq
            }
            Event::Volume { current, .. } => {
                self.reported.volume = Some(current);
                Request::Volume
            }
            Event::Input { source, .. } => {
                self.reported.input = Some(source);
                Request::Input
            }
            Event::SmartLight {
                timer, sensitivity, ..
            } => {
                self.reported.smart_light = Some(SmartLightValue { timer, sensitivity });
                Request::SmartLight
            }
        };
        let reported = &self.reported;
        self.pending
            .retain(|p| p.write.query() != answered || !confirmed(reported, p.write));
    }

    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.pending
            .iter()
            .map(|p| p.deadline.min(p.requery_at))
            .chain(self.unread.map(|(at, _)| at))
            .min()
    }

    pub(crate) fn tick(&mut self, now: Instant) {
        let mut queries = Vec::new();
        let mut failed = None;
        self.pending.retain_mut(|p| {
            if now >= p.deadline {
                if !p.last_chance {
                    p.last_chance = true;
                    p.deadline = now + LAST_CHANCE;
                    p.requery_at = p.deadline;
                    queries.push(p.write.query());
                    return true;
                }
                failed = Some(p.write.failure());
                return false;
            }
            if now >= p.requery_at {
                p.requery_at = now + p.write.timing().1;
                if !queries.contains(&p.write.query()) {
                    queries.push(p.write.query());
                }
            }
            true
        });
        self.message = failed.or(self.message);
        for query in queries {
            self.send(query);
        }
        if let Some((at, left)) = self.unread
            && now >= at
        {
            self.ask_unread();
            self.unread = (left > 1).then(|| (now + RETRY_UNREAD_AFTER, left - 1));
        }
    }

    fn write(&mut self, write: Write, now: Instant) {
        let Some(profile) = self.profile else { return };
        let request = match write {
            Write::Preset(value) => Request::SetPreset(value),
            Write::Band { index, gain } => {
                let Some(record) = self.band_record(index) else {
                    return;
                };
                Request::SetBand(BandRecord { gain, ..record })
            }
            Write::Volume(value) => Request::SetVolume(value),
            Write::Input(source) => Request::SetInput {
                group: profile.input_group,
                source,
            },
            Write::SmartLight(value) => Request::SetSmartLight {
                index: SMART_LIGHT_INDEX,
                timer: value.timer,
                sensitivity: value.sensitivity,
            },
        };
        self.message = None;
        self.send(request);
        self.send(write.query());
        let (timeout, requery) = write.timing();
        self.pending.retain(|p| !p.write.same_target(&write));
        self.pending.push(Pending {
            write,
            deadline: now + timeout,
            requery_at: now + requery,
            last_chance: false,
        });
    }

    fn band_record(&self, index: usize) -> Option<BandRecord> {
        self.reported.eq.as_ref()?.bands.get(index).copied()
    }

    fn pending_value<T>(&self, pick: impl Fn(Write) -> Option<T>) -> Option<T> {
        self.pending.iter().find_map(|p| pick(p.write))
    }

    fn shown_preset(&self) -> Option<u8> {
        self.pending_value(|w| match w {
            Write::Preset(v) => Some(v),
            _ => None,
        })
        .or(self.reported.preset)
    }

    fn shown_input(&self) -> Option<u8> {
        self.pending_value(|w| match w {
            Write::Input(v) => Some(v),
            _ => None,
        })
        .or(self.reported.input)
    }

    fn shown_gain(&self, index: usize) -> Option<u8> {
        self.pending_value(|w| match w {
            Write::Band { index: i, gain } if i == index => Some(gain),
            _ => None,
        })
        .or_else(|| self.band_record(index).map(|b| b.gain))
    }

    /// Switches to the Preset under which the Custom EQ is heard, then writes the Bands.
    fn write_bands(&mut self, gains: &[(usize, f32)], now: Instant) {
        let Some(profile) = self.profile else { return };
        if gains.iter().any(|(i, _)| self.band_record(*i).is_none()) {
            return;
        }
        if self.shown_preset() != Some(profile.custom_preset) {
            self.write(Write::Preset(profile.custom_preset), now);
        }
        for &(index, gain_db) in gains {
            let gain = profile.gain_code(gain_db);
            self.write(Write::Band { index, gain }, now);
        }
    }

    pub fn action(&mut self, action: Action, now: Instant) {
        match action {
            // The runner owns the link; see `run`.
            Action::Release | Action::TakeBack => {}
            Action::DismissMessage => self.message = None,
            Action::SetLanguage { language } => {
                self.message = self.store.set_language(language).err();
            }
            Action::SetTheme { theme } => self.message = self.store.set_theme(theme).err(),
            Action::SetPreset { preset } => {
                if self.offers(|p| p.presets, preset) {
                    self.write(Write::Preset(preset), now);
                }
            }
            Action::CyclePreset => {
                if let Some(profile) = self.profile
                    && let Some(next) = next_choice(profile.presets, self.shown_preset())
                {
                    self.write(Write::Preset(next), now);
                }
            }
            Action::SetBandGain { index, gain_db } => {
                if gain_db.is_finite() {
                    self.write_bands(&[(index, gain_db)], now);
                }
            }
            Action::ResetEq => {
                let count = self.reported.eq.as_ref().map_or(0, |eq| eq.bands.len());
                let flat: Vec<_> = (0..count).map(|i| (i, 0.0)).collect();
                self.write_bands(&flat, now);
            }
            Action::SetVolume { volume } => {
                if let Some(profile) = self.profile {
                    self.write(Write::Volume(volume.min(profile.volume_max)), now);
                }
            }
            Action::SetInput { source } => {
                if self.offers(|p| p.inputs, source) {
                    self.write(Write::Input(source), now);
                }
            }
            Action::CycleInput => {
                if let Some(profile) = self.profile
                    && let Some(next) = next_choice(profile.inputs, self.shown_input())
                {
                    self.write(Write::Input(next), now);
                }
            }
            Action::SetSmartLight { timer, sensitivity } => {
                if self.profile.is_some_and(|p| p.smart_light) && timer <= 3 && sensitivity <= 2 {
                    let value = SmartLightValue { timer, sensitivity };
                    self.write(Write::SmartLight(value), now);
                }
            }
            Action::SaveCurve { name } => self.save_curve(&name),
            Action::ApplyCurve { name } => self.apply_curve(&name, now),
            Action::RenameCurve { name, new_name } => {
                if let Some(model) = self.model() {
                    let result = self.store.rename_curve(model, &name, &new_name);
                    self.message = result.err();
                }
            }
            Action::DeleteCurve { name } => {
                if let Some(model) = self.model() {
                    self.message = self.store.delete_curve(model, &name).err();
                }
            }
            Action::SetHotkeys { preset, input } => {
                self.message = self.store.set_hotkeys(preset, input).err();
            }
        }
    }

    fn offers(
        &self,
        list: impl Fn(&SpeakerProfile) -> &'static [(u8, &'static str)],
        id: u8,
    ) -> bool {
        self.profile
            .is_some_and(|p| list(p).iter().any(|(i, _)| *i == id))
    }

    fn model(&self) -> Option<&'static str> {
        self.profile.map(|p| p.model)
    }

    fn save_curve(&mut self, name: &str) {
        let Some(profile) = self.profile else { return };
        let gains_db: Option<Vec<f32>> = (0..profile.band_frequencies.len())
            .map(|i| self.shown_gain(i).map(|code| profile.gain_db(code)))
            .collect();
        if let Some(gains_db) = gains_db {
            let curve = SavedCurve {
                name: name.to_string(),
                gains_db,
            };
            self.message = self.store.add_curve(profile.model, curve).err();
        }
    }

    fn apply_curve(&mut self, name: &str, now: Instant) {
        let Some(profile) = self.profile else { return };
        let Some(curve) = self
            .store
            .curves(profile.model)
            .iter()
            .find(|c| c.name == name)
        else {
            return;
        };
        // A hand-edited file must not send one model's curve to another's Bands.
        if curve.gains_db.len() != profile.band_frequencies.len() {
            return;
        }
        let gains: Vec<_> = curve.gains_db.iter().copied().enumerate().collect();
        self.write_bands(&gains, now);
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = Snapshot {
            link: self.link,
            hotkeys: self.store.hotkeys().clone(),
            language: self.store.language(),
            theme: self.store.theme(),
            message: self.message,
            ..Snapshot::default()
        };
        if self.link != LinkState::Linked {
            return snapshot;
        }
        snapshot.speaker = Some(SpeakerInfo {
            model: self.model(),
            name: self.reported.name.clone(),
            firmware: self.reported.firmware.clone(),
            verified: self.profile.is_some_and(|p| p.verified),
        });
        let Some(profile) = self.profile else {
            snapshot.report = Some(self.report());
            return snapshot;
        };
        let choices = |list: &[(u8, &'static str)]| {
            list.iter().map(|&(id, name)| Choice { id, name }).collect()
        };
        let is_pending = |write: Write| self.pending.iter().any(|p| p.write.same_target(&write));
        let setting = |value: Option<u8>, write: Write| {
            value.map(|value| Setting {
                value,
                pending: is_pending(write),
            })
        };
        snapshot.presets = choices(profile.presets);
        snapshot.inputs = choices(profile.inputs);
        snapshot.preset = setting(self.shown_preset(), Write::Preset(0));
        snapshot.input = setting(self.shown_input(), Write::Input(0));
        let volume = self.pending_value(|w| match w {
            Write::Volume(v) => Some(v),
            _ => None,
        });
        snapshot.volume = setting(volume.or(self.reported.volume), Write::Volume(0));
        snapshot.volume_max = profile.volume_max;
        snapshot.max_gain_db = profile.max_gain_db;
        snapshot.gain_step_db = profile.gain_step_db;
        snapshot.bands = self
            .reported
            .eq
            .iter()
            .flat_map(|eq| eq.bands.iter().enumerate())
            .map(|(index, band)| BandView {
                frequency: band.frequency,
                gain_db: profile.gain_db(self.shown_gain(index).unwrap_or(band.gain)),
                pending: is_pending(Write::Band { index, gain: 0 }),
            })
            .collect();
        if profile.smart_light {
            let pending = self.pending_value(|w| match w {
                Write::SmartLight(v) => Some(v),
                _ => None,
            });
            snapshot.smart_light = pending.or(self.reported.smart_light).map(|value| Setting {
                value,
                pending: pending.is_some(),
            });
        }
        snapshot.saved_curves = self
            .store
            .curves(profile.model)
            .iter()
            .map(|c| c.name.clone())
            .collect();
        snapshot
    }

    /// What an Unknown Speaker answered, for the user to share.
    fn report(&self) -> String {
        let r = &self.reported;
        let unread = || "not read".to_string();
        let eq = r.eq.as_ref().map_or_else(unread, |eq| {
            let bands: Vec<String> = eq
                .bands
                .iter()
                .map(|b| format!("{} Hz={}", b.frequency, b.gain))
                .collect();
            format!("format {:02X}, {}", eq.format, bands.join(", "))
        });
        let replies: String = self
            .replies
            .iter()
            .map(|(opcode, payload)| format!("\n  {opcode:02X}: {}", hex(payload)))
            .collect();
        let capabilities = r.capabilities.as_deref().map_or_else(unread, hex);
        format!(
            "Unknown Speaker\nName: {}\nFirmware: {}\nCapabilities: {capabilities}\nPreset: {}\nCustom EQ: {eq}\nReplies:{replies}\n",
            r.name.clone().unwrap_or_else(unread),
            r.firmware.clone().unwrap_or_else(unread),
            r.preset.map_or_else(unread, |p| p.to_string()),
        )
    }
}

fn hex(bytes: &[u8]) -> String {
    let pairs: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    pairs.join(" ")
}

fn supersedes(new: &Request, queued: &Request) -> bool {
    match (new, queued) {
        (Request::SetBand(a), Request::SetBand(b)) => a.index == b.index,
        _ if new.is_query() => new == queued,
        _ => std::mem::discriminant(new) == std::mem::discriminant(queued),
    }
}

fn confirmed(reported: &Reported, write: Write) -> bool {
    match write {
        Write::Preset(value) => reported.preset == Some(value),
        Write::Band { index, gain } => reported
            .eq
            .as_ref()
            .and_then(|eq| eq.bands.get(index))
            .is_some_and(|b| b.gain == gain),
        Write::Volume(value) => reported.volume == Some(value),
        Write::Input(value) => reported.input == Some(value),
        Write::SmartLight(value) => reported.smart_light == Some(value),
    }
}

/// The choice after `current`, wrapping around; `None` until the current one is known.
fn next_choice(choices: &[(u8, &str)], current: Option<u8>) -> Option<u8> {
    let current = current?;
    let at = choices.iter().position(|(id, _)| *id == current)?;
    Some(choices[(at + 1) % choices.len()].0)
}
