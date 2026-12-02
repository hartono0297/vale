//! System facts the glass notch needs: transparency and high contrast
//! settings, and which windows sit under the island.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDNEXT, GetForegroundWindow, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

/// What sits at and under the island, for deciding when the backdrop changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Under {
    pub foreground: isize,
    /// First three visible, non-cloaked windows of other processes under the
    /// island whose frame meets its rect: (hwnd, (left, top, right, bottom)).
    pub below: [(isize, (i32, i32, i32, i32)); 3],
}

/// Windows to look at before giving up on the z-order walk.
const WALK_LIMIT: usize = 64;

/// `EnableTransparency` under HKCU Personalize; on when missing.
pub fn transparency_on() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut value: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    status.is_err() || value != 0
}

/// True while a Windows high contrast theme is on.
pub fn high_contrast_on() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut HIGHCONTRASTW as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && (hc.dwFlags.0 & HCF_HIGHCONTRASTON.0) != 0
}

/// Half-open overlap of two (left, top, right, bottom) rects.
fn rects_intersect(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    }
    .is_ok()
        && cloaked != 0
}

fn frame_bounds(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut r).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some((r.left, r.top, r.right, r.bottom))
}

/// The foreground window and the first three windows under `island` (in
/// z-order) that meet `rect`, skipping hidden, cloaked and own windows.
pub fn under_island(island: HWND, rect: (i32, i32, i32, i32)) -> Under {
    let mut out = Under {
        foreground: unsafe { GetForegroundWindow() }.0 as isize,
        ..Default::default()
    };
    let own = unsafe { GetCurrentProcessId() };
    let mut found = 0;
    let mut cur = island;
    for _ in 0..WALK_LIMIT {
        cur = match unsafe { GetWindow(cur, GW_HWNDNEXT) } {
            Ok(h) if !h.is_invalid() => h,
            _ => break,
        };
        if !unsafe { IsWindowVisible(cur) }.as_bool() || is_cloaked(cur) {
            continue;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(cur, Some(&mut pid)) };
        if pid == own {
            continue;
        }
        let Some(b) = frame_bounds(cur) else { continue };
        if rects_intersect(b, rect) {
            out.below[found] = (cur.0 as isize, b);
            found += 1;
            if found == out.below.len() {
                break;
            }
        }
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads the live system"]
    fn system_reads_do_not_panic() {
        let _ = (transparency_on(), high_contrast_on());
    }

    #[test]
    fn rects_that_only_touch_do_not_intersect() {
        assert!(rects_intersect((0, 0, 10, 10), (5, 5, 20, 20)));
        assert!(!rects_intersect((0, 0, 10, 10), (10, 0, 20, 10)));
        assert!(!rects_intersect((0, 0, 10, 10), (0, 0, 0, 0)));
    }
}
