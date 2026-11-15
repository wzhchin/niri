use std::collections::VecDeque;
use std::time::Duration;

use smithay::utils::{Logical, Point};

const WINDOW: Duration = Duration::from_millis(500);
const STROKE: f64 = 40.;
const HOLD: Duration = Duration::from_millis(1000);
const SHRINK: Duration = Duration::from_millis(300);
pub const MAX_SCALE: i32 = 3;

/// Detects deliberate back-and-forth motion, independently of pointer clipping and warps.
/// Three reversals of at least 40 logical pixels on either axis within 500 ms count as a shake.
#[derive(Default)]
pub struct CursorShake {
    axes: [AxisShake; 2],
    last_motion: Option<Duration>,
    last_shake: Option<Duration>,
    hold_started: Option<Duration>,
}

#[derive(Default)]
struct AxisShake {
    position: f64,
    extremum: f64,
    direction: f64,
    reversals: VecDeque<Duration>,
}

impl CursorShake {
    pub fn motion(&mut self, delta: Point<f64, Logical>, now: Duration) {
        if !delta.x.is_finite() || !delta.y.is_finite() {
            return;
        }

        if self
            .last_motion
            .is_some_and(|last| now < last || now.saturating_sub(last) > WINDOW)
        {
            self.axes = Default::default();
        }
        self.last_motion = Some(now);

        let x = self.axes[0].motion(delta.x, now);
        let y = self.axes[1].motion(delta.y, now);
        if x || y {
            self.last_shake = Some(now);
            if self.is_held() {
                self.hold_started = Some(now);
            }
        }
    }

    /// Pauses the enlargement timer while Mod is held. Returns whether the hold changed.
    pub fn set_mod_down(&mut self, down: bool, now: Duration) -> bool {
        if down == self.is_held() {
            return false;
        }
        if down {
            self.hold_started = Some(now);
        } else if let Some(start) = self.hold_started.take() {
            if let Some(last) = &mut self.last_shake {
                *last += now.saturating_sub(start);
            }
        }
        true
    }

    pub fn is_held(&self) -> bool {
        self.hold_started.is_some()
    }

    pub fn scale(&self, now: Duration, animate: bool) -> f64 {
        let Some(last) = self.last_shake else {
            return 1.;
        };
        let elapsed = self.hold_started.unwrap_or(now).saturating_sub(last);
        if elapsed < HOLD {
            return f64::from(MAX_SCALE);
        }
        if !animate {
            return 1.;
        }
        let progress = (elapsed - HOLD).as_secs_f64() / SHRINK.as_secs_f64();
        1. + f64::from(MAX_SCALE - 1) * (1. - progress).clamp(0., 1.)
    }
}

