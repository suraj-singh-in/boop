//! Pure hold-to-talk detector for a modifier key (ADR-015).
//!
//! A platform keyboard hook feeds key events and timer ticks into
//! [`HoldKeyDetector`]; it answers with `Pressed` once the target modifier has
//! been held alone for `hold_ms`, and `Released` when it is let go. Pressing
//! any other key before the hold qualifies cancels it (so Ctrl+C never
//! triggers dictation). Software-injected events are ignored entirely.

use crate::hotkey::{Modifier, Side};

/// A physical key as the platform hook reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalKey {
    LCtrl,
    RCtrl,
    LAlt,
    RAlt,
    LShift,
    RShift,
    LWin,
    RWin,
    CapsLock,
    /// Any non-modifier key (virtual-key code).
    Other(u32),
}

impl PhysicalKey {
    /// The modifier and side this key represents, if it is a modifier.
    fn modifier(self) -> Option<(Modifier, Side)> {
        match self {
            PhysicalKey::LCtrl => Some((Modifier::Ctrl, Side::Left)),
            PhysicalKey::RCtrl => Some((Modifier::Ctrl, Side::Right)),
            PhysicalKey::LAlt => Some((Modifier::Alt, Side::Left)),
            PhysicalKey::RAlt => Some((Modifier::Alt, Side::Right)),
            PhysicalKey::LShift => Some((Modifier::Shift, Side::Left)),
            PhysicalKey::RShift => Some((Modifier::Shift, Side::Right)),
            PhysicalKey::LWin => Some((Modifier::Win, Side::Left)),
            PhysicalKey::RWin => Some((Modifier::Win, Side::Right)),
            PhysicalKey::CapsLock => Some((Modifier::CapsLock, Side::Left)),
            PhysicalKey::Other(_) => None,
        }
    }
}

/// What the detector reports to its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldOutput {
    Pressed,
    Released,
    /// The key went down and up again before `hold_ms`, with no other key between.
    Tap,
    /// With `cancel_on_other_key`: another key was pressed after `Pressed` (the user
    /// was starting a shortcut such as a slow Ctrl+C). No `Released` follows.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// Target key is down; waiting for the hold time.
    Armed {
        since: u64,
        key: PhysicalKey,
    },
    /// Hold qualified and `Pressed` was emitted.
    Held {
        key: PhysicalKey,
    },
    /// Cancelled by another key; waits for the armed key to go up.
    Disarmed {
        key: PhysicalKey,
    },
}

/// Detects "hold this modifier alone for N ms".
#[derive(Debug, Clone)]
pub struct HoldKeyDetector {
    key: Modifier,
    side: Side,
    hold_ms: u64,
    state: State,
    cancel_on_other_key: bool,
}

impl HoldKeyDetector {
    pub fn new(key: Modifier, side: Side, hold_ms: u32) -> Self {
        Self {
            key,
            side,
            hold_ms: u64::from(hold_ms),
            state: State::Idle,
            cancel_on_other_key: false,
        }
    }

    /// Ctrl as a hold key (Command mode): any other key pressed while it is held — even
    /// after the hold qualified — cancels, so Ctrl shortcuts keep working.
    pub fn cancel_on_other_key(mut self, on: bool) -> Self {
        self.cancel_on_other_key = on;
        self
    }

    fn matches(&self, key: PhysicalKey) -> bool {
        match key.modifier() {
            Some((m, s)) => m == self.key && (self.side == Side::Any || self.side == s),
            None => false,
        }
    }

    fn qualified(&self, since: u64, now_ms: u64) -> bool {
        now_ms >= since.saturating_add(self.hold_ms)
    }

    /// Key went down at `now_ms`. `injected` = synthesized by software.
    pub fn key_down(
        &mut self,
        key: PhysicalKey,
        injected: bool,
        now_ms: u64,
    ) -> Option<HoldOutput> {
        if injected {
            return None;
        }
        match self.state {
            State::Idle => {
                if self.matches(key) {
                    self.state = State::Armed { since: now_ms, key };
                }
                None
            }
            State::Armed { since, key: armed } => {
                if key == armed {
                    None // auto-repeat
                } else if self.qualified(since, now_ms) {
                    self.state = State::Held { key: armed };
                    Some(HoldOutput::Pressed)
                } else {
                    self.state = State::Disarmed { key: armed };
                    None
                }
            }
            State::Held { key: armed }
                if self.cancel_on_other_key
                    && key != armed
                    && key.modifier().map(|(m, _)| m) != armed.modifier().map(|(m, _)| m) =>
            {
                self.state = State::Disarmed { key: armed };
                Some(HoldOutput::Cancelled)
            }
            State::Held { .. } | State::Disarmed { .. } => None,
        }
    }

