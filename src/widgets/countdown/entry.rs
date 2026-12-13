//! What the editor popover holds while it is open: the title being typed, the
//! date, the time (or none) and the paper. All the stepping is here, pure and
//! tested; `pop.rs` only draws it and routes the pointer and the keys.

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};

use crate::widgets::countdown::model::{Countdown, clip_title};
use crate::widgets::sticky::Paper;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub title: String,
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    pub paper: Paper,
}

/// How many days `month` of `year` has.
fn days_in(year: i32, month: u32) -> u32 {
    (28..=31).rev().find(|&d| NaiveDate::from_ymd_opt(year, month, d).is_some()).unwrap_or(28)
}

/// `year`-`month`-`day`, the day cut to the month's length.
fn clamped(year: i32, month: u32, day: u32) -> NaiveDate {
    let day = day.min(days_in(year, month));
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(NaiveDate::MIN)
}

/// The time a switched-on "Pakai jam" starts at.
const FIRST_TIME: (u32, u32) = (9, 0);
/// The minute stepper's step.
const MINUTE_STEP: i32 = 5;

impl Draft {
    pub fn of(c: &Countdown) -> Draft {
        Draft { title: c.title.clone(), date: c.date, time: c.time, paper: c.paper }
    }

    /// The day moved by `by`, round the month (the month and year stay).
    pub fn step_day(&mut self, by: i32) {
        let len = days_in(self.date.year(), self.date.month()) as i32;
        let day = (self.date.day() as i32 - 1 + by).rem_euclid(len) as u32 + 1;
        self.date = clamped(self.date.year(), self.date.month(), day);
    }

    /// The month moved by `by`, round the year (December to January keeps
    /// the year); the day is cut to the new month's length.
    pub fn step_month(&mut self, by: i32) {
        let month = (self.date.month0() as i32 + by).rem_euclid(12) as u32 + 1;
        self.date = clamped(self.date.year(), month, self.date.day());
    }

    /// The year moved by `by`, kept within last year and ten years ahead of
    /// `this_year`; 29 February becomes the 28th in a common year.
    pub fn step_year(&mut self, by: i32, this_year: i32) {
        let year = (self.date.year() + by).clamp(this_year - 1, this_year + 10);
        self.date = clamped(year, self.date.month(), self.date.day());
    }

    /// "Pakai jam": on starts at 09:00 when there is no time yet; off drops it.
    pub fn set_use_time(&mut self, on: bool) {
        self.time = match (on, self.time) {
            (false, _) => None,
            (true, Some(t)) => Some(t),
            (true, None) => NaiveTime::from_hms_opt(FIRST_TIME.0, FIRST_TIME.1, 0),
        };
    }

    /// The hour moved by `by`, round the clock (the date does not move).
    pub fn step_hour(&mut self, by: i32) {
        let Some(t) = self.time else { return };
        let hour = (t.hour() as i32 + by).rem_euclid(24) as u32;
        self.time = NaiveTime::from_hms_opt(hour, t.minute(), 0);
    }

    /// The minute moved by `by` steps of 5, round the hour (the hour stays).
    /// A minute off the grid first snaps to it in the direction of the step.
    pub fn step_minute(&mut self, by: i32) {
        let Some(t) = self.time else { return };
        let m = t.minute() as i32;
        let base = if by < 0 { (m + MINUTE_STEP - 1) / MINUTE_STEP } else { m / MINUTE_STEP } * MINUTE_STEP;
        let minute = (base + by * MINUTE_STEP).rem_euclid(60) as u32;
        self.time = NaiveTime::from_hms_opt(t.hour(), minute, 0);
    }

