//! The TEST menu's tappable button-hint lines, pure part (design R91).
//!
//! The ark draws its button hints at the bottom of every TEST-menu screen
//! (`y ≥ 85 %`, centred on x 50 %): "TEST + SERVICE BUTTON = EXIT" (the
//! input / foot-panel / sensor checks: `exitArmed && TEST level && SERVICE
//! edge`), "PLAYER1 START BUTTON + PLAYER2 START BUTTON = CLEAR" (the panel
//! check: both START edges on one poll), "SERVICE BUTTON = EXIT" (IC card
//! check), "TEST BUTTON = SELECT ITEM", … The `TOUCH …` lines reach the
//! capture as the ark passes them; gamemdx's `set_guide_text` rewrites them
//! (moved by `dx`) to button wording before drawing — [`rewrite_touch`]
//! mirrors that table.
//!
//! [`parse`] turns a line into the press set it names, or `None` (not
//! tappable): tokens left of the `=` split at `+`, each `TEST`, `SERVICE`,
//! `START` (P1) or `PLAYER1` / `P1` / `PLAYER2` / `P2` `START`, an optional
//! `BUTTON` / leading `PRESS`. TEST in a combination is its *level* (the ark
//! tests "held"), alone its edge. Alternatives (`LEFT/RIGHT`), `HOLD DOWN`,
//! any other button, duplicates and a mix of operator buttons with START
//! (two seams that cannot share one poll) are not tappable.
//!
//! [`targets`] builds one target per hint line (untappable ones too — they
//! keep their band, so a tap between lines never reaches a neighbour);
//! [`bands`] spans the hint column's full width (± pad) and reaches
//! half-way to the neighbouring lines.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// `(x0, y0, x1, y1)` — screen percent for [`Hint::rect`], canvas pixels
/// for [`bands`] / [`hit`].
pub type Rect = (f32, f32, f32, f32);

/// Hint lines start here (screen percent).
pub const HINT_Y: f32 = 85.0;
/// Two taps on hint lines at least this far apart.
pub const HINT_INTERVAL_MS: u64 = 500;

/// How TEST is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestPress {
    /// A TEST press (its edge).
    Edge,
    /// TEST held (its level) — the button's state in a combination.
    Held,
}

/// The presses a hint names, all on one poll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Combo {
    pub test: Option<TestPress>,
    pub service: bool,
    /// START of P1 / P2.
    pub start: [bool; 2],
}

impl Combo {
    /// Whether it uses the operator (TEST / SERVICE) seam.
    pub fn operator(&self) -> bool {
        self.test.is_some() || self.service
    }
}

/// One drawn hint line: top-left and size in screen percent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HintDraw {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// One hint target.
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    /// The text as shown (after gamemdx's rewrite).
    pub text: String,
    /// Screen percent.
    pub rect: Rect,
    /// `None` = not tappable (keeps its band only).
    pub combo: Option<Combo>,
}

/// gamemdx `set_guide_text`'s `TOUCH …` rewrites: `(ark text, shown text,
/// x shift in screen percent)`; any other `TOUCH …` text is drawn as
/// passed.
pub const TOUCH_REWRITES: [(&str, &str, f32); 16] = [
    ("TOUCH ENTER = EXECUTE", "START BUTTON = EXECUTE", -0.2),
    ("TOUCH ENTER = EXIT", "START BUTTON = EXIT", -0.2),
    ("TOUCH ENTER = DECIDE", "START BUTTON = DECIDE", -0.2),
    (
        "TOUCH ENTER = CHANGE VALUE",
        "PLAYER2 START BUTTON = CHANGE VALUE",
        -2.8,
    ),
    (
        "TOUCH U/D = SELECT ITEM",
        "PLAYER1 LEFT/RIGHT = SELECT ITEM",
        -3.0,
    ),
    (
        "TOUCH U/D = CHANGE VALUE",
        "PLAYER1 LEFT/RIGHT = CHANGE VALUE",
        -2.8,
    ),
    (
        "TOUCH U/D/L/R = CHANGE VALUE",
        "LEFT/RIGHT = CHANGE VALUE",
        1.0,
    ),
    (
        "TOUCH L/R = SELECT ITEM",
        "PLAYER2 LEFT/RIGHT = SELECT ITEM",
        -3.0,
    ),
    (
        "TOUCH L/R = PREV/NEXT PAGE",
        "PLAYER2 LEFT/RIGHT = PREV/NEXT PAGE",
        -2.8,
    ),
    ("TOUCH L/R = YES/NO", "PLAYER2 LEFT/RIGHT = YES/NO", -3.0),
    (
        "TOUCH L/R = CHANGE VALUE",
        "PLAYER2 LEFT/RIGHT = CHANGE VALUE",
        -2.8,
    ),
    (
        "TOUCH L/R = CHANGE CLOCK",
        "PLAYER2 LEFT/RIGHT = CHANGE CLOCK",
        -3.0,
    ),
    (
        "TOUCH L/R = CHANGE POINT",
        "PLAYER2 LEFT/RIGHT = CHANGE POINT",
        -3.0,
    ),
    ("TOUCH SCREEN = EXIT", " START BUTTON = EXIT", 0.0),
    ("TOUCH ENTER BUTTON = ABORT", "START BUTTON = ABORT", 1.0),
    ("TOUCH ENTER BUTTON = EXIT", "START BUTTON = EXIT", 1.0),
];

