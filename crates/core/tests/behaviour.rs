//! The core seen from outside: Actions in, Snapshots out, frames on a fake Speaker Link.

use std::time::Duration;

use deskmate_core::{
    Action, Controller, FakeHandle, FakeSpeaker, LinkState, M60, Message, SmartLightValue,
    Snapshot, Store, run,
};
use deskmate_protocol::{Frame, Opcode, Request};
use tokio::sync::{mpsc, watch};
use tokio::time::sleep;

const RECORDING: &str = include_str!("fixtures/m60-community.jsonl");

struct App {
    speaker: FakeHandle,
    actions: mpsc::Sender<Action>,
    snapshots: watch::Receiver<Snapshot>,
}

impl App {
    async fn start(speaker: FakeSpeaker) -> App {
        Self::start_with(speaker, Store::in_memory()).await
    }

    async fn start_with(speaker: FakeSpeaker, store: Store) -> App {
        let handle = speaker.handle();
        let (actions, action_rx) = mpsc::channel(16);
        let (snapshot_tx, snapshots) = watch::channel(Snapshot::default());
        tokio::spawn(run(speaker, Controller::new(store), action_rx, snapshot_tx));
        let app = App {
            speaker: handle,
            actions,
            snapshots,
        };
        app.wait(Duration::from_millis(100)).await;
        app
    }

    async fn m60() -> App {
        Self::start(FakeSpeaker::from_recording(M60.service, RECORDING)).await
    }

    async fn wait(&self, time: Duration) {
        sleep(time).await;
    }

    async fn act(&self, action: Action) {
        self.actions.send(action).await.expect("core is running");
        self.wait(Duration::from_millis(10)).await;
    }

    fn now(&self) -> Snapshot {
        self.snapshots.borrow().clone()
    }

    fn preset(&self) -> (u8, bool) {
        let preset = self.now().preset.expect("preset read");
        (preset.value, preset.pending)
    }

    fn gains(&self) -> Vec<f32> {
        self.now().bands.iter().map(|b| b.gain_db).collect()
    }

    /// Frames that change the Speaker.
    fn writes(&self) -> Vec<Vec<u8>> {
        let is_setter = |frame: &Vec<u8>| {
            let opcode = Frame::decode(frame).expect("valid frame").opcode;
            [
                Opcode::SET_BAND,
                Opcode::SET_INPUT,
                Opcode::SET_VOLUME,
                Opcode::SET_SMART_LIGHT,
                Opcode::SET_PRESET,
            ]
            .contains(&opcode)
        };
        self.speaker
            .received()
            .into_iter()
            .filter(is_setter)
            .collect()
    }
}

const SECOND: Duration = Duration::from_secs(1);

#[tokio::test(start_paused = true)]
async fn opens_the_link_and_shows_the_speaker() {
    let app = App::m60().await;
    let s = app.now();
    assert_eq!(s.link, LinkState::Linked);
    let speaker = s.speaker.unwrap();
    assert_eq!(speaker.model, Some("M60"));
    assert_eq!(speaker.name.as_deref(), Some("EDIFIER M60"));
    assert_eq!(speaker.firmware.as_deref(), Some("2.4.1"));
    assert!(speaker.verified);
    assert_eq!(s.presets.len(), 5);
    assert_eq!(app.preset(), (4, false));
    assert_eq!(app.gains(), [0.0; 6]);
    assert_eq!(s.volume.unwrap().value, 1);
    assert_eq!(s.volume_max, 16);
    assert_eq!(s.input.unwrap().value, 1);
    assert_eq!(
        s.smart_light.unwrap().value,
        SmartLightValue {
            timer: 1,
            sensitivity: 1
        }
    );
    assert!(app.writes().is_empty(), "starting up changes nothing");
}

