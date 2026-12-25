// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::hotkey::{PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_RB, PAD_Y};
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const WRITE_BUTTON: u64 = 0x0439_eeb0;
const WRITE_TRIGGER: u64 = 0x0439_eef0;
const WRITE_LEFT_STICK: u64 = 0x001f_ec90;

#[derive(Clone, Copy)]
enum Kind {
    Button,
    Trigger,
    Stick,
}

const SITES: [(u64, u64, Kind); 17] = [
    (0x007a_4339, WRITE_BUTTON, Kind::Button),
    (0x007a_4350, WRITE_BUTTON, Kind::Button),
    (0x007a_4364, WRITE_BUTTON, Kind::Button),
    (0x007a_4378, WRITE_BUTTON, Kind::Button),
    (0x007a_438c, WRITE_BUTTON, Kind::Button),
    (0x007a_43a0, WRITE_BUTTON, Kind::Button),
    (0x007a_43b4, WRITE_BUTTON, Kind::Button),
    (0x007a_43cb, WRITE_BUTTON, Kind::Button),
    (0x007a_43e2, WRITE_BUTTON, Kind::Button),
    (0x007a_43f6, WRITE_BUTTON, Kind::Button),
    (0x007a_440a, WRITE_BUTTON, Kind::Button),
    (0x007a_4421, WRITE_BUTTON, Kind::Button),
    (0x007a_4438, WRITE_BUTTON, Kind::Button),
    (0x007a_444e, WRITE_BUTTON, Kind::Button),
    (0x007a_4494, WRITE_TRIGGER, Kind::Trigger),
    (0x007a_44dd, WRITE_TRIGGER, Kind::Trigger),
    (0x007a_4671, WRITE_LEFT_STICK, Kind::Stick),
];

const CLOCK: u64 = 0x7ffe_0008;
const SECOND: u64 = 10_000_000;
const STUB: u64 = 0x40;
const FIRST: u64 = 0x40;
static PAGE: AtomicU64 = AtomicU64::new(0);
static BASE: AtomicU64 = AtomicU64::new(0);
static ENGAGED: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn clock() -> u64 {
    unsafe { std::ptr::read_volatile(CLOCK as *const u64) }
}

fn stub(kind: Kind, at: u64, deadline: u64, to: u64) -> Vec<u8> {
    let mut c: Vec<u8> = vec![0x48, 0xa1];
    c.extend(CLOCK.to_le_bytes());
    c.extend([0x48, 0x3b, 0x05]);
    let next = at + c.len() as u64 + 4;
    c.extend(((deadline as i64 - next as i64) as i32).to_le_bytes());
    match kind {
        Kind::Button => c.extend([0x73, 0x03, 0x45, 0x31, 0xc0]),
        Kind::Trigger => c.extend([0x73, 0x04, 0xc5, 0xe8, 0x57, 0xd2]),
        Kind::Stick => c.extend([0x73, 0x08, 0xc5, 0xf0, 0x57, 0xc9, 0xc5, 0xe8, 0x57, 0xd2]),
    }
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend(to.to_le_bytes());
    c
}

fn call_target(site: u64) -> Option<u64> {
    (read::<u8>(site)? == 0xe8).then(|| (site + 5).wrapping_add(read::<i32>(site + 1).unwrap_or(0) as i64 as u64))
}

fn set_call(site: u64, to: u64) -> bool {
    let Ok(rel) = i32::try_from(to as i64 - (site as i64 + 5)) else { return false };
    let mut old = 0;
    unsafe {
        if VirtualProtect((site + 1) as *const _, 4, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return false;
        }
        std::ptr::write_unaligned((site + 1) as *mut i32, rel);
        VirtualProtect((site + 1) as *const _, 4, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), (site + 1) as *const _, 4);
    }
    true
}

fn push_deadline() {
    let page = PAGE.load(Ordering::Relaxed);
    if page != 0 {
        unsafe { std::ptr::write_volatile(page as *mut u64, clock() + 3 * SECOND) };
    }
}

