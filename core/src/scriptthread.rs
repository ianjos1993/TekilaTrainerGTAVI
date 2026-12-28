// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::locate::Game;
use crate::log;
use crate::mem::read;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

pub const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
pub const IS_WAYPOINT_ACTIVE: u64 = 0x3954_A11B_DFD4_E440;
pub const GET_WAYPOINT_COORDS: u64 = 0x3C08_78C4_D64C_F2F8;
pub const GET_CLOSEST_VEHICLE: u64 = 0xC9BA_E7E4_AD0B_A2FC;
pub const GET_VEHICLE_ENGINE_HEALTH: u64 = 0xBC4D_DF7E_6F24_0053;
pub const GET_VEHICLE_PETROL_TANK_HEALTH: u64 = 0x92AF_6741_E1A5_64CA;
pub const SET_VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
pub const SET_VEHICLE_ON_GROUND_PROPERLY: u64 = 0xFE1F_80AD_8D9C_CCDA;
pub const ACTIVATE_PHYSICS: u64 = 0x0F1D_F8CF_8EFC_EE52;
pub const IS_VEHICLE_DRIVEABLE: u64 = 0xF09D_8C86_4792_D64E;
pub const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
pub const SET_ENTITY_COORDS: u64 = 0xF9F5_FD94_F97B_C258;
pub const GET_ID_OF_THIS_THREAD: u64 = 0x9410_969F_AAAD_A3CB;

const EXPECT: u64 = u64::from_le_bytes([0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x83]);

/// Leave PLAYER_PED_ID free for PandaMart regardless of plugin load order.
const TICK_CANDIDATES: &[(&str, u64)] = &[
    ("GET_GAME_TIMER", 0x582C_0998_B098_1713),
    ("DOES_ENTITY_EXIST", 0xD1F0_E988_2BD4_2914),
    ("GET_ENTITY_COORDS", GET_ENTITY_COORDS),
    ("GET_ID_OF_THIS_THREAD", GET_ID_OF_THIS_THREAD),
    ("GET_VEHICLE_PED_IS_USING", 0xE5D1_5782_9F6B_52FE),
    ("IS_PED_ON_FOOT", 0x4C80_A64D_FE01_1982),
    ("GET_GAMEPLAY_CAM_COORD", 0xF467_A691_A6AC_DFDF),
    ("IS_WAYPOINT_ACTIVE", IS_WAYPOINT_ACTIVE),
];

static HANDLERS: OnceLock<HashMap<u64, u64>> = OnceLock::new();
static GAME_BASE: AtomicU64 = AtomicU64::new(0);
static ORIG_BYTES: AtomicU64 = AtomicU64::new(0);
static TICK_COUNT: AtomicU64 = AtomicU64::new(0);
static DEAD_SITES: Mutex<Vec<u64>> = Mutex::new(Vec::new());

pub fn game_base() -> u64 {
    GAME_BASE.load(Ordering::SeqCst)
}

pub fn handler_addr(id: u64) -> Option<u64> {
    HANDLERS.get().and_then(|m| m.get(&id).copied())
}

pub fn image_range() -> Option<(u64, u64)> {
    let base = GAME_BASE.load(Ordering::SeqCst);
    (base != 0).then(|| (base, base + u64::from(crate::build::BUILDS[0].size_of_image)))
}

type Job = Box<dyn FnOnce() + Send>;
static QUEUE: Mutex<Vec<Job>> = Mutex::new(Vec::new());

type Affine = (u64, fn() -> bool, Box<dyn FnOnce(u64) + Send>);
static AFFINE: Mutex<Vec<Affine>> = Mutex::new(Vec::new());
static AT: AtomicU64 = AtomicU64::new(0);
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static ELECTED: AtomicU64 = AtomicU64::new(u64::MAX);
static ELECTED_SEEN: Mutex<Option<std::time::Instant>> = Mutex::new(None);

#[repr(C)]
struct Ctx {
    args: *mut u64,
    ret: *mut u64,
    argc: i32,
    retc: i32,
}

