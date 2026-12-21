//! USB product labels, not a list of supported write targets. See docs/DISCOVERY.md.
use crate::{headset, mouse};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Receiver,
    Mouse,
    Keyboard,
    Headset,
    Virtual,
    Other,
}

// Only this explicit table enables probing. Names from usb.ids are passive.
const USB: &[(u16, &str)] = include!(concat!(env!("OUT_DIR"), "/usb_catalog.rs"));
pub(super) fn passive(pid: u16) -> Option<&'static str> {
    USB.binary_search_by_key(&pid, |row| row.0)
        .ok()
        .map(|i| USB[i].1)
}
pub(super) fn infer(name: &str, usages: &[(u16, u16)]) -> Kind {
    let name = name.to_ascii_lowercase();
    if name.contains("receiver") || name.contains("unifying") {
        return Kind::Receiver;
    }
    if name.contains("headset") || name.contains("headphone") {
        return Kind::Headset;
    }
    if name.contains("keyboard") {
        return Kind::Keyboard;
    }
    if name.contains("mouse") || name.contains("trackball") {
        return Kind::Mouse;
    }
    let mouse = usages.contains(&(1, 2));
    let keys = usages.contains(&(1, 6));
    match (mouse, keys) {
        (true, false) => Kind::Mouse,
        (false, true) => Kind::Keyboard,
        _ => Kind::Other,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverType {
    Lightspeed,
    Unifying,
    Bolt,
}
pub fn receiver(pid: u16) -> Option<ReceiverType> {
    match pid {
        0xc539 | 0xc53a | 0xc53d | 0xc53f | 0xc541 | 0xc545 | 0xc547 | mouse::RADIO => {
            Some(ReceiverType::Lightspeed)
        }
        0xc52b | 0xc532 => Some(ReceiverType::Unifying),
        0xc548 => Some(ReceiverType::Bolt),
        _ => None,
    }
}
pub fn identify(pid: u16) -> (Kind, &'static str) {
    use Kind::*;
    if let Some(family) = receiver(pid) {
        return (
            Receiver,
            match family {
                ReceiverType::Lightspeed => "LIGHTSPEED",
                ReceiverType::Unifying => "Unifying",
                ReceiverType::Bolt => "Logi Bolt",
            },
        );
    }
    match pid {
        0xc518 | 0xc51a | 0xc51b | 0xc521 | 0xc525 | 0xc526 | 0xc52e | 0xc52f | 0xc531 | 0xc534
        | 0xc535 | 0xc537 => (Receiver, "Nano"),
        0xc517 => (Receiver, "EX100"),
        0xc231 => (Virtual, "Logitech Gaming Virtual Mouse"),
        0xc232 => (Virtual, "Logitech Gaming Virtual Keyboard"),
        0xc07d => (Mouse, "G502"),
        0xc07e => (Mouse, "G402"),
        0xc081 => (Mouse, "G900"),
        0xc082 => (Mouse, "G403"),
        0xc083 => (Mouse, "G403 Prodigy"),
        0xc084 => (Mouse, "G102 / G203"),
        0xc085 => (Mouse, "PRO Gaming Mouse"),
        0xc086 => (Mouse, "G903"),
        0xc087 => (Mouse, "G703"),
        0xc088 => (Mouse, "PRO Wireless"),
        0xc08a => (Mouse, "MX Vertical"),
        0xc08b => (Mouse, "G502 HERO"),
        0xc08d => (Mouse, "G502 LIGHTSPEED"),
        0xc08e => (Mouse, "MX518"),
        crate::hero::PID => (Mouse, "G403 HERO"),
        0xc090 => (Mouse, "G703 HERO"),
        0xc091 => (Mouse, "G903 HERO"),
        0xc093 => (Mouse, "M500S"),
        0xc094 => (Mouse, "PRO X SUPERLIGHT"),
        0xc095 => (Mouse, "G502 X PLUS"),
        0xc096 => (Mouse, "G705"),
        0xc098 => (Mouse, "G502 X Wireless"),
        0xc099 => (Mouse, "G502 X"),
        0xc09a => (Mouse, "PRO 2 LIGHTSPEED"),
        0xc09e => (Mouse, "G502 X PLUS"),
        0xc09f => (Mouse, "PRO X SUPERLIGHT 2c"),
        0xc0a4 => (Mouse, "G305 X SUPERLIGHT"),
        0xc0a7 => (Mouse, "G304 X LIGHTSPEED"),
        0xc0a8 => (Mouse, "PRO X2 SUPERSTRIKE"),
        mouse::WIRED => (Mouse, "PRO X SUPERLIGHT 2"),
        0xc0a0 => (Mouse, "PRO X SUPERLIGHT 2 DEX"),
        0xc332 => (Mouse, "G502 Proteus Spectrum"),
        0xc336 => (Keyboard, "G213"),
        0xc339 => (Keyboard, "PRO Gaming Keyboard"),
        0xc33c => (Keyboard, "G512 / G513"),
        0xc342 => (Keyboard, "G512"),
        0xc330 => (Keyboard, "G410"),
        0xc333 | 0xc338 => (Keyboard, "G610"),
        0xc331 | 0xc337 => (Keyboard, "G810"),
        0xc32b | 0xc335 => (Keyboard, "G910"),
        0xc33a => (Keyboard, "G413"),
        0xc363 => (Keyboard, "G515 RAPID"),
        0xc35f => (Keyboard, "G512 X 75"),
        0xc33e => (Keyboard, "G915"),
        0xc33f => (Keyboard, "G815"),
        0xc341 => (Keyboard, "K845"),
        0xc343 => (Keyboard, "G915 TKL"),
        0xc347 => (Keyboard, "G715"),
        0xc348 => (Keyboard, "G713"),
        0xc351 => (Keyboard, "PRO X 60"),
        0xc35a => (Keyboard, "G517 LIGHTSPEED TKL"),
        0xc35b => (Keyboard, "PRO X TKL RAPID"),
        0xc360 => (Keyboard, "G512 X 98"),
        0xc361 => (Keyboard, "G316 X"),
        0xc366 => (Keyboard, "G316"),
        0xc36b => (Keyboard, "G316 X 98"),
        0xc352 => (Keyboard, "PRO X TKL"),
        0xc355 => (Keyboard, "G515 LIGHTSPEED TKL"),
        0xc356 => (Keyboard, "G915 X LIGHTSPEED"),
        0xc357 => (Keyboard, "G915 X LIGHTSPEED TKL"),
        0xc358 => (Keyboard, "G515 TKL"),
        0xc359 => (Keyboard, "G915 X"),
        0x0a1f => (Headset, "G930"),
        0x0a4d => (Headset, "G430"),
        0x0a5b => (Headset, "G933"),
        0x0a66 => (Headset, "G533"),
        0x0a87 => (Headset, "G935"),
        0x0aa7 => (Headset, "G PRO"),
        0x0aaa => (Headset, "G PRO X"),
        0x0ab5 | 0x0afe => (Headset, "G733"),
        0x0ac4 => (Headset, "G535"),
        0x0aba => (Headset, "PRO X Wireless"),
        0x0afb | 0x0afc => (Headset, "PRO X 2"),
        headset::RECEIVER => (Headset, "PRO X 2 LIGHTSPEED"),
        0x0b18 | 0x0b19 => (Headset, "G522 LIGHTSPEED"),
        0x0b21 => (Headset, "G325 LIGHTSPEED"),
        _ => (Other, ""),
    }
}

#[test]
fn catalog_is_passive_and_covers_legacy_models() {
    assert!(USB.len() >= 451);
    assert_eq!(identify(0xc092).0, Kind::Other);
    assert!(passive(0xc092).unwrap().contains("G203"));
    assert_eq!(infer("G102", &[(1, 2)]), Kind::Mouse);
    assert_eq!(infer("HID", &[(1, 2), (1, 6)]), Kind::Other);
    assert_eq!(infer("Keyboard", &[(1, 2)]), Kind::Keyboard);
    assert!(passive(0xffff).is_none());
}
