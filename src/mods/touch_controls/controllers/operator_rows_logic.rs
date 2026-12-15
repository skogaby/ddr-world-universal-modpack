//! The operator (TEST) menu's tappable rows, pure part (design R85,
//! research `G_operator_menu_rows.md`).
//!
//! The ark's menu rows are `list/item<i>` nodes of its layout property tree
//! (label, percent position, `selected/action`); the cursor is
//! `list/itemCursor`. Every text the ark draws reaches gamemdx's `drawFont`
//! with its top-left, size (screen percent) and colour — grey
//! (`ff808080`) a disabled row, red the cursor row (or a chosen YES / NO).
//!
//! - [`classify`]: the screen by its node's type and **name** (mode ids
//!   differ between ark builds): the Instance menus (`mainMenu`, `ioCheck`)
//!   move their cursor only by paced P1 UP / DOWN steps — a direct cursor
//!   write onto a disabled row there hangs the game — the option pages, the
//!   lamp check and the clock take a direct write (the clock must: stepping
//!   on HH / MM / SS changes the time), the factory / bookkeeping pages only
//!   their YES / NO prompt, everything else no rows (the buttons stay).
//! - [`rows`]: the items drawn this frame, joined by position (left-aligned
//!   at their top-left, centred at their centre), each spanning its label and
//!   the value texts drawn to its right on its line; grey rows and
//!   `<EX SCORE>` stay rows (their bands keep a tap off the neighbours) but
//!   are not cursor stops. Without the draw capture only the Instance
//!   menus get rows, from the tree positions at an estimated text size.
//!   A drawn YES / NO pair is the screen's only targets.
//! - [`bands`] / [`hit`]: generous hit bands in canvas space — a column's
//!   full width, half-way to the neighbouring rows.
//! - [`plan_tap`]: an unfocused row moves the cursor, the focused one (once
//!   the cursor rested there) is ENTER, except a `value` row (values change
//!   on the clusters' P2 LEFT / RIGHT).
//! - [`move_how`] (R90): how a move lands — a direct `itemCursor` write on
//!   the pages, and on an Instance menu only onto a row [`Row::write`]
//!   proves enabled: the ark's `activateItem` re-runs every frame with the
//!   press delta and loops forever on a missing / disabled row when nothing
//!   is pressed, and `updateItemColors` draws exactly that predicate (white
//!   = enabled, grey = disabled; red = the cursor row, state unknown). A row
//!   is writable only when drawn white with its own label and its action
//!   static — `event_mode` / `game_mode` hinge on free play and the busy
//!   flags, which may change between a capture and a write, `<EX SCORE>` is
//!   never a stop. Everything else keeps the Δ-step (fail closed);
//!   `services::ark_test_menu` re-checks the item on the ark thread before
//!   writing, and [`WriteWatch`] falls back to the Δ-step when the cursor
//!   did not arrive.
//! - [`Stepper`]: the closed-loop Δ-step — one pulse per processed frame in
//!   the shorter wrap direction, aborting when the cursor passes the target
//!   (the game skipped it: disabled), stalls or runs out of time.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// `(x0, y0, x1, y1)` — screen percent for [`Row::rect`], canvas pixels for
/// [`bands`] / [`hit`].
pub type Rect = (f32, f32, f32, f32);

/// How the current screen's cursor can be moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// An Instance menu: paced P1 UP / DOWN steps only.
    Step,
    /// A page whose cursor takes a direct `itemCursor` write.
    Write,
    /// Only a YES / NO prompt is tappable.
    Dialog,
    /// No rows (the buttons stay).
    None,
}

/// The Instance menus (`ArkTestModeInstance` with no page).
pub const STEP_MENUS: [&str; 2] = ["mainMenu", "ioCheck"];
/// Pages that re-read `list/itemCursor` every frame and have no skip loop.
pub const WRITE_PAGES: [&str; 8] = [
    "soundOptions",
    "gameOptions",
    "closingTimeOptions",
    "coinOptions",
    "ecomodeOptions",
    "networkOptions",
    "lampCheck",
    "clock",
];
/// Pages whose only list is a YES / NO prompt.
pub const DIALOG_PAGES: [&str; 2] = ["allFactorySettings", "bookKeeping"];

/// The cursor must rest on a row this long before a tap on it is ENTER.
pub const SETTLE_MS: u64 = 300;
/// Ark frames a direct write may take to show in the cursor (it lands on
/// the next ark frame).
pub const WRITE_WAIT_FRAMES: u64 = 4;
/// The actions whose enabled state follows run-time flags (`activateItem`:
/// `event_mode` needs free play and an idle menu, `game_mode` an idle
/// menu).
pub const DYNAMIC_ACTIONS: [&str; 2] = ["event_mode", "game_mode"];
/// A Δ-step gives up after this long.
pub const STEP_TIMEOUT_MS: u64 = 4000;
/// Unanswered pulses (the cursor did not move) before a Δ-step gives up.
pub const MAX_STALLS: u32 = 2;

/// One list item as read from the property tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub label: String,
    /// `positionX` / `positionY`, screen percent.
    pub x: f32,
    pub y: f32,
    /// `align == "center"` (drawn centred on the position).
    pub centred: bool,
    /// `selected/action` ("" when absent).
    pub action: String,
}

/// One text the ark drew: top-left and size in screen percent, colour
/// bytes `a r g b`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub argb: [u8; 4],
}

/// A drawn text's role by colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Normal,
    Current,
    Disabled,
    Other,
}