fn scan(base: u64) -> HashMap<u64, u64> {
    let mut ids: HashMap<u64, u64> = HashMap::new();
    let mut dup = std::collections::HashSet::new();
    let Some((t0, t1)) = crate::natives::text_range(base) else { return ids };
    let Some(pe) = read::<u32>(base + 0x3c).map(u64::from) else { return ids };
    let (Some(pd), Some(size)) = (read::<u32>(base + pe + 24 + 112 + 24), read::<u32>(base + pe + 24 + 112 + 28)) else { return ids };
    let Some(table) = crate::mem::read_bytes(base + u64::from(pd), size as usize) else { return ids };
    for e in table.chunks_exact(12) {
        let (b, end) = (base + u64::from(u32::from_le_bytes(e[0..4].try_into().unwrap())), base + u64::from(u32::from_le_bytes(e[4..8].try_into().unwrap())));
        if b < t0 || end > t1 || end - b < 0x10 {
            continue;
        }
        let Some(f) = crate::mem::read_bytes(b, (end - b).min(0x50) as usize) else { continue };
        let Some(q) = f.windows(4).position(|w| w == [0x83, 0x79, 0x10, 0x00]) else { continue };
        let mut tgt = None;
        for k in q + 4..(q + 16).min(f.len().saturating_sub(6)) {
            if f[k] == 0x78 {
                tgt = Some((b + k as u64 + 2).wrapping_add(f[k + 1] as i8 as i64 as u64));
                break;
            }
            if f[k] == 0x0f && f[k + 1] == 0x88 {
                tgt = Some((b + k as u64 + 6).wrapping_add(i32::from_le_bytes(f[k + 2..k + 6].try_into().unwrap()) as i64 as u64));
                break;
            }
        }
        let Some(t) = tgt.filter(|&t| t >= t0 && t + 24 <= t1) else { continue };
        let Some(c) = crate::mem::read_bytes(t, 24) else { continue };
        if let Some(k) = (0..14).find(|&k| (c[k] == 0x48 || c[k] == 0x49) && (0xb8..=0xbf).contains(&c[k + 1])) {
            let id = u64::from_le_bytes(c[k + 2..k + 10].try_into().unwrap());
            if ids.insert(id, b).is_some() {
                dup.insert(id);
            }
        }
    }
    for d in dup {
        ids.remove(&d);
    }
    reserve_panda_player(&mut ids);
    ids
}

// Keep the reserved handler out of all selection passes, including retries.
// native(PLAYER_PED_ID) will use the existing local player fallback.
fn reserve_panda_player(ids: &mut HashMap<u64, u64>) {
    if let Some(reserved) = ids.remove(&PLAYER_PED_ID) {
        ids.retain(|_, site| *site != reserved);
    }
}

#[test]
fn panda_player_is_reserved_even_for_aliases_and_retries() {
    let mut ids = HashMap::from([(PLAYER_PED_ID, 10), (123, 10), (GET_ENTITY_COORDS, 20)]);
    reserve_panda_player(&mut ids);
    reserve_panda_player(&mut ids);
    assert_eq!(ids, HashMap::from([(GET_ENTITY_COORDS, 20)]));
    assert!(!TICK_CANDIDATES.iter().any(|&(_, id)| id == PLAYER_PED_ID));
    assert_eq!(TICK_CANDIDATES[0].0, "GET_GAME_TIMER");
}

extern "system" fn on_tick() {
    IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
    TICK_COUNT.fetch_add(1, Ordering::Relaxed);
    if OPEN.load(Ordering::SeqCst) && BUSY.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        crate::guard("script thread tick", || {
            if elected() {
                let jobs = QUEUE.try_lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
                for j in jobs {
                    j();
                }
                crate::toggles::tick();
                crate::media::tick();
                crate::padmenu::frame();
                crate::character::tick();
                crate::kextras::tick();
                crate::sandbox::tick();
                crate::spawn::tick_diving_bags();
            }
            run_affine();
            crate::people::tick();
        });
        BUSY.store(false, Ordering::SeqCst);
    }
    IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
}

fn run_affine() {
    let mine: Vec<Affine> = {
        let Ok(mut q) = AFFINE.try_lock() else { return };
        if q.is_empty() {
            return;
        }
        let Some(id) = native(GET_ID_OF_THIS_THREAD, &[]).map(|r| r[0] as u32 as u64) else { return };
        let all = std::mem::take(&mut *q);
        let (mine, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|(t, want, _)| *t == id || (*t == 0 && want()));
        *q = rest;
        mine.into_iter().map(|(_, w, j)| (id, w, j)).collect()
    };
    for (id, _, j) in mine {
        j(id);
    }
}

