//! The settings search: an index of every row of every section (both
//! languages) and the matching over it. Pure.

use super::settings_layout::{
    CLIENT_H, CLIENT_W, Measure, SearchHit, Section, State, layout_in,
};
use super::settings::TransferView;
use crate::i18n::{Key, Lang, text};

/// What one row says in one language.
#[derive(Clone, Debug, PartialEq)]
pub struct Texts {
    pub section: String,
    pub card: Option<String>,
    pub label: String,
    pub desc: Option<String>,
}

/// One searchable row: where it lives, and its texts in the shown language
/// and (when the page has the same rows in both) the other one.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub section: Section,
    pub sticky: bool,
    pub order: usize,
    pub shown: Texts,
    pub other: Option<Texts>,
}

fn rows(s: &State, m: &dyn Measure, section: Section, sticky: bool, lang: Lang) -> Vec<Texts> {
    let clean = State {
        lang,
        sticky_page: sticky,
        arrange_edit: None,
        tile_form: None,
        drag: None,
        transfer: TransferView::Idle,
        transcript_choose: false,
        scroll: 0.0,
        search: None,
        ..s.clone()
    };
    let name = text(lang, section.key());
    layout_in(section, &clean, m, (CLIENT_W, CLIENT_H))
        .search_rows
        .into_iter()
        .map(|r| Texts {
            section: name.to_string(),
            card: r.card,
            label: r.label,
            desc: r.desc,
        })
        .collect()
}

/// Every row of every section, laid out clean (no editor, form, drag or
/// scroll), plus the sticky-notes page of Widget.
pub fn build_index(s: &State, m: &dyn Measure) -> Vec<Entry> {
    let other_lang = if s.lang == Lang::Id { Lang::En } else { Lang::Id };
    let pages = Section::ALL
        .into_iter()
        .map(|sec| (sec, false))
        .chain([(Section::Widgets, true)]);
    let mut out = Vec::new();
    for (section, sticky) in pages {
        let shown = rows(s, m, section, sticky, s.lang);
        let other = rows(s, m, section, sticky, other_lang);
        let paired = shown.len() == other.len();
        let mut other = other.into_iter();
        for (order, shown) in shown.into_iter().enumerate() {
            out.push(Entry {
                section,
                sticky,
                order,
                shown,
                other: if paired { other.next() } else { None },
            });
        }
    }
    out
}

fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn texts_of(e: &Entry) -> impl Iterator<Item = &Texts> {
    std::iter::once(&e.shown).chain(e.other.as_ref())
}

fn has(hay: &str, w: &str) -> bool {
    hay.to_lowercase().contains(w)
}

/// The "Gaya" row, for the looks it offers: its texts name none of them.
fn is_look(label: &str, w: &str) -> bool {
    [Lang::Id, Lang::En].iter().any(|l| {
        label == text(*l, Key::MascotLookLabel)
            && ["3D", text(*l, Key::MascotLookFur), text(*l, Key::MascotLookLamp)].iter().any(|t| has(t, w))
    })
}

fn matches(e: &Entry, ws: &[String]) -> bool {
    ws.iter().all(|w| {
        texts_of(e).any(|t| {
            has(&t.label, w)
                || t.desc.as_deref().is_some_and(|d| has(d, w))
                || t.card.as_deref().is_some_and(|c| has(c, w))
                || has(&t.section, w)
                || is_look(&t.label, w)
        })
    })
}

fn rank(e: &Entry, ws: &[String]) -> u8 {
    let labels = || texts_of(e).map(|t| t.label.to_lowercase());
    if labels().any(|l| l.starts_with(ws[0].as_str())) {
        0
    } else if labels().any(|l| {
        l.split_whitespace()
            .any(|lw| ws.iter().any(|w| lw.starts_with(w.as_str())))
    }) {
        1
    } else if labels().any(|l| ws.iter().any(|w| l.contains(w.as_str()))) {
        2
    } else if texts_of(e).any(|t| {
        ws.iter().any(|w| {
            has(&t.section, w) || t.card.as_deref().is_some_and(|c| has(c, w))
        })
    }) {
        3
    } else {
        4
    }
}

