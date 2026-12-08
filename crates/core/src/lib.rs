//! Core of Spooky Mouse: the jiggle and shutdown-timer logic, plus the thin
//! OS layer they rely on. Nothing here depends on the UI.

pub mod engine;
pub mod platform;
pub mod shutdown;

/// A cursor position in the OS's global screen coordinates.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
