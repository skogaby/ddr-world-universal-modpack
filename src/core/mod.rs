//! Core infrastructure — low-level utilities shared across the entire hook DLL.
//!
//! These modules handle the foundational concerns that all other code depends on:
//! finding the game in memory, scanning for function signatures, reading/writing
//! game memory safely, managing function hooks, and logging.
//!
//! Nothing in `core/` depends on game-specific logic — it's all generic infrastructure
//! that could be reused for hooking any Windows DLL.

pub mod afp;
pub mod anm;
pub mod ap2;
pub mod arc;
pub mod art;
pub mod audio;
pub mod battle_sites;
pub mod crash_handler;
pub mod deferred_work;
pub mod entry_steps;
pub mod frame_pump;
pub mod geo;
pub mod hook_transaction;
#[cfg(test)]
mod hook_transaction_tests;
pub mod hooks;
pub mod ifs;
pub mod logger;
pub mod memory;
pub mod memory_patch;
#[cfg(test)]
mod memory_patch_tests;
pub mod module_resolver;
pub mod msvc;
pub mod platform;
pub mod profiling;
pub mod scanner;
pub mod scene_layout;
pub mod signatures;
pub mod sm;
pub mod song_limit_sites;
pub mod ssq;
pub mod sync;
pub mod xact;
