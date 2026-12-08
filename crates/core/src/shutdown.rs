//! The shutdown timer. Pure logic: the caller supplies the clock and performs
//! the actual shutdown when told to.

use std::time::Duration;

/// How long the final, cancellable countdown lasts before the computer is
/// shut down.
pub const COUNTDOWN: Duration = Duration::from_secs(60);

/// A tick arriving this long after the deadline means the countdown was not
/// actually running, so it has to be shown again.
const LATE_TICK_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownState {
    /// No timer is set.
    Idle,
    /// Counting down quietly. `remaining` includes the final countdown.
    Armed { remaining: Duration },
    /// The final countdown is on screen. The user can still cancel.
    Countdown { remaining: Duration },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownEvent {
    Nothing,
    /// The final countdown just began: show it to the user.
    CountdownStarted,
    /// Time is up: shut the computer down. Reported exactly once; the timer
    /// is idle again afterwards.
    ShutDownNow,
}

#[derive(Debug, Default)]
pub struct ShutdownTimer {
    /// When the computer is to be shut down.
    deadline: Option<Duration>,
    countdown_shown: bool,
}

impl ShutdownTimer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Schedules a shutdown `after` from `now`, replacing any earlier timer.
    /// The final countdown always runs in full, so a delay shorter than
    /// [`COUNTDOWN`] is extended to it.
    pub fn arm(&mut self, now: Duration, after: Duration) {
        self.deadline = Some(now + after.max(COUNTDOWN));
        self.countdown_shown = false;
    }

    pub fn cancel(&mut self) {
        self.deadline = None;
        self.countdown_shown = false;
    }

    pub fn state(&self, now: Duration) -> ShutdownState {
        match self.deadline {
            None => ShutdownState::Idle,
            Some(deadline) => {
                let remaining = deadline.saturating_sub(now);
                if remaining <= COUNTDOWN {
                    ShutdownState::Countdown { remaining }
                } else {
                    ShutdownState::Armed { remaining }
                }
            }
        }
    }

    pub fn tick(&mut self, now: Duration) -> ShutdownEvent {
        let Some(deadline) = self.deadline else {
            return ShutdownEvent::Nothing;
        };
        if !self.countdown_shown {
            // The countdown is always announced before the shutdown fires,
            // even if ticks were missed, e.g. while the machine was asleep.
            if deadline.saturating_sub(now) <= COUNTDOWN {
                self.countdown_shown = true;
                if now >= deadline {
                    self.deadline = Some(now + COUNTDOWN);
                }
                return ShutdownEvent::CountdownStarted;
            }
            return ShutdownEvent::Nothing;
        }
        if now > deadline + LATE_TICK_LIMIT {
            // Ticks stopped during the countdown, e.g. the lid was closed.
            // Nobody saw the rest of it, so run it again from the start.
            self.deadline = Some(now + COUNTDOWN);
            return ShutdownEvent::CountdownStarted;
        }
        if now >= deadline {
            self.cancel();
            return ShutdownEvent::ShutDownNow;
        }
        ShutdownEvent::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn idle_timer_does_nothing() {
        let mut timer = ShutdownTimer::new();
        assert_eq!(timer.tick(secs(1_000_000)), ShutdownEvent::Nothing);
        assert_eq!(timer.state(secs(0)), ShutdownState::Idle);
    }

    #[test]
    fn runs_through_armed_countdown_and_shutdown() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(1800));
        assert_eq!(timer.tick(secs(10)), ShutdownEvent::Nothing);
        assert_eq!(
            timer.state(secs(10)),
            ShutdownState::Armed {
                remaining: secs(1790)
            }
        );
        assert_eq!(timer.tick(secs(1739)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(1740)), ShutdownEvent::CountdownStarted);
        assert_eq!(
            timer.state(secs(1750)),
            ShutdownState::Countdown {
                remaining: secs(50)
            }
        );
        assert_eq!(timer.tick(secs(1799)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(1800)), ShutdownEvent::ShutDownNow);
        assert_eq!(timer.state(secs(1800)), ShutdownState::Idle);
    }

    #[test]
    fn shutdown_is_reported_only_once() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(60));
        assert_eq!(timer.tick(secs(0)), ShutdownEvent::CountdownStarted);
        assert_eq!(timer.tick(secs(60)), ShutdownEvent::ShutDownNow);
        assert_eq!(timer.tick(secs(61)), ShutdownEvent::Nothing);
    }

    #[test]
    fn cancel_during_armed_phase() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(1800));
        timer.cancel();
        assert_eq!(timer.tick(secs(1800)), ShutdownEvent::Nothing);
        assert_eq!(timer.state(secs(1800)), ShutdownState::Idle);
    }

    #[test]
    fn cancel_during_countdown() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(1800));
        assert_eq!(timer.tick(secs(1740)), ShutdownEvent::CountdownStarted);
        timer.cancel();
        assert_eq!(timer.tick(secs(1800)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(5000)), ShutdownEvent::Nothing);
    }

    #[test]
    fn short_delay_still_gets_the_full_countdown() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(5));
        assert_eq!(timer.tick(secs(0)), ShutdownEvent::CountdownStarted);
        assert_eq!(timer.tick(secs(5)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(59)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(60)), ShutdownEvent::ShutDownNow);
    }

    #[test]
    fn never_shuts_down_without_showing_the_countdown_first() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(1800));
        // The machine slept through the deadline; the first tick comes late.
        assert_eq!(timer.tick(secs(9000)), ShutdownEvent::CountdownStarted);
        assert_eq!(
            timer.state(secs(9000)),
            ShutdownState::Countdown {
                remaining: COUNTDOWN
            }
        );
        assert_eq!(timer.tick(secs(9059)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(9060)), ShutdownEvent::ShutDownNow);
    }

    #[test]
    fn countdown_restarts_if_it_was_interrupted() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(1800));
        assert_eq!(timer.tick(secs(1740)), ShutdownEvent::CountdownStarted);
        // The machine slept in the middle of the countdown.
        assert_eq!(timer.tick(secs(7000)), ShutdownEvent::CountdownStarted);
        assert_eq!(timer.tick(secs(7059)), ShutdownEvent::Nothing);
        assert_eq!(timer.tick(secs(7060)), ShutdownEvent::ShutDownNow);
    }

    #[test]
    fn rearming_replaces_the_previous_timer() {
        let mut timer = ShutdownTimer::new();
        timer.arm(secs(0), secs(600));
        timer.arm(secs(100), secs(3600));
        assert_eq!(timer.tick(secs(600)), ShutdownEvent::Nothing);
        assert_eq!(
            timer.state(secs(600)),
            ShutdownState::Armed {
                remaining: secs(3100)
            }
        );
    }
}
