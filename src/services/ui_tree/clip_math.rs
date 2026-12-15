//! Flash clip bounds → canvas rectangle (design §4.2 `clip_rect`, research
//! `docs/touchscreen_native_research.md` §6.4): the clip's own-space bounds
//! (`afp_mc_get_param` 0x1025, `l, r, t, b`) through its global matrix
//! (0x100F, `a, b, c, d, tx, ty`, which includes the layer placement), as
//! the axis-aligned box of the four transformed corners.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::walk::Rect;

/// Transform one point by the Flash affine `x' = a·x + c·y + tx`,
/// `y' = b·x + d·y + ty`.
pub fn transform(m: [f32; 6], x: f32, y: f32) -> (f64, f64) {
    let [a, b, c, d, tx, ty] = m.map(f64::from);
    let (x, y) = (f64::from(x), f64::from(y));
    (a * x + c * y + tx, b * x + d * y + ty)
}

/// The canvas box of own-space bounds `[l, r, t, b]` under `m`, or `None`
/// for empty / inverted / non-finite input.
pub fn bounds_to_canvas(lrtb: [f32; 4], m: [f32; 6]) -> Option<Rect> {
    let [l, r, t, b] = lrtb;
    if !lrtb.iter().chain(m.iter()).all(|v| v.is_finite()) || r <= l || b <= t {
        return None;
    }
    let pts = [
        transform(m, l, t),
        transform(m, r, t),
        transform(m, r, b),
        transform(m, l, b),
    ];
    let mut out = Rect {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };
    for (x, y) in pts {
        out.x0 = out.x0.min(x);
        out.y0 = out.y0.min(y);
        out.x1 = out.x1.max(x);
        out.y1 = out.y1.max(y);
    }
    (out.is_finite() && out.width() > 0.0 && out.height() > 0.0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

    #[test]
    fn identity_and_translation() {
        let r = bounds_to_canvas([-10.0, 10.0, -5.0, 5.0], IDENTITY).unwrap();
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (-10.0, 10.0, -5.0, 5.0));
        let m = [1.0, 0.0, 0.0, 1.0, 640.0, 360.0];
        let r = bounds_to_canvas([-10.0, 10.0, -5.0, 5.0], m).unwrap();
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (630.0, 650.0, 355.0, 365.0));
    }

    #[test]
    fn scale_and_rotation_give_the_bounding_box() {
        // The 0.75 small-screen root scale at (160, 90).
        let m = [0.75, 0.0, 0.0, 0.75, 160.0, 90.0];
        let r = bounds_to_canvas([0.0, 100.0, 0.0, 40.0], m).unwrap();
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (160.0, 235.0, 90.0, 120.0));
        // 90° rotation: x' = -y, y' = x.
        let m = [0.0, 1.0, -1.0, 0.0, 0.0, 0.0];
        let r = bounds_to_canvas([0.0, 10.0, 0.0, 20.0], m).unwrap();
        assert_eq!((r.x0, r.x1, r.y0, r.y1), (-20.0, 0.0, 0.0, 10.0));
    }

    #[test]
    fn degenerate_input_is_rejected() {
        assert!(bounds_to_canvas([0.0, 0.0, 0.0, 10.0], IDENTITY).is_none());
        assert!(bounds_to_canvas([5.0, 1.0, 0.0, 10.0], IDENTITY).is_none());
        assert!(bounds_to_canvas([0.0, 1.0, 0.0, f32::NAN], IDENTITY).is_none());
        let flat = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        assert!(bounds_to_canvas([0.0, 1.0, 0.0, 1.0], flat).is_none());
    }
}
