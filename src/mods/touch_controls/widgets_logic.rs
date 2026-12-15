//! Touch-widget layer, pure part (design R42, §4.3 widgets.rs, §5.2
//! `WidgetSpec`): the specs a controller declares per frame, the hit test
//! the router runs before the controller's game targets, the pressed
//! flash, the contact → widget bookkeeping, and the layout helpers later
//! widgets share (bottom-centre buttons, per-side pads, 9-slice bodies,
//! fitted labels).
//!
//! Art is a fixed vocabulary of atlas cells ([`Body`] × [`Label`], drawn by
//! `widgets.rs` from `scripts/gen_touch_widget_atlas.py`'s atlas): a
//! `TextWidget` label would draw in the game's widget layer, *below* the
//! topmost records the button bodies are drawn with, so every label the
//! planned widgets need (CONTINUE, CONFIRM, BACK, CANCEL, CLEAR, ENTER,
//! INSERT CARD, digits, "00", START, arrows) is baked into the atlas instead.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// `(x0, y0, x1, y1)` in canvas px (as `feedback_logic::Rect`).
pub type Rect = (f32, f32, f32, f32);

/// A widget's id, chosen by its controller (unique among its widgets).
pub type WidgetId = u32;

/// Widgets one frame may declare (further pushes are dropped).
pub const MAX_WIDGETS: usize = 48;
/// Extra px around a widget that still hits it (finger slop).
pub const HIT_SLOP: f32 = 6.0;
/// A pressed widget's flash stays on screen at least this long.
pub const PRESS_MIN_MS: u64 = 150;
/// Contacts pressing widgets at once.
pub const MAX_WIDGET_CONTACTS: usize = 8;

/// The button body art.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// The bright action button (CONTINUE, CONFIRM).
    Primary,
    /// A quieter button (BACK, CANCEL, CLEAR, arrows).
    Secondary,
    /// A pad keycap (digits).
    Key,
    /// A cell of the touch pad atlas (the retired SMX overlay's art; the
    /// touch pad, R80), drawn whole at the pad opacity; without that atlas
    /// the widget draws as [`SmxCell::fallback`] with its label.
    Smx(SmxCell),
}

/// A touch pad atlas cell (`touch_controls::pad_atlas`, SMX-style art).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmxCell {
    /// A pinpad keycap by 10-key index (`0..=9`, `10` = "00", `11` = blank).
    Key(u8),
    /// The INSERT CARD utility button.
    Card,
    /// The HIDE OVERLAY utility button.
    Hide,
    /// The CLEAR / CANCEL utility buttons (the touch pad's PIN keys, R92).
    Clear,
    Cancel,
    /// A menu-nav button face: a `diamond` (U / D / L / R, drawn turned 45°
    /// at [`DIAMOND_DRAW_SCALE`] of its hit cell, as the SMX overlay draws
    /// them) or the START square (drawn on its rect).
    Menu {
        diamond: bool,
    },
}

/// A diamond's drawn square side per hit-cell side: the SMX diamonds are
/// 50 px squares turned 45°, hit through 44 px axis-aligned cells (so a
/// cluster's cells never overlap).
pub const DIAMOND_DRAW_SCALE: f32 = 50.0 / 44.0;

/// The four corners (quad order) of the diamond drawn for hit cell `r`:
/// a square of side `DIAMOND_DRAW_SCALE × width` turned 45° about the
/// cell's centre.
pub fn diamond_corners(r: Rect) -> [[f32; 2]; 4] {
    let (cx, cy) = ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    // Half the drawn square's diagonal.
    let d = (r.2 - r.0) * DIAMOND_DRAW_SCALE * std::f32::consts::FRAC_1_SQRT_2;
    [[cx, cy - d], [cx + d, cy], [cx, cy + d], [cx - d, cy]]
}

