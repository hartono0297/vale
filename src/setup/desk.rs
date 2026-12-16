//! Pure geometry of the setup desk, its notch, the panel tiles and the card.
//! All measurements are in dip (96 DPI).

use super::layout::{Rect, TITLE_H, WIN_H, WIN_W};

pub const NOTCH_W: f32 = 230.0;
pub const NOTCH_H: f32 = 42.0;
pub const OPEN_W: f32 = 340.0;
pub const PILL_DY: f32 = 8.0;
/// Tile height in the desk notch's open panel. Kept at 36 dip (not the
/// mockup's 42) so a three-row pill panel still clears the Done card.
pub const TILE: f32 = 36.0;
pub const TILE_GAP: f32 = 6.0;
pub const COLS: usize = 5;

pub const CARD_SIDE: f32 = 20.0;
pub const CARD_BOTTOM: f32 = 14.0;
pub const CARD_PAD_X: f32 = 18.0;
pub const CARD_PAD_TOP: f32 = 16.0;
pub const CARD_PAD_BOTTOM: f32 = 14.0;
pub const CARD_R: f32 = 14.0;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Number of tile rows needed for `pages` items in the open panel (at least 1).
pub fn rows(pages: usize) -> usize {
    pages.div_ceil(COLS).max(1)
}

/// The desk notch rect, centred on the window. `pill` and `open` are 0..=1 so
/// the same function gives both the resting hit rect and mid-animation frames.
pub fn notch_rect(pill: f32, open: f32, rows: usize) -> Rect {
    let w = lerp(NOTCH_W, OPEN_W, open);
    let h = NOTCH_H + open * (rows as f32 * (TILE + TILE_GAP) + 10.0);
    Rect {
        x: (WIN_W - w) * 0.5,
        y: TITLE_H + PILL_DY * pill,
        w,
        h,
    }
}

/// `(top, bottom)` corner radii of the desk notch. Notch has square top
/// corners and bottom `16..22`; Pill is fully round closed (`h / 2`) and `22`
/// open. Both are capped at `r.h / 2`.
pub fn notch_radii(pill: f32, open: f32, r: Rect) -> (f32, f32) {
    let cap = r.h * 0.5;
    let pill_r = lerp(NOTCH_H * 0.5, 22.0, open);
    let top = lerp(0.0, pill_r, pill).min(cap);
    let bottom = lerp(lerp(16.0, 22.0, open), pill_r, pill).min(cap);
    (top, bottom)
}

/// Rect of tile `i` (0-based, five columns) inside an open `notch`.
pub fn tile_rect(notch: Rect, i: usize) -> Rect {
    let col = (i % COLS) as f32;
    let row = (i / COLS) as f32;
    let w = (notch.w - 20.0 - (COLS - 1) as f32 * TILE_GAP) / COLS as f32;
    Rect {
        x: notch.x + 10.0 + col * (w + TILE_GAP),
        y: notch.y + NOTCH_H + 2.0 + row * (TILE + TILE_GAP),
        w,
        h: TILE,
    }
}

/// Mascot slot inside the top bar of the desk notch.
pub fn mascot_rect(notch: Rect) -> Rect {
    Rect {
        x: notch.x + 10.0,
        y: notch.y + 4.0,
        w: 34.0,
        h: 34.0,
    }
}

/// Right-aligned clock text box inside the top bar of the desk notch.
pub fn clock_rect(notch: Rect) -> Rect {
    Rect {
        x: notch.right() - 14.0 - 60.0,
        y: notch.y,
        w: 60.0,
        h: NOTCH_H,
    }
}

/// The small up-arrow hint below the closed notch on screen 0.
pub fn arrow_rect() -> Rect {
    Rect {
        x: WIN_W * 0.5 - 9.0,
        y: TITLE_H + 58.0,
        w: 18.0,
        h: 18.0,
    }
}

/// The two faint decorative window outlines on the desk background.
pub fn windows() -> [Rect; 2] {
    [
        Rect { x: 28.0, y: TITLE_H + 96.0, w: 250.0, h: 170.0 },
        Rect { x: WIN_W - 34.0 - 210.0, y: TITLE_H + 120.0, w: 210.0, h: 140.0 },
    ]
}

