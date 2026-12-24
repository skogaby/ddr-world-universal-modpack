//! What touches the game: the cabinet gate, the import slots, the side.
//!
//! See the module documentation. Everything is installed at once or not at all;
//! nothing is ever taken out again (the mod's toggle applies at the next launch).

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{addr_of, addr_of_mut, null_mut};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use retour::GenericDetour;

use crate::core::battle_sites::{self, Sites, IMPORTS};
use crate::core::module_resolver::GameModule;
use crate::core::{hooks, memory};
use crate::{log_error, log_info, log_warn};

use super::client::Partner;
use super::protocol::Style;
use super::vsocket::{is_virtual, NetError};
use super::{client, with};

/// `avs_net`'s "nothing now".
const WOULD_BLOCK: i32 = 0x8008_1000_u32 as i32;
/// Any other failure.
const FAILED: i32 = 0x8008_0003_u32 as i32;

/// The beacon: the 16 bytes a cabinet publishes of itself.
mod beacon {
    pub const LEN: usize = 16;
    pub const STYLE: usize = 8;
    pub const GROUP: usize = 12;
    pub const SIDE: usize = 13;
}

/// The matching group shown on the title screen ("A"). Online it means nothing,
/// but 0 is "off".
const GROUP: u8 = 1;

/// The gold cabinet with its usual computer: what the gate asks for.
const GOLD_CLASS: i32 = 6;

static INSTALLED: AtomicBool = AtomicBool::new(false);
static ONLINE: AtomicBool = AtomicBool::new(false);
/// A replacement function panicked: no opponent any more until the next launch.
static BROKEN: AtomicBool = AtomicBool::new(false);

/// Whether the game runs on the virtual network.
pub fn is_online() -> bool {
    ONLINE.load(Ordering::Acquire)
}

pub fn is_installed() -> bool {
    INSTALLED.load(Ordering::Acquire)
}

// ── Installation ────────────────────────────────────────────────────

/// Open the cabinet gate and, with `online`, replace the network. To be called at
/// the `ea3_boot` moment.
pub fn install(module: &GameModule, online: bool) -> Result<(), String> {
    if INSTALLED.load(Ordering::Acquire) {
        return Ok(());
    }
    unsafe {
        let sites = battle_sites::find(module.base, module.size)?;
        open_gate(&sites)?;
        if online {
            hook_search(&sites)?;
            replace_imports(&sites)?;
            ONLINE.store(true, Ordering::Release);
        }
    }
    INSTALLED.store(true, Ordering::Release);
    Ok(())
}

static CLASSIFIER: AtomicUsize = AtomicUsize::new(0);

type ClassifierFn = unsafe extern "C" fn() -> i32;

/// The cabinet's class, for the battle gate only: any cabinet passes for gold.
unsafe extern "C" fn gate_class() -> i32 {
    let real: ClassifierFn = std::mem::transmute(CLASSIFIER.load(Ordering::Acquire));
    let class = real();
    if (6..=8).contains(&class) {
        class
    } else {
        GOLD_CLASS
    }
}

unsafe fn open_gate(sites: &Sites) -> Result<(), String> {
    CLASSIFIER.store(sites.classifier as usize, Ordering::Release);
    // The DLL may be further away than a call reaches.
    let thunk = memory::alloc_near_rel32(sites.gate_calls[0], 16)
        .map_err(|e| format!("no memory near the gate: {e:?}"))?;
    let mut jump = vec![0xFF, 0x25, 0, 0, 0, 0]; // JMP [RIP+0]
    jump.extend((gate_class as *const () as usize as u64).to_le_bytes());
    std::ptr::copy_nonoverlapping(jump.as_ptr(), thunk, jump.len());

    let mut patches = Vec::new();
    for &call in &sites.gate_calls {
        let relative = thunk as i64 - (call as i64 + 5);
        let relative = i32::try_from(relative).map_err(|_| "the gate is out of reach")?;
        let stock = std::slice::from_raw_parts(call, 5).to_vec();
        let mut patched = vec![0xE8];
        patched.extend(relative.to_le_bytes());
        patches.push((call as *mut u8, stock, patched));
    }
    for (i, (at, stock, patched)) in patches.iter().enumerate() {
        if let Err(e) = memory::apply_checked_patch(*at, stock, patched) {
            for (at, stock, patched) in &patches[..i] {
                let _ = memory::apply_checked_patch(*at, patched, stock);
            }
            return Err(format!("gate call {i}: {e:?}"));
        }
    }
    Ok(())
}

