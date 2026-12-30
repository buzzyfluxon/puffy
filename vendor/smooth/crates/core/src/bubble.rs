use std::time::{Duration, Instant};

const TOGETHER: Duration = Duration::from_millis(400);
pub const GOES_ON: Duration = Duration::from_millis(1500);

#[derive(Debug, Default)]
pub struct Bubble {
    volume: Option<Instant>,
    window: Option<Instant>,
    taken: Option<Instant>,
}
impl Bubble {
    pub fn volume(&mut self, now: Instant) -> bool {
        self.volume = Some(now);
        self.take(now)
    }
    pub fn window(&mut self, now: Instant) -> bool {
        self.window = Some(now);
        self.take(now)
    }
    fn take(&mut self, now: Instant) -> bool {
        let within = |t: Option<Instant>, d| t.is_some_and(|t| now.saturating_duration_since(t) <= d);
        let ours = within(self.volume, TOGETHER) && within(self.window, TOGETHER) || within(self.taken, GOES_ON);
        if ours {
            self.taken = Some(now);
        }
        ours
    }
}

pub fn brightness(told: Option<Duration>, taken: Option<Duration>, ends: bool, size: (f32, f32)) -> bool {
    let within = |t: Option<Duration>, d| t.is_some_and(|t| t <= d);
    let slider = (160.0..=220.0).contains(&size.0) && (55.0..=67.0).contains(&size.1);
    within(told, TOGETHER) || slider && (ends || within(taken, GOES_ON))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_brightness_stays_unseen() {
        let (slider, other) = ((192.0, 61.0), (260.0, 61.0));
        let ago = |ms| Some(Duration::from_millis(ms));
        assert!(brightness(ago(20), None, false, slider));
        assert!(brightness(ago(5000), None, true, slider), "a key at the end");
        assert!(brightness(ago(900), ago(900), false, slider), "one after the other");
        assert!(!brightness(ago(5000), ago(5000), false, slider), "the volume");
        for ends in [true, false] {
            assert!(!brightness(None, None, ends, other), "flight mode");
        }
    }
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn whichever_comes_first() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.volume(t) && b.window(at(t, 40)));
        let mut b = Bubble::default();
        assert!(!b.window(t) && b.volume(at(t, 40)));
    }
    #[test]
    fn one_without_the_other() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.volume(t) && !b.volume(at(t, 100)));
        assert!(!b.window(at(t, 2000)) && !b.window(at(t, 2100)));
    }
    #[test]
    fn a_gesture_that_goes_on() {
        let t = Instant::now();
        let mut b = Bubble::default();
        b.window(t);
        assert!((0..20).all(|i| b.volume(at(t, 20 + i * 300))));
        assert!(b.window(at(t, 6500)));
        assert!(!b.window(at(t, 8500)), "that is something else");
    }
}
