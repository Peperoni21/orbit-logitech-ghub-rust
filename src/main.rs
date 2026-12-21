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
mod hidpp;
mod mouse;
mod options;
mod startup;
mod tray;
mod ui;
type Res<T> = Result<T, String>;
#[derive(Clone, Copy, Debug)]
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
                for device in devices {
                    println!("{}  {}", device.category(), device.name);
                    for peer in device.peers {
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
        if let Err(e) = live.mouse {
            println!("{}: {e}", lang::tr("Мышь", "Mouse"))
        }
        if let Err(e) = live.headset {
            println!("{}: {e}", lang::tr("Гарнитура", "Headset"))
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
