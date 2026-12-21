//! Enumeration is independent of the two device-specific configuration drivers.
mod catalog;
mod container;
mod probe;
use crate::{headset, lang::tr, mouse, Battery};
use catalog::{identify, Kind};
use hidapi::{BusType, DeviceInfo, HidApi};
use std::{
    fmt::Write,
    time::{Duration, Instant},
};
use windows::core::GUID;

#[derive(Clone, Debug)]
pub struct Device {
    pub pid: u16,
    pub bus: &'static str,
    pub name: String,
    kind: Kind,
    usages: Vec<(u16, u16)>,
    pub managed: bool,
    pub peers: Vec<probe::Peer>,
}

impl Device {
    pub fn is_virtual(&self) -> bool {
        self.kind == Kind::Virtual
    }
    pub fn category(&self) -> &'static str {
        match self.kind {
            Kind::Mouse => tr("Мышь", "Mouse"),
            Kind::Headset => tr("Аудио", "Audio"),
            Kind::Receiver => tr("Приёмник", "Receiver"),
            Kind::Keyboard => tr("Клавиатура", "Keyboard"),
            Kind::Virtual => tr("Виртуальная клавиатура", "Virtual keyboard"),
            Kind::Other => "HID",
        }
    }
}

fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(96)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn label(usb: bool, pid: u16, descriptor: &str) -> (Kind, String) {
    let (kind, model) = if usb {
        identify(pid)
    } else {
        (Kind::Other, "")
    };
    let mut name = if model.is_empty() {
        clean(descriptor)
    } else {
        model.to_owned()
    };
    if name.is_empty() {
        name = format!("Logitech {pid:04X}")
    }
    (kind, name)
}

#[derive(PartialEq, Eq)]
struct Group(u16, u8, Option<GUID>);

pub fn scan(
    api: &HidApi,
    mouse: Option<&mouse::Mouse>,
    headset: Option<&headset::Headset>,
    all_slots: bool,
) -> Vec<Device> {
    let mut groups: Vec<(Group, Vec<&DeviceInfo>)> = vec![];
    for info in api.device_list().filter(|i| i.vendor_id() == 0x046d) {
        let key = Group(
            info.product_id(),
            info.bus_type() as u8,
            container::id(info),
        );
        if let Some((_, collections)) = groups.iter_mut().find(|(k, _)| *k == key) {
            collections.push(info);
        } else {
            groups.push((key, vec![info]));
        }
    }
    groups.sort_by_key(|(k, _)| k.0);
    let deadline = Instant::now() + Duration::from_millis(3800);
    groups
        .iter()
        .map(|(key, group)| {
            let pid = key.0;
            let bus = match group[0].bus_type() {
                BusType::Usb => "USB",
                BusType::Bluetooth => "Bluetooth",
                BusType::I2c => "I²C",
                BusType::Spi => "SPI",
                _ => "HID",
            };
            let descriptor = group
                .iter()
                .filter_map(|d| d.product_string())
                .max_by_key(|s| s.len())
                .unwrap_or_default();
            let (kind, name) = label(bus == "USB", pid, descriptor);
            let mut usages: Vec<_> = group.iter().map(|d| (d.usage_page(), d.usage())).collect();
            usages.sort_unstable();
            usages.dedup();
            let mut peers = Vec::new();
            // Never attach an existing live reading to a second identical receiver.
            let unique = groups.iter().filter(|(k, _)| k.0 == pid).count() == 1;
            if unique && bus == "USB" {
                if let Some(m) =
                    mouse.filter(|m| pid == if m.usb { mouse::WIRED } else { mouse::RADIO })
                {
                    peers.push(probe::Peer {
                        slot: m.address,
                        name: "PRO X SUPERLIGHT 2".into(),
                        battery: m.battery,
                    });
                }
                if let Some(h) = headset.filter(|_| pid == headset::RECEIVER) {
                    peers.push(probe::Peer {
                        slot: 255,
                        name: "PRO X 2 LIGHTSPEED".into(),
                        battery: Some(h.battery),
                    });
                }
            }
            let managed = !peers.is_empty();
            if (!managed || (all_slots && kind == Kind::Receiver)) && bus == "USB" {
                if let Some(long) = group
                    .iter()
                    .find(|d| d.usage_page() == 0xff00 && d.usage() == 2)
                {
                    let skip = peers.first().map(|p| p.slot);
                    peers.extend(probe::inspect(api, long, kind, &name, deadline, skip));
                }
            }
            Device {
                pid,
                bus,
                name,
                kind,
                usages,
                managed,
                peers,
            }
        })
        .collect()
}

