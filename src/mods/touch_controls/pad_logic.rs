//! The per-side touch pad, pure part (design R70 / R80 / R92, R63's PIN
//! keys, R41 / E4; sweep G-P0-2 / G-P2-11, §4.3, §4.7): key ids, the key → action
//! table, the layout (with the optional digit shuffle and the optional
//! menu-arrow cluster), the show / hide state machine (manual toggle by the
//! lower hot corner, auto-show on the side's PIN step), the privacy tail and
//! the per-side action pacing.
//!
//! **Keys (R92: the SMX overlay's full set).** HIDE OVERLAY (hides this
//! side's pad, as the lower hot corner does), INSERT CARD when the side has
//! a card id, 0–9, 00 and the blank decimal key (pinpad 11, as the SMX
//! overlay sends it) always; CLEAR (LEFT) and CANCEL (START + RIGHT on one
//! poll) on the side's PIN step only; U / D / L / R / START behind the
//! "Pad Arrows" setting (`pad_arrows`).
//!
//! **Layout (R80 / R92 / R100).** The retired SMX touch overlay's button
//! model ([`super::pad_model`], moved here unchanged), one column stack at
//! the "Pad Scale" setting (about the same top-corner anchors): HIDE OVERLAY and INSERT CARD on that side's SMX
//! toggle / card rects, the keypad on its SMX pinpad rects — so with a card
//! the touch pad is the SMX overlay, key for key. Without a card the pinpad
//! moves up into the card's slot (the SMX overlay keeps the gap; the pad
//! never shows one). A PIN step never moves anything: CLEAR and CANCEL
//! continue the stack downward, card-sized on the column, one stack gap
//! apart (with the arrows on and a card, CANCEL meets the
//! menu-nav cluster above ~145 % scale). Every gap of the column is the SMX
//! stack gap. The arrow cluster sits on the SMX menu-nav centres
//! (bottom-corner anchored; the diamonds as [`ARROW_CELL`] squares).
//!
//! **Show / hide.** Visible = pads allowed in this scene (not gameplay) and
//! the side not suppressed (a bot side)
//! and (toggled on, or on a PIN step the player did not dismiss). A toggle
//! hides a shown pad (dismissing the PIN step's auto-show for that visit)
//! and shows a hidden one; a PIN visit that ends forgets its dismissal.
//!
//! **Privacy.** The pad's widgets are private; the redaction lasts
//! [`PRIVACY_TAIL_MS`] after the last pad hid ([`PadState::private`]).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh` mounts it
//! with `pad_model`).

use super::pad_model::{self as smx, ButtonKind};
use super::widgets_logic::Rect;

/// Pad widget ids: `PAD_ID_BASE + side * 0x100 + key code` (controllers
/// use small ids).
pub const PAD_ID_BASE: u32 = 0x1000;
/// The menu-nav diamonds' axis-aligned hit cell (authored px; the SMX
/// diamonds are 50 px squares turned 45°, so 44 px cells keep the cluster's
/// keys apart).
pub const ARROW_CELL: f32 = 44.0;
/// The pad scale range (percent) and its default (= `settings`').
pub const SCALE_PCT_RANGE: (i32, i32) = (50, 150);
pub const DEFAULT_SCALE_PCT: i32 = 100;
/// The canvas columns visible at the SD 4:3 crop.
pub const SAFE_X: (f32, f32) = (160.0, 1120.0);
/// Redaction after the last pad hid.
pub const PRIVACY_TAIL_MS: u64 = 1000;
/// Time between two pad actions of one side (a pinpad pulse is 120 ms).
pub const ACTION_SPACING_MS: u64 = 200;
/// Time between two INSERT CARDs of one side (a scan episode is ~2 s).
pub const CARD_INTERVAL_MS: u64 = 3000;
/// Pad actions queued per side.
pub const ACTION_QUEUE_CAP: usize = 8;
/// The keypad's digits in its fixed order (cells 0..=9: 7 8 9 / 4 5 6 /
/// 1 2 3 / 0).
pub const FIXED_DIGITS: [u8; 10] = [7, 8, 9, 4, 5, 6, 1, 2, 3, 0];

/// A pad key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadKey {
    Digit(u8),
    DoubleZero,
    /// The blank decimal key of the SMX / Konami pinpad (pinpad 11).
    Decimal,
    InsertCard,
    Clear,
    Cancel,
    Up,
    Down,
    Left,
    Right,
    Start,
    /// HIDE OVERLAY: hides this side's pad.
    Hide,
}

impl PadKey {
    fn code(self) -> u32 {
        match self {
            PadKey::Digit(d) => u32::from(d.min(9)),
            PadKey::DoubleZero => 10,
            PadKey::InsertCard => 11,
            PadKey::Clear => 12,
            PadKey::Cancel => 13,
            PadKey::Up => 14,
            PadKey::Down => 15,
            PadKey::Left => 16,
            PadKey::Right => 17,
            PadKey::Start => 18,
            PadKey::Decimal => 19,
            PadKey::Hide => 20,
        }
    }