/// The original functions, in the order of [`IMPORTS`].
static ORIGINALS: [AtomicUsize; IMPORTS.len()] = [const { AtomicUsize::new(0) }; IMPORTS.len()];

/// The original of a slot, as a function.
macro_rules! original {
    ($index:expr, fn($($arg:ty),*) $(-> $ret:ty)?) => {
        std::mem::transmute::<usize, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(
            ORIGINALS[$index].load(Ordering::Acquire),
        )
    };
}

unsafe fn replace_imports(sites: &Sites) -> Result<(), String> {
    let replacements: [*const (); IMPORTS.len()] = [
        net_ctrl as *const (),
        net_socket as *const (),
        net_setsockopt as *const (),
        net_bind as *const (),
        net_connect as *const (),
        net_listen as *const (),
        net_accept as *const (),
        net_close as *const (),
        net_send as *const (),
        net_sendto as *const (),
        net_recv as *const (),
        net_recvfrom as *const (),
        net_poll as *const (),
        net_get_peername as *const (),
        circle_create as *const (),
        circle_destroy as *const (),
        circle_regist_callback as *const (),
        circle_write_data as *const (),
        node_open as *const (),
        node_close as *const (),
        node_next as *const (),
        node_read_addr as *const (),
        node_read_tag as *const (),
        node_read_data as *const (),
    ];
    for (i, slot) in sites.slots.iter().enumerate() {
        ORIGINALS[i].store(memory::read_ptr(*slot) as usize, Ordering::Release);
    }
    for (i, slot) in sites.slots.iter().enumerate() {
        let stock = ORIGINALS[i].load(Ordering::Acquire).to_le_bytes();
        let ours = (replacements[i] as usize).to_le_bytes();
        if let Err(e) = memory::apply_checked_patch(*slot as *mut u8, &stock, &ours) {
            for (j, slot) in sites.slots[..i].iter().enumerate() {
                let stock = ORIGINALS[j].load(Ordering::Acquire).to_le_bytes();
                let ours = (replacements[j] as usize).to_le_bytes();
                let _ = memory::apply_checked_patch(*slot as *mut u8, &ours, &stock);
            }
            return Err(format!("{}: {e:?}", IMPORTS[i].2));
        }
    }
    Ok(())
}

// ── The side ────────────────────────────────────────────────────────

type WaitSearchFn = unsafe extern "C" fn(*mut u8) -> i32;

static mut WAIT_SEARCH: Option<GenericDetour<WaitSearchFn>> = None;

unsafe fn hook_search(sites: &Sites) -> Result<(), String> {
    let target: WaitSearchFn = std::mem::transmute(sites.wait_search);
    hooks::install_enabled(addr_of_mut!(WAIT_SEARCH), target, wait_search)
        .map_err(|e| format!("the matching search: {e}"))
}

/// A step of the game's search. In its second step it publishes the style, in the
/// third it reads this cabinet's side, for good. So the search on the server
/// starts between them, and the game is held there until the server has said which
/// side to take.
unsafe extern "C" fn wait_search(manager: *mut u8) -> i32 {
    const WORKING: i32 = 0;
    let pending = catch_unwind(|| {
        let style = own_beacon().and_then(|b| Style::from_code(b[beacon::STYLE]));
        let pending = with(|c| {
            if let (true, Some(style)) = (c.is_idle(), style) {
                c.search(style, Instant::now());
            }
            c.role_pending() && c.partner(Instant::now()) != Partner::Absent
        })
        .unwrap_or(false);
        if !pending {
            write_beacon_fields();
        }
        pending
    })
    .unwrap_or(false);
    if pending {
        return WORKING;
    }
    match (*addr_of!(WAIT_SEARCH)).as_ref() {
        Some(hook) => hook.call(manager),
        None => WORKING,
    }
}

