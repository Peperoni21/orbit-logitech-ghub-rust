//! PRO X 2 / Centurion. All commands are addressed to the paired subdevice.
use crate::{hidpp::Binding, lang::tr};
use crate::{Battery, Res};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
mod eq;
pub const RECEIVER: u16 = 0x0af7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub tone: Option<u8>,
    pub sleep: Option<u8>,
    pub noise: Option<bool>,
    pub eq: Option<[i8; 5]>,
}
impl Settings {
    pub fn matches(self, actual: Self) -> bool {
        (self.eq.is_none() || self.eq == actual.eq)
            && (self.tone.is_none() || self.tone == actual.tone)
            && (self.noise.is_none() || self.noise == actual.noise)
            && (self.sleep.is_none() || self.sleep == actual.sleep)
    }
}
#[derive(Clone, Debug)]
pub struct Headset {
    pub target: Binding,
    pub battery: Battery,
    pub settings: Settings,
}

fn packet(flags: u8, data: &[u8]) -> [u8; 64] {
    let mut p = [0u8; 64];
    p[..3].copy_from_slice(&[0x51, data.len() as u8 + 1, flags]);
    p[3..3 + data.len()].copy_from_slice(data);
    p
}
fn frames(bridge: u8, f: u8, cmd: u8, args: &[u8]) -> Vec<[u8; 64]> {
    let size = (3 + args.len()) as u16;
    let [a, b] = size.to_be_bytes();
    let mut data = vec![bridge, 0x11, a, b, 0, f, cmd];
    data.extend_from_slice(args);
    let chunks = data.chunks(60);
    let last = chunks.len() - 1;
    chunks
        .enumerate()
        .map(|(i, part)| packet((2 * i + usize::from(i != last)) as u8, part))
        .collect()
}
fn parse(r: &[u8], bridge: u8, f: u8, cmd: u8) -> Res<Option<Vec<u8>>> {
    if r.len() < 5 || r[0] != 0x51 {
        return Ok(None);
    }
    let end = r[1] as usize + 2;
    if end > r.len() || end < 5 || r[2] != 0 {
        return Err(tr("Некорректный кадр гарнитуры", "Invalid headset packet").into());
    }
    let r = &r[..end];
    if r[3..].starts_with(&[0xff, bridge, 0x11]) {
        return Err(tr("Нет связи с гарнитурой", "Headset offline").into());
    }
    if r[3..5] != [bridge, 0x10] || end < 10 {
        return Ok(None);
    }
    if r[7] != 0 || u16::from_be_bytes([r[5], r[6]]) as usize != end - 7 {
        return Err(tr("Ошибка длины Centurion", "Invalid Centurion packet length").into());
    }
    if end >= 12 && r[8..11] == [255, f, cmd] {
        return Err(tr_format!(
            "Гарнитура отклонила команду ({:02X})",
            "Headset rejected the command ({:02X})",
            r[11]
        ));
    }
    if r[8..10] != [f, cmd] {
        return Ok(None);
    }
    Ok(Some(r[10..].to_vec()))
}
fn current_eq(mut read: impl FnMut(u8) -> Res<Vec<u8>>) -> Res<eq::Bands> {
    // Read selector 0x80 reflected the live change on the PRO X 2 receiver.
    // Reading selector 0x00 kept returning the old bands. This is NOT a write slot.
    const READ_ACTIVE: u8 = 0x80;
    eq::Bands::decode(&read(READ_ACTIVE)?)
}
struct Link {
    target: Binding,
    dev: HidDevice,
    b: u8,
}
impl Link {
    fn open(api: &HidApi) -> Res<Self> {
        let mut list = api.device_list().filter(|d| {
            d.vendor_id() == 0x46d
                && matches!(d.bus_type(), hidapi::BusType::Usb)
                && d.product_id() == RECEIVER
                && d.usage_page() == 0xffa0
                && d.usage() == 1
        });
        let info = list.next().ok_or(tr(
            "Подключите USB-приёмник PRO X 2",
            "Connect the PRO X 2 USB receiver",
        ))?;
        if list.next().is_some() {
            return Err(tr(
                "Оставьте один приёмник гарнитуры",
                "Connect only one headset receiver",
            )
            .into());
        }
        let dev = info.open_device(api).map_err(|_| {
            tr(
                "Нет доступа к HID гарнитуры",
                "Cannot access the headset HID interface",
            )
        })?;
        dev.write(&packet(0, &[0, 1, 0, 3]))
            .map_err(|e| e.to_string())?;
        for _ in 0..5 {
            let mut r = [0; 64];
            let n = dev.read_timeout(&mut r, 600).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if n >= 8 && r[..5] == [0x51, 6, 0, 0, 1] && r[5] != 0 {
                return Ok(Self {
                    dev,
                    b: r[5],
                    target: Binding::usb(info),
                });
            }
        }
        Err(tr("Приёмник не ответил", "Receiver did not respond").into())
    }
    fn call(&self, f: u8, func: u8, args: &[u8]) -> Res<Vec<u8>> {
        let cmd = func << 4 | 1;
        for frame in frames(self.b, f, cmd, args) {
            self.dev.write(&frame).map_err(|e| e.to_string())?;
        }
        let until = Instant::now() + Duration::from_millis(1200);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let mut r = [0; 64];
            let n = self
                .dev
                .read_timeout(&mut r, left.as_millis() as i32)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if let Some(data) = parse(&r[..n], self.b, f, cmd)? {
                return Ok(data);
            }
        }
        Err(tr("Гарнитура не ответила", "Headset did not respond").into())
    }
    fn feature(&self, id: u16) -> Res<(u8, u8)> {
        match self.call(0, 0, &id.to_be_bytes())?.as_slice() {
            [f, _, v, ..] if (1..=254).contains(f) => Ok((*f, *v)),
            _ => Err(tr_format!(
                "Нет функции {id:04X}",
                "Missing feature {id:04X}"
            )),
        }
    }
    fn get(&self, id: u16) -> Res<(u8, u8, Vec<u8>)> {
        let (f, v) = self.feature(id)?;
        Ok((f, v, self.call(f, 0, &[])?))
    }
    fn equalizer(&self) -> Res<(u8, eq::Bands)> {
        let (f, version, info) = self.get(0x0636)?;
        if version != 1 || info.get(2..5) != Some(&[244, 12, 5]) {
            return Err(tr("Неизвестный формат эквалайзера", "Unknown equalizer format").into());
        }
        Ok((f, current_eq(|slot| self.call(f, 1, &[slot]))?))
    }
    fn tone(&self) -> Res<(u8, u8)> {
        let (f, v, data) = self.get(0x0604)?;
        match data.as_slice() {
            [1, 1, level] if v == 1 && *level <= 100 => Ok((f, *level)),
            _ => Err(tr(
                "Неизвестная версия самопрослушивания",
                "Unknown sidetone version",
            )
            .into()),
        }
    }
    fn sleep(&self) -> Res<(u8, u8)> {
        let (f, v, d) = self.get(0x0108)?;
        if d.len() != 1 || v != 1 {
            return Err(tr("Неизвестная версия таймера", "Unknown timer version").into());
        }
        Ok((f, d[0]))
    }
    fn noise(&self) -> Res<(u8, bool)> {
        let (f, v, d) = self.get(0x0602)?;
        if d.len() != 1 || v != 1 || d[0] > 1 {
            return Err(tr("Неизвестный режим микрофона", "Unknown microphone mode").into());
        }
        Ok((f, d[0] == 1))
    }
    fn state(&self) -> Res<Headset> {
        let (_, _, p) = self.get(0x0104)?;
        let battery =
            Battery::from_reply(&p).ok_or(tr("Нет данных батареи", "Battery data unavailable"))?;
        let settings = Settings {
            sleep: self.sleep().ok().map(|s| s.1),
            tone: self.tone().ok().map(|s| s.1),
            noise: self.noise().ok().map(|s| s.1),
            eq: self.equalizer().ok().map(|s| s.1.gains),
        };
        Ok(Headset {
            battery,
            settings,
            target: self.target,
        })
    }
}
pub fn read() -> Res<Headset> {
    read_from(&HidApi::new().map_err(|e| e.to_string())?)
}
pub fn read_from(api: &HidApi) -> Res<Headset> {
    Link::open(api)?.state()
}
/// None in a patch means leave this parameter untouched.
pub fn validate(patch: Settings) -> Res<()> {
    if patch.tone.is_some_and(|n| n > 100)
        || patch
            .eq
            .is_some_and(|eq| eq.iter().any(|v| !(-12..=12).contains(v)))
    {
        return Err(tr("Проверьте значения звука", "Check audio settings").into());
    }
    Ok(())
}
pub fn apply(patch: Settings, target: Option<Binding>) -> Res<()> {
    validate(patch)?;
    if patch == Settings::default() {
        return Ok(());
    }
    let l = Link::open(&HidApi::new().map_err(|e| e.to_string())?)?;
    target
        .ok_or(tr("Нет подключения к гарнитуре", "Headset disconnected"))?
        .confirmed(l.target)?;
    if let Some(n) = patch.sleep {
        let (f, old) = l.sleep()?;
        if old != n {
            l.call(f, 1, &[n])?;
            if l.sleep()?.1 != n {
                return Err(tr("Таймер не подтверждён", "Sleep timer not confirmed").into());
            }
        }
    }
    if let Some(n) = patch.tone {
        let (f, old) = l.tone()?;
        if old != n {
            l.call(f, 1, &[1, n])?;
            if l.tone()?.1 != n {
                return Err(tr(
                    "Уровень своего голоса не подтверждён",
                    "Sidetone level not confirmed",
                )
                .into());
            }
        }
    }
    if let Some(on) = patch.noise {
        let (f, old) = l.noise()?;
        if old != on {
            l.call(f, 1, &[u8::from(on)])?;
            if l.noise()?.1 != on {
                return Err(tr(
                    "Настройка микрофона не подтверждена",
                    "Microphone setting not confirmed",
                )
                .into());
            }
        }
    }
    if let Some(g) = patch.eq {
        let (f, bands) = l.equalizer()?;
        if bands.gains != g {
            l.call(f, 2, &bands.encode(g)?)?;
            for delay in [0, 60, 160, 320] {
                std::thread::sleep(Duration::from_millis(delay));
                if l.equalizer()?.1.gains == g {
                    return Ok(());
                }
            }
            return Err(tr(
                "Гарнитура не подтвердила EQ. Правки сохранены",
                "EQ not confirmed. Your edits are still available",
            )
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge() {
        let input = frames(3, 0, 1, &[1, 4]);
        assert_eq!(input[0][..12], [81, 10, 0, 3, 17, 0, 5, 0, 0, 1, 1, 4]);
        let r = [81, 11, 0, 3, 16, 0, 6, 0, 4, 1, 21, 21, 0];
        assert_eq!(parse(&r, 3, 4, 1).unwrap(), Some(vec![21, 21, 0]));
        assert_eq!(parse(&r, 3, 4, 17).unwrap(), None);
        assert_eq!(parse(&[81, 3, 0, 3, 17], 3, 4, 1).unwrap(), None);
        assert!(parse(&r[..11], 3, 4, 1).is_err());
        assert!(parse(&[81, 5, 0, 255, 3, 17, 11], 3, 4, 1).is_err())
    }
    #[test]
    fn fragment() {
        let p = frames(3, 9, 33, &[0; 253]);
        assert_eq!(p.len(), 5);
        assert_eq!(&p[0][..10], &[81, 61, 1, 3, 17, 1, 0, 0, 9, 33]);
        assert_eq!(p.iter().map(|s| s[2]).collect::<Vec<_>>(), [1, 3, 5, 7, 8]);
        assert_eq!(p[4][1], 21)
    }
}

#[test]
fn active_eq_after_volatile_write() {
    let eq = current_eq(|selector| {
        Ok(vec![
            128,
            5,
            0,
            80,
            if selector == 128 { 5 } else { 6 },
            2,
            0,
            240,
            4,
            2,
            2,
            238,
            1,
            2,
            8,
            152,
            6,
            2,
            25,
            200,
            8,
            2,
        ])
    })
    .unwrap();
    assert_eq!(eq.gains, [5, 4, 1, 6, 8]);
    assert_eq!(eq.encode(eq.gains).unwrap()[0], 0);
}
