//! The dancer-name keyboard (design R72 / D37, superseding R64's walk;
//! sweep F §4.1): the game's key table, its clip names, its cursor move with
//! the skip rule, the old / new key relabel it performs, and the
//! shortest-path walk used when the instant route is unavailable.
//!
//! **The game** (`update_entry_dancer_name`, 0x9d8d0 @20260915; typing is
//! inlined there, no routine of its own): the keyboard is 50 cells, 10 per
//! row, of [`KEY_CHARS`]. `rep` LEFT / RIGHT move ±1, UP / DOWN ±10, all
//! wrapping mod 50 and repeated past cells of the same character as the
//! start cell and past the empty cells (`'n'`) — [`step`]. START types the
//! key under the cursor (`'b'` erases, `'e'` decides). After the step the
//! game relabels the keys **only if the cursor moved during that call**
//! (diff-driven): the old key's clip `keyboard_usr/key<name>_usr` →
//! `loop_off` and its `…/word_off` bitmap, then the new key's → `loop_on`
//! and `…/word_on` ([`relabel`]; `<name>` = [`key_name`]).
//!
//! **Instant typing (R72):** between frames the controller writes the
//! cursor, performs exactly that relabel (so the highlight follows), then
//! pulses START: the game's next keyboard step sees the new cursor and the
//! press, in that order, and types the key itself. Keys are typed one at a
//! time per side ([`TypeQueue`]): the next cursor write waits until the
//! previous START has been released, or it would retarget that START.
//!
//! **Fallback:** [`walk`] — the shortest press sequence on the game's own
//! move rule ([`step`]) — then START.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// Cells on the keyboard.
pub const KEYS: usize = 50;
/// Cells per row.
pub const COLS: usize = 10;
/// The game's key table (`name_keyboard_chars`): `'n'` = empty cell, `'b'`
/// = erase, `'e'` = decide (two cells, one clip).
pub const KEY_CHARS: &[u8; KEYS] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZnnnn0123456789?!$&-. bee";
/// Each key's word (`sceawi_name_key_word_<word>`; the game's table, `None`
/// for the empty, erase and decide cells).
pub const KEY_WORDS: [Option<&str>; KEYS] = [
    Some("a"),
    Some("b"),
    Some("c"),
    Some("d"),
    Some("e"),
    Some("f"),
    Some("g"),
    Some("h"),
    Some("i"),
    Some("j"),
    Some("k"),
    Some("l"),
    Some("m"),
    Some("n"),
    Some("o"),
    Some("p"),
    Some("q"),
    Some("r"),
    Some("s"),
    Some("t"),
    Some("u"),
    Some("v"),
    Some("w"),
    Some("x"),
    Some("y"),
    Some("z"),
    None,
    None,
    None,
    None,
    Some("0"),
    Some("1"),
    Some("2"),
    Some("3"),
    Some("4"),
    Some("5"),
    Some("6"),
    Some("7"),
    Some("8"),
    Some("9"),
    Some("question"),
    Some("exclamation"),
    Some("dollar"),
    Some("ampersand"),
    Some("hyphen"),
    Some("dot"),
    Some("blank"),
    None,
    None,
    None,
];
/// What the game's `sprintf_s("%s", NULL)` gives for a key without a word
/// (its relabel formats the null entry as is).
pub const NULL_WORD: &str = "(null)";
/// The relabel's labels.
pub const LABEL_ON: &str = "loop_on";
pub const LABEL_OFF: &str = "loop_off";

/// A cursor move (the pad's `rep` bits LEFT / RIGHT / UP / DOWN).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
}

const MOVES: [Move; 4] = [Move::Left, Move::Right, Move::Up, Move::Down];

/// The character of cell `i` (`None` off the keyboard).
pub fn key_char(i: usize) -> Option<u8> {
    KEY_CHARS.get(i).copied()
}

/// Whether the cursor can rest on cell `i` (not an empty cell).
pub fn selectable(i: usize) -> bool {
    key_char(i).is_some_and(|c| c != b'n')
}

/// The clip-name part of cell `i` (`key_name`, 0x9f7d0): `_decision`,
/// `_back`, else its number from 1 as `%02d`.
pub fn key_name(i: usize) -> String {
    match key_char(i) {
        Some(b'e') => "_decision".into(),
        Some(b'b') => "_back".into(),
        _ => format!("{:02}", i + 1),
    }
}

