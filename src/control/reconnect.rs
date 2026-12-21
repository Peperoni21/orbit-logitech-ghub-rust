//! Opt-in restoration. Remember only the radio report rate and/or EQ.
//! No audio endpoint, microphone, volume, DPI or stored profile is selected.
use super::{config, store, Live, Task};
use crate::lang::tr;
use crate::{headset, mouse, Res};
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    pub radio_hz: Option<u16>,
    pub eq: Option<[i8; 5]>,
}
impl Preferences {
    pub fn load() -> Res<Self> {
        let path = super::saved_path("reconnect.json")?;
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|_| {
            tr(
                "Не удалось прочитать reconnect.json",
                "Could not read reconnect.json",
            )
            .into()
        })
    }
    pub fn save(self) -> Res<()> {
        store(config()?.with_file_name("reconnect.json"), &self)
    }
    pub fn after_success(&mut self, task: Task, live: &Live) {
        match task {
            Task::Mouse(w, _)
                if self.radio_hz.is_some()
                    && live.mouse.as_ref().is_ok_and(|m| !m.usb && m.settings == w) =>
            {
                self.radio_hz = Some(w.hz)
            }
            Task::Onboard(_) => self.radio_hz = None,
            Task::Preset(settings, _)
                if self.eq.is_some()
                    && settings.eq.is_some()
                    && live.values().hardware.eq == settings.eq =>
            {
                self.eq = settings.eq
            }
            Task::Sound { draft, old, .. } if self.eq.is_some() => {
                if let Some(eq) = draft.sound_changes(old).hardware.eq {
                    if live.values().hardware.eq == Some(eq) {
                        self.eq = Some(eq)
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub struct Links {
    // None includes wired mode. Never send a radio rate to the USB endpoint.
    onboard: Option<bool>,
    has_eq: bool,
}
impl Links {
    pub fn from_live(live: &Live) -> Self {
        Self {
            onboard: live
                .mouse
                .as_ref()
                .ok()
                .filter(|m| !m.usb)
                .map(|m| m.onboard),
            has_eq: live.values().hardware.eq.is_some(),
        }
    }
    fn targets(self, now: Self, prefs: Preferences) -> Preferences {
        let radio = now.onboard.is_some()
            && self.onboard != now.onboard
            && (self.onboard.is_none() || now.onboard == Some(true));
        Preferences {
            radio_hz: prefs.radio_hz.filter(|_| radio),
            eq: prefs.eq.filter(|_| now.has_eq && !self.has_eq),
        }
    }
    pub fn restore(
        self,
        prefs: Preferences,
        live: &mut Live,
        session: &mut mouse::Session,
    ) -> Res<()> {
        let targets = self.targets(Self::from_live(live), prefs);
        let mut errors = Vec::new();
        if let (Some(hz), Ok(m)) = (targets.radio_hz, &live.mouse) {
            if m.settings.hz != hz {
                if let Err(e) = session.apply_radio_rate(hz, m.target) {
                    errors.push(e)
                }
                live.mouse = mouse::read();
            }
        }
        if let Some(g) = targets.eq {
            if live.values().hardware.eq != Some(g) {
                let patch = headset::Settings {
                    eq: Some(g),
                    ..Default::default()
                };
                if let Err(e) = headset::apply(patch, live.headset.as_ref().ok().map(|h| h.target))
                {
                    errors.push(e)
                }
                live.headset = headset::read();
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join(" · "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_restore_at_transition() {
        let prefs = Preferences {
            radio_hz: Some(4000),
            eq: Some([6, 4, 1, 6, 8]),
        };
        let off = Links::default();
        let host = Links {
            onboard: Some(false),
            has_eq: true,
        };
        let reset = Links {
            onboard: Some(true),
            ..host
        };
        assert_eq!(off.targets(host, prefs), prefs);
        assert_eq!(host.targets(host, prefs), Preferences::default());
        assert_eq!(
            host.targets(reset, prefs),
            Preferences {
                radio_hz: Some(4000),
                eq: None
            }
        );
        assert_eq!(reset.targets(host, prefs), Preferences::default());
        assert_eq!(host.targets(off, prefs), Preferences::default());
        assert_eq!(
            off.targets(
                Links {
                    onboard: None,
                    has_eq: true
                },
                prefs
            )
            .radio_hz,
            None
        );
        assert_eq!(
            off.targets(host, Preferences::default()),
            Preferences::default()
        );
    }
    #[test]
    fn memory_mode_disables_rate_reapply() {
        let mut prefs = Preferences {
            radio_hz: Some(4000),
            eq: Some([6, 4, 1, 6, 8]),
        };
        prefs.after_success(
            Task::Onboard(crate::hidpp::Binding::sample(mouse::RADIO)),
            &Live {
                devices: Ok(vec![]),
                mouse: Err(String::new()),
                headset: Err(String::new()),
                audio: Default::default(),
            },
        );
        assert_eq!(prefs.radio_hz, None);
        assert!(prefs.eq.is_some());
    }
}
