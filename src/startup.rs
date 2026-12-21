//! Current-user sign-in. Ownership is limited to this one named value.
//! The command is always a quoted *.exe path and the fixed --tray switch.
use crate::{lang::tr, Res};
use std::path::Path;
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("R HUB");

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum State {
    Off,
    Enabled,
    Moved,
}

fn command(exe: &Path) -> Res<String> {
    let s = exe
        .to_str()
        .ok_or(tr("Проверьте путь к программе", "Invalid application path"))?;
    let text = format!("\"{s}\" --tray");
    if text.encode_utf16().count() >= 260 || s.contains(['"', '\0']) || !exe.is_absolute() {
        return Err(tr(
            "Переместите R HUB в папку с более коротким путём",
            "Move R HUB to a shorter path",
        )
        .into());
    }
    Ok(text)
}
fn read(key: PCWSTR) -> Res<Option<String>> {
    let mut buffer = [0u16; 512];
    let mut len = std::mem::size_of_val(&buffer) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    code.ok().map_err(|e| e.to_string())?;
    let end = buffer.iter().position(|v| *v == 0).unwrap_or(buffer.len());
    Ok(Some(String::from_utf16_lossy(&buffer[..end])))
}
fn identify(stored: Option<&str>, exe: &Path) -> Res<State> {
    let Some(value) = stored else {
        return Ok(State::Off);
    };
    if command(exe).as_deref() == Ok(value) {
        return Ok(State::Enabled);
    }
    if value.starts_with('"')
        && value.to_ascii_lowercase().ends_with(".exe\" --tray")
        && value.matches('"').count() == 2
    {
        return Ok(State::Moved);
    }
    Err(tr(
        "Имя R HUB занято в автозагрузке Windows",
        "Another Windows startup entry uses the R HUB name",
    )
    .into())
}
pub fn state() -> Res<State> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    identify(read(RUN)?.as_deref(), &exe)
}
fn update(key: PCWSTR, exe: &Path, on: bool) -> Res<State> {
    let state = identify(read(key)?.as_deref(), exe)?;
    if on {
        let data: Vec<u16> = command(exe)?.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                NAME,
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        }
        .ok()
        .map_err(|e| e.to_string())?;
    } else if state != State::Off {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME) }
            .ok()
            .map_err(|e| e.to_string())?;
    }
    let actual = identify(read(key)?.as_deref(), exe)?;
    if actual == if on { State::Enabled } else { State::Off } {
        Ok(actual)
    } else {
        Err(tr(
            "Не удалось проверить автозагрузку",
            "Could not verify startup entry",
        )
        .into())
    }
}
pub fn set(on: bool) -> Res<State> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    update(RUN, &exe, on)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_commands_handle_spaces_and_unicode() {
        let exe = Path::new(r"C:\Мои файлы\R HUB.exe");
        let text = command(exe).unwrap();
        assert_eq!(text, r#""C:\Мои файлы\R HUB.exe" --tray"#);
        assert_eq!(identify(Some(&text), exe), Ok(State::Enabled));
        assert_eq!(identify(None, exe), Ok(State::Off));
        assert_eq!(
            identify(Some(&text), Path::new(r"C:\elsewhere\rhub.exe")),
            Ok(State::Moved)
        );
        assert!(identify(Some("unrelated"), exe).is_err());
        assert!(command(Path::new(&format!("C:\\{}.exe", "X".repeat(262)))).is_err());
    }
    #[test]
    #[ignore = "Uses a disposable non-startup HKCU key"]
    fn registry_roundtrip() {
        use windows::core::HSTRING;
        let temp = HSTRING::from(format!(r"Software\RHub-Test-{}", std::process::id()));
        let key = PCWSTR(temp.as_ptr());
        let exe = Path::new(r"C:\Мои файлы\R HUB.exe");
        assert_eq!(read(key).unwrap(), None);
        assert_eq!(update(key, exe, true), Ok(State::Enabled));
        assert_eq!(read(key).unwrap(), Some(command(exe).unwrap()));
        assert_eq!(update(key, exe, false), Ok(State::Off));
        assert_eq!(read(key).unwrap(), None);
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key) }
            .ok()
            .unwrap();
    }
}
