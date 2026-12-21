//! HID++ 2.0. Only use the vendor collection for long reports.
//! Never change flash or switch profiles as part of detection.
use crate::{Battery, Res};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const WIRED: u16 = 0xc09b;
const RADIO: u16 = 0xc54d;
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
    pub battery: Option<Battery>,
    pub usb: bool,
    pub onboard: bool,
    pub settings: Settings,
    pub steps: Vec<u16>,
    pub mask: u8,
}
struct Device {
    hid: HidDevice,
    addr: u8,
    seq: u8,
    serial: [u8; 4],
    dpi: u8,
    rate: u8,
    memory: u8,
}
#[derive(Default)]
pub struct Session(Option<[u8; 4]>);

fn decode_ladder(bytes: &[u8]) -> Res<Option<Vec<u16>>> {
    let mut list = Vec::<u16>::new();
    let mut step = None;
    let bad = "Повреждён список DPI";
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
        .ok_or("Частота недоступна".into())
}
fn dpi_params(s: Settings, steps: &[u16]) -> Res<[u8; 6]> {
    if !(1..=3).contains(&s.lift) || [s.x, s.y].iter().any(|v| steps.binary_search(v).is_err()) {
        return Err("Проверьте DPI и высоту отрыва".into());
    }
    let [a, b] = s.x.to_be_bytes();
    let [c, d] = s.y.to_be_bytes();
    Ok([0, a, b, c, d, s.lift])
}
fn matches_model(info: &[u8]) -> bool {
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
        .ok_or("Неизвестная частота".into())
}
fn available_rates(addr: u8, mut request: impl FnMut(u8, &[u8]) -> Res<[u8; 16]>) -> Res<u8> {
    let link = request(0, &[channel(addr)])?[1];
    let active = request(1, &[])?[1];
    Ok(link & active & 127)
}
impl Device {
    fn open() -> Res<Self> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let mut last = String::from("Подключите приёмник или кабель USB");
        for pid in [WIRED, RADIO] {
            for info in api.device_list().filter(|d| {
                d.vendor_id() == 0x46d
                    && d.product_id() == pid
                    && d.usage_page() == 0xff00
                    && d.usage() == 2
            }) {
                let hid = match info.open_device(&api) {
                    Ok(d) => d,
                    Err(_) => {
                        last = "Нет доступа к HID мыши".into();
                        continue;
                    }
                };
                let mut d = Self {
                    hid,
                    addr: 0,
                    seq: 7,
                    serial: [0; 4],
                    dpi: 0,
                    rate: 0,
                    memory: 0,
                };
                // A single paired mouse normally uses slot 1. Try the other slots only if another device answered.
                for slot in 1..=6 {
                    d.addr = if pid == WIRED { 255 } else { slot };
                    let info = match d.feature(3).and_then(|f| d.call(f, 0, &[])) {
                        Ok(reply) => reply,
                        Err(e) => {
                            last = e;
                            break;
                        }
                    };
                    if !matches_model(&info) {
                        last = "Модель мыши не подтверждена".into();
                        if pid == WIRED {
                            break;
                        }
                        continue;
                    }
                    d.serial.copy_from_slice(&info[1..5]);
                    d.dpi = d.feature(0x2202)?;
                    d.rate = d.feature(0x8061)?;
                    d.memory = d.feature(0x8100)?;
                    return Ok(d);
                }
            }
        }
        Err(last)
    }
    fn call(&mut self, feature: u8, func: u8, data: &[u8]) -> Res<[u8; 16]> {
        self.seq = self.seq % 15 + 1;
        let cmd = (func << 4) | self.seq;
        let mut p = [0u8; 20];
        p[..4].copy_from_slice(&[0x11, self.addr, feature, cmd]);
        p[4..4 + data.len()].copy_from_slice(data);
        self.hid
            .write(&p)
            .map_err(|_| "Не удалось отправить запрос мыши")?;
        let until = Instant::now() + Duration::from_millis(if feature == 0 { 1600 } else { 1100 });
        let mut r = [0; 64];
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let n = self
                .hid
                .read_timeout(&mut r, left.as_millis() as i32)
                .map_err(|_| "Ошибка чтения HID мыши")?;
            if n == 0 {
                break;
            }
            if n < 6 || r[1] != self.addr || r[0] != 0x11 {
                continue;
            }
            if [0xff, 0x8f].contains(&r[2]) && r[3..5] == [feature, cmd] {
                return Err(format!(
                    "HID++ {:02X} · команда {:02X}/{func}",
                    r[5], feature
                ));
            }
            if n >= 20 && r[2..4] == [feature, cmd] {
                return Ok(r[4..20].try_into().unwrap());
            }
        }
        Err("Разбудите мышь и обновите данные".into())
    }
    fn feature(&mut self, id: u16) -> Res<u8> {
        let f = self.call(0, 0, &id.to_be_bytes())?[0];
        if f == 0 || f == 255 {
            Err(format!("Функция {id:04X} недоступна"))
        } else {
            Ok(f)
        }
    }
    fn onboard(&mut self) -> Res<bool> {
        match self.call(self.memory, 2, &[])?[0] {
            1 => Ok(true),
            2 => Ok(false),
            _ => Err("Неизвестный режим мыши".into()),
        }
    }
    fn change_mode(&mut self, onboard: bool) -> Res<()> {
        self.call(self.memory, 1, &[if onboard { 1 } else { 2 }])?;
        if self.onboard()? != onboard {
            return Err("Мышь не подтвердила смену режима".into());
        }
        Ok(())
    }
    fn steps(&mut self) -> Res<Vec<u16>> {
        let mut data = vec![];
        for page in 0..12 {
            let reply = self.call(self.dpi, 2, &[0, 0, page])?;
            if reply[..3] != [0, 0, page] {
                return Err("Неверная страница DPI".into());
            }
            data.extend_from_slice(&reply[3..]);
            if let Some(list) = decode_ladder(&data)? {
                return Ok(list);
            }
        }
        Err("Не удалось прочитать шаги DPI".into())
    }
    fn current(&mut self) -> Res<Settings> {
        let r = self.call(self.dpi, 5, &[0])?;
        let hz = current_rate(self.addr, |func, args| self.call(self.rate, func, args))?;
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
        let mask = available_rates(self.addr, |func, args| self.call(self.rate, func, args))?;
        let steps = self.steps()?;
        let battery = self
            .feature(0x1004)
            .and_then(|f| self.call(f, 1, &[]))
            .ok()
            .and_then(|r| Battery::from_reply(&r));
        Ok(Mouse {
            settings,
            steps,
            battery,
            mask,
            onboard,
            usb: self.addr == 255,
        })
    }
    fn write_settings(&mut self, want: Settings, steps: &[u16], mask: u8) -> Res<()> {
        let current = self.current()?;
        if (current.x, current.y, current.lift) != (want.x, want.y, want.lift) {
            self.call(self.dpi, 6, &dpi_params(want, steps)?)?;
        }
        if current.hz != want.hz {
            self.call(self.rate, 3, &[rate_index(mask, want.hz)?])?;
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
            return Err(format!("Мышь сообщает {} Гц вместо {} Гц", got.hz, want.hz));
        }
        if got != want {
            return Err("Мышь не подтвердила DPI или высоту отрыва".into());
        }
        Ok(())
    }
}
pub fn read() -> Res<Mouse> {
    Device::open()?.snapshot()
}
impl Session {
    pub fn apply(&mut self, want: Settings) -> Res<()> {
        self.configure(|_| want, false)
    }
    pub fn apply_radio_rate(&mut self, hz: u16) -> Res<()> {
        self.configure(|s| Settings { hz, ..s }, true)
    }
    fn configure(
        &mut self,
        select: impl FnOnce(Settings) -> Settings,
        radio_only: bool,
    ) -> Res<()> {
        let mut dev = Device::open()?;
        if radio_only && dev.addr == 255 {
            return Err("Мышь переключилась на USB".into());
        }
        if self.0.is_some_and(|id| id != dev.serial) {
            return Err("Уже активна другая мышь".into());
        }
        let old = dev.snapshot()?;
        let want = select(old.settings);
        dpi_params(want, &old.steps)?;
        rate_index(old.mask, want.hz)?;
        if want == old.settings {
            return Ok(());
        }
        if old.onboard {
            self.0 = Some(dev.serial);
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
                format!("{e}. Изменения отменены")
            } else {
                format!("{e}. Проверьте режим мыши")
            });
        }
        Ok(())
    }
    pub fn restore(&mut self) -> Res<()> {
        let mut dev = Device::open()?;
        if self.0.is_some_and(|id| id != dev.serial) {
            return Err("Подключена другая мышь".into());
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