/// After a battle: the next search must not take this one's style for its own.
pub fn forget_style() {
    let at = OWN_BEACON.load(Ordering::Acquire);
    if ONLINE.load(Ordering::Acquire) && !at.is_null() {
        unsafe { (at.add(beacon::STYLE) as *mut i32).write_unaligned(-1) };
    }
}

// ── Discovery ───────────────────────────────────────────────────────

type CircleCallback = unsafe extern "C" fn(*mut c_void, u32, *mut c_void) -> bool;

/// What stands for a find-circle object: only its address matters.
static CIRCLE: u64 = 0x4245_4154_4C45;

/// The game's own beacon, inside its network state (`write_data`'s argument).
static OWN_BEACON: AtomicPtr<u8> = AtomicPtr::new(null_mut());
/// The game's callback, and its argument.
static CALLBACK: Mutex<Option<(CircleCallback, usize)>> = Mutex::new(None);
/// Our soft id with its suffix, as the game gave it: the partner carries the same.
static TAG: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// What the game was last told of: the partner, and our own beacon.
static SHOWN: Mutex<Option<(Partner, [u8; beacon::LEN])>> = Mutex::new(None);

fn circle() -> *mut c_void {
    addr_of!(CIRCLE) as *mut c_void
}

unsafe fn own_beacon() -> Option<[u8; beacon::LEN]> {
    let at = OWN_BEACON.load(Ordering::Acquire);
    (!at.is_null()).then(|| std::ptr::read_unaligned(at as *const [u8; beacon::LEN]))
}

/// The game fills in the operator's group and side whenever the ark's mode
/// changes; online they are ours.
unsafe fn write_beacon_fields() {
    let at = OWN_BEACON.load(Ordering::Acquire);
    if at.is_null() {
        return;
    }
    let side = with(|c| c.role()).flatten().map_or(0, |role| role.side());
    at.add(beacon::GROUP).write_volatile(GROUP);
    at.add(beacon::SIDE).write_volatile(side);
}

fn partner() -> Partner {
    if BROKEN.load(Ordering::Acquire) {
        return Partner::Absent;
    }
    with(|c| c.partner(Instant::now())).unwrap_or(Partner::Absent)
}

/// Once a frame on the game thread: keep our beacon's fields, and have the game
/// look again when something has changed.
pub fn tick() {
    if !ONLINE.load(Ordering::Acquire) {
        return;
    }
    with(|c| c.tick(Instant::now()));
    unsafe {
        write_beacon_fields();
        let Some(own) = own_beacon() else {
            return;
        };
        let now = (partner(), own);
        let changed = SHOWN
            .lock()
            .map(|mut shown| {
                let before = shown.replace(now);
                if before.map(|(partner, _)| partner) != Some(now.0) {
                    log_info!("BattleNet: partner {:?}", now.0);
                }
                before != Some(now)
            })
            .unwrap_or(false);
        if !changed {
            return;
        }
        let callback = CALLBACK.lock().ok().and_then(|c| *c);
        if let Some((callback, context)) = callback {
            // CHANGE_NODE: the game collects its partners anew.
            callback(circle(), 4, context as *mut c_void);
        }
    }
}

unsafe extern "C" fn circle_create(
    _interface: u32,
    key: *const u8,
    _config: *mut c_void,
) -> *mut c_void {
    if !key.is_null() {
        let tag = std::ffi::CStr::from_ptr(key.cast()).to_bytes().to_vec();
        if let Ok(mut t) = TAG.lock() {
            *t = tag;
        }
    }
    log_info!("BattleNet: the game's discovery is virtual (no broadcast, no port)");
    circle()
}

