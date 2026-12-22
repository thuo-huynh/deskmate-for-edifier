//! Deskmate for Edifier.
//!
//! The window is a Tauri web view running the React UI in `ui/`. This file wires it to the core:
//! the UI calls `view` and `act` and listens for `view` events; the tray and Hotkeys send the same
//! [`Action`]s.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod i18n;
mod tray;
mod view;

use std::sync::Mutex;

use deskmate::BleLink;
use deskmate_core::{
    Action, Controller, FakeSpeaker, Hotkeys, Snapshot, SpeakerLink, Store, Theme,
};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio::sync::{mpsc, watch};

use view::{Platform, View, view};

struct App {
    actions: mpsc::Sender<Action>,
    snapshots: watch::Receiver<Snapshot>,
    platform: Mutex<Platform>,
    /// What was last applied to the system, so it is only redone on a change.
    applied: Mutex<Applied>,
}

#[derive(Default)]
struct Applied {
    tray: Option<tray::TrayModel>,
    hotkeys: Option<Hotkeys>,
    theme: Option<Theme>,
    /// Without a tray icon the window must not hide, or there is no way back.
    has_tray: bool,
}

impl App {
    fn view(&self) -> View {
        let platform = *self.platform.lock().unwrap();
        view(self.snapshots.borrow().clone(), platform)
    }
}

fn send(handle: &AppHandle, action: Action) {
    // A full queue means the user is far ahead of the Speaker; dropping is better than blocking.
    let _ = handle.state::<App>().actions.try_send(action);
}

#[tauri::command(rename = "view")]
fn get_view(app: State<'_, App>) -> View {
    app.view()
}

#[tauri::command]
fn act(action: Action, handle: AppHandle) {
    send(&handle, action);
}

#[tauri::command]
fn set_autostart(on: bool, handle: AppHandle) -> Result<(), String> {
    let launcher = handle.autolaunch();
    let result = if on {
        launcher.enable()
    } else {
        launcher.disable()
    };
    handle.state::<App>().platform.lock().unwrap().autostart =
        launcher.is_enabled().unwrap_or(false);
    publish(&handle);
    result.map_err(|e| e.to_string())
}

/// A native check item ticks itself when clicked, so the menu is redrawn from the Speaker's state.
fn redraw_tray(handle: &AppHandle) {
    handle.state::<App>().applied.lock().unwrap().tray = None;
    publish(handle);
}

/// While the window records a new Hotkey, the current ones must reach it, not fire.
#[tauri::command]
fn capture_hotkey(on: bool, handle: AppHandle) {
    if on {
        let _ = handle.global_shortcut().unregister_all();
    } else {
        handle.state::<App>().applied.lock().unwrap().hotkeys = None;
        publish(&handle);
    }
}

fn show_window(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Registers both Hotkeys; false if the system refused one.
fn register_hotkeys(handle: &AppHandle, hotkeys: &Hotkeys) -> bool {
    let shortcuts = handle.global_shortcut();
    let _ = shortcuts.unregister_all();
    let mut all = true;
    for (keys, action) in [
        (&hotkeys.preset, Action::CyclePreset),
        (&hotkeys.input, Action::CycleInput),
    ] {
        let registered = shortcuts.on_shortcut(keys.as_str(), move |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                send(app, action.clone());
            }
        });
        all &= registered.is_ok();
    }
    all
}

/// Brings the Hotkeys, theme, tray and window up to date with the latest Snapshot. Runs on the
/// main thread only.
fn publish(handle: &AppHandle) {
    let app = handle.state::<App>();
    let hotkeys = app.snapshots.borrow().hotkeys.clone();
    let theme = app.snapshots.borrow().theme;
    let mut applied = app.applied.lock().unwrap();
    if applied.hotkeys.as_ref() != Some(&hotkeys) {
        let ok = register_hotkeys(handle, &hotkeys);
        app.platform.lock().unwrap().hotkey_unavailable = !ok;
        applied.hotkeys = Some(hotkeys);
    }
    if applied.theme != Some(theme) {
        if let Some(w) = handle.get_webview_window("main") {
            let _ = w.set_theme(match theme {
                Theme::System => None,
                Theme::Light => Some(tauri::Theme::Light),
                Theme::Dark => Some(tauri::Theme::Dark),
            });
        }
        applied.theme = Some(theme);
    }
    let view = app.view();
    let model = tray::model(&view);
    if applied.tray.as_ref() != Some(&model) {
        if applied.has_tray {
            tray::update(handle, &model);
        } else if applied.tray.is_none() {
            match tray::create(handle, &model) {
                Ok(()) => applied.has_tray = true,
                Err(e) => eprintln!("tray icon unavailable: {e}"),
            }
        }
        applied.tray = Some(model);
    }
    let _ = handle.emit("view", view);
}

fn start<L: SpeakerLink + 'static>(
    link: L,
    store: Store,
    actions: mpsc::Receiver<Action>,
    snapshots: watch::Sender<Snapshot>,
) {
    let controller = Controller::new(store);
    tauri::async_runtime::spawn(deskmate_core::run(link, controller, actions, snapshots));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let minimized = args.iter().any(|a| a == "--minimized");

    tauri::Builder::default()
        // First, so a second launch only brings up the running window: one Speaker Link.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_view,
            act,
            set_autostart,
            capture_hotkey
        ])
        .setup(move |tauri_app| {
            let handle = tauri_app.handle().clone();
            let (action_sender, actions) = mpsc::channel(1024);
            let (snapshot_sender, mut snapshots) = watch::channel(Snapshot::default());

            let mut store = Store::in_memory();
            if !demo {
                match Store::open(handle.path().app_data_dir()?.join("deskmate.json")) {
                    Ok(opened) => store = opened,
                    Err(e) => {
                        eprintln!("settings unavailable, keeping them in memory: {e}");
                    }
                }
            }
            handle.manage(App {
                actions: action_sender,
                snapshots: snapshots.clone(),
                platform: Mutex::new(Platform {
                    system_language: i18n::system_language(),
                    autostart: handle.autolaunch().is_enabled().unwrap_or(false),
                    hotkey_unavailable: false,
                    demo,
                }),
                applied: Mutex::default(),
            });
            if demo {
                start(FakeSpeaker::m60(), store, actions, snapshot_sender);
            } else {
                start(BleLink::default(), store, actions, snapshot_sender);
            }

            publish(&handle);
            // Without a tray icon a hidden window could not be reached.
            if !minimized || !handle.state::<App>().applied.lock().unwrap().has_tray {
                show_window(&handle);
            }
            tauri::async_runtime::spawn(async move {
                while snapshots.changed().await.is_ok() {
                    let on_main = handle.clone();
                    let _ = handle.run_on_main_thread(move || publish(&on_main));
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<App>().applied.lock().unwrap().has_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Deskmate");
}
