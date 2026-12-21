//! Small, self-contained taskbar artwork. The symbol and battery value share
//! one Windows notification slot so Explorer cannot separate or reorder them.
use crate::lang::tr;
use crate::Battery;
use windows::core::w;
use windows::Win32::{Graphics::Gdi::*, System::Registry::*, UI::WindowsAndMessaging::*};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Mouse,
    Headset,
}
impl Kind {
    pub fn id(self) -> u32 {
        match self {
            Self::App => 3,
            Self::Mouse => 1,
            Self::Headset => 2,
        }
    }
    pub fn tip(self, b: Option<Battery>) -> String {
        let title = match self {
            Self::App => return "R HUB".to_owned(),
            Self::Mouse => "PRO X SUPERLIGHT 2",
            Self::Headset => "PRO X 2 LIGHTSPEED",
        };
        let info = b
            .map(|b| {
                format!(
                    "{}%{}",
                    b.pct,
                    if b.charging {
                        tr(" · зарядка", " · charging")
                    } else {
                        ""
                    }
                )
            })
            .unwrap_or_else(|| tr("заряд недоступен", "battery unavailable").into());
        format!("{title}  ·  {info}\nR HUB")
    }
}
fn light_taskbar() -> bool {
    let mut mode = 0u32;
    let mut size = 4;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut mode as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && mode == 1
}
fn symbol(k: Kind, x: f32, y: f32) -> bool {
    let (x, y) = (x - 8., y - 4.6);
    match k {
        Kind::App => false,
        Kind::Mouse => {
            // Tilted shell, divided buttons, dark scroll wheel.
            let (u, v) = (0.89 * x + 0.456 * y, -0.456 * x + 0.89 * y);
            let body = u * u + ((v.abs() - 1.6).max(0.) * 0.94).powi(2) < 8.6;
            body && !(v < -0.15 && u.abs() < 0.45 || (v + 1.6).abs() < 1.25 && u.abs() < 0.87)
        }
        Kind::Headset => {
            let radius = x.hypot(y - 0.8);
            let arch = y < 0.7 && (3.7..=5.45).contains(&radius);
            let pads = (x.abs() - 4.35).powi(2) + (0.72 * (y - 1.42)).powi(2) < 2.13;
            let boom = y > 2.65 && y < 4.0 && x > 0.0 && x < 4.2;
            arch || pads || boom
        }
    }
}
// A five row pixel alphabet remains sharp in a native 16px slot. The last two
// symbols are '%' and a dash (missing data is never displayed as zero).
const FONT: [[u8; 5]; 12] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
    [5, 1, 2, 4, 5],
    [0, 0, 7, 0, 0],
];
const WIDE: [[u8; 5]; 12] = [
    [15, 9, 9, 9, 15],
    [2, 6, 2, 2, 7],
    [15, 1, 15, 8, 15],
    [15, 1, 7, 1, 15],
    [9, 9, 15, 1, 1],
    [15, 8, 15, 1, 15],
    [15, 8, 15, 9, 15],
    [15, 1, 2, 4, 4],
    [15, 9, 15, 9, 15],
    [15, 9, 15, 1, 15],
    [9, 1, 2, 4, 9],
    [0, 0, 15, 0, 0],
];
fn digits(v: Option<u8>) -> Vec<usize> {
    match v {
        None => vec![11, 11],
        Some(100..) => vec![1, 0, 0, 10],
        Some(v) if v >= 10 => vec![(v / 10) as usize, (v % 10) as usize, 10],
        Some(v) => vec![v as usize, 10],
    }
}
fn rgb(light: bool, kind: Kind, b: Option<Battery>) -> [u8; 3] {
    match (b, light) {
        (None, false) => [169, 178, 191],
        (None, true) => [83, 92, 104],
        (Some(t), false) if t.pct <= 20 && !t.charging => [255, 171, 93],
        (Some(t), true) if t.pct <= 20 && !t.charging => [176, 58, 8],
        (_, false) if kind == Kind::Mouse => [193, 247, 130],
        (_, true) if kind == Kind::Mouse => [39, 107, 11],
        (_, false) => [160, 193, 255],
        (_, true) => [42, 70, 170],
    }
}
pub fn pixels(kind: Kind, b: Option<Battery>, sz: usize, light: bool) -> Vec<u32> {
    if kind == Kind::App {
        let scale = |n: usize| (n as f32 + 0.5) * 64. / sz as f32 - 0.5;
        return (0..sz * sz)
            .map(|i| {
                let [r, g, b, a] = crate::brand::pixel(scale(i % sz), scale(i / sz));
                u32::from_be_bytes([a, r, g, b])
            })
            .collect();
    }
    let [red, green, blue] = rgb(light, kind, b);
    let mut out = vec![0u32; sz * sz];
    let glyphs = digits(b.map(|t| t.pct));
    let wide = glyphs.len() < 4;
    let advance = if wide { 5 } else { 4 };
    let left = (16 - (advance * glyphs.len() - 1)) / 2;
    for y in 0..sz {
        for x in 0..sz {
            let mut n = 0u32;
            for dy in 0..4 {
                for dx in 0..4 {
                    let xf = (x as f32 + (dx as f32 + 0.5) * 0.25) * 16. / sz as f32;
                    let yf = (y as f32 + (dy as f32 + 0.5) * 0.25) * 16. / sz as f32;
                    let (u, v) = (xf as usize, yf as usize);
                    let on = if v < 9 {
                        symbol(kind, xf, yf)
                            || b.is_some_and(|t| t.charging)
                                && matches!(
                                    (u, v),
                                    (15, 0..=1) | (14, 2..=3) | (15, 3..=4) | (14, 5..=6)
                                )
                    } else if (10..15).contains(&v) && u >= left {
                        let index = (u - left) / advance;
                        let col = (u - left) % advance;
                        glyphs.get(index).is_some_and(|digit| {
                            if wide && *digit == 10 {
                                [17, 2, 4, 8, 17][v - 10] & (16 >> col) != 0
                            } else if wide {
                                col < 4 && WIDE[*digit][v - 10] & (8 >> col) != 0
                            } else {
                                col < 3 && FONT[*digit][v - 10] & (4 >> col) != 0
                            }
                        })
                    } else {
                        false
                    };
                    n += u32::from(on);
                }
            }
            let channel = |c: u8| (n * c as u32 + 8) / 16;
            out[y * sz + x] =
                (channel(255) << 24) | (channel(red) << 16) | (channel(green) << 8) | channel(blue);
        }
    }
    out
}
pub struct OwnedIcon(pub HICON);
impl Drop for OwnedIcon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}
pub fn icon(kind: Kind, b: Option<Battery>) -> Option<OwnedIcon> {
    unsafe {
        let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 128);
        let img = pixels(kind, b, side as usize, light_taskbar());
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(color);
            return None;
        }
        // 32bpp BI_RGB has exactly width*4 bytes per scan line. The mask is
        // word-aligned, cleared and only needed for backward compatibility.
        std::ptr::copy_nonoverlapping(img.as_ptr(), bits.cast::<u32>(), img.len());
        let zeros = vec![0u8; ((side + 15) / 16 * 2 * side) as usize];
        let mask = CreateBitmap(side, side, 1, 1, Some(zeros.as_ptr().cast()));
        if mask.is_invalid() {
            let _ = DeleteObject(color);
            return None;
        }
        let meta = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        };
        let result = CreateIconIndirect(&meta).ok().map(OwnedIcon);
        let _ = DeleteObject(mask);
        let _ = DeleteObject(color);
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_counts_and_symbols() {
        for size in [16, 20, 24, 32] {
            for light in [true, false] {
                let p = |k, pct| {
                    pixels(
                        k,
                        Some(Battery {
                            pct,
                            charging: false,
                        }),
                        size,
                        light,
                    )
                };
                assert_ne!(p(Kind::Mouse, 82), p(Kind::Headset, 82));
                assert_ne!(p(Kind::Mouse, 82), p(Kind::Mouse, 83));
                assert_ne!(
                    p(Kind::Headset, 0),
                    pixels(Kind::Headset, None, size, light)
                );
                assert!(p(Kind::Mouse, 100).iter().filter(|&&c| c != 0).count() > 40);
            }
        }
    }
    #[test]
    fn two_distinct_slots() {
        assert_ne!(Kind::Mouse.id(), Kind::Headset.id());
        assert!(Kind::Headset
            .tip(Some(Battery {
                pct: 14,
                charging: true
            }))
            .contains("14%"));
    }
}
