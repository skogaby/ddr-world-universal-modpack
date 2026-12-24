//! Online Battle — the game's two-cabinet battle over the internet.
//!
//! DDR World lets two cabinets in one shop play against each other, but only on
//! the gold cabinet and only on one network. This mod opens it on every cabinet
//! and, with TRANSPORT = ONLINE, replaces the shop's network with a link to
//! bemani-buddy, which finds an opponent and relays between the two games. With
//! TRANSPORT = LAN only the cabinet restriction goes.
//!
//! The network itself is `services::battle_net`; what other mods do during a
//! battle hangs on `services::battle_session`. This mod sets both up and is the
//! part the player sees.
//!
//! **Boot.** The game sets its battle network up once, at its start, so the mod's
//! toggle and TRANSPORT apply at the next launch. [`register_ea3_boot_hook`] is
//! called from `lib.rs` step 0. [`Mod::is_active`] says whether the mod can work,
//! not whether it does this time.
//!
//! **Config** (`online_battle`): `transport` ("online" / "lan"), `room` (four
//! digits, or empty for the public queue), `waiting_notices`, and `server_url`
//! (operator only: a battle server other than the e-amusement one).
//!
//! Online, `DDR_DISABLE_AUTOPLAY_MARK=1` allows autoplay in battle, for testing;
//! such a cabinet meets others only in a room.

mod logic;
pub mod settings;
mod ui;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::mods::autoplay;
use crate::mods::config as mod_config;
use crate::mods::mod_menu;
use crate::mods::mod_toggles::mod_enabled_in_config;
use crate::mods::mod_trait::{Mod, ModContext};
use crate::services::battle_net::client::{Client, Identity, Notice};
use crate::services::battle_net::protocol::PeerState;
use crate::services::battle_net::{self, engine, link, protocol, songs};
use crate::services::{battle_session, ident_override, input_manager, scene_manager};
use crate::types::scenes::{battle, scene};
use crate::{log_info, log_warn};

use settings::{Settings, Transport};

const MOD_ID: &str = "online-battle";

/// The scenes at which nobody minds the few milliseconds of listing the songs.
static WANT_SONGS: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(false);

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);

/// The section as it was at the start, with the menu's changes since.
fn settings() -> Settings {
    let load = || Settings::from_json(mod_config::get().and_then(|c| c.online_battle.as_ref()));
    match SETTINGS.lock() {
        Ok(mut settings) => settings.get_or_insert_with(load).clone(),
        Err(_) => load(),
    }
}

/// Change a setting, and write the section.
fn edit_settings(edit: impl FnOnce(&mut Settings)) {
    let mut changed = settings();
    edit(&mut changed);
    mod_config::save_json_key("online_battle", changed.to_json());
    if let Ok(mut settings) = SETTINGS.lock() {
        *settings = Some(changed);
    }
}

/// Whether this cabinet may battle only in a room.
fn needs_room() -> bool {
    autoplay::watermark_suppressed_by_env()
}

/// Register the boot-time part (see the module documentation). Call before the
/// launcher boots ea3.
pub fn register_ea3_boot_hook() {
    ident_override::on_ea3_boot(|early| {
        let enabled = mod_config::get().is_some_and(|c| mod_enabled_in_config(&c.mods, MOD_ID));
        if !enabled {
            return;
        }
        if !early {
            log_warn!("OnlineBattle: the game has started already -- no battle this time");
            return;
        }
        let Some(module) = crate::core::module_resolver::get_game_module() else {
            log_warn!("OnlineBattle: gamemdx isn't there at ea3_boot -- no battle this time");
            return;
        };
        let online = settings().transport == Transport::Online;
        match engine::install(&module, online) {
            Ok(()) => log_info!(
                "OnlineBattle: battle is open on this cabinet ({})",
                if online { "online" } else { "LAN" }
            ),
            Err(reason) => log_warn!("OnlineBattle: {} -- battle stays as it was", reason),
        }
    });
}

pub struct OnlineBattleMod {
    can_work: bool,
}

impl OnlineBattleMod {
    pub fn new() -> Self {
        OnlineBattleMod { can_work: false }
    }
}

impl Mod for OnlineBattleMod {
    fn id(&self) -> &str {
        MOD_ID
    }

    fn name(&self) -> &str {
        "Online Battle"
    }

    fn description(&self) -> &str {
        "Two-cabinet battle on any cabinet, over the internet or LAN (applies at the next launch)"
    }

