use crate::{control, Battery, Res};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

pub const THRESHOLDS: [u8; 5] = [0, 5, 10, 15, 20];
static LIMIT: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub close_to_tray: bool,
    pub low_battery: u8,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            low_battery: 0,
        }
    }
}
impl Options {
    pub fn load() -> Res<Self> {
        let path = control::config()?.with_file_name("app.json");
        let o = match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes)
                .map_err(|_| crate::lang::tr("Проверьте app.json", "Check app.json"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.to_string()),
        };
        if !THRESHOLDS.contains(&o.low_battery) {
            return Err("app.json: low_battery".into());
        }
        LIMIT.store(o.low_battery, Ordering::Relaxed);
        Ok(o)
    }
    pub fn save(self) -> Res<()> {
        control::store(control::config()?.with_file_name("app.json"), &self)?;
        LIMIT.store(self.low_battery, Ordering::Relaxed);
        Ok(())
    }
}

#[derive(Default)]
pub struct Alerts {
    threshold: u8,
    warned: [bool; 2],
}
impl Alerts {
    pub fn check(&mut self, levels: [Option<Battery>; 2]) -> [bool; 2] {
        self.observe(levels, LIMIT.load(Ordering::Relaxed))
    }
    fn observe(&mut self, levels: [Option<Battery>; 2], threshold: u8) -> [bool; 2] {
        if self.threshold != threshold {
            self.warned = [false; 2];
            self.threshold = threshold;
        }
        let mut notify = [false; 2];
        for (i, level) in levels.into_iter().enumerate() {
            let Some(b) = level else { continue };
            if b.charging || b.pct >= threshold.saturating_add(5) {
                self.warned[i] = false;
            } else if threshold > 0 && b.pct <= threshold && !self.warned[i] {
                self.warned[i] = true;
                notify[i] = true;
            }
        }
        notify
    }
}
#[test]
fn separate_alerts_without_sleep_or_threshold_spam() {
    let mut a = Alerts::default();
    let b = |pct| {
        Some(Battery {
            pct,
            charging: false,
        })
    };
    assert_eq!(a.observe([b(0), b(4)], 0), [false, false]);
    assert_eq!(a.observe([b(15), b(80)], 15), [true, false]);
    assert_eq!(a.observe([None, b(15)], 15), [false, true]);
    assert_eq!(a.observe([b(16), b(12)], 15), [false, false]);
    assert_eq!(a.observe([b(14), b(11)], 15), [false, false]);
    a.observe(
        [
            b(20),
            Some(Battery {
                pct: 11,
                charging: true,
            }),
        ],
        15,
    );
    assert_eq!(a.observe([b(14), b(10)], 15), [true, true]);
}
