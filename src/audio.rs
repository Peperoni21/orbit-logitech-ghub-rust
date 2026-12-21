//! Bind both Windows Core Audio endpoints by their interface property.
//! Never change the system default or fall back to another sound card.
use crate::lang::tr;
use crate::Res;
use serde::{Deserialize, Serialize};
use windows::Win32::{
    Devices::FunctionDiscovery::PKEY_DeviceInterface_FriendlyName,
    Media::Audio::{
        eCapture, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    },
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Level {
    pub percent: u8,
    pub muted: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Audio {
    pub output: Option<Level>,
    pub mic: Option<Level>,
}
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn target(s: &str) -> bool {
    let s = s.to_ascii_uppercase();
    let name = s.trim().trim_start_matches("LOGITECH ");
    name == "PRO X 2 LIGHTSPEED"
        || name == "G PRO X 2 LIGHTSPEED"
        || name
            .split_once("- ")
            .is_some_and(|(n, s)| n.trim().parse::<u32>().is_ok() && s == "PRO X 2 LIGHTSPEED")
}
fn endpoint(input: bool) -> Res<(IAudioEndpointVolume, Com)> {
    // Each call stays on this thread. Release all COM objects before the guard.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let guard = Com;
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let list = enumerator
            .EnumAudioEndpoints(if input { eCapture } else { eRender }, DEVICE_STATE_ACTIVE)
            .map_err(|e| e.to_string())?;
        let mut found = None;
        for i in 0..list.GetCount().map_err(|e| e.to_string())? {
            let Ok(d) = list.Item(i) else { continue };
            let Ok(name) = d
                .OpenPropertyStore(STGM_READ)
                .and_then(|props| props.GetValue(&PKEY_DeviceInterface_FriendlyName))
            else {
                continue;
            };
            if target(&name.to_string()) {
                if found.is_some() {
                    return Err(tr(
                        "Найдено несколько PRO X 2",
                        "Multiple PRO X 2 devices found",
                    )
                    .into());
                }
                found = Some(
                    d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                        .map_err(|e| e.to_string())?,
                );
            }
        }
        found.map(|v| (v, guard)).ok_or_else(|| {
            tr(
                "Нет активного аудиоустройства PRO X 2",
                "No active PRO X 2 audio device",
            )
            .into()
        })
    }
}
fn level(dev: &IAudioEndpointVolume) -> Res<Level> {
    unsafe {
        let percent = (dev
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?
            * 100.)
            .round() as u8;
        Ok(Level {
            percent,
            muted: dev.GetMute().map_err(|e| e.to_string())?.as_bool(),
        })
    }
}
fn read_one(mic: bool) -> Res<Level> {
    let pair = endpoint(mic)?;
    level(&pair.0)
}
pub fn read() -> Audio {
    Audio {
        output: read_one(false).ok(),
        mic: read_one(true).ok(),
    }
}
pub fn apply(mic: bool, old: Level, want: Level) -> Res<()> {
    if old == want {
        return Ok(());
    }
    if want.percent > 100 {
        return Err(tr("Уровень выше 100%", "Level exceeds 100%").into());
    }
    let pair = endpoint(mic)?;
    let dev = &pair.0;
    // An external volume knob may have moved. Touch only the edited fields.
    let changed = want.muted != old.muted;
    let adjusted = want.percent != old.percent;
    unsafe {
        if changed && want.muted {
            dev.SetMute(true, std::ptr::null())
                .map_err(|e| e.to_string())?
        }
        if adjusted {
            dev.SetMasterVolumeLevelScalar(want.percent as f32 / 100., std::ptr::null())
                .map_err(|e| e.to_string())?
        }
        if changed && !want.muted {
            dev.SetMute(false, std::ptr::null())
                .map_err(|e| e.to_string())?
        }
    }
    let after = level(dev)?;
    if (changed && after.muted != want.muted)
        || (adjusted && after.percent.abs_diff(want.percent) > 1)
    {
        return Err(tr(
            "Windows не подтвердила уровень звука",
            "Windows did not confirm the volume",
        )
        .into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_names() {
        assert!(target("PRO X 2 LIGHTSPEED"));
        assert!(target("2- Pro X 2 lightspeed"));
        for other in [
            "USB audio",
            "PRO X LIGHTSPEED",
            "PRO X 2 LIGHTSPEED (Virtual)",
            "",
        ] {
            assert!(!target(other))
        }
    }
}
