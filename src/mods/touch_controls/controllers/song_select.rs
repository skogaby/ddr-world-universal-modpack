//! Song select (design §4.3 `song_select.rs`, R21–R24, R26 window
//! detection, R28, R29, R44, R54) — v1 Steps 5–7 and 14: tap / decide,
//! wheel motion (pixel-follow), the difficulty and folder windows.
//!
//! Active while `ui_tree::song_select_view()` resolves (the live sequence
//! is a `SelectMusicSequence`: canonical 25, 47, 49). Each event finds the
//! window receiving input from which of the View's panels is effectively
//! enabled ([`song_select_logic::active_window`]).
//!
//! **Taps** on the music window hit-test the wheel items
//! (`UiClass::is_wheel_item`: song cards, the Back / Filter / Sort headers,
//! Menu, its function cards, the empty-filter card) under the MusicPanel,
//! and are planned with the shared commit rule
//! ([`song_select_logic::WheelTaps`]):
//!
//! - unselected item → `GridSelect` (the game's `find_nearest_valid`;
//!   the highlight, preview and info panel follow at once) plus the
//!   wheel's move sound behind it when the selection moved;
//! - selected item, or the item a tap is still focusing → START for the
//!   attributed side, behind the selection while that is still queued
//!   (a double-tap = "this one, go").
//!
//! **Wheel motion**: the controller requests drag and long press. What a
//! contact landed on — the wheel (music window, inside the MusicPanel's
//! band), the folder carousel (folder window, its cards' band, frame not
//! armed) or a player's difficulty list — is decided at its Down and kept
//! ([`song_select_logic::Presses`], [`song_select_logic::surface_at`]) —
//! the content may scroll under the finger afterwards (the spot rule's
//! lesson).
//!
//! - **Pixel-follow** ([`pixel_drag`], R54): a drag on the wheel (y) or the
//!   carousel (x) moves the cards with the finger from the slop exit; the
//!   selection follows the content item by item; release settles through
//!   the game's easing; a flick coasts first. A touch during a coast stops
//!   it in place and its tap is swallowed (a scroll view's stop).
//! - **Stepped motion** ([`wheel_math`]): the mouse wheel over the wheel
//!   (rows) or the carousel (columns: vertical wheel away = left,
//!   horizontal wheel right = right), and the drag / fling when the follow
//!   fields did not derive on this build (Step 6 rows; D32 columns): every
//!   pitch of travel selects the nearest selectable item of the adjacent
//!   row / column, a fast release keeps stepping with growing gaps. Steps
//!   are planned in [`Controller::tick`] from the live item rectangles, at
//!   most one per frame, each a `GridSelect` + move / switch sound.
//! - **Difficulty lists** (D34): a vertical drag on a player's list steps
//!   that player one difficulty per slot pitch (UP/DOWN through the tap
//!   targets' step-and-verify pacing, the game's own slide per step), a
//!   flick with the same decaying schedule, the wheel one per notch —
//!   clamped to the list; no pixel-follow (one Flash clip).
//!
//! Motion stops on a new contact, a scene change (router reset), another
//! window (overlay / difficulty / folder / armed frame), the end of a
//! non-wrapping list, or a dropped step (busy window). The first
//! music-card row pitch is logged once per boot.
//!
//! **Shortcuts:** a long press on the wheel holds START 700 ms (the game's
//! own long START opens the options overlay, R24); a right click presses
//! pinpad 7 (back) on the music, folder and difficulty windows when
//! `right_click_back` (R28); a two-finger tap (R11a, requested in every
//! song-select shape set) does the same whatever `right_click_back` says —
//! that setting is about the mouse button, and the two-finger tap is
//! touch's back.
//!
//! **Difficulty window** (R25): a tap on a player's slot (AFP clips — see
//! `song_select_clips`) moves that player there with UP/DOWN; a tap on the
//! player's current slot readies them (START). Planned by
//! [`song_select_panels::DifficultyTargets`] one re-evaluated action per
//! frame from the slot the panel currently draws as selected; taps are
//! ignored while the panel swallows input (`is_active`, 0.3 s after open).
//!
//! **Ten-key legend** (R26): a tap on a side panel's legend key presses
//! that side's pinpad key (`00` = key 10), in the music, folder and
//! difficulty windows; the game ignores keys that are unavailable.
//!
//! **Folder window** (R27): a tap on an unselected FolderCard (its rect cut
//! to the drawn card) selects it with the game's `find_nearest_valid` plus
//! FolderPanel's switch sound; a tap on the selected card (or a quick
//! double-tap, same commit and spot rules as the wheel) presses START.
//! While the FolderFrame's confirmation dialog is armed it is modal: the
//! cards ignore taps, a tap presses START (confirm the shown choice) and a
//! horizontal swipe presses LEFT / RIGHT (the controller requests swipes
//! only then).
//!
//! **Overlays** (v2): while an overlay panel is the effectively enabled one,
//! every event goes to its handler — the options overlay to
//! [`options`] (R50), the filter to [`filter`] (R51), stage skip to
//! [`super::stage_skip`] (R53) — and the wheel's own state for a contact
//! that ends there is dropped.
//!
//! **Sort bar** (R52): a tap on the SortCard's bottom bar (ALL MUSIC: the
//! zero-height "Sort" row draws its current-sort label at y 650 under the
//! wheel) presses pinpad 3 (the game's sort step) for the attributed side. Hit-testing starts at the
//! MusicPanel with one frame budget: the ALL MUSIC wheel's ~1500 off-screen
//! card slots are skipped without a node visit (`ui_tree::walk`).
//!
//! Traces (`log_input`) carry no coordinates; scene 19 never reaches this
//! controller (R41).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::log_info;
use crate::services::input_manager;
use crate::services::touch_input::gesture::{Direction, SecondaryBy};
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::ui_tree::{self, Budget, NodeRef, UiClass};

use super::super::actuation::{
    ActuationCmd, ActuationQueue, AfterCond, CmdId, CmdState, GridTarget, MenuButton, Outcome,
};
use super::super::attribution;
use super::filter::{self, FilterOverlay};
use super::options::{self, OptionsOverlay};
use super::overlay_logic;
use super::pixel_drag::{GridKind, PixelDrag, Tick};
use super::pixel_drag_math::Axis;
use super::song_select_clips as clips;
use super::song_select_logic::{
    self as logic, Area, Dep, PanelKind, Press, Presses, Surface, TapInfo, TapPlan, WheelHit,
    WheelTaps, Window,
};
use super::song_select_panels::{
    self as panels, Btn, DifStep, DifTapPlan, DifficultyTargets, FrameGesture,
};
use super::song_select_special::{self as special, Special};
use super::stage_skip::StageSkipOverlay;
use super::wheel_math::{self, RowItem, RowStep, WheelMotion};
use super::{Controller, FrameContext, WidgetId, WidgetList};

/// A wheel item's identity: (grid pointer, child slot).
type ItemKey = (usize, usize);

/// START held by a long press on the wheel (R24).
const LONG_PRESS_START_MS: u32 = 700;
/// Pinpad key of the ten-key legend's "back" (R28).
const BACK_PINPAD_KEY: usize = 7;
/// Grid slots read on each side of the current item when planning a step
/// (a row is ≤ 3 items; headers, fillers and blanks are one slot each).
const STEP_WINDOW: usize = 8;

const SHAPES: ShapeSet = ShapeSet {
    drag: true,
    long_press: true,
    swipe: false,
    double_tap: false,
    two_finger_tap: true,
};

/// While the folder confirmation dialog is armed: taps, swipes and the
/// two-finger back.
const FRAME_SHAPES: ShapeSet = ShapeSet {
    drag: false,
    long_press: false,
    swipe: true,
    double_tap: false,
    two_finger_tap: true,
};

