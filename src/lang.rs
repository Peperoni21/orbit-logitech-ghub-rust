//! A single locale for the window, worker messages and the native tray menu.
use crate::{control, Res};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ru,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

fn preferred(saved: Option<&[u8]>, windows_language: u16) -> Language {
    saved
        .and_then(|data| serde_json::from_slice(data).ok())
        .unwrap_or(if windows_language & 0x3ff == 0x19 {
            Language::Ru
        } else {
            Language::En
        })
}

pub fn init() {
    let saved = control::saved_path("language.json")
        .ok()
        .and_then(|path| std::fs::read(path).ok());
    let lang = preferred(saved.as_deref(), unsafe { GetUserDefaultUILanguage() });
    ENGLISH.store(lang == Language::En, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn switch() -> Res<()> {
    let next = if english() {
        Language::Ru
    } else {
        Language::En
    };
    control::store(control::config()?.with_file_name("language.json"), &next)?;
    ENGLISH.store(next == Language::En, Ordering::Relaxed);
    Ok(())
}

pub fn tr(ru: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        ru
    }
}

// Both format strings are checked by the compiler, including captured arguments.
macro_rules! tr_format {
    ($ru:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english() {
            format!($en $(, $arg)*)
        } else {
            format!($ru $(, $arg)*)
        }
    };
}

#[test]
fn language_preference_overrides_windows_and_handles_corrupt_files() {
    assert_eq!(preferred(None, 0x419), Language::Ru);
    assert_eq!(preferred(Some(b"bad"), 0x409), Language::En);
    assert_eq!(preferred(Some(br#""en""#), 0x419), Language::En);
    assert_eq!(preferred(Some(br#""ru""#), 0x409), Language::Ru);
}

#[cfg(test)]
pub fn preview(en: bool) {
    ENGLISH.store(en, Ordering::Relaxed)
}