/// What a row target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// List item `i`.
    Row(usize),
    Yes,
    No,
}

/// One tap target.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub target: Target,
    /// Screen percent.
    pub rect: Rect,
    /// A YES / NO choice drawn red (the chosen one).
    pub chosen: bool,
    /// Whether a tap on the focused row presses ENTER.
    pub enter: bool,
    /// A cursor stop (grey rows, `<EX SCORE>` and an Instance menu's
    /// action-less items are not: they only keep their band from the
    /// neighbouring rows).
    pub enabled: bool,
    /// A direct `itemCursor` write may target it (R90): a page row, or an
    /// Instance-menu row proven enabled by this capture (module doc).
    pub write: bool,
}

/// How a cursor move lands (R90).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveHow {
    /// A direct `itemCursor` write.
    Write,
    /// The closed-loop Δ-step.
    Step,
    Nothing,
}

/// The verdict of a [`WriteWatch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    /// The cursor is on the target.
    Arrived,
    Waiting,
    /// Not there in time: fall back to the Δ-step.
    Missed,
    /// The screen changed.
    Gone,
}

/// What a tap on a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapPlan {
    /// Press ENTER (P1 START).
    Enter,
    /// Move the cursor to item `i`.
    Move(usize),
    /// Choose YES (`true`) or NO.
    Choose(bool),
    Nothing,
}

/// One Δ-step decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Pulse P1 DOWN (`true`) or UP.
    Pulse {
        down: bool,
    },
    Done,
    Abort(StepAbort),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepAbort {
    /// The cursor passed the target (the game skipped it: disabled).
    Skipped,
    /// The cursor did not move.
    Stalled,
    TooMany,
    Timeout,
    /// The cursor is out of range.
    Invalid,
}

/// Position tolerance of the item ↔ draw join (positions are whole
/// percents; `drawFontCenter` re-derives the centre in floats).
const POS_TOL: f32 = 0.05;
/// A value text joins the row to its left on its line within this gap.
const VALUE_GAP: f32 = 35.0;
/// Tree-fallback text size estimate (the item font at 720 lines).
const CHAR_W: f32 = 0.65;
const LINE_H: f32 = 2.0;
/// Rows whose left edges lie this close (canvas px) share a column.
const COLUMN_TOL: f32 = 4.0;

/// The screen kind of a node of `node_type` (`menu` / `check`) named `name`.
pub fn classify(node_type: &str, name: &str) -> Screen {
    match node_type {
        "menu" if STEP_MENUS.contains(&name) => Screen::Step,
        "check" if WRITE_PAGES.contains(&name) => Screen::Write,
        "check" if DIALOG_PAGES.contains(&name) => Screen::Dialog,
        _ => Screen::None,
    }
}

/// A drawn text's role by its colour (alpha ignored).
pub fn tint(argb: [u8; 4]) -> Tint {
    match argb {
        [_, 0xff, 0xff, 0xff] => Tint::Normal,
        [_, 0xff, 0x00, 0x00] => Tint::Current,
        [_, 0x80, 0x80, 0x80] => Tint::Disabled,
        _ => Tint::Other,
    }
}

fn union(a: Option<Rect>, b: Rect) -> Rect {
    match a {
        Some(a) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
        None => b,
    }
}

fn drawn_rect(d: &Drawn) -> Rect {
    (d.x, d.y, d.x + d.w.max(0.0), d.y + d.h.max(0.0))
}

/// Whether `d` is the item's own draw: left-aligned at its top-left,
/// centred at its centre.
fn at_item(it: &Item, d: &Drawn) -> bool {
    let (x, y) = if it.centred {
        (d.x + d.w / 2.0, d.y + d.h / 2.0)
    } else {
        (d.x, d.y)
    };
    (x - it.x).abs() <= POS_TOL && (y - it.y).abs() <= POS_TOL
}

/// An action whose enabled state cannot change between a capture and a
/// write (and that names a real stop).
pub fn static_action(action: &str) -> bool {
    !action.is_empty() && !DYNAMIC_ACTIONS.contains(&action)
}

/// `<EX SCORE>` (the EVENT MODE line's flag) is never a cursor stop.
fn never_selectable(it: &Item) -> bool {
    it.action == "ex_score" || it.label.trim() == "<EX SCORE>"
}

/// This frame's tap targets of a `screen` with these tree items and draws
/// (`None` = no draw capture).
pub fn rows(screen: Screen, items: &[Item], drawn: Option<&[Drawn]>) -> Vec<Row> {
    if screen == Screen::None {
        return Vec::new();
    }
    let Some(drawn) = drawn else {
        return match screen {
            Screen::Step => tree_rows(items),
            _ => Vec::new(),
        };
    };
    if screen != Screen::Step {
        if let Some(c) = choices(drawn) {
            return c;
        }
        if screen == Screen::Dialog {
            return Vec::new();
        }
    }
    // Each item claims the draws at its position.
    let mut used = vec![false; drawn.len()];
    // `(item, rect, grey, white with its own label)`.
    let mut joined: Vec<(usize, Rect, bool, bool)> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let mut rect = None;
        let mut grey = true;
        let mut white = true;
        let mut own = false;
        for (d, u) in drawn.iter().zip(used.iter_mut()) {
            if *u || !at_item(it, d) {
                continue;
            }
            *u = true;
            rect = Some(union(rect, drawn_rect(d)));
            grey &= tint(d.argb) == Tint::Disabled;
            white &= tint(d.argb) == Tint::Normal;
            own |= d.text.trim() == it.label.trim();
        }
        if let Some(r) = rect {
            joined.push((i, r, grey, white && own));
        }
    }
    // The rest on a row's line, right of it: its value texts (each joins
    // the nearest row start to its left, so a line's rows keep their own).
    for (d, _) in drawn.iter().zip(used.iter()).filter(|(_, u)| !**u) {
        let owner = joined
            .iter_mut()
            .filter(|(_, r, _, _)| (d.y - r.1).abs() <= POS_TOL && d.x >= r.0)
            .max_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
        if let Some((_, r, _, _)) = owner {
            if d.x - r.2 <= VALUE_GAP {
                *r = union(Some(*r), drawn_rect(d));
            }
        }
    }
    joined
        .into_iter()
        .filter_map(|(i, rect, grey, white)| {
            let it = items.get(i)?;
            let missing = screen == Screen::Step && it.action.is_empty();
            let enabled = !(grey || missing || never_selectable(it));
            Some(Row {
                target: Target::Row(i),
                rect,
                chosen: false,
                enter: it.action != "value",
                enabled,
                write: match screen {
                    Screen::Step => enabled && white && static_action(&it.action),
                    _ => true,
                },
            })
        })
        .collect()
}