/// Indices into `index`, best first; a row that appears twice (same
/// section, page, card and label) is listed once. Empty for a blank query.
pub fn find(index: &[Entry], query: &str) -> Vec<usize> {
    let ws = words(query);
    if ws.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, usize)> = index
        .iter()
        .enumerate()
        .filter(|(_, e)| matches(e, &ws))
        .map(|(i, e)| (rank(e, &ws), i))
        .collect();
    found.sort_by_key(|&(r, _)| r);
    let mut seen = Vec::new();
    found
        .into_iter()
        .filter(|&(_, i)| {
            let e = &index[i];
            let key = (e.section, e.sticky, &e.shown.card, &e.shown.label);
            if seen.contains(&key) {
                false
            } else {
                seen.push(key);
                true
            }
        })
        .map(|(_, i)| i)
        .collect()
}

/// The result line for `e`: its texts, "Section › Card" as the place, and
/// the first query word marked in the label.
pub fn hit(e: &Entry, query: &str) -> SearchHit {
    let t = &e.shown;
    let place = match &t.card {
        Some(c) => format!("{} › {}", t.section, c),
        None => t.section.clone(),
    };
    let lower = t.label.to_lowercase();
    let mark = words(query).first().and_then(|w| {
        if lower.len() != t.label.len() {
            return None;
        }
        lower.find(w.as_str()).map(|at| at..at + w.len())
    });
    SearchHit {
        label: t.label.clone(),
        desc: t.desc.clone(),
        place,
        mark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrange::Node;
    use crate::i18n::{Key, Lang, text};
    use crate::ui::settings_layout::tests::base_for;
    use crate::tiles::CustomKind;
    use crate::ui::settings::TransferView;
    use crate::ui::settings_layout::{
        EditView, Estimate, Section, State, TileForm,
    };

    fn index(lang: Lang) -> Vec<Entry> {
        build_index(&base_for(lang), &Estimate)
    }

    fn shown_label(ix: &[Entry], i: usize) -> &str {
        &ix[i].shown.label
    }

    #[test]
    fn find_matches_label_desc_card_and_section() {
        let ix = index(Lang::Id);
        let font = text(Lang::Id, Key::UiFont);
        let hits = find(&ix, "font");
        assert!(hits.iter().any(|&i| shown_label(&ix, i) == font
            && ix[i].section == Section::Appearance));

        let width = text(Lang::Id, Key::NotchWidth);
        let hits = find(&ix, &text(Lang::Id, Key::GroupNotch).to_lowercase());
        assert!(hits.iter().any(|&i| shown_label(&ix, i) == width
            && ix[i].shown.card.as_deref() == Some(text(Lang::Id, Key::GroupNotch))));

        let about = text(Lang::Id, Key::SecAbout).to_lowercase();
        let hits = find(&ix, &about);
        assert!(!hits.is_empty());
        assert!(hits.iter().any(|&i| ix[i].section == Section::About));
    }

    #[test]
    fn find_ignores_case_and_extra_spaces() {
        let ix = index(Lang::Id);
        assert_eq!(find(&ix, "  NOTCH  lebar "), find(&ix, "notch lebar"));
        assert!(!find(&ix, "notch lebar").is_empty());
    }

    #[test]
    fn find_matches_the_other_language_and_shows_the_shown_one() {
        let ix = index(Lang::Id);
        let want = text(Lang::Id, Key::LyricsInNotch);
        let hits = find(&ix, "lyrics");
        assert!(hits.iter().any(|&i| shown_label(&ix, i) == want));
        let e = hits.iter().map(|&i| &ix[i]).find(|e| e.shown.label == want).unwrap();
        assert_eq!(e.other.as_ref().unwrap().label, text(Lang::En, Key::LyricsInNotch));
    }

    #[test]
    fn label_matches_rank_above_description_matches() {
        let ix = index(Lang::Id);
        let hits = find(&ix, "notch");
        let in_label = |i: usize| {
            let e = &ix[i];
            e.shown.label.to_lowercase().contains("notch")
                || e.other.as_ref().is_some_and(|o| o.label.to_lowercase().contains("notch"))
        };
        assert!(in_label(hits[0]));
        let first_other = hits.iter().position(|&i| !in_label(i)).expect("a non-label match");
        assert!(hits[first_other..].iter().all(|&i| !in_label(i)));
    }

    #[test]
    fn find_ranks_five_kinds_of_match_and_lists_a_repeated_row_once() {
        let entry = |order: usize, label: &str, card: Option<&str>, desc: Option<&str>| Entry {
            section: Section::General,
            sticky: false,
            order,
            shown: Texts {
                section: "Umum".into(),
                card: card.map(Into::into),
                label: label.into(),
                desc: desc.map(Into::into),
            },
            other: None,
        };
        // Worst first, so the order found is the ranking's, not the index's.
        let ix = [
            entry(0, "Else", None, Some("a zen text")),
            entry(1, "Other", Some("Zen card"), None),
            entry(2, "Frozenx", None, None),
            entry(3, "Quiet zen", None, None),
            entry(4, "Zen mode", None, None),
            entry(5, "Zen mode", None, None),
        ];
        assert_eq!(find(&ix, "zen"), [4, 3, 2, 1, 0]);
    }

    #[test]
    fn search_finds_the_mascots_look() {
        for lang in [Lang::Id, Lang::En] {
            let ix = index(lang);
            let want = text(lang, Key::MascotLookLabel);
            for query in ["gaya", "style", "3D", "bulu asli", "night light"] {
                let hits = find(&ix, query);
                assert!(
                    hits.iter().any(|&i| shown_label(&ix, i) == want && ix[i].section == Section::Cat),
                    "{lang:?} {query}"
                );
            }
        }
    }

    #[test]
    fn search_finds_the_setup_row() {
        for lang in [Lang::Id, Lang::En] {
            let ix = index(lang);
            let want = text(lang, Key::SetupRow);
            let hits = find(&ix, "setup");
            assert!(
                hits.iter()
                    .any(|&i| shown_label(&ix, i) == want && ix[i].section == Section::General),
                "{lang:?}"
            );
        }
    }

    #[test]
    fn blank_or_unknown_query_finds_nothing() {
        let ix = index(Lang::Id);
        assert!(find(&ix, "").is_empty());
        assert!(find(&ix, "   ").is_empty());
        assert!(find(&ix, "zzqx").is_empty());
    }

    #[test]
    fn index_has_the_sticky_page_rows() {
        let ix = index(Lang::Id);
        assert!(ix.iter().any(|e| e.sticky && e.section == Section::Widgets));
        assert!(ix.iter().any(|e| !e.sticky && e.section == Section::Widgets));
    }

    #[test]
    fn index_is_clean_whatever_the_window_shows() {
        let clean = index(Lang::Id);
        let busy = State {
            arrange_edit: Some(EditView {
                rename: false,
                root: Node::Leaf,
                selected: 0,
                name_ok: true,
            }),
            tile_form: Some(TileForm { kind: CustomKind::ALL[0], error: None }),
            sticky_page: true,
            transcript_choose: true,
            scroll: 40.0,
            transfer: TransferView::Idle,
            ..base_for(Lang::Id)
        };
        assert_eq!(build_index(&busy, &Estimate), clean);
    }

    #[test]
    fn hit_names_the_place_and_marks_the_match() {
        let ix = index(Lang::Id);
        let font = text(Lang::Id, Key::UiFont);
        let e = ix
            .iter()
            .find(|e| e.shown.label == font && e.section == Section::Appearance)
            .unwrap();
        let h = hit(e, "fo");
        assert_eq!(
            h.place,
            format!(
                "{} › {}",
                text(Lang::Id, Key::SecAppearance),
                text(Lang::Id, Key::GroupIsland)
            )
        );
        assert_eq!(h.mark, Some(0..2));
        assert_eq!(h.label, font);
    }
}