/// An overlay without its own shapes: taps and the two-finger back.
const OVERLAY_SHAPES: ShapeSet = ShapeSet {
    drag: false,
    long_press: false,
    swipe: false,
    double_tap: false,
    two_finger_tap: true,
};

/// Pinpad key of the game's sort step (R52).
const SORT_PINPAD_KEY: usize = 3;
/// Minimum time between two Sort-bar presses of one side (each re-sorts
/// and relayouts the wheel).
const SORT_INTERVAL_MS: u64 = 600;
/// Wheel slots searched for the SortCard (it follows the header rows).
const SORT_SEARCH_SLOTS: usize = 8;

/// Minimum time between two frame STARTs of one side.
const FRAME_START_INTERVAL_MS: u64 = 500;

/// The row pitch has been logged this boot.
static PITCH_LOGGED: AtomicBool = AtomicBool::new(false);
/// The window seen by the last tick (the outline diagnostic reads it).
static WINDOW_NOW: AtomicU8 = AtomicU8::new(0);

fn window_code(w: Window) -> u8 {
    match w {
        Window::None => 0,
        Window::Music => 1,
        Window::Folder => 2,
        Window::Difficulty => 3,
        Window::Overlay => 4,
        Window::DanEntrance => 5,
    }
}

fn window_from_code(c: u8) -> Window {
    match c {
        1 => Window::Music,
        2 => Window::Folder,
        3 => Window::Difficulty,
        4 => Window::Overlay,
        5 => Window::DanEntrance,
        _ => Window::None,
    }
}

/// The View's window panels.
#[derive(Clone, Copy, Debug, Default)]
struct Panels {
    music: Option<NodeRef>,
    folder: Option<NodeRef>,
    difficulty: Option<NodeRef>,
    /// The Grade folder's dan entrance (in the difficulty panel's slot).
    entrance: Option<NodeRef>,
    /// The effectively enabled overlay panel and its class.
    overlay: Option<(UiClass, NodeRef)>,
}

pub struct SongSelect {
    taps: WheelTaps<ItemKey>,
    presses: Presses,
    /// Row-stepped wheel motion: the mouse wheel, and the drag / fling when
    /// pixel-follow is unavailable (Step 6).
    motion: WheelMotion,
    /// The contact whose drag is in progress, what it drags, and whether
    /// [`PixelDrag`] follows it.
    drag: Option<(u32, Surface, bool)>,
    /// The last row step's selection command.
    last_step: Option<CmdId>,
    /// Pixel-follow drag of the wheel or the folder carousel (R54).
    pixel: PixelDrag,
    /// Column-stepped folder carousel motion: the mouse wheels, and the
    /// drag / fling when pixel-follow is unavailable (D32).
    carousel: WheelMotion,
    carousel_last_step: Option<CmdId>,
    /// Per-side difficulty list motion (D34) and the slot it stepped to.
    dif_motion: [WheelMotion; 2],
    dif_at: [Option<usize>; 2],
    /// The folder carousel's tap state.
    folder_taps: WheelTaps<ItemKey>,
    /// Difficulty-window targets per side.
    difficulty: DifficultyTargets,
    /// The press command of each side's current difficulty action.
    difficulty_cmd: [Option<CmdId>; 2],
    /// The window seen by the last tick.
    window: Window,
    /// The folder confirmation dialog is armed (last tick).
    frame_armed: bool,
    frame_start_ms: [Option<u64>; 2],
    /// The contact pressing an element and the element's rectangle (the
    /// feedback press highlight, R37).
    press: Option<(u32, Area)>,
    /// The overlay seen by the last tick (its class).
    overlay: Option<UiClass>,
    /// The overlays' handlers (R50, R51, R53).
    options: OptionsOverlay,
    filter: FilterOverlay,
    stage_skip: StageSkipOverlay,
    /// The last Sort-bar press per side (R52).
    sort_ms: [Option<u64>; 2],
    /// Step 23: Galaxy Brave / Grade folders, the BACK widget, option row,
    /// side items, folder confirmation buttons.
    special: Special,
}

impl SongSelect {
    pub fn new() -> Self {
        Self {
            taps: WheelTaps::new(),
            presses: Presses::new(),
            motion: WheelMotion::new(),
            drag: None,
            last_step: None,
            pixel: PixelDrag::new(),
            carousel: WheelMotion::new(),
            carousel_last_step: None,
            dif_motion: [WheelMotion::new(); 2],
            dif_at: [None; 2],
            folder_taps: WheelTaps::new(),
            difficulty: DifficultyTargets::new(),
            difficulty_cmd: [None; 2],
            window: Window::None,
            frame_armed: false,
            frame_start_ms: [None; 2],
            press: None,
            overlay: None,
            options: OptionsOverlay::new(),
            filter: FilterOverlay::new(),
            stage_skip: StageSkipOverlay::new(),
            sort_ms: [None; 2],
            special: Special::new(),
        }
    }

    /// A tap on the Sort bar (R52): pinpad 3 for the attributed side.
    /// `false` when the bar is not under the tap.
    fn sort_tap(
        &mut self,
        music: Option<NodeRef>,
        tap: TapInfo,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) -> bool {
        let Some(area) = music.and_then(sort_bar) else {
            return false;
        };
        if !logic_contains(area, tap.at) {
            return false;
        }
        let Some(side) = tap.side else {
            return true;
        };
        let Some(last) = self.sort_ms.get_mut(side) else {
            return true;
        };
        if last.is_some_and(|t| ctx.now_ms.saturating_sub(t) < SORT_INTERVAL_MS) {
            trace(format_args!("sort tap ignored (too soon)"));
            return true;
        }
        *last = Some(ctx.now_ms);
        self.stop_motion();
        self.taps.forget_focus();
        out.push(ActuationCmd::PinpadPulse {
            side,
            key: SORT_PINPAD_KEY,
        });
        trace(format_args!("sort bar: P{} pinpad 3", side + 1));
        true
    }

    fn reset_overlays(&mut self) {
        self.options.reset();
        self.filter.reset();
        self.stage_skip.reset();
    }

    /// The enabled overlay panel now, when an overlay owns input.
    fn overlay_now(&self) -> Option<(UiClass, NodeRef)> {
        let (window, p) = window_of(ui_tree::song_select_view()?);
        if window == Window::Overlay {
            p.overlay
        } else {
            None
        }
    }

    /// Hand `ev` to the overlay's handler (v2: R50–R53). `false` when no
    /// overlay owns input.
    fn delegate(&mut self, ev: &TouchEvent, ctx: &FrameContext, out: &mut ActuationQueue) -> bool {
        let Some((class, panel)) = self.overlay_now() else {
            return false;
        };
        // This screen's own state for a contact that ends on the overlay.
        if matches!(
            ev,
            TouchEvent::Tap { .. }
                | TouchEvent::DragEnd { .. }
                | TouchEvent::Swipe { .. }
                | TouchEvent::Cancel { .. }
        ) {
            if let Some(c) = ev.contact() {
                self.on_contact_cancel(c);
            }
        }
        match class {
            UiClass::OptionPanel => self.options.on_event(panel, ev, ctx, out),
            UiClass::FilterPanel => self.filter.on_event(panel, ev, ctx, out),
            UiClass::StageSkipPanel => self.stage_skip.on_event(panel, ev, ctx, out),
            _ => {
                if matches!(ev, TouchEvent::Tap { .. }) {
                    trace(format_args!(
                        "tap ignored ({} has no touch handler)",
                        class.name()
                    ));
                }
            }
        }
        true
    }

    /// A contact's press ended (lift, drag, cancel, long press).
    fn end_press(&mut self, contact: u32) {
        if self.press.is_some_and(|(c, _)| c == contact) {
            self.press = None;
        }
    }