/// Instance-menu rows from the tree alone (estimated text size).
fn tree_rows(items: &[Item]) -> Vec<Row> {
    items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let w = it.label.trim().chars().count().max(4) as f32 * CHAR_W;
            let (x, y) = if it.centred {
                (it.x - w / 2.0, it.y - LINE_H / 2.0)
            } else {
                (it.x, it.y)
            };
            Row {
                target: Target::Row(i),
                rect: (x, y, x + w, y + LINE_H),
                chosen: false,
                enter: true,
                enabled: !it.action.is_empty() && !never_selectable(it),
                write: false,
            }
        })
        .collect()
}

/// A drawn YES / NO pair on one line (YES left of NO).
fn choices(drawn: &[Drawn]) -> Option<Vec<Row>> {
    let yes = drawn.iter().find(|d| d.text.trim() == "YES")?;
    let no = drawn
        .iter()
        .find(|d| d.text.trim() == "NO" && (d.y - yes.y).abs() <= 0.5 && d.x > yes.x)?;
    let choice = |target, d: &Drawn| Row {
        target,
        rect: drawn_rect(d),
        chosen: tint(d.argb) == Tint::Current,
        enter: true,
        enabled: true,
        write: false,
    };
    Some(vec![choice(Target::Yes, yes), choice(Target::No, no)])
}

/// Hit bands of `rects` (canvas): rows sharing a left edge form a column
/// whose full width (± `pad`) every row's band spans; vertically a band
/// reaches half-way to the column's neighbouring rows, and at most one
/// pitch (the column's smallest row gap, at least the text height) — so the
/// column's end rows and isolated rows reach that far beyond their text.
pub fn bands(rects: &[Rect], pad: f32) -> Vec<Rect> {
    let mut col_x: Vec<f32> = Vec::new();
    let col_of: Vec<usize> = rects
        .iter()
        .map(
            |r| match col_x.iter().position(|x| (x - r.0).abs() <= COLUMN_TOL) {
                Some(c) => c,
                None => {
                    col_x.push(r.0);
                    col_x.len() - 1
                }
            },
        )
        .collect();
    let cy = |r: &Rect| (r.1 + r.3) / 2.0;
    rects
        .iter()
        .zip(col_of.iter())
        .map(|(r, &c)| {
            let members = || rects.iter().zip(col_of.iter()).filter(move |m| *m.1 == c);
            let x0 = members().map(|m| m.0 .0).fold(f32::INFINITY, f32::min);
            let x1 = members().map(|m| m.0 .2).fold(f32::NEG_INFINITY, f32::max);
            let mut ys: Vec<f32> = members().map(|m| cy(m.0)).collect();
            ys.sort_by(f32::total_cmp);
            let min_gap = ys
                .windows(2)
                .map(|w| w[1] - w[0])
                .filter(|g| *g > 0.0)
                .fold(f32::INFINITY, f32::min);
            let h = (r.3 - r.1).max(0.0);
            let reach = if min_gap.is_finite() {
                h.max(min_gap)
            } else {
                h
            };
            let y = cy(r);
            let up = ys
                .iter()
                .filter(|v| **v < y)
                .fold(None, |a: Option<f32>, v| Some(a.map_or(*v, |a| a.max(*v))));
            let down = ys
                .iter()
                .filter(|v| **v > y)
                .fold(None, |a: Option<f32>, v| Some(a.map_or(*v, |a| a.min(*v))));
            let side = |n: Option<f32>| {
                n.map_or(reach, |n| ((y - n).abs() / 2.0).min(reach))
                    .max(h / 2.0)
            };
            (x0 - pad, y - side(up), x1 + pad, y + side(down))
        })
        .collect()
}

