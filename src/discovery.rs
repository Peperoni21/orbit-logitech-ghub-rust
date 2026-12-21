//! Inventory keeps every Windows HID group, even when a device does not reply.
pub(crate) mod catalog;
pub(crate) mod container;
mod probe;
use crate::{headset, lang::tr, mouse, Battery};
use catalog::identify;
pub use catalog::Kind;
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
    pub kind: Kind,
    container: Option<GUID>,
    usages: Vec<(u16, u16)>,
    pub managed: bool,
    pub peers: Vec<probe::Peer>,
    pub hero: Option<Result<crate::hero::State, &'static str>>,
}

impl Device {
    pub fn is_hero(&self) -> bool {
        self.pid == crate::hero::PID && self.bus == "USB"
    }
    pub fn key(&self, slot: Option<u8>) -> Key {
        Key {
            pid: self.pid,
            bus: self.bus,
            container: self.container,
            slot,
        }
    }
    pub fn is_virtual(&self) -> bool {
        self.kind == Kind::Virtual
    }
    pub fn category(&self) -> &'static str {
        match self.kind {
            Kind::Mouse => tr("Мышь", "Mouse"),
            Kind::Headset => tr("Аудио", "Audio"),
            Kind::Receiver => tr("Приёмник", "Receiver"),
            Kind::Keyboard => tr("Клавиатура", "Keyboard"),
            Kind::Virtual => tr("Виртуальное устройство", "Virtual device"),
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
    let (kind, model) = if usb || matches!(identify(pid).0, Kind::Virtual) {
        identify(pid)
    } else {
        (Kind::Other, "")
    };
    let mut name = if model.is_empty() {
        clean(descriptor)
    } else {
        model.to_owned()
    };
    if name.is_empty()
        || matches!(
            name.to_ascii_lowercase().as_str(),
            "usb input device"
                | "usb receiver"
                | "logitech"
                | "hid keyboard device"
                | "hid-compliant mouse"
                | "usb optical mouse"
        )
    {
        if usb {
            if let Some(label) = catalog::passive(pid) {
                name = label.to_owned()
            }
        }
        if name.is_empty() {
            name = format!("Logitech {pid:04X}")
        }
    }
    (kind, name)
}

#[derive(PartialEq, Eq)]
struct Group(u16, u8, Option<GUID>);

/// Keep the original groups in reports. A G403 exposes an additional
/// Windows HID collection that is not a second pointing device.
pub fn visible(list: &[Device]) -> impl Iterator<Item = &Device> {
    let has_usb = list.iter().any(Device::is_hero);
    list.iter().filter(move |d| {
        !(d.is_virtual()
            || (has_usb && d.bus == "HID" && d.pid == crate::hero::PID && d.usages == [(0x59, 1)]))
    })
}

/// A sidebar identity stays stable across reorderings of the HID collection list.
/// It never leaves this process. A receiver can expose several different products.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub pid: u16,
    pub bus: &'static str,
    container: Option<GUID>,
    pub slot: Option<u8>,
}
#[derive(Clone, Copy)]
pub struct Extra<'a> {
    pub key: Key,
    pub kind: Kind,
    pub name: &'a str,
    pub battery: Option<Battery>,
    pub lighting: Option<crate::lighting::Status>,
}
pub fn extras(list: &[Device]) -> Vec<Extra<'_>> {
    let mut out = Vec::new();
    for d in visible(list).filter(|d| !d.is_hero()) {
        let key = d.key(None);
        if d.peers.is_empty() {
            out.push(Extra {
                key,
                kind: d.kind,
                name: &d.name,
                battery: None,
                lighting: None,
            });
        }
        for peer in d.peers.iter().filter(|p| !p.native) {
            let direct = peer.slot == 255;
            let name = if direct && d.kind != Kind::Other && !d.name.starts_with("Logitech ") {
                &d.name
            } else {
                &peer.name
            };
            out.push(Extra {
                key: Key {
                    slot: Some(peer.slot),
                    ..key
                },
                kind: if direct && peer.kind == Kind::Other {
                    d.kind
                } else {
                    peer.kind
                },
                name,
                battery: peer.battery,
                lighting: peer.light,
            });
        }
    }
    out
}
// A waking mouse can fail the settings probe and then answer the name query
// on the same scan. Only retry reads for a responding, unique candidate.
// The regular SUPERLIGHT driver still has to verify its complete model ID.
pub fn retry_mouse(
    list: &mut [Device],
    read: impl FnOnce() -> crate::Res<mouse::Mouse>,
) -> Option<mouse::Mouse> {
    let d = list.iter().find(|d| {
        d.bus == "USB"
            && matches!(d.pid, mouse::WIRED | mouse::RADIO)
            && d.peers.iter().any(|p| !p.native && p.kind == Kind::Mouse)
    })?;
    let pid = d.pid;
    if list
        .iter()
        .filter(|d| d.bus == "USB" && d.pid == pid)
        .count()
        != 1
    {
        return None;
    }
    let m = read().ok()?;
    let d = list.iter_mut().find(|d| {
        d.bus == "USB" && d.pid == pid && pid == m.target.pid && m.target.at_container(d.container)
    })?;
    let peer = d
        .peers
        .iter_mut()
        .find(|p| !p.native && p.kind == Kind::Mouse && p.slot == m.address)?;
    peer.native = true;
    peer.name = "PRO X SUPERLIGHT 2".into();
    peer.battery = m.battery;
    d.managed = true;
    Some(m)
}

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
    let deadline = Instant::now() + Duration::from_millis(if all_slots { 4200 } else { 2400 });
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
            let unique = groups
                .iter()
                .filter(|(k, _)| k.0 == pid && k.1 == key.1)
                .count()
                == 1;
            if unique && bus == "USB" {
                if let Some(m) =
                    mouse.filter(|m| pid == if m.usb { mouse::WIRED } else { mouse::RADIO })
                {
                    peers.push(probe::Peer {
                        slot: m.address,
                        native: true,
                        kind: Kind::Mouse,
                        light: None,
                        name: "PRO X SUPERLIGHT 2".into(),
                        battery: m.battery,
                    });
                }
                if let Some(h) = headset.filter(|_| pid == headset::RECEIVER) {
                    peers.push(probe::Peer {
                        slot: 255,
                        native: true,
                        kind: Kind::Headset,
                        light: None,
                        name: "PRO X 2 LIGHTSPEED".into(),
                        battery: Some(h.battery),
                    });
                }
            }
            let hero = if bus == "USB" && pid == crate::hero::PID {
                Some(if unique {
                    crate::hero::read(api)
                } else {
                    Err("multiple-devices")
                })
            } else {
                None
            };
            if matches!(hero, Some(Ok(_))) {
                peers.push(probe::Peer {
                    slot: 255,
                    native: true,
                    kind: Kind::Mouse,
                    light: None,
                    name: name.clone(),
                    battery: None,
                });
            }
            if (peers.is_empty() || kind == Kind::Receiver) && bus == "USB" {
                if let Some(long) = group.iter().find(|d| crate::hidpp::usb_long(d)) {
                    let skip = peers.first().map(|p| p.slot);
                    let one = (unique || key.2.is_some())
                        && group.iter().filter(|d| crate::hidpp::usb_long(d)).count() == 1;
                    peers.extend(probe::inspect(api, long, kind, deadline, skip, one, key.2));
                }
            }
            let kind = if kind == Kind::Other {
                catalog::infer(&name, &usages)
            } else {
                kind
            };
            let managed = peers.iter().any(|p| p.native || p.light.is_some());
            Device {
                container: key.2,
                pid,
                bus,
                name,
                kind,
                usages,
                managed,
                hero,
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
        for peer in d.peers.iter().filter(|p| p.kind == Kind::Keyboard) {
            let label = match peer.light {
                Some(s) if s.target.mono => "brightness",
                Some(_) => "rgb",
                None => "read-only",
            };
            let _ = write!(s, " | keyboard={label}");
        }
        match &d.hero {
            Some(Err(stage)) => {
                let _ = write!(s, " | g403={stage}");
            }
            Some(Ok(state)) => {
                s.push_str(if state.current.hz.is_some() {
                    " | g403=dpi+rate"
                } else {
                    " | g403=dpi"
                });
            }
            None => {}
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
    if matches!(pid, 0xc54d | 0x0af7) {
        let mouse = pid == 0xc54d;
        peers.push(probe::Peer {
            kind: if mouse { Kind::Mouse } else { Kind::Headset },
            native: true,
            light: None,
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
        container: None,
        pid,
        bus: "USB",
        name,
        kind,
        usages: vec![],
        hero: None,
        managed: !peers.is_empty(),
        peers,
    }
}

#[cfg(test)]
pub fn keyboard(mono: bool) -> Device {
    let mut dev = sample(if mono { 0xc33a } else { 0xc33f });
    dev.managed = true;
    dev.peers.push(probe::Peer {
        slot: 255,
        native: false,
        kind: Kind::Keyboard,
        name: dev.name.clone(),
        battery: None,
        light: Some(crate::lighting::sample(mono)),
    });
    dev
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
    fn g403_windows_report_preserves_raw_interfaces_but_lists_one_mouse() {
        let mut mouse = sample(0xc08f);
        mouse.usages = vec![(1, 2), (1, 6), (1, 128), (12, 1), (0xff00, 1), (0xff00, 2)];
        mouse.hero = Some(Err("feature-2201"));
        let mut aux = sample(0xc08f);
        aux.bus = "HID";
        aux.usages = vec![(0x59, 1)];
        let mut kbd = sample(0xc232);
        kbd.usages = vec![(1, 6)];
        let mut list = vec![mouse, aux, kbd];
        let report = report(&list);
        assert!(report.contains("g403=feature-2201"));
        assert!(
            report.contains("FF00:0001 FF00:0002")
                && report.contains("0059:0001")
                && report.contains("046D:C232")
        );
        let names = visible(&list).map(|d| d.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names, ["G403 HERO"]);
        list.push(sample(0xc08f));
        assert_eq!(visible(&list).count(), 2);
        assert_eq!(visible(&list[1..3]).count(), 1);
        assert_eq!(label(true, 0xc082, "").1, "G403");
        assert_eq!(label(false, 0xc08f, "Other").1, "Other");
    }
    #[test]
    fn supplemental_pages_are_per_peer_not_per_receiver() {
        let mut receiver = sample(0xc54d);
        receiver.peers.push(probe::Peer {
            slot: 2,
            native: false,
            kind: Kind::Keyboard,
            name: "Gaming Keyboard".into(),
            battery: None,
            light: Some(crate::lighting::sample(false)),
        });
        let list = [
            receiver,
            sample(0xc232),
            sample(0x0af7),
            sample(0xc08f),
            sample(0xc092),
        ];
        let extra = extras(&list);
        assert_eq!(extra.len(), 2);
        assert_eq!(extra[0].key.slot, Some(2));
        assert_eq!(extra[0].kind, Kind::Keyboard);
        assert!(extra[1].name.contains("G203"));
        assert!(report(&list).contains("keyboard=rgb"));
        assert!(!report(&list).contains("Gaming Keyboard"));
        assert_eq!(label(false, 0xc092, "").1, "Logitech C092");
    }
    #[test]
    fn sleeping_receivers_and_duplicate_slots_do_not_trigger_fallback() {
        let mut d = sample(mouse::RADIO);
        d.peers.clear();
        assert!(retry_mouse(&mut [d.clone()], || panic!()).is_none());
        d.peers.push(probe::Peer {
            slot: 1,
            kind: Kind::Mouse,
            native: false,
            light: None,
            name: "PRO X 2".into(),
            battery: None,
        });
        let mut list = [d.clone(), d.clone()];
        assert!(retry_mouse(&mut list, || panic!()).is_none());
        let mut list = [d];
        assert!(retry_mouse(&mut list, || Err("other model".into())).is_none());
        assert!(!list[0].peers[0].native);
    }
    #[test]
    fn virtual_keyboards_are_not_hardware() {
        assert_eq!(identify(0xc232).0, Kind::Virtual);
        assert_eq!(label(false, 0xc231, "Mouse").0, Kind::Virtual);
        assert_eq!(label(false, 0xc232, "Keyboard").0, Kind::Virtual);
    }
    #[test]
    fn report_excludes_device_strings() {
        let d = Device {
            pid: 0x1234,
            container: None,
            bus: "USB",
            name: "private".into(),
            kind: Kind::Other,
            usages: vec![(0xff00, 2)],
            hero: None,
            managed: false,
            peers: vec![],
        };
        let s = report(&[d]);
        assert!(s.contains("046D:1234") && s.contains("FF00:0002"));
        assert!(!s.contains("private"));
    }
}