    fn from_code(c: u32) -> Option<PadKey> {
        Some(match c {
            0..=9 => PadKey::Digit(c as u8),
            10 => PadKey::DoubleZero,
            11 => PadKey::InsertCard,
            12 => PadKey::Clear,
            13 => PadKey::Cancel,
            14 => PadKey::Up,
            15 => PadKey::Down,
            16 => PadKey::Left,
            17 => PadKey::Right,
            18 => PadKey::Start,
            19 => PadKey::Decimal,
            20 => PadKey::Hide,
            _ => return None,
        })
    }
}

/// The widget id of `side`'s `key`.
pub fn widget_id(side: usize, key: PadKey) -> u32 {
    PAD_ID_BASE + (side.min(1) as u32) * 0x100 + key.code()
}

/// The side and key of a pad widget id (`None` = not a pad widget).
pub fn decode_id(id: u32) -> Option<(usize, PadKey)> {
    let rel = id.checked_sub(PAD_ID_BASE)?;
    let side = (rel / 0x100) as usize;
    if side > 1 {
        return None;
    }
    Some((side, PadKey::from_code(rel % 0x100)?))
}

/// A menu button (mirrors `input_manager::MenuButton`; mapped by `pad`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    Start,
    Up,
    Down,
    Left,
    Right,
}

/// What a key does for its side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadAction {
    /// A pinpad key pulse (`0..=9`, `10` = "00", `11` = the decimal key).
    Pinpad(usize),
    /// A card scan with the side's card id.
    Card,
    Menu(PadButton),
    /// Two menu buttons on the same poll.
    Combo(PadButton, PadButton),
    /// Hide this side's pad (local, never injected).
    Hide,
}

/// R70 / R63 / §4.3: the key → action table.
pub fn action(key: PadKey) -> PadAction {
    match key {
        PadKey::Digit(d) => PadAction::Pinpad(usize::from(d.min(9))),
        PadKey::DoubleZero => PadAction::Pinpad(10),
        PadKey::Decimal => PadAction::Pinpad(11),
        PadKey::InsertCard => PadAction::Card,
        PadKey::Clear => PadAction::Menu(PadButton::Left),
        PadKey::Cancel => PadAction::Combo(PadButton::Start, PadButton::Right),
        PadKey::Up => PadAction::Menu(PadButton::Up),
        PadKey::Down => PadAction::Menu(PadButton::Down),
        PadKey::Left => PadAction::Menu(PadButton::Left),
        PadKey::Right => PadAction::Menu(PadButton::Right),
        PadKey::Start => PadAction::Menu(PadButton::Start),
        PadKey::Hide => PadAction::Hide,
    }
}

/// The digits' cell order: fixed, or shuffled from `seed` (E4's optional
/// `pin_pad_shuffle`, once per PIN step).
pub fn digit_order(seed: Option<u64>) -> [u8; 10] {
    let mut d = FIXED_DIGITS;
    let Some(seed) = seed else {
        return d;
    };
    // xorshift64*, never seeded with 0.
    let mut x = seed | 1;
    let mut next = || {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    for i in (1..d.len()).rev() {
        let j = (next() % (i as u64 + 1)) as usize;
        d.swap(i, j);
    }
    d
}

/// The pad scale factor of a percent (clamped to [`SCALE_PCT_RANGE`]).
pub fn scale_of_pct(pct: i32) -> f32 {
    pct.clamp(SCALE_PCT_RANGE.0, SCALE_PCT_RANGE.1) as f32 / 100.0
}

/// What one side's pad shows this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadView {
    pub side: usize,
    /// The side's PIN step is active (CLEAR / CANCEL).
    pub pin: bool,
    /// The side has a card id (INSERT CARD).
    pub has_card: bool,
    /// The operator's menu-arrow cluster.
    pub arrows: bool,
    /// The digits' cell order ([`digit_order`]).
    pub digits: [u8; 10],
    /// The pad scale ([`scale_of_pct`]).
    pub scale: f32,
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// An authored `w × h` box centred at `(cx, cy)`, scaled by `s` about
/// `anchor` (the SMX cluster transform).
fn scaled(anchor: [f32; 2], cx: f32, cy: f32, w: f32, h: f32, s: f32) -> Rect {
    let map = |x: f32, y: f32| {
        (
            anchor[0] + (x - anchor[0]) * s,
            anchor[1] + (y - anchor[1]) * s,
        )
    };
    let (x0, y0) = map(cx - w / 2.0, cy - h / 2.0);
    let (x1, y1) = map(cx + w / 2.0, cy + h / 2.0);
    (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))
}

/// An SMX button's hit rect at scale `s`: its own rect, or for a turned
/// menu diamond the [`ARROW_CELL`] square on its centre (shared with the
/// operator-menu cluster).
pub fn smx_button_rect(b: &smx::Button, s: f32) -> Rect {
    let w = if b.rotated { ARROW_CELL } else { b.w };
    let h = if b.rotated { ARROW_CELL } else { b.h };
    scaled(b.anchor, b.cx, b.cy, w, h, s)
}

