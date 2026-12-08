// Not verified on a Windows machine yet: this file is only type-checked by
// cross-compiling from macOS.

use std::io;
use std::process::Command;
use std::time::Duration;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, POINT};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::System::SystemInformation::{GetTickCount, GetTickCount64};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, SendInput, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO,
    MOUSEEVENTF_MOVE, MOUSEINPUT, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

use super::{NUDGE_PATH, NUDGE_STEP_DELAY};
use crate::Point;

/// Milliseconds since boot, including time spent asleep.
pub fn monotonic_now() -> Duration {
    // SAFETY: no arguments.
    Duration::from_millis(unsafe { GetTickCount64() })
}

pub fn idle_time() -> Duration {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is a valid, correctly sized LASTINPUTINFO.
    let (ok, now) = unsafe { (GetLastInputInfo(&mut info), GetTickCount()) };
    if ok == 0 {
        return Duration::ZERO;
    }
    // Both values are 32-bit tick counts that wrap around together.
    Duration::from_millis(u64::from(now.wrapping_sub(info.dwTime)))
}

pub fn cursor_position() -> Option<Point> {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: `point` is a valid POINT to write into.
    let ok = unsafe { GetCursorPos(&mut point) };
    (ok != 0).then_some(Point {
        x: point.x,
        y: point.y,
    })
}

pub fn mouse_button_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .iter()
        // SAFETY: plain value argument. The sign bit is set while the key is
        // held.
        .any(|&key| unsafe { GetAsyncKeyState(i32::from(key)) } < 0)
}

/// Windows needs no permission to send input.
pub fn can_synthesize_input() -> bool {
    true
}

pub fn request_input_permission() {}

pub fn open_input_permission_settings() -> io::Result<()> {
    Ok(())
}

fn send_relative_move(dx: i32, dy: i32) -> bool {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    // SAFETY: one valid INPUT is passed along with its exact size.
    let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
    sent == 1
}

/// Moves the cursor a few pixels and back by sending real mouse-move input.
/// Returns where the cursor was left, or `None` if nothing could be sent.
pub fn nudge_mouse() -> Option<Point> {
    let origin = cursor_position()?;
    let mut previous = (0, 0);
    for (index, &(dx, dy)) in NUDGE_PATH.iter().enumerate() {
        if index > 0 {
            std::thread::sleep(NUDGE_STEP_DELAY);
        }
        if !send_relative_move(dx - previous.0, dy - previous.1) {
            return None;
        }
        previous = (dx, dy);
    }
    std::thread::sleep(NUDGE_STEP_DELAY);
    // Relative moves can be scaled by pointer settings, so put the cursor
    // back exactly. This call does not count as input.
    // SAFETY: plain value arguments.
    unsafe {
        SetCursorPos(origin.x, origin.y);
    }
    cursor_position()
}

/// Shuts Windows down immediately. Apps get the usual chance to block it.
pub fn shut_down() -> io::Result<()> {
    let status = Command::new("shutdown").args(["/s", "/t", "0"]).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("shutdown exited with {status}")))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The taskbar does not recolor icons, so the app has to pick one that
/// contrasts with it. Returns true when the taskbar is dark.
pub fn tray_wants_light_icon() -> bool {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("SystemUsesLightTheme");
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: both strings are null-terminated, and `data`/`size` describe a
    // valid 4-byte buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    // Windows defaults to a dark taskbar when the value is missing.
    status != ERROR_SUCCESS || data == 0
}