fn engage() {
    if ENGAGED.load(Ordering::Relaxed) {
        return push_deadline();
    }
    let base = BASE.load(Ordering::Relaxed);
    if base == 0 || FAILED.load(Ordering::Relaxed) {
        return;
    }
    if let Some((s, _, _)) = SITES.iter().find(|(s, f, _)| call_target(base + s) != Some(base + f)) {
        FAILED.store(true, Ordering::Relaxed);
        return log!("pad: the game's pad update at {s:#x} is not as expected; the game keeps the controller while the menu is open");
    }
    let mut page = PAGE.load(Ordering::Relaxed);
    if page == 0 {
        let Some(p) = crate::vmhook::alloc_near(base + SITES[0].0) else {
            FAILED.store(true, Ordering::Relaxed);
            return log!("pad: no memory near the game's code for the input gate");
        };
        for (i, (_, f, kind)) in SITES.iter().enumerate() {
            let at = p + FIRST + i as u64 * STUB;
            let c = stub(*kind, at, p, base + f);
            unsafe { std::ptr::copy_nonoverlapping(c.as_ptr(), at as *mut u8, c.len()) };
        }
        PAGE.store(p, Ordering::Relaxed);
        page = p;
    }
    push_deadline();
    for (i, (s, _, _)) in SITES.iter().enumerate() {
        set_call(base + s, page + FIRST + i as u64 * STUB);
    }
    ENGAGED.store(true, Ordering::Relaxed);
}

fn release() {
    if !ENGAGED.swap(false, Ordering::Relaxed) {
        return;
    }
    let (base, page) = (BASE.load(Ordering::Relaxed), PAGE.load(Ordering::Relaxed));
    unsafe { std::ptr::write_volatile(page as *mut u64, 0) };
    for (i, (s, f, _)) in SITES.iter().enumerate() {
        if call_target(base + s) == Some(page + FIRST + i as u64 * STUB) {
            set_call(base + s, base + f);
        }
    }
}

const DISABLE_CONTROL_ACTION: u64 = 0xf863_0943_0166_4992;

const BLOCKED: [&str; 16] = [
    "INPUT_FRONTEND_UP", "INPUT_FRONTEND_DOWN", "INPUT_FRONTEND_LEFT", "INPUT_FRONTEND_RIGHT",
    "INPUT_FRONTEND_ACCEPT", "INPUT_FRONTEND_CANCEL", "INPUT_FRONTEND_LB", "INPUT_FRONTEND_RB",
    "INPUT_SCRIPT_PAD_UP", "INPUT_SCRIPT_PAD_DOWN", "INPUT_SCRIPT_PAD_LEFT", "INPUT_SCRIPT_PAD_RIGHT",
    "INPUT_SCRIPT_RDOWN", "INPUT_SCRIPT_RRIGHT", "INPUT_PHONE", "INPUT_JUMP",
];

