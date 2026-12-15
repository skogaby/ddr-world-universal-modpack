//! e-amusement entry's decisions (design R60–R62, R66; sweep G-P1-2,
//! G-P1-3, G-P1-5; research F §1.2).
//!
//! **Window.** Each `EAmEntryWindowActor` serves one side and polls only
//! that side's pad; a touch acts on the window of its screen half
//! ([`window_side`]) and only for that side (never a bot phantom side).
//!
//! **Steps.** The window's step id is the ark entry-flow scene of its pad
//! ([`step_kind`]; the numbering is fingerprinted per build by
//! `core::entry_steps`):
//! - login options (`EAPASS_WAIT`, 20260224+): in its options sub-state a
//!   tap on an enabled `LoginCard` focuses it, a tap on the focused card is
//!   START (the controller runs R44 through `select_taps`); in the reader
//!   prompt / 2D-code sub-states a tap does nothing and a two-finger tap /
//!   right-click is DOWN = cancel (G-P1-2);
//! - the 20250805 login prompt (no cards): own-half tap = START = play as
//!   guest (G-P1-3);
//! - NOENTRY (the window of a side that has not entered): own-half tap =
//!   START (G-P1-5);
//! - sign-up vs transfer, the agreement: tap an option = its LEFT / RIGHT
//!   press, tap the focused option = START (R62) — the agreement's START
//!   only for a focused YES or an explicit tap on the focused NO, never
//!   from a tap elsewhere; while the game's focus cannot be read, the
//!   option this controller last pressed counts as focused;
//! - advance steps (transfer info, entry guide, credit ready, PASELI, mode
//!   select popups / league reports, game-mode save result, terminate
//!   guides, connection errors, takeover): own-half tap = START (R66);
//! - PIN steps: a tap on the card-number text = START (the game shows the
//!   whole card number; G-P2-5) — the digits, CLEAR and CANCEL are the
//!   touch pad's (`pad`, R70); elsewhere nothing;
//! - dancer name (R72, G-P1-4): in the keyboard sub-state a tap on a key
//!   types it ([`plan_name`]; the controller runs `keyboard_walk`), in the
//!   confirm window's sub-state an own-half tap is START; the caution and
//!   the name check take no touch;
//! - region (R73): the controller runs `region_walk`;
//! - clip, network, title and filler steps: nothing.
//!
//! **START pacing (R66).** One START per side every
//! [`START_INTERVAL_MS`], never queued: a tap while a press for that side
//! is still in flight is dropped ([`StartLimiter`]), so taps cannot pile up
//! behind the game's network waits.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// The screen halves' boundary.
pub const HALF_X: f32 = 640.0;
/// Minimum time between two STARTs of one side.
pub const START_INTERVAL_MS: u64 = 500;

/// Step ids (ark entry-flow scenes; pinned against `core::entry_steps` in
/// the controller).
pub const ID_NOENTRY: u32 = 0;
pub const ID_EAPASS_WAIT: u32 = 1;
pub const ID_NEW_PASS_SELECT: u32 = 4;
pub const ID_TRANSFER: u32 = 5;
pub const ID_NEW_PIN: u32 = 6;
pub const ID_ENTRY_GUIDE: u32 = 9;
pub const ID_PIN: u32 = 10;
pub const ID_AGREEMENT: u32 = 14;
pub const ID_DANCER_NAME: u32 = 63;
pub const ID_REGION: u32 = 64;
/// Steps that wait for START (or time out): R66.
pub const ADVANCE_IDS: [u32; 25] = [
    ID_TRANSFER,
    ID_ENTRY_GUIDE,
    18, // CREDIT_READY
    19, // PASELI check
    20, // PASELI result (caution)
    21, // MODESELECT (league window, e-amusement popups, league status)
    22,
    27, // GAMEMODE (save result, guide)
    39, // e-pass terminate guides
    40,
    41,
    42, // connection / id errors
    43,
    44,
    45,
    46,
    47,
    48, // PASELI results
    49,
    50,
    54, // id error
    58, // connection errors
    59,
    62, // takeover complete
    67, // heavy traffic
];

/// What a step does with touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    NoEntry,
    /// The login options / reader / 2D-code step (20260224+).
    Login,
    /// The 20250805 login prompt (START = guest).
    LegacyLogin,
    SignUpOrTransfer,
    Agreement,
    Advance,
    /// PIN steps (Step 19).
    Pin,
    /// The dancer-name keyboard and its confirm window (Step 20).
    Name,
    /// The region select (Step 20).
    Region,
    /// Nothing to do by touch.
    Inert,
}

