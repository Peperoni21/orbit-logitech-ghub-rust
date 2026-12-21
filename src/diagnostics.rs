//! Small, local, best-effort journal. Never log device strings, credentials,
//! profile names, raw error messages or panic payloads.
use crate::{control, lang::tr, Res};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

const MAX_BYTES: u64 = 128 * 1024;
static LOG: OnceLock<PathBuf> = OnceLock::new();
static WRITER: Mutex<()> = Mutex::new(());
fn append(path: &Path, message: &str) -> std::io::Result<()> {
    if path.metadata().is_ok_and(|m| m.len() >= MAX_BYTES) {
        fs::rename(path, path.with_extension("previous.log"))?;
    }
    let time = unsafe { GetLocalTime() };
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(
        log,
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond, message
    )
}
pub fn event(message: &str) {
    if let Some(path) = LOG.get() {
        let _lock = WRITER.lock().unwrap_or_else(|e| e.into_inner());
        let _ = append(path, message);
    }
}
pub fn begin() {
    if let Ok(base) = control::config() {
        let path = base.with_file_name("rhub.log");
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = LOG.set(path);
    }
    std::panic::set_hook(Box::new(|info| {
        // Keep only the basename. Avoid exposing absolute build paths.
        if let Ok(_guard) = WRITER.try_lock() {
            if let Some(path) = LOG.get() {
                let site = info
                    .location()
                    .map(|l| {
                        let name = l.file().rsplit(['/', '\\']).next().unwrap_or("?");
                        format!("{}:{}:{}", name, l.line(), l.column())
                    })
                    .unwrap_or_default();
                let thread = std::thread::current();
                let role = match thread.name() {
                    Some("main") => "window",
                    Some("devices") => "devices",
                    _ => "other",
                };
                let _ = append(path, &format!("panic: {role} {site}"));
            }
        }
    }));
    if let Some(path) = LOG.get() {
        if path.metadata().is_ok_and(|m| m.len() < 2 * MAX_BYTES)
            && fs::read_to_string(path).is_ok_and(|s| {
                s.lines()
                    .last()
                    .is_some_and(|s| !s.ends_with("session: end"))
            })
        {
            event("session: previous exit not recorded");
        }
    }
    event(concat!("session: R HUB ", env!("CARGO_PKG_VERSION")));
}
pub fn finish() {
    event("session: end")
}
pub fn open() -> Res<()> {
    let path = LOG
        .get()
        .filter(|p| p.is_file())
        .ok_or(tr("Журнал недоступен", "Log unavailable"))?;
    let windows = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or("SystemRoot")?;
    std::process::Command::new(windows.join("System32").join("notepad.exe"))
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[test]
fn log_rotates_and_replaces_the_older_generation() {
    let dir = std::env::temp_dir().join(format!("rhub-log-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rhub.log");
    let older = path.with_extension("previous.log");
    fs::write(&older, "old").unwrap();
    fs::write(&path, vec![b'a'; MAX_BYTES as usize]).unwrap();
    append(&path, "session: end").unwrap();
    assert_eq!(fs::metadata(&older).unwrap().len(), MAX_BYTES);
    assert!(fs::read_to_string(&path)
        .unwrap()
        .trim()
        .ends_with("session: end"));
    fs::remove_file(older).unwrap();
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
