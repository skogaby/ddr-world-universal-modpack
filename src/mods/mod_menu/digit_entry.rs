//! Typing a number on the pinpad into a menu row — pure
//! (`scripts/validate_online_battle.sh`).
//!
//! While an entry is active it takes the menu's keys: the pinpad types instead of
//! switching tabs or closing the menu.

/// One entry in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigitEntry {
    /// The row's key.
    pub key: String,
    digits: usize,
    typed: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    /// Take the last digit back.
    Delete,
    Start,
    Left,
    /// Up or down: the cursor moves on.
    Leave,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Still typing; show [`DigitEntry::text`].
    Typing,
    /// The new value: all digits, or empty when it was cleared.
    Done(String),
    Cancelled,
}

impl DigitEntry {
    pub fn new(key: String, digits: usize) -> Self {
        DigitEntry {
            key,
            digits,
            typed: String::new(),
        }
    }

    /// Four digits finish by themselves. START before the first one clears the
    /// value; LEFT, or leaving the row, keeps the old one.
    pub fn press(&mut self, key: Key) -> Outcome {
        match key {
            Key::Digit(digit) if digit < 10 => {
                self.typed.push(char::from(b'0' + digit));
                if self.typed.len() >= self.digits {
                    return Outcome::Done(std::mem::take(&mut self.typed));
                }
                Outcome::Typing
            }
            Key::Delete => {
                self.typed.pop();
                Outcome::Typing
            }
            Key::Start if self.typed.is_empty() => Outcome::Done(String::new()),
            Key::Left | Key::Leave => Outcome::Cancelled,
            Key::Start | Key::Digit(_) | Key::Other => Outcome::Typing,
        }
    }

    /// What is typed so far, with a line for each digit to come.
    pub fn text(&self) -> String {
        let missing = self.digits.saturating_sub(self.typed.len());
        let mut text = String::new();
        for c in self.typed.chars().chain(std::iter::repeat_n('_', missing)) {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push(c);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> DigitEntry {
        DigitEntry::new("room".into(), 4)
    }

    #[test]
    fn four_digits_finish() {
        let mut e = entry();
        assert_eq!(e.text(), "_ _ _ _");
        for (digit, text) in [(0, "0 _ _ _"), (0, "0 0 _ _"), (4, "0 0 4 _")] {
            assert_eq!(e.press(Key::Digit(digit)), Outcome::Typing);
            assert_eq!(e.text(), text);
        }
        assert_eq!(e.press(Key::Digit(2)), Outcome::Done("0042".into()));
    }

    #[test]
    fn start_clears_only_before_the_first_digit() {
        assert_eq!(entry().press(Key::Start), Outcome::Done(String::new()));
        let mut e = entry();
        e.press(Key::Digit(1));
        assert_eq!(e.press(Key::Start), Outcome::Typing);
        assert_eq!(e.press(Key::Delete), Outcome::Typing);
        assert_eq!(e.press(Key::Start), Outcome::Done(String::new()));
    }

    #[test]
    fn left_and_leaving_keep_the_old_value() {
        for key in [Key::Left, Key::Leave] {
            let mut e = entry();
            e.press(Key::Digit(1));
            assert_eq!(e.press(key), Outcome::Cancelled);
        }
    }
}
