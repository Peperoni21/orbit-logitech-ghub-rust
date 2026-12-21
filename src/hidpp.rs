//! HID++ long report transport shared by the mouse driver and read-only discovery.
use crate::{lang::tr, Res};
use hidapi::{BusType, DeviceInfo, HidDevice};
/// Only vendor collections specifically advertising HID++ long reports.
pub fn usb_long(d: &DeviceInfo) -> bool {
    d.vendor_id() == 0x046d
        && matches!(d.bus_type(), BusType::Usb)
        && long_usage(d.usage_page(), d.usage())
}
fn long_usage(page: u16, usage: u16) -> bool {
    matches!(
        (page, usage),
        (0xff00, 2) | (0xff43, 0x0202 | 0x0302 | 0x0602 | 0x0702)
    )
}
#[test]
fn filter_long_reports() {
    for usage in [0x0202, 0x0302, 0x0602, 0x0702] {
        assert!(long_usage(0xff43, usage));
    }
    assert!(long_usage(0xff00, 2));
    for (page, usage) in [
        (0xff00, 1),
        (0xff43, 0x0601),
        (0xff43, 0x0402),
        (0xff43, 2),
        (1, 2),
    ] {
        assert!(!long_usage(page, usage));
    }
}
use std::time::{Duration, Instant};

pub struct Hidpp {
    hid: HidDevice,
    pub addr: u8,
    seq: u8,
    deadline: Option<Instant>,
}

impl Hidpp {
    pub fn new(hid: HidDevice, deadline: Option<Instant>) -> Self {
        Self {
            hid,
            addr: 0xff,
            seq: 7,
            deadline,
        }
    }
    pub fn limit(&mut self, deadline: Option<Instant>) {
        self.deadline = deadline;
    }
}
impl Transport for Hidpp {
    fn call(&mut self, feature: u8, func: u8, data: &[u8]) -> Res<[u8; 16]> {
        if func > 15 || data.len() > 16 {
            return Err("Invalid HID++ request".into());
        }
        let mut until =
            Instant::now() + Duration::from_millis(if feature == 0 { 1600 } else { 1100 });
        if let Some(deadline) = self.deadline {
            until = deadline.min(Instant::now() + Duration::from_millis(270));
            if until <= Instant::now() {
                return Err("Timeout".into());
            }
        }
        self.seq = self.seq % 15 + 1;
        let cmd = (func << 4) | self.seq;
        let mut p = [0u8; 20];
        p[..4].copy_from_slice(&[0x11, self.addr, feature, cmd]);
        p[4..4 + data.len()].copy_from_slice(data);
        self.hid
            .write(&p)
            .map_err(|_| tr("Ошибка отправки HID++", "Could not send HID++ request"))?;
        let mut r = [0; 64];
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let n = self
                .hid
                .read_timeout(&mut r, left.as_millis() as i32)
                .map_err(|_| tr("Ошибка чтения HID++", "Could not read HID++ response"))?;
            if n == 0 {
                break;
            }
            if n < 6 || r[1] != self.addr || r[0] != 0x11 {
                continue;
            }
            if [0xff, 0x8f].contains(&r[2]) && r[3..5] == [feature, cmd] {
                return Err(tr_format!(
                    "HID++ {:02X} · команда {:02X}/{func}",
                    "HID++ {:02X} · command {:02X}/{func}",
                    r[5],
                    feature
                ));
            }
            if n >= 20 && r[2..4] == [feature, cmd] {
                return Ok(r[4..20].try_into().unwrap());
            }
        }
        Err(tr(
            "Разбудите устройство и обновите данные",
            "Wake the device and refresh",
        )
        .into())
    }
}
pub trait Transport {
    fn call(&mut self, feature: u8, func: u8, data: &[u8]) -> Res<[u8; 16]>;
    fn feature(&mut self, id: u16) -> Res<u8> {
        let f = self.call(0, 0, &id.to_be_bytes())?[0];
        if f == 0 || f == 255 {
            Err(tr_format!(
                "Функция {id:04X} недоступна",
                "Feature {id:04X} unavailable"
            ))
        } else {
            Ok(f)
        }
    }
}

// A command is tied to the snapshot the user edited. Reopen, reidentify, then write.
// Windows' container identifies a USB device, never its individual wireless peers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub pid: u16,
    pub slot: u8,
    container: Option<windows::core::GUID>,
    unit: Option<[u8; 4]>,
}
impl std::fmt::Debug for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Binding")
            .field("pid", &self.pid)
            .field("slot", &self.slot)
            .finish_non_exhaustive()
    }
}
impl Binding {
    pub fn new(pid: u16, slot: u8, container: Option<windows::core::GUID>, unit: [u8; 4]) -> Self {
        Self {
            pid,
            slot,
            container,
            unit: (unit != [0; 4] && unit != [255; 4]).then_some(unit),
        }
    }
    pub fn usb(info: &DeviceInfo) -> Self {
        Self::new(
            info.product_id(),
            255,
            crate::discovery::container::id(info),
            [0; 4],
        )
    }
    pub fn at_container(self, container: Option<windows::core::GUID>) -> bool {
        self.container == container
    }
    pub fn confirmed(self, current: Self) -> Res<()> {
        if self == current && (self.unit.is_some() || self.slot == 255 && self.container.is_some())
        {
            Ok(())
        } else {
            Err(tr(
                "Устройство изменилось или не опознано. Нажмите F5",
                "Device changed or unidentified. Press F5",
            )
            .into())
        }
    }
    // A stable local key separates identical keyboard models. No raw identifiers in slots.json.
    pub fn local_key(self) -> u64 {
        let bytes = match self.unit {
            Some(id) => u32::from_be_bytes(id) as u128,
            None => self.container.map(|c| c.to_u128()).unwrap_or_default(),
        };
        bytes
            .to_be_bytes()
            .into_iter()
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ b as u64).wrapping_mul(0x100000001b3)
            })
    }
    #[cfg(test)]
    pub fn sample(pid: u16) -> Self {
        Self::new(pid, 255, Some(windows::core::GUID::from_u128(42)), [0; 4])
    }
}
#[test]
fn commands_follow_the_selected_endpoint() {
    let a = Binding::sample(0xc08f);
    assert!(a.confirmed(a).is_ok());
    assert!(a.confirmed(Binding::new(a.pid, 255, None, [0; 4])).is_err());
    let mut b = Binding { slot: 2, ..a };
    assert!(b.confirmed(b).is_err());
    b.unit = Some([1, 2, 3, 4]);
    assert!(b.confirmed(b).is_ok());
    assert!(b.confirmed(Binding { slot: 3, ..b }).is_err());
    let other = Binding {
        unit: Some([5; 4]),
        ..b
    };
    assert!(b.confirmed(other).is_err());
    assert_ne!(b.local_key(), other.local_key());
    assert!(!format!("{b:?}").contains("1, 2, 3, 4"));
    let invalid = Binding::new(a.pid, 2, b.container, [255; 4]);
    assert!(invalid.confirmed(invalid).is_err());
}
