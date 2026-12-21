#![windows_subsystem = "windows"]
#[macro_use]
mod lang;
mod audio;
mod brand;
mod control;
mod desktop;
mod diagnostics;
mod discovery;
mod headset;
mod hero;
mod hidpp;
mod lighting;
mod mouse;
mod options;
mod profiles;
mod startup;
mod tray;
mod ui;
type Res<T> = Result<T, String>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub pct: u8,
    pub charging: bool,
}
impl Battery {
    fn from_reply(r: &[u8]) -> Option<Self> {
        if r.len() < 3 || r[0] > 100 {
            return None;
        }
        Some(Self {
            pct: r[0],
            charging: matches!(r[2], 1 | 2),
        })
    }
}

fn main() {
    lang::init();
    let mode = std::env::args_os().nth(1);
    if mode.as_deref() == Some(std::ffi::OsStr::new("--devices")) {
        match control::Live::read(true).devices {
            Ok(devices) => {
                print!("{}", discovery::report(&devices));
                for device in discovery::visible(&devices) {
                    println!("{}  {}", device.category(), device.name);
                    for peer in &device.peers {
                        if peer.name == device.name && peer.battery.is_none() {
                            continue;
                        }
                        println!(
                            "  {}  {}",
                            peer.name,
                            peer.battery.map(discovery::charge).unwrap_or_default()
                        );
                    }
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if mode.is_some_and(|s| s == "--status") {
        let live = control::Live::read(false);
        println!("{}\n{:#?}", live.tip(), live.values());
        for target in [
            live.mouse.as_ref().ok().map(|m| m.target),
            live.hero().map(|m| m.target),
            live.headset.as_ref().ok().map(|h| h.target),
        ]
        .into_iter()
        .flatten()
        {
            if let Err(message) = target.confirmed(target) {
                println!("046D:{:04X}   {message}", target.pid)
            }
        }
        if live.mouse.is_err()
            && !live.has_headset()
            && !live.has_hero()
            && !live.extras().iter().any(|e| e.lighting.is_some())
        {
            println!(
                "{}",
                lang::tr(
                    "Нет доступных устройств. Список HID: --devices",
                    "No active controls. Use --devices for the HID list"
                )
            )
        }
        return;
    }
    let Some(_instance) = tray::single() else {
        return;
    };
    diagnostics::begin();
    if let Err(e) = desktop::run() {
        diagnostics::event("event-loop: failed");
        tray::notice(&e.to_string())
    }
    diagnostics::finish();
}
