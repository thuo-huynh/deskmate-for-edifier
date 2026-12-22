//! The tray icon and its menu.

use deskmate_core::{Action, LinkState};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

use crate::i18n::{Strings, strings};
use crate::view::View;

const ID: &str = "deskmate";

/// What the menu and the icon depend on; rebuilt only when this changes.
#[derive(Debug, Clone, PartialEq)]
pub struct TrayModel {
    pub tooltip: String,
    pub status: String,
    /// Label, checked, menu id.
    pub presets: Vec<(String, bool, String)>,
    pub inputs: Vec<(String, bool, String)>,
    /// Release or Take back.
    pub link_item: (String, &'static str),
    pub open: &'static str,
    pub quit: &'static str,
    pub icon: LinkState,
}

pub fn model(view: &View) -> TrayModel {
    let s: &Strings = strings(view.shown_language);
    let snapshot = &view.snapshot;
    let state = match snapshot.link {
        LinkState::Linked => s.linked,
        LinkState::Searching => s.searching,
        LinkState::Reconnecting => s.reconnecting,
        LinkState::Released => s.released,
        LinkState::NotFound => s.not_found,
    };
    let speaker = snapshot.speaker.as_ref().and_then(|i| i.model);
    let status = match speaker {
        Some(model) => format!("Edifier {model} · {state}"),
        None => format!("Deskmate · {state}"),
    };
    let active = |setting: &Option<deskmate_core::Setting<u8>>| setting.map(|s| s.value);
    let presets = snapshot
        .presets
        .iter()
        .map(|c| {
            (
                s.preset_name(c.name).to_string(),
                active(&snapshot.preset) == Some(c.id),
                format!("preset:{}", c.id),
            )
        })
        .collect();
    let inputs = snapshot
        .inputs
        .iter()
        .map(|c| {
            (
                c.name.to_string(),
                active(&snapshot.input) == Some(c.id),
                format!("input:{}", c.id),
            )
        })
        .collect();
    let link_item = if snapshot.link == LinkState::Released {
        (s.take_back.to_string(), "take_back")
    } else {
        (s.release.to_string(), "release")
    };
    TrayModel {
        tooltip: status.clone(),
        status,
        presets,
        inputs,
        link_item,
        open: s.open,
        quit: s.quit,
        icon: snapshot.link,
    }
}

/// The [`Action`] a menu id stands for.
pub fn action(id: &str) -> Option<Action> {
    if id == "release" {
        return Some(Action::Release);
    }
    if id == "take_back" {
        return Some(Action::TakeBack);
    }
    let (kind, value) = id.split_once(':')?;
    let value = value.parse().ok()?;
    match kind {
        "preset" => Some(Action::SetPreset { preset: value }),
        "input" => Some(Action::SetInput { source: value }),
        _ => None,
    }
}

fn menu(app: &AppHandle, model: &TrayModel) -> tauri::Result<Menu<Wry>> {
    let item =
        |id: &str, label: &str, enabled| MenuItem::with_id(app, id, label, enabled, None::<&str>);
    let mut items: Vec<Box<dyn IsMenuItem<Wry>>> = vec![
        Box::new(item("status", &model.status, false)?),
        Box::new(PredefinedMenuItem::separator(app)?),
    ];
    for group in [&model.presets, &model.inputs] {
        for (label, checked, id) in group {
            let check = CheckMenuItem::with_id(app, id, label, true, *checked, None::<&str>)?;
            items.push(Box::new(check));
        }
        if !group.is_empty() {
            items.push(Box::new(PredefinedMenuItem::separator(app)?));
        }
    }
    items.push(Box::new(item(model.link_item.1, &model.link_item.0, true)?));
    items.push(Box::new(item("open", model.open, true)?));
    items.push(Box::new(item("quit", model.quit, true)?));
    let refs: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|i| i.as_ref()).collect();
    Menu::with_items(app, &refs)
}

/// The app icon, with an amber dot while there is no link, grey and struck through once released.
fn icon(state: LinkState) -> Image<'static> {
    const SIZE: usize = 32;
    let released = state == LinkState::Released;
    let searching = !matches!(state, LinkState::Linked | LinkState::Released);
    let fill: [u8; 4] = if released {
        [138, 138, 138, 255]
    } else {
        [30, 230, 160, 255]
    };
    let mut pixels = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let distance = |cx: f32, cy: f32| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let bar = [(10.0, 13.0, 19.0), (16.0, 8.0, 24.0), (22.0, 12.0, 20.0)]
                .iter()
                .any(|&(bx, top, bottom)| distance(bx, py.clamp(top, bottom)) <= 1.4);
            let mut colour = [0, 0, 0, 0];
            if distance(16.0, 16.0) <= 16.0 {
                colour = if bar { [0, 0, 0, 255] } else { fill };
            }
            if released && (px + py - 32.0).abs() <= 2.0 && (5.0..=27.0).contains(&px) {
                colour = [0, 0, 0, 255];
            }
            if searching && distance(25.0, 25.0) <= 7.0 {
                colour = if distance(25.0, 25.0) <= 5.0 {
                    [255, 193, 77, 255]
                } else {
                    [18, 18, 18, 255]
                };
            }
            pixels[(y * SIZE + x) * 4..][..4].copy_from_slice(&colour);
        }
    }
    Image::new_owned(pixels, SIZE as u32, SIZE as u32)
}

pub fn create(app: &AppHandle, model: &TrayModel) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(icon(model.icon))
        .tooltip(&model.tooltip)
        .menu(&menu(app, model)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => crate::show_window(app),
            "quit" => app.exit(0),
            id => {
                if let Some(action) = action(id) {
                    crate::send(app, action);
                    crate::redraw_tray(app);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn update(app: &AppHandle, model: &TrayModel) {
    let Some(tray) = app.tray_by_id(ID) else {
        return;
    };
    let _ = tray.set_icon(Some(icon(model.icon)));
    let _ = tray.set_tooltip(Some(&model.tooltip));
    if let Ok(menu) = menu(app, model) {
        let _ = tray.set_menu(Some(menu));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{Platform, view};
    use deskmate_core::{Choice, Language, Setting, Snapshot};

    fn shown(snapshot: Snapshot) -> TrayModel {
        model(&view(
            snapshot,
            Platform {
                system_language: Language::En,
                autostart: false,
                hotkey_unavailable: false,
                demo: false,
            },
        ))
    }

    #[test]
    fn menu_marks_the_active_preset_and_offers_release() {
        let tray = shown(Snapshot {
            link: LinkState::Linked,
            presets: vec![
                Choice {
                    id: 0,
                    name: "Music",
                },
                Choice {
                    id: 2,
                    name: "Game",
                },
            ],
            preset: Some(Setting {
                value: 2,
                pending: false,
            }),
            ..Snapshot::default()
        });
        assert_eq!(
            tray.presets,
            [
                ("Music".into(), false, "preset:0".into()),
                ("Game".into(), true, "preset:2".into())
            ]
        );
        assert_eq!(tray.link_item.1, "release");
    }

    #[test]
    fn a_released_speaker_offers_take_back() {
        let tray = shown(Snapshot {
            link: LinkState::Released,
            ..Snapshot::default()
        });
        assert_eq!(action(tray.link_item.1), Some(Action::TakeBack));
    }

    #[test]
    fn menu_ids_become_actions() {
        assert_eq!(action("preset:3"), Some(Action::SetPreset { preset: 3 }));
        assert_eq!(action("input:2"), Some(Action::SetInput { source: 2 }));
        assert_eq!(action("status"), None);
    }
}
