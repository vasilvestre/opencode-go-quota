//! Windows helpers for the taskbar widget: whether the taskbar is actually on screen (hidden by
//! an auto-hide setting or covered by a fullscreen app) and how dark the bar is behind the widget,
//! so its text keeps enough contrast. On other platforms the widget is always allowed.

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn visible_on(display: Option<(i32, i32, i32, i32)>) -> bool {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GA_ROOT, GetAncestor, GetWindowRect, IsWindowVisible, WindowFromPoint,
    };

    fn intersects(r: RECT, d: (i32, i32, i32, i32)) -> bool {
        r.left < d.0 + d.2 && r.right > d.0 && r.top < d.1 + d.3 && r.bottom > d.1
    }

    // A taskbar is really on screen when the window under its own middle is the taskbar itself
    // (or one of its children). A fullscreen app covering the display makes `WindowFromPoint`
    // return that app's window instead; a click-through overlay is skipped by `WindowFromPoint`,
    // so it does not hide the widget.
    #[allow(unsafe_code)]
    unsafe fn taskbar_exposed(tray: HWND, display: Option<(i32, i32, i32, i32)>) -> bool {
        unsafe {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(tray, &mut rect) == 0 || IsWindowVisible(tray) == 0 {
                return false;
            }
            if let Some(d) = display
                && !intersects(rect, d)
            {
                return false;
            }
            if rect.right <= rect.left || rect.bottom <= rect.top {
                return false;
            }
            let probe = POINT {
                x: (rect.left + rect.right) / 2,
                y: (rect.top + rect.bottom) / 2,
            };
            let hit = WindowFromPoint(probe);
            if hit.is_null() {
                return false;
            }
            let root = GetAncestor(hit, GA_ROOT);
            root == tray || GetAncestor(tray, GA_ROOT) == root
        }
    }

    // SAFETY: the class names are valid null-terminated UTF-16 strings and the Win32 calls only
    // read the handles and output structs passed to them.
    unsafe {
        for class_name in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
            let class: Vec<u16> = class_name
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut hwnd = FindWindowExW(
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                class.as_ptr(),
                std::ptr::null(),
            );
            while !hwnd.is_null() {
                if taskbar_exposed(hwnd, display) {
                    return true;
                }
                hwnd = FindWindowExW(std::ptr::null_mut(), hwnd, class.as_ptr(), std::ptr::null());
            }
        }
        false
    }
}

/// Finds one of this process's top-level windows by its exact title.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn find_own_window(title: &str) -> Option<isize> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
    };

    struct Search {
        title: Vec<u16>,
        pid: u32,
        found: HWND,
    }

    #[allow(unsafe_code)]
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the `Search` pointer passed to `EnumWindows` below, alive for the
        // whole enumeration; the Win32 calls only write into the local buffer.
        unsafe {
            let search = &mut *(lparam as *mut Search);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != search.pid {
                return 1;
            }
            let mut buf = [0u16; 128];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 && &buf[..len as usize] == search.title.as_slice() {
                search.found = hwnd;
                return 0;
            }
            1
        }
    }

    let mut search = Search {
        title: title.encode_utf16().collect(),
        pid: std::process::id(),
        found: std::ptr::null_mut(),
    };
    // SAFETY: the callback only touches `search` through the pointer for the call's duration.
    unsafe {
        EnumWindows(Some(visit), (&mut search as *mut Search) as LPARAM);
    }
    if search.found.is_null() {
        None
    } else {
        Some(search.found as isize)
    }
}

/// Puts one of our windows back at the top of the topmost band, without activating or moving it.
/// Rune's overlay `show()` only re-raises on a hidden-to-shown transition, so an already visible
/// overlay stays under Explorer's taskbar after Explorer re-asserts its own topmost order.
/// The call is async because the keeper raises from its own thread: SetWindowPos sends a message
/// to the thread that owns the window, and that UI thread takes the same lock in `present`.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn raise_topmost(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    // SAFETY: `hwnd` comes from `find_own_window` on a live window owned by this process.
    unsafe {
        SetWindowPos(
            hwnd as _,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        ) != 0
    }
}

/// Average luminance of the screen rectangle, as a dark flag. `None` when the screen could not be
/// read (locked session, no desktop).
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn region_is_dark(x: i32, y: i32, w: i32, h: i32) -> Option<bool> {
    use windows_sys::Win32::Graphics::Gdi::{CLR_INVALID, GetDC, GetPixel, ReleaseDC};

    if w <= 0 || h <= 0 {
        return None;
    }
    // SAFETY: `GetDC(null)` returns a screen DC owned by this thread; `GetPixel` only reads it and
    // `ReleaseDC` frees it.
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        let cols = 10;
        let rows = 3;
        for row in 0..rows {
            let py = y + (h - 1) * row / (rows - 1).max(1);
            for col in 0..cols {
                let px = x + (w - 1) * col / (cols - 1).max(1);
                let color = GetPixel(dc, px, py);
                if color == CLR_INVALID {
                    continue;
                }
                let r = (color & 0xff) as f32;
                let g = ((color >> 8) & 0xff) as f32;
                let b = ((color >> 16) & 0xff) as f32;
                sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
                count += 1.0;
            }
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        if count == 0.0 {
            None
        } else {
            Some(sum / count < 118.0)
        }
    }
}

