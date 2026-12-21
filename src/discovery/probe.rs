//! Read-only HID++ subset. No pairing, notifications, profile or setting changes.
use super::{clean, Kind};
use crate::{
    hidpp::{Hidpp, Transport},
    Battery,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Peer {
    pub slot: u8,
    pub kind: Kind,
    pub native: bool,
    pub light: Option<crate::lighting::Status>,
    pub name: String,
    pub battery: Option<Battery>,
}

fn read_name(size: u8, mut chunk: impl FnMut(u8) -> Option<[u8; 16]>) -> Option<String> {
    if !(1..=96).contains(&size) {
        return None;
    }
    let mut bytes = Vec::new();
    while bytes.len() < size as usize {
        bytes.extend(chunk(bytes.len() as u8)?);
    }
    bytes.truncate(size as usize);
    let name = clean(&String::from_utf8(bytes).ok()?);
    (!name.is_empty()).then_some(name)
}

fn battery(unified: bool, caps: [u8; 16], data: [u8; 16]) -> Option<Battery> {
    let pct = data[0];
    let status = data[2];
    if caps[1] & 2 == 0 || pct > 100 || (!unified && (caps[0] < 10 || pct == 0)) {
        return None;
    }
    let charging = match status {
        0 | 3 => false,
        1 | 2 => true,
        4 if !unified => true,
        _ => return None,
    };
    Some(Battery { pct, charging })
}

fn query(
    link: &mut Hidpp,
    pid: u16,
    deadline: Instant,
    unique: bool,
    container: Option<windows::core::GUID>,
) -> Option<Peer> {
    // A name feature lookup also confirms that this address answers HID++ 2.0.
    let f = link.feature(0x0005).ok()?;
    link.limit(Some(deadline));
    let size = link.call(f, 0, &[]).ok()?[0];
    let mut name = read_name(size, |offset| link.call(f, 1, &[offset]).ok())?;
    let kind = match link.call(f, 2, &[]).ok().map(|r| r[0]) {
        Some(0 | 2) => Kind::Keyboard,
        Some(3..=5) => Kind::Mouse,
        _ => super::catalog::infer(&name, &[]),
    };
    if matches!(pid, crate::mouse::RADIO | crate::mouse::WIRED) && kind == Kind::Mouse {
        if let Ok(id) = link.feature(3).and_then(|f| link.call(f, 0, &[])) {
            if crate::mouse::matches_model(&id) {
                name = "PRO X SUPERLIGHT 2".into()
            }
        }
    }
    let light = if unique && kind == Kind::Keyboard {
        crate::lighting::probe(link, pid, container)
    } else {
        None
    };
    let battery = [(0x1004, true), (0x1000, false)]
        .into_iter()
        .find_map(|(id, unified)| {
            let f = link.feature(id).ok()?;
            let caps = link.call(f, u8::from(!unified), &[]).ok()?;
            let data = link.call(f, u8::from(unified), &[]).ok()?;
            battery(unified, caps, data)
        });
    Some(Peer {
        slot: link.addr,
        native: false,
        kind,
        light,
        name,
        battery,
    })
}

fn targets(kind: Kind, pid: u16) -> Option<std::ops::RangeInclusive<u8>> {
    match (kind, super::catalog::receiver(pid)) {
        (Kind::Receiver, Some(_)) => Some(1..=6),
        (Kind::Mouse | Kind::Keyboard, _) => Some(255..=255),
        _ => None,
    }
}

pub fn inspect(
    api: &hidapi::HidApi,
    interface: &hidapi::DeviceInfo,
    kind: Kind,
    deadline: Instant,
    skip: Option<u8>,
    unique: bool,
    container: Option<windows::core::GUID>,
) -> Vec<Peer> {
    let Some(addresses) = targets(kind, interface.product_id()) else {
        return vec![];
    };
    if Instant::now() >= deadline {
        return vec![];
    }
    let Ok(hid) = interface.open_device(api) else {
        return vec![];
    };
    let deadline = deadline.min(Instant::now() + Duration::from_millis(1800));
    let mut link = Hidpp::new(hid, Some(deadline));
    let mut found = Vec::new();
    for slot in addresses {
        if Instant::now() >= deadline {
            break;
        }
        if Some(slot) == skip {
            continue;
        }
        link.addr = slot;
        link.limit(Some(deadline.min(
            Instant::now()
                + Duration::from_millis(if slot == 255 || skip.is_none() && slot == 1 {
                    250
                } else {
                    100
                }),
        )));
        if let Some(peer) = query(
            &mut link,
            interface.product_id(),
            deadline,
            unique,
            container,
        ) {
            found.push(peer)
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_hidpp_families() {
        assert!(targets(Kind::Other, 0xc54d).is_none());
        assert!(targets(Kind::Receiver, 0xc518).is_none());
        assert!(targets(Kind::Headset, 0x0ab5).is_none());
        assert_eq!(targets(Kind::Keyboard, 0xc33e), Some(255..=255));
        assert_eq!(targets(Kind::Receiver, 0xc548), Some(1..=6));
    }
    #[test]
    fn name_spans_reports_and_utf8_boundaries() {
        let name = "123456789012345я X";
        let result = read_name(name.len() as u8, |offset| {
            let mut chunk = [0; 16];
            let rest = &name.as_bytes()[offset as usize..];
            let n = rest.len().min(16);
            chunk[..n].copy_from_slice(&rest[..n]);
            Some(chunk)
        });
        assert_eq!(result.as_deref(), Some(name));
        assert!(read_name(255, |_| panic!()).is_none());
        assert!(read_name(18, |_| None).is_none());
    }
    #[test]
    fn never_guess_a_percentage() {
        let mut flags = [0; 16];
        let mut data = [0; 16];
        data[0] = 15;
        assert!(battery(true, flags, data).is_none());
        flags[1] = 2;
        assert_eq!(battery(true, flags, data).unwrap().pct, 15);
        assert!(battery(false, flags, data).is_none());
        flags[0] = 100;
        data[2] = 4;
        assert!(battery(false, flags, data).unwrap().charging);
        assert!(battery(true, flags, data).is_none());
        data[2] = 0;
        data[0] = 0;
        assert!(battery(false, flags, data).is_none());
        assert_eq!(battery(true, flags, data).unwrap().pct, 0);
        data[0] = 255;
        assert!(battery(true, flags, data).is_none());
    }
}
