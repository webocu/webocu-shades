//! The wall clock for the schedule. The TV's UTC offset comes from its system service when the app can
//! read it (a jailed app may not see the zone file); otherwise from localtime_r.

use std::time::{SystemTime, UNIX_EPOCH};

/// The hour and the minute `secs` after the epoch, `offset_min` minutes east of UTC, as minutes since
/// midnight.
pub fn minute_of_day(secs: i64, offset_min: i32) -> u32 {
    let t = secs + offset_min as i64 * 60;
    (t.rem_euclid(86_400) / 60) as u32
}

pub fn utc_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// The offset localtime_r reports for now, in minutes east of UTC.
pub fn libc_offset() -> i32 {
    unsafe {
        let t = utc_now() as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return 0;
        }
        (tm.tm_gmtoff / 60) as i32
    }
}

/// Minutes since local midnight now.
pub fn now(offset_min: Option<i32>) -> u32 {
    minute_of_day(utc_now(), offset_min.unwrap_or_else(libc_offset))
}

/// "21:00" for 1260.
pub fn hhmm(minutes: i64) -> String {
    let m = minutes.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minutes() {
        // 2026-12-11 20:59:30 UTC
        let t = 1_797_022_770;
        assert_eq!(minute_of_day(t, 0), 20 * 60 + 59);
        assert_eq!(minute_of_day(t, 60), 21 * 60 + 59);
        assert_eq!(minute_of_day(t, 180), 23 * 60 + 59);
        assert_eq!(minute_of_day(t, 240), 59, "past midnight");
        assert_eq!(minute_of_day(t, -21 * 60), 23 * 60 + 59, "west of UTC, the day before");
        assert_eq!(hhmm(1260), "21:00");
        assert_eq!(hhmm(5), "00:05");
        assert_eq!(hhmm(1440 + 420), "07:00");
    }
}
