//! The debug synthetic contact source's command language and scheduler
//! (`services::touch_input`, maintainer constraint 2026-12-14: automated
//! tests must not take over the real mouse or the window focus).
//!
//! `scripts/game_nav/{click,drag,scroll,hold,rclick,tap2}.sh` write one command
//! per line into `touch_debug_input.txt` in the game directory; the frame
//! pump reads them ([`parse_line`]), the [`Scheduler`] turns each into timed
//! [`Step`]s and the service converts due steps into the same `RawEvent`s
//! the window capture produces. Coordinates are CANVAS pixels (1280×720).
//!
//! | Command | Steps |
//! |---|---|
//! | `tap X Y` | Down, Up after [`TAP_MS`] |
//! | `hold X Y MS` | Down, Up after `MS` (long press) |
//! | `drag X1 Y1 X2 Y2 MS` | Down, a Move every [`MOVE_STEP_MS`] along the line, Up at `MS` |
//! | `down X Y` / `move X Y` / `up X Y` | one step each (the contact stays down between) |
//! | `wheel X Y NOTCHES` | one ±120 wheel delta per notch, [`WHEEL_GAP_MS`] apart (positive = up) |
//! | `wheel X Y COUNT DELTA` | `COUNT` deltas of ±`DELTA` (1..=120, a trackpad's sub-notch scroll) |
//! | `hwheel X Y NOTCHES [DELTA]` | the same on the horizontal wheel (`WM_MOUSEHWHEEL`, positive = right) |
//! | `rclick X Y` | a secondary (right) click |
//! | `touch2 X1 Y1 X2 Y2 [MS [STAGGER]]` | two touch contacts (a two-finger tap): Down A, Down B `STAGGER` later (default [`TOUCH2_STAGGER_MS`]), each Up `MS` after its Down (default [`TOUCH2_HOLD_MS`]) |
//! | `touch:N down\|move\|up X Y` | one step of the touch contact labelled `N` (1..=9): `down` gives the label a fresh contact id, `move` / `up` address it |
//! | `wait MS` | nothing for `MS` |
//!
//! `touch` before `tap` / `hold` / `drag` / `down` / `move` / `up` makes the
//! source Touch (touch lift grace and slop apply; each touch Down gets a new
//! contact id, and an unlabelled `move` / `up` addresses the latest touch
//! Down), otherwise the source is Mouse (id 0). Labels script several
//! concurrent contacts (`touch:1 down …`, `touch:2 down …`, `touch:1 up …`);
//! a `move` / `up` of a label without a Down is refused. Commands run one
//! after another: each starts [`COMMAND_GAP_MS`] after the previous one
//! ended (so labelled steps are ≥ 100 ms apart; `touch2` is the tight
//! two-finger timing).
//! The end point of a `drag` and the points of `move` / `up` may lie up to
//! one canvas beyond any edge (a drag that leaves the window: the capture
//! clamps such points like real ones); every Down lands on the canvas.
//! Blank lines and `#` comments are ignored; anything else malformed is an
//! error (the service logs one WARN and skips the line).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use std::collections::VecDeque;

use super::contacts::Source;
use super::coords::{CanvasPt, CANVAS_H, CANVAS_W};

