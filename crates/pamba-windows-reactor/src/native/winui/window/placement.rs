use super::*;

fn invalid_bounds() -> windows_core::Error {
    windows_core::Error::new(
        HRESULT(0x80070057_u32 as i32),
        "window placement bounds overflow",
    )
}

pub(in crate::native::winui) fn translate_rect(
    rect: native::RECT,
    x: i32,
    y: i32,
) -> windows_core::Result<native::RECT> {
    Ok(native::RECT {
        left: rect.left.checked_add(x).ok_or_else(invalid_bounds)?,
        top: rect.top.checked_add(y).ok_or_else(invalid_bounds)?,
        right: rect.right.checked_add(x).ok_or_else(invalid_bounds)?,
        bottom: rect.bottom.checked_add(y).ok_or_else(invalid_bounds)?,
    })
}

fn monitor_info(monitor: native::HMONITOR) -> windows_core::Result<native::MONITORINFO> {
    let mut info = native::MONITORINFO {
        cbSize: size_of::<native::MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { native::GetMonitorInfoW(monitor, &mut info).ok()? };
    Ok(info)
}

/// Pamba's addition: `rect`, a window's place kept from an earlier run, where she can take hold
/// of the window by its title bar in `work`, the part of the screen programs stand in. Where too
/// little of its top edge stands there, as when the screen has become smaller or another
/// has gone, it is brought whole into `work`, and made no larger than that is. Windows brings
/// back only a window of which nothing is left in sight.
fn reachable(rect: native::RECT, work: native::RECT) -> native::RECT {
    /// How much of the title bar is enough to take hold of, across and down, in pixels.
    const HOLD: (i32, i32) = (150, 40);
    let across = rect
        .right
        .min(work.right)
        .saturating_sub(rect.left.max(work.left));
    let width = rect.right.saturating_sub(rect.left);
    let height = rect.bottom.saturating_sub(rect.top);
    if across >= HOLD.0.min(width)
        && rect.top > work.top.saturating_sub(HOLD.1 / 2)
        && rect.top <= work.bottom.saturating_sub(HOLD.1)
    {
        return rect;
    }
    let width = width.min(work.right.saturating_sub(work.left));
    let height = height.min(work.bottom.saturating_sub(work.top));
    let left = rect
        .left
        .min(work.right.saturating_sub(width))
        .max(work.left);
    let top = rect
        .top
        .min(work.bottom.saturating_sub(height))
        .max(work.top);
    native::RECT {
        left,
        top,
        right: left.saturating_add(width),
        bottom: top.saturating_add(height),
    }
}

fn workspace_offset(
    hwnd: native::HWND,
    monitor: native::HMONITOR,
) -> windows_core::Result<(i32, i32)> {
    if unsafe { native::GetWindowLongW(hwnd, native::GWL_EXSTYLE) } & native::WS_EX_TOOLWINDOW != 0
    {
        return Ok((0, 0));
    }
    let info = monitor_info(monitor)?;
    Ok((
        info.rcWork
            .left
            .checked_sub(info.rcMonitor.left)
            .ok_or_else(invalid_bounds)?,
        info.rcWork
            .top
            .checked_sub(info.rcMonitor.top)
            .ok_or_else(invalid_bounds)?,
    ))
}

fn native_placement(hwnd: native::HWND) -> windows_core::Result<native::WINDOWPLACEMENT> {
    let mut placement = native::WINDOWPLACEMENT {
        length: size_of::<native::WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { native::GetWindowPlacement(hwnd, &mut placement).ok()? };
    Ok(placement)
}

pub(super) fn read_placement(hwnd: native::HWND) -> windows_core::Result<Option<WindowPlacement>> {
    let _coordinates = PhysicalCoordinates::enter()?;
    let placement = native_placement(hwnd)?;
    if placement.showCmd == native::SW_SHOWMINIMIZED as u32 {
        return Ok(None);
    }
    let monitor =
        unsafe { native::MonitorFromWindow(hwnd, native::MONITOR_DEFAULTTONEAREST as u32) };
    let (x, y) = workspace_offset(hwnd, monitor)?;
    let rect = translate_rect(placement.rcNormalPosition, x, y)?;
    Ok(Some(WindowPlacement {
        x: rect.left,
        y: rect.top,
        width: rect
            .right
            .checked_sub(rect.left)
            .ok_or_else(invalid_bounds)?,
        height: rect
            .bottom
            .checked_sub(rect.top)
            .ok_or_else(invalid_bounds)?,
        maximized: placement.showCmd == native::SW_SHOWMAXIMIZED as u32,
    }))
}

pub(super) fn restore_hidden(
    hwnd: native::HWND,
    placement: WindowPlacement,
) -> windows_core::Result<()> {
    let _coordinates = PhysicalCoordinates::enter()?;
    let rect = native::RECT {
        left: placement.x,
        top: placement.y,
        right: placement
            .x
            .checked_add(placement.width)
            .ok_or_else(invalid_bounds)?,
        bottom: placement
            .y
            .checked_add(placement.height)
            .ok_or_else(invalid_bounds)?,
    };
    let monitor =
        unsafe { native::MonitorFromRect(&rect, native::MONITOR_DEFAULTTONEAREST as u32) };
    let rect = reachable(rect, monitor_info(monitor)?.rcWork);
    let (x, y) = workspace_offset(hwnd, monitor)?;
    let mut native = native_placement(hwnd)?;
    native.rcNormalPosition = translate_rect(
        rect,
        x.checked_neg().ok_or_else(invalid_bounds)?,
        y.checked_neg().ok_or_else(invalid_bounds)?,
    )?;
    native.showCmd = native::SW_HIDE as u32;
    unsafe { native::SetWindowPlacement(hwnd, &native).ok() }
}

pub(super) fn position_hidden(
    hwnd: native::HWND,
    position: ScreenPoint,
) -> windows_core::Result<()> {
    let _coordinates = PhysicalCoordinates::enter()?;
    unsafe {
        native::SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            position.x,
            position.y,
            0,
            0,
            (native::SWP_NOSIZE | native::SWP_NOACTIVATE | native::SWP_NOZORDER) as u32,
        )
        .ok()
    }
}

pub(super) fn show_maximized(hwnd: native::HWND) -> windows_core::Result<()> {
    let _coordinates = PhysicalCoordinates::enter()?;
    let mut placement = native_placement(hwnd)?;
    placement.showCmd = native::SW_SHOWMAXIMIZED as u32;
    unsafe { native::SetWindowPlacement(hwnd, &placement).ok() }
}

#[cfg(test)]
mod tests {
    use super::{native::RECT, reachable};

    const WORK: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };

    fn stands(left: i32, top: i32, width: i32, height: i32) -> (i32, i32, i32, i32) {
        let rect = RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let now = reachable(rect, WORK);
        (
            now.left,
            now.top,
            now.right - now.left,
            now.bottom - now.top,
        )
    }

    #[test]
    fn a_window_she_can_take_hold_of_stands_where_she_left_it() {
        for kept in [
            (300, 200, 900, 600),
            (-8, 0, 1936, 1048),
            (1700, 900, 900, 600),
            (-700, 200, 900, 600),
            (100, 100, 6000, 5000),
        ] {
            assert_eq!(stands(kept.0, kept.1, kept.2, kept.3), kept);
        }
    }

    #[test]
    fn a_window_whose_title_bar_is_out_of_reach_is_brought_whole_into_the_screen() {
        assert_eq!(stands(1910, 200, 900, 600), (1020, 200, 900, 600));
        assert_eq!(stands(-880, 200, 900, 600), (0, 200, 900, 600));
        assert_eq!(stands(300, 1020, 900, 600), (300, 432, 900, 600));
        assert_eq!(stands(300, -590, 900, 600), (300, 0, 900, 600));
        assert_eq!(stands(1915, 1030, 2560, 1400), (0, 0, 1920, 1032));
    }
}
