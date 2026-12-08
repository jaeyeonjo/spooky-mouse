use std::ffi::c_void;
use std::io;
use std::process::Command;
use std::time::Duration;

use super::{NUDGE_PATH, NUDGE_STEP_DELAY};
use crate::Point;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

type CGEventRef = *mut c_void;

const COMBINED_SESSION_STATE: i32 = 0; // kCGEventSourceStateCombinedSessionState
const ANY_INPUT_EVENT_TYPE: u32 = !0; // kCGAnyInputEventType
const EVENT_MOUSE_MOVED: u32 = 5; // kCGEventMouseMoved
const HID_EVENT_TAP: u32 = 0; // kCGHIDEventTap
const MOUSE_BUTTONS: [u32; 3] = [0, 1, 2]; // left, right, center

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    fn CGEventCreate(source: *const c_void) -> CGEventRef;
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        position: CGPoint,
        button: u32,
    ) -> CGEventRef;
    fn CGEventPost(tap: u32, event: CGEventRef);
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

/// On macOS this clock includes time spent asleep.
const CLOCK_MONOTONIC: i32 = 6;

extern "C" {
    fn clock_gettime(clock_id: i32, time: *mut Timespec) -> i32;
}

pub fn monotonic_now() -> Duration {
    let mut time = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid timespec to write into.
    let status = unsafe { clock_gettime(CLOCK_MONOTONIC, &mut time) };
    if status != 0 {
        return Duration::ZERO;
    }
    Duration::new(
        time.tv_sec.max(0) as u64,
        time.tv_nsec.clamp(0, 999_999_999) as u32,
    )
}

pub fn idle_time() -> Duration {
    // SAFETY: plain value arguments, no pointers involved.
    let seconds = unsafe {
        CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT_EVENT_TYPE)
    };
    Duration::try_from_secs_f64(seconds).unwrap_or(Duration::ZERO)
}

fn cursor_location() -> Option<CGPoint> {
    // SAFETY: a null source is documented to be valid; the event is released
    // before returning.
    unsafe {
        let event = CGEventCreate(std::ptr::null());
        if event.is_null() {
            return None;
        }
        let location = CGEventGetLocation(event);
        CFRelease(event);
        Some(location)
    }
}

pub fn cursor_position() -> Option<Point> {
    cursor_location().map(|location| Point {
        x: location.x.round() as i32,
        y: location.y.round() as i32,
    })
}

pub fn mouse_button_down() -> bool {
    MOUSE_BUTTONS
        .iter()
        // SAFETY: plain value arguments, no pointers involved.
        .any(|&button| unsafe { CGEventSourceButtonState(COMBINED_SESSION_STATE, button) })
}

/// macOS drops posted events unless the app has been allowed under
/// System Settings > Privacy & Security > Accessibility.
pub fn can_synthesize_input() -> bool {
    // SAFETY: no arguments.
    unsafe { CGPreflightPostEventAccess() }
}

/// Makes macOS show its permission prompt. The system only shows it once per
/// app; afterwards the user has to use the settings page.
pub fn request_input_permission() {
    // SAFETY: no arguments.
    unsafe {
        CGRequestPostEventAccess();
    }
}

pub fn open_input_permission_settings() -> io::Result<()> {
    Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .status()
        .map(|_| ())
}

fn post_mouse_move(position: CGPoint) -> bool {
    // SAFETY: a null source is documented to be valid; the event is released
    // after posting.
    unsafe {
        let event = CGEventCreateMouseEvent(std::ptr::null(), EVENT_MOUSE_MOVED, position, 0);
        if event.is_null() {
            return false;
        }
        CGEventPost(HID_EVENT_TAP, event);
        CFRelease(event);
        true
    }
}

/// Moves the cursor a few pixels and back by posting real mouse-move events.
/// Returns where the cursor was left, or `None` if nothing could be posted.
pub fn nudge_mouse() -> Option<Point> {
    let origin = cursor_location()?;
    let mut expected = origin;
    for (index, (dx, dy)) in NUDGE_PATH.iter().enumerate() {
        if index > 0 {
            std::thread::sleep(NUDGE_STEP_DELAY);
            // If the cursor is not where the last step put it, the user has
            // taken the mouse: leave it alone rather than pull it back.
            let current = cursor_location()?;
            if current.x.round() != expected.x.round() || current.y.round() != expected.y.round() {
                return cursor_position();
            }
        }
        let target = CGPoint {
            x: origin.x + f64::from(*dx),
            y: origin.y + f64::from(*dy),
        };
        if !post_mouse_move(target) {
            return None;
        }
        expected = target;
    }
    // Posted events are applied asynchronously; give the last one a moment
    // so the position read back is the final one.
    std::thread::sleep(NUDGE_STEP_DELAY);
    cursor_position()
}

/// Asks macOS to shut down, the same request the Apple menu sends. Apps with
/// unsaved changes can still hold it up. The first use may show a prompt
/// asking to let this app control System Events.
pub fn shut_down() -> io::Result<()> {
    let status = Command::new("osascript")
        .args(["-e", "tell application \"System Events\" to shut down"])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("osascript exited with {status}")))
    }
}

/// The menu bar recolors template images by itself, so no choice is needed.
pub fn tray_wants_light_icon() -> bool {
    false
}