pub fn call_in<R: Send + 'static>(thread: u64, want: fn() -> bool, wait: Duration, f: impl FnOnce() -> R + Send + 'static) -> Option<(R, u64)> {
    if !OPEN.load(Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    AFFINE.lock().unwrap().push((thread, want, Box::new(move |id| {
        let _ = tx.send((f(), id));
    })));
    let r = rx.recv_timeout(wait).ok();
    if r.is_none() {
        AFFINE.lock().unwrap().retain(|(t, w, _)| !(*t == thread && std::ptr::fn_addr_eq(*w, want)));
    }
    r
}

fn elected() -> bool {
    let id = native(GET_ID_OF_THIS_THREAD, &[])
        .map(|r| r[0] as u32 as u64)
        .unwrap_or_else(|| unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() as u64 });
    let Ok(mut seen) = ELECTED_SEEN.try_lock() else { return false };
    let now = std::time::Instant::now();
    let cur = ELECTED.load(Ordering::SeqCst);
    if cur == id || cur == u64::MAX || seen.is_none_or(|t| now - t > Duration::from_secs(1)) {
        if cur != id {
            log!("scriptthread: running in game script thread {id}");
        }
        ELECTED.store(id, Ordering::SeqCst);
        *seen = Some(now);
        return true;
    }
    false
}

/// Detects a safe, RIP-independent x64 instruction prologue (5..=7 bytes) at the start of a native thunk.
fn safe_prologue_len(b: &[u8; 8]) -> Option<usize> {
    let is_push1 = |x: u8| matches!(x, 0x53 | 0x55 | 0x56 | 0x57);
    // push rsi; push rdi; push rbx; sub rsp, imm8 (7 bytes — standard GTA VI native thunk)
    if (b[0] == 0x56 && b[1] == 0x57 && b[2] == 0x53 || b[0] == 0x57 && b[1] == 0x56 && b[2] == 0x53)
        && b[3] == 0x48
        && b[4] == 0x83
        && b[5] == 0xec
    {
        return Some(7);
    }
    // REX.W-less push rbx/rbp/rsi/rdi (40 5x) + sub rsp, imm8 (6 bytes)
    if b[0] == 0x40 && is_push1(b[1]) && b[2] == 0x48 && b[3] == 0x83 && b[4] == 0xec {
        return Some(6);
    }
    // push r1; push r2; sub rsp, imm8 (6 bytes)
    if is_push1(b[0]) && is_push1(b[1]) && b[2] == 0x48 && b[3] == 0x83 && b[4] == 0xec {
        return Some(6);
    }
    // push r1; sub rsp, imm8 (5 bytes)
    if is_push1(b[0]) && b[1] == 0x48 && b[2] == 0x83 && b[3] == 0xec {
        return Some(5);
    }
    // mov [rsp+imm8], rbx/rsi/rdi (5 bytes)
    if b[0] == 0x48 && b[1] == 0x89 && matches!(b[2], 0x5c | 0x74 | 0x7c) && b[3] == 0x24 {
        return Some(5);
    }
    // mov [rsp+imm8], r8/r9 (5 bytes)
    if b[0] == 0x4c && b[1] == 0x89 && matches!(b[2], 0x44 | 0x4c) && b[3] == 0x24 {
        return Some(5);
    }
    None
}

fn build_trampoline(prologue: &[u8], jump_target: u64) -> Vec<u8> {
    let mut c = vec![0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53];
    c.extend([0x48, 0x83, 0xec, 0x60]);
    for n in 0..6u8 {
        c.extend([0xf3, 0x0f, 0x7f, 0x44 | (n << 3), 0x24, n * 0x10]);
    }
    c.extend([0x48, 0x83, 0xec, 0x20]);
    c.extend([0x48, 0xb8]);
    c.extend((on_tick as extern "system" fn() as usize as u64).to_le_bytes());
    c.extend([0xff, 0xd0]);
    c.extend([0x48, 0x83, 0xc4, 0x20]);
    for n in 0..6u8 {
        c.extend([0xf3, 0x0f, 0x6f, 0x44 | (n << 3), 0x24, n * 0x10]);
    }
    c.extend([0x48, 0x83, 0xc4, 0x60]);
    c.extend([0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58]);
    c.extend_from_slice(prologue);
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend(jump_target.to_le_bytes());
    c
}