impl SmxCell {
    /// The touch-atlas body drawn instead when the pad atlas is missing.
    pub fn fallback(self) -> Body {
        match self {
            SmxCell::Key(_) => Body::Key,
            SmxCell::Card | SmxCell::Menu { diamond: false } => Body::Primary,
            SmxCell::Menu { diamond: true } | SmxCell::Hide | SmxCell::Clear | SmxCell::Cancel => {
                Body::Secondary
            }
        }
    }
}

impl Body {
    /// The body to draw from the touch-widget atlas (an SMX cell's fallback).
    pub fn touch_body(self) -> Body {
        match self {
            Body::Smx(c) => c.fallback(),
            b => b,
        }
    }
}

/// The label art (baked into the atlas).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    None,
    Continue,
    Confirm,
    Back,
    Cancel,
    Clear,
    Enter,
    InsertCard,
    Hide,
    /// `0..=9`.
    Digit(u8),
    DoubleZero,
    Up,
    Down,
    Left,
    Right,
    Start,
    /// The training pad's marker keys.
    A,
    B,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetArt {
    pub body: Body,
    pub label: Label,
}

/// One mod-drawn tap target for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetSpec {
    pub id: WidgetId,
    pub rect: Rect,
    pub art: WidgetArt,
    /// The side it serves (`None` = cabinet-wide).
    pub side: Option<usize>,
    /// While a private widget is shown no log line carries coordinates or
    /// key identities (R41; the PIN pad).
    pub private: bool,
}

impl WidgetSpec {
    pub fn new(id: WidgetId, rect: Rect, body: Body, label: Label) -> Self {
        Self {
            id,
            rect,
            art: WidgetArt { body, label },
            side: None,
            private: false,
        }
    }

    pub fn for_side(mut self, side: usize) -> Self {
        self.side = Some(side);
        self
    }

    pub fn private(mut self) -> Self {
        self.private = true;
        self
    }
}

/// The widgets a controller declares for this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WidgetList {
    specs: Vec<WidgetSpec>,
}

impl WidgetList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Declare a widget; false when the list is full or the rect is empty.
    pub fn push(&mut self, spec: WidgetSpec) -> bool {
        let (x0, y0, x1, y1) = spec.rect;
        if self.specs.len() >= MAX_WIDGETS || !(x1 > x0 && y1 > y0) {
            return false;
        }
        self.specs.push(spec);
        true
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn clear(&mut self) {
        self.specs.clear();
    }

    pub fn specs(&self) -> &[WidgetSpec] {
        &self.specs
    }

    pub fn get(&self, id: WidgetId) -> Option<&WidgetSpec> {
        self.specs.iter().find(|s| s.id == id)
    }

    /// The widget under `(x, y)`: the one declared last wins (it is drawn
    /// on top); a widget's rect counts [`HIT_SLOP`] px wider, but a point
    /// inside another widget's own rect belongs to that one.
    pub fn hit(&self, x: f32, y: f32) -> Option<&WidgetSpec> {
        self.specs
            .iter()
            .rev()
            .find(|s| inside(s.rect, x, y, 0.0))
            .or_else(|| {
                self.specs
                    .iter()
                    .rev()
                    .find(|s| inside(s.rect, x, y, HIT_SLOP))
            })
    }

    pub fn any_private(&self) -> bool {
        self.specs.iter().any(|s| s.private)
    }

    /// Whether a widget wants the touch pad atlas.
    pub fn any_smx(&self) -> bool {
        self.specs
            .iter()
            .any(|s| matches!(s.art.body, Body::Smx(_)))
    }

    /// Whether widget `id` is drawn flashed while `pressed` is the pressed
    /// widget: the pressed one itself, or — E4's neutral flash — every
    /// private widget of the same side as a pressed private one (the whole
    /// pad lights, never the key).
    pub fn flashed(&self, pressed: Option<WidgetId>, id: WidgetId) -> bool {
        let Some(p) = pressed else {
            return false;
        };
        if p == id {
            return true;
        }
        match (self.get(p), self.get(id)) {
            (Some(a), Some(b)) => a.private && b.private && a.side == b.side,
            _ => false,
        }
    }
}

