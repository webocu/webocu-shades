//! The schedule: the layer goes off at End and comes back at Start, every day (a window may run past
//! midnight, 21:00–07:00). It acts only when a boundary is crossed, and when it is first checked (at
//! start, or when it is switched on): a hand that turns the layer on or off in between wins until the
//! next boundary. The hand's time is kept in the settings, so that a start of the app before that
//! boundary (the TV closed it, Autostart brought it back) leaves the layer as the hand set it.
//!
//! The schedule only turns the layer back on if it was the one that turned it off. When the user
//! switched it off with ⏻, Start shows a toast and leaves it off, so the app can run just for the
//! corner. And the first check never turns the layer on: the app starts as it was left.

/// Whether `minute` (since midnight) lies in the window [from, to); an empty window (from = to) holds
/// nothing.
pub fn inside(minute: u32, from: u32, to: u32) -> bool {
    match from.cmp(&to) {
        std::cmp::Ordering::Less => minute >= from && minute < to,
        std::cmp::Ordering::Greater => minute >= from || minute < to,
        std::cmp::Ordering::Equal => false,
    }
}

/// What a check does to the layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Keep,
    TurnOn,
    TurnOff,
    /// Start came while the user had the layer off: a toast, nothing else.
    Remind,
}

/// The step for a check that says `inside` (the window), given the layer (`on`), whether the
/// schedule turned it off itself, and whether this is the first check.
pub fn step(inside: bool, first: bool, on: bool, off_by_schedule: bool) -> Step {
    match (inside, on) {
        (false, true) => Step::TurnOff,
        (false, false) | (true, true) => Step::Keep,
        (true, false) if first => Step::Keep,
        (true, false) if off_by_schedule => Step::TurnOn,
        (true, false) => Step::Remind,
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

    /// The next check is the first one.
    pub fn first(&self) -> bool {
        self.last.is_none()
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

/// Whether Start (`from`) or End (`to`) came between `since` and `now` (seconds since the epoch,
/// local time `offset_min` minutes east of UTC). A clock that went back, or a day or more, counts as
/// crossed.
pub fn crossed(since: i64, now: i64, offset_min: i32, from: u32, to: u32) -> bool {
    const DAY: i64 = 86_400;
    let span = now - since;
    if !(0..DAY).contains(&span) {
        return true;
    }
    let local = (since + offset_min as i64 * 60).rem_euclid(DAY);
    [from, to].iter().any(|&b| {
        let ahead = (b as i64 * 60 - local).rem_euclid(DAY);
        (if ahead == 0 { DAY } else { ahead }) <= span
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: u32 = 60;

    #[test]
    fn crossings_since_a_hand() {
        // Local midnight of 2026-12-20 on a TV one hour east of UTC.
        let midnight = 1_797_724_800 - 3600;
        let at = |h: i64, m: i64| midnight + h * 3600 + m * 60;
        let (from, to) = (21 * H, 7 * H);
        assert!(!crossed(at(15, 0), at(15, 10), 60, from, to), "the same afternoon");
        assert!(!crossed(at(15, 0), at(20, 59), 60, from, to), "just before Start");
        assert!(crossed(at(15, 0), at(21, 0), 60, from, to), "Start");
        assert!(!crossed(at(22, 0), at(24 + 6, 59), 60, from, to), "the night through");
        assert!(crossed(at(22, 0), at(24 + 7, 0), 60, from, to), "End, the next morning");
        assert!(crossed(at(15, 0), at(24 + 14, 0), 60, from, to), "both, within a day");
        assert!(crossed(at(15, 0), at(24 + 15, 0), 60, from, to), "a whole day");
        assert!(crossed(at(15, 0), at(14, 0), 60, from, to), "the clock went back");
        assert!(!crossed(at(21, 0), at(21, 30), 60, from, to), "a hand right at Start");
        assert!(!crossed(at(20, 30), at(21, 30), 0, from, to), "in UTC it is 19:30 to 20:30");
        assert!(crossed(at(20, 30), at(21, 30), 60, from, to), "the TV's 20:30 to 21:30");
    }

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

    #[test]
    fn steps() {
        assert_eq!(step(false, false, true, false), Step::TurnOff, "End");
        assert_eq!(step(false, true, true, false), Step::TurnOff, "outside at start: off");
        assert_eq!(step(true, false, false, true), Step::TurnOn, "Start after the schedule's own End");
        assert_eq!(step(true, false, false, false), Step::Remind, "Start, the user had it off");
        assert_eq!(step(true, true, false, true), Step::Keep, "the first check never turns it on");
        assert_eq!(step(true, false, true, false), Step::Keep);
        assert_eq!(step(false, false, false, false), Step::Keep);
    }
}
