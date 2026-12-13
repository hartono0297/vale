//! What a countdown card says at a given moment, and when its one island
//! notice is due. Pure: the island computes these on its 1 s tick.

use chrono::{NaiveDateTime, NaiveTime, TimeDelta};

use crate::i18n::{Key, Lang, editor_date, text, time_label};
use crate::widgets::countdown::model::Countdown;
use crate::widgets::sticky;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ahead,
    Today,
    Past,
}

/// The card's big number, the unit under it and the footer line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub number: String,
    pub unit: String,
    pub footer: String,
    pub phase: Phase,
}

/// `one` for 1, else `many` (only English differs).
fn unit(lang: Lang, n: i64, one: Key, many: Key) -> String {
    text(lang, if n == 1 { one } else { many }).to_owned()
}

fn counted(lang: Lang, n: i64, one: Key, many: Key, footer: String, phase: Phase) -> Label {
    Label {
        number: n.to_string(),
        unit: unit(lang, n, one, many),
        footer,
        phase,
    }
}

fn today(lang: Lang, unit: Key, footer: String) -> Label {
    Label {
        number: text(lang, Key::CountdownToday).to_owned(),
        unit: text(lang, unit).to_owned(),
        footer,
        phase: Phase::Today,
    }
}

/// Days, then hours, then minutes ahead; "Hari ini!" on the day; days since
/// afterwards. Days count calendar dates, so midnight moves them.
pub fn label(lang: Lang, c: &Countdown, now: NaiveDateTime) -> Label {
    let days = (c.date - now.date()).num_days();
    let date = editor_date(lang, c.date);
    if days < 0 {
        let footer = format!("{} {date}", text(lang, Key::CountdownEnded));
        let (one, many) = (Key::CountdownDayPast, Key::CountdownDaysPast);
        return counted(lang, -days, one, many, footer, Phase::Past);
    }
    let (one, many) = (Key::CountdownDayAhead, Key::CountdownDaysAhead);
    let Some(time) = c.time else {
        return if days == 0 {
            today(lang, Key::CountdownTheDay, date)
        } else {
            counted(lang, days, one, many, date, Phase::Ahead)
        };
    };
    let clock = time_label(lang, time);
    let day_word = if days == 0 { Key::CountdownTodayAt } else { Key::CountdownTomorrowAt };
    let near = format!("{}, {clock}", text(lang, day_word));
    let left = c.target() - now;
    if left <= TimeDelta::zero() {
        // Not a later day (that is past), so still the target day.
        today(lang, Key::CountdownArrived, near)
    } else if left >= TimeDelta::hours(24) {
        counted(lang, days, one, many, format!("{date} \u{b7} {clock}"), Phase::Ahead)
    } else if left >= TimeDelta::hours(1) {
        let (one, many) = (Key::CountdownHourAhead, Key::CountdownHoursAhead);
        counted(lang, left.num_hours(), one, many, near, Phase::Ahead)
    } else {
        // Rounded up, so the last seconds still read 1.
        let whole = left.num_minutes();
        let minutes = if left > TimeDelta::minutes(whole) { whole + 1 } else { whole };
        let (one, many) = (Key::CountdownMinuteAhead, Key::CountdownMinutesAhead);
        counted(lang, minutes, one, many, near, Phase::Ahead)
    }
}

/// When the notice shows: at its time, or at 09:00 on a date-only day.
pub fn notice_at(c: &Countdown) -> NaiveDateTime {
    let nine = NaiveTime::from_hms_opt(9, 0, 0).unwrap_or(NaiveTime::MIN);
    c.date.and_time(c.time.unwrap_or(nine))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    NotYet,
    Notify,
    /// Missed on its day (Vale was not running): marked without a notice.
    MarkSilently,
}

/// At most once: a notified countdown is never due again, whatever the clock
/// does; a missed one shows only while it is still the target day.
pub fn due(c: &Countdown, now: NaiveDateTime) -> Due {
    if c.notified || now < notice_at(c) {
        Due::NotYet
    } else if now.date() == c.date {
        Due::Notify
    } else {
        Due::MarkSilently
    }
}

/// `notified` after an edit: true only when its notice moment has passed, so
/// a date moved ahead gets a notice again.
pub fn notified_after_edit(c: &Countdown, now: NaiveDateTime) -> bool {
    notice_at(c) <= now
}

/// "Hari ini!", or "Sekarang · 17.00" with a time.
pub fn notice_body(lang: Lang, c: &Countdown) -> String {
    match c.time {
        None => text(lang, Key::CountdownToday).to_owned(),
        Some(t) => format!("{} \u{b7} {}", text(lang, Key::CountdownNow), time_label(lang, t)),
    }
}