/// The key's clip in the body layer.
pub fn key_clip(i: usize) -> String {
    format!("keyboard_usr/key{}_usr", key_name(i))
}

/// The key's word clip (`word_on` / `word_off`).
pub fn word_clip(i: usize, on: bool) -> String {
    format!(
        "keyboard_usr/key{}_usr/word_{}",
        key_name(i),
        if on { "on" } else { "off" }
    )
}

/// The bitmap the relabel loads into the key's word clip.
pub fn word_bitmap(i: usize) -> String {
    let word = KEY_WORDS.get(i).copied().flatten().unwrap_or(NULL_WORD);
    format!("sceawi_name_key_word_{word}")
}

/// The cells a tap is hit-tested against: every selectable cell, once per
/// clip (the decide key's two cells share one clip; its first cell wins).
pub fn hit_cells() -> impl Iterator<Item = usize> {
    (0..KEYS).filter(|&i| selectable(i) && !(0..i).any(|j| key_name(j) == key_name(i)))
}

/// The game's cursor move from `c` (wrap mod 50, skipping cells of `c`'s
/// own character and the empty cells). `None` when `c` is off the keyboard.
pub fn step(c: usize, m: Move) -> Option<usize> {
    let c0 = key_char(c)?;
    let delta: i32 = match m {
        Move::Left => -1,
        Move::Right => 1,
        Move::Up => -(COLS as i32),
        Move::Down => COLS as i32,
    };
    let n = KEYS as i32;
    let mut cur = c as i32;
    for _ in 0..KEYS {
        cur = (cur + delta).rem_euclid(n);
        let ch = key_char(cur as usize)?;
        if ch != c0 && ch != b'n' {
            return Some(cur as usize);
        }
    }
    None
}

/// Whether cells `a` and `b` are the same key (one clip).
pub fn same_key(a: usize, b: usize) -> bool {
    a < KEYS && b < KEYS && key_name(a) == key_name(b)
}

/// Runs of one move: `(move, count)`.
pub type Walk = Vec<(Move, u32)>;

/// A shortest press sequence from cell `from` to key `to` with the game's
/// move rule (BFS).
/// `Some(empty)` when already there; `None` for an unreachable / invalid
/// target.
pub fn walk(from: usize, to: usize) -> Option<Walk> {
    if !selectable(to) || key_char(from).is_none() {
        return None;
    }
    if same_key(from, to) {
        return Some(Vec::new());
    }
    let mut prev: [Option<(usize, Move)>; KEYS] = [None; KEYS];
    let mut seen = [false; KEYS];
    let mut queue = std::collections::VecDeque::new();
    seen[from] = true;
    queue.push_back(from);
    let mut end = None;
    while let Some(c) = queue.pop_front() {
        if same_key(c, to) {
            end = Some(c);
            break;
        }
        for m in MOVES {
            let Some(n) = step(c, m) else { continue };
            if let Some(s) = seen.get_mut(n) {
                if !*s {
                    *s = true;
                    prev[n] = Some((c, m));
                    queue.push_back(n);
                }
            }
        }
    }
    let mut c = end?;
    let mut moves = Vec::new();
    while c != from {
        let (p, m) = prev.get(c).copied().flatten()?;
        moves.push(m);
        c = p;
    }
    moves.reverse();
    let mut runs: Walk = Vec::new();
    for m in moves {
        match runs.last_mut() {
            Some((last, n)) if *last == m => *n += 1,
            _ => runs.push((m, 1)),
        }
    }
    Some(runs)
}

/// One step of the relabel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relabel {
    /// `clip` → frame label `label` (`SetChildFrameLabel`, op 0xF09).
    Label { clip: String, label: &'static str },
    /// Every clip named `clip` (same-name traversal) ← bitmap `bitmap`.
    Bitmap { clip: String, bitmap: String },
}

/// The game's relabel for a cursor move `old` → `new`, in its order
/// (nothing when the cursor did not move).
pub fn relabel(old: usize, new: usize) -> Vec<Relabel> {
    if old == new || old >= KEYS || new >= KEYS {
        return Vec::new();
    }
    vec![
        Relabel::Label {
            clip: key_clip(old),
            label: LABEL_OFF,
        },
        Relabel::Bitmap {
            clip: word_clip(old, false),
            bitmap: word_bitmap(old),
        },
        Relabel::Label {
            clip: key_clip(new),
            label: LABEL_ON,
        },
        Relabel::Bitmap {
            clip: word_clip(new, true),
            bitmap: word_bitmap(new),
        },
    ]
}

