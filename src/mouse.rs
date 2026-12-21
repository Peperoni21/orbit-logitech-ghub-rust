//! HID++ 2.0. Only use the vendor collection for long reports.
//! Never change flash or switch profiles as part of detection.
use crate::hidpp::{Binding, Hidpp, Transport};
use crate::lang::tr;
use crate::{Battery, Res};
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const WIRED: u16 = 0xc09b;
pub const RADIO: u16 = 0xc54d;
const MODEL: [u8; 6] = [0x40, 0xa9, 0xc0, 0x9b, 0, 0];
pub const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub x: u16,
    pub y: u16,
    pub lift: u8,
    pub hz: u16,
}

#[derive(Clone, Debug)]
pub struct Mouse {
    pub target: Binding,
    pub battery: Option<Battery>,
    pub usb: bool,
    pub address: u8,
    pub onboard: bool,
    pub settings: Settings,
    pub steps: Vec<u16>,
    pub mask: u8,
}
impl Mouse {
    pub fn validate(&self, want: Settings) -> Res<()> {
        dpi_params(want, &self.steps)?;
        if want.hz != self.settings.hz {
            rate_index(self.mask, want.hz)?;
        }
        Ok(())
    }
}
struct Device {
    link: Hidpp,
    target: Binding,
    dpi: u8,
    rate: u8,
    memory: u8,
}
#[derive(Default)]
pub struct Session(Option<Binding>);

pub(crate) fn decode_ladder(bytes: &[u8]) -> Res<Option<Vec<u16>>> {
    let mut list = Vec::<u16>::new();
    let mut step = None;
    let bad = tr("Повреждён список DPI", "Invalid DPI list");
    for chunk in bytes.as_chunks::<2>().0 {
        let n = u16::from_be_bytes([chunk[0], chunk[1]]);
        if n == 0 {
            if list.is_empty() || step.is_some() {
                return Err(bad.into());
            }
            return Ok(Some(list));
        }
        if n & 0xe000 == 0xe000 {
            if list.is_empty() || step.is_some() || n == 0xe000 {
                return Err(bad.into());
            }
            step = Some(n & 0x1fff);
            continue;
        }
        if !(100..=44000).contains(&n) || list.last().is_some_and(|&last| n <= last) {
            return Err(bad.into());
        }
        if let Some(delta) = step.take() {
            let last = *list.last().ok_or(bad)?;
            for v in (last as usize + delta as usize..n as usize).step_by(delta as usize) {
                list.push(v as u16)
            }
        }
        list.push(n);
    }
    Ok(None)
}
pub fn nearest(steps: &[u16], val: u16) -> u16 {
    steps
        .iter()
        .copied()
        .min_by_key(|x| x.abs_diff(val))
        .unwrap_or(val)
}
fn rate_index(mask: u8, hz: u16) -> Res<u8> {
    RATES
        .iter()
        .position(|&n| n == hz)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| i as u8)
        .ok_or(tr("Частота недоступна", "Polling rate unavailable").into())
}
fn dpi_params(s: Settings, steps: &[u16]) -> Res<[u8; 6]> {
    if !(1..=3).contains(&s.lift) || [s.x, s.y].iter().any(|v| steps.binary_search(v).is_err()) {
        return Err(tr(
            "Проверьте DPI и высоту отрыва",
            "Check DPI and lift-off distance",
        )
        .into());
    }
    let [a, b] = s.x.to_be_bytes();
    let [c, d] = s.y.to_be_bytes();
    Ok([0, a, b, c, d, s.lift])
}
pub(crate) fn matches_model(info: &[u8]) -> bool {
    info.get(7..13) == Some(MODEL.as_slice())
}

