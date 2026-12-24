//! Leaving songs out of the song wheel — the owner of the detour on
//! `selectmusic_source_list`.
//!
//! Every consumer of the wheel's list (the rebuild, both song counts) takes its
//! input from one getter, `selectmusic_source_list(model, side,
//! any_filter_active)`, which returns the model's per-side base
//! `vector<shared_ptr<ChartMetadata>>`. The detour returns a shallow copy of it
//! without the entries that a contributor doesn't want.
//!
//! The copy owns nothing: the caller copy-assigns it at once, taking references of
//! its own, on the same thread, before anything can change the base list. So no
//! reference count is touched here. While no contributor is active the game gets
//! its own vector.
//!
//! The detour is installed by the first [`contribute`].

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{addr_of, addr_of_mut, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use retour::GenericDetour;

use crate::core::signatures::SignatureStore;
use crate::core::{hooks, memory};
use crate::{log_error, log_info};

/// `__fastcall(RCX=model, EDX=side, R8B=any_filter_active)` →
/// `vector<shared_ptr<ChartMetadata>>*`.
type SourceListFn = unsafe extern "C" fn(*mut u8, i32, u8) -> *mut u8;

/// One entry: a `shared_ptr<ChartMetadata>`, `{object, control block}`.
pub type Entry = [usize; 2];

/// Somebody who leaves songs out.
#[derive(Clone, Copy)]
pub struct Contributor {
    pub id: &'static str,
    /// Whether it has anything to leave out now. Asked once per list.
    pub is_active: fn() -> bool,
    /// Whether an entry stays.
    ///
    /// # Safety
    /// The entry is one of the game's own list, alive for the call.
    pub keeps: unsafe fn(&Entry) -> bool,
}

static TARGET: AtomicUsize = AtomicUsize::new(0);
static mut HOOK: Option<GenericDetour<SourceListFn>> = None;
/// The contributors, and whether each has been logged at work.
static CONTRIBUTORS: Mutex<Vec<(Contributor, bool)>> = Mutex::new(Vec::new());

/// What the detour hands out: a `{begin, end, capacity}` header and its storage.
/// Only touched on the game's thread.
static mut HEADER: [usize; 3] = [0; 3];
static mut ENTRIES: Vec<Entry> = Vec::new();

const ENTRY_SIZE: usize = std::mem::size_of::<Entry>();

pub fn init(signatures: &SignatureStore) -> bool {
    let Some(target) = signatures.get_address("selectmusic_source_list") else {
        return false;
    };
    TARGET.store(target as usize, Ordering::Release);
    true
}

pub fn is_available() -> bool {
    TARGET.load(Ordering::Acquire) != 0
}

/// Add a contributor, or replace the one with the same id. `false` when the wheel's
/// list can't be changed on this build.
pub fn contribute(contributor: Contributor) -> bool {
    let target = TARGET.load(Ordering::Acquire);
    if target == 0 {
        return false;
    }
    let Ok(mut contributors) = CONTRIBUTORS.lock() else {
        return false;
    };
    unsafe {
        if (*addr_of!(HOOK)).is_none() {
            let target: SourceListFn = std::mem::transmute(target);
            if let Err(e) = hooks::install_enabled(addr_of_mut!(HOOK), target, source_list) {
                log_error!("SongListFilter: failed to hook the source list: {}", e);
                return false;
            }
        }
    }
    contributors.retain(|(c, _)| c.id != contributor.id);
    contributors.push((contributor, false));
    true
}

pub fn withdraw(id: &str) {
    if let Ok(mut contributors) = CONTRIBUTORS.lock() {
        contributors.retain(|(c, _)| c.id != id);
    }
}

unsafe extern "C" fn source_list(model: *mut u8, side: i32, any_filter_active: u8) -> *mut u8 {
    let Some(hook) = (*addr_of!(HOOK)).as_ref() else {
        return null_mut();
    };
    let list = hook.call(model, side, any_filter_active);
    if list.is_null() {
        return list;
    }
    match catch_unwind(AssertUnwindSafe(|| filtered(list))) {
        Ok(filtered) => filtered.unwrap_or(list),
        Err(_) => {
            log_error!("SongListFilter: panic -- the list stays as it was");
            list
        }
    }
}

/// `None` when there is nothing to leave out, or the list isn't one.
unsafe fn filtered(list: *mut u8) -> Option<*mut u8> {
    let active: Vec<Contributor> = CONTRIBUTORS
        .lock()
        .ok()?
        .iter()
        .map(|(c, _)| *c)
        .filter(|c| (c.is_active)())
        .collect();
    if active.is_empty() || !memory::is_readable(list, 24) {
        return None;
    }
    let begin = memory::read_ptr(list) as usize;
    let end = memory::read_ptr(list.add(8)) as usize;
    if begin == 0 || end < begin || (end - begin) % ENTRY_SIZE != 0 {
        return None;
    }
    let count = (end - begin) / ENTRY_SIZE;
    if count > 0 && !memory::is_readable(begin as *const u8, end - begin) {
        return None;
    }
    let source = std::slice::from_raw_parts(begin as *const Entry, count);
    let entries = &mut *addr_of_mut!(ENTRIES);
    entries.clear();
    entries.extend(
        source
            .iter()
            .filter(|entry| active.iter().all(|c| (c.keeps)(entry))),
    );
    log_first(&active, count - entries.len(), count);

    let base = entries.as_ptr() as usize;
    let header = &mut *addr_of_mut!(HEADER);
    *header = [
        base,
        base + entries.len() * ENTRY_SIZE,
        base + entries.capacity() * ENTRY_SIZE,
    ];
    Some(header.as_mut_ptr() as *mut u8)
}

fn log_first(active: &[Contributor], hidden: usize, count: usize) {
    let Ok(mut contributors) = CONTRIBUTORS.lock() else {
        return;
    };
    for (contributor, logged) in contributors.iter_mut() {
        if !*logged && active.iter().any(|a| a.id == contributor.id) {
            *logged = true;
            log_info!(
                "SongListFilter: {} at work -- {} of {} chart entries hidden",
                contributor.id,
                hidden,
                count
            );
        }
    }
}
