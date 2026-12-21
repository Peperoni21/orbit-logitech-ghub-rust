//! G403 HERO, direct USB only. This model uses the older single-axis DPI
//! and millisecond report-rate features, not the SUPERLIGHT 2 protocol.
//! Only a manual action may change software mode. Never write profile flash.
use crate::{
    hidpp::{Binding, Hidpp, Transport},
    lang::tr,
    mouse, Res,
};
use hidapi::HidApi;
pub const PID: u16 = 0xc08f;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Values {
    pub dpi: u16,
    pub hz: Option<u16>,
}
#[derive(Clone, Debug)]
pub struct State {
    pub target: Binding,
    pub current: Values,
    pub steps: Vec<u16>,
    pub rates: Vec<u16>,
    pub onboard: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum Change {
    Apply { before: Values, want: Values },
    Onboard,
}
fn interval(hz: u16) -> Option<u8> {
    match hz {
        1000 => Some(1),
        500 => Some(2),
        250 => Some(4),
        125 => Some(8),
        _ => None,
    }
}
fn rates(mask: u8) -> Vec<u16> {
    [125, 250, 500, 1000]
        .into_iter()
        .filter(|&hz| interval(hz).is_some_and(|ms| mask & (1 << (ms - 1)) != 0))
        .collect()
}
fn dpi_list(data: [u8; 16]) -> Res<Vec<u16>> {
    if data[0] == 0 {
        if let Some(list) = mouse::decode_ladder(&data[1..])? {
            return Ok(list);
        }
    }
    Err(tr("Неверный список DPI", "Invalid DPI list").into())
}
fn current_dpi(data: [u8; 16], steps: &[u16]) -> Res<u16> {
    let value = u16::from_be_bytes([data[1], data[2]]);
    let active = if value == 0 {
        u16::from_be_bytes([data[3], data[4]])
    } else {
        value
    };
    if data[0] == 0 && steps.contains(&active) {
        Ok(active)
    } else {
        Err(tr("Неверный ответ DPI", "Invalid DPI reply").into())
    }
}
fn changed_rate(state: &State, next: Values) -> Res<Option<u8>> {
    if !state.steps.contains(&next.dpi) {
        return Err(tr("DPI недоступен", "DPI unavailable").into());
    }
    if state.current.hz == next.hz {
        return Ok(None);
    }
    next.hz
        .filter(|hz| state.current.hz.is_some() && state.rates.contains(hz))
        .and_then(interval)
        .map(Some)
        .ok_or_else(|| tr("Частота недоступна", "Polling rate unavailable").into())
}

struct Device<T> {
    target: Binding,
    link: T,
    dpi: u8,
    rate: Option<u8>,
    memory: u8,
}
impl Device<Hidpp> {
    fn open(api: &HidApi) -> Result<Self, &'static str> {
        let mut endpoints = api
            .device_list()
            .filter(|i| i.product_id() == PID && crate::hidpp::usb_long(i));
        let info = endpoints.next().ok_or("no-long-hid")?;
        if endpoints.next().is_some() {
            return Err("multiple-endpoints");
        }
        let mut link = Hidpp::new(info.open_device(api).map_err(|_| "open-hid")?, None);
        let dpi = link.feature(0x2201).map_err(|_| "feature-2201")?;
        let memory = link.feature(0x8100).map_err(|_| "feature-8100")?;
        let rate = link.feature(0x8060).ok();
        let unit = link
            .feature(3)
            .and_then(|f| link.call(f, 0, &[]))
            .ok()
            .map(|r| r[1..5].try_into().unwrap())
            .unwrap_or_default();
        let target = Binding::new(PID, 255, crate::discovery::container::id(info), unit);
        Ok(Self {
            target,
            link,
            dpi,
            rate,
            memory,
        })
    }
}