// 8061 queries address each transport separately. The setter targets the
// active transport and takes only the rate index.
fn channel(addr: u8) -> u8 {
    u8::from(addr != 0xff)
}
fn current_rate(addr: u8, mut request: impl FnMut(u8, &[u8]) -> Res<[u8; 16]>) -> Res<u16> {
    let i = request(2, &[channel(addr)])?[0];
    RATES
        .get(i as usize)
        .copied()
        .ok_or(tr("Неизвестная частота", "Unknown polling rate").into())
}
fn available_rates(addr: u8, mut request: impl FnMut(u8, &[u8]) -> Res<[u8; 16]>) -> Res<u8> {
    let link = request(0, &[channel(addr)])?[1];
    let active = request(1, &[])?[1];
    Ok(link & active & 127)
}
impl Device {
    fn open(api: &HidApi) -> Res<Self> {
        let mut last = String::from(tr(
            "Подключите приёмник или кабель USB",
            "Connect the receiver or USB cable",
        ));
        for pid in [WIRED, RADIO] {
            let mut candidates = api
                .device_list()
                .filter(|d| d.product_id() == pid && crate::hidpp::usb_long(d));
            if let Some(info) = candidates.next() {
                if candidates.next().is_some() {
                    return Err(tr(
                        "Подключите только одну мышь этого типа",
                        "Connect only one mouse of this type",
                    )
                    .into());
                }
                let hid = match info.open_device(api) {
                    Ok(d) => d,
                    Err(_) => {
                        last = tr(
                            "Нет доступа к HID мыши",
                            "Cannot access the mouse HID interface",
                        )
                        .into();
                        continue;
                    }
                };
                let container = crate::discovery::container::id(info);
                let mut d = Self {
                    link: Hidpp::new(hid, None),
                    target: Binding::new(pid, 255, container, [0; 4]),
                    dpi: 0,
                    rate: 0,
                    memory: 0,
                };
                // An empty slot does not imply the remaining slots are empty.
                let end = if pid == WIRED { 1 } else { 6 };
                for slot in 1..=end {
                    if slot > 1 {
                        d.link
                            .limit(Some(std::time::Instant::now() + Duration::from_millis(115)));
                    }
                    d.link.addr = if pid == WIRED { 255 } else { slot };
                    let info = match d.link.feature(3).and_then(|f| d.link.call(f, 0, &[])) {
                        Ok(reply) => reply,
                        Err(e) => {
                            last = e;
                            continue;
                        }
                    };
                    if !matches_model(&info) {
                        last =
                            tr("Модель мыши не подтверждена", "Mouse model not confirmed").into();
                        if pid == WIRED {
                            break;
                        }
                        continue;
                    }
                    d.link.limit(None);
                    d.target =
                        Binding::new(pid, d.link.addr, container, info[1..5].try_into().unwrap());
                    d.dpi = d.link.feature(0x2202)?;
                    d.rate = d.link.feature(0x8061)?;
                    d.memory = d.link.feature(0x8100)?;
                    return Ok(d);
                }
            }
        }
        Err(last)
    }
    fn onboard(&mut self) -> Res<bool> {
        match self.link.call(self.memory, 2, &[])?[0] {
            1 => Ok(true),
            2 => Ok(false),
            _ => Err(tr("Неизвестный режим мыши", "Unknown mouse mode").into()),
        }
    }
    fn change_mode(&mut self, onboard: bool) -> Res<()> {
        self.link
            .call(self.memory, 1, &[if onboard { 1 } else { 2 }])?;
        if self.onboard()? != onboard {
            return Err(tr(
                "Мышь не подтвердила смену режима",
                "Mouse mode change not confirmed",
            )
            .into());
        }
        Ok(())
    }
    fn steps(&mut self) -> Res<Vec<u16>> {
        let mut data = vec![];
        for page in 0..12 {
            let reply = self.link.call(self.dpi, 2, &[0, 0, page])?;
            if reply[..3] != [0, 0, page] {
                return Err(tr("Неверная страница DPI", "Invalid DPI page").into());
            }
            data.extend_from_slice(&reply[3..]);
            if let Some(list) = decode_ladder(&data)? {
                return Ok(list);
            }
        }
        Err(tr("Не удалось прочитать шаги DPI", "Could not read DPI steps").into())
    }
    fn current(&mut self) -> Res<Settings> {
        let r = self.link.call(self.dpi, 5, &[0])?;
        let hz = current_rate(self.link.addr, |func, args| {
            self.link.call(self.rate, func, args)
        })?;
        Ok(Settings {
            x: u16::from_be_bytes([r[1], r[2]]),
            y: u16::from_be_bytes([r[5], r[6]]),
            lift: r[9],
            hz,
        })
    }
    fn snapshot(&mut self) -> Res<Mouse> {
        let onboard = self.onboard()?;
        let settings = self.current()?;
        let mask = available_rates(self.link.addr, |func, args| {
            self.link.call(self.rate, func, args)
        })?;
        let steps = self.steps()?;
        let battery = self
            .link
            .feature(0x1004)
            .and_then(|f| self.link.call(f, 1, &[]))
            .ok()
            .and_then(|r| Battery::from_reply(&r));
        Ok(Mouse {
            target: self.target,
            settings,
            steps,
            battery,
            mask,
            onboard,
            usb: self.link.addr == 255,
            address: self.link.addr,
        })
    }
    fn write_settings(&mut self, want: Settings, steps: &[u16], mask: u8) -> Res<()> {
        let current = self.current()?;
        if (current.x, current.y, current.lift) != (want.x, want.y, want.lift) {
            self.link.call(self.dpi, 6, &dpi_params(want, steps)?)?;
        }
        if current.hz != want.hz {
            self.link
                .call(self.rate, 3, &[rate_index(mask, want.hz)?])?;
        }
        // Read back without issuing another write while the link settles.
        let mut got = self.current()?;
        for ms in [50, 150, 300] {
            if got == want {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(ms));
            got = self.current()?;
        }
        if got.hz != want.hz {
            return Err(tr_format!(
                "Мышь сообщает {} Гц вместо {} Гц",
                "Mouse reports {} Hz instead of {} Hz",
                got.hz,
                want.hz
            ));
        }
        if got != want {
            return Err(tr(
                "Мышь не подтвердила DPI или высоту отрыва",
                "DPI or lift-off distance not confirmed",
            )
            .into());
        }
        Ok(())
    }
}
pub fn read() -> Res<Mouse> {
    read_from(&HidApi::new().map_err(|e| e.to_string())?)
}
pub fn read_from(api: &HidApi) -> Res<Mouse> {
    Device::open(api)?.snapshot()
}
impl Session {
    pub fn apply(&mut self, want: Settings, target: Binding) -> Res<()> {
        self.configure(target, |_| want, false)
    }
    pub fn apply_radio_rate(&mut self, hz: u16, target: Binding) -> Res<()> {
        self.configure(target, |s| Settings { hz, ..s }, true)
    }
    fn configure(
        &mut self,
        target: Binding,
        select: impl FnOnce(Settings) -> Settings,
        radio_only: bool,
    ) -> Res<()> {
        let mut dev = Device::open(&HidApi::new().map_err(|e| e.to_string())?)?;
        if radio_only && dev.link.addr == 255 {
            return Err(tr("Мышь переключилась на USB", "Mouse switched to USB").into());
        }
        target.confirmed(dev.target)?;
        if self
            .0
            .is_some_and(|id| id.local_key() != dev.target.local_key())
        {
            return Err(tr("Уже активна другая мышь", "Another mouse is active").into());
        }
        let old = dev.snapshot()?;
        let want = select(old.settings);
        old.validate(want)?;
        if want == old.settings {
            return Ok(());
        }
        if old.onboard {
            self.0 = Some(dev.target);
            if let Err(e) = dev.change_mode(false) {
                if dev.onboard() == Ok(true) {
                    self.0 = None;
                }
                return Err(e);
            }
        }
        if let Err(e) = dev.write_settings(want, &old.steps, old.mask) {
            let undo = if old.onboard {
                let r = dev.change_mode(true);
                if r.is_ok() {
                    self.0 = None
                }
                r
            } else {
                dev.write_settings(old.settings, &old.steps, old.mask)
            };
            return Err(if undo.is_ok() {
                tr_format!("{e}. Изменения отменены", "{e}. Changes reverted")
            } else {
                tr_format!("{e}. Проверьте режим мыши", "{e}. Check mouse mode")
            });
        }
        Ok(())
    }
    pub fn restore(&mut self, target: Binding) -> Res<()> {
        let mut dev = Device::open(&HidApi::new().map_err(|e| e.to_string())?)?;
        target.confirmed(dev.target)?;
        if self
            .0
            .is_some_and(|id| id.local_key() != dev.target.local_key())
        {
            return Err(tr("Подключена другая мышь", "A different mouse is connected").into());
        }
        if !dev.onboard()? {
            dev.change_mode(true)?;
        }
        self.0 = None;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages() {
        let bytes = [
            0, 100, 224, 1, 0, 200, 224, 2, 1, 244, 224, 5, 3, 232, 224, 10, 7, 208, 224, 20, 19,
            136, 224, 50, 39, 16, 224, 100, 78, 32, 224, 125, 125, 0, 224, 200, 171, 224, 0, 0,
        ];
        for n in [13, 26, 39] {
            assert!(decode_ladder(&bytes[..n]).unwrap().is_none())
        }
        let s = decode_ladder(&bytes).unwrap().unwrap();
        assert_eq!(s.len(), 957);
        assert_eq!(s.last(), Some(&44000));
        assert_eq!(nearest(&s, 1597), 1600);
        assert_eq!(nearest(&s, 44001), 44000)
    }
    #[test]
    fn wrong_device_rejected() {
        assert!(!matches_model(&[0; 16]));
        assert!(!matches_model(&[0; 4]))
    }
    #[test]
    fn packet() {
        let s = Settings {
            x: 800,
            y: 1600,
            lift: 2,
            hz: 1000,
        };
        assert_eq!(dpi_params(s, &[800, 1600]).unwrap(), [0, 3, 32, 6, 64, 2]);
        assert!(dpi_params(s, &[800]).is_err());
        assert!(rate_index(15, 8000).is_err());
        assert_eq!(rate_index(127, 1000), Ok(3))
    }
    #[test]
    fn bad_ladders() {
        for b in [[224, 2, 0, 0], [0, 100, 224, 0], [0, 100, 0, 99]] {
            assert!(decode_ladder(&b).is_err())
        }
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    fn trace(func: u8, args: &[u8]) -> Res<[u8; 16]> {
        let wireless = args.first() == Some(&1);
        let mut r = [0; 16];
        match func {
            0 => r[1] = if wireless { 127 } else { 15 },
            1 => r[1] = 127,
            2 => r[0] = if wireless { 4 } else { 3 },
            _ => panic!("only read requests expected"),
        }
        Ok(r)
    }
    #[test]
    fn correct_active_channel() {
        assert_eq!(current_rate(1, trace), Ok(2000));
        assert_eq!(current_rate(255, trace), Ok(1000));
    }
    #[test]
    fn rates_from_link_capabilities() {
        assert_eq!(available_rates(255, trace), Ok(15));
        assert_eq!(available_rates(1, trace), Ok(127));
    }
}