/// The keys of `view` and their rects (canvas px).
pub fn layout(view: &PadView) -> Vec<(PadKey, Rect)> {
    let side = view.side.min(1);
    let s = if view.scale.is_finite() && view.scale > 0.0 {
        view.scale
    } else {
        1.0
    };
    let buttons: Vec<smx::Button> = smx::build_buttons([true, true])
        .into_iter()
        .filter(|b| b.player == side)
        .collect();
    let mut out = Vec::with_capacity(21);
    let find = |kind: ButtonKind| buttons.iter().find(|b| b.kind == kind);
    let (Some(toggle), Some(card)) = (find(ButtonKind::Visibility), find(ButtonKind::CardIn))
    else {
        return out;
    };
    out.push((PadKey::Hide, smx_button_rect(toggle, s)));
    if view.has_card {
        out.push((PadKey::InsertCard, smx_button_rect(card, s)));
    }
    // Without a card the pinpad takes the card's slot (authored px).
    let lift = if view.has_card {
        0.0
    } else {
        card.cy - toggle.cy
    };
    let pinpad = || {
        buttons
            .iter()
            .filter(|b| matches!(b.kind, ButtonKind::Pinpad(_)))
    };
    for b in pinpad() {
        let ButtonKind::Pinpad(k) = b.kind else {
            continue;
        };
        let key = match k {
            0..=9 => {
                let cell = FIXED_DIGITS.iter().position(|d| *d == k);
                let digit = cell.and_then(|i| view.digits.get(i)).copied();
                PadKey::Digit(digit.unwrap_or(k))
            }
            10 => PadKey::DoubleZero,
            _ => PadKey::Decimal,
        };
        out.push((key, scaled(b.anchor, b.cx, b.cy - lift, b.w, b.h, s)));
    }
    if view.pin {
        // The gap the SMX stack keeps between the card and the pinpad.
        let pinpad_top = pinpad()
            .map(|b| b.cy - b.h / 2.0)
            .fold(f32::INFINITY, f32::min);
        let pinpad_bottom = pinpad()
            .map(|b| b.cy + b.h / 2.0)
            .fold(f32::NEG_INFINITY, f32::max);
        let gap = (pinpad_top - (card.cy + card.h / 2.0)).max(0.0);
        if pinpad_bottom.is_finite() {
            let clear_cy = pinpad_bottom - lift + gap + card.h / 2.0;
            let cancel_cy = clear_cy + card.h + gap;
            let at = |cy: f32| scaled(card.anchor, card.cx, cy, card.w, card.h, s);
            out.push((PadKey::Clear, at(clear_cy)));
            out.push((PadKey::Cancel, at(cancel_cy)));
        }
    }
    if view.arrows {
        for b in &buttons {
            if let ButtonKind::Menu(m) = b.kind {
                let key = match m {
                    smx::MenuButton::Start => PadKey::Start,
                    smx::MenuButton::Up => PadKey::Up,
                    smx::MenuButton::Down => PadKey::Down,
                    smx::MenuButton::Left => PadKey::Left,
                    smx::MenuButton::Right => PadKey::Right,
                };
                out.push((key, smx_button_rect(b, s)));
            }
        }
    }
    out
}

/// This frame's facts for the show / hide rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadInputs {
    /// Pads may show in this scene (not gameplay, the mod menu closed).
    pub allowed: bool,
    /// The side's entry window is on a PIN step.
    pub pin: [bool; 2],
    /// The side is a bot (never shows a pad).
    pub suppressed: [bool; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Side {
    manual: bool,
    pin: bool,
    dismissed: bool,
    visits: u32,
}

impl Side {
    fn visible(&self, inp: &PadInputs, side: usize) -> bool {
        inp.allowed
            && !inp.suppressed.get(side).copied().unwrap_or(true)
            && (self.manual || (self.pin && !self.dismissed))
    }
}

/// Both sides' show / hide state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadState {
    sides: [Side; 2],
    last_visible_ms: Option<u64>,
}