unsafe extern "C" fn circle_destroy(_circle: *mut c_void) {
    if let Ok(mut c) = CALLBACK.lock() {
        *c = None;
    }
    OWN_BEACON.store(null_mut(), Ordering::Release);
}

unsafe extern "C" fn circle_regist_callback(
    _circle: *mut c_void,
    callback: Option<CircleCallback>,
    context: *mut c_void,
    _mask: u32,
) {
    if let Ok(mut c) = CALLBACK.lock() {
        *c = callback.map(|f| (f, context as usize));
    }
}

/// The game publishes its beacon. It passes the address of its own copy, which is
/// all that is needed of it.
unsafe extern "C" fn circle_write_data(_circle: *mut c_void, data: *const u8, size: u32) -> i32 {
    if size as usize == beacon::LEN {
        OWN_BEACON.store(data as *mut u8, Ordering::Release);
    }
    size as i32
}

/// The one node there is, at the time it was asked for.
struct Node {
    beacon: [u8; beacon::LEN],
    tag: Vec<u8>,
}

unsafe extern "C" fn node_open(_circle: *mut c_void, _filter: *const u8) -> *mut Node {
    let node = catch_unwind(|| {
        let partner = partner();
        if partner == Partner::Absent {
            return None;
        }
        // Ourselves, on the other side: then the mode, the screen and the switch
        // are what this build of the game asks of a partner.
        let mut beacon = own_beacon()?;
        beacon[beacon::GROUP] = GROUP;
        beacon[beacon::SIDE] ^= 1;
        if partner == Partner::Visible {
            // No style: seen, but not to be connected to.
            beacon[beacon::STYLE..beacon::STYLE + 4].fill(0xFF);
        }
        let tag = TAG.lock().map(|t| t.clone()).unwrap_or_default();
        Some(Node { beacon, tag })
    });
    match node {
        Ok(Some(node)) => Box::into_raw(Box::new(node)),
        _ => null_mut(),
    }
}

unsafe extern "C" fn node_close(node: *mut Node) {
    if !node.is_null() {
        drop(Box::from_raw(node));
    }
}

unsafe extern "C" fn node_next(_node: *mut Node) -> i32 {
    0
}

unsafe extern "C" fn node_read_addr(node: *mut Node, address: *mut [u8; 4]) -> i32 {
    if node.is_null() || address.is_null() {
        return -1;
    }
    address.write_unaligned([10, 0, 0, 1]);
    1
}

unsafe extern "C" fn node_read_tag(node: *mut Node, tag: *mut u8, room: i32) -> i32 {
    let Some(node) = node.as_ref() else {
        return -1;
    };
    let len = node.tag.len();
    if tag.is_null() || room <= 0 || len >= room as usize {
        return 0;
    }
    std::ptr::copy_nonoverlapping(node.tag.as_ptr(), tag, len);
    tag.add(len).write(0);
    len as i32
}

unsafe extern "C" fn node_read_data(
    node: *mut Node,
    data: *mut u8,
    room: u32,
    size: u32,
    offset: u32,
) -> i32 {
    let Some(node) = node.as_ref() else {
        return -1;
    };
    let len = (size.min(room) as usize).min(beacon::LEN);
    if data.is_null() || offset != 0 {
        return 0;
    }
    std::ptr::copy_nonoverlapping(node.beacon.as_ptr(), data, len);
    len as i32
}

// ── Sockets ─────────────────────────────────────────────────────────

/// The address the game believes it has. The opponent's game must see the same
/// one: the guest finds itself in the host's list by it. A made-up one, so that
/// no cabinet learns another's.
fn own_address() -> [u8; 4] {
    static ADDRESS: std::sync::OnceLock<[u8; 4]> = std::sync::OnceLock::new();
    *ADDRESS.get_or_init(|| {
        use std::hash::{BuildHasher, Hasher};
        let random = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
            .to_le_bytes();
        [10, random[0], random[1], random[2].clamp(1, 254)]
    })
}