/// Down → Up of a `tap`.
pub const TAP_MS: u64 = 60;
/// Interval of a `drag`'s interpolated moves.
pub const MOVE_STEP_MS: u64 = 16;
/// Between two wheel notches.
pub const WHEEL_GAP_MS: u64 = 40;
/// Between the end of one command and the start of the next.
pub const COMMAND_GAP_MS: u64 = 100;
/// Longest `hold` / `drag` / `wait`.
pub const MAX_MS: u64 = 10_000;
pub const MAX_NOTCHES: i32 = 50;
/// Steps waiting at once; a command that would exceed it is refused.
pub const MAX_PENDING_STEPS: usize = 4096;
/// `WM_MOUSEWHEEL` delta of one notch.
const NOTCH_DELTA: i32 = 120;
/// Default Down → Up of each `touch2` finger.
pub const TOUCH2_HOLD_MS: u64 = 100;
/// Default first Down → second Down of a `touch2`.
pub const TOUCH2_STAGGER_MS: u64 = 30;
/// Longest `touch2` stagger.
pub const MAX_STAGGER_MS: u64 = 1000;
/// Highest contact label (`touch:1` … `touch:9`).
pub const MAX_LABEL: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Tap {
        source: Source,
        at: CanvasPt,
    },
    Hold {
        source: Source,
        at: CanvasPt,
        ms: u64,
    },
    Drag {
        source: Source,
        from: CanvasPt,
        to: CanvasPt,
        ms: u64,
    },
    Down {
        source: Source,
        at: CanvasPt,
    },
    Move {
        source: Source,
        at: CanvasPt,
    },
    Up {
        source: Source,
        at: CanvasPt,
    },
    Wheel {
        at: CanvasPt,
        /// Events (sign = direction, positive = up / right).
        notches: i32,
        /// Size of each event's delta (120 = one notch).
        delta: i32,
        /// `hwheel`: the horizontal wheel (`WM_MOUSEHWHEEL`).
        horizontal: bool,
    },
    RClick {
        at: CanvasPt,
    },
    /// Two overlapping touch contacts.
    Touch2 {
        a: CanvasPt,
        b: CanvasPt,
        /// Down → Up of each contact.
        ms: u64,
        /// Down A → Down B.
        stagger: u64,
    },
    /// One step (Down / Move / Up) of the touch contact labelled `label`.
    Labelled {
        label: u8,
        kind: StepKind,
        at: CanvasPt,
    },
    Wait {
        ms: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Down,
    Move,
    Up,
    Wheel { delta: i32, horizontal: bool },
    Secondary,
}

/// One synthetic raw event, due at `at_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub at_ms: u64,
    pub source: Source,
    /// 0 for the mouse; a fresh id per touch contact.
    pub id: u32,
    pub kind: StepKind,
    pub at: CanvasPt,
}

fn point(x: &str, y: &str) -> Result<CanvasPt, String> {
    let px: f32 = x.parse().map_err(|_| format!("bad x {x:?}"))?;
    let py: f32 = y.parse().map_err(|_| format!("bad y {y:?}"))?;
    if !(0.0..CANVAS_W).contains(&px) || !(0.0..CANVAS_H).contains(&py) {
        return Err(format!("point ({px}, {py}) outside the 1280x720 canvas"));
    }
    Ok(CanvasPt::new(px, py))
}

/// A point at most one canvas beyond any edge (drag ends, moves, ups).
fn loose_point(x: &str, y: &str) -> Result<CanvasPt, String> {
    let px: f32 = x.parse().map_err(|_| format!("bad x {x:?}"))?;
    let py: f32 = y.parse().map_err(|_| format!("bad y {y:?}"))?;
    if !(-CANVAS_W..2.0 * CANVAS_W).contains(&px) || !(-CANVAS_H..2.0 * CANVAS_H).contains(&py) {
        return Err(format!("point ({px}, {py}) more than a canvas off screen"));
    }
    Ok(CanvasPt::new(px, py))
}

fn millis(v: &str) -> Result<u64, String> {
    let ms: u64 = v.parse().map_err(|_| format!("bad duration {v:?}"))?;
    if ms > MAX_MS {
        return Err(format!("duration {ms} ms above {MAX_MS}"));
    }
    Ok(ms)
}