impl PadState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply this frame's facts; returns which pads are visible.
    pub fn update(&mut self, inp: &PadInputs, now_ms: u64) -> [bool; 2] {
        let mut vis = [false; 2];
        for (i, s) in self.sides.iter_mut().enumerate() {
            let pin = inp.pin.get(i).copied().unwrap_or(false);
            if pin != s.pin {
                // A PIN visit starts or ends: its dismissal is forgotten.
                s.dismissed = false;
                if pin {
                    s.visits = s.visits.wrapping_add(1);
                }
                s.pin = pin;
            }
            if let Some(v) = vis.get_mut(i) {
                *v = s.visible(inp, i);
            }
        }
        if vis.iter().any(|v| *v) {
            self.last_visible_ms = Some(now_ms);
        }
        vis
    }

    /// The lower hot corner of `side` fired: hide a shown pad (dismissing
    /// the PIN step's auto-show), show a hidden one. Returns the new
    /// visibility.
    pub fn toggle(&mut self, side: usize, inp: &PadInputs) -> bool {
        let Some(s) = self.sides.get_mut(side) else {
            return false;
        };
        if s.visible(inp, side) {
            s.manual = false;
            if s.pin {
                s.dismissed = true;
            }
        } else {
            s.manual = true;
            s.dismissed = false;
        }
        s.visible(inp, side)
    }

    /// PIN visits of `side` so far (re-seeds the shuffle per visit).
    pub fn visits(&self, side: usize) -> u32 {
        self.sides.get(side).map_or(0, |s| s.visits)
    }

    /// R41: redact while a pad is visible and [`PRIVACY_TAIL_MS`] after.
    pub fn private(&self, visible: [bool; 2], now_ms: u64) -> bool {
        visible.iter().any(|v| *v)
            || self
                .last_visible_ms
                .is_some_and(|t| now_ms.saturating_sub(t) < PRIVACY_TAIL_MS)
    }

    /// Forget the manual toggles (mod disable).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// One side's pad actions, in tap order, [`ACTION_SPACING_MS`] apart (two
/// quick taps of one digit would otherwise merge into one pulse), INSERT
/// CARD at most every [`CARD_INTERVAL_MS`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionPacer {
    queue: Vec<PadAction>,
    last_ms: Option<u64>,
    last_card_ms: Option<u64>,
}

impl ActionPacer {
    /// Queue an action; false when dropped (queue full, card too soon).
    pub fn push(&mut self, a: PadAction, now_ms: u64) -> bool {
        if self.queue.len() >= ACTION_QUEUE_CAP {
            return false;
        }
        if a == PadAction::Card {
            let queued = self.queue.contains(&PadAction::Card);
            let recent = self
                .last_card_ms
                .is_some_and(|t| now_ms.saturating_sub(t) < CARD_INTERVAL_MS);
            if queued || recent {
                return false;
            }
        }
        self.queue.push(a);
        true
    }

    /// The action to run now, if one is due.
    pub fn poll(&mut self, now_ms: u64) -> Option<PadAction> {
        if self.queue.is_empty()
            || self
                .last_ms
                .is_some_and(|t| now_ms.saturating_sub(t) < ACTION_SPACING_MS)
        {
            return None;
        }
        let a = self.queue.remove(0);
        self.last_ms = Some(now_ms);
        if a == PadAction::Card {
            self.last_card_ms = Some(now_ms);
        }
        Some(a)
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KEYS: [PadKey; 21] = [
        PadKey::Hide,
        PadKey::Digit(0),
        PadKey::Digit(1),
        PadKey::Digit(2),
        PadKey::Digit(3),
        PadKey::Digit(4),
        PadKey::Digit(5),
        PadKey::Digit(6),
        PadKey::Digit(7),
        PadKey::Digit(8),
        PadKey::Digit(9),
        PadKey::DoubleZero,
        PadKey::Decimal,
        PadKey::InsertCard,
        PadKey::Clear,
        PadKey::Cancel,
        PadKey::Up,
        PadKey::Down,
        PadKey::Left,
        PadKey::Right,
        PadKey::Start,
    ];

    fn view(side: usize, pin: bool, has_card: bool, arrows: bool) -> PadView {
        PadView {
            side,
            pin,
            has_card,
            arrows,
            digits: FIXED_DIGITS,
            scale: 1.0,
        }
    }

    fn keys(l: &[(PadKey, Rect)]) -> Vec<PadKey> {
        l.iter().map(|(k, _)| *k).collect()
    }

    fn at(l: &[(PadKey, Rect)], k: PadKey) -> Rect {
        l.iter().find(|(x, _)| *x == k).map(|(_, r)| *r).unwrap()
    }

    fn near(a: Rect, b: Rect) -> bool {
        (a.0 - b.0).abs() < 1e-3
            && (a.1 - b.1).abs() < 1e-3
            && (a.2 - b.2).abs() < 1e-3
            && (a.3 - b.3).abs() < 1e-3
    }

    /// The SMX overlay's own rect of a button (its `corners` at `scale`).
    fn smx_rect(b: &smx::Button, scale: f32) -> Rect {
        let c = b.corners(scale, 0.0);
        let xs = c.iter().map(|p| p[0]);
        let ys = c.iter().map(|p| p[1]);
        (
            xs.clone().fold(f32::INFINITY, f32::min),
            ys.clone().fold(f32::INFINITY, f32::min),
            xs.fold(f32::NEG_INFINITY, f32::max),
            ys.fold(f32::NEG_INFINITY, f32::max),
        )
    }

    #[test]
    fn ids_round_trip_and_stay_apart_from_controller_ids() {
        for side in 0..2 {
            for k in ALL_KEYS {
                let id = widget_id(side, k);
                assert_eq!(decode_id(id), Some((side, k)));
            }
        }
        assert_eq!(decode_id(0), None);
        assert_eq!(decode_id(7), None);
        assert_eq!(decode_id(PAD_ID_BASE + 21), None);
        assert_eq!(decode_id(PAD_ID_BASE + 0x200), None);
        assert_ne!(
            widget_id(0, PadKey::Digit(1)),
            widget_id(1, PadKey::Digit(1))
        );
    }

    #[test]
    fn key_action_table() {
        for d in 0..10u8 {
            assert_eq!(action(PadKey::Digit(d)), PadAction::Pinpad(usize::from(d)));
        }
        assert_eq!(action(PadKey::DoubleZero), PadAction::Pinpad(10));
        // The blank key sends the decimal key, as the SMX overlay does.
        assert_eq!(action(PadKey::Decimal), PadAction::Pinpad(11));
        assert_eq!(action(PadKey::InsertCard), PadAction::Card);
        assert_eq!(action(PadKey::Clear), PadAction::Menu(PadButton::Left));
        // §4.3: START and RIGHT edges on the same poll.
        assert_eq!(
            action(PadKey::Cancel),
            PadAction::Combo(PadButton::Start, PadButton::Right)
        );
        assert_eq!(action(PadKey::Up), PadAction::Menu(PadButton::Up));
        assert_eq!(action(PadKey::Down), PadAction::Menu(PadButton::Down));
        assert_eq!(action(PadKey::Left), PadAction::Menu(PadButton::Left));
        assert_eq!(action(PadKey::Right), PadAction::Menu(PadButton::Right));
        assert_eq!(action(PadKey::Start), PadAction::Menu(PadButton::Start));
        assert_eq!(action(PadKey::Hide), PadAction::Hide);
    }

    #[test]
    fn shuffle_is_a_permutation_and_seeded() {
        assert_eq!(digit_order(None), FIXED_DIGITS);
        let mut differs = 0;
        for seed in 0..50u64 {
            let d = digit_order(Some(seed));
            let mut sorted = d;
            sorted.sort_unstable();
            assert_eq!(sorted, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], "seed {seed}");
            assert_eq!(d, digit_order(Some(seed)));
            if d != FIXED_DIGITS {
                differs += 1;
            }
        }
        assert!(differs > 40);
        assert_ne!(digit_order(Some(1)), digit_order(Some(2)));
    }

