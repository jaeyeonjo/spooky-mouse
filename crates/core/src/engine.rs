//! Decides when to jiggle. Pure logic: every input comes in through
//! [`Sample`], so the state machine can be tested without touching the OS.

use std::time::Duration;

use crate::Point;

/// How often the mouse is nudged again while the machine stays idle.
const MAX_REPEAT_INTERVAL: Duration = Duration::from_secs(30);

/// Tolerance for comparing the OS idle clock against our own clock. The two are
/// read a few milliseconds apart and some systems round the idle time.
const IDLE_CLOCK_TOLERANCE: Duration = Duration::from_millis(300);

/// One observation of the machine, taken by the caller on every tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Monotonic time of this observation.
    pub now: Duration,
    /// Time since the last input event the OS has seen. Depending on the
    /// platform this may or may not include the events we synthesized.
    pub idle: Duration,
    pub cursor: Point,
    /// A mouse button is held down, e.g. the user is in the middle of a drag.
    pub button_down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Switched off.
    Off,
    /// Switched on, the user is active or not idle for long enough yet.
    Waiting,
    /// The idle threshold was reached and the mouse is being nudged
    /// periodically. Lasts until the user provides input.
    Jiggling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nothing,
    /// The caller should nudge the mouse now and then call
    /// [`Engine::jiggled`].
    Jiggle,
}

#[derive(Debug)]
pub struct Engine {
    enabled: bool,
    idle_threshold: Duration,
    phase: Phase,
    /// The last moment we know the user was not providing input: when the
    /// jiggling phase began, or when we last synthesized input ourselves.
    mark: Duration,
    /// Where the cursor should still be if the user has not touched it.
    expected_cursor: Point,
    last_jiggle: Option<Duration>,
}

