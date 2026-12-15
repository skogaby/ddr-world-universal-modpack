//! Client pixels → the logical 1280×720 canvas (`services::touch_input`).
//!
//! All game UI — Component rectangles, AFP layer matrices, `overlay_draw` —
//! lives on one 1280×720 canvas whatever the output resolution, so every
//! touch is mapped there once, here. The mapping depends on two things:
//!
//! - **The area the image covers.** Windowed play presents into the client
//!   rect. In fullscreen D3D9 sizes the *decorated* window to the monitor,
//!   so the client is a caption shorter and offset from the screen origin
//!   while the image covers the whole monitor: when the outer window rect
//!   covers the monitor, the area is the monitor rect (the rule
//!   the retired SMX touch overlay established on the cabinet).
//! - **The present mode** the engine's letterbox function was given
//!   (`custom_resolution` publishes it; 16:9 when unknown):
//!
//! | Mode | canvas from `(cx, cy)` in a `W×H` area |
//! |---|---|
//! | [`PresentMode::Linear`] | `x = cx·1280/W`, `y = cy·720/H` |
//! | [`PresentMode::SdCrop`] | `x = 160 + cx·960/W`, `y = cy·720/H` |
//! | [`PresentMode::SdLetterbox`] | `s = W/1280`, `bar = (H − 720·s)/2`, `x = cx/s`, `y = (cy − bar)/s` |
//!
//! [`CanvasMap::map`] rejects points outside the visible canvas (letterbox
//! bars, and points outside the window that mouse capture still delivers) —
//! a new contact never starts there. [`CanvasMap::map_clamped`] clamps them
//! onto its edge for a contact already in progress.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

/// Logical canvas width.
pub const CANVAS_W: f32 = 1280.0;
/// Logical canvas height.
pub const CANVAS_H: f32 = 720.0;
/// Width of the SD crop's visible window (the centre 960 columns).
const SD_CROP_W: f32 = 960.0;
/// Left edge of the SD crop's visible window.
const SD_CROP_LEFT: f32 = (CANVAS_W - SD_CROP_W) / 2.0;

/// An integer Win32-style rectangle (`right`/`bottom` exclusive), in screen
/// pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    fn covers(&self, other: &Rect) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }
}

/// A point on the logical 1280×720 canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CanvasPt {
    pub x: f32,
    pub y: f32,
}

impl CanvasPt {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Euclidean distance to `other`, in canvas pixels.
    pub fn dist(&self, other: CanvasPt) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// How the engine fits the 1280×720 canvas into the output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentMode {
    /// The whole canvas stretched over the area (16:9 output).
    #[default]
    Linear,
    /// The centre 960 columns stretched over the area (4:3, letterbox mode 1).
    SdCrop,
    /// The canvas fitted to the area's width, bars above and below (mode 0).
    SdLetterbox,
}

/// The client → canvas transform for one window geometry and present mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasMap {
    /// The area's origin relative to the client origin, in pixels.
    area_dx: i32,
    area_dy: i32,
    area_w: f32,
    area_h: f32,
    present: PresentMode,
}

impl CanvasMap {
    /// `client` is the client area in screen coordinates (its origin from
    /// `ClientToScreen`, its size from `GetClientRect`), `window` the outer
    /// window rect and `monitor` the rect of the monitor the window is on.
    /// `None` when the mapped area is empty (a minimized window).
    pub fn new(client: Rect, window: Rect, monitor: Rect, present: PresentMode) -> Option<Self> {
        let fullscreen = monitor.width() > 0 && monitor.height() > 0 && window.covers(&monitor);
        let area = if fullscreen { monitor } else { client };
        if area.width() <= 0 || area.height() <= 0 {
            return None;
        }
        Some(Self {
            area_dx: area.left - client.left,
            area_dy: area.top - client.top,
            area_w: area.width() as f32,
            area_h: area.height() as f32,
            present,
        })
    }

    pub fn present(&self) -> PresentMode {
        self.present
    }

    /// The client point on the canvas, or `None` outside the visible canvas.
    pub fn map(&self, client_pt: (i32, i32)) -> Option<CanvasPt> {
        let p = self.raw(client_pt);
        let (x0, x1) = self.visible_x();
        let inside = p.x >= x0 && p.x < x1 && p.y >= 0.0 && p.y < CANVAS_H;
        inside.then_some(p)
    }

    /// The client point on the canvas, clamped onto the visible canvas.
    pub fn map_clamped(&self, client_pt: (i32, i32)) -> CanvasPt {
        let p = self.raw(client_pt);
        let (x0, x1) = self.visible_x();
        CanvasPt::new(p.x.clamp(x0, x1), p.y.clamp(0.0, CANVAS_H))
    }

