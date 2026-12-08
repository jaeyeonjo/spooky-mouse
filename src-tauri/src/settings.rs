//! Settings that survive a restart, stored as JSON in the app config folder.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Every idle time the app accepts, in seconds, from 5 seconds to 1 hour.
/// The settings slider moves through these stops; they are closer together
/// at the short end, where a few seconds make a difference.
pub const IDLE_STOPS: [u64; 19] = [
    5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240, 300, 420, 600, 900, 1200, 1800, 2700, 3600,
];

/// Idle times offered directly in the tray menu, in seconds. Each is one of
/// `IDLE_STOPS`.
pub const IDLE_MENU_CHOICES: [u64; 5] = [30, 60, 120, 300, 600];

const DEFAULT_IDLE_SECS: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub idle_secs: u64,
    /// Show a see-through ghost in the middle of the screen while the mouse
    /// is being moved. Off by default: it also shows in screen shares.
    pub show_ghost: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            idle_secs: DEFAULT_IDLE_SECS,
            show_ghost: false,
        }
    }
}

impl Settings {
    pub fn idle_threshold(&self) -> Duration {
        Duration::from_secs(self.idle_secs)
    }

    /// Reads the settings file. A missing or unreadable file gives the
    /// defaults, and an idle time the app does not offer is replaced.
    pub fn load(path: &PathBuf) -> Self {
        let mut settings: Settings = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        if !is_idle_stop(settings.idle_secs) {
            settings.idle_secs = DEFAULT_IDLE_SECS;
        }
        settings
    }

    pub fn save(&self, path: &PathBuf) {
        let result = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default()));
        if let Err(error) = result {
            eprintln!("spooky-mouse: could not save settings: {error}");
        }
    }
}

pub fn is_idle_stop(secs: u64) -> bool {
    IDLE_STOPS.contains(&secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_stops_run_from_5_seconds_to_1_hour_in_order() {
        assert_eq!(IDLE_STOPS.first(), Some(&5));
        assert_eq!(IDLE_STOPS.last(), Some(&3600));
        assert!(IDLE_STOPS.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn menu_choices_and_default_are_stops() {
        assert!(IDLE_MENU_CHOICES.iter().all(|secs| is_idle_stop(*secs)));
        assert!(is_idle_stop(DEFAULT_IDLE_SECS));
    }
}
