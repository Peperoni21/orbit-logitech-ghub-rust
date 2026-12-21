//! Five local slots per model. Legacy joint presets are split in memory, never overwritten.
//! No audio endpoint levels or mute state are changed by a quick switch.
use crate::{
    control::{self, Draft, Live, Profile, Task},
    headset, hero,
    lang::tr,
    lighting, mouse, Res,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const COUNT: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    Superlight,
    G403,
    ProX2,
    Keyboard(u16, u64),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Setting {
    Mouse(mouse::Settings),
    Hero(hero::Values),
    Sound(headset::Settings),
    Lighting(lighting::Paint),
}
impl Model {
    pub fn keyboard(target: lighting::Target) -> Self {
        Self::Keyboard(target.model, target.binding.local_key())
    }
    fn matches(self, s: Setting) -> bool {
        matches!(
            (self, s),
            (Self::Superlight, Setting::Mouse(_))
                | (Self::G403, Setting::Hero(_))
                | (Self::ProX2, Setting::Sound(_))
                | (Self::Keyboard(..), Setting::Lighting(_))
        )
    }
    pub fn extract(self, draft: Draft) -> Option<Setting> {
        match self {
            Self::Superlight => draft.mouse.map(Setting::Mouse),
            Self::ProX2 if draft.hardware != Default::default() => {
                Some(Setting::Sound(draft.hardware))
            }
            _ => None,
        }
    }
    pub fn command(self, setting: Setting, live: &Live, kb: Option<lighting::Status>) -> Res<Task> {
        let unavailable = || {
            tr(
                "Профиль недоступен для этого устройства или подключения",
                "Profile unavailable for this device or connection",
            )
            .to_owned()
        };
        if !self.matches(setting) {
            return Err(unavailable());
        }
        match setting {
            Setting::Mouse(s) => {
                let mouse = live.mouse.as_ref().map_err(|_| unavailable())?;
                mouse.validate(s)?;
                Ok(Task::Mouse(s, mouse.target))
            }
            Setting::Hero(mut s) => {
                let hero = live.hero().ok_or_else(unavailable)?;
                if s.hz.is_none() {
                    s.hz = hero.current.hz
                }
                if !hero.steps.contains(&s.dpi) || s.hz.is_some_and(|hz| !hero.rates.contains(&hz))
                {
                    return Err(unavailable());
                }
                Ok(Task::Hero(
                    hero::Change::Apply {
                        before: hero.current,
                        want: s,
                    },
                    hero.target,
                ))
            }
            Setting::Sound(s) => {
                headset::validate(s)?;
                let old = live.values();
                if s == Default::default() || !has_fields(s, old.hardware) {
                    return Err(unavailable());
                }
                Ok(Task::Preset(
                    s,
                    live.headset.as_ref().map_err(|_| unavailable())?.target,
                ))
            }
            Setting::Lighting(s) => {
                let status = kb.ok_or_else(unavailable)?;
                let target = status.target;
                if self != Model::keyboard(target)
                    || !target.accepts(s)
                    || status.cleanup
                    || (status.controlled() && !status.ours)
                {
                    return Err(unavailable());
                }
                Ok(Task::Light(lighting::Change::Set(target, s)))
            }
        }
    }
}
fn has_fields(want: headset::Settings, live: headset::Settings) -> bool {
    (want.eq.is_none() || live.eq.is_some())
        && (want.noise.is_none() || live.noise.is_some())
        && (want.sleep.is_none() || live.sleep.is_some())
        && (want.tone.is_none() || live.tone.is_some())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub name: String,
    pub setting: Setting,
}
#[derive(Clone, Serialize, Deserialize)]
struct Bank {
    model: Model,
    slots: [Option<Slot>; COUNT],
}
#[derive(Clone, Serialize, Deserialize)]
struct File {
    version: u8,
    banks: Vec<Bank>,
}
pub struct Library {
    path: Option<PathBuf>,
    data: File,
    pub error: Option<String>,
}
impl File {
    fn import(profiles: &[Profile]) -> Self {
        let mut data = Self {
            version: 1,
            banks: vec![],
        };
        for model in [Model::Superlight, Model::ProX2] {
            let mut matching = profiles.iter().filter_map(|p| {
                model.extract(p.settings).map(|setting| Slot {
                    name: p.name.clone(),
                    setting,
                })
            });
            data.banks.push(Bank {
                model,
                slots: std::array::from_fn(|_| matching.next()),
            });
        }
        data
    }
    fn parse(bytes: &[u8]) -> Res<Self> {
        let error = || {
            tr(
                "Не удалось прочитать slots.json. Файл сохранён без изменений.",
                "Cannot read slots.json. The file is unchanged.",
            )
            .to_owned()
        };
        let data: Self = serde_json::from_slice(bytes).map_err(|_| error())?;
        if data.version != 1 {
            return Err(error());
        }
        for (i, b) in data.banks.iter().enumerate() {
            if data.banks[..i].iter().any(|other| other.model == b.model)
                || b.slots
                    .iter()
                    .flatten()
                    .any(|s| !b.model.matches(s.setting))
            {
                return Err(error());
            }
        }
        Ok(data)
    }
}
impl Library {
    pub fn open(legacy: &[Profile], legacy_error: Option<String>) -> Self {
        Self::at(
            control::config().map(|p| p.with_file_name("slots.json")),
            legacy,
            legacy_error,
        )
    }
    fn at(path: Res<PathBuf>, legacy: &[Profile], legacy_error: Option<String>) -> Self {
        let result = path.and_then(|path| {
            let data = if path.try_exists().map_err(|e| e.to_string())? {
                File::parse(&std::fs::read(&path).map_err(|e| e.to_string())?)?
            } else if let Some(e) = legacy_error {
                return Err(e);
            } else {
                File::import(legacy)
            };
            Ok((path, data))
        });
        match result {
            Ok((path, data)) => Self {
                path: Some(path),
                data,
                error: None,
            },
            Err(e) => Self {
                path: None,
                data: File::import(&[]),
                error: Some(e),
            },
        }
    }
    #[cfg(test)]
    pub fn memory(profiles: &[Profile]) -> Self {
        Self {
            path: None,
            data: File::import(profiles),
            error: None,
        }
    }
    pub fn slot(&self, model: Model, i: usize) -> Option<&Slot> {
        self.data
            .banks
            .iter()
            .find(|b| b.model == model)?
            .slots
            .get(i)?
            .as_ref()
    }
    pub fn set(&mut self, model: Model, i: usize, slot: Option<Slot>) -> Res<()> {
        if let Some(e) = &self.error {
            return Err(e.clone());
        }
        if i >= COUNT || slot.as_ref().is_some_and(|s| !model.matches(s.setting)) {
            return Err("Invalid slot".into());
        }
        let mut data = self.data.clone();
        let bank = if let Some(b) = data.banks.iter_mut().find(|b| b.model == model) {
            b
        } else {
            data.banks.push(Bank {
                model,
                slots: Default::default(),
            });
            data.banks.last_mut().unwrap()
        };
        let mut slot = slot;
        // A sleeping control (e.g. transient loss of EQ) must not clear its saved value.
        if let (Some(previous), Some(next)) = (&bank.slots[i], &mut slot) {
            if let (Setting::Sound(old), Setting::Sound(new)) =
                (previous.setting, &mut next.setting)
            {
                new.eq = new.eq.or(old.eq);
                new.noise = new.noise.or(old.noise);
                new.tone = new.tone.or(old.tone);
                new.sleep = new.sleep.or(old.sleep);
            }
        }
        bank.slots[i] = slot;
        if let Some(path) = &self.path {
            control::store(path.clone(), &data)?
        }
        self.data = data;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn legacy() -> Profile {
        let mut settings = Draft {
            mouse: Some(mouse::Settings {
                x: 800,
                y: 800,
                hz: 1000,
                lift: 2,
            }),
            ..Default::default()
        };
        settings.hardware.eq = Some([0, 2, 1, -2, 4]);
        settings.audio.output = Some(crate::audio::Level {
            percent: 40,
            muted: false,
        });
        Profile {
            name: "Ночь".into(),
            settings,
        }
    }
    #[test]
    fn legacy_split_and_reload_preserve_every_other_bank() {
        let root = std::env::temp_dir().join(format!("rhub-bank-{}", std::process::id()));
        let path = root.join("slots.json");
        let p = legacy();
        let original = serde_json::to_vec(&[&p]).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("profiles.json"), &original).unwrap();
        let mut db = Library::at(Ok(path.clone()), &[p], None);
        assert!(db.error.is_none());
        assert_eq!(db.slot(Model::Superlight, 0).unwrap().name, "Ночь");
        assert!(matches!(
            db.slot(Model::ProX2, 0).unwrap().setting,
            Setting::Sound(_)
        ));
        assert!(!path.exists());
        let keys = Model::keyboard(lighting::sample(false).target);
        for i in 0..COUNT {
            let paint = lighting::Paint {
                brightness: (i * 25) as u8,
                rgb: [180, 30, 7],
            };
            db.set(
                keys,
                i,
                Some(Slot {
                    name: format!("Color {i}"),
                    setting: Setting::Lighting(paint),
                }),
            )
            .unwrap();
        }
        let clear = db.slot(Model::Superlight, 0).cloned();
        assert!(db.set(keys, 0, clear).is_err());
        assert!(db.set(keys, 5, None).is_err());
        db.set(Model::Superlight, 0, None).unwrap();
        let db = Library::at(Ok(path.clone()), &[legacy()], None);
        assert!(db.slot(Model::Superlight, 0).is_none());
        assert_eq!(db.slot(Model::ProX2, 0).unwrap().name, "Ночь");
        assert!(db.slot(Model::G403, 0).is_none());
        assert!(db.slot(Model::Keyboard(0xc336, 42), 0).is_none());
        for i in 0..COUNT {
            assert_eq!(db.slot(keys, i).unwrap().name, format!("Color {i}"));
        }
        assert_eq!(std::fs::read(root.join("profiles.json")).unwrap(), original);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("percent"));
        std::fs::write(&path, "{invalid").unwrap();
        let mut bad = Library::at(Ok(path.clone()), &[], None);
        assert!(bad.set(Model::G403, 0, None).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{invalid");
        std::fs::remove_file(root.join("profiles.json")).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap()
    }
    #[test]
    fn updating_one_headset_field_preserves_an_unavailable_eq() {
        let mut db = Library::memory(&[legacy()]);
        let next = Slot {
            name: "night".into(),
            setting: Setting::Sound(headset::Settings {
                sleep: Some(20),
                ..Default::default()
            }),
        };
        db.set(Model::ProX2, 0, Some(next)).unwrap();
        let Setting::Sound(settings) = db.slot(Model::ProX2, 0).unwrap().setting else {
            panic!()
        };
        assert_eq!(settings.sleep, Some(20));
        assert_eq!(settings.eq, legacy().settings.hardware.eq);
        db.set(Model::ProX2, 0, None).unwrap();
        assert!(db.slot(Model::ProX2, 0).is_none());
    }
    #[test]
    fn invalid_banks_are_never_silently_reset() {
        let mut file = File::import(&[legacy()]);
        file.version = 9;
        assert!(File::parse(&serde_json::to_vec(&file).unwrap()).is_err());
        file.version = 1;
        file.banks[0].model = Model::G403;
        assert!(File::parse(&serde_json::to_vec(&file).unwrap()).is_err());
        file.banks[0].model = Model::Superlight;
        file.banks.push(file.banks[0].clone());
        assert!(File::parse(&serde_json::to_vec(&file).unwrap()).is_err());
    }
}
