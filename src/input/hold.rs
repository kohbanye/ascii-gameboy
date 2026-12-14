use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::emulator::Button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldTimeouts {
    pub after_first_press: Duration,
    pub after_repeat: Duration,
}

impl Default for HoldTimeouts {
    fn default() -> Self {
        Self {
            after_first_press: Duration::from_millis(500),
            after_repeat: Duration::from_millis(150),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseDetection {
    Events,
    Timeout(HoldTimeouts),
}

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

    pub(super) fn press_starts_hold(&mut self, button: Button, now: Instant) -> bool {
        let newly_held = !self.held.contains_key(&button);
        let deadline = match self.detection {
            ReleaseDetection::Events => None,
            ReleaseDetection::Timeout(timeouts) => {
                let timeout = if newly_held {
                    timeouts.after_first_press
                } else {
                    timeouts.after_repeat
                };
                Some(now + timeout)
            }
        };
        self.held
            .entry(button)
            .and_modify(|current| *current = (*current).max(deadline))
            .or_insert(deadline);
        newly_held
    }

    pub(super) fn release_ends_hold(&mut self, button: Button) -> bool {
        self.held.remove(&button).is_some()
    }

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

    pub(super) fn release_all(&mut self) -> impl Iterator<Item = Button> + use<> {
        let released: Vec<Button> = self.held.drain().map(|(button, _)| button).collect();
        released.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUTS: HoldTimeouts = HoldTimeouts {
        after_first_press: Duration::from_millis(500),
        after_repeat: Duration::from_millis(100),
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
        assert!(tracker.press_starts_hold(Button::A, start));
        assert!(expired(&mut tracker, start + Duration::from_secs(60)).is_empty());
        assert!(tracker.release_ends_hold(Button::A));
        assert!(!tracker.release_ends_hold(Button::A));
    }

    #[test]
    fn repeated_press_is_not_a_new_press() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Timeout(TIMEOUTS));
        let start = Instant::now();
        assert!(tracker.press_starts_hold(Button::B, start));
        assert!(!tracker.press_starts_hold(Button::B, start + ms(10)));
    }

    #[test]
    fn auto_repeat_keeps_button_held() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Timeout(TIMEOUTS));
        let start = Instant::now();
        tracker.press_starts_hold(Button::Right, start);
        let os_repeat_delay = 450;
        let os_repeat_interval = 50;
        for t in (os_repeat_delay..=1000).step_by(os_repeat_interval) {
            tracker.press_starts_hold(Button::Right, start + ms(t));
            assert!(
                expired(&mut tracker, start + ms(t)).is_empty(),
                "released at {t} ms"
            );
        }
        assert!(expired(&mut tracker, start + ms(1099)).is_empty());
        assert_eq!(expired(&mut tracker, start + ms(1100)), [Button::Right]);
    }

    #[test]
    fn early_repeat_does_not_shorten_first_hold() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Timeout(TIMEOUTS));
        let start = Instant::now();
        tracker.press_starts_hold(Button::Up, start);
        tracker.press_starts_hold(Button::Up, start + ms(10));
        assert!(expired(&mut tracker, start + ms(200)).is_empty());
        assert_eq!(expired(&mut tracker, start + ms(500)), [Button::Up]);
    }

    #[test]
    fn release_all_empties_tracker() {
        let mut tracker = HoldTracker::new(ReleaseDetection::Events);
        let now = Instant::now();
        tracker.press_starts_hold(Button::A, now);
        tracker.press_starts_hold(Button::Start, now);
        assert_eq!(tracker.release_all().count(), 2);
        assert_eq!(tracker.release_all().count(), 0);
    }
}
