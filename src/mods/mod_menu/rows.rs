//! The public row-registration API (cabinet-wide rows mods contribute to the
//! overlay), the contributed-row store, and the edit paths (registry toggles
//! + contributed value updates).
//!
//! `MenuRow`/`RowKind` here are the REGISTRATION record types — the public,
//! frozen API surface (`ScalarRowSpec`/`EnumRowSpec` consumers). The display
//! model (`super::model`) has its own `RowKind`; `tabs.rs` converts.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::mods::mod_trait::ModInfo;

use super::digit_entry::{DigitEntry, Key, Outcome};
use super::{tabs, MOD_MENU_STATE};

pub type ToggleCallback = Arc<dyn Fn(&str, bool) + Send + Sync>;
pub type EntriesCallback = Arc<dyn Fn() -> Vec<ModInfo> + Send + Sync>;

/// Fired when a row's value changes (boolean toggle or scalar adjust). The
/// payload is the new value, with a boolean encoded as `0`/`1`.
pub type RowChangeCallback = Arc<dyn Fn(i32) + Send + Sync>;

/// A row's own visibility predicate, evaluated at every tab rebuild (open,
/// tab switch, edit, scene change while open) under the menu's state lock:
/// it must be cheap and must not call into the mod menu.
pub type VisibleIf = Arc<dyn Fn() -> bool + Send + Sync>;

/// Fired once when an action row is activated (RIGHT, or a tap on its
/// value text). Runs on the thread the menu input runs on (the game
/// thread); no menu lock is held.
pub type ActionCallback = Arc<dyn Fn() + Send + Sync>;

/// Value type of a registered row.
pub enum RowKind {
    /// On/off row.
    Boolean { value: bool },
    /// Numeric row adjusted by left/right (fine) or Start-held left/right
    /// (coarse). Clamped to `[min, max]`.
    Scalar {
        value: i32,
        min: i32,
        max: i32,
        step_fine: i32,
        step_coarse: i32,
    },
    /// Labeled pick-list adjusted by left/right (cycle the selected entry,
    /// clamped at the ends — no wrap, matching `Scalar`). `index` selects into
    /// the parallel `values`/`labels` vectors: `values[index]` is the raw value
    /// passed to `on_change` (e.g. an FPS number), `labels[index]` is what the
    /// value column renders (e.g. `"144fps"`).
    Enum {
        index: usize,
        values: Vec<i32>,
        labels: Vec<String>,
    },
    /// One-shot action (no value): fires its callback on RIGHT or a tap on
    /// `text`, the value column's label.
    Action { text: String },
}

/// One registered (contributed) row. `visible_when` holds the OWNING MOD id
/// (historically "parent row key" — every registrant passes its mod id): on
/// the GLOBAL SETTINGS tab the row renders under that mod's section header
/// while the mod is enabled, and is hidden while it's disabled.
pub struct MenuRow {
    /// Stable row id (distinct from any registry mod id).
    pub key: String,
    pub label: String,
    /// Footer description while the row is selected.
    pub hint: String,
    pub kind: RowKind,
    /// Visual indent level (legacy field; the tabbed layout derives grouping
    /// from `visible_when` instead).
    pub indent: u8,
    /// `Some((owning_mod_id, 1))` — see the struct docs.
    pub visible_when: Option<(String, i32)>,
    /// `Some((parent_row_key, value))` — a CHILD row, shown only while that
    /// contributed row (same owner) is shown and holds `value`. Set through
    /// [`set_row_show_when`]; `None` = always shown while the owner is on.
    pub show_when: Option<(String, i32)>,
    /// `Some(pred)` — the row is omitted while `pred()` is false (see
    /// [`VisibleIf`]); `None` = no condition of its own.
    pub visible_if: Option<VisibleIf>,
    /// Change callback driving the owning mod.
    pub on_change: Option<RowChangeCallback>,
}

// ── Public row-registration API (for mods to contribute rows) ───────

/// Declarative spec for a scalar row a mod contributes to the overlay.
/// `parent_row_key` is the registering mod's id (the row renders under that
/// mod's group on the GLOBAL SETTINGS tab while the mod is enabled).
/// `on_change(new_value)` fires on each adjustment.
pub struct ScalarRowSpec {
    /// Stable row id (distinct from any registry mod id).
    pub key: String,
    pub label: String,
    pub hint: String,
    /// Owning mod id (`None` = ungrouped: renders at the tail of GLOBAL
    /// SETTINGS, always visible).
    pub parent_row_key: Option<String>,
    pub min: i32,
    pub max: i32,
    pub step_fine: i32,
    pub step_coarse: i32,
    pub initial: i32,
    pub on_change: RowChangeCallback,
}

