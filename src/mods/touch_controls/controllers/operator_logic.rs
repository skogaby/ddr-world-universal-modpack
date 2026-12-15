//! The operator (TEST) menu's touch buttons, pure part (design R68 / R84,
//! E11; sweep G-P1-9).
//!
//! **R84.** The buttons are the SMX overlay's menu-button cluster: the same
//! U / D / L / R diamonds and START square, size and per-side placement as
//! `smx_hardware`'s overlay (its button model, shared through
//! `touch_controls::smx_layout` and [`pad_logic::smx_button_rect`] — the
//! diamonds hit through their 44 px cells and draw at the SMX size), at the
//! SMX overlay scale about the bottom-corner anchors. Whichever cluster is
//! tapped, a key presses the button the ark's menu reads for it
//! ([`press_side`]; binary-verified, research `G_operator_menu_rows.md`):
//! ENTER = P1 or P2 START (or SERVICE), cursor −1 = P1 UP / P1 LEFT / P2 UP,
//! cursor +1 = P1 DOWN / P1 RIGHT / P2 DOWN (or TEST), and a **value change
//! = P2 LEFT / RIGHT only** — so UP / DOWN / START press P1's buttons and
//! LEFT / RIGHT press P2's (the ark reads the raw IO: P2 need not be
//! entered, and `input_manager`'s menu producer does not gate on entry).
//! (R68 placed five widgets at the ark's own touch-button percentages —
//! `ArkTestModeInstance::fn_f7e0`: Up 86 %,5 % · Down 86 %,21 % · Left
//! 80 %,13 % · Right 92 %,13 % · Enter 80 %,21 % of the screen — which the
//! maintainer found awkward.)
//!
//! [`layout`] keeps each side's cluster inside the visible columns (the SD
//! crop hides x < 160 / ≥ 1120: the cluster shifts in as a whole, its shape
//! kept; a cluster wider than the visible columns is not shown). The TEST
//! menu's SD letterbox leaves the whole canvas visible.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::super::pad_logic::smx_button_rect;
use super::super::smx_layout::{self as smx, ButtonKind, MenuButton};
use super::super::widgets_logic::{Body, Label, Rect, SmxCell, WidgetId, WidgetList, WidgetSpec};

/// Operator widget ids: `OPERATOR_ID_BASE + side × 0x10 + key index` (the
/// pad uses 0x1000.., results CONTINUE 1).
pub const OPERATOR_ID_BASE: u32 = 0x3000;
/// Minimum time between two Enter presses.
pub const ENTER_INTERVAL_MS: u64 = 500;

/// One of the cluster's five buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
}

impl OperatorKey {
    pub const ALL: [OperatorKey; 5] = [
        OperatorKey::Up,
        OperatorKey::Down,
        OperatorKey::Left,
        OperatorKey::Right,
        OperatorKey::Enter,
    ];

    fn index(self) -> usize {
        match self {
            OperatorKey::Up => 0,
            OperatorKey::Down => 1,
            OperatorKey::Left => 2,
            OperatorKey::Right => 3,
            OperatorKey::Enter => 4,
        }
    }

    fn of_menu(m: MenuButton) -> OperatorKey {
        match m {
            MenuButton::Up => OperatorKey::Up,
            MenuButton::Down => OperatorKey::Down,
            MenuButton::Left => OperatorKey::Left,
            MenuButton::Right => OperatorKey::Right,
            MenuButton::Start => OperatorKey::Enter,
        }
    }

    pub fn label(self) -> Label {
        match self {
            OperatorKey::Up => Label::Up,
            OperatorKey::Down => Label::Down,
            OperatorKey::Left => Label::Left,
            OperatorKey::Right => Label::Right,
            OperatorKey::Enter => Label::Enter,
        }
    }

    /// The side whose menu button this key presses, from either cluster:
    /// LEFT / RIGHT = P2 (the ark's value change), the rest P1.
    pub fn press_side(self) -> usize {
        match self {
            OperatorKey::Left | OperatorKey::Right => 1,
            OperatorKey::Up | OperatorKey::Down | OperatorKey::Enter => 0,
        }
    }

    /// The SMX art: the diamonds, START's square.
    pub fn body(self) -> Body {
        Body::Smx(SmxCell::Menu {
            diamond: self != OperatorKey::Enter,
        })
    }
}

pub fn widget_id(side: usize, key: OperatorKey) -> WidgetId {
    OPERATOR_ID_BASE + (side.min(1) as u32) * 0x10 + key.index() as u32
}

/// `(cluster side, key)` of an operator widget id.
pub fn decode_id(id: WidgetId) -> Option<(usize, OperatorKey)> {
    let rel = id.checked_sub(OPERATOR_ID_BASE)?;
    let (side, k) = ((rel / 0x10) as usize, (rel % 0x10) as usize);
    if side > 1 {
        return None;
    }
    Some((side, *OperatorKey::ALL.get(k)?))
}