/// One line → a command; `Ok(None)` for a blank line or a `#` comment.
pub fn parse_line(line: &str) -> Result<Option<Command>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let mut words: Vec<&str> = line.split_whitespace().collect();
    if let Some(label) = words.first().and_then(|w| {
        w.get(..6)
            .filter(|p| p.eq_ignore_ascii_case("touch:"))
            .and(w.get(6..))
    }) {
        return parse_labelled(label, words.get(1..).unwrap_or_default()).map(Some);
    }
    let source = if words
        .first()
        .is_some_and(|w| w.eq_ignore_ascii_case("touch"))
    {
        words.remove(0);
        Source::Touch
    } else {
        Source::Mouse
    };
    let Some((name, args)) = words.split_first() else {
        return Err("missing command after 'touch'".into());
    };
    let name = name.to_ascii_lowercase();
    let arity = |n: usize| -> Result<(), String> {
        if args.len() == n {
            Ok(())
        } else {
            Err(format!("'{name}' takes {n} arguments, got {}", args.len()))
        }
    };
    let touchable = matches!(
        name.as_str(),
        "tap" | "hold" | "drag" | "down" | "move" | "up"
    );
    if source == Source::Touch && !touchable {
        return Err(format!("'touch {name}' is not a command"));
    }
    let a = |i: usize| args.get(i).copied().unwrap_or("");
    let cmd = match name.as_str() {
        "tap" => {
            arity(2)?;
            Command::Tap {
                source,
                at: point(a(0), a(1))?,
            }
        }
        "hold" => {
            arity(3)?;
            Command::Hold {
                source,
                at: point(a(0), a(1))?,
                ms: millis(a(2))?,
            }
        }
        "drag" => {
            arity(5)?;
            Command::Drag {
                source,
                from: point(a(0), a(1))?,
                to: loose_point(a(2), a(3))?,
                ms: millis(a(4))?,
            }
        }
        "down" => {
            arity(2)?;
            Command::Down {
                source,
                at: point(a(0), a(1))?,
            }
        }
        "move" | "up" => {
            arity(2)?;
            let at = loose_point(a(0), a(1))?;
            if name == "move" {
                Command::Move { source, at }
            } else {
                Command::Up { source, at }
            }
        }
        "wheel" | "hwheel" => {
            if args.len() != 4 {
                arity(3)?;
            }
            let notches: i32 = a(2)
                .parse()
                .map_err(|_| format!("bad notch count {:?}", a(2)))?;
            if notches == 0 || notches.abs() > MAX_NOTCHES {
                return Err(format!("notches must be 1..={MAX_NOTCHES} in size"));
            }
            let delta: i32 = match args.get(3) {
                None => NOTCH_DELTA,
                Some(d) => d.parse().map_err(|_| format!("bad wheel delta {d:?}"))?,
            };
            if !(1..=NOTCH_DELTA).contains(&delta) {
                return Err(format!("wheel delta must be 1..={NOTCH_DELTA}"));
            }
            Command::Wheel {
                at: point(a(0), a(1))?,
                notches,
                delta,
                horizontal: name == "hwheel",
            }
        }
        "rclick" => {
            arity(2)?;
            Command::RClick {
                at: point(a(0), a(1))?,
            }
        }
        "touch2" => {
            if !(4..=6).contains(&args.len()) {
                return Err(format!(
                    "'touch2' takes 4 to 6 arguments, got {}",
                    args.len()
                ));
            }
            let ms = args.get(4).map_or(Ok(TOUCH2_HOLD_MS), |v| millis(v))?;
            let stagger = args.get(5).map_or(Ok(TOUCH2_STAGGER_MS), |v| millis(v))?;
            if stagger > MAX_STAGGER_MS {
                return Err(format!("stagger {stagger} ms above {MAX_STAGGER_MS}"));
            }
            Command::Touch2 {
                a: point(a(0), a(1))?,
                b: point(a(2), a(3))?,
                ms,
                stagger,
            }
        }
        "wait" => {
            arity(1)?;
            Command::Wait { ms: millis(a(0))? }
        }
        other => return Err(format!("unknown command '{other}'")),
    };
    Ok(Some(cmd))
}

