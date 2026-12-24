//! The matching screen's text line, the notices, and the menu rows.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::mods::mod_menu::{self, DigitRowSpec, EnumRowSpec};
use crate::services::battle_net::{self, Status};
use crate::services::{input_manager, scene_manager, toast, widget_renderer};
use crate::types::buttons::{button, InputEvent, InputEventType};
use crate::types::scenes::{battle, scene};
use crate::widgets::text_widget::{TextAlignment, TextWidget};
use crate::{log_info, log_warn};

use super::logic::{self, WaitingNotice};
use super::settings::{Transport, ROOM_DIGITS};
use super::{edit_settings, settings, MOD_ID};

/// Below the matching screen's CAUTION card.
const LINE: (f32, f32) = (640.0, 596.0);
const LINE_SCALE: f32 = 0.9;
const NOTICE_MS: u64 = 4000;

pub const ROWS: [&str; 3] = [TRANSPORT_ROW, ROOM_ROW, NOTICES_ROW];
const TRANSPORT_ROW: &str = "online-battle-transport";
const ROOM_ROW: &str = "online-battle-room";
const NOTICES_ROW: &str = "online-battle-notices";

struct Ui {
    /// Since when the matching screen is open.
    matching: Option<Instant>,
    shown: Option<String>,
    waiting: WaitingNotice,
}

static UI: Mutex<Ui> = Mutex::new(Ui {
    matching: None,
    shown: None,
    waiting: WaitingNotice::new(),
});

static WIDGET: Mutex<Option<TextWidget>> = Mutex::new(None);

pub fn start() {
    input_manager::on_input_event(Arc::new(on_input));
}

pub fn on_scene(next: i32) {
    if let Ok(mut ui) = UI.lock() {
        ui.matching = (next == battle::MATCHING).then(Instant::now);
    }
}

/// Once a frame.
pub fn update() {
    let scene_id = scene_manager::current_scene();
    let status = battle_net::status();
    let (line, notice) = {
        let Ok(mut ui) = UI.lock() else {
            return;
        };
        let settings = settings();
        let line = (ui.matching.is_some() && status == Status::Searching)
            .then(|| logic::search_text(&settings.room));
        let listening = settings.waiting_notices
            && status == Status::Idle
            && matches!(
                scene_id,
                scene::TITLE_SCREEN | scene::ATTRACT_DEMO | scene::EAM_ENTRY | scene::MODE_SELECT
            );
        let notice = ui.waiting.update(battle_net::waiting(), listening);
        let changed = ui.shown != line;
        ui.shown.clone_from(&line);
        (changed.then_some(line), notice)
    };
    if let Some(line) = line {
        show_line(line);
    }
    if let Some(notice) = notice {
        log_info!("OnlineBattle: {}", notice);
        toast::flash_with_hold(notice, NOTICE_MS);
    }
}

pub fn notify(text: &str) {
    toast::flash_with_hold(text, NOTICE_MS);
}

fn show_line(line: Option<String>) {
    if !widget_renderer::is_available() {
        return;
    }
    widget_renderer::run_on_render_thread(move || {
        let Ok(mut widget) = WIDGET.lock() else {
            return;
        };
        let Some(line) = line else {
            if let Some(w) = widget.as_ref() {
                w.hide();
            }
            return;
        };
        if widget.is_none() {
            *widget = widget_renderer::create_text_widget();
            if let Some(w) = widget.as_ref() {
                w.set_system_outline();
                w.set_alignment(TextAlignment::Center);
                w.set_scale(LINE_SCALE, LINE_SCALE);
                w.set_position(LINE.0, LINE.1);
                w.set_color(1.0, 1.0, 1.0, 1.0);
            }
        }
        if let Some(w) = widget.as_ref() {
            w.set_text(&line);
            w.show();
        }
    });
}

fn on_input(event: &InputEvent) {
    if event.event_type != InputEventType::Pressed || event.button != button::START {
        return;
    }
    let Some(since) = UI.lock().ok().and_then(|ui| ui.matching) else {
        return;
    };
    let searching = battle_net::status() == Status::Searching;
    if logic::start_cancels(since.elapsed(), searching) {
        log_info!("OnlineBattle: the player cancels the search");
        battle_net::cancel_search();
        notify("BATTLE SEARCH CANCELLED");
    }
}

pub fn register_rows() {
    let settings = settings();
    mod_menu::register_enum_row(EnumRowSpec {
        key: TRANSPORT_ROW.into(),
        label: "Transport".into(),
        hint: "ONLINE finds opponents through the network service, LAN plays against a cabinet next to this one. Applies at the next launch".into(),
        parent_row_key: Some(MOD_ID.into()),
        values: vec![0, 1],
        labels: vec!["ONLINE".into(), "LAN".into()],
        initial_value: i32::from(settings.transport == Transport::Lan),
        on_change: Arc::new(|value| {
            edit_settings(|s| {
                s.transport = if value == 1 {
                    Transport::Lan
                } else {
                    Transport::Online
                };
            });
        }),
    });
    mod_menu::register_digit_row(DigitRowSpec {
        key: ROOM_ROW.into(),
        label: "Room Code".into(),
        hint: "Only cabinets with the same code meet. Press RIGHT, then type four digits on the pinpad; START clears it for the public queue".into(),
        parent_row_key: Some(MOD_ID.into()),
        digits: ROOM_DIGITS,
        initial: settings.room.clone(),
        empty_text: "PUBLIC".into(),
        on_commit: Arc::new(|room| {
            edit_settings(|s| s.room = room.to_owned());
            battle_net::set_room(room);
            if room.is_empty() && super::needs_room() {
                log_warn!("OnlineBattle: without a room this cabinet can't battle (autoplay is allowed)");
            }
        }),
    });
    mod_menu::register_enum_row(EnumRowSpec {
        key: NOTICES_ROW.into(),
        label: "Waiting Notices".into(),
        hint: "Say on the title and mode select screens when an opponent is waiting".into(),
        parent_row_key: Some(MOD_ID.into()),
        values: vec![0, 1],
        labels: vec!["OFF".into(), "ON".into()],
        initial_value: i32::from(settings.waiting_notices),
        on_change: Arc::new(|value| edit_settings(|s| s.waiting_notices = value == 1)),
    });
}
