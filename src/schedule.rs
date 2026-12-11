//! The schedule: the layer comes on at Start and goes off at End, every day (a window may run past
//! midnight, 21:00–07:00). The schedule acts only when a boundary is crossed, and when it is first
//! checked (at start, or when it is switched on): a hand that turns the layer on or off in between wins
//! until the next boundary.

/// Whether `minute` (since midnight) lies in the window [from, to); an empty window (from = to) holds
/// nothing.
pub fn inside(minute: u32, from: u32, to: u32) -> bool {
    match from.cmp(&to) {
        std::cmp::Ordering::Less => minute >= from && minute < to,
        std::cmp::Ordering::Greater => minute >= from || minute < to,
        std::cmp::Ordering::Equal => false,
    }
}

#[derive(Default, Debug)]
pub struct Schedule {
    /// Inside the window at the last check; None before the first.
    last: Option<bool>,
}

impl Schedule {
    /// Forget the last check: the next one sets the layer (the schedule was switched on, or its times
    /// changed).
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// What the layer should become now: Some(on) at the first check and when a boundary was crossed
    /// since the last one, else None (leave it as it is).
    pub fn check(&mut self, enabled: bool, minute: u32, from: u32, to: u32) -> Option<bool> {
        if !enabled {
            self.last = None;
            return None;
        }
        let now = inside(minute, from, to);
        let changed = self.last != Some(now);
        self.last = Some(now);
        changed.then_some(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u32 = 60;

    #[test]
    fn windows() {
        assert!(inside(22 * H, 21 * H, 7 * H), "overnight, evening");
        assert!(inside(3 * H, 21 * H, 7 * H), "overnight, after midnight");
        assert!(!inside(7 * H, 21 * H, 7 * H), "the end is outside");
        assert!(inside(21 * H, 21 * H, 7 * H), "the start is inside");
        assert!(!inside(12 * H, 21 * H, 7 * H));
        assert!(inside(9 * H, 8 * H, 17 * H), "a day window");
        assert!(!inside(17 * H, 8 * H, 17 * H));
        assert!(!inside(5, 300, 300), "an empty window");
    }

    #[test]
    fn acts_on_crossings_only() {
        let mut s = Schedule::default();
        let (from, to) = (21 * H, 7 * H);
        assert_eq!(s.check(true, 20 * H, from, to), Some(false), "the first check sets the layer");
        assert_eq!(s.check(true, 20 * H + 30, from, to), None, "a hand in between is left alone");
        assert_eq!(s.check(true, 21 * H, from, to), Some(true), "Start");
        assert_eq!(s.check(true, 23 * H + 59, from, to), None);
        assert_eq!(s.check(true, 0, from, to), None, "midnight is no boundary");
        assert_eq!(s.check(true, 7 * H, from, to), Some(false), "End");
        assert_eq!(s.check(false, 22 * H, from, to), None, "off: nothing");
        assert_eq!(s.check(true, 22 * H, from, to), Some(true), "on again: set at once");
        s.reset();
        assert_eq!(s.check(true, 22 * H, from, to), Some(true), "after a reset, set again");
    }
}