fn try_hook_candidate(name: &str, site: u64, allow_chain: bool) -> bool {
    let Some(orig) = read::<u64>(site) else { return false };
    let b = orig.to_le_bytes();
    if let Some(plen) = safe_prologue_len(&b) {
        let pro = b[..plen].to_vec();
        let nops = plen - 5;
        if crate::vmhook::patch(site, orig, move |back| build_trampoline(&pro, back), nops) {
            AT.store(site, Ordering::SeqCst);
            ORIG_BYTES.store(orig, Ordering::SeqCst);
            OPEN.store(true, Ordering::SeqCst);
            log!("scriptthread: hooked {name} at {site:#x} (clean prologue {plen}B)");
            return true;
        }
    } else if allow_chain && b[0] == 0xE9 {
        let rel = i32::from_le_bytes([b[1], b[2], b[3], b[4]]);
        let prev_target = (site + 5).wrapping_add(rel as i64 as u64);
        if crate::vmhook::patch(site, orig, move |_back| build_trampoline(&[], prev_target), 0) {
            AT.store(site, Ordering::SeqCst);
            ORIG_BYTES.store(orig, Ordering::SeqCst);
            OPEN.store(true, Ordering::SeqCst);
            log!("scriptthread: chained existing E9 hook on {name} at {site:#x} -> {prev_target:#x}");
            return true;
        }
    }
    false
}

fn try_install_from_handlers(h: &HashMap<u64, u64>) -> bool {
    let dead = DEAD_SITES.lock().unwrap().clone();
    // Pass 1: prefer a clean unpatched every-frame native (zero conflict with VODKA / Kerosene / TrueKeys / VISE!)
    for &(name, hash) in TICK_CANDIDATES {
        let Some(&site) = h.get(&hash) else { continue };
        if dead.contains(&site) {
            continue;
        }
        if try_hook_candidate(name, site, false) {
            return true;
        }
    }
    // Pass 2: chain onto an existing 5-byte E9 hook on any every-frame native
    for &(name, hash) in TICK_CANDIDATES {
        let Some(&site) = h.get(&hash) else { continue };
        if dead.contains(&site) {
            continue;
        }
        if try_hook_candidate(name, site, true) {
            return true;
        }
    }
    // Pass 3: last resort — scan any bound handler in the native table that starts with standard EXPECT bytes
    for (&hash, &site) in h {
        if dead.contains(&site) {
            continue;
        }
        if read::<u64>(site) == Some(EXPECT) && try_hook_candidate(&format!("{hash:016x}"), site, false) {
            return true;
        }
    }
    false
}

pub fn install(g: &Game) {
    log!("scriptthread: PandaMart compatibility build, PLAYER_PED_ID reserved");
    GAME_BASE.store(g.base, Ordering::SeqCst);
    let h = HANDLERS.get_or_init(|| scan(g.base));
    let ok = try_install_from_handlers(h);
    log!("scriptthread: {} commands bound, hook {}", h.len(), ok);
}

/// Self-healing watchdog: if VODKA or another mod overwrote our hook after startup (or initial hook failed),
/// detects zero ticks and transparently re-hooks onto an uncontested every-frame native.
pub fn ensure_alive(g: &Game) {
    static WATCH: Mutex<(u64, Option<std::time::Instant>)> = Mutex::new((0, None));
    let ticks = TICK_COUNT.load(Ordering::Relaxed);
    let mut w = WATCH.lock().unwrap();
    let now = std::time::Instant::now();
    let Some(last_at) = w.1 else {
        *w = (ticks, Some(now));
        return;
    };
    if OPEN.load(Ordering::SeqCst) && ticks != w.0 {
        *w = (ticks, Some(now));
        return;
    }
    if now.duration_since(last_at) < Duration::from_secs(3) {
        return;
    }
    *w = (ticks, Some(now));
    drop(w);

    // If hook was installed but stopped receiving ticks, mark it stale and switch to another candidate.
    let prev = AT.swap(0, Ordering::SeqCst);
    if prev != 0 {
        OPEN.store(false, Ordering::SeqCst);
        let orig = ORIG_BYTES.swap(0, Ordering::SeqCst);
        // Only restore if our own E9 is still there (don't clobber another mod's hook if it overwrote us!)
        if orig != 0 && read::<u8>(prev) == Some(0xE9) {
            // Keep it safe: mark prev dead and move to a clean candidate.
        }
        let mut dead = DEAD_SITES.lock().unwrap();
        if !dead.contains(&prev) {
            dead.push(prev);
        }
        log!("scriptthread: hook at {prev:#x} stopped ticking; switching to another native");
    }
    let h = HANDLERS.get_or_init(|| scan(g.base));
    if try_install_from_handlers(h) {
        log!("scriptthread: self-healed hook successfully");
    } else {
        // Reset dead list so we can retry chaining if all candidates were tried
        DEAD_SITES.lock().unwrap().clear();
    }
}

