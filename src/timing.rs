//! Frame pacing and frame rate measurement.

use std::time::{Duration, Instant};

/// Game Boy master clock in Hz.
const CLOCK_HZ: u64 = 4_194_304;
/// Clock cycles per frame (154 lines × 456 cycles).
const CYCLES_PER_FRAME: u64 = 70_224;

/// Duration of one Game Boy frame (about 16.74 ms, or 59.73 fps).
#[must_use]
pub fn frame_duration() -> Duration {
    Duration::from_nanos(CYCLES_PER_FRAME * 1_000_000_000 / CLOCK_HZ)
}

/// Decides how many frames to emulate to keep up with real time.
#[derive(Debug, Clone)]
pub struct FramePacer {
    frame_duration: Duration,
    max_catch_up: u32,
    next_deadline: Instant,
}

impl FramePacer {
    /// Starts pacing at `now`. When more than `max_catch_up` frames are
    /// overdue, the extra ones are dropped instead of being emulated in a burst.
    #[must_use]
    pub fn new(frame_duration: Duration, max_catch_up: u32, now: Instant) -> Self {
        Self {
            frame_duration,
            max_catch_up,
            next_deadline: now + frame_duration,
        }
    }

    /// When the next frame is due.
    #[must_use]
    pub fn next_deadline(&self) -> Instant {
        self.next_deadline
    }

    /// Returns how many frames are due at `now` and schedules the next one.
    pub fn due_frames(&mut self, now: Instant) -> u32 {
        let mut due = 0;
        while self.next_deadline <= now {
            if due == self.max_catch_up {
                // Too far behind: give up on the backlog and restart from now.
                self.restart(now);
                break;
            }
            due += 1;
            self.next_deadline += self.frame_duration;
        }
        due
    }

    /// Forgets any backlog, e.g. after a pause.
    pub fn restart(&mut self, now: Instant) {
        self.next_deadline = now + self.frame_duration;
    }
}

/// Measures how many frames are shown per second.
#[derive(Debug, Clone)]
pub struct FpsCounter {
    window_start: Instant,
    frames: u32,
    fps: f64,
}

impl FpsCounter {
    const WINDOW: Duration = Duration::from_secs(1);

    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            window_start: now,
            frames: 0,
            fps: 0.0,
        }
    }

    /// Records a frame shown at `now`.
    pub fn tick(&mut self, now: Instant) {
        self.frames += 1;
        let elapsed = now.duration_since(self.window_start);
        if elapsed >= Self::WINDOW {
            self.fps = f64::from(self.frames) / elapsed.as_secs_f64();
            self.frames = 0;
            self.window_start = now;
        }
    }

    /// Frames per second over the last completed window.
    #[must_use]
    pub fn fps(&self) -> f64 {
        self.fps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(10);

    #[test]
    fn frame_rate_matches_hardware() {
        let fps = 1.0 / frame_duration().as_secs_f64();
        assert!((fps - 59.73).abs() < 0.01, "{fps}");
    }

    #[test]
    fn one_frame_per_period() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(FRAME, 4, start);
        assert_eq!(pacer.due_frames(start + Duration::from_millis(5)), 0);
        assert_eq!(pacer.due_frames(start + Duration::from_millis(10)), 1);
        assert_eq!(pacer.due_frames(start + Duration::from_millis(15)), 0);
        assert_eq!(pacer.next_deadline(), start + Duration::from_millis(20));
    }

    #[test]
    fn catches_up_after_short_delay() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(FRAME, 4, start);
        assert_eq!(pacer.due_frames(start + Duration::from_millis(35)), 3);
        assert_eq!(pacer.next_deadline(), start + Duration::from_millis(40));
    }

    #[test]
    fn drops_backlog_after_long_delay() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(FRAME, 4, start);
        let late = start + Duration::from_secs(1);
        assert_eq!(pacer.due_frames(late), 4);
        assert_eq!(pacer.next_deadline(), late + FRAME);
    }

    #[test]
    fn fps_over_one_second() {
        let start = Instant::now();
        let mut counter = FpsCounter::new(start);
        for i in 1..=60 {
            counter.tick(start + Duration::from_millis(i * 1000 / 60));
        }
        assert!((counter.fps() - 60.0).abs() < 0.5, "{}", counter.fps());
    }
}