    /// Writes the draft into `c`; the title through `clip_title`.
    pub fn apply_to(&self, c: &mut Countdown) {
        c.title = clip_title(&self.title);
        c.date = self.date;
        c.time = self.time;
        c.paper = self.paper;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn hm(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn draft(date: NaiveDate) -> Draft {
        Draft { title: String::new(), date, time: None, paper: Paper::Krem }
    }

    #[test]
    fn entry_month_end_clamps() {
        let mut a = draft(d(2026, 1, 31));
        a.step_month(1);
        assert_eq!(a.date, d(2026, 2, 28));
        let mut b = draft(d(2028, 1, 31));
        b.step_month(1);
        assert_eq!(b.date, d(2028, 2, 29), "a leap year keeps the 29th");
        // December wraps to January of the same year, and back.
        let mut c = draft(d(2026, 12, 15));
        c.step_month(1);
        assert_eq!(c.date, d(2026, 1, 15));
        c.step_month(-1);
        assert_eq!(c.date, d(2026, 12, 15));
        let mut e = draft(d(2026, 3, 31));
        e.step_month(-13);
        assert_eq!(e.date, d(2026, 2, 28));
    }

    #[test]
    fn entry_leap_day_year_step() {
        let mut a = draft(d(2028, 2, 29));
        a.step_year(1, 2026);
        assert_eq!(a.date, d(2029, 2, 28));
        let mut b = draft(d(2028, 2, 29));
        b.step_year(4, 2026);
        assert_eq!(b.date, d(2032, 2, 29), "another leap year keeps it");
    }

    #[test]
    fn entry_year_range() {
        let mut a = draft(d(2026, 6, 1));
        a.step_year(-5, 2026);
        assert_eq!(a.date, d(2025, 6, 1));
        let mut b = draft(d(2026, 6, 1));
        b.step_year(20, 2026);
        assert_eq!(b.date, d(2036, 6, 1));
        b.step_year(1, 2026);
        assert_eq!(b.date, d(2036, 6, 1), "stays at the top");
    }

    #[test]
    fn entry_day_wraps_in_month() {
        let mut a = draft(d(2026, 2, 28));
        a.step_day(1);
        assert_eq!(a.date, d(2026, 2, 1));
        a.step_day(-1);
        assert_eq!(a.date, d(2026, 2, 28));
        let mut b = draft(d(2026, 1, 30));
        b.step_day(3);
        assert_eq!(b.date, d(2026, 1, 2), "the month and year stay");
        b.step_day(-33);
        assert_eq!(b.date, d(2026, 1, 31));
    }

    #[test]
    fn entry_time_steps() {
        let mut a = draft(d(2026, 12, 23));
        a.step_hour(1);
        a.step_minute(1);
        assert_eq!(a.time, None, "no time, nothing to step");
        a.set_use_time(true);
        assert_eq!(a.time, Some(hm(9, 0)));
        a.step_minute(-1);
        assert_eq!(a.time, Some(hm(9, 55)), "wraps within the hour");
        a.step_minute(1);
        assert_eq!(a.time, Some(hm(9, 0)));
        a.time = Some(hm(23, 40));
        a.step_hour(1);
        assert_eq!(a.time, Some(hm(0, 40)));
        a.step_hour(-1);
        assert_eq!(a.time, Some(hm(23, 40)));
        // A time off the 5-minute grid snaps to it.
        a.time = Some(hm(10, 3));
        a.step_minute(1);
        assert_eq!(a.time, Some(hm(10, 5)));
        a.time = Some(hm(10, 3));
        a.step_minute(-1);
        assert_eq!(a.time, Some(hm(10, 0)));
        // Switching on again keeps a time already there.
        a.set_use_time(true);
        assert_eq!(a.time, Some(hm(10, 0)));
        a.set_use_time(false);
        assert_eq!(a.time, None);
        assert_eq!(a.date, d(2026, 12, 23), "the date never moves");
    }

    #[test]
    fn entry_apply_clips_title() {
        let today = d(2026, 12, 11);
        let mut c = Countdown::fresh("c1-1".into(), today);
        c.monitor = "m".into();
        c.notified = true;
        let mut a = Draft::of(&c);
        assert_eq!(a.date, d(2026, 12, 18));
        assert_eq!((a.time, a.paper), (None, Paper::Krem));
        a.title = "x".repeat(60);
        a.date = d(2027, 1, 5);
        a.time = Some(hm(17, 0));
        a.paper = Paper::Sage;
        a.apply_to(&mut c);
        assert_eq!(c.title.chars().count(), 40);
        assert_eq!((c.date, c.time, c.paper), (d(2027, 1, 5), Some(hm(17, 0)), Paper::Sage));
        // What the draft does not hold stays.
        assert_eq!((c.id.as_str(), c.monitor.as_str(), c.notified), ("c1-1", "m", true));
        assert_eq!(Draft::of(&c).title, c.title);
    }
}
