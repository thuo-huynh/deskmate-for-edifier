//! What the probe does, separated from Bluetooth so it can run against a pretend Speaker.

use std::time::Duration;

use deskmate_core::recording::{Direction, Record};
use deskmate_core::{LinkError, SpeakerLink, profile_for_service};
use deskmate_protocol::{CustomEq, Event, Reassembler, Request, parse_event};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

/// Queries only: the probe never changes the Speaker.
const QUERIES: [Request; 8] = [
    Request::Name,
    Request::Firmware,
    Request::Capabilities,
    Request::Preset,
    Request::CustomEq,
    Request::Volume,
    Request::Input,
    Request::SmartLight,
];
const ANSWER_WITHIN: Duration = Duration::from_millis(1500);

pub struct Session {
    start: Instant,
    frames: Reassembler,
    pub records: Vec<Record>,
    pub events: Vec<Event>,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            start: Instant::now(),
            frames: Reassembler::default(),
            records: Vec::new(),
            events: Vec::new(),
        }
    }
}

impl Session {
    fn record(&mut self, direction: Direction, bytes: &[u8]) {
        // The connected-device notification and the Bluetooth address identify the owner.
        if matches!(bytes, [0xBB, 0xEC, 0xAD | 0xC8, ..]) {
            return;
        }
        let elapsed = self.start.elapsed().as_millis() as u64;
        self.records.push(Record::new(elapsed, direction, bytes));
    }

    /// Records everything the Speaker says until `until` or until the link drops.
    pub async fn listen(&mut self, from: &mut mpsc::Receiver<Vec<u8>>, until: Instant) {
        while let Ok(Some(chunk)) = timeout_at(until, from.recv()).await {
            self.record(Direction::Rx, &chunk);
            for frame in self.frames.feed(&chunk) {
                self.events.extend(parse_event(&frame));
            }
        }
    }

    pub async fn query_all<L: SpeakerLink>(
        &mut self,
        link: &mut L,
        from: &mut mpsc::Receiver<Vec<u8>>,
    ) -> Result<(), LinkError> {
        for query in QUERIES {
            let bytes = query.encode();
            link.send(&bytes).await?;
            self.record(Direction::Tx, &bytes);
            self.listen(from, Instant::now() + ANSWER_WITHIN).await;
        }
        Ok(())
    }

    pub fn recording(&self) -> String {
        self.records
            .iter()
            .map(|r| serde_json::to_string(r).expect("a record is plain data") + "\n")
            .collect()
    }

    /// What was read, in plain words.
    pub fn summary(&self, service: &str) -> String {
        let profile = profile_for_service(service);
        let last = |pick: &dyn Fn(&Event) -> Option<String>| {
            self.events
                .iter()
                .rev()
                .find_map(pick)
                .unwrap_or_else(|| "no answer".into())
        };
        let name = last(&|e| match e {
            Event::Name(n) => Some(n.clone()),
            _ => None,
        });
        let firmware = last(&|e| match e {
            Event::Firmware(f) => Some(f.clone()),
            _ => None,
        });
        let preset = last(&|e| match e {
            Event::Preset(id) => Some(
                profile
                    .and_then(|p| p.presets.iter().find(|(i, _)| i == id))
                    .map_or_else(|| format!("number {id}"), |(_, name)| name.to_string()),
            ),
            _ => None,
        });
        let eq = last(&|e| match e {
            Event::CustomEq(CustomEq { bands, .. }) => Some(
                bands
                    .iter()
                    .map(|b| match profile {
                        Some(p) => {
                            format!("\n  {:>5} Hz  {:+.1} dB", b.frequency, p.gain_db(b.gain))
                        }
                        None => format!("\n  {:>5} Hz  code {}", b.frequency, b.gain),
                    })
                    .collect(),
            ),
            _ => None,
        });
        let model = profile.map_or("Unknown Speaker", |p| p.model);
        format!(
            "Model: {model}\nName: {name}\nFirmware: {firmware}\nPreset: {preset}\nCustom EQ: {eq}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deskmate_core::{FakeSpeaker, M60, recording};

    #[tokio::test(start_paused = true)]
    async fn reads_prints_and_records_without_changing_anything() {
        let mut speaker = FakeSpeaker::m60();
        let mut connection = speaker.open().await.unwrap();
        let mut session = Session::default();
        session
            .query_all(&mut speaker, &mut connection.notifications)
            .await
            .unwrap();

        let summary = session.summary(M60.service);
        for text in ["M60", "2.4.1", "Customized", "16000 Hz  +0.0 dB"] {
            assert!(summary.contains(text), "{text} missing in:\n{summary}");
        }
        assert!(
            speaker.handle().received().len() == QUERIES.len()
                && QUERIES.iter().all(Request::is_query)
        );

        let records = recording::parse(&session.recording());
        assert_eq!(records.len(), 15, "8 sent, 7 answered");
        // The recording replays as the same Speaker.
        let mut again = FakeSpeaker::from_recording(M60.service, &session.recording());
        let mut connection = again.open().await.unwrap();
        let mut replay = Session::default();
        replay
            .query_all(&mut again, &mut connection.notifications)
            .await
            .unwrap();
        assert_eq!(replay.summary(M60.service), summary);
    }
}
