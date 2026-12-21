use crate::lang::tr;
mod badge;
use crate::Battery;
use badge::Kind;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
static QUITTING: AtomicBool = AtomicBool::new(false);
pub fn quitting() -> bool {
    QUITTING.load(Ordering::Relaxed)
}
static CHANGED: AtomicBool = AtomicBool::new(false);
pub fn take_device_change() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}
const DEVICES: [Kind; 2] = [Kind::Mouse, Kind::Headset];
static LEVELS: Mutex<[Option<Battery>; 2]> = Mutex::new([None, None]);
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        System::Threading::CreateMutexW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const EVENT: u32 = WM_APP + 178;
const KEY: usize = 427;
pub struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
pub fn single() -> Option<Instance> {
    unsafe {
        let h = CreateMutexW(None, false, w!("Local\\Orbit.ProX2.0.1")).ok()?;
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let guard = Instance(h);
        if exists {
            if let Ok(hwnd) = FindWindowW(None, w!("R HUB"))
                .or_else(|_| FindWindowW(None, w!("Orbit   /   PRO X")))
            {
                show(hwnd)
            } else {
                notice(tr(
                    "R HUB уже запущен. Нажмите значок в трее.",
                    "R HUB is already running. Click the tray icon.",
                ))
            }
            None
        } else {
            Some(guard)
        }
    }
}
pub fn notice(text: &str) {
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            w!("R HUB"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
fn show(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}
unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    restart: usize,
) -> LRESULT {
    // Do not block the window procedure while Windows enumerates USB interfaces.
    if msg == WM_DEVICECHANGE && wp.0 == DBT_DEVNODES_CHANGED as usize {
        CHANGED.store(true, Ordering::Relaxed);
    }
    if msg == EVENT {
        match lp.0 as u32 {
            WM_LBUTTONUP | NIN_BALLOONUSERCLICK => show(hwnd),
            WM_RBUTTONUP => {
                let mut pos = POINT::default();
                if let Ok(menu) = CreatePopupMenu() {
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING,
                        1,
                        &HSTRING::from(tr("Открыть R HUB", "Open R HUB")),
                    );
                    let levels = LEVELS.lock().map(|x| *x).unwrap_or_default();
                    for (kind, b) in DEVICES.into_iter().zip(levels) {
                        let line = kind.tip(b);
                        let _ = AppendMenuW(
                            menu,
                            MF_STRING | MF_GRAYED,
                            0,
                            &HSTRING::from(line.lines().next().unwrap_or_default()),
                        );
                    }
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING,
                        3,
                        &HSTRING::from(tr("Обновить заряд", "Refresh batteries")),
                    );
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                    let _ = AppendMenuW(menu, MF_STRING, 2, &HSTRING::from(tr("Выйти", "Quit")));
                    let _ = GetCursorPos(&mut pos);
                    let _ = SetForegroundWindow(hwnd);
                    let selection = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        pos.x,
                        pos.y,
                        0,
                        hwnd,
                        None,
                    )
                    .0;
                    let _ = DestroyMenu(menu);
                    if selection == 1 {
                        show(hwnd)
                    } else if selection == 2 {
                        QUITTING.store(true, Ordering::Relaxed);
                        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    } else if selection == 3 {
                        CHANGED.store(true, Ordering::Relaxed);
                    }
                }
            }
            _ => {}
        }
        return LRESULT(0);
    }
    if restart != 0 && msg as usize == restart && Tray::register(hwnd).is_none() {
        show(hwnd)
    }
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(proc), KEY);
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}
#[derive(Clone, Copy, Default)]
pub struct Tray(isize);
impl Tray {
    fn hwnd(self) -> HWND {
        HWND(self.0 as *mut _)
    }
    fn data(self, kind: Kind, text: &str) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd(),
            uID: kind.id(),
            uFlags: NIF_TIP,
            ..Default::default()
        };
        for (unit, c) in d.szTip.iter_mut().take(127).zip(text.encode_utf16()) {
            *unit = c
        }
        d
    }
    pub fn create(cc: &winit::window::Window) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = cc.window_handle().ok()?.as_raw() else {
            return None;
        };
        let me = Self(handle.hwnd.get());
        unsafe {
            let restart = RegisterWindowMessageW(w!("TaskbarCreated"));
            if !SetWindowSubclass(me.hwnd(), Some(proc), KEY, restart as usize).as_bool() {
                return None;
            }
            Self::register(me.hwnd())
        }
    }
    fn send(self, op: NOTIFY_ICON_MESSAGE, kind: Kind, level: Option<Battery>) -> bool {
        let Some(icon) = badge::icon(kind, level) else {
            return false;
        };
        let mut d = self.data(kind, &kind.tip(level));
        d.uFlags |= NIF_ICON | NIF_MESSAGE;
        d.uCallbackMessage = EVENT;
        d.hIcon = icon.0;
        unsafe { Shell_NotifyIconW(op, &d).as_bool() }
    }
    fn register(hwnd: HWND) -> Option<Self> {
        let me = Self(hwnd.0 as isize);
        let levels = LEVELS.lock().map(|x| *x).unwrap_or_default();
        let mut ok = false;
        for (k, b) in DEVICES.into_iter().zip(levels) {
            ok |= me.send(NIM_ADD, k, b) || me.send(NIM_MODIFY, k, b)
        }
        ok.then_some(me)
    }
    // Never hide the window if Explorer lost both icons.
    pub fn try_hide(self) -> bool {
        let levels = LEVELS.lock().map(|x| *x).unwrap_or_default();
        let mut available = false;
        for (k, b) in DEVICES.into_iter().zip(levels) {
            available |= self.send(NIM_MODIFY, k, b) || self.send(NIM_ADD, k, b);
        }
        if !available {
            crate::diagnostics::event("tray: unavailable");
            return false;
        }
        self.hide();
        true
    }
    fn hide(self) {
        crate::diagnostics::event("window: hidden in tray");
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_HIDE);
        }
    }
    pub fn refresh_language(self) {
        let levels = LEVELS.lock().map(|x| *x).unwrap_or_default();
        for (k, b) in DEVICES.into_iter().zip(levels) {
            self.send(NIM_MODIFY, k, b);
        }
    }
    pub fn update(self, levels: [Option<Battery>; 2]) {
        if let Ok(mut old) = LEVELS.lock() {
            *old = levels
        }
        for (k, b) in DEVICES.into_iter().zip(levels) {
            if !self.send(NIM_MODIFY, k, b) {
                self.send(NIM_ADD, k, b);
            }
        }
    }
    pub fn notify_low(self, levels: [Option<Battery>; 2], warn: [bool; 2]) {
        let mut lines = Vec::new();
        let mut origin = None;
        for ((k, level), flag) in DEVICES.into_iter().zip(levels).zip(warn) {
            if flag {
                origin = Some(k);
                lines.push(k.tip(level).lines().next().unwrap_or_default().to_owned());
            }
        }
        let Some(k) = origin else { return };
        let mut data = self.data(k, "");
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_WARNING;
        for (unit, c) in data
            .szInfoTitle
            .iter_mut()
            .take(63)
            .zip(tr("R HUB · Низкий заряд", "R HUB · Low battery").encode_utf16())
        {
            *unit = c
        }
        for (unit, c) in data
            .szInfo
            .iter_mut()
            .take(255)
            .zip(lines.join("\n").encode_utf16())
        {
            *unit = c
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }
    pub fn remove(self) {
        unsafe {
            for k in DEVICES {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data(k, ""));
            }
            let _ = RemoveWindowSubclass(self.hwnd(), Some(proc), KEY);
        }
    }
}