    /// The rectangle of the element a Down at `(x, y)` presses: the wheel
    /// item, folder card or difficulty slot a tap there would act on, else
    /// a ten-key legend key of a playing side.
    fn press_rect(&self, x: f64, y: f64, ctx: &FrameContext) -> Option<Area> {
        let view = ui_tree::song_select_view()?;
        let (window, p) = window_of(view);
        let now = ctx.now_ms;
        let armed = window == Window::Folder && p.folder.is_some_and(frame_armed);
        if let Some(r) = self
            .special
            .press_rect(window, p.music, armed, (x, y), false, ctx)
        {
            return Some(r);
        }
        let element = match window {
            Window::Music => p
                .music
                .and_then(sort_bar)
                .filter(|a| logic_contains(*a, (x, y)))
                .or_else(|| p.music.and_then(|m| wheel_hit(m, x, y)).map(|h| h.0.rect)),
            Window::Folder => {
                let folder = p.folder?;
                if frame_armed(folder) {
                    return None;
                }
                folder_hit(folder, x, y).map(|h| h.0.rect)
            }
            Window::Difficulty => {
                let slots = clips::with_cache(|c| c.slots(now)).unwrap_or_default();
                panels::area_hit(&slots, (x, y))
                    .filter(|(owner, _, _)| ctx.sides.is_human(*owner))
                    .map(|(_, _, r)| r)
            }
            Window::DanEntrance => None,
            Window::Overlay | Window::None => return None,
        };
        element
            .or_else(|| {
                let keys = clips::with_cache(|c| c.tenkeys(now)).unwrap_or_default();
                panels::area_hit(&keys, (x, y))
                    .filter(|(owner, _, _)| ctx.sides.is_human(*owner))
                    .map(|(_, _, r)| r)
            })
            .or_else(|| {
                self.special
                    .press_rect(window, p.music, armed, (x, y), true, ctx)
            })
    }

    /// Stop every motion (the pixel-follow restores the game's rate).
    fn stop_motion(&mut self) {
        self.motion.cancel();
        self.drag = None;
        self.last_step = None;
        self.pixel.end("motion stopped");
        self.carousel.cancel();
        self.carousel_last_step = None;
        for m in self.dif_motion.iter_mut() {
            m.cancel();
        }
        self.dif_at = [None; 2];
    }

    fn motion_idle(&self) -> bool {
        self.motion.is_idle()
            && !self.pixel.holding()
            && self.carousel.is_idle()
            && self.dif_motion.iter().all(|m| m.is_idle())
    }

    /// What a contact at `(x, y)` lands on now.
    fn surface_now(&self, x: f64, y: f64, now: u64) -> Surface {
        let Some(view) = ui_tree::song_select_view() else {
            return Surface::None;
        };
        let (window, p) = window_of(view);
        let armed = window == Window::Folder && p.folder.is_some_and(frame_armed);
        let carousel = match window {
            Window::Folder => p.folder.and_then(folder_grid).and_then(carousel_band),
            _ => None,
        };
        let lists = if window == Window::Difficulty {
            let slots = clips::with_cache(|c| c.slots(now)).unwrap_or_default();
            [
                panels::side_list_area(&slots, 0),
                panels::side_list_area(&slots, 1),
            ]
        } else {
            [None, None]
        };
        logic::surface_at(window, band_of(p.music), carousel, armed, lists, (x, y))
    }

    fn on_down(&mut self, contact: u32, x: f32, y: f32, ctx: &FrameContext) {
        let now = ctx.now_ms;
        // A new contact stops a fling and any rows in flight; a pixel coast
        // stops where it is until this contact ends or drags.
        let frozen = self.pixel.touch_down(contact, now);
        if !self.motion_idle() && !frozen {
            trace(format_args!("motion stopped (new contact)"));
        }
        if frozen {
            self.motion.cancel();
            self.drag = None;
        } else {
            self.stop_motion();
        }
        let surface = self.surface_now(f64::from(x), f64::from(y), now);
        // A touch that stopped a coast selects nothing: no press shown.
        self.press = if frozen {
            None
        } else {
            self.press_rect(f64::from(x), f64::from(y), ctx)
                .map(|r| (contact, r))
        };
        self.presses.down(Press {
            contact,
            down_ms: now,
            surface,
        });
    }

    /// The contact that stopped a pixel coast ended: settle, and swallow
    /// its tap / long press (a touch that stops a scroll does not select).
    fn stopped_scroll(&mut self, contact: u32) -> bool {
        if self.pixel.contact_ended(contact) {
            self.presses.end(contact);
            self.taps.forget_focus();
            self.folder_taps.forget_focus();
            trace(format_args!("tap stopped the scroll"));
            return true;
        }
        false
    }

