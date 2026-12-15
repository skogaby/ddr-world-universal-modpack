//! The mod menu by touch and mouse (touch-controls design §4.4, R33–R35,
//! D17, D31).
//!
//! `touch-controls`' router calls in here: [`toggle_from_touch`] when its
//! corner long-press fires, and [`on_touch`] for every event while the menu
//! is open (it requests [`SHAPES`]: drag + two-finger tap). Every event is
//! hit-tested against the live view (`touch_map` over the shared `layout`),
//! so a hit always matches what is drawn after a rebuild:
//!
//! - tap a tab → that tab; the PLAYER tab's side selector → focus it and
//!   switch to the other side (when both are editable); a row → select it
//!   and, per `touch_map::row_tap` (R83), edit it through the menu's own
//!   edit paths (`input::activate_selected_touch`, so the owning mod's
//!   `on_change` and persistence run as for a button edit): a boolean
//!   toggles on a tap anywhere on its row; a scalar / enum steps down / up
//!   on its `<` / `>` zone (enums wrap — a tap cycles, the buttons still
//!   clamp — scalars clamp), an enum's value text = next, a scalar's value
//!   text and any label only select; an action fires from its value side;
//!   the scrollbar → jump there;
//!   outside the modal → close;
//! - list drag, wheel and scrollbar drag scroll the page (the cursor stays
//!   on a selectable row inside it);
//! - right-click or two-finger tap (`Secondary`) → close.
//!
//! [`highlight`] is the pressed element's drawn rectangle while a contact
//! that went down on it is still a press (touch-controls' feedback draws
//! it; a drag, a lift or a cancel ends it).
//!
//! Model mutations run here (game thread) under the menu's state lock, like
//! the button path in `input.rs`; repaints are marshaled to the render
//! thread with no lock held while scheduling. Traces (`log_input`) carry no
//! coordinates.

use std::sync::atomic::Ordering;
use std::sync::Mutex;

use crate::log_info;
use crate::services::touch_input::gesture::SecondaryBy;
use crate::services::touch_input::{self, ShapeSet, TouchEvent};
use crate::services::widget_renderer;

use super::model::{NavState, Navigator, RowKind, SelectorState, TabId};
use super::touch_map::{self, DragRows, Hit, RowClass, RowTap, View, Zone};
use super::{input, render, tabs, MOD_MENU_STATE};

/// Gesture shapes while the menu is open.
pub const SHAPES: ShapeSet = ShapeSet {
    drag: true,
    long_press: false,
    swipe: false,
    double_tap: false,
    two_finger_tap: true,
};

#[derive(Clone, Copy, Debug)]
enum DragMode {
    List(DragRows),
    Scrollbar,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    contact: u32,
    mode: DragMode,
}

static DRAG: Mutex<Option<Drag>> = Mutex::new(None);
/// The contact pressing an element, and the element's rectangle.
static PRESS: Mutex<Option<(u32, (f32, f32, f32, f32))>> = Mutex::new(None);

/// The rectangle of the element under a contact that is still a press.
pub fn highlight() -> Option<(f32, f32, f32, f32)> {
    if !super::is_open() {
        return None;
    }
    PRESS.lock().ok().and_then(|p| p.map(|(_, r)| r))
}

fn set_press(press: Option<(u32, (f32, f32, f32, f32))>) {
    if let Ok(mut p) = PRESS.lock() {
        *p = press;
    }
}

/// A contact's press ended (lift, drag, cancel).
fn end_press(contact: u32) {
    if let Ok(mut p) = PRESS.lock() {
        if p.is_some_and(|(c, _)| c == contact) {
            *p = None;
        }
    }
}

/// Toggle the menu (the corner long-press, R33): close it when open, else
/// open it with `side` as the PLAYER SETTINGS default. No-op while the mod
/// is disabled.
pub fn toggle_from_touch(side: usize) {
    if !super::ENABLED.load(Ordering::Acquire) {
        return;
    }
    reset();
    if super::is_open() {
        trace("corner hold -> close");
        super::close();
        return;
    }
    if let Ok(mut state) = MOD_MENU_STATE.lock() {
        state.player_side = side.min(1) as u8;
    }
    trace("corner hold -> open");
    super::open();
}

/// Drop drag and press state (menu toggle, router reset).
pub fn reset() {
    if let Ok(mut d) = DRAG.lock() {
        *d = None;
    }
    set_press(None);
}

