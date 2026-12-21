//! HID++ long report transport shared by the mouse driver and read-only discovery.
use crate::{lang::tr, Res};
use hidapi::HidDevice;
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
    pub fn call(&mut self, feature: u8, func: u8, data: &[u8]) -> Res<[u8; 16]> {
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
            "Разбудите мышь и обновите данные",
            "Wake the mouse and refresh",
        )
        .into())
    }
    pub fn feature(&mut self, id: u16) -> Res<u8> {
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