    #[test]
    fn keypad_and_card_are_the_smx_buttons_at_every_scale() {
        for side in 0..2 {
            for pct in [50, 100, 125, 150] {
                let mut v = view(side, false, true, false);
                v.scale = scale_of_pct(pct);
                let l = layout(&v);
                let mut matched = 0;
                for b in smx::build_buttons([true, true])
                    .iter()
                    .filter(|b| b.player == side)
                {
                    let key = match b.kind {
                        ButtonKind::Pinpad(k @ 0..=9) => PadKey::Digit(k),
                        ButtonKind::Pinpad(10) => PadKey::DoubleZero,
                        ButtonKind::Pinpad(_) => PadKey::Decimal,
                        ButtonKind::CardIn => PadKey::InsertCard,
                        ButtonKind::Visibility => PadKey::Hide,
                        _ => continue,
                    };
                    assert!(
                        near(at(&l, key), smx_rect(b, v.scale)),
                        "side {side} {pct}% {key:?}"
                    );
                    matched += 1;
                }
                assert_eq!(matched, 14);
                assert_eq!(l.len(), 14);
            }
        }
        // Authored size: 30 px keys, the 120 × 30 card button.
        let l = layout(&view(0, false, true, false));
        let k = at(&l, PadKey::Digit(5));
        assert!(((k.2 - k.0) - 30.0).abs() < 1e-3 && ((k.3 - k.1) - 30.0).abs() < 1e-3);
        let c = at(&l, PadKey::InsertCard);
        assert!(((c.2 - c.0) - 120.0).abs() < 1e-3 && ((c.3 - c.1) - 30.0).abs() < 1e-3);
        let h = at(&l, PadKey::Hide);
        assert!(((h.2 - h.0) - 120.0).abs() < 1e-3 && ((h.3 - h.1) - 30.0).abs() < 1e-3);
        assert_eq!(scale_of_pct(10), 0.5);
        // The settings' "Pad Scale" range and default are the layout's.
        assert_eq!(SCALE_PCT_RANGE, super::super::settings::PAD_SCALE_RANGE);
        assert_eq!(DEFAULT_SCALE_PCT, super::super::settings::DEFAULT_PAD_SCALE);
        assert_eq!(scale_of_pct(400), 1.5);
    }

    #[test]
    fn the_diamond_cell_draws_the_smx_diamond() {
        let up = smx::build_buttons([false; 2])
            .into_iter()
            .find(|b| b.rotated)
            .unwrap();
        let drawn = ARROW_CELL * super::super::widgets_logic::DIAMOND_DRAW_SCALE;
        assert!((drawn - up.w).abs() < 1e-3);
    }