// The shareable report deliberately omits device-supplied names, paths, IDs
// unique to the PC, battery levels and all user settings.
pub fn report(devices: &[Device]) -> String {
    let mut s = format!(
        "R HUB {} / Windows / Logitech HID: {}\n",
        env!("CARGO_PKG_VERSION"),
        devices.len()
    );
    for d in devices {
        let _ = write!(
            s,
            "{} 046D:{:04X} | {} | responses={} |",
            d.bus,
            d.pid,
            if d.managed { "controls" } else { "read-only" },
            d.peers.len()
        );
        for (page, usage) in &d.usages {
            let _ = write!(s, " {page:04X}:{usage:04X}");
        }
        s.push('\n');
    }
    s
}

pub fn charge(b: Battery) -> String {
    format!(
        "{}%{}",
        b.pct,
        if b.charging {
            tr(" · зарядка", " · charging")
        } else {
            ""
        }
    )
}

#[cfg(test)]
pub fn sample(pid: u16) -> Device {
    let (kind, name) = label(true, pid, "");
    let mut peers = vec![];
    if pid != 0xc232 {
        let mouse = pid == 0xc54d;
        peers.push(probe::Peer {
            slot: if mouse { 1 } else { 255 },
            name: if mouse {
                "PRO X SUPERLIGHT 2".into()
            } else {
                name.clone()
            },
            battery: Some(Battery {
                pct: if mouse { 87 } else { 68 },
                charging: false,
            }),
        });
    }
    Device {
        pid,
        bus: "USB",
        name,
        kind,
        usages: vec![],
        managed: !peers.is_empty(),
        peers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn usb_pid_does_not_identify_paired_mouse_or_bluetooth_device() {
        assert_eq!(
            label(true, 0xc54d, "mouse"),
            (Kind::Receiver, "LIGHTSPEED".into())
        );
        assert_eq!(label(false, 0xc54d, "Other"), (Kind::Other, "Other".into()));
        assert_eq!(label(true, 0xc08b, "").1, "G502 HERO");
        assert_eq!(label(true, 0xc352, "").0, Kind::Keyboard);
        assert_eq!(label(true, 0x0ab5, "").1, "G733");
        assert_eq!(label(true, 0xc092, "\nName\t").1, "Name");
        assert_eq!(label(true, 0xffff, "").1, "Logitech FFFF");
    }
    #[test]
    fn identical_receivers_use_separate_windows_containers() {
        let first = Group(0xc539, 1, Some(GUID::from_u128(1)));
        let second = Group(0xc539, 1, Some(GUID::from_u128(2)));
        assert!(first != second);
    }
    #[test]
    fn virtual_keyboards_are_not_hardware() {
        assert_eq!(identify(0xc232).0, Kind::Virtual);
    }
    #[test]
    fn report_excludes_device_strings() {
        let d = Device {
            pid: 0x1234,
            bus: "USB",
            name: "private".into(),
            kind: Kind::Other,
            usages: vec![(0xff00, 2)],
            managed: false,
            peers: vec![],
        };
        let s = report(&[d]);
        assert!(s.contains("046D:1234") && s.contains("FF00:0002"));
        assert!(!s.contains("private"));
    }
}
