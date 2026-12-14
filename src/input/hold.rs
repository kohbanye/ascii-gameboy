//! Tracking which buttons are held.
//!
//! Most terminals only report key presses (with auto-repeat) and never key
//! releases. In that case a button counts as held until no press has been seen
//! for a while. Terminals supporting the kitty keyboard protocol report real
//! releases, and the tracker simply follows them.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::emulator::Button;

/// How long a button stays held without release events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldTimeouts {
    /// After the first press. Must cover the OS delay before auto-repeat
    /// starts, or a long press stutters.
    pub initial: Duration,
    /// After each auto-repeated press. Must exceed the auto-repeat interval.
    pub repeat: Duration,
}

impl Default for HoldTimeouts {
    fn default() -> Self {
        Self {
            initial: Duration::from_millis(500),
            repeat: Duration::from_millis(150),
        }
    }
}

/// How the end of a key press is detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseDetection {
    /// The terminal reports key releases.
    Events,
    /// Releases are inferred when presses stop arriving.
    Timeout(HoldTimeouts),
}

/// The set of held buttons, with a release deadline when releases are inferred.
#[derive(Debug, Clone)]
pub(super) struct HoldTracker {
    detection: ReleaseDetection,
    held: HashMap<Button, Option<Instant>>,
}

impl HoldTracker {
    pub(super) fn new(detection: ReleaseDetection) -> Self {
        Self {
            detection,
            held: HashMap::new(),
        }
    }

    pub(super) fn detection(&self) -> ReleaseDetection {
        self.detection
    }

    /// Records a press (or auto-repeat) at `now`. Returns `true` if the button
    /// was not held before.
    pub(super) fn press(&mut self, button: Button, now: Instant) -> bool {
        let newly_held = !self.held.contains_key(&button);
        let deadline = match self.detection {
            ReleaseDetection::Events => None,
            ReleaseDetection::Timeout(timeouts) => {
                let timeout = if newly_held {
                    timeouts.initial
                } else {
                    timeouts.repeat
                };
                Some(now + timeout)
            }
        };
        // A repeat must not cut short the longer initial deadline.
        self.held
            .entry(button)
            .and_modify(|current| *current = (*current).max(deadline))
            .or_insert(deadline);
        newly_held
    }

    /// Records an explicit release. Returns `true` if the button was held.
    pub(super) fn release(&mut self, button: Button) -> bool {
        self.held.remove(&button).is_some()
    }

    /// Releases buttons whose deadline is at or before `now`.
    pub(super) fn expire(&mut self, now: Instant) -> impl Iterator<Item = Button> + use<> {
        let expired: Vec<Button> = self
            .held
            .iter()
            .filter(|(_, deadline)| deadline.is_some_and(|deadline| deadline <= now))
            .map(|(&button, _)| button)
            .collect();
        for button in &expired {
            self.held.remove(button);
        }
        expired.into_iter()
    }

    /// Releases every held button.
    pub(super) fn release_all(&mut self) -> impl Iterator<Item = Button> + use<> {
        let released: Vec<Button> = self.held.drain().map(|(button, _)| button).collect();
        released.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUTS: HoldTimeouts = HoldTimeouts {
        initial: Duration::from_millis(500),
        repeat: Duration::from_millis(100),
    };

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn expired(tracker: &mut HoldTracker, now: Instant) -> Vec<Button> {
        tracker.expire(now).collect()
    }

    #[test]
    fn events_mode_never_expires() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Events);
        let start = Instant::now();
        assert!(tracker.press(Button::A, start));
        assert!(expired(&mut tracker, start + Duration::from_secs(60)).is_empty());
        assert!(tracker.release(Button::A));
        assert!(!tracker.release(Button::A));
    }

    #[test]
    fn repeated_press_is_not_a_new_press() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Timeout(TIMEOUTS));
        let start = Instant::now();
        assert!(tracker.press(Button::B, start));
        assert!(!tracker.press(Button::B, start + ms(10)));
    }

    #[test]
    fn auto_repeat_keeps_button_held() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Timeout(TIMEOUTS));
        let start = Instant::now();
        tracker.press(Button::Right, start);
        // Auto-repeat starts after 450 ms and continues every 50 ms.
        for t in (450..=1000).step_by(50) {
            tracker.press(Button::Right, start + ms(t));
            assert!(
                expired(&mut tracker, start + ms(t)).is_empty(),
                "released at {t} ms"
            );
        }
        assert!(expired(&mut tracker, start + ms(1099)).is_empty());
        assert_eq!(expired(&mut tracker, start + ms(1100)), [Button::Right]);
    }

    #[test]
    fn early_repeat_does_not_shorten_initial_hold() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Timeout(TIMEOUTS));
        let start = Instant::now();
        tracker.press(Button::Up, start);
        tracker.press(Button::Up, start + ms(10));
        assert!(expired(&mut tracker, start + ms(200)).is_empty());
        assert_eq!(expired(&mut tracker, start + ms(500)), [Button::Up]);
    }

    #[test]
    fn release_all_empties_tracker() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Events);
        let now = Instant::now();
        tracker.press(Button::A, now);
        tracker.press(Button::Start, now);
        assert_eq!(tracker.release_all().count(), 2);
        assert_eq!(tracker.release_all().count(), 0);
    }
}