pub fn remove() {
    OPEN.store(false, Ordering::SeqCst);
    let site = AT.swap(0, Ordering::SeqCst);
    let orig = ORIG_BYTES.swap(0, Ordering::SeqCst);
    if site != 0 {
        unsafe { crate::vmhook::store_code(site, if orig != 0 { orig } else { EXPECT }) };
    }
    std::thread::sleep(Duration::from_millis(200));
    while IN_FLIGHT.load(Ordering::SeqCst) != 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    QUEUE.lock().unwrap().clear();
    AFFINE.lock().unwrap().clear();
}

pub fn call<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    if !OPEN.load(Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    QUEUE.lock().unwrap().push(Box::new(move || {
        let _ = tx.send(f());
    }));
    rx.recv_timeout(Duration::from_secs(5)).ok()
}

pub fn native(id: u64, args: &[u64]) -> Option<[u64; 4]> {
    if let Some(&h) = HANDLERS.get().and_then(|m| m.get(&id)) {
        let mut a = [0u64; 32];
        a[..args.len()].copy_from_slice(args);
        let mut ret = [0u64; 16];
        let mut ctx = Ctx { args: a.as_mut_ptr(), ret: ret.as_mut_ptr(), argc: args.len() as i32, retc: 4 };
        let f: unsafe extern "system" fn(*mut Ctx) = unsafe { std::mem::transmute(h) };
        unsafe { f(&mut ctx) };
        return Some([ret[0], ret[1], ret[2], ret[3]]);
    }
    // Resolve the local player without calling the handler reserved for PandaMart.
    if id == PLAYER_PED_ID {
        let base = GAME_BASE.load(Ordering::SeqCst);
        if base != 0 {
            let g = Game { base, build: &crate::build::BUILDS[0] };
            if let Ok(ped) = crate::game::player_ped(&g) {
                let h = handle_of(base, ped);
                if h[0] != 0 || h[1] != 0 {
                    return Some([h[0], h[1], 0, 0]);
                }
            }
        }
    }
    None
}

pub fn cmd(id: u64, args: &[u64]) -> Option<[u64; 4]> {
    let args = args.to_vec();
    call(move || native(id, &args)).flatten()
}

pub fn entity_cmd(base: u64, ent: u64, id: u64, rest: &[u64]) -> Option<[u64; 4]> {
    let rest = rest.to_vec();
    call(move || {
        let h = handle_of(base, ent);
        native(id, &[&h[..], &rest].concat())
    })
    .flatten()
}

pub fn v3(p: [f32; 3]) -> [u64; 2] {
    [u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32), u64::from(p[2].to_bits())]
}

pub fn to_v3(r: &[u64]) -> [f32; 3] {
    [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
}

pub fn handle_of(base: u64, ent: u64) -> [u64; 2] {
    let mut h = [0u64; 2];
    let f: unsafe extern "system" fn(u64, *mut [u64; 2], i32) = unsafe { std::mem::transmute(base + 0x002a_6520) };
    unsafe { f(ent, &mut h, 2) };
    h
}

pub const SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER: u64 = 0x12C6_863A_44A5_C057;
pub const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
pub const SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS: u64 = 0x56B7_0723_DC7E_6882;
pub const SET_VEHICLE_TINT_RGB: u64 = 0xF572_D40E_6E37_C972;
pub const IS_PED_IN_VEHICLE: u64 = 0xD864_4624_5C11_B5F8;
pub const IS_PED_SITTING_IN_ANY_VEHICLE: u64 = 0x1246_0107_7D95_5A79;
