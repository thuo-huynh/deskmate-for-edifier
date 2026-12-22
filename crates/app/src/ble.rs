//! The Speaker Link over Bluetooth LE (ADR 0004).

use std::time::Duration;

use btleplug::api::{
    Central, CentralEvent, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use deskmate_core::{LinkError, OpenedLink, SpeakerLink, is_connex_service};
use deskmate_protocol::{EDIFIER_COMPANY_ID, Frame, Reassembler, payload_key, xor_payload};
use futures::StreamExt;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, timeout};

const SCAN_FOR: Duration = Duration::from_secs(20);
/// An idle M60 has taken about 30 seconds to accept a opened.
const CONNECT_WITHIN: Duration = Duration::from_secs(35);
const WRITE_WITHIN: Duration = Duration::from_secs(3);
const BETWEEN_WRITES: Duration = Duration::from_millis(60);
const NOTIFY: &str = "48090001-1a48-11e9-ab14-d663bd873d93";
const WRITE: &str = "48090002-1a48-11e9-ab14-d663bd873d93";

/// Services a ConneX Speaker may advertise besides its control service.
const ADVERTISED: [&str; 2] = [
    "0000f600-0000-1000-8000-00805f9b34fb",
    "00004503-0000-1000-8000-00805f9b34fb",
];

#[derive(Default)]
pub struct BleLink {
    /// Kept while linked: dropping it ends btleplug's events, which reads as a disconnect.
    adapter: Option<Adapter>,
    peripheral: Option<Peripheral>,
    write: Option<Characteristic>,
    key: Option<u8>,
    forwarder: Option<JoinHandle<()>>,
}

impl BleLink {
    /// Whether the open Speaker hides its payloads; recordings hold them in the clear.
    pub fn is_obfuscated(&self) -> bool {
        self.key.is_some()
    }
}

fn failed(error: btleplug::Error) -> LinkError {
    LinkError::Failed(error.to_string())
}

/// Peripherals that look like a ConneX Speaker. The control service confirms it after connecting:
/// an idle M60 may advertise no name and no services.
async fn candidates(adapter: &Adapter) -> Result<Vec<(Peripheral, Option<u8>)>, LinkError> {
    let mut found = Vec::new();
    for peripheral in adapter.peripherals().await.map_err(failed)? {
        let Ok(Some(properties)) = peripheral.properties().await else {
            continue;
        };
        let named = [&properties.local_name, &properties.advertisement_name]
            .into_iter()
            .flatten()
            .any(|n| n.to_ascii_uppercase().starts_with("EDIFIER"));
        let advertises = properties.services.iter().any(|uuid| {
            let uuid = uuid.to_string();
            is_connex_service(&uuid) || ADVERTISED.contains(&uuid.as_str())
        });
        let manufacturer = properties.manufacturer_data.get(&EDIFIER_COMPANY_ID);
        if named || advertises || manufacturer.is_some() {
            found.push((peripheral, manufacturer.and_then(|d| payload_key(d))));
        }
    }
    Ok(found)
}

impl BleLink {
    async fn disconnect(&mut self) {
        if let Some(task) = self.forwarder.take() {
            task.abort();
        }
        self.write = None;
        self.key = None;
        if let Some(peripheral) = self.peripheral.take() {
            let _ = peripheral.disconnect().await;
        }
    }

