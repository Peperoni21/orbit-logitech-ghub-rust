use crate::{audio, headset, mouse, tray::Tray, Battery, Res};
use crate::{hidpp::Binding, lang::tr};
mod reconnect;
pub use reconnect::Preferences;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Debug, Clone)]
pub struct Live {
    pub devices: Res<Vec<crate::discovery::Device>>,
    pub mouse: Res<mouse::Mouse>,
    pub headset: Res<headset::Headset>,
    pub audio: audio::Audio,
}
impl Live {
    pub fn read(all_slots: bool) -> Self {
        let audio = audio::read();
        // One Windows HID enumeration per refresh for all drivers and the inventory.
        let api = hidapi::HidApi::new().map_err(|e| e.to_string());
        let headset = api
            .as_ref()
            .map_err(Clone::clone)
            .and_then(headset::read_from);
        let mut mouse = api
            .as_ref()
            .map_err(Clone::clone)
            .and_then(mouse::read_from);
        let devices = api.map(|api| {
            let mut list =
                crate::discovery::scan(&api, mouse.as_ref().ok(), headset.as_ref().ok(), all_slots);
            if mouse.is_err() {
                if let Some(now) =
                    crate::discovery::retry_mouse(&mut list, || mouse::read_from(&api))
                {
                    mouse = Ok(now)
                }
            }
            list
        });
        Self {
            devices,
            audio,
            headset,
            mouse,
        }
    }
    // A profile click should not wait for sleeping devices on unrelated receivers.
    // Always use fresh driver reads for the selected endpoint. A disconnect,
    // error or identity change falls back to a complete scan.
    fn after_action(mut self, task: Task) -> Option<Self> {
        let devices = self.devices.as_mut().ok()?;
        match task {
            Task::Mouse(_, t) | Task::Onboard(t) => {
                let now = mouse::read().ok()?;
                t.confirmed(now.target).ok()?;
                let peer = devices
                    .iter_mut()
                    .filter(|d| d.pid == t.pid && d.bus == "USB")
                    .flat_map(|d| &mut d.peers)
                    .find(|p| p.native && p.slot == t.slot)?;
                peer.battery = now.battery;
                self.mouse = Ok(now);
            }
            Task::Hero(_, t) => {
                let api = hidapi::HidApi::new().ok()?;
                let now = crate::hero::read(&api).ok()?;
                t.confirmed(now.target).ok()?;
                devices.iter_mut().find(|d| d.is_hero())?.hero = Some(Ok(now));
            }
            Task::Preset(_, t)
            | Task::Sound {
                target: Some(t), ..
            } => {
                let now = headset::read().ok()?;
                t.confirmed(now.target).ok()?;
                let peer = devices
                    .iter_mut()
                    .filter(|d| d.pid == t.pid && d.bus == "USB")
                    .flat_map(|d| &mut d.peers)
                    .find(|p| p.native)?;
                peer.battery = Some(now.battery);
                self.headset = Ok(now);
                self.audio = audio::read();
            }
            Task::Sound { target: None, .. } => self.audio = audio::read(),
            Task::Light(
                crate::lighting::Change::Set(t, _) | crate::lighting::Change::Release(t),
            ) => {
                let current = devices
                    .iter_mut()
                    .flat_map(|d| &mut d.peers)
                    .filter_map(|p| p.light.as_mut())
                    .find(|s| s.target == t)?;
                *current = crate::lighting::read(t).ok()?;
            }
            Task::Remember(_) => {}
            Task::Read | Task::Scan | Task::Exit => return None,
        }
        Some(self)
    }
    pub fn values(&self) -> Draft {
        Draft {
            mouse: self.mouse.as_ref().ok().map(|m| m.settings),
            audio: if self.has_headset() {
                self.audio
            } else {
                Default::default()
            },
            hardware: self
                .headset
                .as_ref()
                .map(|h| h.settings)
                .unwrap_or_default(),
        }
    }
    pub fn extra(&self, key: crate::discovery::Key) -> Option<crate::discovery::Extra<'_>> {
        self.extras().into_iter().find(|e| e.key == key)
    }
    pub fn extras(&self) -> Vec<crate::discovery::Extra<'_>> {
        let Ok(list) = &self.devices else {
            return Vec::new();
        };
        crate::discovery::extras(list)
            .into_iter()
            .filter(|e| {
                !(e.key.bus == "USB" && e.key.pid == headset::RECEIVER && self.has_headset())
            })
            .collect()
    }
    pub fn hero(&self) -> Option<&crate::hero::State> {
        self.devices
            .as_ref()
            .ok()?
            .iter()
            .find_map(|d| d.hero.as_ref()?.as_ref().ok())
    }
    pub fn has_hero(&self) -> bool {
        self.devices
            .as_ref()
            .is_ok_and(|list| list.iter().any(|d| d.is_hero()))
    }
    pub fn has_headset(&self) -> bool {
        self.headset.is_ok()
            || (self.audio != audio::Audio::default()
                && self.devices.as_ref().is_ok_and(|list| {
                    list.iter()
                        .any(|d| d.pid == headset::RECEIVER && d.bus == "USB")
                }))
    }
    pub fn tip(&self) -> String {
        let pct = |b: Option<Battery>| {
            b.map(|b| format!("{}%{}", b.pct, if b.charging { " +" } else { "" }))
                .unwrap_or(tr("нет связи", "offline").into())
        };
        let mut lines = vec!["R HUB".to_owned()];
        if let Ok(m) = &self.mouse {
            lines.push(format!(
                "SUPERLIGHT 2    {}",
                if m.usb && m.battery.is_none() {
                    "USB".into()
                } else {
                    pct(m.battery)
                }
            ));
        }
        if let Ok(h) = &self.headset {
            lines.push(format!("PRO X 2    {}", pct(Some(h.battery))))
        }
        if self.has_hero() {
            let status = self.hero().map_or_else(
                || tr("Обнаружено", "Detected").to_owned(),
                |s| {
                    format!(
                        "{} DPI{}",
                        s.current.dpi,
                        s.current
                            .hz
                            .map(|hz| format!("  {hz} Hz"))
                            .unwrap_or_default()
                    )
                },
            );
            lines.push(format!("G403 HERO    USB    {status}"));
        }
        if self.has_headset() && self.headset.is_err() {
            lines.push("PRO X 2    Windows Audio".into())
        }
        for e in self.extras() {
            let status = e
                .battery
                .map(|b| pct(Some(b)))
                .unwrap_or_else(|| e.key.bus.to_owned());
            let label = match e.kind {
                crate::discovery::Kind::Mouse => tr("Мышь", "Mouse"),
                crate::discovery::Kind::Keyboard => tr("Клавиатура", "Keyboard"),
                _ => "",
            };
            lines.push(
                format!("{label}    {}    {status}", e.name)
                    .trim_start()
                    .to_owned(),
            )
        }
        lines.join("\n")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub mouse: Option<mouse::Settings>,
    pub audio: audio::Audio,
    pub hardware: headset::Settings,
}
fn changed<T: Copy + PartialEq>(old: Option<T>, new: Option<T>) -> Option<T> {
    new.filter(|n| old.is_some_and(|o| o != *n))
}
impl Draft {
    pub fn sound_changes(self, live: Self) -> Self {
        let a = self.hardware;
        let b = live.hardware;
        Self {
            mouse: None,
            audio: audio::Audio {
                mic: changed(live.audio.mic, self.audio.mic),
                output: changed(live.audio.output, self.audio.output),
            },
            hardware: headset::Settings {
                sleep: changed(b.sleep, a.sleep),
                tone: changed(b.tone, a.tone),
                noise: changed(b.noise, a.noise),
                eq: changed(b.eq, a.eq),
            },
        }
    }
    pub fn overlay(&mut self, other: Self) {
        fn take<T: Copy>(target: &mut Option<T>, source: Option<T>) {
            if source.is_some() && target.is_some() {
                *target = source
            }
        }
        take(&mut self.mouse, other.mouse);
        take(&mut self.audio.output, other.audio.output);
        take(&mut self.audio.mic, other.audio.mic);
        take(&mut self.hardware.sleep, other.hardware.sleep);
        take(&mut self.hardware.tone, other.hardware.tone);
        take(&mut self.hardware.noise, other.hardware.noise);
        take(&mut self.hardware.eq, other.hardware.eq);
    }
    // Keep an external change (e.g. volume wheel) if the user only changed mute.
    pub fn preserve_levels(&mut self, old: Self, current: Self) {
        for (want, prior, now) in [
            (
                &mut self.audio.output,
                old.audio.output,
                current.audio.output,
            ),
            (&mut self.audio.mic, old.audio.mic, current.audio.mic),
        ] {
            if let (Some(w), Some(p), Some(n)) = (want, prior, now) {
                if w.percent == p.percent {
                    w.percent = n.percent
                }
                if w.muted == p.muted {
                    w.muted = n.muted
                }
            }
        }
    }
    // Updating a profile while one device is asleep should keep its saved fields.
    pub fn merge_available(&mut self, new: Self) {
        self.mouse = new.mouse.or(self.mouse);
        self.audio.output = new.audio.output.or(self.audio.output);
        self.audio.mic = new.audio.mic.or(self.audio.mic);
        self.hardware.sleep = new.hardware.sleep.or(self.hardware.sleep);
        self.hardware.eq = new.hardware.eq.or(self.hardware.eq);
        self.hardware.tone = new.hardware.tone.or(self.hardware.tone);
        self.hardware.noise = new.hardware.noise.or(self.hardware.noise);
    }
    fn apply_sound(self, live: Self, target: Option<Binding>) -> Res<()> {
        let patch = self.sound_changes(live);
        headset::apply(patch.hardware, target)?;
        if let (Some(a), Some(b)) = (live.audio.output, patch.audio.output) {
            audio::apply(false, a, b)?
        }
        if let (Some(a), Some(b)) = (live.audio.mic, patch.audio.mic) {
            audio::apply(true, a, b)?
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub settings: Draft,
}
pub(crate) fn config() -> Res<PathBuf> {
    Ok(data_root()?.join("R HUB").join("profiles.json"))
}
fn data_root() -> Res<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or(tr("Недоступен LOCALAPPDATA", "LOCALAPPDATA is unavailable").into())
}
// Read the old file only until this user first saves a new copy. No changes
// are written back to Orbit and a corrupt new file never reverts silently.
fn existing(root: &std::path::Path, name: &str) -> Res<PathBuf> {
    let path = root.join("R HUB").join(name);
    if path.try_exists().map_err(|e| e.to_string())? {
        Ok(path)
    } else {
        Ok(root.join("Orbit").join(name))
    }
}
pub(crate) fn saved_path(name: &str) -> Res<PathBuf> {
    existing(&data_root()?, name)
}
pub fn load() -> Res<Vec<Profile>> {
    let path = saved_path("profiles.json")?;
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(vec![]);
    }
    serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|_| {
        tr(
            "Ошибка чтения profiles.json",
            "Could not read profiles.json",
        )
        .into()
    })
}
pub(crate) fn store<T: Serialize + ?Sized>(path: PathBuf, profiles: &T) -> Res<()> {
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    let bytes = serde_json::to_vec_pretty(profiles).map_err(|e| e.to_string())?;
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &path)
    };
    write().map_err(|e| e.to_string())
}

