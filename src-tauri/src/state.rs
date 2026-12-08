//! The app's state and the snapshot of it that the tray shows.

use std::time::Duration;

use spooky_core::engine::{Action, Engine, Phase, Sample};
use spooky_core::platform;
use spooky_core::shutdown::{ShutdownState, ShutdownTimer};
use spooky_core::Point;

use crate::settings::Settings;

/// Number of frames in the jiggling animation.
pub const WAVE_FRAMES: usize = 6;

/// How long a notice stays in the status line.
const NOTICE_DURATION: Duration = Duration::from_secs(60);

/// A running "turn off after" limit.
#[derive(Debug, Clone, Copy)]
struct AutoOff {
    /// The menu choice that started it, in seconds.
    choice_secs: u64,
    deadline: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Off,
    On,
    Wave(usize),
}

/// Everything the tray displays. The tray is redrawn only when this changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub icon: IconKind,
    pub light_icon: bool,
    pub status: String,
    pub enabled: bool,
    pub idle_secs: u64,
    pub auto_off_title: String,
    /// The selected "turn off after" choice in seconds; 0 means never.
    pub auto_off_choice: u64,
    pub shutdown_title: String,
    pub shutdown_pending: bool,
    pub needs_permission: bool,
    /// The "show ghost" menu mark.
    pub show_ghost: bool,
    /// Whether the ghost overlay should be on screen right now.
    pub ghost_visible: bool,
}

pub struct Model {
    engine: Engine,
    settings: Settings,
    auto_off: Option<AutoOff>,
    pub shutdown: ShutdownTimer,
    /// Whether the OS currently lets us post input events.
    pub can_synthesize: bool,
    pub light_tray_icon: bool,
    notice: Option<(String, Duration)>,
    frame: usize,
}

