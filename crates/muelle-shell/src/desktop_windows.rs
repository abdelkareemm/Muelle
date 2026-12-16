//! Optional window placement using public Win32 APIs. No hooks or workers.
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, IsWindow, IsZoomed, SW_MAXIMIZE, SW_RESTORE,
        SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    Maximize,
    Restore,
}

/// Physical work-area placement, including monitors left/above the primary.
/// Gaps are bounded so even tiny work areas retain a usable rectangle.
pub fn rectangle(work: RECT, current: RECT, placement: Placement, gap: u32) -> RECT {
    let width = (work.right - work.left).max(1);
    let height = (work.bottom - work.top).max(1);
    let gap = (gap.min(128) as i32).min((width.min(height) - 1) / 4);
    let mut out = work;
    match placement {
        Placement::Left | Placement::TopLeft | Placement::BottomLeft => {
            out.right = work.left + width / 2
        }
        Placement::Right | Placement::TopRight | Placement::BottomRight => {
            out.left = work.left + width / 2
        }
        _ => {}
    }
    match placement {
        Placement::Top | Placement::TopLeft | Placement::TopRight => {
            out.bottom = work.top + height / 2
        }
        Placement::Bottom | Placement::BottomLeft | Placement::BottomRight => {
            out.top = work.top + height / 2
        }
        _ => {}
    }
    if placement == Placement::Center {
        let w = (current.right - current.left).clamp(1, width);
        let h = (current.bottom - current.top).clamp(1, height);
        out.left = work.left + (width - w) / 2;
        out.top = work.top + (height - h) / 2;
        out.right = out.left + w;
        out.bottom = out.top + h;
        return out;
    }
    out.left += gap;
    out.top += gap;
    out.right = (out.right - gap).max(out.left + 1);
    out.bottom = (out.bottom - gap).max(out.top + 1);
    out
}

/// Moves the current foreground window. Returns API failure to the caller;
/// elevated or application-constrained windows may reject placement.
pub fn foreground(placement: Placement, gap: u32) -> windows::core::Result<()> {
    // SAFETY: Windows supplies the foreground handle.
    place(unsafe { GetForegroundWindow() }, placement, gap)
}

/// Places a captured application window so menu activation cannot change the target.
pub fn place(
    window: windows::Win32::Foundation::HWND,
    placement: Placement,
    gap: u32,
) -> windows::core::Result<()> {
    // SAFETY: Handles and rectangles come from Windows; no borrowed pointers escape.
    unsafe {
        if window.0.is_null() || !IsWindow(Some(window)).as_bool() {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80070006u32 as i32,
            )));
        }
        if placement == Placement::Maximize {
            let _ = ShowWindow(window, SW_MAXIMIZE);
            return Ok(());
        }
        if placement == Placement::Restore {
            let _ = ShowWindow(window, SW_RESTORE);
            return Ok(());
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err(windows::core::Error::from_thread());
        }
        if IsZoomed(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let mut current = RECT::default();
        GetWindowRect(window, &mut current)?;
        let target = rectangle(info.rcWork, current, placement, gap);
        SetWindowPos(
            window,
            None,
            target.left,
            target.top,
            target.right - target.left,
            target.bottom - target.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_monitor_coordinates_and_gap() {
        let work = RECT {
            left: -1920,
            top: -1080,
            right: 0,
            bottom: 0,
        };
        let result = rectangle(work, work, Placement::BottomRight, 10);
        assert_eq!(
            (result.left, result.top, result.right, result.bottom),
            (-950, -530, -10, -10)
        );
    }
    #[test]
    fn oversized_center_is_clamped() {
        let work = RECT {
            left: -100,
            top: 0,
            right: 100,
            bottom: 100,
        };
        let current = RECT {
            left: 0,
            top: 0,
            right: 400,
            bottom: 300,
        };
        let result = rectangle(work, current, Placement::Center, 128);
        assert_eq!(
            (result.left, result.top, result.right, result.bottom),
            (-100, 0, 100, 100)
        );
    }
}