/// The kind of step `id` (`live` = it runs a step of its own on this
/// build; `legacy_login` = the build has the 20250805 login prompt).
pub fn step_kind(id: u32, live: bool, legacy_login: bool) -> StepKind {
    if !live {
        return StepKind::Inert;
    }
    match id {
        ID_NOENTRY => StepKind::NoEntry,
        ID_EAPASS_WAIT if legacy_login => StepKind::LegacyLogin,
        ID_EAPASS_WAIT => StepKind::Login,
        ID_NEW_PASS_SELECT => StepKind::SignUpOrTransfer,
        ID_AGREEMENT => StepKind::Agreement,
        ID_NEW_PIN | ID_PIN => StepKind::Pin,
        ID_DANCER_NAME => StepKind::Name,
        ID_REGION => StepKind::Region,
        _ if ADVANCE_IDS.contains(&id) => StepKind::Advance,
        _ => StepKind::Inert,
    }
}

/// The side whose window a touch at canvas `x` acts on (`bot` = phantom
/// sides, never touched).
pub fn window_side(x: f32, bot: [bool; 2]) -> Option<usize> {
    let side = usize::from(x >= HALF_X);
    (!bot.get(side).copied().unwrap_or(true)).then_some(side)
}

/// One of a two-choice step's options: the LEFT one (sign up / YES) or the
/// RIGHT one (transfer / NO).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    First,
    Second,
}

/// A two-choice step's focus as the game shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Neither,
    On(Choice),
    /// Not readable on this build / right now.
    Unknown,
}

/// The sign-up / transfer choice field (0 none, 1 sign up, 2 transfer).
pub fn signup_focus(choice: Option<i32>) -> Focus {
    match choice {
        Some(0) => Focus::Neither,
        Some(1) => Focus::On(Choice::First),
        Some(2) => Focus::On(Choice::Second),
        _ => Focus::Unknown,
    }
}

/// What a tap hit inside its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Nothing,
    Card {
        index: usize,
        enabled: bool,
    },
    Option(Choice),
    /// The PIN step's card-number text.
    CardNumber,
}

/// Why a touch does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NoWindow,
    /// A step without touch (yet).
    Inert,
    /// The reader prompt / 2D-code wait: only cancel acts.
    ReaderWait,
    /// Not on an option / card.
    NoTarget,
    DisabledCard,
    /// Not a gesture this step uses.
    NoGesture,
}

/// What a touch does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Ignore(Why),
    /// START for the window's side (through [`StartLimiter`]).
    Start,
    /// The option's press (LEFT for `First`, RIGHT for `Second`).
    Press(Choice),
    /// DOWN (the reader / 2D-code cancel).
    Down,
    /// A login card: the controller's commit rule picks focus or START.
    Card(usize),
}

/// The plan for a tap on `target` in a window at step `kind`
/// (`in_options` = the login step shows its cards; `focus` = the
/// two-choice focus; `pressed` = the option this controller last pressed
/// on this step visit, the stand-in for an unreadable focus).
pub fn plan_tap(
    kind: StepKind,
    in_options: bool,
    target: Target,
    focus: Focus,
    pressed: Option<Choice>,
) -> Act {
    match kind {
        StepKind::NoEntry | StepKind::LegacyLogin | StepKind::Advance => Act::Start,
        StepKind::Login if !in_options => Act::Ignore(Why::ReaderWait),
        StepKind::Login => match target {
            Target::Card {
                index,
                enabled: true,
            } => Act::Card(index),
            Target::Card { .. } => Act::Ignore(Why::DisabledCard),
            _ => Act::Ignore(Why::NoTarget),
        },
        StepKind::SignUpOrTransfer | StepKind::Agreement => match target {
            Target::Option(c) => {
                let focused = match focus {
                    Focus::On(f) => f == c,
                    Focus::Neither => false,
                    Focus::Unknown => pressed == Some(c),
                };
                if focused {
                    Act::Start
                } else {
                    Act::Press(c)
                }
            }
            _ => Act::Ignore(Why::NoTarget),
        },
        StepKind::Pin => match target {
            Target::CardNumber => Act::Start,
            _ => Act::Ignore(Why::NoTarget),
        },
        // Their own planners: `plan_name`, `region_walk`.
        StepKind::Name | StepKind::Region | StepKind::Inert => Act::Ignore(Why::Inert),
    }
}

/// The dancer-name step's sub-state, as far as touch cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameSub {
    /// The keyboard (START types the key under the cursor).
    Keyboard,
    /// The confirm window (START accepts).
    Confirm,
    /// The caution wait, the name check, the hand-over.
    Other,
}

