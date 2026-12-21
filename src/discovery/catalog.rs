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

pub fn identify(pid: u16) -> (Kind, &'static str) {
    use Kind::*;
    match pid {
        0xc539 | 0xc53a | 0xc53d | 0xc53f | 0xc541 | 0xc545 | 0xc547 | mouse::RADIO => {
            (Receiver, "LIGHTSPEED")
        }
        0xc52b | 0xc532 => (Receiver, "Unifying"),
        0xc548 => (Receiver, "Logi Bolt"),
        0xc518 | 0xc51a | 0xc51b | 0xc521 | 0xc525 | 0xc526 | 0xc52e | 0xc52f | 0xc531 | 0xc534
        | 0xc535 | 0xc537 => (Receiver, "Nano"),
        0xc517 => (Receiver, "EX100"),
        0xc232 => (Virtual, "Logitech Gaming Virtual Keyboard"),
        0xc07d => (Mouse, "G502"),
        0xc07e => (Mouse, "G402"),
        0xc081 => (Mouse, "G900"),
        0xc082 => (Mouse, "G403"),
        0xc086 => (Mouse, "G903"),
        0xc087 => (Mouse, "G703"),
        0xc088 => (Mouse, "PRO Wireless"),
        0xc08a => (Mouse, "MX Vertical"),
        0xc08b => (Mouse, "G502 HERO"),
        0xc08d => (Mouse, "G502 LIGHTSPEED"),
        0xc08e => (Mouse, "MX518"),
        0xc090 => (Mouse, "G703 HERO"),
        0xc091 => (Mouse, "G903 HERO"),
        0xc093 => (Mouse, "M500S"),
        0xc094 => (Mouse, "PRO X SUPERLIGHT"),
        0xc095 => (Mouse, "G502 X PLUS"),
        0xc098 => (Mouse, "G502 X Wireless"),
        0xc099 => (Mouse, "G502 X"),
        mouse::WIRED => (Mouse, "PRO X SUPERLIGHT 2"),
        0xc0a0 => (Mouse, "PRO X SUPERLIGHT 2 DEX"),
        0xc332 => (Mouse, "G502 Proteus Spectrum"),
        0xc336 => (Keyboard, "G213"),
        0xc339 => (Keyboard, "PRO Gaming Keyboard"),
        0xc33c => (Keyboard, "G512"),
        0xc33e => (Keyboard, "G915"),
        0xc33f => (Keyboard, "G815"),
        0xc341 => (Keyboard, "K845"),
        0xc343 => (Keyboard, "G915 TKL"),
        0xc352 => (Keyboard, "PRO X TKL"),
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