/// `touch:N <step> X Y` (`label` = the text after `touch:`).
fn parse_labelled(label: &str, args: &[&str]) -> Result<Command, String> {
    let label: u8 = label
        .parse()
        .map_err(|_| format!("bad contact label {label:?}"))?;
    if !(1..=MAX_LABEL).contains(&label) {
        return Err(format!("contact labels are 1..={MAX_LABEL}"));
    }
    let [name, x, y] = args else {
        return Err("'touch:N' takes down|move|up X Y".into());
    };
    let (kind, at) = match name.to_ascii_lowercase().as_str() {
        "down" => (StepKind::Down, point(x, y)?),
        "move" => (StepKind::Move, loose_point(x, y)?),
        "up" => (StepKind::Up, loose_point(x, y)?),
        other => return Err(format!("'touch:{label} {other}' is not a command")),
    };
    Ok(Command::Labelled { label, kind, at })
}

/// Timed steps from queued commands.
#[derive(Debug, Default)]
pub struct Scheduler {
    steps: VecDeque<Step>,
    /// When the next command may start.
    next_free_ms: u64,
    /// The touch contact id of the last touch Down.
    touch_id: u32,
    /// Contact id per label (0 = no Down yet).
    labels: [u32; MAX_LABEL as usize + 1],
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue `cmd` behind everything queued, starting no earlier than
    /// `now_ms`. Err when the pending budget would overflow (nothing queued).
    pub fn push(&mut self, cmd: &Command, now_ms: u64) -> Result<(), String> {
        if let Command::Labelled { label, kind, .. } = *cmd {
            let known = self
                .labels
                .get(usize::from(label))
                .is_some_and(|id| *id != 0);
            if kind != StepKind::Down && !known {
                return Err(format!("touch:{label} has no down"));
            }
        }
        let start = now_ms.max(self.next_free_ms);
        let mut out = Vec::new();
        let end = self.expand(cmd, start, &mut out);
        if self.steps.len() + out.len() > MAX_PENDING_STEPS {
            return Err(format!("more than {MAX_PENDING_STEPS} steps pending"));
        }
        self.steps.extend(out);
        self.next_free_ms = end + COMMAND_GAP_MS;
        Ok(())
    }