/// One event while the menu is open. Always consumed while open (R34).
pub fn on_touch(ev: &TouchEvent) -> bool {
    if !super::is_open() {
        return false;
    }
    match *ev {
        TouchEvent::Down { contact, at, .. } => {
            let rect =
                view().and_then(|v| touch_map::element_rect(&v, touch_map::hit(&v, at.x, at.y)));
            set_press(rect.map(|r| (contact, r)));
        }
        TouchEvent::Tap { contact, at } => {
            end_press(contact);
            on_tap(at.x, at.y)
        }
        TouchEvent::Secondary { by, .. } => {
            trace(match by {
                SecondaryBy::RightClick => "right click -> close",
                SecondaryBy::TwoFingerTap => "two-finger tap -> close",
            });
            reset();
            super::close();
        }
        // Wheel rows: + = up (earlier rows).
        TouchEvent::Wheel { rows, .. } => scroll(|nav, navigator, _| {
            navigator.scroll_by(nav, rows.saturating_neg());
        }),
        TouchEvent::DragStart { contact, at } => {
            end_press(contact);
            drag_start(contact, at.x, at.y)
        }
        TouchEvent::Drag {
            contact, at, delta, ..
        } => drag(contact, at.y, delta.1),
        TouchEvent::DragEnd { contact, .. }
        | TouchEvent::Cancel { contact }
        | TouchEvent::Swipe { contact, .. } => {
            end_press(contact);
            if let Ok(mut d) = DRAG.lock() {
                if d.is_some_and(|d| d.contact == contact) {
                    *d = None;
                }
            }
        }
        _ => {}
    }
    true
}

fn trace(what: &str) {
    if touch_input::log_input() {
        log_info!("ModMenu: touch {}", what);
    }
}

/// The live view the hit map needs (`None` while closed).
fn view() -> Option<View> {
    let state = MOD_MENU_STATE.lock().ok()?;
    if !state.is_open {
        return None;
    }
    let tab = state.tab_nav.active();
    Some(View {
        tabs: TabId::ALL.len(),
        player_tab: tab == TabId::PlayerSettings,
        scroll: state.tab_nav.state().scroll,
        rows: state.tab_rows.get(tab.index()).map_or(0, |r| r.len()),
    })
}

fn refresh() {
    widget_renderer::run_on_render_thread(|| {
        if let Ok(state) = MOD_MENU_STATE.lock() {
            render::refresh_all(&state);
        }
    });
}

fn on_tap(x: f32, y: f32) {
    let Some(v) = view() else {
        return;
    };
    match touch_map::hit(&v, x, y) {
        Hit::Outside => {
            trace("tap outside -> close");
            reset();
            super::close();
        }
        Hit::Modal => {}
        Hit::Tab(i) => select_tab(i),
        Hit::Selector(_) => tap_selector(),
        Hit::Row { index, zone } => tap_row(index, zone),
        Hit::Scrollbar => {
            let target = touch_map::scroll_for_track_y(&v, y);
            scroll(move |nav, n, _| {
                n.scroll_to(nav, target);
            });
        }
    }
}

fn select_tab(i: usize) {
    let Some(&tab) = TabId::ALL.get(i) else {
        return;
    };
    {
        let Ok(mut state) = MOD_MENU_STATE.lock() else {
            return;
        };
        if !state.is_open || state.tab_nav.active() == tab {
            return;
        }
        state.tab_nav.set_active(tab);
        tabs::rebuild_tabs(&mut state);
    }
    if touch_input::log_input() {
        log_info!("ModMenu: touch tab -> {}", tab.id());
    }
    refresh();
}

/// The PLAYER tab's side selector: focus it, and switch to the other side
/// when both are editable.
fn tap_selector() {
    let switch_to_p2 = {
        let Ok(mut state) = MOD_MENU_STATE.lock() else {
            return;
        };
        if !state.is_open || state.tab_nav.active() != TabId::PlayerSettings {
            return;
        }
        state.tab_nav.state_mut().pinned_focus = true;
        (super::model::selector_state(state.player_editable) == SelectorState::Free)
            .then_some(state.player_side == 0)
    };
    if let Some(to_p2) = switch_to_p2 {
        trace(if to_p2 {
            "selector -> player 2"
        } else {
            "selector -> player 1"
        });
        input::try_switch_player_side(to_p2);
    }
    refresh();
}

