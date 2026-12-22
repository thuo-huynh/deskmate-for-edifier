use std::time::Duration;

use deskmate_protocol::{Reassembler, parse_event};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};

use crate::bridge::{Action, LinkState, Snapshot};
use crate::controller::Controller;
use crate::link::{Connection, SpeakerLink};

const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(30);

struct Open {
    notifications: mpsc::Receiver<Vec<u8>>,
    frames: Reassembler,
}

/// Holds the Speaker Link while the app runs (ADR 0001), reconnecting with backoff, until every
/// sender of `actions` is gone.
pub async fn run<L: SpeakerLink>(
    mut link: L,
    mut controller: Controller,
    mut actions: mpsc::Receiver<Action>,
    snapshots: watch::Sender<Snapshot>,
) {
    let mut open: Option<Open> = None;
    let mut retry_at = Instant::now();
    let mut delay = FIRST_RETRY;
    let mut dropped_from = LinkState::NotFound;

    loop {
        publish(&snapshots, &controller);

        // `None` is a tick or a notification already dealt with.
        let action = if let Some(connection) = &mut open {
            let mut lost = false;
            while let Some(request) = controller.next_request() {
                if link.send(&request.encode()).await.is_err() {
                    lost = true;
                    break;
                }
            }
            let deadline = controller.next_deadline();
            let mut action = None;
            if !lost {
                tokio::select! {
                    chunk = connection.notifications.recv() => match chunk {
                        Some(chunk) => {
                            for frame in connection.frames.feed(&chunk) {
                                if let Some(event) = parse_event(&frame) {
                                    controller.event(event);
                                }
                            }
                        }
                        None => lost = true,
                    },
                    received = actions.recv() => match received {
                        Some(received) => action = Some(received),
                        None => break,
                    },
                    () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                        controller.tick(Instant::now());
                    }
                }
            }
            if lost {
                link.close().await;
                open = None;
                dropped_from = LinkState::Reconnecting;
                delay = FIRST_RETRY;
                retry_at = Instant::now() + delay;
                controller.unlinked(LinkState::Reconnecting);
            }
            action
        } else if controller.link_state() == LinkState::Released {
            match actions.recv().await {
                Some(action) => Some(action),
                None => break,
            }
        } else {
            tokio::select! {
                received = actions.recv() => match received {
                    Some(action) => Some(action),
                    None => break,
                },
                () = sleep_until(retry_at) => {
                    let (result, interrupted) = attempt(&mut link, &mut controller, &mut actions, &snapshots).await;
                    match result {
                        Some(Ok(connection)) => {
                            controller.linked(&connection.service);
                            open = Some(Open {
                                notifications: connection.notifications,
                                frames: Reassembler::default(),
                            });
                        }
                        Some(Err(_)) => {
                            link.close().await;
                            controller.unlinked(dropped_from);
                            retry_at = Instant::now() + delay;
                            delay = (delay * 2).min(LONGEST_RETRY);
                        }
                        None if interrupted.is_none() => break,
                        None => {}
                    }
                    interrupted
                }
            }
        };

        match action {
            Some(Action::Release) => {
                link.close().await;
                open = None;
                controller.unlinked(LinkState::Released);
            }
            Some(Action::TakeBack) if open.is_none() => {
                dropped_from = LinkState::NotFound;
                delay = FIRST_RETRY;
                retry_at = Instant::now();
                controller.unlinked(LinkState::Searching);
            }
            Some(action) => controller.action(action, Instant::now()),
            None => {}
        }
    }
    link.close().await;
}

/// One attempt to open the link, still serving actions. Stops early on `Release`, returned as the
/// second value; `(None, None)` means the app is closing.
async fn attempt<L: SpeakerLink>(
    link: &mut L,
    controller: &mut Controller,
    actions: &mut mpsc::Receiver<Action>,
    snapshots: &watch::Sender<Snapshot>,
) -> (
    Option<Result<Connection, crate::link::LinkError>>,
    Option<Action>,
) {
    let opening = link.open();
    tokio::pin!(opening);
    loop {
        tokio::select! {
            result = &mut opening => return (Some(result), None),
            received = actions.recv() => match received {
                Some(Action::Release) => return (None, Some(Action::Release)),
                Some(action) => {
                    controller.action(action, Instant::now());
                    publish(snapshots, controller);
                }
                None => return (None, None),
            },
        }
    }
}

fn publish(snapshots: &watch::Sender<Snapshot>, controller: &Controller) {
    let next = controller.snapshot();
    snapshots.send_if_modified(|current| {
        let changed = *current != next;
        if changed {
            *current = next;
        }
        changed
    });
}