/// Camera look, mouse clicks, weapon scroll and pause inputs blocked every game frame while the
/// Modern Neon Mouse Dashboard is open (plus a short post-close grace window).
const MODERN_MOUSE_BLOCKED: &[&str] = &[
    // Camera / mouse look (on foot, in vehicle, aircraft, sniper, frontend right stick)
    "INPUT_LOOK_LR", "INPUT_LOOK_UD",
    "INPUT_LOOK_UP_ONLY", "INPUT_LOOK_DOWN_ONLY", "INPUT_LOOK_LEFT_ONLY", "INPUT_LOOK_RIGHT_ONLY",
    "INPUT_LOOK_BEHIND",
    "INPUT_VEH_LOOK_LEFT", "INPUT_VEH_LOOK_RIGHT", "INPUT_VEH_LOOK_BEHIND",
    "INPUT_VEH_DRIVE_LOOK", "INPUT_VEH_DRIVE_LOOK2",
    "INPUT_VEH_GUN_LR", "INPUT_VEH_GUN_UD", "INPUT_VEH_GUN_LEFT", "INPUT_VEH_GUN_RIGHT", "INPUT_VEH_GUN_UP", "INPUT_VEH_GUN_DOWN",
    "INPUT_VEH_MOUSE_CONTROL_OVERRIDE", "INPUT_VEH_FLY_MOUSE_CONTROL_OVERRIDE", "INPUT_VEH_SUB_MOUSE_CONTROL_OVERRIDE",
    "INPUT_VEH_FLY_ATTACK_CAMERA", "INPUT_VEH_FIRE_WEAPON",
    "INPUT_VEH_CIN_CAM", "INPUT_NEXT_CAMERA",
    "INPUT_SNIPER_ZOOM", "INPUT_SNIPER_ZOOM_IN_ONLY", "INPUT_SNIPER_ZOOM_OUT_ONLY",
    "INPUT_SNIPER_ZOOM_IN_SECONDARY", "INPUT_SNIPER_ZOOM_OUT_SECONDARY",
    "INPUT_ACCURATE_AIM",
    "INPUT_FRONTEND_RIGHT_AXIS_X", "INPUT_FRONTEND_RIGHT_AXIS_Y",
    // Mouse buttons (fire, aim, melee, vehicle weapons, frontend accept/cancel)
    "INPUT_ATTACK", "INPUT_ATTACK2", "INPUT_AIM",
    "INPUT_MELEE_ATTACK_LIGHT", "INPUT_MELEE_ATTACK_HEAVY", "INPUT_MELEE_ATTACK_ALTERNATE",
    "INPUT_MELEE_ATTACK1", "INPUT_MELEE_ATTACK2", "INPUT_MELEE_BLOCK",
    "INPUT_VEH_ATTACK", "INPUT_VEH_ATTACK2", "INPUT_VEH_AIM",
    "INPUT_VEH_PASSENGER_AIM", "INPUT_VEH_PASSENGER_ATTACK",
    "INPUT_VEH_FLY_ATTACK", "INPUT_VEH_FLY_ATTACK2",
    "INPUT_FRONTEND_LT", "INPUT_FRONTEND_RT", "INPUT_FRONTEND_ACCEPT", "INPUT_FRONTEND_CANCEL",
    // Mouse wheel (weapon switch, wheel, radio)
    "INPUT_SELECT_NEXT_WEAPON", "INPUT_SELECT_PREV_WEAPON",
    "INPUT_NEXT_WEAPON", "INPUT_PREV_WEAPON",
    "INPUT_WEAPON_WHEEL_UD", "INPUT_WEAPON_WHEEL_LR",
    "INPUT_WEAPON_WHEEL_NEXT", "INPUT_WEAPON_WHEEL_PREV",
    "INPUT_SELECT_WEAPON",
    "INPUT_VEH_SELECT_NEXT_WEAPON", "INPUT_VEH_SELECT_PREV_WEAPON",
    "INPUT_VEH_NEXT_RADIO", "INPUT_VEH_PREV_RADIO",
    // Cursor / phone / pause (prevents ESC closing the trainer from opening the game pause menu)
    "INPUT_CURSOR_ACCEPT", "INPUT_CURSOR_CANCEL",
    "INPUT_CURSOR_X", "INPUT_CURSOR_Y",
    "INPUT_CURSOR_SCROLL_UP", "INPUT_CURSOR_SCROLL_DOWN",
    "INPUT_PHONE",
    "INPUT_FRONTEND_PAUSE", "INPUT_FRONTEND_PAUSE_ALTERNATE",
];