fn tap_row(index: usize, zone: Zone) {
    let kind = {
        let Ok(mut guard) = MOD_MENU_STATE.lock() else {
            return;
        };
        let state = &mut *guard;
        if !state.is_open {
            return;
        }
        let tab = state.tab_nav.active();
        let Some(row) = state.tab_rows.get(tab.index()).and_then(|r| r.get(index)) else {
            return;
        };
        if !row.selectable() {
            return;
        }
        let kind = row.kind.clone();
        let nav = state.tab_nav.state_mut();
        nav.pinned_focus = false;
        nav.cursor = index;
        kind
    };
    refresh();
    let up = match touch_map::row_tap(row_class(&kind), zone) {
        RowTap::Select => None,
        RowTap::Edit { up } => Some(up),
    };
    if touch_input::log_input() {
        log_info!(
            "ModMenu: touch row {} ({:?}, {}) -> {}",
            index,
            zone,
            kind_name(&kind),
            match (up, &kind) {
                (None, _) => "select",
                (Some(_), RowKind::Boolean { .. }) => "toggle",
                (Some(_), RowKind::Action { .. }) => "activate",
                (Some(true), _) => "next",
                (Some(false), _) => "previous",
            }
        );
    }
    if let Some(up) = up {
        input::activate_selected_touch(up);
    }
}

fn row_class(kind: &RowKind) -> RowClass {
    match kind {
        RowKind::Boolean { .. } => RowClass::Boolean,
        RowKind::Scalar { .. } => RowClass::Scalar,
        RowKind::Enum { .. } => RowClass::Enum,
        RowKind::Header => RowClass::Header,
        RowKind::Action { .. } => RowClass::Action,
    }
}

fn kind_name(kind: &RowKind) -> &'static str {
    match kind {
        RowKind::Boolean { .. } => "boolean",
        RowKind::Scalar { .. } => "scalar",
        RowKind::Enum { .. } => "enum",
        RowKind::Header => "header",
        RowKind::Action { .. } => "action",
    }
}

/// Run a scroll on the active tab's navigation; repaint when it changed.
fn scroll(f: impl FnOnce(&mut NavState, &Navigator, &View)) {
    let changed = {
        let Ok(mut state) = MOD_MENU_STATE.lock() else {
            return;
        };
        if !state.is_open {
            return;
        }
        let tab = state.tab_nav.active();
        let before = state.tab_nav.state();
        let mut nav = before;
        if let Some(rows) = state.tab_rows.get(tab.index()) {
            let view = View {
                tabs: TabId::ALL.len(),
                player_tab: tab == TabId::PlayerSettings,
                scroll: nav.scroll,
                rows: rows.len(),
            };
            f(&mut nav, &render::navigator_for(tab, rows), &view);
        }
        *state.tab_nav.state_mut() = nav;
        nav != before
    };
    if changed {
        refresh();
    }
}

fn drag_start(contact: u32, x: f32, y: f32) {
    let Some(v) = view() else {
        return;
    };
    let mode = match touch_map::hit(&v, x, y) {
        Hit::Outside => return,
        Hit::Scrollbar => DragMode::Scrollbar,
        _ => DragMode::List(DragRows::default()),
    };
    if let Ok(mut d) = DRAG.lock() {
        *d = Some(Drag { contact, mode });
    }
    if let DragMode::Scrollbar = mode {
        drag_scrollbar(y);
    }
}

fn drag(contact: u32, y: f32, dy: f32) {
    let step = {
        let Ok(mut d) = DRAG.lock() else {
            return;
        };
        let Some(drag) = d.as_mut().filter(|d| d.contact == contact) else {
            return;
        };
        match drag.mode {
            DragMode::List(ref mut rows) => Some(rows.feed(dy)),
            DragMode::Scrollbar => None,
        }
    };
    match step {
        Some(0) => {}
        Some(n) => scroll(|nav, navigator, _| {
            navigator.scroll_by(nav, n);
        }),
        None => drag_scrollbar(y),
    }
}

fn drag_scrollbar(y: f32) {
    scroll(|nav, navigator, view| {
        navigator.scroll_to(nav, touch_map::scroll_for_track_y(view, y));
    });
}