    /// The client pixel a canvas point maps from (the inverse of [`map`],
    /// rounded to the nearest pixel) — the debug synthetic source feeds its
    /// canvas commands through the normal mapping with it.
    ///
    /// [`map`]: CanvasMap::map
    pub fn unmap(&self, p: CanvasPt) -> (i32, i32) {
        let (w, h) = (self.area_w, self.area_h);
        let (ax, ay) = match self.present {
            PresentMode::Linear => (p.x * w / CANVAS_W, p.y * h / CANVAS_H),
            PresentMode::SdCrop => ((p.x - SD_CROP_LEFT) * w / SD_CROP_W, p.y * h / CANVAS_H),
            PresentMode::SdLetterbox => {
                let s = w / CANVAS_W;
                let bar = (h - CANVAS_H * s) / 2.0;
                (p.x * s, p.y * s + bar)
            }
        };
        (
            ax.round() as i32 + self.area_dx,
            ay.round() as i32 + self.area_dy,
        )
    }

    /// The canvas point at `(px, py)` percent of the presented area (the
    /// ark's debug UI — the TEST menu — places its sprites in percentages
    /// of the screen). Unclamped: a point in a letterbox bar lies outside
    /// `0..720`.
    pub fn at_screen_percent(&self, px: f32, py: f32) -> CanvasPt {
        self.raw_area(px * self.area_w / 100.0, py * self.area_h / 100.0)
    }

    /// The visible canvas columns `(x0, x1)` (the SD crop shows 160..1120).
    pub fn visible_columns(&self) -> (f32, f32) {
        self.visible_x()
    }

    fn visible_x(&self) -> (f32, f32) {
        match self.present {
            PresentMode::SdCrop => (SD_CROP_LEFT, SD_CROP_LEFT + SD_CROP_W),
            PresentMode::Linear | PresentMode::SdLetterbox => (0.0, CANVAS_W),
        }
    }

    fn raw(&self, (cx, cy): (i32, i32)) -> CanvasPt {
        self.raw_area((cx - self.area_dx) as f32, (cy - self.area_dy) as f32)
    }

