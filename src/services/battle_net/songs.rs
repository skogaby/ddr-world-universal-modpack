//! The songs this cabinet has, for the opponent to compare with its own.
//!
//! The game keeps its songs in a vector sorted by code whose element size
//! differs between builds, so they are looked up one by one with the game's own
//! `find_music_by_mcode` (a binary search: the whole range takes milliseconds,
//! once). Injected StepMania songs are left out: their scores are never saved,
//! and no other cabinet has the same files.

use crate::core::memory;
use crate::core::module_resolver;
use crate::core::signatures::SignatureStore;
use crate::services::{scene_manager, song_list_filter, stepmania};
use crate::types::scenes::battle;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::protocol::SongKey;

type FindMcodeFn = unsafe extern "C" fn(i32) -> *mut u8;
type BasenameFn = unsafe extern "C" fn(*mut u8) -> *const u8;

/// Codes the game and its community's additions use. Injected StepMania songs
/// start at 9,000,000.
const CODES: std::ops::Range<i32> = 1..200_000;
/// `music::Info`'s virtual slot that returns its basename.
const BASENAME_SLOT: usize = 1;
const MAX_BASENAME: usize = 16;

static FIND_MCODE: AtomicUsize = AtomicUsize::new(0);

pub fn init(signatures: &SignatureStore) -> bool {
    let Some(find) = signatures.get_address("find_music_by_mcode") else {
        return false;
    };
    FIND_MCODE.store(find as usize, Ordering::Release);
    true
}

/// Every song of the loaded music database. Game thread only; empty while the
/// database isn't loaded.
pub fn list() -> Vec<SongKey> {
    let find = FIND_MCODE.load(Ordering::Acquire);
    let Some(module) = module_resolver::get_game_module() else {
        return Vec::new();
    };
    if find == 0 {
        return Vec::new();
    }
    let find: FindMcodeFn = unsafe { std::mem::transmute(find) };
    CODES
        .filter(|code| !stepmania::is_injected(*code as u32))
        .filter_map(|code| {
            let info = unsafe { find(code) };
            let name = unsafe { basename(info, &module) }?;
            Some(SongKey::new(code as u32, &name))
        })
        .collect()
}

/// Leave the songs out of the wheel that the opponent doesn't have.
pub fn filter_wheel() -> bool {
    song_list_filter::contribute(song_list_filter::Contributor {
        id: "online-battle",
        is_active: || scene_manager::current_scene() == battle::SONG_SELECT && super::lacks_songs(),
        keeps: is_common,
    })
}

/// A chart entry begins with its song's `shared_ptr<music::Info>`, whose first
/// virtual function returns the code.
unsafe fn is_common(entry: &song_list_filter::Entry) -> bool {
    let chart = entry[0] as *const *const *const usize;
    let Some(module) = module_resolver::get_game_module() else {
        return true;
    };
    let in_module = |p: usize| {
        let base = module.base as usize;
        p >= base && p < base + module.size
    };
    if chart.is_null() || (*chart).is_null() {
        return true;
    }
    let info = *chart;
    let vtable = *info;
    if !in_module(vtable as usize) || !in_module(*vtable) {
        return true;
    }
    let code: unsafe extern "C" fn(*const *const usize) -> i32 = std::mem::transmute(*vtable);
    super::is_common_song(code(info) as u32)
}

unsafe fn basename(info: *mut u8, module: &module_resolver::GameModule) -> Option<Vec<u8>> {
    let in_module = |p: usize| {
        let base = module.base as usize;
        p >= base && p < base + module.size
    };
    if info.is_null() || !memory::is_readable(info, 8) {
        return None;
    }
    let vtable = memory::read_ptr(info) as *const usize;
    if !in_module(vtable as usize) {
        return None;
    }
    let getter = vtable.add(BASENAME_SLOT).read();
    if !in_module(getter) {
        return None;
    }
    let name = std::mem::transmute::<usize, BasenameFn>(getter)(info);
    if name.is_null() || !memory::is_readable(name, MAX_BASENAME) {
        return None;
    }
    let bytes = std::slice::from_raw_parts(name, MAX_BASENAME);
    let end = bytes.iter().position(|b| *b == 0)?;
    (end > 0).then(|| bytes[..end].to_vec())
}