pub fn inside(r: Rect, x: f32, y: f32, slop: f32) -> bool {
    x >= r.0 - slop && x < r.2 + slop && y >= r.1 - slop && y < r.3 + slop
}

/// The pressed flash: on from a widget Down until its contact ends, and at
/// least [`PRESS_MIN_MS`] in all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PressFlash {
    /// `(widget, pressed at, released at)`.
    cur: Option<(WidgetId, u64, Option<u64>)>,
}

impl PressFlash {
    pub fn press(&mut self, id: WidgetId, now: u64) {
        self.cur = Some((id, now, None));
    }

    pub fn release(&mut self, id: WidgetId, now: u64) {
        if let Some((cur, _, released)) = self.cur.as_mut() {
            if *cur == id && released.is_none() {
                *released = Some(now);
            }
        }
    }

    pub fn clear(&mut self) {
        self.cur = None;
    }

    /// The widget drawn pressed at `now`.
    pub fn shown(&self, now: u64) -> Option<WidgetId> {
        let (id, at, released) = self.cur?;
        match released {
            None => Some(id),
            Some(r) => {
                let until = r.max(at.saturating_add(PRESS_MIN_MS));
                (now < until).then_some(id)
            }
        }
    }
}

/// Which contacts began on a widget (they never reach the controller's
/// game targets).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WidgetContacts {
    live: Vec<(u32, WidgetId)>,
}

impl WidgetContacts {
    /// A Down on widget `id`; false when too many are pressed already.
    pub fn down(&mut self, contact: u32, id: WidgetId) -> bool {
        self.live.retain(|(c, _)| *c != contact);
        if self.live.len() >= MAX_WIDGET_CONTACTS {
            return false;
        }
        self.live.push((contact, id));
        true
    }

    /// The widget `contact` pressed, if it began on one.
    pub fn widget_of(&self, contact: u32) -> Option<WidgetId> {
        self.live
            .iter()
            .find(|(c, _)| *c == contact)
            .map(|(_, w)| *w)
    }

    /// The contact ended (Tap / Cancel / DragEnd / Swipe): its widget.
    pub fn end(&mut self, contact: u32) -> Option<WidgetId> {
        let i = self.live.iter().position(|(c, _)| *c == contact)?;
        Some(self.live.swap_remove(i).1)
    }

    pub fn clear(&mut self) {
        self.live.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }
}

// ── Layout helpers ──────────────────────────────────────────────────

/// Canvas size.
pub const CANVAS_W: f32 = 1280.0;
pub const CANVAS_H: f32 = 720.0;

/// A `w × h` button centred horizontally at `cx`, its bottom `margin` px
/// above the canvas bottom.
pub fn bottom_at(cx: f32, w: f32, h: f32, margin: f32) -> Rect {
    let y1 = CANVAS_H - margin;
    (cx - w / 2.0, y1 - h, cx + w / 2.0, y1)
}

/// [`bottom_at`] at the canvas centre.
pub fn bottom_centre(w: f32, h: f32, margin: f32) -> Rect {
    bottom_at(CANVAS_W / 2.0, w, h, margin)
}

/// The centre x of a side's screen half.
pub fn half_centre_x(side: usize) -> f32 {
    if side == 0 {
        CANVAS_W / 4.0
    } else {
        CANVAS_W * 3.0 / 4.0
    }
}