impl Model {
    pub fn new(settings: Settings) -> Self {
        Self {
            engine: Engine::new(settings.enabled, settings.idle_threshold()),
            settings,
            auto_off: None,
            shutdown: ShutdownTimer::new(),
            can_synthesize: false,
            light_tray_icon: false,
            notice: None,
            frame: 0,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.settings.enabled = enabled;
        self.engine.set_enabled(enabled);
        self.auto_off = None;
    }

    pub fn toggle_enabled(&mut self) {
        self.set_enabled(!self.settings.enabled);
    }

    pub fn toggle_show_ghost(&mut self) {
        self.settings.show_ghost = !self.settings.show_ghost;
    }

    pub fn set_idle_secs(&mut self, idle_secs: u64) {
        self.settings.idle_secs = idle_secs;
        self.engine
            .set_idle_threshold(self.settings.idle_threshold());
    }

    /// Starts a "turn off after" limit, switching the app on if needed.
    /// `choice_secs` of 0 removes the limit.
    pub fn set_auto_off(&mut self, now: Duration, choice_secs: u64) {
        if choice_secs == 0 {
            self.auto_off = None;
            return;
        }
        if !self.settings.enabled {
            self.set_enabled(true);
        }
        self.auto_off = Some(AutoOff {
            choice_secs,
            deadline: now + Duration::from_secs(choice_secs),
        });
    }

    /// Switches the app off if the "turn off after" limit has run out.
    /// Returns true if it did.
    pub fn expire_auto_off(&mut self, now: Duration) -> bool {
        match self.auto_off {
            Some(auto_off) if now >= auto_off.deadline => {
                self.set_enabled(false);
                true
            }
            _ => false,
        }
    }

    pub fn set_notice(&mut self, now: Duration, text: impl Into<String>) {
        self.notice = Some((text.into(), now + NOTICE_DURATION));
    }

    /// Looks at the machine and decides whether to jiggle now. Returns the
    /// cursor position at that moment if a jiggle is due.
    pub fn poll_engine(&mut self, now: Duration) -> Option<Point> {
        if !self.engine.enabled() {
            return None;
        }
        if !self.can_synthesize {
            // Without permission nothing we post would arrive, so do not
            // pretend to be jiggling.
            if self.engine.phase() == Phase::Jiggling {
                self.engine.set_enabled(true);
            }
            return None;
        }
        let cursor = platform::cursor_position()?;
        let sample = Sample {
            now,
            idle: platform::idle_time(),
            cursor,
            button_down: platform::mouse_button_down(),
        };
        match self.engine.tick(sample) {
            Action::Jiggle => Some(cursor),
            Action::Nothing => None,
        }
    }

    pub fn jiggled(&mut self, now: Duration, cursor: Point) {
        self.engine.jiggled(now, cursor);
    }

    /// Moves the animation on by one frame.
    pub fn advance_frame(&mut self) {
        self.frame = (self.frame + 1) % WAVE_FRAMES;
    }

    pub fn view(&mut self, now: Duration) -> View {
        if matches!(self.notice, Some((_, until)) if now >= until) {
            self.notice = None;
        }
        let needs_permission = self.settings.enabled && !self.can_synthesize;
        let phase = self.engine.phase();

        let icon = match phase {
            Phase::Jiggling => IconKind::Wave(self.frame),
            Phase::Waiting if !needs_permission => IconKind::On,
            _ => IconKind::Off,
        };
        let status = if let Some((text, _)) = &self.notice {
            text.clone()
        } else if needs_permission {
            "Needs Accessibility permission".to_string()
        } else {
            match phase {
                Phase::Off => "Off".to_string(),
                Phase::Waiting => format!(
                    "On: moves after {} without input",
                    duration_label(self.settings.idle_secs)
                ),
                Phase::Jiggling => "On: moving the mouse".to_string(),
            }
        };
        let auto_off_title = match self.auto_off {
            Some(auto_off) => format!(
                "Turns off in {}",
                clock_label(auto_off.deadline.saturating_sub(now))
            ),
            None => "Turn off after".to_string(),
        };
        let shutdown_state = self.shutdown.state(now);
        let shutdown_title = match shutdown_state {
            ShutdownState::Idle => "Shut down computer".to_string(),
            ShutdownState::Armed { remaining } | ShutdownState::Countdown { remaining } => {
                format!("Shuts down in {}", clock_label(remaining))
            }
        };

        View {
            icon,
            light_icon: self.light_tray_icon,
            status,
            enabled: self.settings.enabled,
            idle_secs: self.settings.idle_secs,
            auto_off_title,
            auto_off_choice: self.auto_off.map_or(0, |auto_off| auto_off.choice_secs),
            shutdown_title,
            shutdown_pending: shutdown_state != ShutdownState::Idle,
            needs_permission,
            show_ghost: self.settings.show_ghost,
            ghost_visible: self.settings.show_ghost && phase == Phase::Jiggling,
        }
    }
}

/// "30 seconds", "2 minutes", "1 hour".
pub fn duration_label(secs: u64) -> String {
    let (count, unit) = if secs.is_multiple_of(3600) {
        (secs / 3600, "hour")
    } else if secs.is_multiple_of(60) {
        (secs / 60, "minute")
    } else {
        (secs, "second")
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural}")
}

/// A remaining time as "1:05:09" or "5:09", rounded up to the next second so
/// that it reads 0:00 only when the time is really up.
pub fn clock_label(remaining: Duration) -> String {
    let total = whole_seconds_left(remaining);
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn whole_seconds_left(remaining: Duration) -> u64 {
    remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_labels() {
        assert_eq!(duration_label(30), "30 seconds");
        assert_eq!(duration_label(60), "1 minute");
        assert_eq!(duration_label(600), "10 minutes");
        assert_eq!(duration_label(3600), "1 hour");
        assert_eq!(duration_label(28800), "8 hours");
    }

    #[test]
    fn clock_labels_round_up() {
        assert_eq!(clock_label(Duration::ZERO), "0:00");
        assert_eq!(clock_label(Duration::from_millis(200)), "0:01");
        assert_eq!(clock_label(Duration::from_secs(309)), "5:09");
        assert_eq!(clock_label(Duration::from_millis(3_908_500)), "1:05:09");
    }

    #[test]
    fn auto_off_switches_off_at_the_deadline() {
        let mut model = Model::new(Settings {
            enabled: false,
            idle_secs: 120,
            show_ghost: false,
        });
        model.set_auto_off(Duration::from_secs(10), 1800);
        assert!(model.settings().enabled, "choosing a limit switches it on");
        assert!(!model.expire_auto_off(Duration::from_secs(1809)));
        assert!(model.expire_auto_off(Duration::from_secs(1810)));
        assert!(!model.settings().enabled);
        assert!(!model.expire_auto_off(Duration::from_secs(5000)));
    }

    #[test]
    fn switching_off_by_hand_clears_the_limit() {
        let mut model = Model::new(Settings::default());
        model.set_auto_off(Duration::ZERO, 1800);
        model.toggle_enabled();
        model.toggle_enabled();
        assert!(!model.expire_auto_off(Duration::from_secs(1800)));
        assert!(model.settings().enabled);
    }
}