/// Local, opt-in recovery. Only include the device that the user applied.
/// Loading a snapshot only stages values in the editor.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default)]
pub struct Recovery {
    pub before: Draft,
    pub requested: Draft,
}
impl Recovery {
    pub fn load() -> Res<Self> {
        let path = saved_path("recovery.json")?;
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|_| {
            tr(
                "Ошибка чтения recovery.json",
                "Could not read recovery.json",
            )
            .into()
        })
    }
    pub fn record(&mut self, old: Draft, task: Task) {
        match task {
            Task::Mouse(want, _) => {
                self.before.mouse = old.mouse;
                self.requested.mouse = Some(want)
            }
            Task::Onboard(_) => {
                self.before.mouse = old.mouse;
            }
            Task::Preset(settings, _) => {
                self.before.merge_available(Draft {
                    hardware: old.hardware,
                    ..Default::default()
                });
                self.requested.merge_available(Draft {
                    hardware: settings,
                    ..Default::default()
                });
            }
            Task::Sound { draft, old, .. } => {
                let mut from = old;
                from.mouse = None;
                let mut to = draft;
                to.mouse = None;
                self.before.merge_available(from);
                self.requested.merge_available(to);
            }
            _ => {}
        }
    }
    pub fn save(&self) -> Res<()> {
        store(config()?.with_file_name("recovery.json"), self)
    }
}
#[derive(Clone, Copy)]
pub enum Task {
    Scan,
    // A full read-only inventory scan never applies reconnect settings.
    Read,
    Remember(Preferences),
    Mouse(mouse::Settings, Binding),
    Hero(crate::hero::Change, Binding),
    Light(crate::lighting::Change),
    Onboard(Binding),
    Preset(headset::Settings, Binding),
    Sound {
        draft: Draft,
        old: Draft,
        target: Option<Binding>,
    },
    Exit,
}
impl Task {
    // Successful I/O alone does not mean the requested profile survived a
    // mode switch, another controller or a reconnect while refreshing.
    pub(crate) fn verify(self, live: &Live) -> Res<()> {
        let confirmed = match self {
            Self::Mouse(want, t) => live
                .mouse
                .as_ref()
                .is_ok_and(|m| m.target == t && m.settings == want),
            Self::Onboard(t) => live
                .mouse
                .as_ref()
                .is_ok_and(|m| m.target == t && m.onboard),
            Self::Hero(change, t) => live.hero().is_some_and(|m| {
                m.target == t
                    && match change {
                        crate::hero::Change::Apply { want, .. } => m.current == want,
                        crate::hero::Change::Onboard => m.onboard,
                    }
            }),
            Self::Preset(want, t) => live
                .headset
                .as_ref()
                .is_ok_and(|h| h.target == t && want.matches(h.settings)),
            Self::Light(crate::lighting::Change::Set(t, v)) => live
                .extras()
                .iter()
                .filter_map(|e| e.lighting)
                .any(|s| s.target == t && s.last == Some(v) && s.ours),
            _ => true,
        };
        if confirmed {
            Ok(())
        } else {
            Err(tr(
                "Не удалось подтвердить настройки. Нажмите F5",
                "Settings could not be verified. Press F5",
            )
            .into())
        }
    }
}
pub struct Update {
    pub prefs: Preferences,
    pub live: Live,
    pub task: Task,
    pub result: Res<()>,
}
pub struct Worker {
    pub tx: mpsc::Sender<Task>,
    pub latest: Arc<Mutex<Option<Update>>>,
    join: Option<thread::JoinHandle<Res<()>>>,
}
impl Worker {
    pub fn start(window: Arc<winit::window::Window>, tray: Option<Tray>) -> Self {
        let (tx, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let out = latest.clone();
        let join = thread::Builder::new()
            .name("devices".into())
            .spawn(move || {
                let mut alerts = crate::options::Alerts::default();
                let mut connected = None;
                let mut snapshot: Option<Live> = None;
                let mut session = mouse::Session::default();
                let mut lights = crate::lighting::Session::default();
                let mut links = reconnect::Links::default();
                let initial = Preferences::load();
                let mut startup_error = initial.as_ref().err().cloned();
                let mut prefs = initial.unwrap_or_default();
                loop {
                    let task = match rx.recv_timeout(Duration::from_secs(60)) {
                        Err(mpsc::RecvTimeoutError::Disconnected) | Ok(Task::Exit) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => Task::Scan,
                        Ok(task) => task,
                    };
                    let label = match task {
                        Task::Mouse(..) => "mouse: apply",
                        Task::Light(_) => "keyboard: lighting",
                        Task::Hero(..) => "g403: apply",
                        Task::Sound { .. } | Task::Preset(..) => "sound: apply",
                        Task::Onboard(_) => "mouse: onboard",
                        Task::Remember(_) => "reconnect: preferences",
                        Task::Scan => "devices: scan",
                        Task::Read => "devices: inventory",
                        Task::Exit => break,
                    };
                    if !matches!(task, Task::Scan) {
                        crate::diagnostics::event(label);
                    }
                    // A failed driver call must never be retried as a second write.
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let mut result = match task {
                            Task::Scan => lights.release_if_idle(),
                            Task::Read => Ok(()),
                            Task::Remember(new) => new.save().map(|()| prefs = new),
                            Task::Mouse(w, t) => session.apply(w, t),
                            Task::Light(change) => lights.apply(change),
                            Task::Hero(change, t) => crate::hero::apply(change, t),
                            Task::Onboard(t) => session.restore(t),
                            Task::Sound { draft, old, target } => draft.apply_sound(old, target),
                            Task::Preset(w, t) => headset::apply(w, Some(t)),
                            Task::Exit => unreachable!(),
                        };
                        let mut live = snapshot
                            .take()
                            .filter(|_| result.is_ok())
                            .and_then(|last| last.after_action(task))
                            .unwrap_or_else(|| Live::read(matches!(task, Task::Read)));
                        if let Ok(devices) = &mut live.devices {
                            result = result.and(lights.reconcile_scan(devices));
                        }
                        result = result.and_then(|_| task.verify(&live));
                        if matches!(task, Task::Scan) {
                            result = result.and(if let Some(e) = startup_error.take() {
                                Err(e)
                            } else {
                                links.restore(prefs, &mut live, &mut session)
                            });
                        } else if result.is_ok() {
                            let previous = prefs;
                            prefs.after_success(task, &live);
                            if prefs != previous {
                                result = prefs.save()
                            }
                        }
                        if !matches!(task, Task::Read) {
                            links = reconnect::Links::from_live(&live);
                        }
                        (live, result)
                    }));
                    let (live, result) = outcome.unwrap_or_else(|_| {
                        session = mouse::Session::default();
                        let error = tr(
                            "Сбой чтения. Обновите устройства",
                            "Device task failed. Refresh to retry",
                        )
                        .to_owned();
                        let failed = Live {
                            devices: Err(error.clone()),
                            mouse: Err(error.clone()),
                            headset: Err(error.clone()),
                            audio: Default::default(),
                        };
                        (failed, Err(error))
                    });
                    snapshot = Some(live.clone());
                    let status = (live.mouse.is_ok(), live.headset.is_ok(), live.has_hero());
                    if connected != Some(status) {
                        crate::diagnostics::event(&format!(
                            "devices: superlight={} headset={} g403={}",
                            status.0, status.1, status.2
                        ));
                        connected = Some(status)
                    }
                    if result.is_err() {
                        crate::diagnostics::event(&format!("{label} failed"))
                    } else if !matches!(task, Task::Scan) {
                        crate::diagnostics::event("operation: ok")
                    }
                    if let Some(t) = tray {
                        let levels = [
                            live.mouse.as_ref().ok().and_then(|m| m.battery),
                            live.headset.as_ref().ok().map(|h| h.battery),
                        ];
                        t.update(levels);
                        t.notify_low(levels, alerts.check(levels));
                    }
                    let mut slot = out.lock().unwrap_or_else(|e| e.into_inner());
                    // Bound the queue while the window is hidden and preserve action results.
                    if !matches!(task, Task::Scan)
                        || slot
                            .as_ref()
                            .is_none_or(|u: &Update| matches!(u.task, Task::Scan))
                    {
                        *slot = Some(Update {
                            live,
                            task,
                            result,
                            prefs,
                        })
                    } else if let Some(last) = slot.as_mut() {
                        // While hidden, keep the pending confirmation but refresh the readings.
                        last.live = live;
                        last.prefs = prefs;
                        if result.is_err() {
                            last.result = result;
                        }
                    }
                    drop(slot);
                    window.request_redraw();
                }
                // Hand back only keyboard lighting that this process explicitly claimed.
                lights.stop()
            })
            .expect("device thread creation failed");
        let _ = tx.send(Task::Scan);
        Self {
            tx,
            latest,
            join: Some(join),
        }
    }
    pub fn stop(&mut self) -> Res<()> {
        let _ = self.tx.send(Task::Exit);
        if let Some(t) = self.join.take() {
            t.join()
                .map_err(|_| tr("Сбой фоновой задачи", "Background task failed"))??
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unsupported_fields() {
        let mut active = Draft::default();
        active.hardware.sleep = Some(15);
        let mut disk = Draft::default();
        disk.hardware.eq = Some([0; 5]);
        disk.hardware.sleep = Some(30);
        active.overlay(disk);
        assert_eq!(active.hardware.sleep, Some(30));
        assert!(active.hardware.eq.is_none())
    }
    #[test]
    fn diff_only() {
        let mut a = Draft::default();
        a.hardware.sleep = Some(15);
        a.hardware.tone = Some(0);
        let mut b = a;
        b.hardware.sleep = Some(16);
        let patch = b.sound_changes(a);
        assert_eq!(patch.hardware.sleep, Some(16));
        assert!(patch.hardware.tone.is_none());
        assert_eq!(b.sound_changes(b), Draft::default())
    }
    #[test]
    fn external_volume_and_unsaved_mute() {
        let mut old = Draft::default();
        old.audio.output = Some(audio::Level {
            percent: 40,
            muted: false,
        });
        let mut new = old;
        new.audio.output.as_mut().unwrap().percent = 30;
        let mut draft = old;
        draft.audio.output.as_mut().unwrap().muted = true;
        draft.preserve_levels(old, new);
        assert_eq!(
            draft.audio.output,
            Some(audio::Level {
                percent: 30,
                muted: true
            })
        )
    }
    #[test]
    fn offline_profile() {
        let mut saved = Draft::default();
        saved.hardware.sleep = Some(15);
        let mut patch = Draft::default();
        patch.hardware.tone = Some(0);
        saved.merge_available(patch);
        assert_eq!(saved.hardware.sleep, Some(15));
        assert_eq!(saved.hardware.tone, Some(0))
    }
    #[test]
    fn profiles_round_trip() {
        let p = Profile {
            name: "Тест".into(),
            settings: Draft::default(),
        };
        let json = serde_json::to_vec(&p).unwrap();
        assert_eq!(
            serde_json::from_slice::<Profile>(&json).unwrap().name,
            p.name
        )
    }
}

#[test]
fn separate_recovery_for_both_panels() {
    let mut previous = Draft::default();
    let m = mouse::Settings {
        x: 800,
        y: 800,
        hz: 4000,
        lift: 2,
    };
    previous.mouse = Some(m);
    previous.hardware.eq = Some([6, 4, 1, 6, 8]);
    let mut edits = previous;
    edits.hardware.eq = Some([5, 4, 1, 6, 8]);
    let mut backup = Recovery::default();
    backup.record(
        previous,
        Task::Mouse(
            mouse::Settings { hz: 2000, ..m },
            Binding::sample(mouse::RADIO),
        ),
    );
    backup.record(
        previous,
        Task::Sound {
            target: None,
            draft: edits,
            old: previous,
        },
    );
    assert_eq!(backup.before, previous);
    assert_eq!(backup.requested.mouse.unwrap().hz, 2000);
    assert_eq!(backup.requested.hardware.eq, edits.hardware.eq);
    let data = serde_json::to_vec(&backup).unwrap();
    let loaded: Recovery = serde_json::from_slice(&data).unwrap();
    assert_eq!(loaded.before, previous);
}

#[cfg(test)]
impl Worker {
    pub fn dummy() -> Self {
        Self {
            tx: mpsc::channel().0,
            latest: Default::default(),
            join: None,
        }
    }
}
#[test]
fn legacy_config_cannot_overwrite_saved_settings() {
    let root = std::env::temp_dir().join(format!("rhub-settings-{}", std::process::id()));
    let dir = root.join("R HUB");
    std::fs::create_dir_all(&dir).unwrap();
    let name = "profiles.json";
    assert_eq!(
        existing(&root, name).unwrap(),
        root.join("Orbit").join(name)
    );
    std::fs::write(dir.join(name), "[]").unwrap();
    assert_eq!(existing(&root, name).unwrap(), dir.join(name));
    std::fs::remove_file(dir.join(name)).unwrap();
    std::fs::remove_dir(dir).unwrap();
    std::fs::remove_dir(root).unwrap();
}