/// Declarative spec for an enum (labeled pick-list) row a mod contributes.
/// Like `ScalarRowSpec` but the value space is the discrete `values` list with
/// parallel `labels` (e.g. values `[60,120,144]`, labels `["60fps",...]`).
/// Left/Right cycles entries (clamped at the ends). `on_change(new_value)`
/// fires with the selected `values[index]`.
pub struct EnumRowSpec {
    /// Stable row id (distinct from any registry mod id).
    pub key: String,
    pub label: String,
    pub hint: String,
    /// Owning mod id (`None` = ungrouped; see `ScalarRowSpec`).
    pub parent_row_key: Option<String>,
    /// Discrete selectable values, caller-normalized (sorted, deduped).
    /// Parallel to `labels`.
    pub values: Vec<i32>,
    /// Display strings parallel to `values` (e.g. `"144fps"`).
    pub labels: Vec<String>,
    /// Initial selection as a raw value; resolved to the matching index (falls
    /// back to index 0 if not present in `values`).
    pub initial_value: i32,
    pub on_change: RowChangeCallback,
}

/// Register a scalar row contributed by a mod. Stored in `contributed_rows`;
/// tab lists rebuild from the store on each open/edit. Replaces any existing
/// contributed row with the same key (idempotent re-registration). Safe to
/// call before the menu service is otherwise used.
pub fn register_scalar_row(spec: ScalarRowSpec) {
    let row = MenuRow {
        key: spec.key,
        label: spec.label,
        hint: spec.hint,
        kind: RowKind::Scalar {
            value: spec.initial.clamp(spec.min, spec.max),
            min: spec.min,
            max: spec.max,
            step_fine: spec.step_fine,
            step_coarse: spec.step_coarse,
        },
        indent: 1,
        visible_when: spec.parent_row_key.map(|p| (p, 1)),
        show_when: None,
        visible_if: None,
        on_change: Some(spec.on_change),
    };
    insert_contributed(row);
}

/// Register an enum (labeled pick-list) row contributed by a mod. Replaces
/// any existing contributed row with the same key (idempotent
/// re-registration). `values`/`labels` should be parallel and pre-normalized
/// by the caller; the initial value is resolved to its index (or 0 if absent).
pub fn register_enum_row(spec: EnumRowSpec) {
    let index = enum_index_of(&spec.values, spec.initial_value).unwrap_or(0);
    let row = MenuRow {
        key: spec.key,
        label: spec.label,
        hint: spec.hint,
        kind: RowKind::Enum {
            index,
            values: spec.values,
            labels: spec.labels,
        },
        indent: 1,
        visible_when: spec.parent_row_key.map(|p| (p, 1)),
        show_when: None,
        visible_if: None,
        on_change: Some(spec.on_change),
    };
    insert_contributed(row);
}

/// Declarative spec for an action row: a one-shot command (no value) that
/// fires `on_activate` on RIGHT or a tap on its value text `text`. LEFT,
/// holds and the repeat thread never fire it.
pub struct ActionRowSpec {
    /// Stable row id (distinct from any registry mod id).
    pub key: String,
    pub label: String,
    pub hint: String,
    /// Owning mod id (`None` = ungrouped; see `ScalarRowSpec`).
    pub parent_row_key: Option<String>,
    /// The value column's text (e.g. `"INSERT"`).
    pub text: String,
    /// Shown only while this holds (`None` = always, with its owner).
    pub visible_if: Option<VisibleIf>,
    pub on_activate: ActionCallback,
}

/// Register an action row (idempotent by key, like the other kinds).
pub fn register_action_row(spec: ActionRowSpec) {
    let on_activate = spec.on_activate;
    let row = MenuRow {
        key: spec.key,
        label: spec.label,
        hint: spec.hint,
        kind: RowKind::Action { text: spec.text },
        indent: 1,
        visible_when: spec.parent_row_key.map(|p| (p, 1)),
        show_when: None,
        visible_if: spec.visible_if,
        on_change: Some(Arc::new(move |v| {
            if v == super::model::ACTION_FIRE {
                on_activate();
            }
        })),
    };
    insert_contributed(row);
}

/// Called with the new digits (all of them, or none once cleared).
pub type DigitsCallback = Arc<dyn Fn(&str) + Send + Sync>;

/// Declarative spec for a number typed on the pinpad (see the module
/// documentation of `mod_menu`).
pub struct DigitRowSpec {
    /// Stable row id (distinct from any registry mod id).
    pub key: String,
    pub label: String,
    pub hint: String,
    pub parent_row_key: Option<String>,
    pub digits: usize,
    /// The current value; may be empty.
    pub initial: String,
    /// Shown for an empty value.
    pub empty_text: String,
    pub on_commit: DigitsCallback,
}