/// Run a socket operation; a panic must not reach the game.
fn guarded(f: impl FnOnce() -> Result<i32, NetError>) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(n)) => n,
        Ok(Err(NetError::WouldBlock)) => WOULD_BLOCK,
        Ok(Err(NetError::Failed)) => FAILED,
        Err(_) => {
            if !BROKEN.swap(true, Ordering::AcqRel) {
                log_error!(
                    "BattleNet: panic in a socket call -- no online battle until the next launch"
                );
            }
            FAILED
        }
    }
}

fn sockets<T>(
    f: impl FnOnce(&mut super::vsocket::Sockets) -> Result<T, NetError>,
) -> Result<T, NetError> {
    match client().as_mut() {
        Some(client) => f(&mut client.sockets),
        None => Err(NetError::Failed),
    }
}

/// `avs_net_ctrl(kind, out, size)`: kind 0 is this machine's addresses, asked only
/// by `LibComm::Init`.
unsafe extern "C" fn net_ctrl(kind: i32, out: *mut u8, size: i32) -> i32 {
    let n = original!(0, fn(i32, *mut u8, i32) -> i32)(kind, out, size);
    if kind == 0 && !out.is_null() && size >= 4 {
        (out as *mut [u8; 4]).write_unaligned(own_address());
        return n.max(4);
    }
    n
}

unsafe extern "C" fn net_socket(kind: i32) -> i32 {
    match kind {
        0 | 1 => guarded(|| sockets(|s| Ok(s.open(kind == 1)))),
        _ => original!(1, fn(i32) -> i32)(kind),
    }
}

unsafe extern "C" fn net_setsockopt(fd: i32, option: i32, value: *const c_void, size: i32) -> i32 {
    if is_virtual(fd) {
        return 0;
    }
    original!(2, fn(i32, i32, *const c_void, i32) -> i32)(fd, option, value, size)
}

unsafe extern "C" fn net_bind(fd: i32, address: u32, port: u16) -> i32 {
    if is_virtual(fd) {
        return guarded(|| sockets(|s| s.bind(fd, port).map(|()| 0)));
    }
    original!(3, fn(i32, u32, u16) -> i32)(fd, address, port)
}

unsafe extern "C" fn net_connect(fd: i32, address: u32, port: u16) -> i32 {
    if is_virtual(fd) {
        return guarded(|| sockets(|s| s.connect(fd, own_address()).map(|()| 0)));
    }
    original!(4, fn(i32, u32, u16) -> i32)(fd, address, port)
}

unsafe extern "C" fn net_listen(fd: i32, backlog: i32) -> i32 {
    if is_virtual(fd) {
        return guarded(|| sockets(|s| s.listen(fd).map(|()| 0)));
    }
    original!(5, fn(i32, i32) -> i32)(fd, backlog)
}

unsafe extern "C" fn net_accept(fd: i32, address: *mut [u8; 4], port: *mut u16) -> i32 {
    if !is_virtual(fd) {
        return original!(6, fn(i32, *mut [u8; 4], *mut u16) -> i32)(fd, address, port);
    }
    guarded(|| {
        let (accepted, from) = sockets(|s| s.accept(fd))?;
        if !address.is_null() {
            address.write_unaligned(from);
        }
        if !port.is_null() {
            port.write_unaligned(5700);
        }
        Ok(accepted)
    })
}

unsafe extern "C" fn net_close(fd: i32) -> i32 {
    if is_virtual(fd) {
        return guarded(|| {
            sockets(|s| {
                s.close(fd);
                Ok(0)
            })
        });
    }
    original!(7, fn(i32) -> i32)(fd)
}

unsafe extern "C" fn net_send(fd: i32, data: *const u8, size: i32) -> i32 {
    if !is_virtual(fd) {
        return original!(8, fn(i32, *const u8, i32) -> i32)(fd, data, size);
    }
    guarded(|| {
        let data = bytes(data, size)?;
        sockets(|s| s.send(fd, data)).map(|n| n as i32)
    })
}