    fn on_tap(
        &mut self,
        contact: u32,
        x: f32,
        y: f32,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let now = ctx.now_ms;
        self.end_press(contact);
        if self.stopped_scroll(contact) {
            return;
        }
        let down = self.presses.end(contact).map_or(now, |p| p.down_ms);
        let Some(view) = ui_tree::song_select_view() else {
            return;
        };
        let (window, p) = window_of(view);
        let tap = TapInfo {
            at: (f64::from(x), f64::from(y)),
            side: attribution::attribute(ctx.sides, None, x),
            down_ms: down,
            now_ms: now,
        };
        let armed = window == Window::Folder && p.folder.is_some_and(frame_armed);
        if self.special.on_tap(
            window,
            p.music,
            p.entrance,
            p.difficulty,
            armed,
            false,
            tap,
            ctx,
            out,
        ) {
            self.stop_motion();
            self.taps.forget_focus();
            self.folder_taps.forget_focus();
            return;
        }
        match (window, p.folder, p.difficulty) {
            (Window::Folder, Some(folder), _) => return self.folder_tap(folder, tap, ctx, out),
            (Window::Difficulty, _, Some(panel)) => {
                if self.difficulty_tap(panel, tap, ctx, out) {
                    return;
                }
                if !self.legend_tap(tap, ctx, out) && !self.side_tap(window, tap, ctx, out) {
                    trace(format_args!("tap ignored (no slot or legend key)"));
                }
                return;
            }
            (Window::DanEntrance, _, _) => {
                if !self.legend_tap(tap, ctx, out) && !self.side_tap(window, tap, ctx, out) {
                    trace(format_args!("tap ignored (no dan entrance button)"));
                }
                return;
            }
            _ => {}
        }
        if window == Window::Music && self.sort_tap(p.music, tap, ctx, out) {
            return;
        }
        let hit = if window == Window::Music {
            p.music
                .and_then(|panel| wheel_hit(panel, f64::from(x), f64::from(y)))
        } else {
            None
        };
        if hit.is_none()
            && window == Window::Music
            && (self.legend_tap(tap, ctx, out) || self.side_tap(window, tap, ctx, out))
        {
            return;
        }
        let plan = self
            .taps
            .plan(window, hit.map(|h| h.0), tap, |id| match out.state(id) {
                CmdState::Queued => Dep::Queued,
                CmdState::Ran(o) => Dep::Ran { ok: o.succeeded() },
                CmdState::Unknown => Dep::Unknown,
            });
        // A Select of the spot-rule item (not the card under the finger)
        // has no fresh target: it is already the pending selection.
        let hit = hit.filter(|h| match plan {
            TapPlan::Select { item } => h.0.item == item,
            _ => true,
        });
        match (plan, hit) {
            (TapPlan::Select { item }, Some((_, target))) => {
                let id = push_select(out, target);
                self.taps.selected(item, id, now);
                trace(format_args!("select [{}]", target.index));
            }
            (TapPlan::Commit { side, behind }, _) => {
                let start = ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                };
                let cmd = match behind {
                    Some(id) => ActuationCmd::After {
                        id,
                        when: AfterCond::Succeeded,
                        then: Box::new(start),
                    },
                    None => start,
                };
                out.push(cmd);
                trace(format_args!(
                    "commit P{} START{}",
                    side + 1,
                    if behind.is_some() {
                        " (behind the selection)"
                    } else {
                        ""
                    }
                ));
            }
            (TapPlan::Ignore(why), _) => trace(format_args!("tap ignored ({:?})", why)),
            (TapPlan::Select { item }, None) => self.taps.selected(item, None, now),
        }
    }

    fn on_drag_start(&mut self, contact: u32, ctx: &FrameContext) {
        self.end_press(contact);
        let surface = self.presses.surface(contact);
        let view = ui_tree::song_select_view();
        let panels = view.map(|v| window_of(v).1).unwrap_or_default();
        match surface {
            Surface::None => {
                self.pixel.contact_ended(contact);
                trace(format_args!("drag ignored (began off the wheel)"));
            }
            Surface::Wheel => {
                let grid = panels.music.and_then(ui_tree::music_panel_grid);
                let pixel = PixelDrag::available()
                    && grid.is_some_and(|g| self.pixel.begin(g, GridKind::Wheel));
                if !pixel {
                    self.pixel.end("stepped drag");
                    self.motion.drag_start();
                    self.last_step = None;
                }
                self.drag = Some((contact, surface, pixel));
                trace(format_args!(
                    "drag on the wheel ({})",
                    if pixel { "pixel" } else { "row steps" }
                ));
            }
            Surface::Carousel => {
                let grid = panels.folder.and_then(folder_grid);
                let pixel = PixelDrag::available()
                    && grid.is_some_and(|g| self.pixel.begin(g, GridKind::Carousel));
                if !pixel {
                    self.pixel.end("stepped drag");
                    self.carousel.drag_start();
                    self.carousel_last_step = None;
                }
                self.drag = Some((contact, surface, pixel));
                trace(format_args!(
                    "drag on the folder carousel ({})",
                    if pixel { "pixel" } else { "column steps" }
                ));
            }
            Surface::DifficultyList(side) => {
                self.pixel.end("difficulty drag");
                if !ctx.sides.is_human(side) {
                    trace(format_args!(
                        "difficulty drag ignored (P{} not playing)",
                        side + 1
                    ));
                    return;
                }
                if let Some(m) = self.dif_motion.get_mut(side) {
                    m.drag_start();
                }
                if let Some(a) = self.dif_at.get_mut(side) {
                    *a = None;
                }
                self.drag = Some((contact, surface, false));
                trace(format_args!("drag on the P{} difficulty list", side + 1));
            }
        }
    }

    fn on_drag(&mut self, contact: u32, delta: (f32, f32)) {
        let Some((c, surface, pixel)) = self.drag else {
            return;
        };
        if c != contact {
            return;
        }
        let d = (f64::from(delta.0), f64::from(delta.1));
        match (surface, pixel) {
            (_, true) => self.pixel.drag(d),
            (Surface::Wheel, false) => self.motion.drag(d.1),
            (Surface::Carousel, false) => self.carousel.drag(d.0),
            (Surface::DifficultyList(side), _) => {
                if let Some(m) = self.dif_motion.get_mut(side) {
                    m.drag(d.1);
                }
            }
            (Surface::None, false) => {}
        }
    }

    fn on_drag_end(&mut self, contact: u32, velocity: (f32, f32), now: u64) {
        self.end_press(contact);
        self.presses.end(contact);
        self.pixel.contact_ended(contact);
        let Some((c, surface, pixel)) = self.drag else {
            return;
        };
        if c != contact {
            return;
        }
        self.drag = None;
        let fling_min = f64::from(touch_input::params().fling_min);
        let v = (f64::from(velocity.0), f64::from(velocity.1));
        match (surface, pixel) {
            (_, true) => self.pixel.release(v, fling_min, now),
            (Surface::Wheel, false) => self.motion.drag_end(v.1, fling_min, now),
            (Surface::Carousel, false) => self.carousel.drag_end(v.0, fling_min, now),
            (Surface::DifficultyList(side), _) => {
                if let Some(m) = self.dif_motion.get_mut(side) {
                    m.drag_end(v.1, fling_min, now);
                }
            }
            (Surface::None, false) => {}
        }
        if velocity != (0.0, 0.0) {
            trace(format_args!(
                "fling ({:.0}, {:.0}) px/s",
                velocity.0, velocity.1
            ));
        }
    }

    /// A Swipe / Cancel ended the contact: its drag stops (no fling).
    fn on_contact_cancel(&mut self, contact: u32) {
        self.end_press(contact);
        self.presses.end(contact);
        self.pixel.contact_ended(contact);
        if self.drag.is_some_and(|(c, _, _)| c == contact) {
            self.stop_motion();
        }
    }

    fn on_long_press(
        &mut self,
        contact: u32,
        x: f32,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        self.end_press(contact);
        if self.pixel.stopped_by(contact) {
            trace(format_args!("long press ignored (stopped the scroll)"));
            return;
        }
        if !self.presses.on_wheel(contact) {
            trace(format_args!("long press ignored (began off the wheel)"));
            return;
        }
        let window = ui_tree::song_select_view().map_or(Window::None, |v| window_of(v).0);
        if window != Window::Music {
            trace(format_args!("long press ignored ({:?})", window));
            return;
        }
        let Some(side) = attribution::attribute(ctx.sides, None, x) else {
            trace(format_args!("long press ignored (no side)"));
            return;
        };
        self.stop_motion();
        self.taps.forget_focus();
        out.push(ActuationCmd::MenuHold {
            side,
            button: MenuButton::Start,
            ms: LONG_PRESS_START_MS,
        });
        trace(format_args!("long press: P{} START hold", side + 1));
    }

    /// Mouse wheel `rows` (vertical, + = away from the user) or horizontal
    /// wheel columns (`horizontal`, + = right) at `(x, y)`.
    fn on_scroll(&mut self, x: f32, y: f32, n: i32, horizontal: bool, ctx: &FrameContext) {
        let surface = self.surface_now(f64::from(x), f64::from(y), ctx.now_ms);
        // Wheel motion is stepped: a pixel drag / coast hands back first.
        if surface != Surface::None {
            self.pixel.end("wheel");
        }
        match (surface, horizontal) {
            (Surface::Wheel, false) => {
                self.motion.wheel(n);
                trace(format_args!("wheel rows={}", n));
            }
            (Surface::Carousel, _) => {
                // Vertical: away = earlier (left); horizontal: right = later.
                self.carousel
                    .wheel(if horizontal { n.saturating_neg() } else { n });
                trace(format_args!(
                    "folder {} {}",
                    if horizontal { "hwheel" } else { "wheel" },
                    n
                ));
            }
            (Surface::DifficultyList(side), false) if ctx.sides.is_human(side) => {
                if let Some(m) = self.dif_motion.get_mut(side) {
                    if m.is_idle() {
                        if let Some(a) = self.dif_at.get_mut(side) {
                            *a = None;
                        }
                    }
                    m.wheel(n);
                }
                trace(format_args!("difficulty P{} wheel {}", side + 1, n));
            }
            _ => trace(format_args!(
                "{} ignored (not over a list)",
                if horizontal { "hwheel" } else { "wheel" }
            )),
        }
    }

    fn on_secondary(
        &mut self,
        x: f32,
        by: SecondaryBy,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let what = match by {
            SecondaryBy::RightClick => "right click",
            SecondaryBy::TwoFingerTap => "two-finger tap",
        };
        if by == SecondaryBy::RightClick && !super::super::right_click_back() {
            return;
        }
        let window = ui_tree::song_select_view().map_or(Window::None, |v| window_of(v).0);
        if !matches!(window, Window::Music | Window::Folder | Window::Difficulty) {
            trace(format_args!("{} ignored ({:?})", what, window));
            return;
        }
        let Some(side) = attribution::attribute(ctx.sides, None, x) else {
            return;
        };
        self.stop_motion();
        self.taps.forget_focus();
        out.push(ActuationCmd::PinpadPulse {
            side,
            key: BACK_PINPAD_KEY,
        });
        trace(format_args!("{}: P{} back", what, side + 1));
    }

    /// A tap on a side-panel item (Step 23: header / closed item → pinpad 1,
    /// rival → pinpad 0). `false` when none is under the tap.
    fn side_tap(
        &mut self,
        window: Window,
        tap: TapInfo,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) -> bool {
        let taken = self
            .special
            .on_tap(window, None, None, None, false, true, tap, ctx, out);
        if taken {
            self.stop_motion();
            self.taps.forget_focus();
            self.folder_taps.forget_focus();
        }
        taken
    }

    /// A tap on a ten-key legend key: that side's pinpad key. `false`
    /// when no visible key is under the tap.
    fn legend_tap(&mut self, tap: TapInfo, ctx: &FrameContext, out: &mut ActuationQueue) -> bool {
        let keys = clips::with_cache(|c| c.tenkeys(ctx.now_ms)).unwrap_or_default();
        let Some((owner, key, _)) = panels::area_hit(&keys, tap.at) else {
            return false;
        };
        let side = attribution::attribute(ctx.sides, Some(owner), tap.at.0 as f32)
            .filter(|s| ctx.sides.is_human(*s));
        let Some(side) = side else {
            trace(format_args!(
                "legend tap ignored (P{} not playing)",
                owner + 1
            ));
            return true;
        };
        self.stop_motion();
        self.taps.forget_focus();
        self.folder_taps.forget_focus();
        out.push(ActuationCmd::PinpadPulse { side, key });
        trace(format_args!(
            "legend P{} key {}",
            side + 1,
            legend_name(key)
        ));
        true
    }

    /// A tap in the difficulty window; `false` when it hit no slot.
    fn difficulty_tap(
        &mut self,
        panel: NodeRef,
        tap: TapInfo,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) -> bool {
        let now = ctx.now_ms;
        let slots = clips::with_cache(|c| c.slots(now)).unwrap_or_default();
        let Some((owner, hit_slot, rect)) = panels::area_hit(&slots, tap.at) else {
            return false;
        };
        if ui_tree::difficulty_panel_active(panel) == Some(false) {
            trace(format_args!(
                "difficulty tap ignored (panel not taking input)"
            ));
            return true;
        }
        let side = attribution::attribute(ctx.sides, Some(owner), tap.at.0 as f32)
            .filter(|s| ctx.sides.is_human(*s));
        let Some(side) = side else {
            trace(format_args!(
                "difficulty tap ignored (P{} not playing)",
                owner + 1
            ));
            return true;
        };
        let cur = clips::with_cache(|c| c.current_slot(side, now)).flatten();
        let (slot, plan) =
            self.difficulty
                .tap_at(side, hit_slot, rect, tap.at, cur, tap.down_ms, now);
        trace(format_args!(
            "difficulty P{} slot {} (current {:?}) -> {:?}",
            side + 1,
            slot,
            cur,
            plan
        ));
        if plan == DifTapPlan::Ready {
            out.push(ActuationCmd::MenuPulse {
                side,
                button: MenuButton::Start,
            });
        }
        true
    }

    /// Drive the difficulty targets: at most one action per side.
    fn drive_difficulty(&mut self, panel: Option<NodeRef>, now: u64, out: &mut ActuationQueue) {
        for side in 0..2 {
            if !self.difficulty.moving(side) {
                continue;
            }
            let Some(cmd) = self.difficulty_cmd.get(side).copied() else {
                continue;
            };
            match cmd.map(|id| out.state(id)) {
                Some(CmdState::Queued) => continue,
                Some(CmdState::Ran(Outcome::Dropped)) => {
                    trace(format_args!("difficulty P{} press refused", side + 1));
                    self.difficulty.drop_target(side);
                    self.set_difficulty_cmd(side, None);
                    continue;
                }
                _ => {}
            }
            if panel.and_then(ui_tree::difficulty_panel_active) == Some(false) {
                // Presses would be swallowed: wait (the deadline still holds).
                continue;
            }
            let cur = clips::with_cache(|c| c.current_slot(side, now)).flatten();
            let idle = input_manager::menu_requests_idle(side);
            let Some((step, ready)) = self.difficulty.next(side, cur, idle, now) else {
                continue;
            };
            match step {
                DifStep::Press { button, count } => {
                    let button = menu_button(button);
                    let cmd = if count <= 1 {
                        ActuationCmd::MenuPulse { side, button }
                    } else {
                        ActuationCmd::MenuSteps {
                            side,
                            button,
                            count,
                        }
                    };
                    let id = out.push_tracked(cmd);
                    self.set_difficulty_cmd(side, id);
                    trace(format_args!(
                        "difficulty P{} {:?} x{} (current {:?})",
                        side + 1,
                        button,
                        count,
                        cur
                    ));
                }
                DifStep::Reached => {
                    self.set_difficulty_cmd(side, None);
                    if ready {
                        out.push(ActuationCmd::MenuPulse {
                            side,
                            button: MenuButton::Start,
                        });
                    }
                    trace(format_args!(
                        "difficulty P{} at slot {:?}{}",
                        side + 1,
                        cur,
                        if ready { ", ready" } else { "" }
                    ));
                }
                DifStep::GaveUp => {
                    self.set_difficulty_cmd(side, None);
                    trace(format_args!(
                        "difficulty P{} target dropped (current {:?})",
                        side + 1,
                        cur
                    ));
                }
            }
        }
    }

    fn set_difficulty_cmd(&mut self, side: usize, id: Option<CmdId>) {
        if let Some(c) = self.difficulty_cmd.get_mut(side) {
            *c = id;
        }
    }

    /// A tap in the folder window.
    fn folder_tap(
        &mut self,
        folder: NodeRef,
        tap: TapInfo,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        if frame_armed(folder) {
            self.frame_gesture(FrameGesture::Tap, tap.at.0 as f32, ctx, out);
            return;
        }
        let hit = folder_hit(folder, tap.at.0, tap.at.1);
        if hit.is_none()
            && (self.legend_tap(tap, ctx, out) || self.side_tap(Window::Folder, tap, ctx, out))
        {
            return;
        }
        let plan = self.folder_taps.plan_in(
            Window::Folder,
            Window::Folder,
            hit.map(|h| h.0),
            tap,
            |id| match out.state(id) {
                CmdState::Queued => Dep::Queued,
                CmdState::Ran(o) => Dep::Ran { ok: o.succeeded() },
                CmdState::Unknown => Dep::Unknown,
            },
        );
        let hit = hit.filter(|h| match plan {
            TapPlan::Select { item } => h.0.item == item,
            _ => true,
        });
        match (plan, hit) {
            (TapPlan::Select { item }, Some((_, target))) => {
                let id = push_folder_select(out, target);
                self.folder_taps.selected(item, id, ctx.now_ms);
                trace(format_args!("folder select [{}]", target.index));
            }
            (TapPlan::Select { item }, None) => self.folder_taps.selected(item, None, ctx.now_ms),
            (TapPlan::Commit { side, behind }, _) => {
                let start = ActuationCmd::MenuPulse {
                    side,
                    button: MenuButton::Start,
                };
                out.push(match behind {
                    Some(id) => ActuationCmd::After {
                        id,
                        when: AfterCond::Succeeded,
                        then: Box::new(start),
                    },
                    None => start,
                });
                trace(format_args!("folder commit P{} START", side + 1));
            }
            (TapPlan::Ignore(why), _) => trace(format_args!("folder tap ignored ({:?})", why)),
        }
    }

    /// A tap or swipe on the armed folder confirmation dialog.
    fn frame_gesture(
        &mut self,
        g: FrameGesture,
        x: f32,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let Some(button) = panels::frame_action(g) else {
            return;
        };
        let Some(side) = attribution::attribute(ctx.sides, None, x) else {
            trace(format_args!("frame {:?} ignored (no side)", g));
            return;
        };
        if button == Btn::Start {
            let Some(last) = self.frame_start_ms.get_mut(side) else {
                return;
            };
            if last.is_some_and(|t| ctx.now_ms.saturating_sub(t) < FRAME_START_INTERVAL_MS) {
                trace(format_args!("frame START ignored (too soon)"));
                return;
            }
            *last = Some(ctx.now_ms);
        }
        out.push(ActuationCmd::MenuPulse {
            side,
            button: menu_button(button),
        });
        trace(format_args!("frame {:?} -> P{} {:?}", g, side + 1, button));
    }

    fn on_swipe(
        &mut self,
        start_x: f32,
        dir: Direction,
        ctx: &FrameContext,
        out: &mut ActuationQueue,
    ) {
        let Some(view) = ui_tree::song_select_view() else {
            return;
        };
        let (window, p) = window_of(view);
        let armed = window == Window::Folder && p.folder.is_some_and(frame_armed);
        if !armed {
            trace(format_args!("swipe ignored (no armed folder frame)"));
            return;
        }
        let g = match dir {
            Direction::Left => FrameGesture::SwipeLeft,
            Direction::Right => FrameGesture::SwipeRight,
            Direction::Up => FrameGesture::SwipeUp,
            Direction::Down => FrameGesture::SwipeDown,
        };
        self.frame_gesture(g, start_x, ctx, out);
    }

    /// Per-frame window bookkeeping: a window change drops the clip
    /// layers and every window-local target; the folder frame's state
    /// drives `shapes()`.
    fn track_window(&mut self, now: u64, out: &mut ActuationQueue) {
        let (window, p) = match ui_tree::song_select_view() {
            Some(view) => window_of(view),
            None => (Window::None, Panels::default()),
        };
        if window != self.window {
            trace(format_args!("window {:?} -> {:?}", self.window, window));
            if self.pixel.holding() || !self.carousel.is_idle() {
                self.pixel.end("window change");
                self.carousel.cancel();
                self.carousel_last_step = None;
            }
            for m in self.dif_motion.iter_mut() {
                m.cancel();
            }
            self.dif_at = [None; 2];
            self.window = window;
            WINDOW_NOW.store(window_code(window), Ordering::Relaxed);
            let _ = clips::with_cache(|c| c.forget());
            self.difficulty.reset();
            self.difficulty_cmd = [None; 2];
            self.folder_taps.forget_focus();
            self.press = None;
        }
        let overlay = p.overlay.filter(|_| window == Window::Overlay).map(|o| o.0);
        if overlay != self.overlay {
            trace(format_args!("overlay {:?} -> {:?}", self.overlay, overlay));
            self.overlay = overlay;
            self.reset_overlays();
        }
        let armed = window == Window::Folder && p.folder.is_some_and(frame_armed);
        // The pixel-follow's grid must still own input (an overlay, the
        // difficulty window or the armed frame take it away).
        let owns = match self.pixel.kind() {
            Some(GridKind::Wheel) => window == Window::Music,
            Some(GridKind::Carousel) => window == Window::Folder && !armed,
            None => true,
        };
        if !owns {
            self.pixel.end("window no longer takes input");
            if self.drag.is_some_and(|(_, _, pixel)| pixel) {
                self.drag = None;
            }
        }
        if armed && !self.carousel.is_idle() {
            self.carousel.cancel();
        }
        if armed != self.frame_armed {
            trace(format_args!(
                "folder confirmation {}",
                if armed { "armed" } else { "closed" }
            ));
            self.frame_armed = armed;
        }
        if window == Window::Difficulty {
            self.step_difficulty_motion(now);
            self.drive_difficulty(p.difficulty, now, out);
        }
        self.special.tick(window, p.music, now);
    }

    /// D34: at most one slot step per side per frame from its list motion;
    /// each step re-aims the side's target (`drive_difficulty` presses).
    fn step_difficulty_motion(&mut self, now: u64) {
        if self.dif_motion.iter().all(|m| m.is_idle()) {
            return;
        }
        let slots = clips::with_cache(|c| c.slots(now)).unwrap_or_default();
        for side in 0..2 {
            let Some(m) = self.dif_motion.get_mut(side) else {
                continue;
            };
            if m.is_idle() {
                continue;
            }
            let cur = self.dif_at.get(side).copied().flatten().or_else(|| {
                self.difficulty
                    .target_slot(side)
                    .or_else(|| clips::with_cache(|c| c.current_slot(side, now)).flatten())
            });
            let Some(from) = cur else {
                // On the option row / no marker: nothing to step from.
                m.cancel();
                continue;
            };
            let Some((dir, slot)) = m.next(now, |dir| panels::slot_step(&slots, side, from, dir))
            else {
                continue;
            };
            if let Some(a) = self.dif_at.get_mut(side) {
                *a = Some(slot);
            }
            self.difficulty.move_to(side, slot, now);
            trace(format_args!(
                "difficulty P{} step {} -> slot {}",
                side + 1,
                if dir > 0 { "down" } else { "up" },
                slot
            ));
        }
    }

    /// Plan and queue at most one row step of the wheel (once per frame).
    fn step_motion(&mut self, now: u64, out: &mut ActuationQueue) {
        let grid = match ui_tree::song_select_view().map(window_of) {
            Some((Window::Music, p)) => p.music.and_then(ui_tree::music_panel_grid),
            Some((w, _)) if !self.motion.is_idle() => {
                trace(format_args!("motion stopped ({:?})", w));
                None
            }
            _ => None,
        };
        let stepped = stepped_motion(
            &mut self.motion,
            &mut self.last_step,
            grid,
            GridKind::Wheel,
            now,
            out,
        );
        if stepped {
            self.taps.forget_focus();
        }
    }

    /// Plan and queue at most one column step of the folder carousel.
    fn step_carousel(&mut self, now: u64, out: &mut ActuationQueue) {
        let grid = match ui_tree::song_select_view().map(window_of) {
            Some((Window::Folder, p)) if !self.frame_armed => p.folder.and_then(folder_grid),
            Some((w, _)) if !self.carousel.is_idle() => {
                trace(format_args!("carousel motion stopped ({:?})", w));
                None
            }
            _ => None,
        };
        let stepped = stepped_motion(
            &mut self.carousel,
            &mut self.carousel_last_step,
            grid,
            GridKind::Carousel,
            now,
            out,
        );
        if stepped {
            self.folder_taps.forget_focus();
        }
    }
}