struct DigitRow {
    key: String,
    digits: usize,
    value: String,
    empty_text: String,
    on_commit: DigitsCallback,
}

impl DigitRow {
    fn text(&self) -> String {
        if self.value.is_empty() {
            self.empty_text.clone()
        } else {
            self.value.clone()
        }
    }
}

static DIGIT_ROWS: Mutex<Vec<DigitRow>> = Mutex::new(Vec::new());
static DIGIT_ENTRY: Mutex<Option<DigitEntry>> = Mutex::new(None);

/// Register a digit row (idempotent by key, like the other kinds).
pub fn register_digit_row(spec: DigitRowSpec) {
    let row = DigitRow {
        key: spec.key.clone(),
        digits: spec.digits,
        value: spec.initial,
        empty_text: spec.empty_text,
        on_commit: spec.on_commit,
    };
    let text = row.text();
    let Ok(mut rows) = DIGIT_ROWS.lock() else {
        return;
    };
    rows.retain(|r| r.key != row.key);
    rows.push(row);
    drop(rows);
    let key = spec.key.clone();
    register_action_row(ActionRowSpec {
        key: spec.key,
        label: spec.label,
        hint: spec.hint,
        parent_row_key: spec.parent_row_key,
        text,
        visible_if: None,
        on_activate: Arc::new(move || begin_digit_entry(&key)),
    });
}

fn begin_digit_entry(key: &str) {
    let digits = DIGIT_ROWS
        .lock()
        .ok()
        .and_then(|rows| rows.iter().find(|r| r.key == key).map(|r| r.digits));
    let Some(digits) = digits else {
        return;
    };
    let entry = DigitEntry::new(key.to_owned(), digits);
    let text = entry.text();
    if let Ok(mut active) = DIGIT_ENTRY.lock() {
        *active = Some(entry);
    }
    show_action_text(key, text);
}

/// A key for the active entry. `false` when there is none, or when the key ends
/// it and still has its usual meaning.
pub(super) fn digit_entry_key(key: Key) -> bool {
    let Ok(mut active) = DIGIT_ENTRY.lock() else {
        return false;
    };
    let Some(entry) = active.as_mut() else {
        return false;
    };
    let row_key = entry.key.clone();
    let outcome = entry.press(key);
    let typed = entry.text();
    if outcome != Outcome::Typing {
        *active = None;
    }
    drop(active);

    let mut commit = None;
    let text = match outcome {
        Outcome::Typing => Some(typed),
        Outcome::Cancelled => stored_digits(&row_key),
        Outcome::Done(value) => DIGIT_ROWS.lock().ok().and_then(|mut rows| {
            let row = rows.iter_mut().find(|r| r.key == row_key)?;
            row.value = value.clone();
            commit = Some((row.on_commit.clone(), value));
            Some(row.text())
        }),
    };
    if let Some((on_commit, value)) = commit {
        on_commit(&value);
    }
    if let Some(text) = text {
        show_action_text(&row_key, text);
    }
    key != Key::Leave
}

/// The menu closes: an entry in progress is forgotten.
pub(super) fn cancel_digit_entry(state: &mut super::ModMenuState) {
    let Some(entry) = DIGIT_ENTRY.lock().ok().and_then(|mut active| active.take()) else {
        return;
    };
    if let Some(text) = stored_digits(&entry.key) {
        set_action_text(state, &entry.key, text);
    }
}

fn stored_digits(key: &str) -> Option<String> {
    let rows = DIGIT_ROWS.lock().ok()?;
    rows.iter().find(|r| r.key == key).map(DigitRow::text)
}

fn set_action_text(state: &mut super::ModMenuState, key: &str, text: String) {
    if let Some(row) = state.contributed_rows.iter_mut().find(|r| r.key == key) {
        row.kind = RowKind::Action { text };
    }
}

fn show_action_text(key: &str, text: String) {
    if let Ok(mut state) = MOD_MENU_STATE.lock() {
        set_action_text(&mut state, key, text);
    }
    tabs::rebuild_and_refresh();
}

fn insert_contributed(row: MenuRow) {
    let Ok(mut state) = MOD_MENU_STATE.lock() else {
        return;
    };
    if let Some(existing) = state.contributed_rows.iter_mut().find(|r| r.key == row.key) {
        // Re-registration keeps a previously declared parent (the specs
        // carry none — `set_row_show_when` is a separate, additive call).
        let show_when = existing.show_when.take();
        *existing = row;
        existing.show_when = show_when;
    } else {
        state.contributed_rows.push(row);
    }
}