    #[test]
    fn keys_per_state() {
        let base = keys(&layout(&view(0, false, false, false)));
        assert_eq!(base.len(), 13);
        assert!(base.contains(&PadKey::DoubleZero) && base.contains(&PadKey::Decimal));
        assert!(base.contains(&PadKey::Hide));
        assert!(!base.contains(&PadKey::InsertCard));
        let card = keys(&layout(&view(0, false, true, false)));
        assert!(card.contains(&PadKey::InsertCard) && card.contains(&PadKey::Hide));
        assert!(!card.contains(&PadKey::Clear) && !card.contains(&PadKey::Cancel));
        // PIN step: CLEAR / CANCEL join; INSERT CARD stays with a card id.
        for has_card in [false, true] {
            let pin = keys(&layout(&view(0, true, has_card, false)));
            assert!(pin.contains(&PadKey::Clear) && pin.contains(&PadKey::Cancel));
            assert!(pin.contains(&PadKey::Hide));
            assert_eq!(pin.contains(&PadKey::InsertCard), has_card);
            assert_eq!(pin.len(), if has_card { 16 } else { 15 });
        }
        let arrows = keys(&layout(&view(1, false, true, true)));
        for k in [
            PadKey::Up,
            PadKey::Down,
            PadKey::Left,
            PadKey::Right,
            PadKey::Start,
        ] {
            assert!(arrows.contains(&k));
        }
        assert_eq!(arrows.len(), 19);
    }

    /// The column's buttons of `l` (all but the arrows), top to bottom.
    fn column(l: &[(PadKey, Rect)]) -> Vec<(PadKey, Rect)> {
        let mut c: Vec<(PadKey, Rect)> = l
            .iter()
            .filter(|(k, _)| {
                !matches!(
                    k,
                    PadKey::Up | PadKey::Down | PadKey::Left | PadKey::Right | PadKey::Start
                )
            })
            .copied()
            .collect();
        c.sort_by(|a, b| a.1 .1.total_cmp(&b.1 .1).then(a.1 .0.total_cmp(&b.1 .0)));
        c
    }