/// One cluster button: its side, key and hit rect.
pub type Cell = (usize, OperatorKey, Rect);

/// Both clusters at SMX overlay scale `scale` on a canvas whose visible
/// columns are `visible_x`.
pub fn layout(scale: f32, visible_x: (f32, f32)) -> Vec<Cell> {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let buttons = smx::build_buttons([false; 2]);
    let mut out = Vec::with_capacity(10);
    for side in 0..2 {
        let cells: Vec<Cell> = buttons
            .iter()
            .filter(|b| b.player == side)
            .filter_map(|b| match b.kind {
                ButtonKind::Menu(m) => Some((side, OperatorKey::of_menu(m), smx_button_rect(b, s))),
                _ => None,
            })
            .collect();
        let x0 = cells.iter().map(|c| c.2 .0).fold(f32::INFINITY, f32::min);
        let x1 = cells
            .iter()
            .map(|c| c.2 .2)
            .fold(f32::NEG_INFINITY, f32::max);
        let Some(dx) = shift(x0, x1, visible_x.0, visible_x.1) else {
            continue;
        };
        out.extend(
            cells
                .into_iter()
                .map(|(sd, k, r)| (sd, k, (r.0 + dx, r.1, r.2 + dx, r.3))),
        );
    }
    out
}

/// The offset that moves `[a, b]` inside `[lo, hi]` (0 when it already is).
fn shift(a: f32, b: f32, lo: f32, hi: f32) -> Option<f32> {
    if !(a.is_finite() && b.is_finite()) || b - a > hi - lo {
        return None;
    }
    Some(if a < lo {
        lo - a
    } else if b > hi {
        hi - b
    } else {
        0.0
    })
}

/// Declare the cluster widgets (SMX menu art, tagged with their cluster's
/// side for the flash; the key's [`OperatorKey::press_side`] is pressed).
pub fn declare(cells: &[Cell], out: &mut WidgetList) {
    for &(side, key, rect) in cells {
        out.push(
            WidgetSpec::new(widget_id(side, key), rect, key.body(), key.label()).for_side(side),
        );
    }
}

/// Enter pacing (Enter presses P1 START): one START per [`ENTER_INTERVAL_MS`] and none while a P1
/// press is still in flight, so a double tap never executes twice. Arrows
/// queue behind each other (the producer paces them).
#[derive(Clone, Copy, Debug, Default)]
pub struct OperatorTaps {
    last_enter_ms: Option<u64>,
}

impl OperatorTaps {
    /// Whether a tap on `key` at `now` presses it (`idle` = no menu press of
    /// the key's [`OperatorKey::press_side`] held or queued; only Enter — P1
    /// START — waits for it).
    pub fn accept(&mut self, key: OperatorKey, now: u64, idle: bool) -> bool {
        if key != OperatorKey::Enter {
            return true;
        }
        let recent = self
            .last_enter_ms
            .is_some_and(|t| now.saturating_sub(t) < ENTER_INTERVAL_MS);
        if recent || !idle {
            return false;
        }
        self.last_enter_ms = Some(now);
        true
    }

