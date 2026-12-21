use super::*;
use windows::Win32::{
    System::SystemInformation::GetTickCount,
    UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
};

fn idle() -> bool {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // The Windows tick count wraps. An unavailable idle timer must not keep an RGB claim forever.
    unsafe {
        !GetLastInputInfo(&mut last).as_bool()
            || GetTickCount().wrapping_sub(last.dwTime) >= 300_000
    }
}

struct Claim {
    target: Target,
    last: Option<Paint>,
    rgb: bool,
    profile: bool,
    cleanup: bool,
}

fn busy() -> String {
    tr(
        "Подсветка занята другой программой",
        "Another app controls the lighting",
    )
    .into()
}
fn incomplete() -> String {
    tr(
        "Повторите возврат управления или переподключите клавиатуру",
        "Retry release or reconnect the keyboard",
    )
    .into()
}
impl Claim {
    fn new(target: Target) -> Self {
        Self {
            target,
            last: None,
            rgb: false,
            profile: false,
            cleanup: false,
        }
    }
    fn matches(&self, status: Status) -> bool {
        if self.target != status.target {
            return false;
        }
        if self.target.uses_host() {
            (self.rgb && status.flags == 3 && (!self.profile || status.profile_host))
                || (self.cleanup && status.flags == 0)
        } else {
            self.last
                .is_some_and(|p| Some(p.scaled()) == status.read_rgb)
        }
    }
    fn set(&mut self, dev: &mut impl Transport, e: &Endpoint, paint: Paint) -> Res<()> {
        let t = self.target;
        if self.cleanup {
            return Err(incomplete());
        }
        if t.uses_host() {
            if e.status.controlled() && !self.matches(e.status) {
                return Err(busy());
            }
            if !self.rgb {
                if let Some(p) = e.profile {
                    if !matches!(dev.call(p, 6, &[0])?[0], 1 | 3) {
                        return Err(busy());
                    }
                    self.profile = true;
                    dev.call(p, 6, &[5])?;
                }
                if let Some(p) = e.profile {
                    if dev.call(p, 6, &[0])?[0] != 0 {
                        return Err(mismatch());
                    }
                }
                self.rgb = true;
                dev.call(e.rgb, 5, &[1, 3, 4])?;
            }
            if dev.call(e.rgb, 5, &[0])?[1] != 3 {
                return Err(mismatch());
            }
            if t.protocol == Protocol::Clusters && t.binding.slot != 255 {
                dev.call(e.rgb, 8, &[1, 1, 0])?;
            }
        }
        let mut payload = [0; 13];
        payload[0] = t.zone;
        payload[1] = t.effect;
        payload[2..5].copy_from_slice(&paint.scaled());
        if t.uses_host() {
            payload[5] = 2;
            payload[12] = 1; // 8071 RAM
            dev.call(e.rgb, 1, &payload)?;
            if dev.call(e.rgb, 5, &[0])?[1] != 3 {
                return Err(mismatch());
            }
            return Ok(());
        }
        dev.call(e.rgb, 3, &payload)?; // 8070 RAM
        for ms in [0, 45, 120] {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            let reply = dev.call(e.rgb, 12, &[t.zone])?;
            if reply[0] == t.zone && reply[1..4] == paint.scaled() {
                return Ok(());
            }
        }
        Err(tr(
            "Цвет не подтверждён клавиатурой",
            "Keyboard colour not confirmed",
        )
        .into())
    }
    fn release(&mut self, dev: &mut impl Transport, e: &Endpoint) -> Res<()> {
        self.cleanup = true;
        self.last = None;
        match dev.call(e.rgb, 5, &[0])?[1] {
            0 => {}
            3 if self.rgb => {
                dev.call(e.rgb, 5, &[1, 0, 0])?;
                if dev.call(e.rgb, 5, &[0])?[1] != 0 {
                    return Err(incomplete());
                }
            }
            _ => return Err(busy()),
        }
        self.rgb = false;
        if self.profile {
            let p = e.profile.ok_or_else(mismatch)?;
            match dev.call(p, 6, &[0])?[0] {
                1 | 3 => {}
                0 => {
                    dev.call(p, 6, &[3])?;
                    if !matches!(dev.call(p, 6, &[0])?[0], 1 | 3) {
                        return Err(incomplete());
                    }
                }
                _ => return Err(mismatch()),
            }
            self.profile = false;
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct Session(Vec<Claim>);
impl Session {
    #[cfg(test)]
    pub(super) fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(super) fn reconcile(&mut self, status: &mut Status) {
        status.ours = false;
        status.cleanup = false;
        status.last = None;
        self.0
            .retain(|c| c.target != status.target || c.matches(*status));
        if let Some(c) = self.0.iter().find(|c| c.matches(*status)) {
            status.ours = true;
            status.last = c.last;
            status.cleanup = c.cleanup;
        }
    }
    pub fn reconcile_scan(&mut self, devices: &mut [crate::discovery::Device]) -> Res<()> {
        // A missing peer or a different owner ends the lease. A later flags=3
        // reply alone cannot prove that the new host is R HUB.
        let mut seen = Vec::new();
        for status in devices
            .iter_mut()
            .flat_map(|d| &mut d.peers)
            .filter_map(|p| p.light.as_mut())
        {
            seen.push(status.target);
            self.reconcile(status);
        }
        let lost = self
            .0
            .iter()
            .any(|c| c.target.uses_host() && !seen.contains(&c.target));
        self.0.retain(|c| seen.contains(&c.target));
        if lost {
            Err(incomplete())
        } else {
            Ok(())
        }
    }
    pub fn apply(&mut self, change: Change) -> Res<()> {
        let target = match change {
            Change::Set(t, _) | Change::Release(t) => t,
        };
        let (mut dev, e) = connect(target)?;
        self.send(&mut dev, e, change)
    }
    pub(super) fn send(
        &mut self,
        dev: &mut impl Transport,
        e: Endpoint,
        change: Change,
    ) -> Res<()> {
        let t = e.status.target;
        let pos = self.0.iter().position(|c| c.target == t);
        let mut c = match pos {
            Some(i) if self.0[i].matches(e.status) => self.0.remove(i),
            Some(i) => {
                self.0.remove(i);
                return Err(mismatch());
            }
            None => Claim::new(t),
        };
        let result = match change {
            Change::Release(target) if t == target && pos.is_some() && t.uses_host() => {
                c.release(dev, &e)
            }
            Change::Set(target, paint) if t == target && t.accepts(paint) && !c.cleanup => {
                match c.set(dev, &e, paint) {
                    Ok(()) => {
                        c.last = Some(paint);
                        Ok(())
                    }
                    Err(err) => {
                        c.last = None;
                        if (c.rgb || c.profile) && c.release(dev, &e).is_err() {
                            Err(incomplete())
                        } else {
                            Err(err)
                        }
                    }
                }
            }
            _ => Err(mismatch()),
        };
        if c.last.is_some() || c.rgb || c.profile {
            self.0.push(c)
        }
        result
    }
    pub fn release_if_idle(&mut self) -> Res<()> {
        if self.0.iter().any(|c| c.target.uses_host() && !c.cleanup) && idle() {
            self.release_all(false)
        } else {
            Ok(())
        }
    }
    fn release_all(&mut self, retry: bool) -> Res<()> {
        let targets: Vec<_> = self
            .0
            .iter()
            .filter(|c| c.target.uses_host() && (retry || !c.cleanup))
            .map(|c| c.target)
            .collect();
        let mut result = Ok(());
        for t in targets {
            if let Err(e) = self.apply(Change::Release(t)) {
                result = Err(e)
            }
        }
        result
    }
    pub fn stop(&mut self) -> Res<()> {
        self.release_all(true)
    }
}