    /// Move every step due by `now_ms` into `out`, in order.
    pub fn take_due(&mut self, now_ms: u64, out: &mut Vec<Step>) {
        while self.steps.front().is_some_and(|s| s.at_ms <= now_ms) {
            if let Some(s) = self.steps.pop_front() {
                out.push(s);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn pending(&self) -> usize {
        self.steps.len()
    }

    fn id_for(&mut self, source: Source, kind: StepKind) -> u32 {
        match source {
            Source::Touch | Source::Pen => {
                if kind == StepKind::Down {
                    self.touch_id = self.touch_id.wrapping_add(1).max(1);
                }
                self.touch_id.max(1)
            }
            Source::Mouse => 0,
        }
    }

    /// A touch step with an explicit contact id.
    fn touch_step(&self, out: &mut Vec<Step>, at_ms: u64, id: u32, kind: StepKind, at: CanvasPt) {
        out.push(Step {
            at_ms,
            source: Source::Touch,
            id,
            kind,
            at,
        });
    }

    fn step(
        &mut self,
        out: &mut Vec<Step>,
        at_ms: u64,
        source: Source,
        kind: StepKind,
        at: CanvasPt,
    ) {
        let id = self.id_for(source, kind);
        out.push(Step {
            at_ms,
            source,
            id,
            kind,
            at,
        });
    }

    /// Append `cmd`'s steps starting at `t`; returns the time it ends.
    fn expand(&mut self, cmd: &Command, t: u64, out: &mut Vec<Step>) -> u64 {
        match *cmd {
            Command::Tap { source, at } => {
                self.step(out, t, source, StepKind::Down, at);
                self.step(out, t + TAP_MS, source, StepKind::Up, at);
                t + TAP_MS
            }
            Command::Hold { source, at, ms } => {
                self.step(out, t, source, StepKind::Down, at);
                self.step(out, t + ms, source, StepKind::Up, at);
                t + ms
            }
            Command::Drag {
                source,
                from,
                to,
                ms,
            } => {
                self.step(out, t, source, StepKind::Down, from);
                let n = (ms / MOVE_STEP_MS).max(1);
                for i in 1..=n {
                    let f = i as f32 / n as f32;
                    let p =
                        CanvasPt::new(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f);
                    self.step(out, t + ms * i / n, source, StepKind::Move, p);
                }
                self.step(out, t + ms, source, StepKind::Up, to);
                t + ms
            }
            Command::Down { source, at } => {
                self.step(out, t, source, StepKind::Down, at);
                t
            }
            Command::Move { source, at } => {
                self.step(out, t, source, StepKind::Move, at);
                t
            }
            Command::Up { source, at } => {
                self.step(out, t, source, StepKind::Up, at);
                t
            }
            Command::Wheel {
                at,
                notches,
                delta,
                horizontal,
            } => {
                let delta = if notches > 0 { delta } else { -delta };
                let n = notches.unsigned_abs() as u64;
                for i in 0..n {
                    self.step(
                        out,
                        t + i * WHEEL_GAP_MS,
                        Source::Mouse,
                        StepKind::Wheel { delta, horizontal },
                        at,
                    );
                }
                t + (n - 1) * WHEEL_GAP_MS
            }
            Command::RClick { at } => {
                self.step(out, t, Source::Mouse, StepKind::Secondary, at);
                t
            }
            Command::Touch2 { a, b, ms, stagger } => {
                let id_a = self.id_for(Source::Touch, StepKind::Down);
                let id_b = self.id_for(Source::Touch, StepKind::Down);
                let mut steps = Vec::with_capacity(4);
                self.touch_step(&mut steps, t, id_a, StepKind::Down, a);
                self.touch_step(&mut steps, t + stagger, id_b, StepKind::Down, b);
                self.touch_step(&mut steps, t + ms, id_a, StepKind::Up, a);
                self.touch_step(&mut steps, t + stagger + ms, id_b, StepKind::Up, b);
                // Stable: a Down and an Up due together stay Down first.
                steps.sort_by_key(|s| s.at_ms);
                out.extend(steps);
                t + stagger + ms
            }
            Command::Labelled { label, kind, at } => {
                let id = if kind == StepKind::Down {
                    let id = self.id_for(Source::Touch, StepKind::Down);
                    if let Some(slot) = self.labels.get_mut(usize::from(label)) {
                        *slot = id;
                    }
                    id
                } else {
                    self.labels.get(usize::from(label)).copied().unwrap_or(0)
                };
                self.touch_step(out, t, id, kind, at);
                t
            }
            Command::Wait { ms } => t + ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f32, y: f32) -> CanvasPt {
        CanvasPt::new(x, y)
    }

    fn parse(line: &str) -> Command {
        parse_line(line).expect("parses").expect("a command")
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(
            parse("tap 640 360"),
            Command::Tap {
                source: Source::Mouse,
                at: pt(640.0, 360.0)
            }
        );
        assert_eq!(
            parse("  TOUCH  Tap 10.5 20 "),
            Command::Tap {
                source: Source::Touch,
                at: pt(10.5, 20.0)
            }
        );
        assert_eq!(
            parse("hold 1 2 700"),
            Command::Hold {
                source: Source::Mouse,
                at: pt(1.0, 2.0),
                ms: 700
            }
        );
        assert_eq!(
            parse("touch drag 100 600 100 100 250"),
            Command::Drag {
                source: Source::Touch,
                from: pt(100.0, 600.0),
                to: pt(100.0, 100.0),
                ms: 250
            }
        );
        assert!(matches!(parse("down 5 5"), Command::Down { .. }));
        assert!(matches!(parse("touch move 5 5"), Command::Move { .. }));
        assert!(matches!(parse("up 5 5"), Command::Up { .. }));
        assert_eq!(
            parse("wheel 640 360 -3"),
            Command::Wheel {
                at: pt(640.0, 360.0),
                notches: -3,
                delta: 120,
                horizontal: false
            }
        );
        assert_eq!(
            parse("wheel 640 360 4 30"),
            Command::Wheel {
                at: pt(640.0, 360.0),
                notches: 4,
                delta: 30,
                horizontal: false
            }
        );
        assert_eq!(
            parse("hwheel 640 360 2"),
            Command::Wheel {
                at: pt(640.0, 360.0),
                notches: 2,
                delta: 120,
                horizontal: true
            }
        );
        assert_eq!(parse("rclick 1 1"), Command::RClick { at: pt(1.0, 1.0) });
        assert_eq!(parse("wait 500"), Command::Wait { ms: 500 });
    }

    #[test]
    fn blank_and_comment_lines_are_skipped() {
        assert_eq!(parse_line(""), Ok(None));
        assert_eq!(parse_line("   \t"), Ok(None));
        assert_eq!(parse_line("# tap 1 1"), Ok(None));
    }

    #[test]
    fn malformed_lines_are_errors() {
        for bad in [
            "tap",
            "tap 1",
            "tap 1 2 3",
            "tap x 2",
            "tap 1280 10",
            "tap 10 720",
            "tap -1 10",
            "hold 1 1 20000",
            "hold 1 1 -5",
            "drag 1 1 2 2",
            "wheel 1 1 0",
            "wheel 1 1 51",
            "wheel 1 1 1.5",
            "wheel 1 1 1 0",
            "wheel 1 1 1 121",
            "wheel 1 1 1 -30",
            "wheel 1 1 1 30 5",
            "down -1 5",
            "drag -1 1 2 2 100",
            "drag 1 1 2600 2 100",
            "move 1 1500",
            "up -1281 0",
            "touch wheel 1 1 1",
            "touch rclick 1 1",
            "touch",
            "jump 1 1",
            "wait",
        ] {
            assert!(parse_line(bad).is_err(), "{bad:?} should fail");
        }
    }

    fn run(cmds: &[&str], now: u64) -> Vec<Step> {
        let mut s = Scheduler::new();
        for c in cmds {
            s.push(&parse(c), now).expect("queued");
        }
        let mut out = Vec::new();
        s.take_due(u64::MAX, &mut out);
        out
    }

    #[test]
    fn tap_is_down_then_up() {
        let steps = run(&["tap 640 360"], 1000);
        let kinds: Vec<_> = steps.iter().map(|s| (s.at_ms, s.kind, s.id)).collect();
        assert_eq!(
            kinds,
            vec![(1000, StepKind::Down, 0), (1000 + TAP_MS, StepKind::Up, 0)]
        );
        assert!(steps.iter().all(|s| s.source == Source::Mouse));
    }

    #[test]
    fn commands_run_one_after_another() {
        let steps = run(&["tap 1 1", "wait 300", "tap 2 2"], 0);
        assert_eq!(steps.len(), 4);
        let second_down = steps[2].at_ms;
        // tap ends at 60; gap; wait 300; gap.
        assert_eq!(second_down, TAP_MS + COMMAND_GAP_MS + 300 + COMMAND_GAP_MS);
    }

    #[test]
    fn steps_are_released_over_time() {
        let mut s = Scheduler::new();
        s.push(&parse("drag 0 0 160 0 160"), 0).unwrap();
        let mut out = Vec::new();
        s.take_due(0, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].kind, StepKind::Down);
        out.clear();
        s.take_due(80, &mut out);
        assert!(out.iter().all(|s| s.kind == StepKind::Move));
        assert_eq!(out.len(), 5);
        out.clear();
        s.take_due(160, &mut out);
        assert_eq!(out.last().map(|s| s.kind), Some(StepKind::Up));
        assert!(s.is_empty());
    }

    #[test]
    fn drag_interpolates_to_the_end_point() {
        let steps = run(&["drag 100 600 100 100 320"], 0);
        let moves: Vec<_> = steps.iter().filter(|s| s.kind == StepKind::Move).collect();
        assert_eq!(moves.len() as u64, 320 / MOVE_STEP_MS);
        assert!(moves.windows(2).all(|w| w[1].at.y < w[0].at.y));
        let last = steps.last().unwrap();
        assert_eq!(
            (last.kind, last.at, last.at_ms),
            (StepKind::Up, pt(100.0, 100.0), 320)
        );
    }

    #[test]
    fn hold_lasts_its_duration() {
        let steps = run(&["hold 10 10 700"], 5);
        assert_eq!(steps[1].at_ms - steps[0].at_ms, 700);
    }

    #[test]
    fn touch_contacts_get_fresh_ids() {
        let steps = run(
            &[
                "touch tap 1 1",
                "touch down 2 2",
                "touch move 3 3",
                "touch up 3 3",
                "tap 4 4",
            ],
            0,
        );
        let ids: Vec<_> = steps.iter().map(|s| (s.source, s.id)).collect();
        assert_eq!(
            ids,
            vec![
                (Source::Touch, 1),
                (Source::Touch, 1),
                (Source::Touch, 2),
                (Source::Touch, 2),
                (Source::Touch, 2),
                (Source::Mouse, 0),
                (Source::Mouse, 0),
            ]
        );
    }

    #[test]
    fn wheel_and_rclick() {
        let steps = run(&["wheel 640 360 -2", "rclick 5 6"], 0);
        let down = StepKind::Wheel {
            delta: -120,
            horizontal: false,
        };
        assert_eq!(steps[0].kind, down);
        assert_eq!(steps[1].kind, down);
        assert_eq!(steps[1].at_ms - steps[0].at_ms, WHEEL_GAP_MS);
        assert_eq!(steps[2].kind, StepKind::Secondary);
        assert_eq!(steps[2].at, pt(5.0, 6.0));
        let steps = run(&["hwheel 640 360 1 60"], 0);
        assert_eq!(
            steps[0].kind,
            StepKind::Wheel {
                delta: 60,
                horizontal: true
            }
        );
    }

    #[test]
    fn sub_notch_wheel_deltas() {
        let steps = run(&["wheel 640 360 -4 30"], 0);
        assert_eq!(steps.len(), 4);
        assert!(steps.iter().all(|s| s.kind
            == StepKind::Wheel {
                delta: -30,
                horizontal: false
            }));
    }

    #[test]
    fn drags_may_end_off_the_canvas() {
        assert_eq!(
            parse("drag 640 400 640 -100 300"),
            Command::Drag {
                source: Source::Mouse,
                from: pt(640.0, 400.0),
                to: pt(640.0, -100.0),
                ms: 300
            }
        );
        assert!(matches!(parse("touch move -5 800"), Command::Move { .. }));
        assert!(matches!(parse("up 1300 -700"), Command::Up { .. }));
        let steps = run(&["drag 640 400 640 -100 160"], 0);
        assert_eq!(steps.last().map(|s| s.at), Some(pt(640.0, -100.0)));
    }

    #[test]
    fn a_new_command_never_starts_in_the_past() {
        let mut s = Scheduler::new();
        s.push(&parse("tap 1 1"), 0).unwrap();
        let mut out = Vec::new();
        s.take_due(10_000, &mut out);
        s.push(&parse("tap 1 1"), 10_000).unwrap();
        out.clear();
        s.take_due(10_000, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].at_ms, 10_000);
    }

    #[test]
    fn parses_two_finger_commands() {
        assert_eq!(
            parse("touch2 100 200 300 200"),
            Command::Touch2 {
                a: pt(100.0, 200.0),
                b: pt(300.0, 200.0),
                ms: TOUCH2_HOLD_MS,
                stagger: TOUCH2_STAGGER_MS
            }
        );
        assert_eq!(
            parse("TOUCH2 1 2 3 4 600 200"),
            Command::Touch2 {
                a: pt(1.0, 2.0),
                b: pt(3.0, 4.0),
                ms: 600,
                stagger: 200
            }
        );
        assert_eq!(
            parse("touch:3 down 5 6"),
            Command::Labelled {
                label: 3,
                kind: StepKind::Down,
                at: pt(5.0, 6.0)
            }
        );
        assert!(matches!(
            parse("Touch:9 move -5 800"),
            Command::Labelled {
                label: 9,
                kind: StepKind::Move,
                ..
            }
        ));
        assert!(matches!(
            parse("touch:1 up 5 5"),
            Command::Labelled {
                kind: StepKind::Up,
                ..
            }
        ));
        for bad in [
            "touch2 1 1 2",
            "touch2 1 1 2 2 100 30 5",
            "touch2 1 1 1300 2",
            "touch2 1 1 2 2 20000",
            "touch2 1 1 2 2 100 1001",
            "touch touch2 1 1 2 2",
            "touch:0 down 1 1",
            "touch:10 down 1 1",
            "touch:x down 1 1",
            "touch: down 1 1",
            "touch:1 tap 1 1",
            "touch:1 down -1 1",
            "touch:1",
        ] {
            assert!(parse_line(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn touch2_schedules_two_overlapping_contacts() {
        let steps = run(&["touch2 100 100 300 100"], 0);
        let seen: Vec<_> = steps
            .iter()
            .map(|s| (s.at_ms, s.kind, s.id, s.at))
            .collect();
        assert_eq!(
            seen,
            vec![
                (0, StepKind::Down, 1, pt(100.0, 100.0)),
                (TOUCH2_STAGGER_MS, StepKind::Down, 2, pt(300.0, 100.0)),
                (TOUCH2_HOLD_MS, StepKind::Up, 1, pt(100.0, 100.0)),
                (
                    TOUCH2_STAGGER_MS + TOUCH2_HOLD_MS,
                    StepKind::Up,
                    2,
                    pt(300.0, 100.0)
                ),
            ]
        );
        assert!(steps.iter().all(|s| s.source == Source::Touch));
        // A stagger longer than the hold: still in time order; the next
        // command starts after the later Up.
        let steps = run(&["touch2 1 1 2 2 50 200", "tap 3 3"], 0);
        assert!(steps.windows(2).all(|w| w[0].at_ms <= w[1].at_ms));
        assert_eq!(steps[1].kind, StepKind::Up);
        assert_eq!(steps[4].at_ms, 250 + COMMAND_GAP_MS);
    }

    #[test]
    fn labelled_contacts_keep_their_ids() {
        let mut s = Scheduler::new();
        for c in [
            "touch:1 down 100 100",
            "touch:2 down 300 100",
            "touch:1 move 130 100",
            "touch:1 up 130 100",
            "touch:2 up 300 100",
            "touch tap 5 5",
        ] {
            s.push(&parse(c), 0).expect("queued");
        }
        let mut out = Vec::new();
        s.take_due(u64::MAX, &mut out);
        let ids: Vec<_> = out.iter().map(|s| (s.kind, s.id)).collect();
        assert_eq!(
            ids,
            vec![
                (StepKind::Down, 1),
                (StepKind::Down, 2),
                (StepKind::Move, 1),
                (StepKind::Up, 1),
                (StepKind::Up, 2),
                (StepKind::Down, 3),
                (StepKind::Up, 3),
            ]
        );
        assert!(out.iter().all(|s| s.source == Source::Touch));
        // A label without a Down is refused, nothing queued.
        let mut s = Scheduler::new();
        assert!(s.push(&parse("touch:4 up 1 1"), 0).is_err());
        assert!(s.is_empty());
    }

    #[test]
    fn pending_budget_is_enforced() {
        let mut s = Scheduler::new();
        let drag = parse("drag 0 0 1 1 10000");
        let mut ok = 0;
        while s.push(&drag, 0).is_ok() {
            ok += 1;
            assert!(ok < 100);
        }
        assert!(s.pending() <= MAX_PENDING_STEPS);
    }
}