/// Horizontal physical intervals (left, right) taken by other programs' widgets in the taskbar
/// that holds `display`, within the widget band `band` (top, bottom).
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn foreign_taskbar_intervals(
    display: (i32, i32, i32, i32),
    band: (i32, i32),
) -> Vec<(i32, i32)> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, FindWindowExW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct Search {
        shell_pid: u32,
        own_pid: u32,
        band_top: i32,
        band_bottom: i32,
        out: Vec<(i32, i32)>,
    }

    #[allow(unsafe_code)]
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `lparam` is the live `Search` passed to `EnumChildWindows` below.
        unsafe {
            let search = &mut *(lparam as *mut Search);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            // The taskbar's own children belong to explorer; third-party widgets do not.
            if pid == search.shell_pid || pid == search.own_pid {
                return 1;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut rect) == 0 || rect.right - rect.left <= 4 {
                return 1;
            }
            if rect.bottom <= search.band_top || rect.top >= search.band_bottom {
                return 1;
            }
            search.out.push((rect.left, rect.right));
            1
        }
    }

    let mut out = Vec::new();
    // SAFETY: class names are valid null-terminated UTF-16 strings, the callback only touches the
    // live `Search`, and the window handles stay valid for the calls.
    unsafe {
        for class_name in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
            let class: Vec<u16> = class_name
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut taskbar = FindWindowExW(
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                class.as_ptr(),
                std::ptr::null(),
            );
            while !taskbar.is_null() {
                let mut bar = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                let horizontal = GetWindowRect(taskbar, &mut bar) != 0
                    && bar.right - bar.left > bar.bottom - bar.top;
                if horizontal
                    && IsWindowVisible(taskbar) != 0
                    && bar.left < display.0 + display.2
                    && bar.right > display.0
                    && bar.top < display.1 + display.3
                    && bar.bottom > display.1
                {
                    let mut shell_pid = 0u32;
                    GetWindowThreadProcessId(taskbar, &mut shell_pid);
                    let mut search = Search {
                        shell_pid,
                        own_pid: std::process::id(),
                        band_top: band.0,
                        band_bottom: band.1,
                        out: Vec::new(),
                    };
                    EnumChildWindows(taskbar, Some(visit), (&mut search as *mut Search) as LPARAM);
                    out.extend(search.out);
                }
                taskbar = FindWindowExW(
                    std::ptr::null_mut(),
                    taskbar,
                    class.as_ptr(),
                    std::ptr::null(),
                );
            }
        }
    }
    out
}

#[cfg(not(windows))]
pub fn foreign_taskbar_intervals(
    _display: (i32, i32, i32, i32),
    _band: (i32, i32),
) -> Vec<(i32, i32)> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn visible_on(_display: Option<(i32, i32, i32, i32)>) -> bool {
    true
}

#[cfg(not(windows))]
pub fn debug_probe() {
    println!("Windows only");
}

#[cfg(not(windows))]
pub fn region_is_dark(_x: i32, _y: i32, _w: i32, _h: i32) -> Option<bool> {
    None
}

#[cfg(not(windows))]
pub fn find_own_window(_title: &str) -> Option<isize> {
    None
}

#[cfg(not(windows))]
pub fn raise_topmost(_hwnd: isize) -> bool {
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn helpers_do_not_panic() {
        let _ = super::visible_on(None);
        let _ = super::region_is_dark(0, 0, 0, 0);
    }
}

/// Debug helper for `--probe`: prints what the visibility check sees.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn debug_probe() {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClassNameW, GetWindowRect, IsWindowVisible, WindowFromPoint,
    };
    let class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
    // SAFETY: valid class string and output structs.
    unsafe {
        let tray = FindWindowW(class.as_ptr(), std::ptr::null());
        println!("tray hwnd={tray:?} visible={}", IsWindowVisible(tray));
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(tray, &mut r);
        println!(
            "tray rect={},{},{},{} center=({},{})",
            r.left,
            r.top,
            r.right,
            r.bottom,
            (r.left + r.right) / 2,
            (r.top + r.bottom) / 2
        );
        let p = POINT {
            x: (r.left + r.right) / 2,
            y: (r.top + r.bottom) / 2,
        };
        let hit = WindowFromPoint(p);
        let mut cls = [0u16; 128];
        let n = GetClassNameW(hit, cls.as_mut_ptr(), 128);
        let name = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        println!("hit={hit:?} class={name:?}");
        println!(
            "visible_on(Some(0,0,1920,1080))={}",
            visible_on(Some((0, 0, 1920, 1080)))
        );
        println!("visible_on(None)={}", visible_on(None));
    }
}