/// Cell `i` (row-major) of a `cols × rows` grid filling `area` with `gap`
/// px between cells.
pub fn grid_cell(area: Rect, cols: usize, rows: usize, gap: f32, i: usize) -> Option<Rect> {
    if cols == 0 || rows == 0 || i >= cols * rows {
        return None;
    }
    let (x0, y0, x1, y1) = area;
    let cw = (x1 - x0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = (y1 - y0 - gap * (rows as f32 - 1.0)) / rows as f32;
    if cw <= 0.0 || ch <= 0.0 {
        return None;
    }
    let (c, r) = ((i % cols) as f32, (i / cols) as f32);
    let cx = x0 + c * (cw + gap);
    let cy = y0 + r * (ch + gap);
    Some((cx, cy, cx + cw, cy + ch))
}

/// The nine `(dst, uv)` pieces of a 9-slice draw of a cell `uv` whose
/// corners take `inset` (u, v) of the atlas, drawn with `corner` px
/// corners (shrunk to half the rect when it is smaller).
pub fn nine_slice(
    dst: Rect,
    corner: f32,
    uv: [f32; 4],
    inset: (f32, f32),
) -> [(Rect, [f32; 4]); 9] {
    let (x0, y0, x1, y1) = dst;
    let k = corner.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let xs = [x0, x0 + k, x1 - k, x1];
    let ys = [y0, y0 + k, y1 - k, y1];
    let [u0, v0, u1, v1] = uv;
    let us = [u0, u0 + inset.0, u1 - inset.0, u1];
    let vs = [v0, v0 + inset.1, v1 - inset.1, v1];
    let mut out = [((0.0, 0.0, 0.0, 0.0), [0.0; 4]); 9];
    for (n, slot) in out.iter_mut().enumerate() {
        let (c, r) = (n % 3, n / 3);
        *slot = (
            (xs[c], ys[r], xs[c + 1], ys[r + 1]),
            [us[c], vs[r], us[c + 1], vs[r + 1]],
        );
    }
    out
}

/// A label of width/height `aspect` fitted inside `dst`: at most
/// `max_h_frac` of its height, at most its width minus `pad` each side,
/// centred.
pub fn fit_label(dst: Rect, aspect: f32, max_h_frac: f32, pad: f32) -> Option<Rect> {
    let (x0, y0, x1, y1) = dst;
    let (w, h) = (x1 - x0, y1 - y0);
    if aspect <= 0.0 || w <= 2.0 * pad || h <= 0.0 {
        return None;
    }
    let mut lh = h * max_h_frac;
    let mut lw = lh * aspect;
    let max_w = w - 2.0 * pad;
    if lw > max_w {
        lw = max_w;
        lh = lw / aspect;
    }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    Some((cx - lw / 2.0, cy - lh / 2.0, cx + lw / 2.0, cy + lh / 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(id: WidgetId, rect: Rect) -> WidgetSpec {
        WidgetSpec::new(id, rect, Body::Primary, Label::Continue)
    }

    #[test]
    fn hit_prefers_last_declared_and_own_rect() {
        let mut l = WidgetList::new();
        assert!(l.push(spec(1, (100.0, 100.0, 200.0, 150.0))));
        assert!(l.push(spec(2, (150.0, 120.0, 250.0, 170.0))));
        assert_eq!(l.hit(120.0, 110.0).map(|s| s.id), Some(1));
        assert_eq!(l.hit(170.0, 130.0).map(|s| s.id), Some(2)); // overlap: top one
        assert_eq!(l.hit(240.0, 160.0).map(|s| s.id), Some(2));
        assert_eq!(l.hit(10.0, 10.0), None);
        // Slop: just outside 1, not inside 2.
        assert_eq!(l.hit(97.0, 125.0).map(|s| s.id), Some(1));
        assert_eq!(l.hit(93.0, 125.0), None);
        // A point in 1's own rect and 2's slop goes to 1.
        let mut m = WidgetList::new();
        m.push(spec(1, (100.0, 100.0, 200.0, 150.0)));
        m.push(spec(2, (204.0, 100.0, 300.0, 150.0)));
        assert_eq!(m.hit(199.0, 120.0).map(|s| s.id), Some(1));
        assert_eq!(m.hit(202.0, 120.0).map(|s| s.id), Some(2));
    }

    #[test]
    fn push_refuses_empty_and_overflow() {
        let mut l = WidgetList::new();
        assert!(!l.push(spec(1, (10.0, 10.0, 10.0, 20.0))));
        assert!(!l.push(spec(1, (10.0, 20.0, 30.0, 10.0))));
        for i in 0..MAX_WIDGETS as u32 {
            assert!(l.push(spec(i, (0.0, 0.0, 10.0, 10.0))));
        }
        assert!(!l.push(spec(99, (0.0, 0.0, 10.0, 10.0))));
        assert!(!l.any_private());
        l.clear();
        l.push(spec(5, (0.0, 0.0, 10.0, 10.0)).private().for_side(1));
        assert!(l.any_private());
        assert_eq!(l.get(5).and_then(|s| s.side), Some(1));
    }

    #[test]
    fn smx_cells_fall_back_to_touch_bodies() {
        assert_eq!(Body::Smx(SmxCell::Key(3)).touch_body(), Body::Key);
        assert_eq!(Body::Smx(SmxCell::Card).touch_body(), Body::Primary);
        for c in [SmxCell::Hide, SmxCell::Clear, SmxCell::Cancel] {
            assert_eq!(Body::Smx(c).touch_body(), Body::Secondary);
        }
        assert_eq!(Body::Secondary.touch_body(), Body::Secondary);
        assert_eq!(
            Body::Smx(SmxCell::Menu { diamond: true }).touch_body(),
            Body::Secondary
        );
        assert_eq!(
            Body::Smx(SmxCell::Menu { diamond: false }).touch_body(),
            Body::Primary
        );
        // A 44 px cell draws the 50 px SMX diamond: diagonal 2 × 25√2.
        let d = diamond_corners((100.0, 200.0, 144.0, 244.0));
        assert!((d[0][0] - 122.0).abs() < 1e-3 && (d[0][1] - (222.0 - 35.355)).abs() < 1e-2);
        assert!((d[1][0] - d[3][0] - 70.71).abs() < 1e-2);
        assert!((d[2][1] - d[0][1] - 70.71).abs() < 1e-2);
        let mut l = WidgetList::new();
        l.push(spec(1, (0.0, 0.0, 10.0, 10.0)));
        assert!(!l.any_smx());
        l.push(WidgetSpec::new(
            2,
            (0.0, 0.0, 10.0, 10.0),
            Body::Smx(SmxCell::Key(0)),
            Label::Digit(0),
        ));
        assert!(l.any_smx());
    }

    #[test]
    fn private_widgets_flash_as_a_whole() {
        let mut l = WidgetList::new();
        l.push(spec(1, (0.0, 0.0, 10.0, 10.0)).private().for_side(0));
        l.push(spec(2, (20.0, 0.0, 30.0, 10.0)).private().for_side(0));
        l.push(spec(3, (40.0, 0.0, 50.0, 10.0)).private().for_side(1));
        l.push(spec(4, (60.0, 0.0, 70.0, 10.0)).for_side(0));
        l.push(spec(5, (80.0, 0.0, 90.0, 10.0)).for_side(0));
        // A pad key: its whole side's pad flashes, nothing else.
        let lit: Vec<WidgetId> = (1..=5).filter(|i| l.flashed(Some(1), *i)).collect();
        assert_eq!(lit, vec![1, 2]);
        let lit: Vec<WidgetId> = (1..=5).filter(|i| l.flashed(Some(3), *i)).collect();
        assert_eq!(lit, vec![3]);
        // A normal widget flashes alone.
        let lit: Vec<WidgetId> = (1..=5).filter(|i| l.flashed(Some(4), *i)).collect();
        assert_eq!(lit, vec![4]);
        assert!(!l.flashed(None, 1));
        // A pressed widget no longer declared still flashes itself only.
        assert!(l.flashed(Some(9), 9));
        assert!(!l.flashed(Some(9), 1));
    }

    #[test]
    fn flash_holds_min_time() {
        let mut f = PressFlash::default();
        assert_eq!(f.shown(0), None);
        f.press(3, 1000);
        assert_eq!(f.shown(5000), Some(3)); // held
        f.release(3, 1040);
        assert_eq!(f.shown(1100), Some(3));
        assert_eq!(f.shown(1149), Some(3));
        assert_eq!(f.shown(1150), None);
        // A long press releases at its lift.
        f.press(4, 2000);
        f.release(9, 2100); // other widget: ignored
        assert_eq!(f.shown(2400), Some(4));
        f.release(4, 2500);
        assert_eq!(f.shown(2499), Some(4));
        assert_eq!(f.shown(2500), None);
        f.press(4, 3000);
        f.clear();
        assert_eq!(f.shown(3000), None);
    }

    #[test]
    fn contacts_track_their_widget() {
        let mut c = WidgetContacts::default();
        assert!(c.down(7, 1));
        assert!(c.down(8, 2));
        assert_eq!(c.widget_of(7), Some(1));
        assert_eq!(c.widget_of(9), None);
        assert_eq!(c.end(7), Some(1));
        assert_eq!(c.end(7), None);
        assert!(c.down(8, 3)); // re-used id replaces
        assert_eq!(c.widget_of(8), Some(3));
        for i in 0..MAX_WIDGET_CONTACTS as u32 {
            c.down(100 + i, 1);
        }
        assert!(!c.down(500, 1));
        c.clear();
        assert!(c.is_empty());
    }

    #[test]
    fn layout_helpers() {
        assert_eq!(
            bottom_centre(200.0, 50.0, 20.0),
            (540.0, 650.0, 740.0, 700.0)
        );
        assert_eq!(half_centre_x(0), 320.0);
        assert_eq!(half_centre_x(1), 960.0);
        let area = (0.0, 0.0, 310.0, 410.0);
        assert_eq!(
            grid_cell(area, 3, 4, 5.0, 0),
            Some((0.0, 0.0, 100.0, 98.75))
        );
        assert_eq!(
            grid_cell(area, 3, 4, 5.0, 4),
            Some((105.0, 103.75, 205.0, 202.5))
        );
        let last = grid_cell(area, 3, 4, 5.0, 11).unwrap();
        assert!((last.2 - 310.0).abs() < 1e-3 && (last.3 - 410.0).abs() < 1e-3);
        assert_eq!(grid_cell(area, 3, 4, 5.0, 12), None);
        assert_eq!(grid_cell(area, 0, 4, 5.0, 0), None);
    }

    #[test]
    fn nine_slice_pieces() {
        let p = nine_slice(
            (0.0, 0.0, 100.0, 40.0),
            16.0,
            [0.0, 0.0, 0.5, 0.5],
            (0.1, 0.1),
        );
        assert_eq!(p[0], ((0.0, 0.0, 16.0, 16.0), [0.0, 0.0, 0.1, 0.1]));
        assert_eq!(p[4], ((16.0, 16.0, 84.0, 24.0), [0.1, 0.1, 0.4, 0.4]));
        assert_eq!(p[8], ((84.0, 24.0, 100.0, 40.0), [0.4, 0.4, 0.5, 0.5]));
        // Corner shrinks for a small rect: no negative middle.
        let q = nine_slice(
            (0.0, 0.0, 20.0, 10.0),
            16.0,
            [0.0, 0.0, 1.0, 1.0],
            (0.2, 0.2),
        );
        assert_eq!(q[4].0, (5.0, 5.0, 15.0, 5.0));
        for (r, _) in q {
            assert!(r.2 >= r.0 && r.3 >= r.1);
        }
    }

    #[test]
    fn labels_fit() {
        // Height-limited.
        let r = fit_label((0.0, 0.0, 300.0, 60.0), 2.0, 0.5, 10.0).unwrap();
        assert_eq!(r, (120.0, 15.0, 180.0, 45.0));
        // Width-limited.
        let r = fit_label((0.0, 0.0, 100.0, 60.0), 8.0, 0.5, 10.0).unwrap();
        assert!((r.2 - r.0 - 80.0).abs() < 1e-4 && (r.3 - r.1 - 10.0).abs() < 1e-4);
        assert_eq!(fit_label((0.0, 0.0, 10.0, 60.0), 2.0, 0.5, 10.0), None);
        assert_eq!(fit_label((0.0, 0.0, 100.0, 60.0), 0.0, 0.5, 10.0), None);
    }
}