/// Movement and action inputs disabled every game frame whenever the Modern UI or Compact Menu
/// is open so keyboard / synthesized controls from input mods never drive or trigger game actions.
const MODERN_TYPING_BLOCKED: &[&str] = &[
    "INPUT_FRONTEND_CANCEL", "INPUT_FRONTEND_ACCEPT", "INPUT_FRONTEND_PAUSE",
    "INPUT_FRONTEND_PAUSE_ALTERNATE", "INPUT_FRONTEND_DELETE", "INPUT_PHONE_CANCEL",
    "INPUT_FRONTEND_UP", "INPUT_FRONTEND_DOWN", "INPUT_FRONTEND_LEFT", "INPUT_FRONTEND_RIGHT",
    "INPUT_FRONTEND_RDOWN", "INPUT_FRONTEND_RRIGHT", "INPUT_FRONTEND_RLEFT", "INPUT_FRONTEND_RUP",
    "INPUT_MAP", "INPUT_INTERACTION_MENU", "INPUT_VEH_RADIO_WHEEL", "INPUT_SELECT_WEAPON",
    "INPUT_MOVE_LR", "INPUT_MOVE_UD",
    "INPUT_MOVE_UP_ONLY", "INPUT_MOVE_DOWN_ONLY", "INPUT_MOVE_LEFT_ONLY", "INPUT_MOVE_RIGHT_ONLY",
    "INPUT_SPRINT", "INPUT_JUMP", "INPUT_ENTER", "INPUT_COVER", "INPUT_DUCK", "INPUT_RELOAD",
    "INPUT_CONTEXT", "INPUT_CONTEXT_SECONDARY", "INPUT_DETONATE",
    "INPUT_DROP_WEAPON", "INPUT_DROP_AMMO",
    "INPUT_SPECIAL_ABILITY", "INPUT_SPECIAL_ABILITY_SECONDARY",
    "INPUT_CHARACTER_WHEEL",
    "INPUT_VEH_ACCELERATE", "INPUT_VEH_BRAKE", "INPUT_VEH_MOVE_LR", "INPUT_VEH_MOVE_UD",
    "INPUT_VEH_MOVE_LEFT_ONLY", "INPUT_VEH_MOVE_RIGHT_ONLY",
    "INPUT_VEH_MOVE_UP_ONLY", "INPUT_VEH_MOVE_DOWN_ONLY",
    "INPUT_VEH_FLY_THROTTLE_UP", "INPUT_VEH_FLY_THROTTLE_DOWN",
    "INPUT_VEH_FLY_YAW_LEFT", "INPUT_VEH_FLY_YAW_RIGHT",
    "INPUT_VEH_FLY_ROLL_LR", "INPUT_VEH_FLY_PITCH_UD",
    "INPUT_VEH_SUB_TURN_LR", "INPUT_VEH_SUB_PITCH_UD",
    "INPUT_VEH_SUB_ASCEND", "INPUT_VEH_SUB_DESCEND",
    "INPUT_VEH_EXIT", "INPUT_VEH_HANDBRAKE", "INPUT_VEH_HORN", "INPUT_VEH_HEADLIGHT",
    "INPUT_VEH_ROOF",
];

fn hash_list(names: &[&str]) -> Vec<u64> {
    names.iter().map(|n| u64::from(crate::garage::joaat(n))).collect()
}

pub fn frame() {
    if active() {
        for name in BLOCKED {
            crate::scriptthread::native(DISABLE_CONTROL_ACTION, &[0, u64::from(crate::garage::joaat(name)), 1]);
        }
    }
    let block_modern = crate::menu::block_game_input();
    let menu_open = crate::menu::is_open();
    if block_modern {
        static MOUSE_HASHES: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
        for &h in MOUSE_HASHES.get_or_init(|| hash_list(MODERN_MOUSE_BLOCKED)) {
            crate::scriptthread::native(DISABLE_CONTROL_ACTION, &[0, h, 1]);
            crate::scriptthread::native(DISABLE_CONTROL_ACTION, &[2, h, 1]);
        }
    }
    if block_modern || menu_open {
        static ACTION_HASHES: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
        for &h in ACTION_HASHES.get_or_init(|| hash_list(MODERN_TYPING_BLOCKED)) {
            crate::scriptthread::native(DISABLE_CONTROL_ACTION, &[0, h, 1]);
            crate::scriptthread::native(DISABLE_CONTROL_ACTION, &[2, h, 1]);
        }
    }
}

