//! Saved Curves and settings in one local JSON file.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::bridge::Message;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedCurve {
    pub name: String,
    pub gains_db: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub preset: String,
    pub input: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            preset: "Ctrl+Alt+P".into(),
            input: "Ctrl+Alt+I".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    En,
    #[default]
    Vi,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Data {
    /// Keyed by model, so a curve is only ever offered to the model it was made on.
    curves: BTreeMap<String, Vec<SavedCurve>>,
    hotkeys: Hotkeys,
    /// `None` follows the system's language.
    language: Option<Language>,
    theme: Theme,
}

#[derive(Debug, Default)]
pub struct Store {
    /// `None` keeps everything in memory (demo mode).
    path: Option<PathBuf>,
    data: Data,
}

impl Store {
    pub fn in_memory() -> Self {
        Store::default()
    }

    /// A missing file is an empty store. An unreadable one is set aside as `*.bad`, not lost.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let data = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(data) => data,
                Err(_) => {
                    std::fs::rename(&path, path.with_extension("bad"))?;
                    Data::default()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e),
        };
        Ok(Store {
            path: Some(path),
            data,
        })
    }

    pub fn curves(&self, model: &str) -> &[SavedCurve] {
        self.data.curves.get(model).map_or(&[], Vec::as_slice)
    }

    pub fn hotkeys(&self) -> &Hotkeys {
        &self.data.hotkeys
    }

    pub fn language(&self) -> Option<Language> {
        self.data.language
    }

    pub fn theme(&self) -> Theme {
        self.data.theme
    }

    pub fn set_language(&mut self, language: Language) -> Result<(), Message> {
        self.change(|data| data.language = Some(language))
    }

    pub fn set_theme(&mut self, theme: Theme) -> Result<(), Message> {
        self.change(|data| data.theme = theme)
    }

    pub fn add_curve(&mut self, model: &str, mut curve: SavedCurve) -> Result<(), Message> {
        curve.name = self.free_name(model, &curve.name, None)?;
        self.change(|data| data.curves.entry(model.into()).or_default().push(curve))
    }

    pub fn rename_curve(&mut self, model: &str, name: &str, new_name: &str) -> Result<(), Message> {
        let new_name = self.free_name(model, new_name, Some(name))?;
        self.change(|data| {
            let curves = data.curves.entry(model.into()).or_default();
            if let Some(curve) = curves.iter_mut().find(|c| c.name == name) {
                curve.name = new_name;
            }
        })
    }

    pub fn delete_curve(&mut self, model: &str, name: &str) -> Result<(), Message> {
        self.change(|data| {
            if let Some(curves) = data.curves.get_mut(model) {
                curves.retain(|c| c.name != name);
            }
        })
    }

    pub fn set_hotkeys(&mut self, preset: String, input: String) -> Result<(), Message> {
        if preset.eq_ignore_ascii_case(&input) {
            return Err(Message::HotkeyClash);
        }
        self.change(|data| data.hotkeys = Hotkeys { preset, input })
    }

    fn free_name(
        &self,
        model: &str,
        name: &str,
        renaming: Option<&str>,
    ) -> Result<String, Message> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Message::CurveNameEmpty);
        }
        let taken = self
            .curves(model)
            .iter()
            .any(|c| c.name == name && Some(name) != renaming);
        if taken {
            return Err(Message::CurveNameTaken);
        }
        Ok(name.to_string())
    }

    /// Applies a change and writes the file; on failure nothing changes.
    fn change(&mut self, apply: impl FnOnce(&mut Data)) -> Result<(), Message> {
        let mut next = self.data.clone();
        apply(&mut next);
        if let Some(path) = &self.path {
            write(path, &next).map_err(|_| Message::SaveFailed)?;
        }
        self.data = next;
        Ok(())
    }
}

/// Write beside the file, then rename, so a crash never leaves half a file.
fn write(path: &PathBuf, data: &Data) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(data)?)?;
    std::fs::rename(temporary, path)
}
