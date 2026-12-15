//! Language select's decisions (design R56, A6; research C §4).
//!
//! The window (`LanguageWindowActor`, scene 42) shows up to three language
//! clips `lang1_usr` … `lang3_usr` (the game's `language_names` table,
//! checked by `derive_entry_select`); clip `i` is item `i` of the region's
//! list, shown only while `i < count`, and the selected one shows its
//! `…/ef` effect clip. `lang_select_switch` steps the selection by one,
//! clamped (no wrap), so a jump from `current` to `target` is
//! `|target - current|` steps one way ([`steps_to`]); the instant path
//! makes them all in one frame, the fallback walks with LEFT / RIGHT.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::select_taps::{inside, Rect};

/// Languages a window shows at most.
pub const MAX_LANGS: usize = 3;
/// The item clips, by item index.
pub const ITEM_CLIPS: [&str; MAX_LANGS] = ["lang1_usr", "lang2_usr", "lang3_usr"];
/// The selection's effect clips, by item index.
pub const EFFECT_CLIPS: [&str; MAX_LANGS] = ["lang1_usr/ef", "lang2_usr/ef", "lang3_usr/ef"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Towards item 0 (the game's direction 1, menu LEFT).
    Back,
    /// Towards the last item (direction 2, menu RIGHT).
    Forward,
}

/// The steps from `current` to `target` among `count` items (`None` = no
/// move, or an index out of range).
pub fn steps_to(current: usize, target: usize, count: usize) -> Option<(Step, u32)> {
    let count = count.min(MAX_LANGS);
    if current >= count || target >= count || current == target {
        return None;
    }
    let n = u32::try_from(current.abs_diff(target)).ok()?;
    Some((
        if target > current {
            Step::Forward
        } else {
            Step::Back
        },
        n,
    ))
}

/// The item under `(x, y)`: `rects[i]` is item `i`'s drawn clip (`None` =
/// hidden), only items below `count` count.
pub fn hit(rects: &[Option<Rect>], count: usize, x: f32, y: f32) -> Option<usize> {
    rects
        .iter()
        .take(count.min(MAX_LANGS))
        .enumerate()
        .rev()
        .find(|(_, r)| r.is_some_and(|r| inside(r, x, y)))
        .map(|(i, _)| i)
}

/// The selection read from the effect clips (fallback when the index field
/// is not derived): the one visible effect among the shown items.
pub fn current_from_effects(effects: &[Option<bool>], count: usize) -> Option<usize> {
    let lit: Vec<usize> = effects
        .iter()
        .take(count.min(MAX_LANGS))
        .enumerate()
        .filter(|(_, v)| **v == Some(true))
        .map(|(i, _)| i)
        .collect();
    match lit.as_slice() {
        [i] => Some(*i),
        _ => None,
    }
}

/// Items shown, from the item clips' visibility (fallback count): the
/// leading run of visible clips.
pub fn count_from_items(visible: &[Option<bool>]) -> usize {
    visible
        .iter()
        .take(MAX_LANGS)
        .take_while(|v| **v == Some(true))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_between_items() {
        assert_eq!(steps_to(0, 1, 3), Some((Step::Forward, 1)));
        assert_eq!(steps_to(0, 2, 3), Some((Step::Forward, 2)));
        assert_eq!(steps_to(2, 0, 3), Some((Step::Back, 2)));
        assert_eq!(steps_to(1, 0, 2), Some((Step::Back, 1)));
        assert_eq!(steps_to(1, 1, 3), None);
        assert_eq!(steps_to(0, 2, 2), None);
        assert_eq!(steps_to(3, 0, 3), None);
        assert_eq!(steps_to(0, 3, 9), None, "never past the third clip");
    }

    fn r(x0: f32) -> Option<Rect> {
        Some((x0, 300.0, x0 + 300.0, 420.0))
    }

    #[test]
    fn hit_only_shown_items() {
        let rects = [r(100.0), r(500.0), r(900.0)];
        assert_eq!(hit(&rects, 3, 150.0, 350.0), Some(0));
        assert_eq!(hit(&rects, 3, 950.0, 350.0), Some(2));
        assert_eq!(hit(&rects, 2, 950.0, 350.0), None);
        assert_eq!(hit(&rects, 3, 450.0, 350.0), None);
        assert_eq!(hit(&[None, r(500.0)], 2, 550.0, 350.0), Some(1));
        assert_eq!(hit(&rects, 3, 150.0, 500.0), None);
    }

    #[test]
    fn effects_give_the_selection() {
        assert_eq!(
            current_from_effects(&[Some(false), Some(true), Some(false)], 3),
            Some(1)
        );
        assert_eq!(current_from_effects(&[Some(true), Some(true)], 2), None);
        assert_eq!(current_from_effects(&[None, None, None], 3), None);
        // A lit effect beyond the shown items does not count.
        assert_eq!(
            current_from_effects(&[Some(false), Some(false), Some(true)], 2),
            None
        );
    }

    #[test]
    fn count_is_the_leading_visible_run() {
        assert_eq!(count_from_items(&[Some(true), Some(true), Some(false)]), 2);
        assert_eq!(count_from_items(&[Some(true), Some(true), Some(true)]), 3);
        assert_eq!(count_from_items(&[None, Some(true)]), 0);
    }

    #[test]
    fn clip_tables_agree() {
        for (item, ef) in ITEM_CLIPS.iter().zip(EFFECT_CLIPS) {
            assert_eq!(format!("{item}/ef"), ef);
        }
    }
}