/// One stepped-motion frame on `grid` (`None` = its window no longer takes
/// input: the motion stops): at most one `GridSelect` + the grid's sound,
/// planned from the live item rectangles along the grid's axis (rows for
/// the wheel, columns for the carousel). `true` when a step was queued.
fn stepped_motion(
    motion: &mut WheelMotion,
    last_step: &mut Option<CmdId>,
    grid: Option<NodeRef>,
    kind: GridKind,
    now: u64,
    out: &mut ActuationQueue,
) -> bool {
    if motion.is_idle() {
        return false;
    }
    let stop = |motion: &mut WheelMotion, last: &mut Option<CmdId>| {
        motion.cancel();
        *last = None;
        false
    };
    match last_step.map(|id| out.state(id)) {
        Some(CmdState::Queued) => return false,
        Some(CmdState::Ran(Outcome::Dropped)) => {
            trace(format_args!("motion stopped (step dropped)"));
            return stop(motion, last_step);
        }
        _ => {}
    }
    let Some(grid) = grid else {
        return stop(motion, last_step);
    };
    let Some(cur) = ui_tree::grid_cur_index(grid) else {
        return stop(motion, last_step);
    };
    let Some(items) = ui_tree::grid_items_around(grid, cur, STEP_WINDOW) else {
        return stop(motion, last_step);
    };
    let (axis, selectable): (Axis, fn(UiClass) -> bool) = match kind {
        GridKind::Wheel => (Axis::Y, |c| c.is_wheel_item()),
        GridKind::Carousel => (Axis::X, |c| c == UiClass::FolderCard),
    };
    let rows: Vec<RowItem> = items
        .iter()
        .map(|i| RowItem {
            index: i.index,
            rect: (i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1),
            selectable: selectable(i.class) && i.visible && i.rect.height() >= 1.0,
        })
        .collect();
    let rows = super::pixel_drag_math::along(&rows, axis);
    let plan = |dir: i32| wheel_math::plan_step(&rows, cur, dir).map(|s| (s, s.pitch));
    let Some((dir, step)) = motion.next(now, plan) else {
        if motion.is_idle() {
            *last_step = None;
        }
        return false;
    };
    let Some(target) = items.iter().find(|i| i.index == step.index) else {
        return stop(motion, last_step);
    };
    if kind == GridKind::Wheel {
        log_pitch_once(&items, cur, target.class, step);
    }
    let target_ref = GridTarget {
        grid,
        index: target.index,
        child: target.node,
    };
    let id = match kind {
        GridKind::Wheel => push_select(out, target_ref),
        GridKind::Carousel => push_folder_select(out, target_ref),
    };
    if id.is_none() {
        return stop(motion, last_step);
    }
    *last_step = id;
    trace(format_args!(
        "{} step {} -> [{}] (pitch {:.0}, t={})",
        if kind == GridKind::Wheel {
            "row"
        } else {
            "column"
        },
        if dir > 0 { "later" } else { "earlier" },
        target.index,
        step.pitch,
        now
    ));
    true
}