/// What a tap on the dancer-name step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameAct {
    Ignore(Why),
    /// START for the window's side (through [`StartLimiter`]).
    Start,
    /// Type keyboard cell `k`.
    Key(usize),
}

/// The plan for a tap at the dancer-name step (`key` = the keyboard cell
/// hit; `active` = the window takes input).
pub fn plan_name(sub: NameSub, active: bool, key: Option<usize>) -> NameAct {
    if !active {
        return NameAct::Ignore(Why::Inert);
    }
    match (sub, key) {
        (NameSub::Confirm, _) => NameAct::Start,
        (NameSub::Keyboard, Some(k)) => NameAct::Key(k),
        (NameSub::Keyboard, None) => NameAct::Ignore(Why::NoTarget),
        (NameSub::Other, _) => NameAct::Ignore(Why::Inert),
    }
}

/// The plan for a two-finger tap / right-click (the secondary gesture).
pub fn plan_secondary(kind: StepKind, in_options: bool) -> Act {
    match kind {
        StepKind::Login if !in_options => Act::Down,
        _ => Act::Ignore(Why::NoGesture),
    }
}

/// Which half of `rect` (`(x0, y0, x1, y1)`) `x` is in: the agreement's
/// one YES / NO clip, YES on the left (its LEFT press).
pub fn half_choice(rect: (f32, f32, f32, f32), x: f32, y: f32) -> Option<Choice> {
    let (x0, y0, x1, y1) = rect;
    if !(x >= x0 && x < x1 && y >= y0 && y < y1) {
        return None;
    }
    Some(if x < (x0 + x1) * 0.5 {
        Choice::First
    } else {
        Choice::Second
    })
}

/// R66's START pacing: one per side every [`START_INTERVAL_MS`], only
/// while that side has no press in flight, never queued.
#[derive(Clone, Copy, Debug, Default)]
pub struct StartLimiter {
    last: [Option<u64>; 2],
}

impl StartLimiter {
    pub const fn new() -> Self {
        Self { last: [None; 2] }
    }

    /// Whether a START for `side` may go now (`idle` = no press of that
    /// side in flight); records it when it may.
    pub fn try_start(&mut self, side: usize, now_ms: u64, idle: bool) -> bool {
        let Some(last) = self.last.get_mut(side) else {
            return false;
        };
        if !idle || last.is_some_and(|t| now_ms.saturating_sub(t) < START_INTERVAL_MS) {
            return false;
        }
        *last = Some(now_ms);
        true
    }
}

/// The option each side last pressed, for the step visit it was pressed
/// in (a new step or sub-state forgets it).
#[derive(Clone, Copy, Debug, Default)]
pub struct PressMemory {
    slots: [Option<((u32, u32), Choice)>; 2],
}

impl PressMemory {
    pub const fn new() -> Self {
        Self { slots: [None; 2] }
    }

    /// The option `side` last pressed during step `visit` (`(step, sub)`).
    pub fn get(&self, side: usize, visit: (u32, u32)) -> Option<Choice> {
        match self.slots.get(side).copied().flatten() {
            Some((v, c)) if v == visit => Some(c),
            _ => None,
        }
    }

    pub fn set(&mut self, side: usize, visit: (u32, u32), c: Choice) {
        if let Some(s) = self.slots.get_mut(side) {
            *s = Some((visit, c));
        }
    }