/// The text gamemdx shows for an ark hint and its x shift.
pub fn rewrite_touch(text: &str) -> (&str, f32) {
    if !text.starts_with("TOUCH") {
        return (text, 0.0);
    }
    TOUCH_REWRITES
        .iter()
        .find(|(from, _, _)| *from == text)
        .map_or((text, 0.0), |(_, to, dx)| (to, *dx))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    Test,
    Service,
    Start(usize),
}

fn token(t: &str) -> Option<Token> {
    let t = t.trim();
    let t = t.strip_prefix("PRESS ").unwrap_or(t).trim();
    let t = t.strip_suffix("BUTTON").unwrap_or(t).trim();
    if t.contains('/') {
        return None;
    }
    Some(match t {
        "TEST" => Token::Test,
        "SERVICE" => Token::Service,
        "START" | "PLAYER1 START" | "P1 START" => Token::Start(0),
        "PLAYER2 START" | "P2 START" => Token::Start(1),
        _ => return None,
    })
}

/// The press set a hint line names (`None` = not tappable; module doc).
/// `text` is the line as the ark passed it (rewritten here).
pub fn parse(text: &str) -> Option<Combo> {
    let (shown, _) = rewrite_touch(text.trim());
    let (lhs, rhs) = shown.trim().split_once('=')?;
    if rhs.contains('=') || rhs.trim().is_empty() || lhs.contains("HOLD") {
        return None;
    }
    let tokens: Vec<Token> = lhs.split('+').map(token).collect::<Option<_>>()?;
    if tokens.is_empty() || tokens.len() > 3 {
        return None;
    }
    let mut c = Combo::default();
    for (i, t) in tokens.iter().enumerate() {
        if tokens.get(..i).is_some_and(|before| before.contains(t)) {
            return None;
        }
        match *t {
            Token::Test => c.test = Some(TestPress::Edge),
            Token::Service => c.service = true,
            Token::Start(p) => {
                if let Some(s) = c.start.get_mut(p) {
                    *s = true;
                }
            }
        }
    }
    if tokens.len() > 1 && c.test.is_some() {
        c.test = Some(TestPress::Held);
    }
    if c.operator() && c.start.iter().any(|s| *s) {
        return None;
    }
    Some(c)
}

/// This frame's hint targets from the captured hint lines (shown text and
/// rect after gamemdx's rewrite; a rewritten line's width scaled by its
/// text length, the ark measured the original).
pub fn targets(drawn: &[HintDraw]) -> Vec<Hint> {
    drawn
        .iter()
        .filter(|d| d.y >= HINT_Y && !d.text.trim().is_empty() && d.h > 0.0)
        .map(|d| {
            let (shown, dx) = rewrite_touch(d.text.trim());
            let w = if shown == d.text.trim() {
                d.w
            } else {
                let from = d.text.trim().chars().count().max(1) as f32;
                d.w * shown.trim().chars().count() as f32 / from
            };
            let x0 = d.x + dx;
            Hint {
                text: shown.trim().to_owned(),
                rect: (x0, d.y, x0 + w.max(0.0), d.y + d.h),
                combo: parse(&d.text),
            }
        })
        .collect()
}

