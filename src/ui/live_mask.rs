//! Alpha masks for live glass. The island's drawn pixels become a set of
//! rectangles that clip the compositor's backdrop, so the glass never shows
//! outside the shape. Pure data, no Win32 calls.

/// Per row, sorted non-overlapping half-open runs of x where alpha > 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    w: u32,
    h: u32,
    rows: Vec<Vec<(u32, u32)>>,
}

type Runs = Vec<(u32, u32)>;

fn row_runs(bgra: &[u8], w: u32, y: u32) -> Runs {
    let mut runs = Vec::new();
    let base = (y * w * 4) as usize;
    let mut start: Option<u32> = None;
    for x in 0..w {
        let on = bgra[base + (x * 4 + 3) as usize] > 0;
        match (on, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                runs.push((s, x));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        runs.push((s, w));
    }
    runs
}

fn merge(mut runs: Runs) -> Runs {
    runs.sort_unstable();
    let mut out: Runs = Vec::with_capacity(runs.len());
    for (a, b) in runs {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

fn flush(out: &mut Vec<(i32, i32, i32, i32)>, top: usize, bottom: usize, runs: &Runs) {
    for &(a, b) in runs {
        out.push((a as i32, top as i32, b as i32, bottom as i32));
    }
}

impl Mask {
    pub fn empty(w: u32, h: u32) -> Mask {
        Mask { w, h, rows: vec![Vec::new(); h as usize] }
    }

    /// Premultiplied BGRA, stride `w * 4`, top-down.
    pub fn from_bgra(bgra: &[u8], w: u32, h: u32) -> Mask {
        let rows = (0..h).map(|y| row_runs(bgra, w, y)).collect();
        Mask { w, h, rows }
    }

    /// Rebuilds rows `top..bottom` from a full frame, leaving the others.
    pub fn update_rows(&mut self, bgra: &[u8], top: u32, bottom: u32) {
        for y in top.min(self.h)..bottom.min(self.h) {
            self.rows[y as usize] = row_runs(bgra, self.w, y);
        }
    }

    /// Widens every run by one pixel left and right and unions each row with
    /// the one above, so the mask covers the next frame's one-pixel motion.
    pub fn grown(&self) -> Mask {
        let wide: Vec<Runs> = self
            .rows
            .iter()
            .map(|r| r.iter().map(|&(a, b)| (a.saturating_sub(1), (b + 1).min(self.w))).collect())
            .collect();
        let rows = (0..self.h as usize)
            .map(|y| {
                let mut runs = wide[y].clone();
                if y > 0 {
                    runs.extend_from_slice(&wide[y - 1]);
                }
                merge(runs)
            })
            .collect();
        Mask { w: self.w, h: self.h, rows }
    }

    /// Row-wise union of two masks of the same size.
    pub fn union(&self, other: &Mask) -> Mask {
        let rows = self
            .rows
            .iter()
            .zip(&other.rows)
            .map(|(a, b)| merge(a.iter().chain(b).copied().collect()))
            .collect();
        Mask { w: self.w, h: self.h, rows }
    }

    /// `(left, top, right, bottom)` rectangles covering exactly the mask.
    /// Identical consecutive rows merge into one taller rectangle.
    pub fn rects(&self) -> Vec<(i32, i32, i32, i32)> {
        let mut out = Vec::new();
        let mut open: Option<(usize, &Runs)> = None;
        for (y, row) in self.rows.iter().enumerate() {
            match open {
                Some((_, prev)) if prev == row => {}
                _ => {
                    if let Some((top, prev)) = open {
                        flush(&mut out, top, y, prev);
                    }
                    open = Some((y, row));
                }
            }
        }
        if let Some((top, prev)) = open {
            flush(&mut out, top, self.rows.len(), prev);
        }
        out
    }

    /// Width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|r| r.is_empty())
    }

    /// True when every run of `other` is covered by this mask.
    #[cfg(test)]
    pub fn contains(&self, other: &Mask) -> bool {
        self.rows.iter().zip(&other.rows).all(|(mine, theirs)| {
            theirs.iter().all(|&(a, b)| mine.iter().any(|&(c, d)| c <= a && b <= d))
        })
    }
}

/// The part of the surface to upload: the whole of it without a plan rect,
/// otherwise that rect clamped to the surface.
pub fn upload_rect(plan_rect: Option<(i32, i32, i32, i32)>, w: i32, h: i32) -> (i32, i32, i32, i32) {
    match plan_rect {
        None => (0, 0, w, h),
        Some((l, t, r, b)) => (l.clamp(0, w), t.clamp(0, h), r.clamp(0, w), b.clamp(0, h)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(w: u32, h: u32, on: &[(u32, u32)]) -> Vec<u8> {
        let mut v = vec![0u8; (w * h * 4) as usize];
        for &(x, y) in on { v[((y * w + x) * 4 + 3) as usize] = 1; }
        v
    }
    #[test] fn runs_cover_alpha_above_zero_only() {
        let m = Mask::from_bgra(&px(5, 2, &[(1, 0), (2, 0), (4, 1)]), 5, 2);
        assert_eq!(m.rects(), vec![(1, 0, 3, 1), (4, 1, 5, 2)]);
    }
    #[test] fn identical_rows_merge_into_one_rect() {
        let m = Mask::from_bgra(&px(3, 3, &[(1,0),(1,1),(1,2)]), 3, 3);
        assert_eq!(m.rects(), vec![(1, 0, 2, 3)]);
    }
    #[test] fn grown_widens_one_px_and_drops_one_row() {
        let g = Mask::from_bgra(&px(5, 3, &[(2, 0)]), 5, 3).grown();
        assert_eq!(g.rects(), vec![(1, 0, 4, 2)]);
    }
    #[test] fn grown_clamps_at_the_edges() {
        let g = Mask::from_bgra(&px(2, 1, &[(0, 0), (1, 0)]), 2, 1).grown();
        assert_eq!(g.rects(), vec![(0, 0, 2, 1)]);
    }
    #[test] fn union_keeps_both_frames() {
        let a = Mask::from_bgra(&px(4, 1, &[(0, 0)]), 4, 1);
        let b = Mask::from_bgra(&px(4, 1, &[(3, 0)]), 4, 1);
        assert_eq!(a.union(&b).rects(), vec![(0, 0, 1, 1), (3, 0, 4, 1)]);
        assert!(a.union(&b).contains(&a) && !a.contains(&b));
    }
    #[test] fn update_rows_touches_only_those_rows() {
        let mut m = Mask::from_bgra(&px(3, 3, &[(0, 0), (0, 2)]), 3, 3);
        m.update_rows(&px(3, 3, &[(2, 1)]), 1, 2);
        assert_eq!(m.rects(), vec![(0, 0, 1, 1), (2, 1, 3, 2), (0, 2, 1, 3)]);
    }
    #[test] fn an_empty_frame_is_an_empty_mask() {
        assert!(Mask::from_bgra(&px(3, 2, &[]), 3, 2).is_empty());
        assert!(Mask::empty(3, 2).is_empty());
    }
    #[test] fn upload_rect_is_whole_or_clamped() {
        assert_eq!(upload_rect(None, 10, 5), (0, 0, 10, 5));
        assert_eq!(upload_rect(Some((-2, 1, 12, 9)), 10, 5), (0, 1, 10, 5));
    }
}