unsafe extern "C" fn net_sendto(
    fd: i32,
    data: *const u8,
    size: i32,
    address: u32,
    port: u16,
) -> i32 {
    if !is_virtual(fd) {
        return original!(9, fn(i32, *const u8, i32, u32, u16) -> i32)(
            fd, data, size, address, port,
        );
    }
    guarded(|| {
        let data = bytes(data, size)?;
        sockets(|s| s.send_to(fd, data)).map(|n| n as i32)
    })
}

unsafe extern "C" fn net_recv(fd: i32, buffer: *mut u8, size: i32) -> i32 {
    if !is_virtual(fd) {
        return original!(10, fn(i32, *mut u8, i32) -> i32)(fd, buffer, size);
    }
    guarded(|| {
        let buffer = bytes_mut(buffer, size)?;
        sockets(|s| s.recv(fd, buffer)).map(|n| n as i32)
    })
}

unsafe extern "C" fn net_recvfrom(
    fd: i32,
    buffer: *mut u8,
    size: i32,
    address: *mut [u8; 4],
    port: *mut u16,
) -> i32 {
    if !is_virtual(fd) {
        return original!(11, fn(i32, *mut u8, i32, *mut [u8; 4], *mut u16) -> i32)(
            fd, buffer, size, address, port,
        );
    }
    guarded(|| {
        let buffer = bytes_mut(buffer, size)?;
        let (n, from_port) = sockets(|s| s.recv_from(fd, buffer))?;
        if !address.is_null() {
            address.write_unaligned([10, 0, 0, 1]);
        }
        if !port.is_null() {
            port.write_unaligned(from_port);
        }
        Ok(n as i32)
    })
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: u16,
    revents: u16,
    error: i32,
}

/// The game polls only a connection it is making, and those are made at once: so
/// this is for completeness.
unsafe extern "C" fn net_poll(fds: *mut PollFd, count: i32, timeout: i32) -> i32 {
    if fds.is_null() || count != 1 || !is_virtual((*fds).fd) {
        return original!(12, fn(*mut PollFd, i32, i32) -> i32)(fds, count, timeout);
    }
    guarded(|| {
        let fd = (*fds).fd;
        let connected = sockets(|s| s.peer(fd)).is_ok();
        (*fds).revents = (*fds).events;
        (*fds).error = if connected { 0 } else { FAILED };
        Ok(1)
    })
}

unsafe extern "C" fn net_get_peername(fd: i32, address: *mut [u8; 4], port: *mut u16) -> i32 {
    if !is_virtual(fd) {
        return original!(13, fn(i32, *mut [u8; 4], *mut u16) -> i32)(fd, address, port);
    }
    guarded(|| {
        let peer = sockets(|s| s.peer(fd))?;
        if !address.is_null() {
            address.write_unaligned(peer);
        }
        if !port.is_null() {
            port.write_unaligned(5700);
        }
        Ok(0)
    })
}

unsafe fn bytes<'a>(data: *const u8, size: i32) -> Result<&'a [u8], NetError> {
    match usize::try_from(size) {
        Ok(size) if !data.is_null() => Ok(std::slice::from_raw_parts(data, size)),
        _ => Err(NetError::Failed),
    }
}

unsafe fn bytes_mut<'a>(data: *mut u8, size: i32) -> Result<&'a mut [u8], NetError> {
    match usize::try_from(size) {
        Ok(size) if !data.is_null() => Ok(std::slice::from_raw_parts_mut(data, size)),
        _ => Err(NetError::Failed),
    }
}

/// Log song picks that were stopped (see `vsocket`).
/// `true` when there was one.
pub fn report_unknown_song() -> bool {
    if let Some(unknown) = with(|c| c.sockets.take_unknown_song()).flatten() {
        log_warn!(
            "BattleNet: song {} ({}) isn't one that both cabinets have -- connection closed, the game goes on as a normal one",
            unknown.song,
            if unknown.incoming { "the opponent's pick" } else { "our pick" }
        );
        return true;
    }
    false
}