    /// Key went up at `now_ms`.
    pub fn key_up(&mut self, key: PhysicalKey, injected: bool, _now_ms: u64) -> Option<HoldOutput> {
        if injected {
            return None;
        }
        match self.state {
            // Released alone before the hold time: a normal tap. The caller replays it
            // for keys whose own function was suppressed (Caps Lock).
            State::Armed { key: armed, .. } if key == armed => {
                self.state = State::Idle;
                Some(HoldOutput::Tap)
            }
            State::Disarmed { key: armed } if key == armed => {
                self.state = State::Idle;
                None
            }
            State::Held { key: armed } if key == armed => {
                self.state = State::Idle;
                Some(HoldOutput::Released)
            }
            _ => None,
        }
    }

    /// Called by a timer; emits `Pressed` once the hold time has passed.
    pub fn tick(&mut self, now_ms: u64) -> Option<HoldOutput> {
        if let State::Armed { since, key } = self.state {
            if self.qualified(since, now_ms) {
                self.state = State::Held { key };
                return Some(HoldOutput::Pressed);
            }
        }
        None
    }

    /// When the caller should call `tick` next (Some only while armed).
    pub fn next_deadline(&self) -> Option<u64> {
        match self.state {
            State::Armed { since, .. } => Some(since.saturating_add(self.hold_ms)),
            _ => None,
        }
    }

    /// True between `Pressed` and `Released`.
    pub fn is_held(&self) -> bool {
        matches!(self.state, State::Held { .. })
    }

    /// Back to idle without output.
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::HoldOutput::{Cancelled, Pressed, Released, Tap};
    use super::PhysicalKey::*;
    use super::*;

    /// A scripted step: Down, Up, Tick, or injected Down/Up.
    #[derive(Clone, Copy)]
    enum S {
        D(PhysicalKey, u64),
        U(PhysicalKey, u64),
        T(u64),
        ID(PhysicalKey, u64),
        IU(PhysicalKey, u64),
    }
    use S::*;

    /// Runs steps and returns (step index, output) for every emitted output.
    fn run(det: &mut HoldKeyDetector, steps: &[S]) -> Vec<(usize, HoldOutput)> {
        let mut out = Vec::new();
        for (i, s) in steps.iter().enumerate() {
            let r = match *s {
                D(k, t) => det.key_down(k, false, t),
                U(k, t) => det.key_up(k, false, t),
                T(t) => det.tick(t),
                ID(k, t) => det.key_down(k, true, t),
                IU(k, t) => det.key_up(k, true, t),
            };
            if let Some(o) = r {
                out.push((i, o));
            }
        }
        out
    }

    fn ctrl() -> HoldKeyDetector {
        HoldKeyDetector::new(Modifier::Ctrl, Side::Any, 300)
    }

    #[test]
    fn hold_then_release() {
        let mut d = ctrl();
        let out = run(&mut d, &[D(LCtrl, 0), T(300), U(LCtrl, 900)]);
        assert_eq!(out, vec![(1, Pressed), (2, Released)]);
        assert!(!d.is_held());
    }

    #[test]
    fn tick_boundary() {
        let mut d = ctrl();
        let out = run(&mut d, &[D(LCtrl, 0), T(299), T(300), T(301)]);
        assert_eq!(out, vec![(2, Pressed)]);
        assert!(d.is_held());
    }

    #[test]
    fn tap_reports_tap_only() {
        let mut d = ctrl();
        assert_eq!(
            run(&mut d, &[D(LCtrl, 0), U(LCtrl, 120), T(400)]),
            vec![(1, Tap)]
        );
        // Late timer: up arrives after hold_ms without a tick; still a tap, never a press.
        let mut d = ctrl();
        assert_eq!(
            run(&mut d, &[D(LCtrl, 0), U(LCtrl, 500), T(600)]),
            vec![(1, Tap)]
        );
    }