/// Make contributed row `key` a CHILD of contributed row `parent_key`: on
/// the GLOBAL SETTINGS tab it is shown only while the parent is shown and
/// its current value equals `value` (a Boolean parent: `1` = ON) — the
/// contributed-row analogue of the framework's `ShowWhen::Equals`. Both rows
/// must be registered by the SAME mod (children are resolved within the
/// owner's group); a missing parent hides the child. The relation survives
/// idempotent re-registration of either row. Hidden children keep their
/// stored value and callbacks — only the display omits them; the tab lists
/// rebuild on every edit, so toggling the parent shows/hides them at once.
/// Additive to the frozen spec API (no spec field): call it right after
/// registering the child.
pub fn set_row_show_when(key: &str, parent_key: &str, value: i32) {
    let Ok(mut state) = MOD_MENU_STATE.lock() else {
        return;
    };
    if let Some(row) = state.contributed_rows.iter_mut().find(|r| r.key == key) {
        row.show_when = Some((parent_key.to_string(), value));
    }
}

/// Remove all contributed rows owned by a mod (matched by exact key
/// membership). Called from a mod's `disable()`. `keys` is the set of row
/// keys to drop.
pub fn remove_rows_for(keys: &[&str]) {
    let Ok(mut state) = MOD_MENU_STATE.lock() else {
        return;
    };
    state
        .contributed_rows
        .retain(|r| !keys.contains(&r.key.as_str()));
}

/// Index of `value` within `values`, or `None` if absent. Used to mirror an
/// externally-set enum value back into the row's `index`.
fn enum_index_of(values: &[i32], value: i32) -> Option<usize> {
    values.iter().position(|&v| v == value)
}

/// The change callback registered for a contributed row, by key.
pub(super) fn on_change_for(key: &str) -> Option<RowChangeCallback> {
    let state = MOD_MENU_STATE.lock().ok()?;
    state
        .contributed_rows
        .iter()
        .find(|r| r.key == key)
        .and_then(|r| r.on_change.clone())
}

/// Toggle a registry mod by id, persist the new enable map, and rebuild the
/// tab lists (the toggled mod's enable()/disable() may have registered or
/// removed contributed rows, and MODS/GLOBAL both render enable state).
pub(super) fn toggle_registry_mod(id: &str, enable: bool) {
    let (toggle_cb, entries_cb) = {
        let Ok(state) = MOD_MENU_STATE.lock() else {
            return;
        };
        (
            state.toggle_callback.clone(),
            state.entries_callback.clone(),
        )
    };
    let Some(toggle_cb) = toggle_cb else {
        return;
    };
    toggle_cb(id, enable);

    // Persist the full enable map from a fresh registry read — the OPERATOR'S
    // INTENT (`requested`), not the effective `enabled` state: a mod that
    // self-disabled on this build/boot (missing site, or a boot-only mod
    // enabled from the menu whose effect lands next launch) must keep its
    // config toggle as the operator set it. Persisting `enabled` here is what
    // silently flipped `custom-resolution` back to false (2026-09-09).
    if let Some(entries_cb) = entries_cb {
        let config: HashMap<String, bool> = entries_cb()
            .into_iter()
            .filter(|e| e.id != "mod-menu")
            .map(|e| (e.id, e.requested))
            .collect();
        crate::mods::config::save_mod_states(&config);
    }

    tabs::rebuild_and_refresh();
}

/// Write `value` into a registration record's kind-specific storage
/// (bool → !=0, scalar → raw, enum → mirrored to the matching index; an
/// out-of-list enum value leaves the index unchanged).
fn apply_row_value(kind: &mut RowKind, value: i32) {
    match kind {
        RowKind::Boolean { value: ref mut v } => *v = value != 0,
        RowKind::Scalar {
            value: ref mut v, ..
        } => *v = value,
        RowKind::Enum {
            ref mut index,
            ref values,
            ..
        } => {
            if let Some(i) = enum_index_of(values, value) {
                *index = i;
            }
        }
        RowKind::Action { .. } => {}
    }
}

/// Update a contributed row's stored value (by key) and rebuild/refresh the
/// display. The owning mod is authoritative — the caller fires `on_change`
/// first; this mirrors the value into the registration store so the next
/// rebuild (and the next open) renders it.
pub(super) fn set_row_value_and_refresh(key: &str, value: i32) {
    {
        let Ok(mut state) = MOD_MENU_STATE.lock() else {
            return;
        };
        if let Some(row) = state.contributed_rows.iter_mut().find(|r| r.key == key) {
            apply_row_value(&mut row.kind, value);
        }
    }
    tabs::rebuild_and_refresh();
}