pub fn start(g: &Game) {
    BASE.store(g.base, Ordering::Relaxed);
    *THREAD.lock().unwrap() = Some(std::thread::spawn(run));
}

pub fn stop() {
    if let Some(t) = THREAD.lock().unwrap().take() {
        let _ = t.join();
    }
    ACTIVE.store(false, Ordering::Relaxed);
    release();
}

const DELAY: Duration = Duration::from_millis(300);
const REPEAT: Duration = Duration::from_millis(100);
const GRACE: Duration = Duration::from_secs(1);

fn run() {
    let (mut prev, mut repeat_at, mut grace_until) = (0u32, Instant::now(), Instant::now());
    while crate::nap(Duration::from_millis(15)) {
        let held = crate::hotkey::pad_buttons();
        let down = held & !prev;
        prev = held;
        let now = Instant::now();
        let open = crate::menu::is_open();
        if held & PAD_RB != 0 && down & PAD_DPAD_LEFT != 0 {
            if open && active() {
                crate::menu::remote("close");
                log!("pad: RB + D-pad left closes the menu");
            } else {
                if !open {
                    crate::menu::remote("open");
                }
                ACTIVE.store(true, Ordering::Relaxed);
                log!("pad: RB + D-pad left: the controller drives the menu");
            }
            grace_until = now + GRACE;
            continue;
        }
        if active() && !open {
            ACTIVE.store(false, Ordering::Relaxed);
            grace_until = now + GRACE;
        }
        if !active() {
            if ENGAGED.load(Ordering::Relaxed) && (now >= grace_until || held == 0) {
                release();
            } else if ENGAGED.load(Ordering::Relaxed) {
                push_deadline();
            }
            continue;
        }
        engage();
        let dirs = [(PAD_DPAD_UP, "up"), (PAD_DPAD_DOWN, "down"), (PAD_DPAD_LEFT, "left"), (PAD_DPAD_RIGHT, "right")];
        if let Some(&(_, k)) = dirs.iter().find(|d| down & d.0 != 0) {
            crate::menu::remote(k);
            repeat_at = now + DELAY;
        } else if let Some(&(_, k)) = dirs.iter().find(|d| held & d.0 != 0)
            && now >= repeat_at
        {
            crate::menu::remote(k);
            repeat_at = now + REPEAT;
        }
        for (bit, k) in [(PAD_A, "enter"), (PAD_Y, "tab")] {
            if down & bit != 0 {
                crate::menu::remote(k);
            }
        }
        if down & PAD_B != 0 {
            crate::menu::pad_back();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stubs_fit() {
        for kind in [super::Kind::Button, super::Kind::Trigger, super::Kind::Stick] {
            let c = super::stub(kind, 0x1000_0040, 0x1000_0000, 0x1400_0000);
            assert!(c.len() as u64 <= super::STUB);
            assert_eq!(&c[..2], &[0x48, 0xa1]);
            assert_eq!(&c[c.len() - 14..c.len() - 8], &[0xff, 0x25, 0, 0, 0, 0]);
        }
    }

    #[test]
    fn action_block_lists_cover_core_movement_and_vehicle_inputs() {
        for required in ["INPUT_LOOK_LR", "INPUT_ATTACK", "INPUT_AIM", "INPUT_NEXT_WEAPON", "INPUT_FRONTEND_PAUSE"] {
            assert!(super::MODERN_MOUSE_BLOCKED.contains(&required), "missing {required} from MODERN_MOUSE_BLOCKED");
        }
        for required in ["INPUT_MOVE_LR", "INPUT_MOVE_UD", "INPUT_JUMP", "INPUT_ENTER", "INPUT_VEH_ACCELERATE", "INPUT_VEH_BRAKE", "INPUT_VEH_EXIT", "INPUT_MAP"] {
            assert!(super::MODERN_TYPING_BLOCKED.contains(&required), "missing {required} from MODERN_TYPING_BLOCKED");
        }
    }
}