impl Default for SongSelect {
    fn default() -> Self {
        Self::new()
    }
}

fn trace(args: std::fmt::Arguments) {
    if touch_input::log_input() && !touch_input::redacted() {
        log_info!("TouchControls: song-select {}", args);
    }
}

/// A legend key's label ("00" for key 10).
fn legend_name(key: usize) -> String {
    if key == 10 {
        "00".to_string()
    } else {
        key.to_string()
    }
}

/// `GridSelect` + the folder switch sound when it moved.
fn push_folder_select(out: &mut ActuationQueue, target: GridTarget) -> Option<CmdId> {
    let id = out.push_tracked(ActuationCmd::GridSelect { target });
    if let Some(id) = id {
        out.push(ActuationCmd::After {
            id,
            when: AfterCond::Changed,
            then: Box::new(ActuationCmd::FolderSwitchSound),
        });
    }
    id
}

/// The FolderPanel's carousel `GridPanel` (its GridPanel child).
fn folder_grid(folder: NodeRef) -> Option<NodeRef> {
    ui_tree::children(folder)
        .into_iter()
        .find(|c| ui_tree::class_of(*c) == UiClass::GridPanel)
}

/// The carousel's band: the full canvas width at the height of its
/// visible cards' drawn part.
fn carousel_band(grid: NodeRef) -> Option<Area> {
    let cur = ui_tree::grid_cur_index(grid)?;
    let items = ui_tree::grid_items_around(grid, cur, STEP_WINDOW)?;
    items
        .iter()
        .filter(|i| i.class == UiClass::FolderCard && i.visible && i.rect.is_finite())
        .map(|i| panels::folder_card_hit_rect((i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1)))
        .map(|r| (r.1, r.3))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        .map(|(y0, y1)| (0.0, y0, 1280.0, y1))
}