impl Engine {
    pub fn new(enabled: bool, idle_threshold: Duration) -> Self {
        Self {
            enabled,
            idle_threshold,
            phase: if enabled { Phase::Waiting } else { Phase::Off },
            mark: Duration::ZERO,
            expected_cursor: Point::default(),
            last_jiggle: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn idle_threshold(&self) -> Duration {
        self.idle_threshold
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.phase = if enabled { Phase::Waiting } else { Phase::Off };
        self.last_jiggle = None;
    }

    pub fn set_idle_threshold(&mut self, idle_threshold: Duration) {
        self.idle_threshold = idle_threshold;
        if self.enabled {
            self.phase = Phase::Waiting;
            self.last_jiggle = None;
        }
    }

    fn repeat_interval(&self) -> Duration {
        self.idle_threshold.min(MAX_REPEAT_INTERVAL)
    }

    /// Feeds one observation in and returns what the caller should do.
    pub fn tick(&mut self, sample: Sample) -> Action {
        match self.phase {
            Phase::Off => Action::Nothing,
            Phase::Waiting => {
                // A held button means a drag is in progress, however long
                // the idle clock says the user has been away.
                if sample.idle < self.idle_threshold || sample.button_down {
                    return Action::Nothing;
                }
                self.phase = Phase::Jiggling;
                self.mark = sample.now;
                self.expected_cursor = sample.cursor;
                self.last_jiggle = None;
                Action::Jiggle
            }
            Phase::Jiggling => {
                if self.user_returned(sample) {
                    self.phase = Phase::Waiting;
                    self.last_jiggle = None;
                    return Action::Nothing;
                }
                let due = match self.last_jiggle {
                    None => true,
                    Some(last) => sample.now.saturating_sub(last) >= self.repeat_interval(),
                };
                if due {
                    Action::Jiggle
                } else {
                    Action::Nothing
                }
            }
        }
    }

    /// Records that the caller finished nudging the mouse at `now`, leaving
    /// the cursor at `cursor`.
    pub fn jiggled(&mut self, now: Duration, cursor: Point) {
        self.mark = now;
        self.expected_cursor = cursor;
        self.last_jiggle = Some(now);
    }

    /// True if the user provided input since `mark`.
    ///
    /// Our own synthesized events can reset the OS idle clock, so "idle is
    /// small" alone proves nothing. Instead: without user input the idle time
    /// is at least the time elapsed since `mark`; anything shorter means an
    /// event arrived that we did not send. A moved cursor is checked as well,
    /// which also covers input that lands right after our own.
    fn user_returned(&self, sample: Sample) -> bool {
        if sample.button_down || sample.cursor != self.expected_cursor {
            return true;
        }
        let since_mark = sample.now.saturating_sub(self.mark);
        sample.idle + IDLE_CLOCK_TOLERANCE < since_mark
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: Duration = Duration::from_secs(60);
    const HOME: Point = Point { x: 500, y: 400 };

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn sample(now: u64, idle: u64) -> Sample {
        Sample {
            now: secs(now),
            idle: secs(idle),
            cursor: HOME,
            button_down: false,
        }
    }

    /// Runs the engine into the jiggling phase with one completed jiggle at
    /// t = 100 s.
    fn jiggling_engine() -> Engine {
        let mut engine = Engine::new(true, THRESHOLD);
        assert_eq!(engine.tick(sample(100, 60)), Action::Jiggle);
        engine.jiggled(secs(100), HOME);
        engine
    }

    #[test]
    fn stays_quiet_while_user_is_active() {
        let mut engine = Engine::new(true, THRESHOLD);
        assert_eq!(engine.tick(sample(10, 0)), Action::Nothing);
        assert_eq!(engine.tick(sample(40, 30)), Action::Nothing);
        assert_eq!(engine.tick(sample(69, 59)), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Waiting);
    }

    #[test]
    fn jiggles_once_idle_threshold_is_reached() {
        let mut engine = Engine::new(true, THRESHOLD);
        assert_eq!(engine.tick(sample(70, 60)), Action::Jiggle);
        assert_eq!(engine.phase(), Phase::Jiggling);
    }

    #[test]
    fn does_nothing_when_disabled() {
        let mut engine = Engine::new(false, THRESHOLD);
        assert_eq!(engine.tick(sample(1000, 900)), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Off);
    }

    #[test]
    fn repeats_at_the_repeat_interval_when_synthetic_input_resets_idle() {
        let mut engine = jiggling_engine();
        // The OS counted our event: idle restarts from the jiggle.
        assert_eq!(engine.tick(sample(110, 10)), Action::Nothing);
        assert_eq!(engine.tick(sample(129, 29)), Action::Nothing);
        assert_eq!(engine.tick(sample(130, 30)), Action::Jiggle);
        assert_eq!(engine.phase(), Phase::Jiggling);
    }

    #[test]
    fn repeats_when_synthetic_input_does_not_reset_idle() {
        let mut engine = jiggling_engine();
        // The OS ignored our event: idle keeps growing.
        assert_eq!(engine.tick(sample(110, 70)), Action::Nothing);
        assert_eq!(engine.tick(sample(130, 90)), Action::Jiggle);
        assert_eq!(engine.phase(), Phase::Jiggling);
    }

    #[test]
    fn repeat_interval_follows_a_short_threshold() {
        let mut engine = Engine::new(true, secs(10));
        assert_eq!(engine.tick(sample(50, 10)), Action::Jiggle);
        engine.jiggled(secs(50), HOME);
        assert_eq!(engine.tick(sample(59, 9)), Action::Nothing);
        assert_eq!(engine.tick(sample(60, 10)), Action::Jiggle);
    }

    #[test]
    fn stops_when_the_user_presses_a_key() {
        let mut engine = jiggling_engine();
        // 10 s after our jiggle the idle clock says 2 s: someone typed.
        assert_eq!(engine.tick(sample(110, 2)), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Waiting);
    }

    #[test]
    fn stops_when_the_user_moves_the_cursor() {
        let mut engine = jiggling_engine();
        let mut moved = sample(101, 1);
        moved.cursor = Point { x: 510, y: 400 };
        assert_eq!(engine.tick(moved), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Waiting);
    }

    #[test]
    fn stops_when_the_user_holds_a_button() {
        let mut engine = jiggling_engine();
        let mut pressed = sample(130, 30);
        pressed.button_down = true;
        assert_eq!(engine.tick(pressed), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Waiting);
    }

    #[test]
    fn does_not_jiggle_into_a_drag() {
        let mut engine = Engine::new(true, THRESHOLD);
        let mut dragging = sample(70, 60);
        dragging.button_down = true;
        assert_eq!(engine.tick(dragging), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Waiting);
    }

    #[test]
    fn waits_for_a_full_idle_period_after_the_user_returns() {
        let mut engine = jiggling_engine();
        assert_eq!(engine.tick(sample(110, 2)), Action::Nothing);
        assert_eq!(engine.tick(sample(140, 32)), Action::Nothing);
        assert_eq!(engine.tick(sample(168, 60)), Action::Jiggle);
    }

    #[test]
    fn our_own_jiggle_is_not_mistaken_for_the_user() {
        let mut engine = jiggling_engine();
        // Sampled half a second after the jiggle, idle clock already reset.
        let just_after = Sample {
            now: Duration::from_millis(100_500),
            idle: Duration::from_millis(400),
            cursor: HOME,
            button_down: false,
        };
        assert_eq!(engine.tick(just_after), Action::Nothing);
        assert_eq!(engine.phase(), Phase::Jiggling);
    }

    #[test]
    fn disabling_stops_jiggling() {
        let mut engine = jiggling_engine();
        engine.set_enabled(false);
        assert_eq!(engine.phase(), Phase::Off);
        assert_eq!(engine.tick(sample(130, 30)), Action::Nothing);
    }

    #[test]
    fn changing_the_threshold_restarts_the_wait() {
        let mut engine = jiggling_engine();
        engine.set_idle_threshold(secs(300));
        assert_eq!(engine.phase(), Phase::Waiting);
        assert_eq!(engine.tick(sample(130, 90)), Action::Nothing);
        assert_eq!(engine.tick(sample(340, 300)), Action::Jiggle);
    }
}
