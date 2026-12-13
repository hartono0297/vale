//! The one island notice a countdown gets when it arrives: an ordinary timed
//! notice with the close button; a click only dismisses it.

use crate::i18n::{Key, Lang, text};
use crate::model::{Notice, NoticeKind};
use crate::widgets::countdown::label::notice_body;
use crate::widgets::countdown::model::Countdown;

/// "Rilis" over "Sekarang · 17.00", from "Hitung mundur".
pub fn notice(lang: Lang, c: &Countdown) -> Notice {
    Notice {
        key: format!("vale-countdown-{}", c.id),
        source: text(lang, Key::CountdownName).to_owned(),
        title: c.shown_title(lang),
        body: notice_body(lang, c),
        kind: NoticeKind::Countdown { id: c.id.clone() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};

    #[test]
    fn notice_fields() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let mut c = Countdown::fresh("c-1-1".into(), today);
        c.title = "Rilis".into();
        c.time = NaiveTime::from_hms_opt(17, 0, 0);
        let n = notice(Lang::Id, &c);
        assert_eq!(n.key, "vale-countdown-c-1-1");
        assert_eq!(n.source, "Hitung mundur");
        assert_eq!(n.title, "Rilis");
        assert_eq!(n.body, "Sekarang \u{b7} 17.00");
        assert_eq!(n.kind, NoticeKind::Countdown { id: "c-1-1".into() });
        c.title = String::new();
        assert_eq!(notice(Lang::Id, &c).title, "Hitung mundur");
        assert_eq!(notice(Lang::En, &c).title, "Countdown");
    }
}