    pub fn clear(&mut self) {
        self.slots = [None; 2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_kinds() {
        assert_eq!(step_kind(0, true, false), StepKind::NoEntry);
        assert_eq!(step_kind(1, true, false), StepKind::Login);
        assert_eq!(step_kind(1, true, true), StepKind::LegacyLogin);
        assert_eq!(step_kind(4, true, false), StepKind::SignUpOrTransfer);
        assert_eq!(step_kind(5, true, false), StepKind::Advance);
        // 20250805: the new-pass steps are filler.
        assert_eq!(step_kind(4, false, true), StepKind::Inert);
        assert_eq!(step_kind(5, false, true), StepKind::Inert);
        assert_eq!(step_kind(6, true, false), StepKind::Pin);
        assert_eq!(step_kind(10, true, false), StepKind::Pin);
        assert_eq!(step_kind(14, true, false), StepKind::Agreement);
        assert_eq!(step_kind(63, true, false), StepKind::Name);
        assert_eq!(step_kind(64, true, false), StepKind::Region);
        for id in [
            9, 18, 19, 20, 21, 22, 27, 39, 40, 41, 42, 47, 48, 50, 54, 58, 59, 62, 67,
        ] {
            assert_eq!(step_kind(id, true, false), StepKind::Advance, "id {id}");
        }
        // Clip / network / title / close steps and the filler.
        for id in [
            2, 3, 7, 8, 11, 12, 13, 15, 16, 17, 23, 38, 60, 61, 65, 66, 68, 999,
        ] {
            assert_eq!(step_kind(id, true, false), StepKind::Inert, "id {id}");
        }
        assert_eq!(step_kind(18, false, false), StepKind::Inert);
        assert!(!ADVANCE_IDS.contains(&68));
    }

    #[test]
    fn window_by_half_never_a_bot() {
        assert_eq!(window_side(100.0, [false, false]), Some(0));
        assert_eq!(window_side(639.9, [false, false]), Some(0));
        assert_eq!(window_side(640.0, [false, false]), Some(1));
        assert_eq!(window_side(1200.0, [false, true]), None);
        assert_eq!(window_side(100.0, [true, false]), None);
    }

    #[test]
    fn advance_noentry_legacy_tap_anywhere_is_start() {
        for kind in [StepKind::Advance, StepKind::NoEntry, StepKind::LegacyLogin] {
            assert_eq!(
                plan_tap(kind, false, Target::Nothing, Focus::Unknown, None),
                Act::Start
            );
            assert_eq!(plan_secondary(kind, false), Act::Ignore(Why::NoGesture));
        }
    }

    #[test]
    fn login_cards_and_reader_wait() {
        let card = |index, enabled| Target::Card { index, enabled };
        assert_eq!(
            plan_tap(StepKind::Login, true, card(2, true), Focus::Unknown, None),
            Act::Card(2)
        );
        assert_eq!(
            plan_tap(StepKind::Login, true, card(1, false), Focus::Unknown, None),
            Act::Ignore(Why::DisabledCard)
        );
        assert_eq!(
            plan_tap(StepKind::Login, true, Target::Nothing, Focus::Unknown, None),
            Act::Ignore(Why::NoTarget)
        );
        // Reader prompt / 2D code: a tap does nothing, cancel is DOWN.
        assert_eq!(
            plan_tap(StepKind::Login, false, card(0, true), Focus::Unknown, None),
            Act::Ignore(Why::ReaderWait)
        );
        assert_eq!(plan_secondary(StepKind::Login, false), Act::Down);
        assert_eq!(
            plan_secondary(StepKind::Login, true),
            Act::Ignore(Why::NoGesture)
        );
    }

    #[test]
    fn two_choice_focus_then_commit() {
        let yes = Target::Option(Choice::First);
        let no = Target::Option(Choice::Second);
        for kind in [StepKind::SignUpOrTransfer, StepKind::Agreement] {
            // Nothing focused: the tap is the option's press.
            assert_eq!(
                plan_tap(kind, false, yes, Focus::Neither, None),
                Act::Press(Choice::First)
            );
            assert_eq!(
                plan_tap(kind, false, no, Focus::Neither, None),
                Act::Press(Choice::Second)
            );
            // The focused option commits; the other one moves the focus.
            assert_eq!(
                plan_tap(kind, false, yes, Focus::On(Choice::First), None),
                Act::Start
            );
            assert_eq!(
                plan_tap(kind, false, no, Focus::On(Choice::First), None),
                Act::Press(Choice::Second)
            );
            // Never from a tap elsewhere.
            assert_eq!(
                plan_tap(kind, false, Target::Nothing, Focus::On(Choice::First), None),
                Act::Ignore(Why::NoTarget)
            );
        }
    }

    #[test]
    fn agreement_start_rules() {
        let k = StepKind::Agreement;
        let yes = Target::Option(Choice::First);
        let no = Target::Option(Choice::Second);
        // NO focused, tap YES: LEFT, never START.
        assert_eq!(
            plan_tap(k, false, yes, Focus::On(Choice::Second), None),
            Act::Press(Choice::First)
        );
        // An explicit tap on the focused NO answers NO.
        assert_eq!(
            plan_tap(k, false, no, Focus::On(Choice::Second), None),
            Act::Start
        );
        // Unreadable focus: the option last pressed stands in.
        assert_eq!(
            plan_tap(k, false, yes, Focus::Unknown, None),
            Act::Press(Choice::First)
        );
        assert_eq!(
            plan_tap(k, false, yes, Focus::Unknown, Some(Choice::First)),
            Act::Start
        );
        assert_eq!(
            plan_tap(k, false, no, Focus::Unknown, Some(Choice::First)),
            Act::Press(Choice::Second)
        );
        // A readable focus wins over the memory.
        assert_eq!(
            plan_tap(k, false, yes, Focus::Neither, Some(Choice::First)),
            Act::Press(Choice::First)
        );
    }

    #[test]
    fn pin_card_number_is_start() {
        let k = StepKind::Pin;
        assert_eq!(
            plan_tap(k, false, Target::CardNumber, Focus::Unknown, None),
            Act::Start
        );
        assert_eq!(
            plan_tap(k, false, Target::Nothing, Focus::Unknown, None),
            Act::Ignore(Why::NoTarget)
        );
        assert_eq!(plan_secondary(k, false), Act::Ignore(Why::NoGesture));
        // The card number means nothing on other steps.
        for kind in [StepKind::Name, StepKind::Region, StepKind::Inert] {
            assert_eq!(
                plan_tap(kind, false, Target::CardNumber, Focus::Unknown, None),
                Act::Ignore(Why::Inert)
            );
        }
        assert_eq!(
            plan_tap(
                StepKind::Agreement,
                false,
                Target::CardNumber,
                Focus::Unknown,
                None
            ),
            Act::Ignore(Why::NoTarget)
        );
    }

    #[test]
    fn profile_inert_ignore_touch() {
        for kind in [StepKind::Name, StepKind::Region, StepKind::Inert] {
            assert_eq!(
                plan_tap(
                    kind,
                    false,
                    Target::Option(Choice::First),
                    Focus::Unknown,
                    None
                ),
                Act::Ignore(Why::Inert)
            );
            assert_eq!(plan_secondary(kind, false), Act::Ignore(Why::NoGesture));
        }
    }

    #[test]
    fn name_step_plans() {
        // The confirm window: any own-half tap accepts (G-P1-4).
        assert_eq!(plan_name(NameSub::Confirm, true, None), NameAct::Start);
        assert_eq!(plan_name(NameSub::Confirm, true, Some(3)), NameAct::Start);
        // The keyboard: keys type, elsewhere nothing.
        assert_eq!(plan_name(NameSub::Keyboard, true, Some(7)), NameAct::Key(7));
        assert_eq!(
            plan_name(NameSub::Keyboard, true, None),
            NameAct::Ignore(Why::NoTarget)
        );
        // The caution / name check, or an inactive window: nothing.
        assert_eq!(
            plan_name(NameSub::Other, true, Some(7)),
            NameAct::Ignore(Why::Inert)
        );
        assert_eq!(
            plan_name(NameSub::Keyboard, false, Some(7)),
            NameAct::Ignore(Why::Inert)
        );
        assert_eq!(
            plan_name(NameSub::Confirm, false, None),
            NameAct::Ignore(Why::Inert)
        );
    }

    #[test]
    fn signup_focus_from_choice() {
        assert_eq!(signup_focus(Some(0)), Focus::Neither);
        assert_eq!(signup_focus(Some(1)), Focus::On(Choice::First));
        assert_eq!(signup_focus(Some(2)), Focus::On(Choice::Second));
        assert_eq!(signup_focus(Some(7)), Focus::Unknown);
        assert_eq!(signup_focus(None), Focus::Unknown);
    }

    #[test]
    fn agreement_halves() {
        let r = (100.0, 200.0, 300.0, 260.0);
        assert_eq!(half_choice(r, 150.0, 230.0), Some(Choice::First));
        assert_eq!(half_choice(r, 250.0, 230.0), Some(Choice::Second));
        assert_eq!(half_choice(r, 50.0, 230.0), None);
        assert_eq!(half_choice(r, 150.0, 300.0), None);
    }

    #[test]
    fn start_limiter_rate_and_in_flight() {
        let mut l = StartLimiter::new();
        assert!(l.try_start(0, 1000, true));
        // 200 ms later: dropped, never queued.
        assert!(!l.try_start(0, 1200, true));
        // The other side is independent.
        assert!(l.try_start(1, 1200, true));
        // A press still in flight drops the tap.
        assert!(!l.try_start(0, 1600, false));
        assert!(l.try_start(0, 1600, true));
        assert!(!l.try_start(2, 5000, true));
    }

    #[test]
    fn press_memory_is_per_visit() {
        let mut m = PressMemory::new();
        m.set(0, (14, 1), Choice::First);
        assert_eq!(m.get(0, (14, 1)), Some(Choice::First));
        assert_eq!(m.get(1, (14, 1)), None);
        assert_eq!(m.get(0, (14, 0)), None);
        assert_eq!(m.get(0, (4, 1)), None);
        m.clear();
        assert_eq!(m.get(0, (14, 1)), None);
    }
}