    fn required_signatures(&self) -> &[&str] {
        &[]
    }

    fn init(&mut self, ctx: &ModContext) -> bool {
        self.can_work =
            engine::is_installed() || ctx.signatures.get_address("battle_wait_search").is_some();
        if !songs::init(ctx.signatures) {
            log_warn!("OnlineBattle: no song list -- songs aren't compared");
        }
        self.can_work
    }

    fn enable(&mut self) {
        ui::register_rows();
        if ENABLED.swap(true, Ordering::AcqRel) || !engine::is_online() {
            return;
        }
        if start() {
            ui::start();
            if !songs::filter_wheel() {
                log_warn!("OnlineBattle: songs the opponent lacks stay on the wheel");
            }
            WANT_SONGS.store(true, Ordering::Release);
            input_manager::on_frame(Arc::new(on_frame));
            scene_manager::on_scene_change(Box::new(on_scene));
            battle_session::on_change(on_battle);
        }
    }

    fn disable(&mut self) {
        // The network stays: the game can't be given another one now.
        mod_menu::remove_rows_for(&ui::ROWS);
    }

    fn is_active(&self) -> bool {
        self.can_work
    }
}

fn start() -> bool {
    let settings = settings();
    let Some(config) = ident_override::boot_config() else {
        log_warn!("OnlineBattle: the e-amusement configuration is unknown -- no link");
        return false;
    };
    let services = if settings.server_url.is_empty() {
        &config.services
    } else {
        &settings.server_url
    };
    let Some(url) = protocol::link_url(services) else {
        log_warn!(
            "OnlineBattle: {:?} isn't a server's URL -- no link",
            services
        );
        return false;
    };
    let room = settings.room.clone();
    if room.is_empty() && needs_room() {
        log_warn!(
            "OnlineBattle: DDR_DISABLE_AUTOPLAY_MARK is set, so this cabinet battles only in a room -- set ROOM CODE"
        );
    }
    log_info!(
        "OnlineBattle: server {}, {}",
        url,
        if room.is_empty() {
            "public queue"
        } else {
            "in a room"
        }
    );
    let identity = Identity {
        pcbid: config.pcbid.clone(),
        soft_id: config.soft_id.clone(),
        modpack_version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    battle_net::start(Client::new(identity, room, needs_room()));
    link::start(url);
    true
}

fn on_scene(_previous: i32, next: i32) {
    ui::on_scene(next);
    if matches!(
        next,
        scene::TITLE_SCREEN | scene::EAM_ENTRY | scene::MODE_SELECT
    ) && WANT_SONGS.load(Ordering::Acquire)
    {
        let started = std::time::Instant::now();
        let list = songs::list();
        if !list.is_empty() {
            WANT_SONGS.store(false, Ordering::Release);
            log_info!(
                "OnlineBattle: {} songs listed in {} ms",
                list.len(),
                started.elapsed().as_millis()
            );
            battle_net::set_songs(list);
        }
    }
}

fn on_battle(begins: bool) {
    if !begins {
        battle_net::end("the game left the battle");
    }
}

fn on_frame() {
    battle_net::tick();
    ui::update();
    if engine::report_unknown_song() {
        ui::notify("THAT SONG IS NOT ON BOTH CABINETS");
    }
    for notice in battle_net::take_notices() {
        match notice {
            Notice::LinkUp { battle_enabled } => log_info!(
                "OnlineBattle: linked{}",
                if battle_enabled {
                    ""
                } else {
                    " -- battle is switched off on this server"
                }
            ),
            Notice::LinkLost => log_info!("OnlineBattle: link lost"),
            Notice::Role(role) => log_info!("OnlineBattle: searching as the {:?}", role),
            Notice::Paired { songs } => {
                log_info!("OnlineBattle: opponent found, {} songs in common", songs);
            }
            Notice::Peer(state) => {
                log_info!("OnlineBattle: opponent {:?}", state);
                let over = scene_manager::current_scene() >= battle::FINAL_RESULTS;
                if state == PeerState::Left && !over {
                    ui::notify("THE OPPONENT HAS LEFT");
                }
            }
            Notice::Refused {
                code,
                message,
                fatal,
            } => log_warn!(
                "OnlineBattle: the server says {} ({}){}",
                code,
                message,
                if fatal { " and ends the link" } else { "" }
            ),
        }
    }
}
