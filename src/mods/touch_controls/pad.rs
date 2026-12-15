//! The per-side touch pad (design R70, R63's PIN keys, R41 / E4; sweep
//! G-P0-2 / G-P2-11, §4.3, §4.7) — the decisions are in
//! [`super::pad_logic`].
//!
//! Owned by the router (one per [`super::router`] state; game thread). Per
//! frame: reads which side's e-amusement entry window is on a PIN step
//! (`ui_tree::eam_windows`, scene 19 only, every [`PIN_READ_MS`]), whether
//! the side's SMX overlay pinpad is shown (`smx_hardware::pinpad_visible`),
//! applies the show / hide rule, appends the visible pads' widgets (all
//! `private`) to the frame's widget list and paces the queued key actions
//! into the actuation queue. The lower hot corner calls [`Pad::toggle`];
//! a tap on a pad widget calls [`Pad::on_widget`].
//!
//! **Look (R80 / R92).** The SMX overlay's button set — HIDE OVERLAY,
//! INSERT CARD, the pinpad — and CLEAR / CANCEL on PIN steps: one column of
//! SMX-style buttons (`pad_logic` over the shared SMX model, the SMX atlas
//! cells via `Body::Smx`, CLEAR / CANCEL its utility cells), at the SMX
//! overlay's scale and opacity — its live values while the overlay runs,
//! else the `smx_hardware` config section's. No gaps: without a card the
//! pinpad takes the card's slot; PIN steps never move anything.
//!
//! Keys: HIDE OVERLAY → hides this side's pad (as the lower hot corner);
//! digits / 00 / the blank decimal key → `request_pinpad_pulse`; INSERT CARD →
//! `request_card_scan` with the side's card id (`touch_controls.p1card` /
//! `p2card`, else `smx_hardware.p1card` / `p2card`; no id → no key);
//! CLEAR → LEFT, CANCEL → START + RIGHT on one poll (PIN steps only);
//! U / D / L / R / START with the operator's `pad_arrows`.
//!
//! **Privacy (R41, E4).** Never logs a key, a digit position or a
//! coordinate; the pad flashes as a whole (`widgets`); while a pad is
//! visible and [`pad_logic::PRIVACY_TAIL_MS`] after, `touch_input` redacts
//! every log line and the feedback visuals are off. Optional
//! `pin_pad_shuffle` reshuffles the digits per PIN step.
//!
//! Degradation: entry derivations missing → no auto-show (the corner
//! toggle still works); SMX atlas missing → touch-atlas keys (one WARN);
//! widget atlas missing too → flat keys without labels.

use crate::log_info;
use crate::mods::smx_hardware;
use crate::services::touch_input;
use crate::services::ui_tree;

use super::actuation::{ActuationCmd, ActuationQueue, MenuButton};
use super::controllers::entry_logic::{self, StepKind};
use super::gates;
use super::pad_logic::{self as logic, ActionPacer, PadAction, PadButton, PadInputs, PadKey};
use super::widgets;
use super::widgets_logic::{Body, Label, SmxCell, WidgetId, WidgetList, WidgetSpec};

/// How often the entry windows are re-read on scene 19.
pub const PIN_READ_MS: u64 = 100;
/// The card-number placeholder clip of a PIN step's body layer (decomp
/// `update_entryflow_*_inputpassword`; body layer = the window's kbLayer).
pub const CARD_NUMBER_CLIP: &str = "cardnumber_info_usr/cardnumber_usr";

/// What the pad needs from the config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadConfig {
    pub shuffle: bool,
    pub arrows: bool,
    /// Parsed card ids per side.
    pub cards: [Option<[u8; 8]>; 2],
    /// The `smx_hardware` section's overlay scale / opacity percent (used
    /// while the SMX overlay itself is not running).
    pub smx_scale_pct: i32,
    pub smx_opacity_pct: i32,
}