/// The floating question card anchored `CARD_BOTTOM` above the window bottom.
pub fn card_rect(h: f32) -> Rect {
    Rect {
        x: CARD_SIDE,
        y: WIN_H - CARD_BOTTOM - h,
        w: WIN_W - 2.0 * CARD_SIDE,
        h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closed_notch_hangs_centred_from_the_desk() {
        let r = notch_rect(0.0, 0.0, 2);
        assert_eq!((r.x, r.y, r.w, r.h), (205.0, TITLE_H, 230.0, 42.0));
        assert_eq!(notch_rect(1.0, 0.0, 2).y, TITLE_H + 8.0);
        assert_eq!(notch_radii(0.0, 0.0, r), (0.0, 16.0));
        assert_eq!(notch_radii(1.0, 0.0, r), (21.0, 21.0));
    }

    #[test]
    fn the_open_panel_grows_by_its_rows() {
        let r = notch_rect(0.0, 1.0, 2);
        assert_eq!((r.x, r.w, r.h), (150.0, 340.0, 42.0 + 2.0 * 42.0 + 10.0));
        assert_eq!(
            notch_rect(1.0, 1.0, 3).bottom(),
            TITLE_H + 8.0 + 42.0 + 3.0 * 42.0 + 10.0
        );
        let half = notch_rect(0.0, 0.5, 2);
        assert!(half.w > 230.0 && half.w < 340.0);
        assert_eq!([rows(0), rows(5), rows(6), rows(15)], [1, 1, 2, 3]);
    }

    #[test]
    fn tiles_fill_five_columns_inside_the_panel() {
        let r = notch_rect(0.0, 1.0, 3);
        let tiles: Vec<Rect> = (0..15).map(|i| tile_rect(r, i)).collect();
        assert_eq!(tiles[0], Rect { x: r.x + 10.0, y: r.y + 44.0, w: 59.2, h: 36.0 });
        assert!((tiles[6].x - (r.x + 10.0 + 65.2)).abs() < 0.01, "{:?}", tiles[6]);
        assert_eq!(tiles[0].y, tiles[4].y);
        assert!(tiles[5].y > tiles[4].y);
        for t in &tiles {
            assert!(
                t.x >= r.x && t.right() <= r.right() + 0.01 && t.bottom() <= r.bottom(),
                "{t:?}"
            );
        }
    }

    #[test]
    fn the_card_floats_above_the_bottom() {
        let c = card_rect(300.0);
        assert_eq!((c.x, c.w, c.bottom()), (20.0, 600.0, WIN_H - 14.0));
        assert_eq!(arrow_rect(), Rect { x: 311.0, y: TITLE_H + 58.0, w: 18.0, h: 18.0 });
        assert!(arrow_rect().y > notch_rect(1.0, 0.0, 1).bottom());
    }

    #[test]
    fn notch_parts_radii_and_desk_windows_stay_in_bounds() {
        let closed = notch_rect(0.0, 0.0, 2);
        let mascot = mascot_rect(closed);
        let clock = clock_rect(closed);
        assert_eq!((mascot.x, mascot.y, mascot.w, mascot.h), (closed.x + 10.0, closed.y + 4.0, 34.0, 34.0));
        assert_eq!((clock.x, clock.y, clock.w, clock.h), (closed.right() - 74.0, closed.y, 60.0, NOTCH_H));
        assert!(mascot.right() < clock.x);

        let open_notch = notch_rect(0.0, 1.0, 2);
        assert_eq!(notch_radii(0.0, 1.0, open_notch), (0.0, 22.0));
        let open_pill = notch_rect(1.0, 1.0, 2);
        assert_eq!(notch_radii(1.0, 1.0, open_pill), (22.0, 22.0));
        let mid_pill = notch_rect(1.0, 0.5, 2);
        let (mid_top, mid_bot) = notch_radii(1.0, 0.5, mid_pill);
        assert_eq!((mid_top, mid_bot), (21.5, 21.5));
        assert!(mid_bot <= mid_pill.h * 0.5);

        let wins = windows();
        assert_eq!(wins[0], Rect { x: 28.0, y: TITLE_H + 96.0, w: 250.0, h: 170.0 });
        assert_eq!(wins[1], Rect { x: WIN_W - 34.0 - 210.0, y: TITLE_H + 120.0, w: 210.0, h: 140.0 });
        for w in wins {
            assert!(w.x >= 0.0 && w.y >= TITLE_H && w.right() <= WIN_W && w.bottom() <= WIN_H);
        }
    }
}