/// "3 di desktop" / "3 on desktop", worded as for the notes.
pub fn on_desktop(lang: Lang, n: usize) -> String {
    sticky::on_desktop_label(lang, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn at(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32) -> NaiveDateTime {
        day(y, m, d).and_hms_opt(h, mi, s).unwrap()
    }

    /// The tests' usual now: 2026-12-11 10:00.
    fn now() -> NaiveDateTime {
        at(2026, 12, 11, 10, 0, 0)
    }

    fn cd(date: NaiveDate, time: Option<(u32, u32)>) -> Countdown {
        Countdown {
            date,
            time: time.map(|(h, m)| NaiveTime::from_hms_opt(h, m, 0).unwrap()),
            ..Countdown::fresh("c1-1".into(), date)
        }
    }

    fn parts(l: &Label) -> (&str, &str, &str, Phase) {
        (&l.number, &l.unit, &l.footer, l.phase)
    }

    #[test]
    fn label_date_only_days_ahead() {
        assert_eq!(day(2026, 12, 23).weekday(), Weekday::Wed);
        let c = cd(day(2026, 12, 23), None);
        assert_eq!(
            parts(&label(Lang::Id, &c, now())),
            ("12", "hari lagi", "Rab, 23 Des 2026", Phase::Ahead)
        );
        assert_eq!(
            parts(&label(Lang::En, &c, now())),
            ("12", "days to go", "Wed, 23 Dec 2026", Phase::Ahead)
        );
    }

    #[test]
    fn label_one_day_is_singular_in_english() {
        let c = cd(day(2026, 12, 12), None);
        assert_eq!(label(Lang::En, &c, now()).unit, "day to go");
        assert_eq!(label(Lang::Id, &c, now()).unit, "hari lagi");
    }

    #[test]
    fn label_date_only_today() {
        let c = cd(day(2026, 12, 11), None);
        let l = label(Lang::Id, &c, now());
        assert_eq!(
            parts(&l),
            ("Hari ini!", "tepat hari H", "Jum, 11 Des 2026", Phase::Today)
        );
        let l = label(Lang::En, &c, at(2026, 12, 11, 23, 59, 0));
        assert_eq!((l.number.as_str(), l.unit.as_str()), ("Today!", "it's the day"));
    }

    #[test]
    fn label_timed_over_a_day() {
        let c = cd(day(2026, 12, 13), Some((9, 0)));
        let l = label(Lang::Id, &c, at(2026, 12, 11, 10, 0, 0));
        assert_eq!((l.number.as_str(), l.unit.as_str(), l.phase), ("2", "hari lagi", Phase::Ahead));
        assert!(l.footer.ends_with(" · 09.00"), "{}", l.footer);
        assert_eq!(l.footer, "Min, 13 Des 2026 · 09.00");
        assert_eq!(label(Lang::En, &c, now()).footer, "Sun, 13 Dec 2026 · 09:00");
    }

    #[test]
    fn label_timed_hours() {
        let c = cd(day(2026, 12, 11), Some((17, 0)));
        assert_eq!(
            parts(&label(Lang::Id, &c, at(2026, 12, 11, 11, 20, 0))),
            ("5", "jam lagi", "Hari ini, 17.00", Phase::Ahead)
        );
        assert_eq!(
            parts(&label(Lang::En, &c, at(2026, 12, 11, 15, 30, 0))),
            ("1", "hour to go", "Today, 17:00", Phase::Ahead)
        );
        let c = cd(day(2026, 12, 12), Some((9, 0)));
        let l = label(Lang::Id, &c, at(2026, 12, 11, 20, 0, 0));
        assert_eq!(parts(&l), ("13", "jam lagi", "Besok, 09.00", Phase::Ahead));
        let l = label(Lang::En, &c, at(2026, 12, 11, 20, 0, 0));
        assert_eq!((l.unit.as_str(), l.footer.as_str()), ("hours to go", "Tomorrow, 09:00"));
    }

    #[test]
    fn label_timed_minutes_round_up() {
        let c = cd(day(2026, 12, 11), Some((17, 0)));
        let l = label(Lang::Id, &c, at(2026, 12, 11, 16, 59, 30));
        assert_eq!(parts(&l), ("1", "menit lagi", "Hari ini, 17.00", Phase::Ahead));
        assert_eq!(label(Lang::En, &c, at(2026, 12, 11, 16, 59, 30)).unit, "minute to go");
        let l = label(Lang::Id, &c, at(2026, 12, 11, 16, 20, 0));
        assert_eq!((l.number.as_str(), l.unit.as_str()), ("40", "menit lagi"));
        assert_eq!(label(Lang::En, &c, at(2026, 12, 11, 16, 20, 0)).unit, "minutes to go");
        // Under a millisecond left still reads 1, never 0.
        let nearly = day(2026, 12, 11).and_hms_nano_opt(16, 59, 59, 999_999_500).unwrap();
        assert_eq!(label(Lang::Id, &c, nearly).number, "1");
    }

    #[test]
    fn label_timed_arrived_same_day() {
        let c = cd(day(2026, 12, 11), Some((17, 0)));
        for now in [at(2026, 12, 11, 17, 0, 0), at(2026, 12, 11, 23, 59, 0)] {
            assert_eq!(
                parts(&label(Lang::Id, &c, now)),
                ("Hari ini!", "sudah tiba", "Hari ini, 17.00", Phase::Today)
            );
            assert_eq!(label(Lang::En, &c, now).unit, "it's time");
        }
    }

    #[test]
    fn label_past() {
        assert_eq!(day(2026, 12, 8).weekday(), Weekday::Tue);
        let c = cd(day(2026, 12, 8), None);
        assert_eq!(
            parts(&label(Lang::Id, &c, now())),
            ("3", "hari lewat", "Selesai Sel, 8 Des 2026", Phase::Past)
        );
        assert_eq!(
            parts(&label(Lang::En, &c, now())),
            ("3", "days ago", "Ended Tue, 8 Dec 2026", Phase::Past)
        );
        let c = cd(day(2026, 12, 10), Some((23, 30)));
        let l = label(Lang::Id, &c, at(2026, 12, 11, 0, 10, 0));
        assert_eq!((l.number.as_str(), l.phase), ("1", Phase::Past));
        assert_eq!(label(Lang::En, &c, at(2026, 12, 11, 0, 10, 0)).unit, "day ago");
    }

    #[test]
    fn label_across_month_and_year() {
        let c = cd(day(2027, 1, 1), None);
        let l = label(Lang::Id, &c, at(2026, 12, 31, 22, 0, 0));
        assert_eq!((l.number.as_str(), l.phase), ("1", Phase::Ahead));
        let c = cd(day(2027, 3, 1), None);
        let l = label(Lang::Id, &c, at(2027, 2, 28, 10, 0, 0));
        assert_eq!(l.number, "1");
    }

    #[test]
    fn due_date_only_waits_for_nine() {
        let c = cd(day(2026, 12, 11), None);
        assert_eq!(due(&c, at(2026, 12, 11, 8, 59, 0)), Due::NotYet);
        assert_eq!(due(&c, at(2026, 12, 11, 9, 0, 0)), Due::Notify);
        assert_eq!(due(&c, at(2026, 12, 11, 23, 59, 0)), Due::Notify);
        assert_eq!(notice_at(&c), at(2026, 12, 11, 9, 0, 0));
    }

    #[test]
    fn due_timed() {
        let c = cd(day(2026, 12, 11), Some((17, 0)));
        assert_eq!(due(&c, at(2026, 12, 11, 16, 59, 0)), Due::NotYet);
        assert_eq!(due(&c, at(2026, 12, 11, 17, 0, 0)), Due::Notify);
        assert_eq!(notice_at(&c), at(2026, 12, 11, 17, 0, 0));
    }

    #[test]
    fn due_missed_day_is_silent() {
        let c = cd(day(2026, 12, 10), None);
        assert_eq!(due(&c, now()), Due::MarkSilently);
        let c = cd(day(2026, 12, 10), Some((23, 30)));
        assert_eq!(due(&c, now()), Due::MarkSilently);
    }

    #[test]
    fn due_never_twice() {
        let mut c = cd(day(2026, 12, 11), Some((17, 0)));
        c.notified = true;
        for now in [
            at(2026, 12, 11, 17, 0, 0),
            at(2026, 12, 11, 23, 0, 0),
            at(2026, 12, 12, 10, 0, 0),
            // The clock moved back before the target.
            at(2026, 12, 11, 8, 0, 0),
        ] {
            assert_eq!(due(&c, now), Due::NotYet, "{now}");
        }
    }

    #[test]
    fn notified_after_edit_rules() {
        let at15 = at(2026, 12, 11, 15, 0, 0);
        assert!(!notified_after_edit(&cd(day(2026, 12, 12), None), at15));
        assert!(notified_after_edit(&cd(day(2026, 12, 11), None), at15));
        assert!(!notified_after_edit(&cd(day(2026, 12, 11), Some((18, 0))), at15));
    }

    #[test]
    fn notice_body_texts() {
        let plain = cd(day(2026, 12, 11), None);
        assert_eq!(notice_body(Lang::Id, &plain), "Hari ini!");
        assert_eq!(notice_body(Lang::En, &plain), "Today!");
        let timed = cd(day(2026, 12, 11), Some((17, 0)));
        assert_eq!(notice_body(Lang::Id, &timed), "Sekarang · 17.00");
        assert_eq!(notice_body(Lang::En, &timed), "Now · 17:00");
    }

    #[test]
    fn on_desktop_reads_like_the_notes() {
        assert_eq!(on_desktop(Lang::Id, 3), "3 di desktop");
        assert_eq!(on_desktop(Lang::En, 1), "1 on desktop");
    }
}