/// `GridSelect` + the move sound when it moved; the selection's id.
fn push_select(out: &mut ActuationQueue, target: GridTarget) -> Option<CmdId> {
    let id = out.push_tracked(ActuationCmd::GridSelect { target });
    if let Some(id) = id {
        out.push(ActuationCmd::After {
            id,
            when: AfterCond::Changed,
            then: Box::new(ActuationCmd::MoveSound),
        });
    }
    id
}

/// The music-card row pitch, logged the first time a step goes from one
/// music card to another (R22's open question; distances only).
fn log_pitch_once(items: &[ui_tree::GridItem], cur: usize, target: UiClass, step: RowStep) {
    let from_card = items
        .iter()
        .any(|i| i.index == cur && i.class == UiClass::MusicCard);
    if !from_card || target != UiClass::MusicCard || PITCH_LOGGED.swap(true, Ordering::AcqRel) {
        return;
    }
    let card_h = items
        .iter()
        .find(|i| i.index == cur)
        .map_or(0.0, |i| i.rect.height());
    log_info!(
        "TouchControls: wheel row pitch {:.1} canvas px (music card height {:.1})",
        step.pitch,
        card_h
    );
}

fn panel_kind(class: UiClass) -> PanelKind {
    match class {
        UiClass::MusicPanel => PanelKind::Music,
        UiClass::FolderPanel => PanelKind::Folder,
        UiClass::DifficultyPanel => PanelKind::Difficulty,
        UiClass::GradePreparePanel => PanelKind::DanEntrance,
        UiClass::OptionPanel | UiClass::FilterPanel | UiClass::StageSkipPanel => PanelKind::Overlay,
        _ => PanelKind::Other,
    }
}

/// The active window and the View's window panels.
fn window_of(view: NodeRef) -> (Window, Panels) {
    let mut kinds: Vec<(PanelKind, bool)> = Vec::new();
    let mut p = Panels::default();
    for child in ui_tree::children(view) {
        let kind = panel_kind(ui_tree::class_of(child));
        let slot = match kind {
            PanelKind::Other => continue,
            PanelKind::Music => Some(&mut p.music),
            PanelKind::Folder => Some(&mut p.folder),
            PanelKind::Difficulty => Some(&mut p.difficulty),
            PanelKind::DanEntrance => Some(&mut p.entrance),
            PanelKind::Overlay => None,
        };
        if let Some(s) = slot {
            if s.is_none() {
                *s = Some(child);
            }
        }
        let visible = ui_tree::visible(child);
        if kind == PanelKind::Overlay && visible && p.overlay.is_none() {
            p.overlay = Some((ui_tree::class_of(child), child));
        }
        kinds.push((kind, visible));
    }
    (logic::active_window(&kinds), p)
}

/// The FolderPanel's FolderFrame child, when its dialog is armed.
fn frame_armed(folder: NodeRef) -> bool {
    ui_tree::children(folder)
        .into_iter()
        .find(|c| ui_tree::class_of(*c) == UiClass::FolderFrame)
        .and_then(ui_tree::folder_frame_armed)
        .unwrap_or(false)
}

/// The FolderCard under `(x, y)` (inside its drawn part) and its target.
fn folder_hit(panel: NodeRef, x: f64, y: f64) -> Option<(WheelHit<ItemKey>, GridTarget)> {
    let mut budget = Budget::frame();
    let h = ui_tree::hit(panel, x, y, &mut budget, |c| c == UiClass::FolderCard)?;
    let r = panels::folder_card_hit_rect((h.rect.x0, h.rect.y0, h.rect.x1, h.rect.y1));
    if y >= r.3 {
        return None;
    }
    let grid = h.parent?;
    Some((
        WheelHit {
            item: (grid.ptr(), h.index),
            in_grid: h.parent_class == Some(UiClass::GridPanel),
            is_current: ui_tree::grid_cur_index(grid) == Some(h.index),
            rect: r,
        },
        GridTarget {
            grid,
            index: h.index,
            child: h.node,
        },
    ))
}