/// What a keyboard tap does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyPlan {
    /// Cursor write + relabel + START (or START alone when the cursor is
    /// on the key already).
    Instant {
        key: usize,
    },
    /// Paced presses, then START.
    Walk {
        moves: Walk,
    },
    Ignore,
}

/// The plan for a tap on key `key` with the cursor at `cursor`
/// (`instant` = the cursor write and relabel are available).
pub fn plan_key(cursor: Option<usize>, key: usize, instant: bool) -> KeyPlan {
    if !selectable(key) {
        return KeyPlan::Ignore;
    }
    if instant {
        return KeyPlan::Instant { key };
    }
    match cursor.and_then(|c| walk(c, key)) {
        Some(moves) => KeyPlan::Walk { moves },
        None => KeyPlan::Ignore,
    }
}

/// Keys waiting to be typed, per side, oldest first.
pub const TYPE_QUEUE_CAP: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct TypeQueue {
    keys: [Vec<usize>; 2],
}

impl TypeQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue `key` for `side`; false when full (the tap is dropped).
    pub fn push(&mut self, side: usize, key: usize) -> bool {
        match self.keys.get_mut(side) {
            Some(q) if q.len() < TYPE_QUEUE_CAP => {
                q.push(key);
                true
            }
            _ => false,
        }
    }

    /// The next key for `side` once its previous press is released
    /// (`idle`).
    pub fn pop_ready(&mut self, side: usize, idle: bool) -> Option<usize> {
        let q = self.keys.get_mut(side)?;
        if !idle || q.is_empty() {
            return None;
        }
        Some(q.remove(0))
    }

    pub fn is_empty(&self, side: usize) -> bool {
        self.keys.get(side).is_none_or(|q| q.is_empty())
    }

    pub fn clear(&mut self, side: usize) {
        if let Some(q) = self.keys.get_mut(side) {
            q.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_shape() {
        assert_eq!(KEY_CHARS.len(), 50);
        for (i, w) in KEY_WORDS.iter().enumerate() {
            let c = KEY_CHARS[i];
            assert_eq!(w.is_none(), matches!(c, b'n' | b'b' | b'e'), "cell {i}");
        }
        assert_eq!(KEY_CHARS[46], b' ');
        assert_eq!(KEY_WORDS[46], Some("blank"));
    }

    #[test]
    fn key_names_match_the_game() {
        assert_eq!(key_name(0), "01");
        assert_eq!(key_name(9), "10");
        assert_eq!(key_name(46), "47");
        assert_eq!(key_name(47), "_back");
        assert_eq!(key_name(48), "_decision");
        assert_eq!(key_name(49), "_decision");
        assert_eq!(key_clip(25), "keyboard_usr/key26_usr");
        assert_eq!(word_clip(30, true), "keyboard_usr/key31_usr/word_on");
        assert_eq!(word_clip(47, false), "keyboard_usr/key_back_usr/word_off");
        assert_eq!(word_bitmap(0), "sceawi_name_key_word_a");
        assert_eq!(word_bitmap(44), "sceawi_name_key_word_hyphen");
        assert_eq!(word_bitmap(48), "sceawi_name_key_word_(null)");
    }

    #[test]
    fn hit_cells_skip_empty_and_shared_cells() {
        let cells: Vec<usize> = hit_cells().collect();
        assert_eq!(cells.len(), 50 - 4 - 1);
        assert!(!cells.contains(&26) && !cells.contains(&29));
        assert!(cells.contains(&48) && !cells.contains(&49));
        assert!(cells.contains(&47) && cells.contains(&46));
    }

    #[test]
    fn step_wraps_and_skips() {
        // Plain moves.
        assert_eq!(step(0, Move::Right), Some(1));
        assert_eq!(step(5, Move::Down), Some(15));
        // Wrap mod 50.
        assert_eq!(step(0, Move::Left), Some(49));
        assert_eq!(step(3, Move::Up), Some(43));
        assert_eq!(step(45, Move::Down), Some(5));
        // The empty cells are skipped (Z → '0', 'n' row).
        assert_eq!(step(25, Move::Right), Some(30));
        assert_eq!(step(30, Move::Left), Some(25));
        assert_eq!(step(16, Move::Down), Some(36)); // 26 is empty → 36
                                                    // The decide key's two cells are one key.
        assert_eq!(step(48, Move::Right), Some(0)); // 49 = same char
        assert_eq!(step(49, Move::Left), Some(47));
        assert_eq!(step(38, Move::Down), Some(48));
        assert_eq!(step(39, Move::Down), Some(49));
        assert_eq!(step(50, Move::Left), None);
    }

    #[test]
    fn walk_is_shortest_on_the_game_rule() {
        assert_eq!(walk(0, 0), Some(vec![]));
        assert_eq!(walk(0, 2), Some(vec![(Move::Right, 2)]));
        assert_eq!(walk(0, 49), Some(vec![(Move::Left, 1)]));
        // The decide key from 48 or 49 is the same key.
        assert_eq!(walk(49, 48), Some(vec![]));
        assert_eq!(walk(0, 20), Some(vec![(Move::Down, 2)]));
        // Empty targets are refused.
        assert_eq!(walk(0, 27), None);
        // Every key is reachable from every cell within a short walk, and
        // replaying the walk with `step` lands on the target key.
        for from in (0..KEYS).filter(|&c| selectable(c)) {
            for to in hit_cells() {
                let w = walk(from, to).expect("reachable");
                let presses: u32 = w.iter().map(|(_, n)| n).sum();
                assert!(presses <= 8, "{from} -> {to}: {presses}");
                let mut c = from;
                for (m, n) in &w {
                    for _ in 0..*n {
                        c = step(c, *m).unwrap();
                    }
                }
                assert!(same_key(c, to), "{from} -> {to} landed on {c}");
            }
        }
    }

    #[test]
    fn relabel_mirrors_the_game_order() {
        assert!(relabel(3, 3).is_empty());
        let r = relabel(0, 47);
        assert_eq!(
            r,
            vec![
                Relabel::Label {
                    clip: "keyboard_usr/key01_usr".into(),
                    label: LABEL_OFF
                },
                Relabel::Bitmap {
                    clip: "keyboard_usr/key01_usr/word_off".into(),
                    bitmap: "sceawi_name_key_word_a".into()
                },
                Relabel::Label {
                    clip: "keyboard_usr/key_back_usr".into(),
                    label: LABEL_ON
                },
                Relabel::Bitmap {
                    clip: "keyboard_usr/key_back_usr/word_on".into(),
                    bitmap: "sceawi_name_key_word_(null)".into()
                },
            ]
        );
        // 48 → 49 relabels the one decide clip off then on, as the game does.
        assert_eq!(relabel(48, 49).len(), 4);
        assert!(relabel(0, 50).is_empty());
    }

    #[test]
    fn plan_instant_walk_ignore() {
        assert_eq!(plan_key(Some(0), 5, true), KeyPlan::Instant { key: 5 });
        assert_eq!(plan_key(None, 5, true), KeyPlan::Instant { key: 5 });
        let KeyPlan::Walk { moves } = plan_key(Some(0), 5, false) else {
            panic!("walk expected");
        };
        assert_eq!(moves.iter().map(|(_, n)| n).sum::<u32>(), 5);
        assert_eq!(plan_key(Some(5), 5, false), KeyPlan::Walk { moves: vec![] });
        assert_eq!(plan_key(None, 5, false), KeyPlan::Ignore);
        assert_eq!(plan_key(Some(0), 28, true), KeyPlan::Ignore);
        assert_eq!(plan_key(Some(0), 50, true), KeyPlan::Ignore);
    }

    #[test]
    fn type_queue_orders_and_waits() {
        let mut q = TypeQueue::new();
        assert!(q.push(0, 1));
        assert!(q.push(0, 2));
        assert!(q.is_empty(1));
        assert_eq!(q.pop_ready(0, false), None);
        assert_eq!(q.pop_ready(0, true), Some(1));
        assert_eq!(q.pop_ready(0, true), Some(2));
        assert_eq!(q.pop_ready(0, true), None);
        for k in 0..TYPE_QUEUE_CAP {
            assert!(q.push(1, k));
        }
        assert!(!q.push(1, 9));
        q.clear(1);
        assert!(q.is_empty(1));
        assert!(!q.push(2, 0));
    }
}