impl AxisShake {
    fn motion(&mut self, delta: f64, now: Duration) -> bool {
        self.position += delta;
        if self.direction == 0. {
            if self.position.abs() >= STROKE {
                self.direction = self.position.signum();
                self.extremum = self.position;
            }
            return false;
        }

        if (self.position - self.extremum) * self.direction >= 0. {
            self.extremum = self.position;
            return false;
        }
        // Measure from the furthest point, so small changes in direction don't count as shakes.
        if (self.extremum - self.position) * self.direction < STROKE {
            return false;
        }

        self.direction = -self.direction;
        self.extremum = self.position;
        while self
            .reversals
            .front()
            .is_some_and(|time| now.saturating_sub(*time) > WINDOW)
        {
            self.reversals.pop_front();
        }
        self.reversals.push_back(now);
        if self.reversals.len() < 3 {
            return false;
        }
        self.reversals.pop_front();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shake_enlarges_then_expires_without_motion() {
        for vertical in [false, true] {
            let mut shake = CursorShake::default();
            for (i, delta) in [60., -60., 60., -60.].into_iter().enumerate() {
                let delta = if vertical { (0., delta) } else { (delta, 0.) };
                shake.motion(delta.into(), Duration::from_millis(i as u64 * 100));
            }
            assert_eq!(shake.scale(Duration::from_millis(300), true), 3.);
            assert_eq!(shake.scale(Duration::from_millis(1300), false), 1.);
            assert_eq!(shake.scale(Duration::from_millis(1450), true), 2.);
            assert_eq!(shake.scale(Duration::from_millis(1600), true), 1.);
        }
    }

    #[test]
    fn ordinary_motion_does_not_enlarge() {
        for (deltas, interval) in [
            (vec![100.; 20], 10),
            ([2., -2.].repeat(100), 1),
            ([60., -60.].repeat(10), 300),
            (vec![60., -60., 60.], 100),
        ] {
            let mut shake = CursorShake::default();
            for (i, delta) in deltas.into_iter().enumerate() {
                let now = Duration::from_millis(i as u64 * interval);
                shake.motion((delta, 0.).into(), now);
                assert_eq!(shake.scale(now, true), 1.);
            }
        }
    }

    #[test]
    fn continued_shaking_extends_enlargement() {
        let mut shake = CursorShake::default();
        for i in 0..20 {
            let delta = if i % 2 == 0 { 60. } else { -60. };
            let now = Duration::from_millis(i * 100);
            shake.motion((delta, delta).into(), now);
        }
        assert_eq!(shake.scale(Duration::from_millis(2500), true), 3.);
        assert_eq!(shake.scale(Duration::from_millis(3200), true), 1.);
    }

    #[test]
    fn mod_pauses_enlargement_and_resumes_on_release() {
        for animate in [false, true] {
            let mut shake = CursorShake::default();
            for delta in [60., -60., 60., -60.] {
                shake.motion((delta, 0.).into(), Duration::ZERO);
            }
            shake.set_mod_down(true, Duration::from_millis(500));
            assert_eq!(shake.scale(Duration::from_secs(10), animate), 3.);
            // Repeated updates while Mod is held must not restart the pause.
            shake.set_mod_down(true, Duration::from_secs(10));
            shake.set_mod_down(false, Duration::from_secs(10));
            assert_eq!(shake.scale(Duration::from_millis(10499), animate), 3.);
            assert_eq!(
                shake.scale(Duration::from_millis(10650), animate),
                if animate { 2. } else { 1. }
            );
            assert_eq!(shake.scale(Duration::from_millis(10800), animate), 1.);
        }
    }

    #[test]
    fn mod_alone_does_not_enlarge_but_shaking_while_held_does() {
        let mut shake = CursorShake::default();
        shake.set_mod_down(true, Duration::ZERO);
        assert_eq!(shake.scale(Duration::from_secs(10), true), 1.);
        for delta in [60., -60., 60., -60.] {
            shake.motion((delta, 0.).into(), Duration::from_secs(10));
        }
        assert_eq!(shake.scale(Duration::from_secs(20), true), 3.);
        shake.set_mod_down(false, Duration::from_secs(20));
        assert_eq!(shake.scale(Duration::from_millis(21150), true), 2.);
        assert_eq!(shake.scale(Duration::from_millis(21300), true), 1.);
        // Pressing Mod after expiry must not revive the previous enlargement.
        shake.set_mod_down(true, Duration::from_secs(22));
        assert_eq!(shake.scale(Duration::from_secs(30), true), 1.);
    }

    #[test]
    fn mod_can_pause_shrinking_and_shaking_restores_full_size() {
        let mut shake = CursorShake::default();
        for delta in [60., -60., 60., -60.] {
            shake.motion((delta, 0.).into(), Duration::ZERO);
        }
        shake.set_mod_down(true, Duration::from_millis(1150));
        assert_eq!(shake.scale(Duration::from_secs(10), true), 2.);
        shake.set_mod_down(false, Duration::from_secs(10));
        assert_eq!(shake.scale(Duration::from_millis(10150), true), 1.);

        shake.set_mod_down(true, Duration::from_secs(11));
        for delta in [60., -60., 60., -60.] {
            shake.motion((delta, 0.).into(), Duration::from_secs(12));
        }
        assert_eq!(shake.scale(Duration::from_secs(20), true), 3.);
    }
}