impl<T: Transport> Device<T> {
    fn onboard(&mut self) -> Res<bool> {
        match self.link.call(self.memory, 2, &[])?[0] {
            1 => Ok(true),
            2 => Ok(false),
            _ => Err("G403 HERO: 8100".into()),
        }
    }
    fn mode(&mut self, onboard: bool) -> Res<()> {
        self.link
            .call(self.memory, 1, &[if onboard { 1 } else { 2 }])?;
        if self.onboard()? != onboard {
            return Err(tr("Режим не подтверждён", "Mode not confirmed").into());
        }
        Ok(())
    }
    fn poll_rate(&mut self, rates: &[u16]) -> Res<Option<u16>> {
        let Some(f) = self.rate.filter(|_| !rates.is_empty()) else {
            return Ok(None);
        };
        let ms = self.link.call(f, 1, &[])?[0];
        Ok(rates.iter().copied().find(|hz| interval(*hz) == Some(ms)))
    }
    fn values(&mut self, steps: &[u16], rates: &[u16]) -> Res<Values> {
        let dpi = current_dpi(self.link.call(self.dpi, 2, &[0])?, steps)?;
        let hz = self.poll_rate(rates)?;
        Ok(Values { dpi, hz })
    }
    // Only stable, non-identifying stage names can appear in the clipboard report.
    fn read(&mut self) -> Result<State, &'static str> {
        let onboard = self.onboard().map_err(|_| "mode-8100")?;
        let steps = dpi_list(
            self.link
                .call(self.dpi, 1, &[0, 0])
                .map_err(|_| "list-2201")?,
        )
        .map_err(|_| "invalid-list-2201")?;
        let dpi = current_dpi(
            self.link.call(self.dpi, 2, &[0]).map_err(|_| "read-2201")?,
            &steps,
        )
        .map_err(|_| "invalid-dpi-2201")?;
        let mut rates = self
            .rate
            .and_then(|f| self.link.call(f, 0, &[]).ok())
            .map(|r| rates(r[0]))
            .unwrap_or_default();
        let hz = self.poll_rate(&rates).ok().flatten();
        if hz.is_none() {
            rates.clear()
        }
        Ok(State {
            target: self.target,
            current: Values { dpi, hz },
            steps,
            rates,
            onboard,
        })
    }
    fn write(&mut self, state: &State, want: Values) -> Res<()> {
        // Re-read after switching to software mode, which can change both values.
        let now = self.values(&state.steps, &state.rates)?;
        if now.hz.is_some() != want.hz.is_some() {
            return Err(tr(
                "Не удалось проверить частоту",
                "Could not verify polling rate",
            )
            .into());
        }
        if now.dpi != want.dpi {
            let [hi, lo] = want.dpi.to_be_bytes();
            self.link.call(self.dpi, 3, &[0, hi, lo])?;
        }
        if now.hz != want.hz {
            let ms = want.hz.and_then(interval).ok_or("G403 HERO: 8060")?;
            self.link
                .call(self.rate.ok_or("G403 HERO: 8060")?, 2, &[ms])?;
        }
        for delay in [0, 70, 200] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            if self.values(&state.steps, &state.rates)? == want {
                return Ok(());
            }
        }
        Err(tr(
            "G403 HERO не подтвердила параметры",
            "G403 HERO did not confirm the settings",
        )
        .into())
    }
    fn apply(&mut self, change: Change) -> Res<()> {
        let Change::Apply { before, want } = change else {
            return self.mode(true);
        };
        let original = self.read()?;
        if before != original.current {
            return Err(tr(
                "Параметры изменились, обновите данные",
                "Settings changed, refresh first",
            )
            .into());
        }
        changed_rate(&original, want)?;
        if before == want {
            return Ok(());
        }
        let result = (|| {
            if original.onboard {
                self.mode(false)?
            }
            self.write(&original, want)
        })();
        if let Err(e) = result {
            if original.onboard && self.mode(true).is_err() {
                return Err(tr_format!(
                    "{e}. Проверьте режим G403",
                    "{e}. Check G403 mode"
                ));
            }
            return Err(e);
        }
        Ok(())
    }
}
pub fn read(api: &HidApi) -> Result<State, &'static str> {
    Device::open(api)?.read()
}
pub fn apply(change: Change, target: Binding) -> Res<()> {
    let mut device = Device::open(&HidApi::new().map_err(|e| e.to_string())?)?;
    target.confirmed(device.target)?;
    device.apply(change)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn g403_capabilities_are_not_superlight_rates() {
        assert_eq!(rates(0x8b), [125, 250, 500, 1000]);
        assert_eq!(rates(0x03), [500, 1000]);
        assert!(rates(0).is_empty());
        assert_eq!(interval(4000), None);
        let state = State {
            target: Binding::sample(PID),
            current: Values {
                dpi: 800,
                hz: Some(1000),
            },
            steps: vec![800, 1600],
            rates: rates(3),
            onboard: true,
        };
        assert_eq!(
            changed_rate(
                &state,
                Values {
                    dpi: 1600,
                    hz: Some(500)
                }
            ),
            Ok(Some(2))
        );
        assert!(changed_rate(
            &state,
            Values {
                dpi: 900,
                hz: Some(1000)
            }
        )
        .is_err());
        assert!(changed_rate(
            &state,
            Values {
                dpi: 800,
                hz: Some(125)
            }
        )
        .is_err());
    }
    #[test]
    fn g403_decodes_one_axis_and_default_dpi() {
        let mut reply = [0; 16];
        reply[1..7].copy_from_slice(&[0, 100, 0xe0, 50, 0x64, 0]);
        let steps = dpi_list(reply).unwrap();
        assert_eq!(steps[1], 150);
        assert_eq!(steps.last(), Some(&25600));
        reply.fill(0);
        reply[3..5].copy_from_slice(&800u16.to_be_bytes());
        assert_eq!(current_dpi(reply, &steps), Ok(800));
        reply[1..3].copy_from_slice(&1600u16.to_be_bytes());
        assert_eq!(current_dpi(reply, &steps), Ok(1600));
        reply[0] = 1;
        assert!(current_dpi(reply, &steps).is_err());
        assert!(dpi_list(reply).is_err());
    }
    #[derive(Default)]
    struct Mouse {
        software: bool,
        dpi: u16,
        ms: u8,
        writes: Vec<Vec<u8>>,
        reject_rate: bool,
    }
    impl Transport for Mouse {
        fn call(&mut self, feature: u8, func: u8, data: &[u8]) -> Res<[u8; 16]> {
            let mut out = [0u8; 16];
            match (feature, func, data) {
                (10, 2, []) => out[0] = if self.software { 2 } else { 1 },
                (10, 1, [mode @ (1 | 2)]) => {
                    self.software = *mode == 2;
                    self.writes.push(vec![10, 1, *mode]);
                }
                (3, 1, [0, 0]) => out[1..7].copy_from_slice(&[0, 100, 0xe0, 50, 0x64, 0]),
                (3, 2, [0]) => out[1..3].copy_from_slice(&self.dpi.to_be_bytes()),
                (3, 3, [0, hi, lo]) if self.software => {
                    self.dpi = u16::from_be_bytes([*hi, *lo]);
                    self.writes.push(vec![3, 3, 0, *hi, *lo]);
                }
                (5, 0, []) => out[0] = 0x8b,
                (5, 1, []) => out[0] = self.ms,
                (5, 2, [ms]) if self.software => {
                    self.writes.push(vec![5, 2, *ms]);
                    if self.reject_rate {
                        return Err("rejected".into());
                    }
                    self.ms = *ms;
                }
                _ => panic!("Unexpected HID++ request {feature}/{func} {data:?}"),
            }
            Ok(out)
        }
    }
    fn simulated() -> Device<Mouse> {
        Device {
            target: Binding::sample(PID),
            link: Mouse {
                dpi: 800,
                ms: 1,
                ..Default::default()
            },
            dpi: 3,
            rate: Some(5),
            memory: 10,
        }
    }
    #[test]
    fn g403_read_only_until_apply_then_verify_each_setting() {
        let mut mouse = simulated();
        let before = mouse.read().unwrap().current;
        assert_eq!(
            before,
            Values {
                dpi: 800,
                hz: Some(1000)
            }
        );
        let want = Values {
            dpi: 1600,
            hz: Some(500),
        };
        mouse
            .apply(Change::Apply {
                before,
                want: before,
            })
            .unwrap();
        assert!(mouse.link.writes.is_empty());
        mouse.apply(Change::Apply { before, want }).unwrap();
        assert_eq!(
            mouse.link.writes,
            [vec![10, 1, 2], vec![3, 3, 0, 6, 64], vec![5, 2, 2]]
        );
        assert_eq!(mouse.read().unwrap().current, want);
        mouse.apply(Change::Onboard).unwrap();
        assert!(mouse.onboard().unwrap());
    }
    #[test]
    fn g403_rejects_stale_values_and_restores_mode_on_error() {
        let mut mouse = simulated();
        let before = mouse.read().unwrap().current;
        let want = Values {
            hz: Some(125),
            ..before
        };
        assert!(mouse
            .apply(Change::Apply {
                before: want,
                want: before
            })
            .is_err());
        assert!(mouse.link.writes.is_empty());
        mouse.link.reject_rate = true;
        assert!(mouse.apply(Change::Apply { before, want }).is_err());
        assert_eq!(
            mouse.link.writes,
            [vec![10, 1, 2], vec![5, 2, 8], vec![10, 1, 1]]
        );
        assert!(mouse.onboard().unwrap());
    }
    #[test]
    fn g403_dpi_only_endpoint_never_gets_a_rate_write() {
        let mut mouse = simulated();
        mouse.rate = None;
        let before = mouse.read().unwrap().current;
        assert_eq!(before.hz, None);
        mouse
            .apply(Change::Apply {
                before,
                want: Values { dpi: 400, ..before },
            })
            .unwrap();
        assert_eq!(mouse.link.writes, [vec![10, 1, 2], vec![3, 3, 0, 1, 144]]);
    }
}
