#![windows_subsystem = "windows"]
mod audio;
mod control;
mod desktop;
mod headset;
mod mouse;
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
    if std::env::args_os().nth(1).is_some_and(|s| s == "--status") {
        let live = control::Live::read();
        println!("{}\n{:#?}", live.tip(), live.values());
        if let Err(e) = live.mouse {
            println!("Mouse: {e}")
        }
        if let Err(e) = live.headset {
            println!("Headset: {e}")
        }
        return;
    }
    let Some(_instance) = tray::single() else {
        return;
    };
    if let Err(e) = desktop::run() {
        tray::notice(&e.to_string())
    }
}
