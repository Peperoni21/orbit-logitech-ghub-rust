//! Volatile fixed colour on a confirmed primary keyboard zone. See docs/DEVICE-RESEARCH.md.
//! 8070 RAM is 00, 8071 RAM is 01. No brightness-register or onboard file writes.
use crate::{
    discovery::{catalog, container},
    hidpp::{self, Binding, Hidpp, Transport},
    lang::tr,
    Res,
};
use hidapi::HidApi;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paint {
    pub rgb: [u8; 3],
    pub brightness: u8,
}
impl Default for Paint {
    fn default() -> Self {
        Self {
            rgb: [255, 110, 60],
            brightness: 75,
        }
    }
}
impl Paint {
    pub fn scaled(self) -> [u8; 3] {
        self.rgb
            .map(|n| ((n as u16 * self.brightness.min(100) as u16 + 50) / 100) as u8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Protocol {
    Zones,
    Clusters,
    Profiles,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub binding: Binding,
    pub model: u16,
    protocol: Protocol,
    pub mono: bool,
    zone: u8,
    effect: u8,
}
impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keyboard")
            .field("model", &self.model)
            .field("slot", &self.binding.slot)
            .finish_non_exhaustive()
    }
}
impl Target {
    pub fn uses_host(self) -> bool {
        self.protocol != Protocol::Zones
    }
    pub fn accepts(self, paint: Paint) -> bool {
        paint.brightness <= 100 && (!self.mono || paint.rgb == [255; 3])
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub target: Target,
    flags: u8,
    profile_host: bool,
    pub cleanup: bool,
    pub ours: bool,
    pub last: Option<Paint>,
    pub read_rgb: Option<[u8; 3]>,
}
impl Status {
    pub fn controlled(self) -> bool {
        self.flags != 0 || self.profile_host
    }
    pub fn initial(self) -> Paint {
        self.last
            .or_else(|| {
                self.read_rgb.map(|rgb| {
                    if self.target.mono {
                        Paint {
                            rgb: [255; 3],
                            brightness: ((rgb[0] as u16 * 100 + 127) / 255) as u8,
                        }
                    } else {
                        Paint {
                            rgb,
                            brightness: 100,
                        }
                    }
                })
            })
            .unwrap_or(if self.target.mono {
                Paint {
                    rgb: [255; 3],
                    brightness: 75,
                }
            } else {
                Paint::default()
            })
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Change {
    Set(Target, Paint),
    Release(Target),
}

fn protocol(model: u16) -> Option<Protocol> {
    match model {
        0xc336 | 0xc33a | 0xc33c | 0xc342 | 0xc339 | 0xc330 | 0xc331 | 0xc337 | 0xc32b | 0xc335 => {
            Some(Protocol::Zones)
        }
        0xc33e | 0xc33f | 0xc343 => Some(Protocol::Clusters),
        0xc355..=0xc359 => Some(Protocol::Profiles),
        _ => None,
    }
}
fn model_id(pid: u16, slot: u8, info: &[u8; 16]) -> Option<u16> {
    let mask = u16::from_be_bytes([info[5], info[6]]);
    // Dense list: Bluetooth, BLE, wireless product, USB.
    if mask & !15 != 0 || mask.count_ones() > 3 {
        return None;
    }
    let id = |bit: u16| {
        let p = 7 + 2 * (mask & (bit - 1)).count_ones() as usize;
        (mask & bit != 0).then(|| u16::from_be_bytes([info[p], info[p + 1]]))
    };
    if slot == 255 {
        return (id(8) == Some(pid) && protocol(pid).is_some()).then_some(pid);
    }
    if !(1..=6).contains(&slot) || catalog::receiver(pid) != Some(catalog::ReceiverType::Lightspeed)
    {
        return None;
    }
    let usb = match id(4)? {
        0x407c | 0x407e => 0xc33e,
        0x408e => 0xc343,
        0x40b4 => 0xc355,
        0x40b5 => 0xc356,
        0x40b6 => 0xc357,
        _ => return None,
    };
    if id(8).is_some_and(|x| x != usb) || info[1..5] == [0; 4] {
        return None;
    }
    Some(usb)
}

struct Endpoint {
    status: Status,
    rgb: u8,
    profile: Option<u8>,
}
fn mismatch() -> String {
    tr(
        "Проверьте подключение клавиатуры",
        "Check the keyboard connection",
    )
    .into()
}

fn find_primary(
    dev: &mut impl Transport,
    feature: u8,
    zones: bool,
    model: u16,
) -> Res<(u8, u8, bool)> {
    let meta = dev.call(feature, 0, if zones { &[] } else { &[255, 255, 0] })?;
    let count = if zones { meta[0] } else { meta[2] };
    if !(1..=12).contains(&count) {
        return Err(mismatch());
    }
    for zone in 0..if model == 0xc336 { 1 } else { count } {
        let v = if zones {
            dev.call(feature, 1, &[zone])?
        } else {
            dev.call(feature, 0, &[zone, 255, 0])?
        };
        let off = if zones { 1 } else { 2 };
        if v[0] != zone {
            return Err(mismatch());
        }
        if v[off..off + 2] != [0, 1] {
            continue;
        }
        let n = v[off + 2];
        if !(1..=24).contains(&n) {
            return Err(mismatch());
        }
        for effect in 0..n {
            let item = if zones {
                dev.call(feature, 2, &[zone, effect])?
            } else {
                dev.call(feature, 0, &[zone, effect, 0])?
            };
            if item[..2] != [zone, effect] {
                return Err(mismatch());
            }
            if item[2..4] == [0, 1] {
                return Ok((
                    zone,
                    effect,
                    model == 0xc33a || meta[if zones { 4 } else { 6 }] & 8 != 0,
                ));
            }
        }
    }
    Err(mismatch())
}
fn inspect(
    dev: &mut impl Transport,
    pid: u16,
    slot: u8,
    container: Option<windows::core::GUID>,
) -> Res<Endpoint> {
    let name = dev.feature(5)?;
    if dev.call(name, 2, &[])?[0] != 0 {
        return Err(mismatch());
    }
    let device = dev.feature(3)?;
    let info = dev.call(device, 0, &[])?;
    let model = model_id(pid, slot, &info).ok_or_else(mismatch)?;
    let binding = Binding::new(pid, slot, container, info[1..5].try_into().unwrap());
    binding.confirmed(binding)?;
    let protocol = protocol(model).ok_or_else(mismatch)?;
    let zones = protocol == Protocol::Zones;
    let rgb = dev.feature(if zones { 0x8070 } else { 0x8071 })?;
    let profile = if protocol == Protocol::Profiles {
        Some(dev.feature(0x8101)?)
    } else {
        None
    };
    let (zone, effect, mono) = find_primary(dev, rgb, zones, model)?;
    let read_rgb = if zones {
        let reply = dev.call(rgb, 12, &[zone])?;
        if reply[0] != zone {
            return Err(mismatch());
        }
        Some([reply[1], reply[2], reply[3]])
    } else {
        None
    };
    let profile_host = if let Some(p) = profile {
        match dev.call(p, 6, &[0])?[0] {
            0 => true,
            1 | 3 => false,
            _ => return Err(mismatch()),
        }
    } else {
        false
    };
    let flags = if zones { 0 } else { dev.call(rgb, 5, &[0])?[1] };
    let target = Target {
        binding,
        model,
        protocol,
        mono,
        zone,
        effect,
    };
    Ok(Endpoint {
        status: Status {
            target,
            flags,
            profile_host,
            cleanup: false,
            ours: false,
            last: None,
            read_rgb,
        },
        rgb,
        profile,
    })
}
pub fn probe(link: &mut Hidpp, pid: u16, container: Option<windows::core::GUID>) -> Option<Status> {
    let slot = link.addr;
    if slot == 255 && protocol(pid).is_none() {
        return None;
    }
    inspect(link, pid, slot, container).ok().map(|d| d.status)
}
fn connect(target: Target) -> Res<(Hidpp, Endpoint)> {
    let api = HidApi::new().map_err(|_| mismatch())?;
    let mut list = api.device_list().filter(|d| {
        d.product_id() == target.binding.pid
            && hidpp::usb_long(d)
            && target.binding.at_container(container::id(d))
    });
    let info = list.next().ok_or_else(mismatch)?;
    if list.next().is_some() {
        return Err(mismatch());
    }
    let mut link = Hidpp::new(info.open_device(&api).map_err(|_| mismatch())?, None);
    link.addr = target.binding.slot;
    let current = inspect(
        &mut link,
        target.binding.pid,
        target.binding.slot,
        container::id(info),
    )?;
    if current.status.target != target {
        return Err(mismatch());
    }
    Ok((link, current))
}

pub fn read(target: Target) -> Res<Status> {
    connect(target).map(|(_, e)| e.status)
}

mod session;
pub use session::Session;
#[cfg(test)]
pub fn sample(mono: bool) -> Status {
    Status {
        target: Target {
            binding: Binding::sample(if mono { 0xc33a } else { 0xc33f }),
            model: if mono { 0xc33a } else { 0xc33f },

            protocol: if mono {
                Protocol::Zones
            } else {
                Protocol::Clusters
            },
            mono,
            zone: 1,
            effect: 1,
        },
        flags: 0,
        profile_host: false,
        cleanup: false,
        ours: false,
        last: None,
        read_rgb: None,
    }
}
#[cfg(test)]
mod tests;
