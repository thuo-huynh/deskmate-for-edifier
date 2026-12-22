//! Reads a Speaker and records every frame, without changing anything.
//!
//! `deskmate-probe [--listen SECONDS] [--out FILE]`

use std::process::ExitCode;
use std::time::Duration;

use deskmate::BleLink;
use deskmate::probe::Session;
use deskmate_core::{LinkError, SpeakerLink};
use tokio::time::Instant;

fn options() -> Result<(Duration, String), String> {
    let mut listen = 20;
    let mut out = "deskmate-recording.jsonl".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--listen" => listen = value.parse().map_err(|_| "--listen takes seconds")?,
            "--out" => out = value,
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    Ok((Duration::from_secs(listen), out))
}

async fn probe(listen: Duration, out: &str) -> Result<(), String> {
    let mut link = BleLink::default();
    println!("Looking for a Speaker (up to a minute)...");
    let mut connection = link.open().await.map_err(|error| {
        let reason = match error {
            LinkError::NotFound => "No Speaker found.".to_string(),
            other => format!("{other}."),
        };
        format!(
            "{reason}\nTry: turn the Speaker on, play something to it over Bluetooth, and close \
             ConneX on your phone. Then run this again."
        )
    })?;
    println!("Linked.");
    if link.is_obfuscated() {
        println!("This Speaker hides its payloads; the recording holds them in the clear.");
    }

    let mut session = Session::default();
    let asked = session
        .query_all(&mut link, &mut connection.notifications)
        .await;
    if asked.is_ok() {
        println!("\n{}\n", session.summary(&connection.service));
        println!(
            "Listening for {} s: turn the volume knob and press its buttons now.",
            listen.as_secs()
        );
        session
            .listen(&mut connection.notifications, Instant::now() + listen)
            .await;
    }
    link.close().await;

    // Saved even after a failure: half a recording still says what went wrong.
    std::fs::write(out, session.recording()).map_err(|e| format!("cannot write {out}: {e}"))?;
    println!("Saved {} frames to {out}", session.records.len());
    asked.map_err(|e| e.to_string())
}

#[tokio::main]
async fn main() -> ExitCode {
    let result = match options() {
        Ok((listen, out)) => probe(listen, &out).await,
        Err(usage) => Err(usage),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