#[tokio::test(start_paused = true)]
async fn a_preset_is_confirmed_by_read_back() {
    let app = App::m60().await;
    app.act(Action::SetPreset { preset: 2 }).await;
    assert_eq!(app.preset(), (2, false));
    assert_eq!(app.writes(), [Request::SetPreset(2).encode()]);
}

#[tokio::test(start_paused = true)]
async fn an_acknowledged_but_ignored_write_snaps_back() {
    let app = App::m60().await;
    app.speaker.ignore_writes(true);
    app.act(Action::SetPreset { preset: 0 }).await;
    assert_eq!(app.preset(), (0, true));
    app.wait(3 * SECOND).await;
    assert_eq!(app.preset(), (4, false));
    assert_eq!(app.now().message, Some(Message::PresetFailed));
}

#[tokio::test(start_paused = true)]
async fn a_band_edit_switches_to_customized_first_and_keeps_frequency_and_q() {
    let app = App::m60().await;
    app.act(Action::SetPreset { preset: 0 }).await;
    app.speaker.clear_received();
    app.act(Action::SetBandGain {
        index: 0,
        gain_db: 0.5,
    })
    .await;
    // The second frame is the community reference's own "band 0 to +0.5 dB".
    assert_eq!(
        app.writes(),
        [
            Request::SetPreset(4).encode(),
            vec![0xAA, 0xEC, 0x44, 0, 6, 0, 0, 0, 0x3E, 7, 7, 0x2C],
        ]
    );
    assert_eq!(app.preset(), (4, false));
    assert_eq!(app.gains(), [0.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
}

#[tokio::test(start_paused = true)]
async fn band_gain_is_clamped_and_reset_flattens() {
    let app = App::m60().await;
    app.act(Action::SetBandGain {
        index: 1,
        gain_db: 9.0,
    })
    .await;
    app.act(Action::SetBandGain {
        index: 2,
        gain_db: -9.0,
    })
    .await;
    assert_eq!(app.gains()[1..3], [3.0, -3.0]);
    app.act(Action::ResetEq).await;
    assert_eq!(app.gains(), [0.0; 6]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_band_edit_restores_the_shown_value() {
    let app = App::m60().await;
    app.speaker.ignore_writes(true);
    app.act(Action::SetBandGain {
        index: 3,
        gain_db: 2.0,
    })
    .await;
    assert!(app.now().bands[3].pending);
    app.wait(3 * SECOND).await;
    assert_eq!(app.gains()[3], 0.0);
    assert_eq!(app.now().message, Some(Message::BandFailed));
}

#[tokio::test(start_paused = true)]
async fn saved_curves_apply_rename_and_survive_a_restart() {
    let folder = std::env::temp_dir().join(format!("deskmate-test-{}", std::process::id()));
    let file = folder.join("deskmate.json");
    let _ = std::fs::remove_dir_all(&folder);

    let app = App::start_with(FakeSpeaker::m60(), Store::open(file.clone()).unwrap()).await;
    app.act(Action::SetBandGain {
        index: 0,
        gain_db: 2.0,
    })
    .await;
    let save = |name: &str| Action::SaveCurve { name: name.into() };
    app.act(save("Night")).await;
    app.act(save("Night")).await;
    assert_eq!(app.now().message, Some(Message::CurveNameTaken));
    app.act(save("  ")).await;
    assert_eq!(app.now().message, Some(Message::CurveNameEmpty));
    app.act(Action::RenameCurve {
        name: "Night".into(),
        new_name: "Late".into(),
    })
    .await;

    // A fresh start: the Speaker is on another Preset with a flat curve.
    let again = App::start_with(FakeSpeaker::m60(), Store::open(file.clone()).unwrap()).await;
    assert_eq!(again.now().saved_curves, ["Late"]);
    again.act(Action::SetPreset { preset: 0 }).await;
    again
        .act(Action::ApplyCurve {
            name: "Late".into(),
        })
        .await;
    again.wait(SECOND).await;
    assert_eq!(again.preset(), (4, false));
    assert_eq!(again.gains(), [2.0, 0.0, 0.0, 0.0, 0.0, 0.0]);

    let m90 = App::start_with(FakeSpeaker::m90(), Store::open(file.clone()).unwrap()).await;
    assert!(m90.now().saved_curves.is_empty(), "curves are per model");

    again
        .act(Action::DeleteCurve {
            name: "Late".into(),
        })
        .await;
    assert!(Store::open(file).unwrap().curves("M60").is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test(start_paused = true)]
async fn turning_the_knob_updates_the_volume() {
    let app = App::m60().await;
    app.speaker.turn_knob(9);
    app.wait(Duration::from_millis(10)).await;
    assert_eq!(app.now().volume.unwrap().value, 9);
    app.act(Action::SetVolume { volume: 200 }).await;
    assert_eq!(app.now().volume.unwrap().value, 16);
}

#[tokio::test(start_paused = true)]
async fn input_source_waits_for_a_slow_switch() {
    let app = App::m60().await;
    app.speaker.set_input_delay(Duration::from_millis(2500));
    app.act(Action::SetInput { source: 2 }).await;
    app.wait(2 * SECOND).await;
    let input = app.now().input.unwrap();
    assert_eq!((input.value, input.pending), (2, true));
    app.wait(2 * SECOND).await;
    let input = app.now().input.unwrap();
    assert_eq!((input.value, input.pending), (2, false));
    assert_eq!(app.now().message, None);
}

#[tokio::test(start_paused = true)]
async fn input_source_that_never_settles_shows_the_real_one() {
    let app = App::m60().await;
    app.speaker.ignore_writes(true);
    app.act(Action::SetInput { source: 3 }).await;
    app.wait(4 * SECOND).await;
    assert_eq!(app.now().input.unwrap().value, 1);
    assert_eq!(app.now().message, Some(Message::InputFailed));
}

#[tokio::test(start_paused = true)]
async fn smart_light_is_written_as_one_and_read_back() {
    let app = App::m60().await;
    app.act(Action::SetSmartLight {
        timer: 3,
        sensitivity: 1,
    })
    .await;
    // The community reference's frame for "always on, normal".
    assert_eq!(app.writes(), [vec![0xAA, 0xEC, 0x85, 0, 3, 3, 3, 1, 0x25]]);
    let light = app.now().smart_light.unwrap();
    assert_eq!((light.value.timer, light.pending), (3, false));
}

#[tokio::test(start_paused = true)]
async fn cycling_follows_profile_order_and_wraps() {
    let app = App::m60().await;
    app.act(Action::CyclePreset).await;
    assert_eq!(app.preset().0, 0);
    app.act(Action::CyclePreset).await;
    assert_eq!(app.preset().0, 1);
    for expected in [2, 3, 1] {
        app.act(Action::CycleInput).await;
        app.wait(SECOND).await;
        assert_eq!(app.now().input.unwrap().value, expected);
    }
}

#[tokio::test(start_paused = true)]
async fn equal_hotkeys_are_reported_as_a_clash() {
    let app = App::m60().await;
    app.act(Action::SetHotkeys {
        preset: "Ctrl+F1".into(),
        input: "ctrl+f1".into(),
    })
    .await;
    assert_eq!(app.now().message, Some(Message::HotkeyClash));
    assert_eq!(app.now().hotkeys.preset, "Ctrl+Alt+P");
}

#[tokio::test(start_paused = true)]
async fn reconnects_after_the_speaker_goes_away() {
    let app = App::m60().await;
    app.speaker.set_powered(false);
    app.wait(Duration::from_millis(10)).await;
    assert_eq!(app.now().link, LinkState::Reconnecting);
    assert_eq!(app.now().preset, None);
    app.wait(120 * SECOND).await;
    assert_eq!(app.now().link, LinkState::Reconnecting);
    app.speaker.set_powered(true);
    app.wait(31 * SECOND).await;
    assert_eq!(app.now().link, LinkState::Linked);
    assert_eq!(app.preset(), (4, false));
}

#[tokio::test(start_paused = true)]
async fn release_lets_go_until_taken_back() {
    let app = App::m60().await;
    app.act(Action::Release).await;
    assert_eq!(app.now().link, LinkState::Released);
    app.wait(300 * SECOND).await;
    assert!(!app.speaker.is_linked(), "no reconnect after a Release");
    app.act(Action::TakeBack).await;
    assert_eq!(app.now().link, LinkState::Linked);
}

#[tokio::test(start_paused = true)]
async fn a_speaker_that_is_not_there_is_not_found_until_it_appears() {
    let speaker = FakeSpeaker::m60();
    speaker.handle().set_powered(false);
    let app = App::start(speaker).await;
    assert_eq!(app.now().link, LinkState::NotFound);
    app.speaker.set_powered(true);
    app.wait(31 * SECOND).await;
    assert_eq!(app.now().link, LinkState::Linked);
}

#[tokio::test(start_paused = true)]
async fn an_unknown_speaker_is_only_ever_queried() {
    let unknown = "48091234-1a48-11e9-ab14-d663bd873d93";
    let app = App::start(FakeSpeaker::m60().with_service(unknown)).await;
    for action in [
        Action::SetPreset { preset: 0 },
        Action::CyclePreset,
        Action::CycleInput,
        Action::SetBandGain {
            index: 0,
            gain_db: 1.0,
        },
        Action::ResetEq,
        Action::SetVolume { volume: 3 },
        Action::SetInput { source: 2 },
        Action::SetSmartLight {
            timer: 0,
            sensitivity: 0,
        },
        Action::SaveCurve { name: "x".into() },
    ] {
        app.act(action).await;
    }
    assert!(app.writes().is_empty());
    let s = app.now();
    assert_eq!(s.speaker.unwrap().model, None);
    let report = s.report.unwrap();
    assert!(
        report.contains("EDIFIER M60") && report.contains("62 Hz=6"),
        "{report}"
    );
}

#[tokio::test(start_paused = true)]
async fn an_m90_has_nine_unverified_bands_and_its_own_frames() {
    let app = App::start(FakeSpeaker::m90()).await;
    assert!(!app.now().speaker.unwrap().verified);
    assert_eq!(app.now().bands.len(), 9);
    assert_eq!(app.now().volume_max, 50);
    assert_eq!(app.now().smart_light, None);
    app.act(Action::SetBandGain {
        index: 0,
        gain_db: 0.5,
    })
    .await;
    app.act(Action::SetInput { source: 5 }).await;
    // Both as written in the community M90 reference.
    assert_eq!(
        app.writes(),
        [
            Request::SetPreset(3).encode(),
            vec![0xAA, 0xEC, 0x44, 0, 4, 0, 0, 0x3E, 7, 0x23],
            vec![0xAA, 0xEC, 0x62, 0, 2, 0x1D, 5, 0x1C],
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_lost_first_reply_is_asked_for_again() {
    let speaker = FakeSpeaker::m60();
    speaker.handle().lose_next_reply(Opcode::QUERY_EQ);
    let app = App::start(speaker).await;
    assert!(app.gains().is_empty());
    app.wait(3 * SECOND).await;
    assert_eq!(app.gains().len(), 6);
}

#[tokio::test(start_paused = true)]
async fn a_burst_of_edits_to_one_band_sends_only_the_latest() {
    let app = App::m60().await;
    app.speaker.clear_received();
    for gain_db in [0.5, 1.0, 1.5] {
        app.actions
            .try_send(Action::SetBandGain { index: 0, gain_db })
            .unwrap();
    }
    app.wait(SECOND).await;
    assert_eq!(app.writes().len(), 1);
    assert_eq!(app.gains()[0], 1.5);
}
