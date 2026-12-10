//! Zoom geometry for the Clipboard picture preview: whether a picture can
//! enlarge, whether a wide or tall strip opens enlarged, what part the pointer
//! looks at, and where the picture sits at one picture pixel per physical
//! screen pixel. Pure.

use super::geometry::Rect;

fn real_size(px: (u32, u32), scale: f32) -> (f32, f32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    (px.0 as f32 / scale, px.1 as f32 / scale)
}

/// At its real size the picture is larger than `body` in some direction.
pub fn can_zoom(px: (u32, u32), scale: f32, body: Rect) -> bool {
    if px.0 == 0 || px.1 == 0 || body.w <= 0.0 || body.h <= 0.0 {
        return false;
    }
    let (w, h) = real_size(px, scale);
    w > body.w || h > body.h
}

/// It overflows in exactly one direction and fitting it would go below half
/// its real size.
pub fn opens_zoomed(px: (u32, u32), scale: f32, body: Rect) -> bool {
    if px.0 == 0 || px.1 == 0 || body.w <= 0.0 || body.h <= 0.0 {
        return false;
    }
    let (w, h) = real_size(px, scale);
    let over_w = w > body.w;
    let over_h = h > body.h;
    if over_w == over_h {
        return false;
    }
    (body.w / w).min(body.h / h) < 0.5
}

/// Which part a pointer at (x, y) (logical px) looks at: 0..=1 each way, the
/// outer tenth of the box on each side already being the end.
pub fn look_at(body: Rect, x: f32, y: f32) -> (f32, f32) {
    fn axis(start: f32, len: f32, pos: f32) -> f32 {
        if len <= 0.0 {
            return 0.0;
        }
        (((pos - start) / len - 0.1) / 0.8).clamp(0.0, 1.0)
    }
    (axis(body.x, body.w, x), axis(body.y, body.h, y))
}

/// Where the enlarged picture is drawn: real size, the part `look` in `body`,
/// centred in a direction that fits, its origin on a whole physical pixel.
pub fn place(px: (u32, u32), scale: f32, body: Rect, look: (f32, f32)) -> Rect {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let (w, h) = (px.0 as f32 / scale, px.1 as f32 / scale);
    let axis = |start: f32, box_len: f32, img_len: f32, t: f32| -> f32 {
        let raw = if img_len <= box_len {
            start + (box_len - img_len) / 2.0
        } else {
            start - t.clamp(0.0, 1.0) * (img_len - box_len)
        };
        (raw * scale).round() / scale
    };
    Rect {
        x: axis(body.x, body.w, w, look.0),
        y: axis(body.y, body.h, h, look.1),
        w,
        h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::geometry::Rect;

    const BODY: Rect = Rect {
        x: 20.0,
        y: 60.0,
        w: 520.0,
        h: 350.0,
    };

    #[test]
    fn clip_zoom_only_when_the_real_size_overflows() {
        assert!(can_zoom((1920, 1080), 1.0, BODY));
        assert!(can_zoom((638, 28), 1.0, BODY));
        assert!(!can_zoom((520, 350), 1.0, BODY));
        assert!(!can_zoom((184, 104), 1.0, BODY));
    }

    #[test]
    fn clip_zoom_counts_screen_pixels() {
        assert!(can_zoom((700, 300), 1.0, BODY));
        assert!(!can_zoom((700, 300), 1.5, BODY));
        assert_eq!(place((1500, 1050), 1.5, BODY, (0.0, 0.0)).w, 1000.0);
    }

    #[test]
    fn clip_zoom_opens_enlarged_for_strips_only() {
        assert!(opens_zoomed((1676, 317), 1.0, BODY));
        assert!(opens_zoomed((400, 3000), 1.0, BODY));
        assert!(!opens_zoomed((638, 28), 1.0, BODY));
        assert!(!opens_zoomed((1920, 1080), 1.0, BODY));
        assert!(!opens_zoomed((300, 200), 1.0, BODY));
    }

    #[test]
    fn clip_zoom_reaches_every_edge() {
        assert_eq!(look_at(BODY, 70.0, 90.0), (0.0, 0.0));
        assert_eq!(look_at(BODY, 490.0, 380.0), (1.0, 1.0));
        assert_eq!(look_at(BODY, 0.0, 999.0), (0.0, 1.0));
        let a = place((1676, 317), 1.0, BODY, (0.0, 0.0));
        assert_eq!((a.x, a.w, a.h), (20.0, 1676.0, 317.0));
        assert!((a.y - 76.5).abs() <= 0.5);
        let b = place((1676, 317), 1.0, BODY, (1.0, 1.0));
        assert_eq!((b.right(), b.y), (540.0, a.y));
    }

    #[test]
    fn clip_zoom_snaps_origin_to_physical_pixels() {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let r = place((2400, 1500), scale, BODY, (0.37, 0.61));
            let px_x = r.x * scale;
            let px_y = r.y * scale;
            assert!(
                (px_x - px_x.round()).abs() < 0.01,
                "scale {scale}: x*scale = {px_x}"
            );
            assert!(
                (px_y - px_y.round()).abs() < 0.01,
                "scale {scale}: y*scale = {px_y}"
            );
        }
    }
}