/// Hit bands of hint `rects` (canvas): every band spans the hint column
/// (the union of the lines' widths, ± `pad`); vertically a band reaches
/// half-way to the neighbouring lines and at most one pitch (the smallest
/// line gap, at least the text height) beyond its text.
pub fn bands(rects: &[Rect], pad: f32) -> Vec<Rect> {
    let x0 = rects.iter().map(|r| r.0).fold(f32::INFINITY, f32::min) - pad;
    let x1 = rects.iter().map(|r| r.2).fold(f32::NEG_INFINITY, f32::max) + pad;
    let cy = |r: &Rect| (r.1 + r.3) / 2.0;
    let mut ys: Vec<f32> = rects.iter().map(cy).collect();
    ys.sort_by(f32::total_cmp);
    let min_gap = ys
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|g| *g > 0.0)
        .fold(f32::INFINITY, f32::min);
    rects
        .iter()
        .map(|r| {
            let h = (r.3 - r.1).max(0.0);
            let reach = if min_gap.is_finite() {
                h.max(min_gap)
            } else {
                h
            };
            let y = cy(r);
            let up = ys
                .iter()
                .copied()
                .filter(|v| *v < y)
                .fold(None, |a: Option<f32>, v| Some(a.map_or(v, |a| a.max(v))));
            let down = ys
                .iter()
                .copied()
                .filter(|v| *v > y)
                .fold(None, |a: Option<f32>, v| Some(a.map_or(v, |a| a.min(v))));
            let side = |n: Option<f32>| {
                n.map_or(reach, |n| ((y - n).abs() / 2.0).min(reach))
                    .max(h / 2.0)
            };
            (x0, y - side(up), x1, y + side(down))
        })
        .collect()
}