impl Default for PadConfig {
    fn default() -> Self {
        Self {
            shuffle: false,
            arrows: false,
            cards: [None; 2],
            smx_scale_pct: logic::DEFAULT_SCALE_PCT,
            smx_opacity_pct: 60,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct PinRead {
    pin: [bool; 2],
    at_ms: Option<u64>,
}

pub struct Pad {
    cfg: PadConfig,
    state: logic::PadState,
    pacers: [ActionPacer; 2],
    pin: PinRead,
    /// The last frame's facts (the corner toggle decides against them).
    inputs: PadInputs,
    visible: [bool; 2],
    /// `(visit, digits)` per side.
    digits: [(u32, [u8; 10]); 2],
    private: bool,
}

fn button(b: PadButton) -> MenuButton {
    match b {
        PadButton::Start => MenuButton::Start,
        PadButton::Up => MenuButton::Up,
        PadButton::Down => MenuButton::Down,
        PadButton::Left => MenuButton::Left,
        PadButton::Right => MenuButton::Right,
    }
}

const DIAMOND: Body = Body::Smx(SmxCell::Menu { diamond: true });

fn art(key: PadKey) -> (Body, Label) {
    match key {
        PadKey::Digit(d) => (Body::Smx(SmxCell::Key(d)), Label::Digit(d)),
        PadKey::DoubleZero => (Body::Smx(SmxCell::Key(10)), Label::DoubleZero),
        PadKey::Decimal => (Body::Smx(SmxCell::Key(11)), Label::None),
        PadKey::InsertCard => (Body::Smx(SmxCell::Card), Label::InsertCard),
        PadKey::Clear => (Body::Smx(SmxCell::Clear), Label::Clear),
        PadKey::Cancel => (Body::Smx(SmxCell::Cancel), Label::Cancel),
        PadKey::Hide => (Body::Smx(SmxCell::Hide), Label::Hide),
        PadKey::Up => (DIAMOND, Label::Up),
        PadKey::Down => (DIAMOND, Label::Down),
        PadKey::Left => (DIAMOND, Label::Left),
        PadKey::Right => (DIAMOND, Label::Right),
        PadKey::Start => (Body::Smx(SmxCell::Menu { diamond: false }), Label::Start),
    }
}

/// A shuffle seed per PIN visit (wall clock nanoseconds, side, visit).
fn seed(side: usize, visit: u32) -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    nanos ^ ((side as u64) << 40) ^ (u64::from(visit) << 20) ^ touch_input::now_ms()
}

impl Pad {
    pub fn new(cfg: PadConfig) -> Self {
        Self {
            cfg,
            state: logic::PadState::new(),
            pacers: Default::default(),
            pin: PinRead::default(),
            inputs: PadInputs::default(),
            visible: [false; 2],
            digits: [(0, logic::FIXED_DIGITS); 2],
            private: false,
        }
    }

    /// Whether the pad corners and pads may act on `scene` (the router's
    /// gate passed with this scene).
    pub fn allowed(scene: Option<i32>) -> bool {
        scene.is_some_and(gates::pads_allowed)
    }

    /// Scene change / mod-menu toggle: queued keys and the PIN read go;
    /// the manual toggles stay.
    pub fn on_reset(&mut self) {
        for p in self.pacers.iter_mut() {
            p.clear();
        }
        self.pin = PinRead::default();
    }

    /// Read the PIN steps (scene 19; throttled).
    fn read_pin(&mut self, scene: i32, now: u64) {
        if scene != gates::EAM_ENTRY {
            self.pin = PinRead::default();
            return;
        }
        if self
            .pin
            .at_ms
            .is_some_and(|t| now.saturating_sub(t) < PIN_READ_MS)
        {
            return;
        }
        let legacy = ui_tree::eam_family().is_some_and(|f| f.login_legacy);
        let mut read = PinRead {
            at_ms: Some(now),
            ..PinRead::default()
        };
        for w in ui_tree::eam_windows() {
            if w.side > 1 || entry_logic::step_kind(w.step, w.live, legacy) != StepKind::Pin {
                continue;
            }
            if let Some(p) = read.pin.get_mut(w.side) {
                *p = true;
            }
        }
        self.pin = read;
    }

    /// Once per frame (router, game thread): `scene` = the gated scene
    /// (`None` = mod menu open / scene unknown), `bot` = phantom sides.
    /// Appends the visible pads to `list`, runs due key actions into
    /// `out`; returns whether redaction must stay on.
    pub fn frame(
        &mut self,
        scene: Option<i32>,
        bot: [bool; 2],
        now: u64,
        list: &mut WidgetList,
        out: &mut ActuationQueue,
    ) -> bool {
        // While the menu is open the last read stands (a scene change
        // clears it through `on_reset`), so a PIN visit survives the menu.
        if let Some(s) = scene {
            self.read_pin(s, now);
        }
        let mut suppressed = [false; 2];
        for (side, s) in suppressed.iter_mut().enumerate() {
            *s = bot.get(side).copied().unwrap_or(true) || smx_hardware::pinpad_visible(side);
        }
        self.inputs = PadInputs {
            allowed: Self::allowed(scene),
            pin: self.pin.pin,
            suppressed,
        };
        let visible = self.state.update(&self.inputs, now);
        for side in 0..2 {
            let shown = visible.get(side).copied().unwrap_or(false);
            if !shown {
                if let Some(p) = self.pacers.get_mut(side) {
                    p.clear();
                }
            }
            if shown != self.visible.get(side).copied().unwrap_or(false) && touch_input::log_input()
            {
                log_info!(
                    "TouchControls: touch pad P{} {}",
                    side + 1,
                    if shown { "shown" } else { "hidden" }
                );
            }
        }
        self.visible = visible;
        let (scale, opacity_pct) = self.smx_look();
        widgets::set_smx_opacity_percent(opacity_pct);
        for side in 0..2 {
            if self.visible.get(side).copied().unwrap_or(false) {
                self.declare(side, scale, list);
            }
            self.run_due(side, now, out);
        }
        self.private = self.state.private(self.visible, now);
        self.private
    }

    fn digits_for(&mut self, side: usize, pin: bool) -> [u8; 10] {
        if !(pin && self.cfg.shuffle) {
            return logic::FIXED_DIGITS;
        }
        let visit = self.state.visits(side);
        let Some(slot) = self.digits.get_mut(side) else {
            return logic::FIXED_DIGITS;
        };
        if slot.0 != visit {
            *slot = (visit, logic::digit_order(Some(seed(side, visit))));
        }
        slot.1
    }

    fn declare(&mut self, side: usize, scale: f32, list: &mut WidgetList) {
        let pin = self.pin.pin.get(side).copied().unwrap_or(false);
        let view = logic::PadView {
            side,
            pin,
            has_card: self.cfg.cards.get(side).is_some_and(Option::is_some),
            arrows: self.cfg.arrows,
            digits: self.digits_for(side, pin),
            scale,
        };
        for (key, rect) in logic::layout(&view) {
            let (body, label) = art(key);
            list.push(
                WidgetSpec::new(logic::widget_id(side, key), rect, body, label)
                    .for_side(side)
                    .private(),
            );
        }
    }

    fn run_due(&mut self, side: usize, now: u64, out: &mut ActuationQueue) {
        let Some(action) = self.pacers.get_mut(side).and_then(|p| p.poll(now)) else {
            return;
        };
        let cmd = match action {
            PadAction::Pinpad(key) => ActuationCmd::PinpadPulse { side, key },
            PadAction::Card => match self.cfg.cards.get(side).copied().flatten() {
                Some(uid) => ActuationCmd::CardScan { side, uid },
                None => return,
            },
            PadAction::Menu(b) => ActuationCmd::MenuPulse {
                side,
                button: button(b),
            },
            PadAction::Combo(a, b) => ActuationCmd::MenuCombo {
                side,
                first: button(a),
                second: button(b),
            },
            // Handled at the tap (`on_widget`), never queued.
            PadAction::Hide => return,
        };
        out.push(cmd);
    }

    /// The SMX overlay's scale factor and opacity percent: its live values
    /// while it runs, else its config section's (the operator-menu cluster
    /// uses them too, R84).
    pub fn smx_look(&self) -> (f32, i32) {
        let (scale_pct, opacity_pct) = if smx_hardware::overlay::is_enabled() {
            (
                smx_hardware::overlay::scale_percent(),
                smx_hardware::overlay::opacity_percent(),
            )
        } else {
            (self.cfg.smx_scale_pct, self.cfg.smx_opacity_pct)
        };
        (logic::scale_of_pct(scale_pct), opacity_pct)
    }

    /// Whether `id` is one of the pad's widgets.
    pub fn owns(id: WidgetId) -> bool {
        logic::decode_id(id).is_some()
    }

    /// A tap on pad widget `id` (still declared this frame).
    pub fn on_widget(&mut self, id: WidgetId, now: u64) {
        let Some((side, key)) = logic::decode_id(id) else {
            return;
        };
        if !self.visible.get(side).copied().unwrap_or(false) {
            return;
        }
        let action = logic::action(key);
        if action == PadAction::Hide {
            let shown = self.state.toggle(side, &self.inputs);
            if let Some(p) = self.pacers.get_mut(side) {
                p.clear();
            }
            if touch_input::log_input() {
                log_info!(
                    "TouchControls: HIDE OVERLAY -> touch pad P{} {}",
                    side + 1,
                    if shown { "on" } else { "off" }
                );
            }
            return;
        }
        if let Some(p) = self.pacers.get_mut(side) {
            // Never says which key (R41).
            if !p.push(action, now) && touch_input::log_input() {
                log_info!("TouchControls: touch pad P{} key dropped", side + 1);
            }
        }
    }

    /// The lower hot corner of `side` fired: toggle its pad.
    pub fn toggle(&mut self, side: usize) {
        let shown = self.state.toggle(side, &self.inputs);
        if touch_input::log_input() {
            log_info!(
                "TouchControls: corner hold -> touch pad P{} {}",
                side + 1,
                if shown { "on" } else { "off" }
            );
        }
    }

    /// Redaction must stay on (a pad visible or its tail).
    pub fn private(&self) -> bool {
        self.private
    }
}