    #[test]
    fn cancelled_hold_is_not_a_tap() {
        let mut d = ctrl();
        let out = run(&mut d, &[D(LCtrl, 0), D(Other(0x43), 50), U(LCtrl, 120)]);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn caps_lock_hold_and_tap() {
        let mut d = HoldKeyDetector::new(Modifier::CapsLock, Side::Any, 300);
        assert_eq!(
            run(&mut d, &[D(CapsLock, 0), T(300), U(CapsLock, 900)]),
            vec![(1, Pressed), (2, Released)]
        );
        assert_eq!(
            run(&mut d, &[D(CapsLock, 0), U(CapsLock, 80)]),
            vec![(1, Tap)]
        );
        // Ctrl does not trigger a Caps Lock binding, and vice versa.
        assert!(run(&mut d, &[D(LCtrl, 0), T(400), U(LCtrl, 500)]).is_empty());
        let mut c = ctrl();
        assert!(run(&mut c, &[D(CapsLock, 0), T(400), U(CapsLock, 500)]).is_empty());
    }

    #[test]
    fn ctrl_c_never_starts() {
        let mut d = ctrl();
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                D(Other(0x43), 80),
                T(400),
                U(Other(0x43), 120),
                U(LCtrl, 500),
            ],
        );
        assert!(out.is_empty());
        assert_eq!(d.next_deadline(), None);
    }

    #[test]
    fn late_timer_other_key_still_presses() {
        let mut d = ctrl();
        let out = run(&mut d, &[D(LCtrl, 0), D(Other(0x41), 350)]);
        assert_eq!(out, vec![(1, Pressed)]);
        assert!(d.is_held());
        assert_eq!(d.key_up(LCtrl, false, 400), Some(Released));
    }

    #[test]
    fn auto_repeat_does_not_restart() {
        let mut d = ctrl();
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                D(LCtrl, 30),
                D(LCtrl, 60),
                D(LCtrl, 90),
                T(300),
                D(LCtrl, 330),
                U(LCtrl, 400),
            ],
        );
        assert_eq!(out, vec![(4, Pressed), (6, Released)]);
    }

    #[test]
    fn injected_events_ignored() {
        let mut d = ctrl();
        assert!(run(&mut d, &[ID(LCtrl, 0), T(500), IU(LCtrl, 600)]).is_empty());
        assert_eq!(d.next_deadline(), None);

        let mut d = ctrl();
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                T(300),
                IU(LCtrl, 350),
                ID(Other(0x56), 360),
                T(400),
            ],
        );
        assert_eq!(out, vec![(1, Pressed)]);
        assert!(d.is_held());
        assert_eq!(d.key_up(LCtrl, false, 500), Some(Released));
    }

    #[test]
    fn injected_down_does_not_disarm() {
        let mut d = ctrl();
        let out = run(&mut d, &[D(LCtrl, 0), ID(Other(0x56), 50), T(300)]);
        assert_eq!(out, vec![(2, Pressed)]);
    }

    #[test]
    fn side_rules() {
        let mut d = HoldKeyDetector::new(Modifier::Ctrl, Side::Right, 300);
        assert!(run(&mut d, &[D(LCtrl, 0), T(400), U(LCtrl, 500)]).is_empty());
        let out = run(&mut d, &[D(RCtrl, 1000), T(1300), U(RCtrl, 1400)]);
        assert_eq!(out, vec![(1, Pressed), (2, Released)]);

        let mut d = HoldKeyDetector::new(Modifier::Ctrl, Side::Left, 300);
        assert!(run(&mut d, &[D(RCtrl, 0), T(400), U(RCtrl, 500)]).is_empty());

        let mut d = ctrl();
        let out = run(&mut d, &[D(RCtrl, 0), T(300), U(RCtrl, 400)]);
        assert_eq!(out, vec![(1, Pressed), (2, Released)]);
    }

    #[test]
    fn other_side_disarms() {
        let mut d = ctrl();
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                D(RCtrl, 50),
                T(400),
                U(RCtrl, 450),
                U(LCtrl, 500),
            ],
        );
        assert!(out.is_empty());
        // Back to idle: a fresh hold works.
        let out = run(&mut d, &[D(LCtrl, 1000), T(1300)]);
        assert_eq!(out, vec![(1, Pressed)]);
    }

    #[test]
    fn disarmed_ignores_new_matching_down() {
        let mut d = ctrl();
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                D(Other(1), 10),
                U(Other(1), 20),
                D(RCtrl, 30),
                T(500),
                U(RCtrl, 600),
                T(700),
            ],
        );
        assert!(out.is_empty());
        assert!(!d.is_held());
    }

    #[test]
    fn win_any_side_and_alt() {
        let mut d = HoldKeyDetector::new(Modifier::Win, Side::Any, 300);
        let out = run(&mut d, &[D(LWin, 0), T(300), U(LWin, 400)]);
        assert_eq!(out, vec![(1, Pressed), (2, Released)]);
        let out = run(&mut d, &[D(RWin, 500), T(800), U(RWin, 900)]);
        assert_eq!(out, vec![(1, Pressed), (2, Released)]);

        let mut d = HoldKeyDetector::new(Modifier::Alt, Side::Any, 300);
        let out = run(&mut d, &[D(RAlt, 0), T(300), U(RAlt, 400)]);
        assert_eq!(out, vec![(1, Pressed), (2, Released)]);
        // Ctrl is not the target.
        assert!(run(&mut d, &[D(LCtrl, 1000), T(1400), U(LCtrl, 1500)]).is_empty());
    }

    #[test]
    fn other_keys_while_held_ignored() {
        let mut d = ctrl();
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                T(300),
                D(Other(0x41), 400),
                U(Other(0x41), 450),
                D(RCtrl, 460),
                U(RCtrl, 470),
                U(LCtrl, 800),
            ],
        );
        assert_eq!(out, vec![(1, Pressed), (6, Released)]);
    }

    #[test]
    fn command_ctrl_is_cancelled_by_a_slow_shortcut() {
        // Hold Ctrl past the hold time, then press C: a slow Ctrl+C, not a command.
        let mut d = ctrl().cancel_on_other_key(true);
        let out = run(
            &mut d,
            &[
                D(LCtrl, 0),
                T(300),
                D(Other(0x43), 700),
                U(Other(0x43), 750),
                U(LCtrl, 800),
            ],
        );
        assert_eq!(out, vec![(1, Pressed), (2, Cancelled)]);
        // The other Ctrl key is the same modifier: not a cancel.
        let mut d = ctrl().cancel_on_other_key(true);
        let out = run(&mut d, &[D(LCtrl, 0), T(300), D(RCtrl, 400), U(LCtrl, 800)]);
        assert_eq!(out, vec![(1, Pressed), (3, Released)]);
        // Shift after the hold (Ctrl+Shift+T started slowly) cancels too.
        let mut d = ctrl().cancel_on_other_key(true);
        let out = run(
            &mut d,
            &[D(LCtrl, 0), T(300), D(LShift, 500), U(LCtrl, 900)],
        );
        assert_eq!(out, vec![(1, Pressed), (2, Cancelled)]);
        // Held alone and released: a normal command.
        let mut d = ctrl().cancel_on_other_key(true);
        assert_eq!(
            run(&mut d, &[D(LCtrl, 0), T(300), U(LCtrl, 2000)]),
            vec![(1, Pressed), (2, Released)]
        );
    }

    #[test]
    fn deadline_and_reset() {
        let mut d = ctrl();
        assert_eq!(d.next_deadline(), None);
        d.key_down(LCtrl, false, 1000);
        assert_eq!(d.next_deadline(), Some(1300));
        d.tick(1300);
        assert_eq!(d.next_deadline(), None);
        assert!(d.is_held());
        d.reset();
        assert!(!d.is_held());
        assert_eq!(d.key_up(LCtrl, false, 1400), None);

        let mut d = ctrl();
        d.key_down(LCtrl, false, 0);
        assert_eq!(d.next_deadline(), Some(300));
        d.reset();
        assert_eq!(d.next_deadline(), None);
        assert_eq!(d.tick(1000), None);
    }

    #[test]
    fn custom_hold_times() {
        let mut d = HoldKeyDetector::new(Modifier::Ctrl, Side::Any, 150);
        let out = run(&mut d, &[D(LCtrl, 0), T(149), T(150)]);
        assert_eq!(out, vec![(2, Pressed)]);

        let mut d = HoldKeyDetector::new(Modifier::Ctrl, Side::Any, 1000);
        let out = run(&mut d, &[D(LCtrl, 0), T(999), T(1000)]);
        assert_eq!(out, vec![(2, Pressed)]);
        assert_eq!(d.next_deadline(), None);
    }

    #[test]
    fn deadline_saturates() {
        let mut d = ctrl();
        d.key_down(LCtrl, false, u64::MAX - 10);
        assert_eq!(d.next_deadline(), Some(u64::MAX));
    }
}
