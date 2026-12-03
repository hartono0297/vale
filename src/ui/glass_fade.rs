//! Pure maths for the seamless glass: the crossfade between two polarities,
//! the byte blend behind it, and the easing of the tint strength.

use std::time::Duration;

/// How long a polarity crossfade takes.
pub const FADE_MS: u64 = 180;

/// How fast the tint strength eases: the time constant of the exponential.
const EASE_TAU_MS: f32 = 60.0;

/// Below this gap the eased value counts as arrived.
const EASE_EPS: f32 = 0.005;

/// Progress of a crossfade `elapsed` after it started, ease-out cubic, 0..=1.
pub fn fade_t(elapsed: Duration) -> f32 {
    let x = (elapsed.as_secs_f32() * 1000.0 / FADE_MS as f32).clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

/// Blends two premultiplied BGRA buffers: `out = a + (b - a) * t`, rounded.
/// Premultiplied pixels blend correctly byte by byte.
///
/// In integers, with `t` in 1/65536ths, so the loop vectorizes: exact for
/// `t` 0 and 1 and any multiple of 1/65536, and within one byte of the
/// float result for any other `t`.
pub fn blend_premul(a: &[u8], b: &[u8], t: f32, out: &mut [u8]) {
    const ONE: u32 = 1 << 16;
    debug_assert!(a.len() == b.len() && a.len() == out.len());
    let w = (t.clamp(0.0, 1.0) * ONE as f32).round() as u32;
    let keep = ONE - w;
    for ((o, &x), &y) in out.iter_mut().zip(a).zip(b) {
        // At most 255 * 2^16 + 2^15: fits a u32. Half rounds up, as
        // `f32::round` does for these non-negative values.
        *o = ((x as u32 * keep + y as u32 * w + ONE / 2) >> 16) as u8;
    }
}

/// One step of an exponential ease of `current` toward `target`, snapping to
/// `target` once it is within `EASE_EPS`.
pub fn ease_toward(current: f32, target: f32, dt: Duration) -> f32 {
    if !easing(current, target) {
        return target;
    }
    if dt.is_zero() {
        return current;
    }
    target + (current - target) * (-(dt.as_secs_f32() * 1000.0) / EASE_TAU_MS).exp()
}

/// Whether `current` still has to move to reach `target`, so a frame is due.
pub fn easing(current: f32, target: f32) -> bool {
    (current - target).abs() > EASE_EPS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn fade_starts_at_zero_and_ends_at_one() {
        assert_eq!(fade_t(ms(0)), 0.0);
        assert_eq!(fade_t(ms(FADE_MS)), 1.0);
        assert_eq!(fade_t(ms(5000)), 1.0);
    }

    #[test]
    fn fade_is_ease_out_and_monotonic() {
        assert!(fade_t(ms(90)) > 0.5);
        let mut last = 0.0;
        for t in 0..=200 {
            let v = fade_t(ms(t));
            assert!(v >= last, "{t} ms");
            last = v;
        }
    }

    #[test]
    fn blend_hits_both_ends_and_the_middle() {
        let a = [0u8, 10, 200, 255];
        let b = [100u8, 10, 100, 0];
        let mut out = [0u8; 4];
        blend_premul(&a, &b, 0.0, &mut out);
        assert_eq!(out, a);
        blend_premul(&a, &b, 1.0, &mut out);
        assert_eq!(out, b);
        blend_premul(&a, &b, 0.5, &mut out);
        for i in 0..4 {
            let mid = (a[i] as i32 + b[i] as i32) / 2;
            assert!((out[i] as i32 - mid).abs() <= 1, "byte {i}");
        }
    }

    /// The float blend the integer one stands for.
    fn blend_f32(x: u8, y: u8, t: f32) -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round() as u8
    }

    #[test]
    fn blend_rounds_as_the_float_formula() {
        let a: Vec<u8> = (0..=255u8).flat_map(|x| [x; 256]).collect();
        let b: Vec<u8> = (0..256).flat_map(|_| 0..=255u8).collect();
        let mut out = vec![0u8; a.len()];
        // Every byte pair: exact where `t` is a whole number of 1/65536ths.
        for t in [0.0, 0.125, 0.25, 0.5, 0.75, 1.0] {
            blend_premul(&a, &b, t, &mut out);
            for i in 0..a.len() {
                assert_eq!(out[i], blend_f32(a[i], b[i], t), "{} -> {} at {t}", a[i], b[i]);
            }
        }
        // Any other `t`: never more than a byte off.
        for t in [0.1, 0.333, 0.6180339, 0.9999] {
            blend_premul(&a, &b, t, &mut out);
            for i in 0..a.len() {
                let want = blend_f32(a[i], b[i], t);
                assert!(out[i].abs_diff(want) <= 1, "{} -> {} at {t}: {} vs {want}", a[i], b[i], out[i]);
            }
        }
        // Out of range clamps.
        blend_premul(&a, &b, -1.0, &mut out);
        assert_eq!(out, a);
        blend_premul(&a, &b, 2.0, &mut out);
        assert_eq!(out, b);
    }

    #[test]
    fn ease_covers_most_of_the_gap_in_a_fade() {
        let v = ease_toward(0.0, 1.0, ms(180));
        assert!(v >= 0.95, "{v}");
    }

    #[test]
    fn ease_snaps_close_to_the_target() {
        assert_eq!(ease_toward(0.503, 0.5, ms(1)), 0.5);
        assert_eq!(ease_toward(0.5, 0.5, ms(16)), 0.5);
    }

    #[test]
    fn ease_with_no_time_stays_put() {
        assert_eq!(ease_toward(0.2, 1.0, ms(0)), 0.2);
    }

    #[test]
    fn easing_reports_a_gap_above_the_threshold() {
        assert!(easing(0.0, 1.0));
        assert!(easing(0.5, 0.506));
        assert!(!easing(0.5, 0.504));
        assert!(!easing(0.7, 0.7));
    }
}