    /// Connects and subscribes. `Ok(None)` if this is not a ConneX Speaker.
    async fn connect(
        &mut self,
        adapter: &Adapter,
        peripheral: Peripheral,
        key: Option<u8>,
    ) -> Result<Option<OpenedLink>, LinkError> {
        // Stored first, so `close` disconnects even if this future is dropped half way.
        self.peripheral = Some(peripheral.clone());
        timeout(CONNECT_WITHIN, async {
            peripheral.connect().await?;
            peripheral.discover_services().await
        })
        .await
        .map_err(|_| LinkError::Failed("connecting took too long".into()))?
        .map_err(failed)?;

        let services = peripheral.services();
        if services.is_empty() {
            return Err(LinkError::Failed(
                "the Speaker offered no services; play something over Bluetooth".into(),
            ));
        }
        let Some(service) = services
            .into_iter()
            .find(|s| is_connex_service(&s.uuid.to_string()))
        else {
            return Ok(None);
        };
        let characteristic = |uuid: &str| {
            service
                .characteristics
                .iter()
                .find(|c| c.uuid.to_string() == uuid)
                .cloned()
                .ok_or_else(|| LinkError::Failed(format!("characteristic {uuid} is missing")))
        };
        let notify = characteristic(NOTIFY)?;
        self.write = Some(characteristic(WRITE)?);
        self.key = key;

        let mut values = peripheral.notifications().await.map_err(failed)?;
        let mut events = adapter.events().await.map_err(failed)?;
        peripheral.subscribe(&notify).await.map_err(failed)?;

        let (sender, notifications) = mpsc::channel(64);
        let id = peripheral.id();
        // Ends, closing the channel, when the Speaker disconnects.
        self.forwarder = Some(tokio::spawn(async move {
            let mut frames = Reassembler::default();
            loop {
                tokio::select! {
                    value = values.next() => {
                        let Some(value) = value else { break };
                        if value.uuid != notify.uuid {
                            continue;
                        }
                        let chunks = match key {
                            None => vec![value.value],
                            Some(key) => frames
                                .feed(&value.value)
                                .into_iter()
                                .map(|f| xor_payload(f, key).encode())
                                .collect(),
                        };
                        for chunk in chunks {
                            if sender.send(chunk).await.is_err() {
                                return;
                            }
                        }
                    }
                    event = events.next() => match event {
                        Some(CentralEvent::DeviceDisconnected(gone)) if gone == id => break,
                        Some(_) => {}
                        None => break,
                    },
                }
            }
        }));
        Ok(Some(OpenedLink {
            service: service.uuid.to_string(),
            notifications,
        }))
    }
}

impl SpeakerLink for BleLink {
    async fn open(&mut self) -> Result<OpenedLink, LinkError> {
        self.close().await;
        let manager = Manager::new().await.map_err(failed)?;
        let adapter = manager
            .adapters()
            .await
            .map_err(failed)?
            .into_iter()
            .next()
            .ok_or_else(|| LinkError::Failed("this computer has no Bluetooth adapter".into()))?;
        // Stored before scanning, so `close` stops the scan if this future is dropped.
        self.adapter = Some(adapter.clone());
        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(failed)?;

        let until = Instant::now() + SCAN_FOR;
        let mut last_error = LinkError::NotFound;
        let mut rejected = Vec::new();
        let outcome = 'scan: loop {
            if Instant::now() >= until {
                break Err(last_error);
            }
            sleep(Duration::from_millis(500)).await;
            for (peripheral, key) in candidates(&adapter).await? {
                if rejected.contains(&peripheral.id()) {
                    continue;
                }
                let id = peripheral.id();
                match self.connect(&adapter, peripheral, key).await {
                    Ok(Some(opened)) => break 'scan Ok(opened),
                    Ok(None) => rejected.push(id),
                    Err(error) => last_error = error,
                }
                self.disconnect().await;
            }
        };
        let _ = adapter.stop_scan().await;
        outcome
    }

    async fn send(&mut self, frame: &[u8]) -> Result<(), LinkError> {
        let (Some(peripheral), Some(write)) = (&self.peripheral, &self.write) else {
            return Err(LinkError::Failed("not linked".into()));
        };
        let wire = match self.key {
            None => frame.to_vec(),
            Some(key) => {
                let frame = Frame::decode(frame).map_err(|e| LinkError::Failed(e.to_string()))?;
                xor_payload(frame, key).encode()
            }
        };
        // A hung write must not keep the app from a Release.
        timeout(
            WRITE_WITHIN,
            peripheral.write(write, &wire, WriteType::WithoutResponse),
        )
        .await
        .map_err(|_| LinkError::Failed("writing took too long".into()))?
        .map_err(failed)?;
        sleep(BETWEEN_WRITES).await;
        Ok(())
    }

    async fn close(&mut self) {
        self.disconnect().await;
        if let Some(adapter) = self.adapter.take() {
            let _ = adapter.stop_scan().await;
        }
    }
}