fn menu_button(b: Btn) -> MenuButton {
    match b {
        Btn::Start => MenuButton::Start,
        Btn::Up => MenuButton::Up,
        Btn::Down => MenuButton::Down,
        Btn::Left => MenuButton::Left,
        Btn::Right => MenuButton::Right,
    }
}

/// The window seen by the song-select controller's last tick, when it is
/// the difficulty window (the outline diagnostic's gate for slot reads).
pub fn in_difficulty_window() -> bool {
    WINDOW_NOW.load(Ordering::Relaxed) == window_code(Window::Difficulty)
}

/// The clip targets on screen now (operator outlines): the legend keys,
/// and the difficulty slots in the difficulty window.
pub fn clip_outlines(now_ms: u64) -> Vec<Area> {
    let window = window_from_code(WINDOW_NOW.load(Ordering::Relaxed));
    if window == Window::None {
        return Vec::new();
    }
    let mut v = clips::with_cache(|c| {
        let mut v: Vec<Area> = c.tenkeys(now_ms).into_iter().map(|t| t.2).collect();
        if in_difficulty_window() {
            v.extend(c.slots(now_ms).into_iter().map(|t| t.2));
        }
        v
    })
    .unwrap_or_default();
    v.extend(special::clip_outlines(window, now_ms));
    v
}

fn logic_contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// The Sort bar's tap area (R52): the wheel's SortCard among its first
/// slots, its bar layer (derived field, a BM2D pool slot) shown, and the
/// bar's `text_usr` box (a hidden TextWidget placeholder, so its box is
/// read whatever its visibility).
fn sort_bar(music: NodeRef) -> Option<Area> {
    let grid = ui_tree::music_panel_grid(music)?;
    let items = ui_tree::grid_items_around(grid, SORT_SEARCH_SLOTS, SORT_SEARCH_SLOTS)?;
    let card = items.iter().find(|i| i.class == UiClass::SortCard)?;
    let layer = ui_tree::sort_bar_layer(card.node)?;
    if !crate::services::bm2d_api::layer_get_info_raw(layer).is_some_and(|i| i.visible) {
        return None;
    }
    let t = ui_tree::clip_box(layer, "text_usr").filter(|r| r.is_finite())?;
    overlay_logic::sort_bar_area(card.rect.x0, (t.x0, t.y0, t.x1, t.y1))
}

/// The MusicPanel's band (its rectangle).
fn band_of(music: Option<NodeRef>) -> Option<Area> {
    let r = ui_tree::rect(music?)?;
    r.is_finite().then_some((r.x0, r.y0, r.x1, r.y1))
}

/// The wheel item under `(x, y)` and its selection target.
fn wheel_hit(panel: NodeRef, x: f64, y: f64) -> Option<(WheelHit<ItemKey>, GridTarget)> {
    let mut budget = Budget::frame();
    let h = ui_tree::hit(panel, x, y, &mut budget, |c| c.is_wheel_item())?;
    let grid = h.parent?;
    let in_grid = h.parent_class == Some(UiClass::GridPanel);
    let is_current = ui_tree::grid_cur_index(grid) == Some(h.index);
    Some((
        WheelHit {
            item: (grid.ptr(), h.index),
            in_grid,
            is_current,
            rect: (h.rect.x0, h.rect.y0, h.rect.x1, h.rect.y1),
        },
        GridTarget {
            grid,
            index: h.index,
            child: h.node,
        },
    ))
}

impl Controller for SongSelect {
    fn name(&self) -> &'static str {
        "song-select"
    }

    fn accepts(&self, _scene: i32, _ctx: &FrameContext) -> bool {
        ui_tree::song_select_view().is_some()
    }

    fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        if self.delegate(ev, ctx, out) {
            return;
        }
        match *ev {
            TouchEvent::Down { contact, at, .. } => self.on_down(contact, at.x, at.y, ctx),
            TouchEvent::Tap { contact, at } => self.on_tap(contact, at.x, at.y, ctx, out),
            TouchEvent::DragStart { contact, .. } => self.on_drag_start(contact, ctx),
            TouchEvent::Drag { contact, delta, .. } => self.on_drag(contact, delta),
            TouchEvent::DragEnd {
                contact, velocity, ..
            } => self.on_drag_end(contact, velocity, ctx.now_ms),
            TouchEvent::LongPress { contact, at } => self.on_long_press(contact, at.x, ctx, out),
            TouchEvent::Wheel { at, rows } => self.on_scroll(at.x, at.y, rows, false, ctx),
            TouchEvent::HWheel { at, cols } => self.on_scroll(at.x, at.y, cols, true, ctx),
            TouchEvent::Secondary { at, by } => self.on_secondary(at.x, by, ctx, out),
            TouchEvent::Swipe {
                contact,
                start,
                dir,
                ..
            } => {
                self.on_contact_cancel(contact);
                self.on_swipe(start.x, dir, ctx, out);
            }
            TouchEvent::Cancel { contact } => self.on_contact_cancel(contact),
            TouchEvent::DoubleTap { .. } => {}
        }
    }

    fn tick(&mut self, now_ms: u64, _ctx: &mut FrameContext, out: &mut ActuationQueue) {
        self.track_window(now_ms, out);
        if self.pixel.tick(now_ms, out) == Tick::Ended {
            self.taps.forget_focus();
            self.folder_taps.forget_focus();
            if self.drag.is_some_and(|(_, _, pixel)| pixel) {
                self.drag = None;
            }
        }
        self.step_motion(now_ms, out);
        self.step_carousel(now_ms, out);
    }

    fn highlight(&self) -> Option<(f32, f32, f32, f32)> {
        match self.overlay {
            Some(UiClass::OptionPanel) => return self.options.highlight(),
            Some(UiClass::FilterPanel) => return self.filter.highlight(),
            Some(UiClass::StageSkipPanel) => return self.stage_skip.highlight(),
            Some(_) => return None,
            None => {}
        }
        self.press
            .map(|(_, r)| (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32))
    }

    fn widgets(&self, _ctx: &FrameContext, out: &mut WidgetList) {
        if self.overlay.is_none() {
            self.special.widgets(out);
        }
    }

    fn on_widget(&mut self, id: WidgetId, ctx: &mut FrameContext, out: &mut ActuationQueue) {
        if self.overlay.is_none() && self.special.on_widget(id, ctx, out) {
            self.stop_motion();
            self.taps.forget_focus();
        }
    }

    fn shapes(&self) -> ShapeSet {
        match self.overlay {
            Some(UiClass::OptionPanel) => return options::SHAPES,
            Some(UiClass::FilterPanel) => return filter::SHAPES,
            Some(_) => return OVERLAY_SHAPES,
            None => {}
        }
        if self.frame_armed {
            FRAME_SHAPES
        } else {
            SHAPES
        }
    }

    fn reset(&mut self) {
        self.taps.reset();
        self.presses.clear();
        self.stop_motion();
        self.folder_taps.reset();
        self.difficulty.reset();
        self.difficulty_cmd = [None; 2];
        self.window = Window::None;
        self.frame_armed = false;
        self.frame_start_ms = [None; 2];
        self.press = None;
        self.overlay = None;
        self.reset_overlays();
        self.special.reset();
        WINDOW_NOW.store(window_code(Window::None), Ordering::Relaxed);
        let _ = clips::with_cache(|c| c.forget());
    }
}
