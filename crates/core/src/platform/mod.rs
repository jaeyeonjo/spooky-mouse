//! Everything that touches the OS. Each supported OS provides the same set of
//! functions; the rest of the code calls them through this module only.
//!
//! - `monotonic_now()`: a clock that never goes backwards and keeps counting
//!   while the machine is asleep, unlike `std::time::Instant` on macOS.
//! - `idle_time()`: time since the last input event the OS has seen.
//! - `cursor_position()`: where the cursor is now.
//! - `mouse_button_down()`: whether any mouse button is held.
//! - `can_synthesize_input()`: whether the OS lets us post input events.
//! - `request_input_permission()`: asks the OS to prompt for that permission.
//! - `open_input_permission_settings()`: opens the matching settings page.
//! - `nudge_mouse()`: moves the cursor a few pixels and back. Synthesizes
//!   real input.
//! - `shut_down()`: shuts the computer down. Irreversible; callers must run
//!   the cancellable countdown first.
//! - `tray_wants_light_icon()`: whether the tray background is dark.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
compile_error!("Spooky Mouse supports macOS and Windows only.");

/// Offsets from the starting position, in pixels, visited by one nudge. The
/// last entry brings the cursor back to where it started.
const NUDGE_PATH: [(i32, i32); 4] = [(3, 0), (3, 3), (0, 3), (0, 0)];

/// Pause between the steps of a nudge.
const NUDGE_STEP_DELAY: std::time::Duration = std::time::Duration::from_millis(30);

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads from the real OS. Nothing is synthesized.
    #[test]
    fn reads_idle_time_and_cursor_from_the_os() {
        let idle = idle_time();
        let cursor = cursor_position();
        println!(
            "idle: {idle:?}, cursor: {cursor:?}, button down: {}",
            mouse_button_down()
        );
        assert!(idle < std::time::Duration::from_secs(60 * 60 * 24 * 365));
        assert!(cursor.is_some());
    }
}