/// The hint whose band holds `(x, y)` and whose line centre lies nearest.
pub fn hit(rects: &[Rect], bands: &[Rect], x: f32, y: f32) -> Option<usize> {
    rects
        .iter()
        .zip(bands.iter())
        .enumerate()
        .filter(|(_, (_, b))| x >= b.0 && x <= b.2 && y >= b.1 && y < b.3)
        .map(|(i, (r, _))| (i, ((r.1 + r.3) / 2.0 - y).abs()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combo(test: Option<TestPress>, service: bool, start: [bool; 2]) -> Option<Combo> {
        Some(Combo {
            test,
            service,
            start,
        })
    }

    #[test]
    fn the_real_combinations_parse() {
        // The input / panel / sensor check exits (TEST level + SERVICE edge).
        for t in [
            "TEST + SERVICE BUTTON = EXIT",
            "TEST+SERVICE BUTTON = CHANGE PASSWORD",
            "TEST + SERVICE BUTTON = SUBMENU",
        ] {
            assert_eq!(
                parse(t),
                combo(Some(TestPress::Held), true, [false; 2]),
                "{t}"
            );
        }
        // The panel check's clear: both STARTs.
        assert_eq!(
            parse("PLAYER1 START BUTTON + PLAYER2 START BUTTON = CLEAR"),
            combo(None, false, [true, true])
        );
        // Single buttons.
        assert_eq!(
            parse("SERVICE BUTTON = EXIT"),
            combo(None, true, [false; 2])
        );
        assert_eq!(
            parse("TEST BUTTON = SELECT ITEM"),
            combo(Some(TestPress::Edge), false, [false; 2])
        );
        assert_eq!(
            parse("START BUTTON = EXECUTE"),
            combo(None, false, [true, false])
        );
        assert_eq!(
            parse("PRESS SERVICE BUTTON = OK"),
            combo(None, true, [false; 2])
        );
    }

    #[test]
    fn touch_lines_parse_as_gamemdx_shows_them() {
        assert_eq!(
            parse("TOUCH ENTER = EXECUTE"),
            combo(None, false, [true, false])
        );
        assert_eq!(
            parse("TOUCH ENTER BUTTON = EXIT"),
            combo(None, false, [true, false])
        );
        assert_eq!(
            parse("TOUCH SCREEN = EXIT"),
            combo(None, false, [true, false])
        );
        assert_eq!(
            parse("TOUCH ENTER = CHANGE VALUE"),
            combo(None, false, [false, true])
        );
        assert_eq!(
            rewrite_touch("TOUCH ENTER = EXIT"),
            ("START BUTTON = EXIT", -0.2)
        );
        assert_eq!(
            rewrite_touch("SERVICE BUTTON = EXIT"),
            ("SERVICE BUTTON = EXIT", 0.0)
        );
        // Unknown TOUCH text: drawn as passed (and not a button).
        assert_eq!(
            rewrite_touch("TOUCH THE PANEL TO CHECK."),
            ("TOUCH THE PANEL TO CHECK.", 0.0)
        );
        assert_eq!(parse("TOUCH THE PANEL TO CHECK."), None);
    }

    #[test]
    fn alternatives_holds_and_unknown_buttons_are_not_tappable() {
        for t in [
            "TOUCH U/D = SELECT ITEM",
            "TOUCH L/R = YES/NO",
            "PLAYER1 LEFT/RIGHT = SELECT ITEM",
            "LEFT/RIGHT = CHANGE VALUE",
            "P1 LEFT/RIGHT BUTTON = UP/DOWN",
            "10 KEY PAD = ENTER PHONE NUMBER",
            "HOLD DOWN TEST + SERVICE BUTTON = CALIBRATE",
            "HOLD DOWN L1 BUTTON + HOLD DOWN TEST + SERVICE BUTTON = CALIBRATE AND IGNORE RANGE SETTING",
            "BOOST BUTTON = RETRY",
            "RIGHT BUTTON = FUNCTION MENU",
            "TEST + TEST BUTTON = EXIT",
            "TEST + START BUTTON = EXIT",
            "SERVICE BUTTON =",
            "SERVICE BUTTON",
            "A = B = C",
            "SURE?",
            "YES     ",
            "+",
            "",
        ] {
            assert_eq!(parse(t), None, "{t:?}");
        }
    }

    fn hd(text: &str, y: f32, w: f32) -> HintDraw {
        HintDraw {
            text: text.into(),
            x: 50.0 - w / 2.0,
            y,
            w,
            h: 2.0,
        }
    }

    #[test]
    fn targets_follow_the_rewrite_and_keep_untappable_lines() {
        let d = vec![
            hd("TOUCH U/D = SELECT ITEM", 87.5, 13.8),
            hd("TOUCH ENTER = EXECUTE", 90.0, 12.6),
            hd("TEST BUTTON = SELECT ITEM", 92.5, 15.0),
            hd("SERVICE BUTTON = EXECUTE", 95.0, 14.4),
            hd("MAIN MENU", 5.0, 5.4),
        ];
        let t = targets(&d);
        assert_eq!(t.len(), 4, "the title is no hint");
        assert_eq!(t[0].text, "PLAYER1 LEFT/RIGHT = SELECT ITEM");
        assert_eq!(t[0].combo, None);
        // Rewritten: moved by dx, width by the text length.
        assert_eq!(t[1].text, "START BUTTON = EXECUTE");
        assert!((t[1].rect.0 - (50.0 - 6.3 - 0.2)).abs() < 1e-4);
        let w = 12.6 * 22.0 / 21.0;
        assert!(((t[1].rect.2 - t[1].rect.0) - w).abs() < 1e-3);
        assert!(t[1].combo.is_some() && t[2].combo.is_some() && t[3].combo.is_some());
        let r = t[3].rect;
        assert!((r.0 - 42.8).abs() < 1e-4 && (r.2 - 57.2).abs() < 1e-4);
        assert_eq!((r.1, r.3), (95.0, 97.0));
    }

    #[test]
    fn hint_bands_span_the_column_and_split_half_way() {
        // At 720 lines: 2.5 % pitch = 18 px, 14 px text.
        let rects: Vec<Rect> = [
            (560.0, 630.0),
            (520.0, 648.0),
            (600.0, 666.0),
            (540.0, 684.0),
        ]
        .iter()
        .map(|&(x0, y)| (x0, y, 1280.0 - x0, y + 14.0))
        .collect();
        let b = bands(&rects, 40.0);
        for band in &b {
            assert_eq!((band.0, band.2), (520.0 - 40.0, 760.0 + 40.0));
        }
        for i in 1..b.len() {
            assert!((b[i - 1].3 - b[i].1).abs() < 1e-3, "no gap, no overlap");
        }
        assert!(b[0].1 < 630.0 - 8.0 && b[3].3 > 698.0 + 8.0);
        // A tap beside a short line, inside the column, hits that line.
        assert_eq!(hit(&rects, &b, 500.0, 674.0), Some(2));
        assert_eq!(hit(&rects, &b, 640.0, 646.0), Some(1));
        assert_eq!(hit(&rects, &b, 640.0, 600.0), None);
        assert_eq!(hit(&rects, &b, 300.0, 650.0), None);
        // A single line still gets a band of a text height each way.
        let one = [(600.0, 684.0, 680.0, 698.0)];
        let b = bands(&one, 40.0);
        assert!(b[0].1 <= 684.0 - 7.0 && b[0].3 >= 698.0 + 7.0);
        assert!(bands(&[], 40.0).is_empty());
        assert_eq!(hit(&[], &[], 0.0, 0.0), None);
    }
}