    pub fn reset(&mut self) {
        self.last_enter_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: (f32, f32) = (0.0, 1280.0);

    fn overlaps(a: Rect, b: Rect) -> bool {
        a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
    }

    fn near(a: Rect, b: Rect) -> bool {
        (a.0 - b.0).abs() < 1e-3
            && (a.1 - b.1).abs() < 1e-3
            && (a.2 - b.2).abs() < 1e-3
            && (a.3 - b.3).abs() < 1e-3
    }

    fn cell(l: &[Cell], side: usize, key: OperatorKey) -> Rect {
        l.iter()
            .find(|c| c.0 == side && c.1 == key)
            .map(|c| c.2)
            .unwrap()
    }

    #[test]
    fn the_clusters_are_the_smx_menu_buttons() {
        for scale in [0.5, 1.0, 1.5] {
            let l = layout(scale, FULL);
            assert_eq!(l.len(), 10);
            for b in smx::build_buttons([false; 2]) {
                if let ButtonKind::Menu(m) = b.kind {
                    let r = cell(&l, b.player, OperatorKey::of_menu(m));
                    assert!(near(r, smx_button_rect(&b, scale)), "{m:?} {scale}");
                    // The SMX button's own centre is the cell's.
                    let c = b.corners(scale, 0.0);
                    let cx = (c[0][0] + c[1][0] + c[2][0] + c[3][0]) / 4.0;
                    let cy = (c[0][1] + c[1][1] + c[2][1] + c[3][1]) / 4.0;
                    assert!(((r.0 + r.2) / 2.0 - cx).abs() < 1e-3);
                    assert!(((r.1 + r.3) / 2.0 - cy).abs() < 1e-3);
                }
            }
            // P1 bottom left, P2 bottom right; no two cells overlap.
            for (i, a) in l.iter().enumerate() {
                if a.0 == 0 {
                    assert!(a.2 .2 <= 640.0);
                } else {
                    assert!(a.2 .0 >= 640.0);
                }
                assert!(a.2 .3 <= 720.0 + 1e-3 && a.2 .1 >= 360.0, "{a:?}");
                for b in l.iter().skip(i + 1) {
                    assert!(!overlaps(a.2, b.2), "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_crop_shifts_each_cluster_into_the_visible_columns() {
        let full = layout(1.0, FULL);
        let crop = layout(1.0, (160.0, 1120.0));
        assert_eq!(crop.len(), 10);
        for side in 0..2 {
            let x0 = crop
                .iter()
                .filter(|c| c.0 == side)
                .map(|c| c.2 .0)
                .fold(f32::INFINITY, f32::min);
            let x1 = crop
                .iter()
                .filter(|c| c.0 == side)
                .map(|c| c.2 .2)
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(x0 >= 160.0 - 1e-3 && x1 <= 1120.0 + 1e-3);
            // The shape is kept: one offset for the whole cluster.
            let d = cell(&crop, side, OperatorKey::Up).0 - cell(&full, side, OperatorKey::Up).0;
            for k in OperatorKey::ALL {
                let (a, b) = (cell(&crop, side, k), cell(&full, side, k));
                assert!((a.0 - b.0 - d).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3);
            }
        }
        assert!(
            (crop
                .iter()
                .filter(|c| c.0 == 0)
                .map(|c| c.2 .0)
                .fold(f32::INFINITY, f32::min)
                - 160.0)
                .abs()
                < 1e-3
        );
        // Columns narrower than a cluster: none shown.
        assert!(layout(1.0, (600.0, 700.0)).is_empty());
    }

    #[test]
    fn ids_round_trip_and_stay_clear_of_other_widgets() {
        for side in 0..2 {
            for k in OperatorKey::ALL {
                let id = widget_id(side, k);
                assert_eq!(decode_id(id), Some((side, k)));
                assert!((0x3000..0x3020).contains(&id));
            }
        }
        for id in [0, 1, 0x1000, 0x1105, 0x2fff, 0x3005, 0x3015, 0x3020, 0x3100] {
            assert_eq!(decode_id(id), None, "{id:#x}");
        }
    }

    #[test]
    fn declared_widgets_use_the_smx_art_and_hit_their_centres() {
        let l = layout(1.0, FULL);
        let mut list = WidgetList::new();
        declare(&l, &mut list);
        assert_eq!(list.specs().len(), 10);
        for s in list.specs() {
            let (side, k) = decode_id(s.id).expect("operator id");
            assert_eq!(s.side, Some(side));
            assert!(!s.private);
            assert_eq!(s.art.label, k.label());
            assert_eq!(
                s.art.body,
                Body::Smx(SmxCell::Menu {
                    diamond: k != OperatorKey::Enter
                })
            );
            let (cx, cy) = ((s.rect.0 + s.rect.2) / 2.0, (s.rect.1 + s.rect.3) / 2.0);
            assert_eq!(list.hit(cx, cy).map(|h| h.id), Some(s.id));
        }
    }

    #[test]
    fn keys_press_the_side_the_ark_menu_reads() {
        // ENTER = P1 START; UP / DOWN = P1 (cursor); LEFT / RIGHT = P2 (the
        // only value change), from either cluster.
        assert_eq!(OperatorKey::Enter.press_side(), 0);
        assert_eq!(OperatorKey::Up.press_side(), 0);
        assert_eq!(OperatorKey::Down.press_side(), 0);
        assert_eq!(OperatorKey::Left.press_side(), 1);
        assert_eq!(OperatorKey::Right.press_side(), 1);
        for side in 0..2 {
            for k in OperatorKey::ALL {
                let (s, key) = decode_id(widget_id(side, k)).unwrap();
                assert_eq!((s, key.press_side()), (side, k.press_side()));
            }
        }
    }

    #[test]
    fn enter_is_paced_and_waits_for_p1() {
        let mut t = OperatorTaps::default();
        assert!(t.accept(OperatorKey::Enter, 1000, true));
        assert!(!t.accept(OperatorKey::Enter, 1200, true), "double tap");
        assert!(t.accept(OperatorKey::Up, 1201, false), "arrows queue");
        assert!(t.accept(OperatorKey::Down, 1202, false));
        assert!(!t.accept(OperatorKey::Enter, 1600, false), "P1 still busy");
        assert!(t.accept(OperatorKey::Enter, 1601, true));
        t.reset();
        assert!(t.accept(OperatorKey::Enter, 1700, true));
    }
}