    #[test]
    fn the_column_has_no_gaps_in_any_configuration() {
        for side in 0..2 {
            for has_card in [false, true] {
                for pin in [false, true] {
                    for pct in [50, 100, 150] {
                        let mut v = view(side, pin, has_card, false);
                        v.scale = scale_of_pct(pct);
                        let l = layout(&v);
                        let col = column(&l);
                        // Distinct row tops, top to bottom: HIDE, [CARD], 4
                        // pinpad rows, [CLEAR, CANCEL].
                        let mut rows: Vec<(f32, f32)> = Vec::new();
                        for (_, r) in &col {
                            match rows.last_mut() {
                                Some(last) if (last.0 - r.1).abs() < 1e-3 => {
                                    last.1 = last.1.max(r.3)
                                }
                                _ => rows.push((r.1, r.3)),
                            }
                        }
                        let want = 1 + usize::from(has_card) + 4 + 2 * usize::from(pin);
                        assert_eq!(rows.len(), want, "side {side} card {has_card} pin {pin}");
                        // The top button is HIDE at the SMX toggle's place.
                        assert_eq!(col[0].0, PadKey::Hide);
                        let gap = 10.0 * v.scale;
                        for w in rows.windows(2) {
                            assert!(
                                (w[1].0 - w[0].1 - gap).abs() < 1e-3,
                                "side {side} card {has_card} pin {pin} {pct}%: {w:?}"
                            );
                        }
                        // CLEAR then CANCEL at the bottom on a PIN step.
                        if pin {
                            let n = col.len();
                            assert_eq!(col[n - 2].0, PadKey::Clear);
                            assert_eq!(col[n - 1].0, PadKey::Cancel);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn without_a_card_the_pinpad_takes_the_card_slot() {
        for side in 0..2 {
            let with = layout(&view(side, false, true, false));
            let without = layout(&view(side, false, false, false));
            let card = at(&with, PadKey::InsertCard);
            // The 7 key's row starts where the card did (same x).
            let k7 = at(&without, PadKey::Digit(7));
            assert!((k7.1 - card.1).abs() < 1e-3, "{k7:?} {card:?}");
            assert!(near(at(&without, PadKey::Hide), at(&with, PadKey::Hide)));
            let shift = at(&with, PadKey::Digit(7)).1 - k7.1;
            assert!((shift - 40.0).abs() < 1e-3);
            for (k, r) in with.iter().filter(|(k, _)| matches!(k, PadKey::Digit(_))) {
                let o = at(&without, *k);
                assert!(
                    (r.0 - o.0).abs() < 1e-3 && (r.1 - o.1 - shift).abs() < 1e-3,
                    "{k:?}"
                );
            }
        }
    }

    #[test]
    fn the_keypad_never_moves_on_a_pin_step() {
        for side in 0..2 {
            for has_card in [false, true] {
                let out = layout(&view(side, false, has_card, false));
                let pin = layout(&view(side, true, has_card, false));
                for (k, r) in &out {
                    assert!(near(at(&pin, *k), *r), "{k:?}");
                }
            }
        }
    }

    #[test]
    fn clear_and_cancel_continue_the_stack_below_the_pinpad() {
        for side in 0..2 {
            for scale in [1.0, 1.5] {
                let mut v = view(side, true, false, false);
                v.scale = scale;
                let l = layout(&v);
                let card = {
                    let mut c = v;
                    c.pin = false;
                    c.has_card = true;
                    at(&layout(&c), PadKey::InsertCard)
                };
                let bottom = l
                    .iter()
                    .filter(|(k, _)| {
                        matches!(k, PadKey::Digit(_) | PadKey::DoubleZero | PadKey::Decimal)
                    })
                    .map(|(_, r)| r.3)
                    .fold(f32::NEG_INFINITY, f32::max);
                let clear = at(&l, PadKey::Clear);
                let cancel = at(&l, PadKey::Cancel);
                // The SMX stack gap (10 authored px), card-sized, on the column.
                assert!((clear.1 - bottom - 10.0 * scale).abs() < 1e-3, "{clear:?}");
                assert!(
                    (cancel.1 - clear.3 - 10.0 * scale).abs() < 1e-3,
                    "{cancel:?}"
                );
                for r in [clear, cancel] {
                    assert!((r.0 - card.0).abs() < 1e-3 && (r.2 - card.2).abs() < 1e-3);
                    assert!(((r.3 - r.1) - (card.3 - card.1)).abs() < 1e-3);
                }
            }
        }
    }

    #[test]
    fn keypad_order_and_shuffled_cells() {
        let l = layout(&view(0, false, false, false));
        // Row 0 = 7 8 9 left to right, 1 under 4, 0 bottom left, 00 then the
        // blank key beside it.
        assert!(at(&l, PadKey::Digit(7)).0 < at(&l, PadKey::Digit(8)).0);
        assert_eq!(at(&l, PadKey::Digit(7)).1, at(&l, PadKey::Digit(9)).1);
        assert!(at(&l, PadKey::Digit(4)).1 < at(&l, PadKey::Digit(1)).1);
        assert_eq!(at(&l, PadKey::Digit(0)).0, at(&l, PadKey::Digit(1)).0);
        assert!(at(&l, PadKey::Digit(0)).1 > at(&l, PadKey::Digit(1)).1);
        assert_eq!(at(&l, PadKey::DoubleZero).1, at(&l, PadKey::Digit(0)).1);
        assert!(at(&l, PadKey::DoubleZero).0 < at(&l, PadKey::Decimal).0);
        // A shuffle moves digits between the same ten cells.
        let mut v = view(0, false, false, false);
        v.digits = digit_order(Some(99));
        let s = layout(&v);
        let digit_cells = |l: &[(PadKey, Rect)]| {
            let mut c: Vec<Rect> = l
                .iter()
                .filter(|(k, _)| matches!(k, PadKey::Digit(_)))
                .map(|(_, r)| *r)
                .collect();
            c.sort_by_key(|r| ((r.1 * 10.0) as i64, (r.0 * 10.0) as i64));
            c
        };
        assert_eq!(digit_cells(&l), digit_cells(&s));
        assert_ne!(keys(&l), keys(&s));
        assert_eq!(at(&l, PadKey::DoubleZero), at(&s, PadKey::DoubleZero));
        assert_eq!(at(&l, PadKey::Decimal), at(&s, PadKey::Decimal));
        let mut seen: Vec<PadKey> = keys(&s)
            .into_iter()
            .filter(|k| matches!(k, PadKey::Digit(_)))
            .collect();
        seen.sort_by_key(|k| match k {
            PadKey::Digit(d) => *d,
            _ => 99,
        });
        assert_eq!(seen, (0..10).map(PadKey::Digit).collect::<Vec<_>>());
    }

    #[test]
    fn keys_stay_apart_on_their_side_of_the_canvas() {
        for side in 0..2 {
            for arrows in [false, true] {
                for pin in [false, true] {
                    // CANCEL reaches the menu-nav cluster above ~145 % (the
                    // operator's arrows on a PIN step only).
                    let top = if pin && arrows { 140 } else { 150 };
                    for (pct, has_card) in [50, 100, top]
                        .into_iter()
                        .flat_map(|p| [(p, true), (p, false)])
                    {
                        let mut v = view(side, pin, has_card, arrows);
                        v.scale = scale_of_pct(pct);
                        let l = layout(&v);
                        for (k, r) in &l {
                            assert!(r.0 >= 0.0 && r.2 <= 1280.0, "{k:?} {r:?}");
                            assert!(r.1 >= 0.0 && r.3 <= 720.0, "{k:?} {r:?}");
                            assert!(r.2 > r.0 && r.3 > r.1);
                            // The P1 pad stays on the left half, P2 on the right.
                            if side == 0 {
                                assert!(r.2 <= 640.0, "{k:?} {r:?}");
                            } else {
                                assert!(r.0 >= 640.0, "{k:?} {r:?}");
                            }
                        }
                        for (i, (_, a)) in l.iter().enumerate() {
                            for (_, b) in l.iter().skip(i + 1) {
                                assert!(!intersects(*a, *b), "{a:?} {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    fn inp(allowed: bool, pin: [bool; 2], suppressed: [bool; 2]) -> PadInputs {
        PadInputs {
            allowed,
            pin,
            suppressed,
        }
    }

    #[test]
    fn manual_toggle_per_side() {
        let mut s = PadState::new();
        let none = inp(true, [false; 2], [false; 2]);
        assert_eq!(s.update(&none, 0), [false, false]);
        assert!(s.toggle(0, &none));
        assert_eq!(s.update(&none, 16), [true, false]);
        assert!(s.toggle(1, &none));
        assert_eq!(s.update(&none, 32), [true, true]);
        assert!(!s.toggle(0, &none));
        assert_eq!(s.update(&none, 48), [false, true]);
        // Hidden in gameplay (not allowed) and back afterwards.
        let gameplay = inp(false, [false; 2], [false; 2]);
        assert_eq!(s.update(&gameplay, 64), [false, false]);
        assert_eq!(s.update(&none, 80), [false, true]);
        // A suppressed (bot) side shows nothing.
        let bot = inp(true, [false; 2], [false, true]);
        assert_eq!(s.update(&bot, 96), [false, false]);
        assert!(!s.toggle(9, &none));
    }

    #[test]
    fn auto_show_on_pin_steps() {
        let mut s = PadState::new();
        let idle = inp(true, [false; 2], [false; 2]);
        let p1_pin = inp(true, [true, false], [false; 2]);
        assert_eq!(s.update(&idle, 0), [false, false]);
        assert_eq!(s.update(&p1_pin, 10), [true, false]);
        assert_eq!(s.visits(0), 1);
        // Leaving the PIN step hides it again.
        assert_eq!(s.update(&idle, 20), [false, false]);
        // Dismissed by the corner: hidden for the rest of this visit only.
        assert_eq!(s.update(&p1_pin, 30), [true, false]);
        assert_eq!(s.visits(0), 2);
        assert!(!s.toggle(0, &p1_pin));
        assert_eq!(s.update(&p1_pin, 40), [false, false]);
        assert_eq!(s.update(&idle, 50), [false, false]);
        assert_eq!(s.update(&p1_pin, 60), [true, false]);
        // Toggled on by hand before the PIN step: it stays after it.
        let mut m = PadState::new();
        m.toggle(1, &idle);
        let p2_pin = inp(true, [false, true], [false; 2]);
        assert_eq!(m.update(&p2_pin, 0), [false, true]);
        assert_eq!(m.update(&idle, 10), [false, true]);
        // Re-shown by hand during a dismissed visit.
        let mut d = PadState::new();
        d.update(&p1_pin, 0);
        d.toggle(0, &p1_pin);
        assert!(d.toggle(0, &p1_pin));
        assert_eq!(d.update(&p1_pin, 10), [true, false]);
        // A suppressed (bot) side never auto-shows.
        let bot = inp(true, [true, false], [true, false]);
        assert_eq!(PadState::new().update(&bot, 0), [false, false]);
    }

    #[test]
    fn privacy_covers_the_tail() {
        let mut s = PadState::new();
        let idle = inp(true, [false; 2], [false; 2]);
        let v = s.update(&idle, 0);
        assert!(!s.private(v, 0));
        s.toggle(0, &idle);
        let v = s.update(&idle, 100);
        assert!(s.private(v, 100));
        s.toggle(0, &idle);
        let v = s.update(&idle, 200);
        assert_eq!(v, [false, false]);
        assert!(s.private(v, 200));
        assert!(s.private(v, 100 + PRIVACY_TAIL_MS - 1));
        assert!(!s.private(v, 100 + PRIVACY_TAIL_MS));
    }

    #[test]
    fn actions_are_spaced_and_cards_limited() {
        let mut p = ActionPacer::default();
        assert_eq!(p.poll(0), None);
        assert!(p.push(PadAction::Pinpad(1), 0));
        assert!(p.push(PadAction::Pinpad(1), 10));
        assert!(p.push(PadAction::Menu(PadButton::Left), 20));
        assert_eq!(p.poll(20), Some(PadAction::Pinpad(1)));
        assert_eq!(p.poll(100), None);
        assert_eq!(p.poll(220), Some(PadAction::Pinpad(1)));
        assert_eq!(p.poll(419), None);
        assert_eq!(p.poll(420), Some(PadAction::Menu(PadButton::Left)));
        assert!(p.is_empty());
        // Cards: one queued, then none for 3 s after it ran.
        assert!(p.push(PadAction::Card, 1000));
        assert!(!p.push(PadAction::Card, 1001));
        assert_eq!(p.poll(1000), Some(PadAction::Card));
        assert!(!p.push(PadAction::Card, 3999));
        assert!(p.push(PadAction::Card, 4000));
        p.clear();
        assert!(p.is_empty());
        for i in 0..ACTION_QUEUE_CAP {
            assert!(p.push(PadAction::Pinpad(i % 10), 5000));
        }
        assert!(!p.push(PadAction::Pinpad(0), 5000));
    }
}