    fn raw_area(&self, ax: f32, ay: f32) -> CanvasPt {
        let (w, h) = (self.area_w, self.area_h);
        match self.present {
            PresentMode::Linear => CanvasPt::new(ax * CANVAS_W / w, ay * CANVAS_H / h),
            PresentMode::SdCrop => {
                CanvasPt::new(SD_CROP_LEFT + ax * SD_CROP_W / w, ay * CANVAS_H / h)
            }
            PresentMode::SdLetterbox => {
                let s = w / CANVAS_W;
                let bar = (h - CANVAS_H * s) / 2.0;
                CanvasPt::new(ax / s, (ay - bar) / s)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn windowed(w: i32, h: i32, present: PresentMode) -> CanvasMap {
        // A decorated window well inside a 2560×1440 monitor.
        let client = rect(100, 50, 100 + w, 50 + h);
        let window = rect(92, 19, 108 + w, 58 + h);
        let monitor = rect(0, 0, 2560, 1440);
        CanvasMap::new(client, window, monitor, present).expect("valid map")
    }

    fn close(p: CanvasPt, x: f32, y: f32) -> bool {
        (p.x - x).abs() < 0.01 && (p.y - y).abs() < 0.01
    }

    #[test]
    fn linear_scales_the_client_to_the_canvas() {
        let m = windowed(1920, 1080, PresentMode::Linear);
        assert!(close(m.map((960, 540)).unwrap(), 640.0, 360.0));
        assert!(close(m.map((0, 0)).unwrap(), 0.0, 0.0));
        assert!(close(m.map((1919, 1079)).unwrap(), 1279.33, 719.33));
    }

    #[test]
    fn sd_crop_maps_onto_the_centre_960_columns() {
        let m = windowed(1024, 768, PresentMode::SdCrop);
        assert!(close(m.map((0, 0)).unwrap(), 160.0, 0.0));
        assert!(close(m.map((512, 384)).unwrap(), 640.0, 360.0));
        let right = m.map((1023, 767)).unwrap();
        assert!(right.x < 1120.0 && right.x > 1118.0);
    }

    #[test]
    fn sd_letterbox_fits_the_width_and_rejects_bars() {
        // s = 0.8, bar = (768 − 576) / 2 = 96.
        let m = windowed(1024, 768, PresentMode::SdLetterbox);
        assert!(close(m.map((512, 96)).unwrap(), 640.0, 0.0));
        assert!(close(m.map((512, 384)).unwrap(), 640.0, 360.0));
        assert!(m.map((512, 50)).is_none(), "top bar");
        assert!(m.map((512, 672)).is_none(), "bottom bar starts at 96 + 576");
        assert!(m.map((512, 700)).is_none(), "bottom bar");
        assert!(close(m.map_clamped((512, 50)), 640.0, 0.0));
        assert!(close(m.map_clamped((512, 700)), 640.0, 720.0));
    }

    #[test]
    fn fullscreen_maps_relative_to_the_monitor() {
        // D3D9 sizes the decorated window to the monitor; the client is a
        // caption shorter and offset from the screen origin.
        let monitor = rect(0, 0, 1920, 1080);
        let window = rect(-8, -31, 1928, 1088);
        let client = rect(0, 23, 1920, 1080);
        let m = CanvasMap::new(client, window, monitor, PresentMode::Linear).unwrap();
        // Client y 517 is screen y 540: the monitor's centre.
        assert!(close(m.map((960, 517)).unwrap(), 640.0, 360.0));
        // Client-relative mapping would have put it at y 352.
        assert!(close(m.map((0, 0)).unwrap(), 0.0, 23.0 * 720.0 / 1080.0));
    }

    #[test]
    fn fullscreen_on_a_secondary_monitor_uses_its_origin() {
        let monitor = rect(1920, 0, 3200, 720);
        let window = rect(1920, 0, 3200, 720);
        let client = rect(1920, 0, 3200, 720);
        let m = CanvasMap::new(client, window, monitor, PresentMode::Linear).unwrap();
        assert!(close(m.map((640, 360)).unwrap(), 640.0, 360.0));
    }

    #[test]
    fn a_window_not_covering_the_monitor_uses_the_client() {
        let monitor = rect(0, 0, 1920, 1080);
        let window = rect(10, 10, 1300, 780);
        let client = rect(18, 41, 1298, 761);
        let m = CanvasMap::new(client, window, monitor, PresentMode::Linear).unwrap();
        assert!(close(m.map((640, 360)).unwrap(), 640.0, 360.0));
    }

    #[test]
    fn points_outside_the_window_are_rejected_and_clamped() {
        // Mouse capture keeps delivering moves after the cursor leaves.
        let m = windowed(1280, 720, PresentMode::Linear);
        assert!(m.map((-10, 10)).is_none());
        assert!(m.map((1280, 10)).is_none());
        assert!(m.map((10, 720)).is_none());
        assert!(close(m.map_clamped((-10, 10)), 0.0, 10.0));
        assert!(close(m.map_clamped((2000, 2000)), 1280.0, 720.0));
        let crop = windowed(1024, 768, PresentMode::SdCrop);
        assert!(close(crop.map_clamped((-50, 0)), 160.0, 0.0));
        assert!(close(crop.map_clamped((5000, 0)), 1120.0, 0.0));
    }

    #[test]
    fn screen_percentages_follow_the_present_mode() {
        let linear = windowed(1920, 1080, PresentMode::Linear);
        assert!(close(linear.at_screen_percent(86.0, 5.0), 1100.8, 36.0));
        assert_eq!(linear.visible_columns(), (0.0, 1280.0));
        // 640×480 letterbox: s = 0.5, bar = 60 px = 120 canvas px.
        let lb = windowed(640, 480, PresentMode::SdLetterbox);
        assert!(close(lb.at_screen_percent(86.0, 5.0), 1100.8, -72.0));
        assert!(close(lb.at_screen_percent(80.0, 21.0), 1024.0, 81.6));
        assert!(close(lb.at_screen_percent(50.0, 50.0), 640.0, 360.0));
        let crop = windowed(1024, 768, PresentMode::SdCrop);
        assert!(close(crop.at_screen_percent(0.0, 0.0), 160.0, 0.0));
        assert!(close(crop.at_screen_percent(100.0, 100.0), 1120.0, 720.0));
        assert_eq!(crop.visible_columns(), (160.0, 1120.0));
    }

    #[test]
    fn a_degenerate_area_has_no_map() {
        let monitor = rect(0, 0, 1920, 1080);
        let window = rect(-32000, -32000, -31840, -31972);
        let client = rect(-32000, -32000, -32000, -32000);
        assert!(CanvasMap::new(client, window, monitor, PresentMode::Linear).is_none());
    }

    #[test]
    fn unmap_inverts_map_in_every_mode() {
        let monitor = rect(0, 0, 2560, 1440);
        let fullscreen = CanvasMap::new(
            rect(8, 31, 2568, 1471),
            rect(0, 0, 2576, 1479),
            monitor,
            PresentMode::Linear,
        )
        .unwrap();
        let maps = [
            windowed(1920, 1006, PresentMode::Linear),
            windowed(800, 600, PresentMode::SdCrop),
            windowed(800, 600, PresentMode::SdLetterbox),
            fullscreen,
        ];
        for m in maps {
            let x0 = if m.present() == PresentMode::SdCrop {
                161.0
            } else {
                1.0
            };
            for &(x, y) in &[
                (x0, 1.0),
                (640.0, 360.0),
                (1100.0, 700.0),
                (x0 + 3.0, 719.0),
            ] {
                let back = m.map_clamped(m.unmap(CanvasPt::new(x, y)));
                assert!(
                    (back.x - x).abs() <= 1.0 && (back.y - y).abs() <= 1.0,
                    "{:?} ({x},{y}) -> {:?}",
                    m.present(),
                    back
                );
            }
        }
    }
}