/// The row whose band holds `(x, y)` and whose rect lies nearest
/// (`bands` from [`bands`] over the same `rects`).
pub fn hit(rects: &[Rect], bands: &[Rect], x: f32, y: f32) -> Option<usize> {
    let dist = |r: &Rect| {
        let dx = (r.0 - x).max(x - r.2).max(0.0);
        let dy = (r.1 - y).max(y - r.3).max(0.0);
        dx * dx + dy * dy
    };
    rects
        .iter()
        .zip(bands.iter())
        .enumerate()
        .filter(|(_, (_, b))| x >= b.0 && x <= b.2 && y >= b.1 && y < b.3)
        .map(|(i, (r, _))| (i, dist(r)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// What a tap on `row` does with the cursor at `cursor`; `settled` = the
/// cursor (or the chosen YES / NO) has rested where it is [`SETTLE_MS`].
pub fn plan_tap(row: &Row, cursor: Option<usize>, settled: bool) -> TapPlan {
    if !row.enabled {
        return TapPlan::Nothing;
    }
    match row.target {
        Target::Row(i) if cursor == Some(i) => {
            if row.enter && settled {
                TapPlan::Enter
            } else {
                TapPlan::Nothing
            }
        }
        Target::Row(i) => TapPlan::Move(i),
        Target::Yes | Target::No if row.chosen => {
            if settled {
                TapPlan::Enter
            } else {
                TapPlan::Nothing
            }
        }
        t => TapPlan::Choose(t == Target::Yes),
    }
}

/// How a move onto `row` of a `screen` lands (R90, module doc).
pub fn move_how(screen: Screen, row: &Row) -> MoveHow {
    if !row.enabled || !matches!(row.target, Target::Row(_)) {
        return MoveHow::Nothing;
    }
    match screen {
        Screen::Write => MoveHow::Write,
        Screen::Step if row.write => MoveHow::Write,
        Screen::Step => MoveHow::Step,
        Screen::Dialog | Screen::None => MoveHow::Nothing,
    }
}

/// A direct write in flight: did the cursor arrive?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteWatch {
    pub node: usize,
    pub target: usize,
    /// The snapshot frame the write was requested at.
    pub frame: u64,
}

impl WriteWatch {
    /// The verdict with the snapshot at `frame` on `node`, cursor `cursor`.
    pub fn check(&self, node: usize, cursor: Option<usize>, frame: u64) -> Watch {
        if node != self.node {
            Watch::Gone
        } else if cursor == Some(self.target) {
            Watch::Arrived
        } else if frame.saturating_sub(self.frame) > WRITE_WAIT_FRAMES {
            Watch::Missed
        } else {
            Watch::Waiting
        }
    }
}

/// A closed-loop Δ-step towards one row of an Instance menu (see the
/// module doc): call [`Stepper::next`] with the cursor read after the last
/// pulse was processed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stepper {
    target: usize,
    count: usize,
    down: bool,
    last: Option<usize>,
    pulses: u32,
    stalls: u32,
    started_ms: u64,
}

impl Stepper {
    /// A step from `cursor` to `target` of `count` rows (`None` when there
    /// is nothing to do or either is out of range).
    pub fn new(cursor: usize, target: usize, count: usize, now: u64) -> Option<Self> {
        if count == 0 || target >= count || cursor >= count || cursor == target {
            return None;
        }
        let down = (target + count - cursor) % count <= (cursor + count - target) % count;
        Some(Self {
            target,
            count,
            down,
            last: None,
            pulses: 0,
            stalls: 0,
            started_ms: now,
        })
    }

    pub fn target(&self) -> usize {
        self.target
    }

    /// Rows still to go from `c` in the step direction.
    fn remaining(&self, c: usize) -> usize {
        let n = self.count;
        if self.down {
            (self.target + n - c) % n
        } else {
            (c + n - self.target) % n
        }
    }

    /// The next decision with the cursor now at `cursor`.
    pub fn next(&mut self, cursor: usize, now: u64) -> Step {
        if cursor >= self.count {
            return Step::Abort(StepAbort::Invalid);
        }
        if cursor == self.target {
            return Step::Done;
        }
        if now.saturating_sub(self.started_ms) > STEP_TIMEOUT_MS {
            return Step::Abort(StepAbort::Timeout);
        }
        if let Some(last) = self.last {
            if cursor == last {
                self.stalls += 1;
                if self.stalls > MAX_STALLS {
                    return Step::Abort(StepAbort::Stalled);
                }
            } else {
                self.stalls = 0;
                if self.remaining(cursor) > self.remaining(last) {
                    return Step::Abort(StepAbort::Skipped);
                }
            }
        }
        if self.pulses as usize >= self.count + MAX_STALLS as usize {
            return Step::Abort(StepAbort::TooMany);
        }
        self.last = Some(cursor);
        self.pulses += 1;
        Step::Pulse { down: self.down }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [0xff, 0xff, 0xff, 0xff];
    const RED: [u8; 4] = [0xff, 0xff, 0x00, 0x00];
    const GREY: [u8; 4] = [0xff, 0x80, 0x80, 0x80];
    const YELLOW: [u8; 4] = [0xff, 0xff, 0xff, 0x00];

    fn item(label: &str, x: f32, y: f32, action: &str) -> Item {
        Item {
            label: label.into(),
            x,
            y,
            centred: false,
            action: action.into(),
        }
    }

    fn drawn(text: &str, x: f32, y: f32, w: f32, argb: [u8; 4]) -> Drawn {
        Drawn {
            text: text.into(),
            x,
            y,
            w,
            h: 2.0,
            argb,
        }
    }

    /// The layout-1 main menu (19 items).
    fn main_menu() -> Vec<Item> {
        let labels = [
            "I/O CHECK",
            "SCREEN CHECK",
            "COLOR CHECK",
            "ROM CHECK",
            "IC CARD CHECK",
            "SOUND OPTIONS",
            "GAME OPTIONS",
            "CLOSING TIME OPTIONS",
            "COIN OPTIONS",
            "ECOMODE OPTIONS",
            "NETWORK OPTIONS",
            "BOOKKEEPING",
            "CLOCK",
            "VIRTUAL COIN",
            "ALL FACTORY SETTINGS",
            "SYSTEM INFORMATION",
        ];
        let mut v: Vec<Item> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| item(l, 42.0, 12.0 + 2.0 * i as f32, "enter"))
            .collect();
        v.push(item("EVENT MODE", 42.0, 45.0, "event_mode"));
        v.push(item("GAME MODE", 42.0, 47.0, "game_mode"));
        v.push(item("<EX SCORE>", 52.0, 45.0, "ex_score"));
        v
    }

    fn main_draws(event_grey: bool, cursor: usize) -> Vec<Drawn> {
        main_menu()
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let c = if i == cursor {
                    RED
                } else if (i == 16 && event_grey) || i == 18 {
                    GREY
                } else {
                    WHITE
                };
                drawn(&it.label, it.x, it.y, 0.6 * it.label.len() as f32, c)
            })
            .collect()
    }

    fn targets(rows: &[Row]) -> Vec<Target> {
        rows.iter().map(|r| r.target).collect()
    }

    #[test]
    fn screens_are_classified_by_type_and_name() {
        assert_eq!(classify("menu", "mainMenu"), Screen::Step);
        assert_eq!(classify("menu", "ioCheck"), Screen::Step);
        for p in WRITE_PAGES {
            assert_eq!(classify("check", p), Screen::Write, "{p}");
        }
        assert_eq!(classify("check", "allFactorySettings"), Screen::Dialog);
        assert_eq!(classify("check", "bookKeeping"), Screen::Dialog);
        // Own cursor logic / display pages / unknown menus: none.
        for (t, n) in [
            ("check", "virtualCoin"),
            ("check", "shopName"),
            ("check", "inputCheck"),
            ("check", "systemInformation"),
            ("menu", "vcOperationMenu"),
            ("menu", "gameOptions"),
            ("check", "mainMenu"),
            ("", ""),
        ] {
            assert_eq!(classify(t, n), Screen::None, "{t} {n}");
        }
    }

    #[test]
    fn tints_follow_the_ark_colours() {
        assert_eq!(tint(WHITE), Tint::Normal);
        assert_eq!(tint(RED), Tint::Current);
        assert_eq!(tint(GREY), Tint::Disabled);
        assert_eq!(tint(YELLOW), Tint::Other);
    }

    #[test]
    fn main_menu_rows_join_by_position_and_skip_disabled() {
        let items = main_menu();
        let d = main_draws(true, 6);
        let r = rows(Screen::Step, &items, Some(&d));
        // Every drawn item is a row (disabled ones block their band); 16
        // enter rows + GAME MODE are enabled, grey EVENT MODE and <EX SCORE>
        // are not.
        assert_eq!(r.len(), 19);
        let enabled: Vec<Target> = r.iter().filter(|x| x.enabled).map(|x| x.target).collect();
        assert_eq!(enabled.len(), 17);
        assert!(!enabled.contains(&Target::Row(16)));
        assert!(!enabled.contains(&Target::Row(18)));
        assert!(enabled.contains(&Target::Row(17)));
        let game_options = r.iter().find(|x| x.target == Target::Row(6)).unwrap();
        assert_eq!(game_options.rect, (42.0, 24.0, 42.0 + 0.6 * 12.0, 26.0));
        assert!(r.iter().all(|x| x.enter && !x.chosen));
        // EVENT MODE drawn white (free play on, idle) is a target, and its
        // line's <EX SCORE> does not widen it.
        let r = rows(Screen::Step, &items, Some(&main_draws(false, 0)));
        let ev = r.iter().find(|x| x.target == Target::Row(16)).unwrap();
        assert!(ev.enabled);
        assert!((ev.rect.2 - (42.0 + 6.0)).abs() < 1e-4, "{:?}", ev.rect);
    }

    #[test]
    fn a_disabled_row_blocks_its_band() {
        // EVENT MODE (grey) between SYSTEM INFORMATION and GAME MODE: a tap
        // on it hits it (no action), never its neighbour.
        let items = main_menu();
        let r = rows(Screen::Step, &items, Some(&main_draws(true, 0)));
        let canvas = |p: Rect| (p.0 * 12.8, p.1 * 7.2, p.2 * 12.8, p.3 * 7.2);
        let rects: Vec<Rect> = r.iter().map(|x| canvas(x.rect)).collect();
        let b = bands(&rects, 12.0);
        let ev = rects[r.iter().position(|x| x.target == Target::Row(16)).unwrap()];
        let at = hit(&rects, &b, ev.0 + 4.0, (ev.1 + ev.3) / 2.0).unwrap();
        assert_eq!(r[at].target, Target::Row(16));
        assert!(!r[at].enabled);
    }

    #[test]
    fn undrawn_items_are_no_rows() {
        let items = main_menu();
        let mut d = main_draws(false, 0);
        d.retain(|x| x.text != "CLOCK");
        let r = rows(Screen::Step, &items, Some(&d));
        assert!(!targets(&r).contains(&Target::Row(12)));
        assert_eq!(r.len(), 18);
        // Draws at no item position (title, hints) are ignored.
        let t = vec![drawn("MAIN MENU", 44.0, 5.0, 8.0, WHITE)];
        assert!(rows(Screen::Step, &items, Some(&t)).is_empty());
    }

    #[test]
    fn option_rows_span_their_value_and_value_rows_take_no_enter() {
        let items = vec![
            item("MAX STAGE", 31.0, 20.0, "value"),
            item("FACTORY SETTINGS", 31.0, 30.0, "factset"),
            item("EXIT", 31.0, 34.0, "exit"),
        ];
        let d = vec![
            drawn("MAX STAGE", 31.0, 20.0, 5.4, RED),
            drawn("3", 61.0, 20.0, 0.6, YELLOW),
            drawn("FACTORY SETTINGS", 31.0, 30.0, 9.6, WHITE),
            drawn("EXIT", 31.0, 34.0, 2.4, WHITE),
        ];
        let r = rows(Screen::Write, &items, Some(&d));
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].rect, (31.0, 20.0, 61.6, 22.0));
        assert!(!r[0].enter);
        assert!(r[1].enter && r[2].enter);
    }

    #[test]
    fn two_rows_on_a_line_keep_their_own_values() {
        // Closing time: empty labels, offsetX 0 — the value draws at the item
        // position; two columns per line.
        let items = vec![item("", 30.0, 22.0, "value"), item("", 50.0, 22.0, "value")];
        let d = vec![
            drawn("", 30.0, 22.0, 0.0, WHITE),
            drawn("MON 23:00", 30.0, 22.0, 5.4, RED),
            drawn("", 50.0, 22.0, 0.0, WHITE),
            drawn("TUE OFF", 50.0, 22.0, 4.2, WHITE),
        ];
        let r = rows(Screen::Write, &items, Some(&d));
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].rect, (30.0, 22.0, 35.4, 24.0));
        assert_eq!(r[1].rect, (50.0, 22.0, 54.2, 24.0));
    }

    #[test]
    fn centred_items_join_at_their_centre() {
        let mut sun = item("SUN", 48.0, 39.0, "value");
        sun.centred = true;
        let d = vec![drawn("SUN", 48.0 - 0.9, 39.0 - 1.0, 1.8, WHITE)];
        let r = rows(Screen::Write, &[sun], Some(&d));
        assert_eq!(r.len(), 1);
        assert!((r[0].rect.0 - 47.1).abs() < 1e-4 && (r[0].rect.1 - 38.0).abs() < 1e-4);
    }

    #[test]
    fn without_the_capture_only_instance_menus_use_the_tree() {
        let items = main_menu();
        let r = rows(Screen::Step, &items, None);
        // Every item a stop but <EX SCORE> (the disabled state is unknown:
        // the stepper aborts on a skipped row).
        assert_eq!(r.len(), 19);
        assert_eq!(r.iter().filter(|x| x.enabled).count(), 18);
        let clock = r.iter().find(|x| x.target == Target::Row(12)).unwrap();
        assert_eq!((clock.rect.0, clock.rect.1), (42.0, 36.0));
        assert!(clock.rect.2 > 42.0 + 2.0 && clock.rect.3 > 36.0);
        let page = vec![item("EXIT", 31.0, 34.0, "exit")];
        assert!(rows(Screen::Write, &page, None).is_empty());
        assert!(rows(Screen::None, &items, Some(&main_draws(false, 0))).is_empty());
    }

    #[test]
    fn a_yes_no_prompt_replaces_the_rows() {
        let items = vec![item("EXIT", 31.0, 34.0, "exit")];
        let d = vec![
            drawn("SAVE?", 46.0, 48.0, 3.0, WHITE),
            drawn("YES", 46.5, 52.0, 3.0, RED),
            drawn("/", 49.7, 52.0, 0.6, WHITE),
            drawn("NO", 51.0, 52.0, 2.0, WHITE),
            drawn("EXIT", 31.0, 34.0, 2.4, WHITE),
        ];
        for screen in [Screen::Write, Screen::Dialog] {
            let r = rows(screen, &items, Some(&d));
            assert_eq!(targets(&r), vec![Target::Yes, Target::No], "{screen:?}");
            assert!(r[0].chosen && !r[1].chosen);
        }
        // Not on an Instance menu; and a Dialog page without the prompt has
        // no targets.
        assert!(!targets(&rows(Screen::Step, &items, Some(&d))).contains(&Target::Yes));
        assert!(rows(Screen::Dialog, &items, Some(&d[4..])).is_empty());
    }

    #[test]
    fn bands_split_a_column_half_way_and_reach_beyond_its_ends() {
        // Main-menu-like column at 720 lines: 14.4 px pitch, 12 px text.
        let rects: Vec<Rect> = (0..5)
            .map(|i| {
                let y = 86.4 + 14.4 * i as f32;
                (537.6, y, 537.6 + 60.0 + 10.0 * i as f32, y + 12.0)
            })
            .collect();
        let b = bands(&rects, 12.0);
        assert_eq!(b.len(), 5);
        for (i, band) in b.iter().enumerate() {
            // Full column width (+ pad) for every row.
            assert_eq!(band.0, 537.6 - 12.0);
            assert_eq!(band.2, 537.6 + 100.0 + 12.0);
            let cy = (rects[i].1 + rects[i].3) / 2.0;
            assert!(band.1 <= rects[i].1 && band.3 >= rects[i].3);
            if i > 0 {
                assert!((band.1 - (cy - 7.2)).abs() < 1e-3);
                assert!((b[i - 1].3 - band.1).abs() < 1e-3, "no gap, no overlap");
            }
        }
        assert!(b[0].1 < rects[0].1 - 6.0, "the top row reaches above");
        assert!(b[4].3 > rects[4].3 + 6.0, "the bottom row reaches below");
        // A tap to the right of a short row, inside the column: that row.
        assert_eq!(hit(&rects, &b, 640.0, 86.4 + 6.0), Some(0));
        assert_eq!(hit(&rects, &b, 540.0, 86.4 + 14.4 * 2.0 + 13.0), Some(2));
        assert_eq!(hit(&rects, &b, 540.0, 86.4 + 14.4 * 2.0 + 14.0), Some(3));
        // Outside the column / far below: nothing.
        assert_eq!(hit(&rects, &b, 400.0, 100.0), None);
        assert_eq!(hit(&rects, &b, 540.0, 300.0), None);
    }

    #[test]
    fn an_isolated_row_gets_a_generous_band_and_side_by_side_choices_split() {
        let rects = vec![(600.0, 380.0, 640.0, 392.0), (652.0, 380.0, 680.0, 392.0)];
        let b = bands(&rects, 12.0);
        assert!(b[0].1 <= 380.0 - 3.0 && b[0].3 >= 392.0 + 3.0);
        assert_eq!(hit(&rects, &b, 645.0, 386.0), Some(0));
        assert_eq!(hit(&rects, &b, 648.0, 386.0), Some(1));
        assert_eq!(hit(&rects, &b, 690.0, 386.0), Some(1));
        assert!(bands(&[], 12.0).is_empty());
        assert_eq!(hit(&[], &[], 0.0, 0.0), None);
    }

    #[test]
    fn taps_move_then_enter_once_settled() {
        let row = |t, enter, chosen| Row {
            target: t,
            rect: (0.0, 0.0, 1.0, 1.0),
            chosen,
            enter,
            enabled: true,
            write: false,
        };
        let r = row(Target::Row(6), true, false);
        assert_eq!(plan_tap(&r, Some(2), true), TapPlan::Move(6));
        assert_eq!(plan_tap(&r, None, true), TapPlan::Move(6));
        assert_eq!(plan_tap(&r, Some(6), false), TapPlan::Nothing);
        assert_eq!(plan_tap(&r, Some(6), true), TapPlan::Enter);
        let v = row(Target::Row(0), false, false);
        assert_eq!(plan_tap(&v, Some(0), true), TapPlan::Nothing);
        assert_eq!(plan_tap(&v, Some(1), true), TapPlan::Move(0));
        assert_eq!(
            plan_tap(&row(Target::Yes, true, false), None, true),
            TapPlan::Choose(true)
        );
        assert_eq!(
            plan_tap(&row(Target::No, true, false), Some(3), true),
            TapPlan::Choose(false)
        );
        assert_eq!(
            plan_tap(&row(Target::No, true, true), None, true),
            TapPlan::Enter
        );
        assert_eq!(
            plan_tap(&row(Target::No, true, true), None, false),
            TapPlan::Nothing
        );
        let grey = Row {
            enabled: false,
            ..row(Target::Row(16), true, false)
        };
        assert_eq!(plan_tap(&grey, Some(15), true), TapPlan::Nothing);
        assert_eq!(plan_tap(&grey, Some(16), true), TapPlan::Nothing);
    }

    fn row_of(r: &[Row], i: usize) -> &Row {
        r.iter().find(|x| x.target == Target::Row(i)).unwrap()
    }

    #[test]
    fn only_white_static_instance_rows_take_a_direct_write() {
        let items = main_menu();
        // Cursor on I/O CHECK (red); EVENT MODE grey.
        let r = rows(Screen::Step, &items, Some(&main_draws(true, 0)));
        // GAME OPTIONS (white, enter) is writable.
        assert!(row_of(&r, 6).write);
        assert_eq!(move_how(Screen::Step, row_of(&r, 6)), MoveHow::Write);
        // The red cursor row: its state is unknown from the colour.
        assert!(!row_of(&r, 0).write);
        // Grey EVENT MODE: not a stop at all.
        assert_eq!(move_how(Screen::Step, row_of(&r, 16)), MoveHow::Nothing);
        // GAME MODE drawn white: dynamic (idle flags) → stepped.
        assert!(row_of(&r, 17).enabled && !row_of(&r, 17).write);
        assert_eq!(move_how(Screen::Step, row_of(&r, 17)), MoveHow::Step);
        // EVENT MODE drawn white (free play): dynamic too.
        let r = rows(Screen::Step, &items, Some(&main_draws(false, 0)));
        assert!(row_of(&r, 16).enabled && !row_of(&r, 16).write);
        // <EX SCORE> never.
        assert!(!row_of(&r, 18).write);
        assert_eq!(move_how(Screen::Step, row_of(&r, 18)), MoveHow::Nothing);
    }

    #[test]
    fn a_write_needs_the_rows_own_white_label() {
        let items = main_menu();
        // A white draw at the position with another text (a stale capture of
        // another screen at the same place) proves nothing.
        let mut d = main_draws(true, 0);
        for x in d.iter_mut().filter(|x| x.text == "CLOCK") {
            x.text = "EXIT".into();
        }
        let r = rows(Screen::Step, &items, Some(&d));
        assert!(row_of(&r, 12).enabled && !row_of(&r, 12).write);
        assert_eq!(move_how(Screen::Step, row_of(&r, 12)), MoveHow::Step);
        // A grey draw joined with a white one at the same place: no write.
        let mut d = main_draws(true, 0);
        d.push(drawn("CLOCK", 42.0, 36.0, 3.0, GREY));
        let r = rows(Screen::Step, &items, Some(&d));
        assert!(!row_of(&r, 12).write);
        // An action-less item is no stop; the tree fallback never writes.
        let mut it = main_menu();
        it[3].action.clear();
        let r = rows(Screen::Step, &it, Some(&main_draws(true, 0)));
        assert_eq!(move_how(Screen::Step, row_of(&r, 3)), MoveHow::Nothing);
        let r = rows(Screen::Step, &items, None);
        assert!(r.iter().all(|x| !x.write));
        assert_eq!(move_how(Screen::Step, row_of(&r, 6)), MoveHow::Step);
    }

    #[test]
    fn pages_write_and_choices_do_not_move() {
        let items = vec![
            item("MAX STAGE", 31.0, 20.0, "value"),
            item("EXIT", 31.0, 34.0, "exit"),
        ];
        let d = vec![
            drawn("MAX STAGE", 31.0, 20.0, 5.4, RED),
            drawn("EXIT", 31.0, 34.0, 2.4, WHITE),
        ];
        let r = rows(Screen::Write, &items, Some(&d));
        assert!(r
            .iter()
            .all(|x| move_how(Screen::Write, x) == MoveHow::Write));
        let yes = Row {
            target: Target::Yes,
            rect: (0.0, 0.0, 1.0, 1.0),
            chosen: false,
            enter: true,
            enabled: true,
            write: false,
        };
        assert_eq!(move_how(Screen::Write, &yes), MoveHow::Nothing);
        assert_eq!(move_how(Screen::None, &r[0]), MoveHow::Nothing);
        assert_eq!(move_how(Screen::Dialog, &r[0]), MoveHow::Nothing);
        assert!(static_action("enter") && static_action("exit"));
        assert!(!static_action("") && !static_action("game_mode") && !static_action("event_mode"));
    }

    #[test]
    fn a_write_watch_arrives_or_falls_back() {
        let w = WriteWatch {
            node: 7,
            target: 6,
            frame: 100,
        };
        assert_eq!(w.check(7, Some(0), 100), Watch::Waiting);
        assert_eq!(w.check(7, Some(6), 101), Watch::Arrived);
        assert_eq!(w.check(7, Some(0), 100 + WRITE_WAIT_FRAMES), Watch::Waiting);
        assert_eq!(w.check(7, Some(0), 101 + WRITE_WAIT_FRAMES), Watch::Missed);
        assert_eq!(w.check(7, None, 200), Watch::Missed);
        assert_eq!(w.check(8, Some(6), 101), Watch::Gone);
    }

    #[test]
    fn the_stepper_walks_the_shorter_way_and_stops_on_the_target() {
        assert!(Stepper::new(3, 3, 19, 0).is_none());
        assert!(Stepper::new(3, 19, 19, 0).is_none());
        assert!(Stepper::new(3, 1, 0, 0).is_none());
        let mut s = Stepper::new(2, 5, 19, 0).unwrap();
        assert_eq!(s.target(), 5);
        assert_eq!(s.next(2, 10), Step::Pulse { down: true });
        assert_eq!(s.next(3, 20), Step::Pulse { down: true });
        assert_eq!(s.next(4, 30), Step::Pulse { down: true });
        assert_eq!(s.next(5, 40), Step::Done);
        // Wrap: 1 → 17 is shorter upwards (1, 0, 18, 17).
        let mut s = Stepper::new(1, 17, 19, 0).unwrap();
        assert_eq!(s.next(1, 0), Step::Pulse { down: false });
        assert_eq!(s.next(0, 0), Step::Pulse { down: false });
        assert_eq!(s.next(18, 0), Step::Pulse { down: false });
        assert_eq!(s.next(17, 0), Step::Done);
    }

    #[test]
    fn the_stepper_aborts_when_the_game_skips_the_target() {
        // Towards EVENT MODE (16) from 15: the game skips it (disabled) and
        // lands on GAME MODE (17).
        let mut s = Stepper::new(15, 16, 19, 0).unwrap();
        assert_eq!(s.next(15, 0), Step::Pulse { down: true });
        assert_eq!(s.next(17, 10), Step::Abort(StepAbort::Skipped));
        // Upwards past it: 17 → 15.
        let mut s = Stepper::new(17, 16, 19, 0).unwrap();
        assert_eq!(s.next(17, 0), Step::Pulse { down: false });
        assert_eq!(s.next(15, 10), Step::Abort(StepAbort::Skipped));
        // Moved the other way (someone pressed UP): abort too.
        let mut s = Stepper::new(5, 8, 19, 0).unwrap();
        assert_eq!(s.next(5, 0), Step::Pulse { down: true });
        assert_eq!(s.next(4, 10), Step::Abort(StepAbort::Skipped));
    }

    #[test]
    fn the_stepper_gives_up_on_stalls_timeouts_and_bad_cursors() {
        let mut s = Stepper::new(2, 5, 19, 0).unwrap();
        assert_eq!(s.next(2, 0), Step::Pulse { down: true });
        assert_eq!(s.next(2, 10), Step::Pulse { down: true }, "one retry");
        assert_eq!(s.next(2, 20), Step::Pulse { down: true }, "two");
        assert_eq!(s.next(2, 30), Step::Abort(StepAbort::Stalled));
        let mut s = Stepper::new(2, 5, 19, 0).unwrap();
        assert_eq!(s.next(2, 0), Step::Pulse { down: true });
        assert_eq!(
            s.next(3, STEP_TIMEOUT_MS + 1),
            Step::Abort(StepAbort::Timeout)
        );
        let mut s = Stepper::new(2, 5, 19, 0).unwrap();
        assert_eq!(s.next(25, 0), Step::Abort(StepAbort::Invalid));
    }
}
