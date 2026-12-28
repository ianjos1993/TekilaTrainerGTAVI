// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::game::{player_ped, world_position};
use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::{
    GetRegisteredRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE,
    RegisterRawInputDevices,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, ReleaseCapture, SetCapture, SetFocus, ToUnicodeEx,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub(crate) static KEY_OPEN: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0x77);
pub(crate) static KEY_ACT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0x75);

fn key_name(vk: u16) -> String {
    format!("F{}", vk.saturating_sub(0x6f))
}

fn request_unload() -> String {
    let Some(p) = crate::log::beside("unload.request") else { return tr("no folder to write the request").into() };
    if std::fs::write(&p, b"").is_err() {
        return tr("could not write the request").into();
    }
    log!("menu: unload requested");
    if crate::nap(std::time::Duration::from_secs(4)) {
        let _ = std::fs::remove_file(&p);
        return tr("this loader cannot unload: restart the game once with this build's loader").into();
    }
    tr("unloading").into()
}

fn next_key(key: &std::sync::atomic::AtomicU16, other: &std::sync::atomic::AtomicU16) -> u16 {
    let mut k = key.load(Ordering::Relaxed);
    loop {
        k = if (0x70..0x7b).contains(&k) { k + 1 } else { 0x70 };
        if k != other.load(Ordering::Relaxed) {
            key.store(k, Ordering::Relaxed);
            return k;
        }
    }
}
const NUM: [u16; 6] = [0x68, 0x62, 0x64, 0x66, 0x65, 0x60];
const ARROWS: [&[u16]; 6] = [&[0x26], &[0x28], &[0x25], &[0x27], &[0x0d], &[0x08]];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    Move(usize),
    Tab,
    Esc,
    Bksp,
    Char(char),
    Jump(i32),
}

static KEYS: Mutex<std::collections::VecDeque<Key>> = Mutex::new(std::collections::VecDeque::new());
static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TYPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LL_SHIFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LL_CTRL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LL_CAPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static EATEN_KEYS: [std::sync::atomic::AtomicBool; 256] = [const { std::sync::atomic::AtomicBool::new(false) }; 256];
static EATEN_MOUSE_BTNS: AtomicU32 = AtomicU32::new(0);

const WM_TEKILA_LL_KEY: u32 = WM_APP + 0x55;
const WM_TEKILA_LL_MOUSE: u32 = WM_APP + 0x56;

const MOUSE_BIT_L: u32 = 1 << 0;
const MOUSE_BIT_R: u32 = 1 << 1;
const MOUSE_BIT_M: u32 = 1 << 2;
const MOUSE_BIT_X: u32 = 1 << 3;

fn mouse_btn_bit(msg: u32) -> u32 {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP => MOUSE_BIT_L,
        WM_RBUTTONDOWN | WM_RBUTTONUP => MOUSE_BIT_R,
        WM_MBUTTONDOWN | WM_MBUTTONUP => MOUSE_BIT_M,
        WM_XBUTTONDOWN | WM_XBUTTONUP => MOUSE_BIT_X,
        _ => 0,
    }
}

fn pack_screen_pt(x: i32, y: i32) -> LPARAM {
    ((x as u32 as usize) | ((y as u32 as usize) << 32)) as LPARAM
}

fn unpack_screen_pt(lp: LPARAM) -> (i32, i32) {
    let raw = lp as usize;
    ((raw & 0xFFFF_FFFF) as u32 as i32, ((raw >> 32) & 0xFFFF_FFFF) as u32 as i32)
}

unsafe fn point_in_our_process(pt: POINT) -> bool {
    unsafe {
        let w = WindowFromPoint(pt);
        if w.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        pid == GetCurrentProcessId()
    }
}

unsafe extern "system" fn mouse_ll(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match std::panic::catch_unwind(|| unsafe { mouse_ll_inner(code, wp, lp) }) {
        Ok(r) => r,
        Err(_) => unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) },
    }
}

/// Lock-free low-level mouse hook: swallows mouse clicks and wheel scrolls while the Modern UI is
/// open (over our process) so input mods polling `GetAsyncKeyState(VK_LBUTTON/VK_RBUTTON)` or
/// `WH_GETMESSAGE` never fire/aim/accelerate in the game, and forwards events directly to our
/// overlay window. Never swallows `WM_MOUSEMOVE` so the hardware cursor stays responsive.
unsafe fn mouse_ll_inner(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let msg = wp as u32;
        let ms = unsafe { &*(lp as *const MSLLHOOKSTRUCT) };
        let h = HWND_.load(Ordering::Relaxed);

        if msg == WM_MOUSEMOVE {
            // While dragging a slider or panel whose LBUTTON press we swallowed, keep feeding
            // screen coordinates to our overlay even if the cursor briefly moves outside it.
            if (EATEN_MOUSE_BTNS.load(Ordering::Relaxed) & MOUSE_BIT_L) != 0 && h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_TEKILA_LL_MOUSE, msg as WPARAM, pack_screen_pt(ms.pt.x, ms.pt.y));
                }
            }
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) };
        }

        let is_up = matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP);
        if is_up {
            let bit = mouse_btn_bit(msg);
            if (EATEN_MOUSE_BTNS.fetch_and(!bit, Ordering::Relaxed) & bit) != 0 {
                if msg == WM_LBUTTONUP && h != 0 {
                    unsafe {
                        PostMessageW(h as HWND, WM_TEKILA_LL_MOUSE, msg as WPARAM, pack_screen_pt(ms.pt.x, ms.pt.y));
                    }
                }
                return 1;
            }
        }

        let is_down_or_wheel = matches!(
            msg,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL
        );
        if is_down_or_wheel && block_game_input() && crate::game_focused() && unsafe { point_in_our_process(ms.pt) } {
            let bit = mouse_btn_bit(msg);
            if bit != 0 {
                EATEN_MOUSE_BTNS.fetch_or(bit, Ordering::Relaxed);
            }
            if h != 0 && matches!(msg, WM_LBUTTONDOWN | WM_MOUSEWHEEL) {
                let delta = if msg == WM_MOUSEWHEEL { ((ms.mouseData >> 16) as u16) as usize } else { 0 };
                let packed_wp = (msg as usize) | (delta << 16);
                unsafe {
                    PostMessageW(h as HWND, WM_TEKILA_LL_MOUSE, packed_wp, pack_screen_pt(ms.pt.x, ms.pt.y));
                }
            }
            return 1;
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) }
}

fn should_passthrough_ll_key(vk: u16, alt: bool) -> bool {
    if alt {
        return true; // Allow Alt+Tab, Alt+F4, Alt+Enter natively
    }
    matches!(
        vk,
        0x12 | 0xA4 | 0xA5 // Alt / LAlt / RAlt
        | 0x5B | 0x5C      // LWin / RWin
        | 0x2C             // PrintScreen
        | 0x13             // Pause
        | 0xA6..=0xB7      // Browser / Volume / Media keys
        | 0x70..=0x87      // F1..F24 (includes F8 menu toggle, F6 prompt, F9/F10 overlays, F12)
    )
}

fn reset_ll_modifiers() {
    LL_SHIFT.store(false, Ordering::Relaxed);
    LL_CTRL.store(false, Ordering::Relaxed);
}

pub(crate) fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

fn nav(vk: u16) -> Option<usize> {
    (0..6).find(|&k| NUM[k] == vk || ARROWS[k].contains(&vk)).map(|k| k + 1)
}

fn key_of(vk: u16, typing: bool) -> Option<Key> {
    if typing {
        match vk {
            0x08 => return Some(Key::Bksp),
            0x1b => return Some(Key::Esc),
            0x20 => return Some(Key::Char(' ')),
            0xbd | 0x6d => return Some(Key::Char('-')),
            0xbe | 0x6e => return Some(Key::Char('.')),
            0xbc => return Some(Key::Char(',')),
            0x30..=0x39 | 0x41..=0x5a => return Some(Key::Char((vk as u8).to_ascii_lowercase() as char)),
            _ => {}
        }
    }
    match vk {
        0x09 => Some(Key::Tab),
        0x21 => Some(Key::Jump(-10)),
        0x22 => Some(Key::Jump(10)),
        0x24 => Some(Key::Jump(i32::MIN)),
        0x23 => Some(Key::Jump(i32::MAX)),
        _ => nav(vk).map(Key::Move),
    }
}

unsafe extern "system" fn keyboard(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match std::panic::catch_unwind(|| unsafe { keyboard_inner(code, wp, lp) }) {
        Ok(r) => r,
        Err(_) => unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) },
    }
}

unsafe fn keyboard_inner(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        let vk = k.vkCode as u16;
        let down = wp == WM_KEYDOWN as usize || wp == WM_SYSKEYDOWN as usize;
        let up = wp == WM_KEYUP as usize || wp == WM_SYSKEYUP as usize;
        let alt = k.flags & LLKHF_ALTDOWN != 0;

        if up {
            match vk {
                0x10 | 0xA0 | 0xA1 => LL_SHIFT.store(false, Ordering::Relaxed),
                0x11 | 0xA2 | 0xA3 => LL_CTRL.store(false, Ordering::Relaxed),
                _ => {}
            }
            // Swallow matching KEYUP for any key whose KEYDOWN we ate — even right after the menu
            // closed (e.g. Esc) — while letting keys pressed BEFORE the menu opened release cleanly.
            if (vk as usize) < EATEN_KEYS.len() && EATEN_KEYS[vk as usize].swap(false, Ordering::Relaxed) {
                return 1;
            }
        }

        if OPEN.load(Ordering::Relaxed) && crate::game_focused() {
            if should_passthrough_ll_key(vk, alt) {
                return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) };
            }
            if down {
                if (vk as usize) < EATEN_KEYS.len() {
                    EATEN_KEYS[vk as usize].store(true, Ordering::Relaxed);
                }
                match vk {
                    0x10 | 0xA0 | 0xA1 => {
                        LL_SHIFT.store(true, Ordering::Relaxed);
                        return 1;
                    }
                    0x11 | 0xA2 | 0xA3 => {
                        LL_CTRL.store(true, Ordering::Relaxed);
                        return 1;
                    }
                    0x14 => {
                        let prev = LL_CAPS.load(Ordering::Relaxed);
                        LL_CAPS.store(!prev, Ordering::Relaxed);
                        return 1;
                    }
                    _ => {}
                }
                if crate::dashboard::MODERN_UI.load(Ordering::Relaxed) {
                    let h = HWND_.load(Ordering::Relaxed);
                    if h != 0 {
                        let flags = ((k.scanCode as usize & 0xFFFF) << 16)
                            | usize::from(LL_SHIFT.load(Ordering::Relaxed))
                            | (usize::from(LL_CTRL.load(Ordering::Relaxed)) << 1)
                            | (usize::from(LL_CAPS.load(Ordering::Relaxed)) << 2);
                        unsafe { PostMessageW(h as HWND, WM_TEKILA_LL_KEY, vk as WPARAM, flags as LPARAM) };
                    }
                    return 1;
                } else {
                    let typing = TYPING.load(Ordering::Relaxed);
                    if let Some(m) = key_of(vk, typing) {
                        if let Ok(mut q) = KEYS.try_lock() && q.len() < 32 {
                            q.push_back(m);
                        }
                    }
                    // Swallow ALL regular gameplay keys while Compact Menu is open too so M/F/E/Space never leak!
                    return 1;
                }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) }
}
const ROWS: usize = 16;
const CLASS: &str = "unbk_trainer_menu";

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Prop,
    Building,
    Vehicle,
    Person,
}

struct Entry {
    name: String,
    display: Option<String>,
    hash: u64,
    size: f32,
    path: Vec<String>,
}

impl Entry {
    fn display_name(&self) -> &str {
        self.display.as_deref().unwrap_or(&self.name)
    }
}

/// Moves a leading abbreviated two-digit year (`'19 Bravado Buffalo`) to the end as a 4-digit year
/// (`Bravado Buffalo (2019)`). Names without a leading abbreviated year are preserved verbatim.
fn format_vehicle_display_name(raw: &str) -> String {
    let s = raw.trim();
    let after_quote = s.strip_prefix('\'').or_else(|| s.strip_prefix('\u{2019}'));
    if let Some(rest) = after_quote {
        let bytes = rest.as_bytes();
        if bytes.len() >= 4
            && bytes[0].is_ascii_digit()
            && bytes[1].is_ascii_digit()
            && bytes[2].is_ascii_whitespace()
        {
            let name = rest[2..].trim();
            if !name.is_empty()
                && let Ok(yy) = rest[..2].parse::<u32>()
            {
                let year = if yy <= 35 { 2000 + yy } else { 1900 + yy };
                return format!("{name} ({year})");
            }
        }
    }
    s.to_string()
}

/// Parses optional external `vehicle-display-names.tsv` (`model<TAB>display name`).
fn parse_vehicle_display_names(text: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((model, display)) = line.split_once('\t') else { continue };
        let model = model.trim().to_ascii_lowercase();
        let display = format_vehicle_display_name(display);
        if !model.is_empty() && !display.is_empty() {
            map.insert(model, display);
        }
    }
    map
}

/// Matches a vehicle query against display name (including 4-digit year), internal model identifier,
/// and class label. Leading apostrophes on abbreviated year queries (e.g. `'19`) are also accepted.
pub(crate) fn vehicle_matches_query(cls: &str, model: &str, display: &str, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let hay_disp = display.to_ascii_lowercase();
    let hay_model = model.to_ascii_lowercase();
    let hay_cls = cls.to_ascii_lowercase();
    let hay_lbl = group_label(cls).to_ascii_lowercase();
    q.split_whitespace().all(|raw_w| {
        let w = raw_w.trim_start_matches(['\'', '\u{2019}']);
        if w.is_empty() {
            return true;
        }
        hay_disp.contains(w) || hay_model.contains(w) || hay_cls.contains(w) || hay_lbl.contains(w)
    })
}

fn find_vehicle_by_query<'a>(entries: &'a [Entry], query: &str) -> Option<&'a Entry> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    if let Some(e) = entries.iter().find(|e| e.name.eq_ignore_ascii_case(q) || e.display_name().eq_ignore_ascii_case(q)) {
        return Some(e);
    }
    let ql = q.to_ascii_lowercase();
    if let Some(e) = entries.iter().find(|e| e.name.to_ascii_lowercase().starts_with(&ql) || e.display_name().to_ascii_lowercase().starts_with(&ql)) {
        return Some(e);
    }
    entries.iter().find(|e| {
        let cls = e.path.first().map_or("", String::as_str);
        vehicle_matches_query(cls, &e.name, e.display_name(), &ql)
    })
}

#[derive(Clone)]
enum Row {
    Group(String, usize),
    Leaf(usize),
    Action(usize),
    Var(usize),
    VarGroup(&'static str, usize),
    Car(usize),
    Section(usize),
    Pick(usize, usize),
    Search,
    Slot(usize),
    Saved(usize),
}

const SYNONYMS: [(&str, &[&str]); 25] = [
    ("defaults", &["reset"]),
    ("criminal", &["jason:", "lucia:"]),
    ("profile", &["jason:", "lucia:"]),
    ("police", &["wanted", "suspect"]),
    ("cop", &["wanted", "suspect", "police"]),
    ("cops", &["wanted", "suspect", "police"]),
    ("stars", &["wanted", "suspect"]),
    ("car", &["vehicle"]),
    ("cars", &["vehicle"]),
    ("tp", &["teleport", "waypoint", "objective"]),
    ("teleport", &["waypoint", "objective", "forward", "position"]),
    ("money", &["cash", "bank"]),
    ("health", &["heal", "god"]),
    ("invincible", &["god", "proof"]),
    ("noclip", &["fly"]),
    ("jiggle", &["physics"]),
    ("upgrades", &["tuning", "max out"]),
    ("tune", &["tuning", "max out"]),
    ("skin", &["outfit", "person"]),
    ("color", &["colour", "vignette"]),
    ("colour", &["vignette"]),
    ("kit", &["weapon kits", "loadout"]),
    ("loadout", &["weapon kits"]),
    ("suppressor", &["weapon kits", "attachments"]),
    ("silencer", &["weapon kits", "attachments"]),
];

fn rank(label: &str, section: &str, query: &str) -> Option<u8> {
    let hit = |hay: &str, w: &str| hay.contains(w) || SYNONYMS.iter().any(|(k, alts)| *k == w && alts.iter().any(|a| hay.contains(a)));
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        None
    } else if words.iter().all(|w| hit(label, w)) {
        Some(0)
    } else if words.iter().all(|w| hit(label, w) || hit(section, w)) {
        Some(1)
    } else {
        None
    }
}

fn search_hits<'a>(index: impl Iterator<Item = (&'a str, &'a str)>, query: &str) -> Vec<usize> {
    let q = query.to_lowercase();
    let mut v: Vec<(u8, usize)> = index.enumerate().filter_map(|(i, (l, s))| rank(l, s, &q).map(|r| (r, i))).collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

struct Found {
    section: Option<usize>,
    row: Row,
    hay: String,
    sec: String,
}

struct Search {
    command: Option<usize>,
    text: String,
    hits: Vec<usize>,
    sel: usize,
}

fn section_name(s: Option<usize>) -> &'static str {
    s.map_or(tr("Main menu"), |k| tr(SECTIONS[k].0))
}

fn build_index(m: &Menu) -> Vec<Found> {
    let mk = |section: Option<usize>, row: Row| {
        let words = || (row_view(row_label(m, &row)).0.to_lowercase(), section_name(section).to_lowercase());
        let (mut hay, mut sec) = words();
        if crate::lang::active() {
            let (h, s) = crate::lang::english(words);
            hay = format!("{hay} {h}");
            sec = format!("{sec} {s}");
        }
        Found { section, row, hay, sec }
    };
    let mut v: Vec<Found> = (0..TOP).map(|k| mk(None, Row::Section(k))).collect();
    let in_sub = |i: usize| SECTIONS[TOP..].iter().any(|x| x.2.contains(&i));
    let mut seen = std::collections::HashSet::new();
    for (k, (_, _, rows)) in SECTIONS.iter().enumerate() {
        v.extend(rows.iter().filter(|&&i| (k >= TOP || !in_sub(i)) && seen.insert(i)).map(|&i| mk(Some(k), item_row(i))));
    }
    v
}

fn jump(sel: usize, n: usize, d: i32) -> usize {
    (sel as i64 + d as i64).clamp(0, n.saturating_sub(1) as i64) as usize
}

pub(crate) const TOGGLE: usize = 100;

pub(crate) const SUB: usize = 900;
const TOP: usize = 12;

pub(crate) const SECTIONS: [(&str, &str, &[usize]); 34] = [
    ("Player", "Invincible, damage proofs, stamina, focus, fast run, strength, no ragdoll, noclip, fly, heal, armor", &[29, 51, 26, SUB + 12, 28, TOGGLE + 3, TOGGLE + 16, TOGGLE + 1, TOGGLE + 32, 241, 240, TOGGLE + 38, TOGGLE + 23, TOGGLE + 39, 43]),
    ("Weapons", "Give all weapons, weapon kits, infinite ammo, no reload, bullets, weapons anywhere", &[49, 207, 229, 27, TOGGLE, TOGGLE + 24, 301, 302, SUB + 25, 208, 209, SUB + 13]),
    ("Vehicles", "My vehicles, tuning, looks, controls; spawn, bring, lock, remove", &[SUB + 14, 2, 202, 10, 3, 4, 11, SUB + 26, SUB + 15, SUB + 16, SUB + 17]),
    ("Character & body", "Switch character, play as someone else, your clothes, body", &[76, 77, SUB + 18, SUB + 19, SUB + 32, SUB + 33, SUB + 23, SUB + 28]),
    ("People", "Spawn people and enemies, copy someone, saved people, bodyguards, nearby", &[SUB + 29, SUB + 30, SUB + 31]),
    ("World", "ESP, weather, time, slow motion, traffic and people, riot, anyone can die, spawn props", &[55, 56, 257, 254, 41, TOGGLE + 22, 31, TOGGLE + 15, TOGGLE + 14, SUB + 21, SUB + 22, TOGGLE + 40, TOGGLE + 41]),
    ("Police", "Wanted level, heat, suspect stars", &[23, 24, 87, 25, TOGGLE + 9, TOGGLE + 17, 52, TOGGLE + 26]),
    ("Teleport", "Waypoint, mission objective, nuke, forward, up, 10 saved positions", &[9, 53, 74, 5, 6, 7, 8, 200, 201, 204]),
    ("Money", "Cash, bank, wallet & bank status, no wallet limit, empty the bank", &[85, 13, 244, 245, TOGGLE + 30, 35, 86]),
    ("Story", "Skip checkpoint, auto-skip on fail, skip cutscenes", &[62, TOGGLE + 28, TOGGLE + 27]),
    ("Camera & GUI", "First person, free camera, hide HUD, hide prompts, see-through me, no black bars, vignette off or a colour", &[TOGGLE + 29, TOGGLE + 35, 255, 256, TOGGLE + 36, TOGGLE + crate::toggles::HIDE_PROMPTS, TOGGLE + 33, TOGGLE + 42, TOGGLE + 43]),
    ("Menu", "Menu position, language, keys, reset everything, credits, unload Tekila Trainer", &[234, 42, 98, SUB + 24, 206, 80, 216, 91]),
    ("Damage proofs", "Bullets, fire, blasts, staggers, falls", &[TOGGLE + 19, TOGGLE + 20, TOGGLE + 4, TOGGLE + 18, TOGGLE + 2]),
    ("Bullets & explosions", "One-hit kill, impact gun, fire and explosive bullets, explosion type, size and sound", &[242, 243, TOGGLE + 37, TOGGLE + 10, 298, 299, 300]),
    ("My vehicles", "Your own cars: bring, claim, call, copy, remove, tracker, autopilot", &[71, 22, 34, 20, 21, 32, 72, 253]),
    ("Vehicle tuning", "Max out, boost, jump, grip, brakes, power, nitrous", &[33, 37, 250, 246, 247, 248, 249, TOGGLE + 7]),
    ("Vehicle looks", "Clean or filthy, random looks, paint, finish, unique looks, variants, dirt colour", &[TOGGLE + 13, 39, 19, 14, 15, 18, 16, 17, 12, 307, 308, 309]),
    ("Controls", "Engine, lights, doors, indicators, locks, speedometer", &[67, 68, 232, 233, 69, 235, 236, 70, 40, 251, 252, SUB + 27]),
    ("Play as someone else", "Play as Vicki, Mandy, or back to yourself", &[81, 82, 78]),
    ("Your character", "Customize who you play: take off or put back your clothes, copy the nearest person's look, body", &[60, 90, 258, 305, SUB + 20]),
    ("Body", "Chest and butt jiggle, muscle, weight, body type, training, apply", &[83, 84, 95, 94, 96, 226, 227, 228, 97]),
    ("Traffic", "Remove people, remove traffic, aggressive, kill near, clear area", &[TOGGLE + 5, TOGGLE + 6, TOGGLE + 34, 73, 75]),
    ("Spawn", "Props and buildings", &[0, 1]),
    ("Jason & Lucia", "Relationship status and criminal profiles", &[50, 65, 79]),
    ("Keys", "Rebind the menu keys", &[92, 93, 99]),
    ("Weapon kits", "Ready-made loadouts, custom kits with attachments, save or load a kit", &[217, 218, 219, 220, 221, 222, 223, 224, 225]),
    ("Repair & protection", "Repair, flip, refuel, invincible, auto-repair, infinite fuel", &[30, 36, 38, TOGGLE + 11, TOGGLE + 12, TOGGLE + 21]),
    ("Speedometer", "On or off, unit, dashboard style, position", &[TOGGLE + 31, 203, 237, 238]),
    ("Quick animations", "Random animation, stop, animal jump and fly", &[286, 287, 288, 289]),
    ("Spawn people", "Quick pick, any person, count, copy the nearest, saved people, enemies", &[64, 45, 46, 44, 88, 89, 63]),
    ("Bodyguards", "Hire bodyguards or guards, dismiss them, their clothes", &[47, 66, 48, 61]),
    ("Nearby NPCs", "Nearby people, scan, command one, scenario animations", &[54, 210, 211, 212, 213, 214]),
    ("Dress people nearby", "Customize people around you: the nearest one's outfit and pieces, everyone's clothes within 30 m", &[57, 58, 59, 230, 231]),
    ("Restore look", "Save your current look, then bring it back if you turn invisible or glitched", &[259, 285]),
];

fn parent(k: usize) -> Option<usize> {
    SECTIONS.iter().position(|x| x.2.contains(&(SUB + k)))
}

fn chain(k: usize) -> Vec<usize> {
    let mut v = vec![k];
    while let Some(p) = parent(v[0]) {
        v.insert(0, p);
    }
    v
}

fn item_row(i: usize) -> Row {
    if i >= SUB { Row::Section(i - SUB) } else { Row::Action(i) }
}

const VAR_GROUPS: [&str; 4] = ["Designed looks", "Logos & decals", "Paint liveries", "Props & extras"];

fn var_group(v: &(String, u32, bool)) -> &'static str {
    if v.2 {
        VAR_GROUPS[0]
    } else if v.0.starts_with("decal: ") {
        VAR_GROUPS[1]
    } else if v.0.starts_with("paint: ") {
        VAR_GROUPS[2]
    } else {
        VAR_GROUPS[3]
    }
}

const ROOT: [&str; 100] = [
    "Props", "Buildings", "Spawn a vehicle", "Bring nearest vehicle", "Remove last spawn", "50 m forward", "20 m up", "Saved positions", "Undo last teleport", "To map waypoint", "Get in last spawned vehicle", "Remove spawned vehicles", "Dirt colour", "Give cash (fill wallet)", "Paint (next colour)", "Paint finish (next)", "Respawn as next variant", "Respawn with next upgrade", "Unique look (next)", "Randomize looks", "Copy an owned car to a free garage", "Remove an owned car", "Make this vehicle mine", "Clear wanted level and heat", "Wanted level +1", "Never wanted",
    "Invincible (god mode)", "Infinite ammo", "Infinite stamina", "Heal", "Fix vehicle", "Time of day",
    "Remove tracker", "Max out upgrades", "Call a vehicle from a garage", "Fill the bank",
    "Flip upright", "Boost forward", "Refuel", "Make vehicle filthy",
    "Lock", "Weather", "Menu position", "Fly speed",
    "Spawn person", "Person", "Count", "Bodyguards", "Dismiss bodyguards", "Give weapons",
    "Relationship status", "Armor", "Suspect stars", "To mission objective", "Nearby people", "ESP", "ESP range",
    "Outfit: next", "Clothes: remove next piece", "Clothes: put back",
    "Take off all clothes", "Bodyguards: no clothes",
    "Skip checkpoint", "Spawn enemies",
    "Quick pick", "Jason", "Guards",
    "Engine on / off", "Lights", "Doors open / shut", "Hazard lights",
    "Bring my vehicle to me", "Autopilot to waypoint",
    "Kill everyone near", "Nuke the waypoint", "Clear area",
    "Switch Jason / Lucia", "Play as nearest person", "Back to yourself", "Lucia", "Reset everything",
    "Play as Vicki", "Play as Mandy",
    "Chest physics", "Butt physics",
    "Wallet & bank", "Empty the bank", "Max wanted level",
    "Spawn a copy of the nearest person", "Saved people",
    "Put your clothes back on",
    "Unload Tekila Trainer", "Open the menu", "Act on a prompt",
    "Weight", "Muscle", "Body type", "Apply changes",
    "Language", "First person on controller",
];

const QUICK_PICKS: [(&str, u64); 11] = [
    ("Mandy", 0x9546_0bfd_b390_7738),
    ("Vicki", 0x6307_3d1e_e4a0_783a),
    ("Cal", 0x78b2_6fde_4636_0cd8),
    ("Brian", 0xb691_2a80_ed6c_91a8),
    ("Dre'Quan", 0x7bec_e054_2858_499b),
    ("Stefanie", 0x8b25_fb11_bca9_0835),
    ("Armored SWAT", 0xe309_3586_4a8f_db5a),
    ("Bodyguard", 0x4c52_6f3b_ba2d_8444),
    ("Legendary bear", 0x0a96_439a_0064_36d6),
    ("Black panther", 0xc6e7_e492_66b1_ee9f),
    ("Two-headed gator", 0x16ce_7804_4eed_2b21),
];
static QUICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(crate) static CORNER: AtomicUsize = AtomicUsize::new(0);
const CORNERS: [&str; 4] = ["top left", "top right", "bottom left", "bottom right"];

struct Menu {
    open: bool,
    at: Option<Kind>,
    path: Vec<String>,
    sel: Vec<usize>,
    rows: Vec<Row>,
    cats: [Vec<Entry>; 4],
    slots: bool,
    status: String,
    keys: [bool; 6],
    var: Option<(usize, Vec<(String, u32, bool)>)>,
    var_group: Option<&'static str>,
    cars: Option<(usize, Vec<(u64, String)>)>,
    section: Option<usize>,
    pick: Option<usize>,
    index: Vec<Found>,
    search: Option<Search>,
    saved: bool,
}

static MENU: Mutex<Menu> = Mutex::new(Menu {
    open: false,
    at: None,
    path: Vec::new(),
    sel: Vec::new(),
    rows: Vec::new(),
    cats: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
    slots: false,
    status: String::new(),
    keys: [false; 6],
    var: None,
    var_group: None,
    cars: None,
    section: None,
    pick: None,
    index: Vec::new(),
    search: None,
    saved: false,
});
static HWND_: AtomicUsize = AtomicUsize::new(0);
/// The picture the overlay window last had uploaded, and where: the same picture in the same place
/// is left alone on the ticks in between (see `render_prompt`).
static UPLOADED: Mutex<Option<(Arc<Vec<u32>>, POINT, SIZE)>> = Mutex::new(None);

pub(crate) fn is_overlay(h: HWND) -> bool {
    h as usize == HWND_.load(Ordering::Relaxed)
}
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static KB_THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static KB_TID: AtomicU32 = AtomicU32::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const VEHICLE_CLASSES: [(u8, &str); 27] = [
    (0, "Compacts"), (1, "Sedans"), (3, "Coupes"), (6, "Sports"), (5, "Sports classics"), (7, "Super"),
    (4, "Muscle cars"), (2, "SUVs"), (29, "Pickups"), (12, "Vans"), (9, "Off-road"), (8, "Motorcycles"),
    (13, "Cycles"), (14, "Boats"), (250, "Diving Boats"), (15, "Helicopters"), (16, "Planes"), (18, "Emergency"), (19, "Military"),
    (27, "Armored"), (26, "Weaponized"), (17, "Service"), (20, "Commercial"), (10, "Industrial"),
    (28, "Industrial"), (11, "Utility"), (21, "Trains"),
];

fn class_rank(group: &str) -> usize {
    VEHICLE_CLASSES.iter().position(|c| c.1 == group).unwrap_or(if group == "Other" { VEHICLE_CLASSES.len() } else { usize::MAX })
}

fn load(file: &str, kind: Kind, keep: impl Fn(&str, f32) -> bool) -> Vec<Entry> {
    let text = crate::props::data_text(file).unwrap_or_default();
    let g = if kind == Kind::Vehicle { crate::locate::find_game() } else { None };
    let display_names = if kind == Kind::Vehicle {
        crate::props::data_text("vehicle-display-names.tsv").map(|t| parse_vehicle_display_names(&t)).unwrap_or_default()
    } else {
        std::collections::HashMap::new()
    };
    let mut v: Vec<Entry> = text
        .lines()
        .filter_map(|l| {
            let mut w = l.split(' ');
            let (h, n, s) = (w.next()?, w.next()?, w.next()?);
            let d: Vec<f32> = s.split('x').filter_map(|x| x.parse().ok()).collect();
            let size = d.iter().take(2).cloned().fold(0.0, f32::max);
            if !keep(n, size) {
                return None;
            }
            let hash = u64::from_str_radix(h, 16).ok()?;
            let path: Vec<String> = match kind {
                Kind::Vehicle if n.contains('|') => n.split('|').filter(|p| !p.is_empty()).map(str::to_string).collect(),
                Kind::Vehicle => {
                    let c = g.as_ref().and_then(|g| crate::spawn::model_by_hash(g, hash).and_then(|m| crate::spawn::vehicle_class(g, m)));
                    let group = VEHICLE_CLASSES.iter().find(|v| Some(v.0) == c).map_or("Other", |v| v.1);
                    vec![group.to_string(), n.to_string()]
                }
                _ => n.split('_').map(str::to_string).collect(),
            };
            let name = if kind == Kind::Vehicle { path.last()?.clone() } else { n.to_string() };
            let display = if kind == Kind::Vehicle { display_names.get(&name.to_ascii_lowercase()).cloned() } else { None };
            Some(Entry { name, display, hash, size, path })
        })
        .collect();
    if kind == Kind::Vehicle {
        v.sort_by(|a, b| {
            let a_dir = &a.path[..a.path.len().saturating_sub(1)];
            let b_dir = &b.path[..b.path.len().saturating_sub(1)];
            (class_rank(&a.path[0]), a_dir, a.display_name().to_ascii_lowercase(), &a.name)
                .cmp(&(class_rank(&b.path[0]), b_dir, b.display_name().to_ascii_lowercase(), &b.name))
        });
    } else {
        v.sort_by(|a, b| a.name.cmp(&b.name));
    }
    v.dedup_by(|a, b| a.hash == b.hash);
    if kind == Kind::Vehicle {
        if let Some(k) = v.iter().position(|e| e.hash == crate::spawn::BOMBORA) {
            let mut kit = Entry { name: BOMBORA_KIT.into(), display: None, hash: v[k].hash, size: v[k].size, path: v[k].path.clone() };
            *kit.path.last_mut().unwrap() = BOMBORA_KIT.into();
            v.insert(k + 1, kit);
        }
        // Populate the dedicated "Diving Boats" category right after "Boats" using verified 64-bit model keys.
        let insert_at = v
            .iter()
            .position(|e| class_rank(&e.path[0]) > class_rank("Diving Boats"))
            .unwrap_or(v.len());
        let diving_entries: Vec<Entry> = crate::spawn::DIVING_BOATS
            .iter()
            .map(|spec| {
                let sz = v.iter().find(|e| e.hash == spec.model_hash).map_or(5.0, |e| e.size);
                Entry {
                    name: spec.model.to_string(),
                    display: Some(spec.display.to_string()),
                    hash: spec.model_hash,
                    size: sz,
                    path: vec!["Diving Boats".into(), spec.model.to_string()],
                }
            })
            .collect();
        v.splice(insert_at..insert_at, diving_entries);
    }
    if kind == Kind::Vehicle && !display_names.is_empty() {
        let mapped = v.iter().filter(|e| e.display.is_some()).count();
        log!("menu: vehicle display names loaded ({mapped}/{} matched)", v.len());
    }
    v
}

fn load_all(m: &mut Menu) {
    let no_parts = |n: &str| !["_lod", "slod", "proxy", "_shad", "decal", "gi_"].iter().any(|k| n.contains(k));
    m.cats[0] = load("names.txt", Kind::Prop, |n, s| no_parts(n) && s > 0.05);
    m.cats[1] = load("names2.txt", Kind::Building, |n, s| no_parts(n) && s > 0.5);
    m.cats[2] = load("vehicles.txt", Kind::Vehicle, |_, _| true);
    m.cats[3] = people();
    log!("menu: {} props, {} buildings, {} vehicles, {} people", m.cats[0].len(), m.cats[1].len(), m.cats[2].len(), m.cats[3].len());
}

const PEOPLE_GROUPS: [(&str, &str); 6] = [("cs_", "Story characters"), ("s_", "Service people"), ("a_", "Ambient"), ("g_", "Gangs"), ("cr", "Animals"), ("", "Other")];

fn people() -> Vec<Entry> {
    let mut v: Vec<(usize, Entry)> = crate::people::models()
        .iter()
        .map(|(k, n)| {
            let (gi, rest, name) = if n == "?" {
                (PEOPLE_GROUPS.len(), format!("{k:016x}"), format!("{k:016x}"))
            } else {
                let gi = PEOPLE_GROUPS.iter().position(|g| n.starts_with(g.0)).unwrap_or(PEOPLE_GROUPS.len() - 1);
                (gi, n[PEOPLE_GROUPS[gi].0.len()..].to_string(), n.clone())
            };
            let letter = rest.split('_').find(|t| t.len() > 1).and_then(|t| t.chars().next()).unwrap_or('?').to_ascii_uppercase().to_string();
            (gi, Entry { path: vec![PEOPLE_GROUPS.get(gi).map_or("Unnamed", |g| g.1).to_string(), letter, name.clone()], name, display: None, hash: *k, size: 0.0 })
        })
        .collect();
    v.sort_by(|a, b| (a.0, &a.1.path).cmp(&(b.0, &b.1.path)));
    v.into_iter().map(|x| x.1).collect()
}

const MONEY: usize = 8;
static MONEY_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn rebuild(m: &mut Menu) {
    m.index = build_index(m);
    if m.section == Some(MONEY) {
        MONEY_DIRTY.store(true, Ordering::Relaxed);
    }
    if let Some(w) = m.pick {
        m.rows = (0..5).map(|k| Row::Pick(w, k)).collect();
        return;
    }
    if m.slots {
        m.rows = (0..crate::positions::COUNT).map(Row::Slot).collect();
        return;
    }
    if m.saved {
        m.rows = (0..crate::people::SAVED_COUNT).map(Row::Saved).collect();
        return;
    }
    if let Some((_, l)) = &m.cars {
        m.rows = (0..l.len()).map(Row::Car).collect();
        return;
    }
    if let Some((_, l)) = &m.var {
        m.rows = match m.var_group {
            Some(g) => (1..=l.len()).filter(|&k| var_group(&l[k - 1]) == g).map(Row::Var).collect(),
            None => std::iter::once(Row::Var(0))
                .chain(VAR_GROUPS.iter().map(|&g| Row::VarGroup(g, l.iter().filter(|v| var_group(v) == g).count())).filter(|r| matches!(r, Row::VarGroup(_, n) if *n > 0)))
                .collect(),
        };
        return;
    }
    let Some(kind) = m.at else {
        m.rows = match m.section {
            Some(k) => {
                let h = *HERE.lock().unwrap();
                SECTIONS[k].2.iter().filter(|&&i| applies(i, &h)).map(|&i| item_row(i)).collect()
            }
            None => std::iter::once(Row::Search).chain((0..TOP).map(Row::Section)).chain(TRACKED.load(Ordering::Relaxed).then_some(Row::Action(32))).collect(),
        };
        return;
    };
    let entries = &m.cats[kind as usize];
    let d = m.path.len();
    let mut groups: Vec<(String, usize, usize)> = Vec::new();
    let mut leaves = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if e.path.len() <= d || e.path[..d] != m.path[..] {
            continue;
        }
        if e.path.len() == d + 1 {
            leaves.push(i);
            continue;
        }
        match groups.last_mut() {
            Some(g) if g.0 == e.path[d] => {
                g.1 += 1;
                g.2 = i;
            }
            _ => groups.push((e.path[d].clone(), 1, i)),
        }
    }
    m.rows = groups.into_iter().map(|(t, n, i)| if n == 1 { Row::Leaf(i) } else { Row::Group(t, n) }).chain(leaves.into_iter().map(Row::Leaf)).collect();
}

/// Path components that name a group (vehicle class, people group, "Other") are translated; model names stay as they are.
fn group_label(t: &str) -> String {
    VEHICLE_CLASSES.iter().map(|c| c.1).chain(["Other", "Unnamed"]).chain(PEOPLE_GROUPS.iter().map(|g| g.1)).find(|c| c == &t).map_or_else(|| t.to_string(), |c| tr(c).to_string())
}

fn row_label(m: &Menu, r: &Row) -> String {
    match r {
        Row::Group(t, n) => format!("{}  \u{25b8}  ({n})", group_label(t)),
        Row::Leaf(i) => m.at.and_then(|k| m.cats[k as usize].get(*i)).map_or(String::new(), |e| {
            let label = e.display_name();
            if m.at == Some(Kind::Vehicle) && crate::spawn::has_unique_variants(e.hash) { format!("{label}  +") } else { label.to_string() }
        }),
        Row::Var(0) => tr("Default (traffic look)").into(),
        Row::Var(k) => m.var.as_ref().and_then(|v| v.1.get(k - 1)).map_or(String::new(), |v| v.0.trim_start_matches("decal: ").trim_start_matches("paint: ").replace('_', " ")),
        Row::VarGroup(g, n) => format!("{}  \u{25b8}  ({n})", tr(g)),
        Row::Section(k) => format!("{}  \u{25b8}", tr(SECTIONS[*k].0)),
        Row::Search => tr("Search").into(),
        Row::Slot(k) => crate::positions::label(*k),
        Row::Saved(k) => crate::people::saved_label(*k),
        Row::Car(k) => m.cars.as_ref().and_then(|c| c.1.get(*k)).map_or(String::new(), |c| c.1.clone()),
        Row::Pick(w, k) => {
            let h = *HERE.lock().unwrap();
            let (name, active) = match (*w, k.checked_sub(1)) {
                (_, None) => (tr("Natural (game decides)"), if *w == 0 { crate::character::BOND.load(Ordering::Relaxed) } else { crate::character::TEMPER[*w - 1].load(Ordering::Relaxed) } == 0),
                (0, Some(s)) => (tr(if s == 1 && h.partners { "Partners in Crime" } else { crate::character::STATES[s] }), crate::character::BOND.load(Ordering::Relaxed) == *k),
                (_, Some(t)) => (tr(crate::character::TEMPERS[t]), crate::character::TEMPER[*w - 1].load(Ordering::Relaxed) == *k),
            };
            if active { format!("{name}: {}", tr("on")) } else { name.into() }
        }
        Row::Action(i) => match *i {
            0..=2 => format!("{}  \u{25b8}  ({})", tr(ROOT[*i]), m.cats[*i].len()),
            7 | 20 | 21 | 34 | 89 => format!("{}  \u{25b8}", tr(ROOT[*i])),
            50 => format!("{}: {}  \u{25b8}", tr(ROOT[50]), tr(HERE.lock().unwrap().bond)),
            65 | 79 => format!("{}: {}  \u{25b8}", tr(ROOT[*i]), tr(HERE.lock().unwrap().tempers[usize::from(*i == 79)])),
            25 => format!("{}: {}", tr(ROOT[25]), if crate::wanted::NEVER.load(std::sync::atomic::Ordering::Relaxed) { "on" } else { "off" }),
            26..=28 => {
                let f = [&crate::player::GOD, &crate::player::AMMO, &crate::player::STAMINA][*i - 26];
                format!("{}: {}", tr(ROOT[*i]), if f.load(std::sync::atomic::Ordering::Relaxed) { "on" } else { "off" })
            }
            t @ (105 | 106) => crate::toggles::level_label(t - 105),
            143 => crate::toggles::vignette_label(),
            200 => tr("Teleport to coordinates").into(),
            201 => tr("Name a saved position").into(),
            202 => tr("Spawn vehicle by model name").into(),
            204 => tr("Find named location").into(),
            205 => tr("Clean recording mode").into(),
            206 => tr("Reload menu theme").into(),
            207 => tr("Give weapon by name").into(),
            208 => tr("Save weapon set").into(),
            209 => tr("Load weapon set").into(),
            210 => tr("Scan nearby NPCs").into(),
            211 => tr("Command a nearby NPC").into(),
            212 => tr("Play a scenario animation").into(),
            213 => tr("Replay scenario animation").into(),
            214 => tr("Stop scenario animation").into(),
            215 => tr("Ghost Observer").into(),
            226..=228 => crate::body::training_label(*i - 226),
            229 => tr("Refill ammo only").into(),
            230 => tr("Take clothes off").into(),
            231 => tr("Put clothes back").into(),
            232 => tr("Turn high beam on").into(),
            233 => tr("Turn high beam off").into(),
            234 => tr("Modern dashboard (Mouse)").into(),
            237 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") {
                    "Estilo do painel"
                } else {
                    "Dashboard style"
                },
                crate::speedo::style_label(crate::speedo::style_idx())
            ),
            238 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") {
                    "Posição do velocímetro"
                } else {
                    "Speedometer position"
                },
                crate::speedo::pos_label(crate::speedo::pos_idx())
            ),
            240 => crate::kextras::super_jump_label(),
            241 => crate::kextras::run_speed_label(),
            242 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Morte em 1 tiro" } else { "One-Hit Kill" },
                if crate::kextras::ONE_HIT_KILL.load(Ordering::Relaxed) { "on" } else { "off" }
            ),
            243 => crate::kextras::impact_gun_label(),
            244 => if crate::lang::code().starts_with("pt") { "BuckMe: +$100.000 (gastável)".into() } else { "BuckMe: +$100,000 (spendable)".into() },
            245 => if crate::lang::code().starts_with("pt") { "BuckMe: +$1.000.000 (gastável)".into() } else { "BuckMe: +$1,000,000 (spendable)".into() },
            246 => crate::kextras::veh_jump_height_label(),
            247 => crate::kextras::veh_grip_label(),
            248 => crate::kextras::veh_brake_label(),
            249 => crate::kextras::veh_power_label(),
            250 => if crate::lang::code().starts_with("pt") { "Pulo no veículo (agora)".into() } else { "Vehicle Jump (now)".into() },
            251 => if crate::lang::code().starts_with("pt") { "Destravar veículo (sem chave)".into() } else { "Unlock vehicle (no key)".into() },
            252 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Sem chave automático" } else { "Auto No-Key" },
                if crate::kextras::NO_KEY_AUTO.load(Ordering::Relaxed) { "on" } else { "off" }
            ),
            253 => if crate::lang::code().starts_with("pt") { "Salvar veículo atual (1:1)".into() } else { "Save current vehicle (1:1)".into() },
            254 => crate::kextras::gravity_label(),
            255 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Observador Fantasma" } else { "Ghost Observer" },
                if crate::kextras::GHOST_OBSERVER.load(Ordering::Relaxed) { "on" } else { "off" }
            ),
            256 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Modo Gravação Limpa" } else { "Clean Recording Mode" },
                if crate::kextras::CLEAN_RECORDING.load(Ordering::Relaxed) { "on" } else { "off" }
            ),
            257 => if crate::lang::code().starts_with("pt") { "Revelar mapa inteiro (2 cliques)".into() } else { "Reveal entire map (2 clicks)".into() },
            258 => if crate::lang::code().starts_with("pt") { "Wear Their Look (copiar NPC próximo)".into() } else { "Wear Their Look (nearest NPC)".into() },
            259 => if crate::lang::code().starts_with("pt") { "Salvar meu visual atual (ponto de restauração)".into() } else { "Save my current look (restore point)".into() },
            260..=283 => {
                let idx = i - 260;
                let (is_tog, pt_n, en_n, _, _) = crate::sandbox::TOYS[idx];
                let nm = if crate::lang::code().starts_with("pt") { pt_n } else { en_n };
                if is_tog {
                    format!("{nm}: {}", if crate::sandbox::is_on(idx) { "on" } else { "off" })
                } else {
                    nm.into()
                }
            }
            285 => if crate::lang::code().starts_with("pt") { "Restaurar visual salvo (se bugar)".into() } else { "Restore saved look (if glitched)".into() },
            286 => if crate::lang::code().starts_with("pt") { "Tocar animação aleatória".into() } else { "Play random animation".into() },
            287 => if crate::lang::code().starts_with("pt") { "Parar animação".into() } else { "Stop animation".into() },
            288 => if crate::lang::code().starts_with("pt") { "Animal: pular".into() } else { "Animal: jump".into() },
            289 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Animal: voar" } else { "Animal: fly" },
                if crate::catalog_extra::ANIMAL_FLY.load(Ordering::Relaxed) { "on" } else { "off" }
            ),
            290 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Modo Spooner (Editor 3D)" } else { "Spooner Mode (3D Editor)" },
                if crate::spooner::is_active() { "on" } else { "off" }
            ),
            291 => if crate::lang::code().starts_with("pt") { "Spooner: selecionar alvo na mira".into() } else { "Spooner: select aimed entity".into() },
            292 => if crate::lang::code().starts_with("pt") { "Spooner: segurar / soltar (G)".into() } else { "Spooner: grab / release (G)".into() },
            293 => if crate::lang::code().starts_with("pt") { "Spooner: congelar / soltar (F)".into() } else { "Spooner: freeze / unfreeze (F)".into() },
            294 => if crate::lang::code().starts_with("pt") { "Spooner: apoiar no chão".into() } else { "Spooner: place on ground".into() },
            295 => if crate::lang::code().starts_with("pt") { "Spooner: anexar ao veículo/jogador".into() } else { "Spooner: attach to vehicle/player".into() },
            296 => if crate::lang::code().starts_with("pt") { "Spooner: desanexar".into() } else { "Spooner: detach entity".into() },
            297 => if crate::lang::code().starts_with("pt") { "Spooner: apagar selecionado (Del)".into() } else { "Spooner: delete selected (Del)".into() },
            298 => crate::kextras::explosion_type_label(),
            299 => crate::kextras::explosion_size_label(),
            300 => format!(
                "{}: {}",
                if crate::lang::code().starts_with("pt") { "Som da explosão" } else { "Explosion sound" },
                if crate::kextras::EXPLOSION_SOUND.load(Ordering::Relaxed) { "on" } else { "off" }
            ),
            301 => if crate::lang::code().starts_with("pt") { "Soltar arma atual".into() } else { "Drop current weapon".into() },
            302 => if crate::lang::code().starts_with("pt") { "Remover toda munição".into() } else { "Remove all ammo".into() },
            303 => tr("Save diving suit").into(),
            304 => tr("Wear diving suit").into(),
            305 => tr("Tactical outfit").into(),
            306 => tr("Take off diving suit").into(),
            307 => crate::spawn::bombora_label(),
            308 => tr("Inspect and export the Bombora").into(),
            309 => tr("Spawn a Bombora with the inspected setup").into(),
            235 => format!("{}: {}", tr("Left indicator"), if crate::car::IND_LEFT.load(Ordering::Relaxed) { "on" } else { "off" }),
            236 => format!("{}: {}", tr("Right indicator"), if crate::car::IND_RIGHT.load(Ordering::Relaxed) { "on" } else { "off" }),
            216 => tr("Credits").into(),
            217..=222 => tr(crate::people::BUILTIN_KITS[i - 217].0).into(),
            223 => tr("Apply loadout by name").into(),
            224 => tr("Save current kit (with attachments)").into(),
            225 => tr("Equip custom kit").into(),
            203 => format!("{}: {}", tr("Speedometer unit"), speed_unit(false).0),
            k @ TOGGLE.. => format!("{}: {}", tr(crate::toggles::NAMES[k - TOGGLE]), if crate::toggles::is_on(k - TOGGLE) { "on" } else { "off" }),
            40 => if HERE.lock().unwrap().locked { tr("Unlock car") } else { tr("Lock car") }.into(),
            41 => format!("{}: {}", tr(ROOT[41]), tr(crate::toggles::WEATHERS[crate::toggles::WEATHER.load(Ordering::Relaxed) as usize % crate::toggles::WEATHERS.len()].0)),
            43 => crate::toggles::fly_label(),
            31 => format!("{}: {}", tr(ROOT[31]), time_label()),
            12 => format!("{}: {}", tr(ROOT[12]), tr(DIRTS.get(DIRT.load(Ordering::Relaxed).wrapping_sub(1)).map_or("game", |d| d.0))),
            90 => tr("Put your clothes back on").into(),
            83 => crate::jiggle::label(0),
            84 => crate::jiggle::label(1),
            94..=96 => crate::body::label(*i - 94),
            92 => format!("{}: {}", tr(ROOT[92]), key_name(KEY_OPEN.load(Ordering::Relaxed))),
            93 => format!("{}: {}", tr(ROOT[93]), key_name(KEY_ACT.load(Ordering::Relaxed))),
            99 => format!("{}: {}", tr(ROOT[99]), crate::hotkey::pad_label(crate::hotkey::pad_choice())),
            85 => match crate::wallet::BALANCES.lock().unwrap().as_str() {
                "" => format!("{}: {}", tr(ROOT[85]), tr("reading...")),
                b => format!("{}: {b}", tr(ROOT[85])),
            },
            68 => crate::car::lights_label(),
            72 => format!("{}: {}", tr(ROOT[72]), if crate::car::AUTOPILOT.load(Ordering::Relaxed) { "on" } else { "off" }),
            70 => format!("{}: {}", tr(ROOT[70]), if crate::car::HAZARDS.load(Ordering::Relaxed) { "on" } else { "off" }),
            52 => match HERE.lock().unwrap().crime {
                0 => format!("{}: {}", tr(ROOT[52]), tr("none")),
                n => format!("{}: {n} / 6", tr(ROOT[52])),
            },
            64 => format!("{}: {}", tr(ROOT[64]), QUICK_PICKS.get(QUICK.load(Ordering::Relaxed).wrapping_sub(1)).map_or(tr("none"), |q| q.0)),
            45 => format!("{}: {}  \u{25b8}  ({})", tr(ROOT[45]), crate::people::model_name(), m.cats[3].len()),
            46 => crate::people::count_label(),
            54 => crate::people::near_label(),
            47 => crate::people::squad_label(),
            66 => crate::people::guard_count_label(),
            55 => crate::esp::label(),
            60 => tr(ROOT[60]).into(),
            61 => format!("{}: {}", tr(ROOT[61]), if crate::outfit::guards_bare() { "on" } else { "off" }),
            56 => crate::esp::range_label(),
            42 => format!("{}: {}", tr("Menu"), tr(CORNERS[CORNER.load(Ordering::Relaxed) % 4])),
            98 => format!("{}: {}", tr(ROOT[98]), crate::lang::name()),
            9 if !HERE.lock().unwrap().waypoint => format!("{} {}", tr(ROOT[9]), tr("(none set)")),
            32 if TRACKED.load(Ordering::Relaxed) => format!("{}  \u{25cf}  {}", tr(ROOT[32]), tr("advanced tracker in this car")),
            _ => tr(ROOT[*i]).to_string(),
        },
    }
}

fn owned_cars(g: &Game) -> Vec<(u64, String)> {
    let Ok(ped) = crate::game::player_ped(g) else { return Vec::new() };
    let all = crate::garage::items(g, ped);
    let text = |f: &str| crate::props::data_text(f).unwrap_or_default();
    let models: std::collections::HashMap<u32, String> =
        text("vehicle-names.txt").lines().map(|n| (crate::garage::joaat(&format!("vehiclespec_{n}_base_spec_item")), n.to_string())).collect();
    let places: std::collections::HashMap<u32, String> =
        text("property-names.tsv").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).filter_map(|(h, n)| Some((u32::from_str_radix(h, 16).ok()?, n.to_string()))).collect();
    let garages = crate::garage::garages(&all);
    crate::garage::cars(&all)
        .into_iter()
        .map(|c| {
            let model = models.get(&c.hash).cloned().unwrap_or_else(|| format!("{:08x}", c.hash));
            let place = garages.iter().find(|gr| gr.item == c.parent).map_or_else(|| tr("active car").to_string(), |gr| places.get(&gr.property).cloned().unwrap_or_else(|| format!("{} {:08x}", tr("garage"), gr.property)));
            (c.ptr, format!("{model}  @ {place}"))
        })
        .collect()
}

fn me(g: &Game) -> Option<(u64, [f32; 3], [f32; 2])> {
    let ped = player_ped(g).ok()?;
    let (p, rot) = (world_position(ped)?, read::<[[f32; 4]; 3]>(ped + 0x40)?);
    Some((ped, p, [rot[1][0], rot[1][1]]))
}

pub(crate) fn spawn_unique(g: &Game, name: &str, hash: u64, size: f32, set: &str, item: u32, preset: bool) -> String {
    let r = spawn_entry(g, Kind::Vehicle, name, hash, size);
    if preset {
        let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
        let n = if v != 0 { crate::spawn::apply_vehicle_preset(g, v, item) } else { 0 };
        return if n > 0 { format!("{r}, {set}") } else { format!("{r} ({set} {})", tr("not applied")) };
    }
    let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
    if v != 0 && crate::spawn::install_item(g, v, item) { format!("{r}, {set}") } else { format!("{r} ({set} {})", tr("not installed")) }
}

/// Menu entry that spawns the Bombora with the diving kit saved in `bombora-kit-mergulho.json`.
const BOMBORA_KIT: &str = "Bombora Kit Mergulho";

pub(crate) fn spawn_entry(g: &Game, kind: Kind, name: &str, hash: u64, size: f32) -> String {
    if kind == Kind::Vehicle && let Some(spec) = crate::spawn::diving_boat_spec(name, hash) {
        let r = spawn_entry(g, kind, spec.model, hash, size);
        let v = crate::spawn::LAST_VEHICLE.load(Ordering::Relaxed);
        if v != 0 {
            let ok = crate::spawn::equip_diving_boat(g, v, spec);
            if ok {
                return format!("{r} (Scuba)");
            }
        }
        return r;
    }
    if name == BOMBORA_KIT && hash == crate::spawn::BOMBORA {
        let items = crate::spawn::bombora_kit();
        if items.is_empty() {
            return tr("bombora-kit-mergulho.json not found").into();
        }
        let r = spawn_entry(g, kind, "Bombora", hash, size);
        let v = crate::spawn::LAST_VEHICLE.load(Ordering::Relaxed);
        if v != 0 {
            crate::spawn::install_items(g, v, &items);
        }
        return r;
    }
    let Some((_, p, f)) = me(g) else { return tr("no player").into() };
    let Some(model) = crate::spawn::model_by_hash(g, hash) else { return tr("{name}: not in this build").replacen("{name}", name, 1) };
    let ahead = match kind {
        Kind::Prop => 1.5 + size / 2.0,
        Kind::Building => 6.0 + size / 2.0,
        Kind::Vehicle | Kind::Person => 2.5 + size / 2.0,
    };
    let centre = [p[0] + f[0] * ahead, p[1] + f[1] * ahead];
    if kind == Kind::Vehicle {
        let bottom = crate::spawn::model_info(g, model).and_then(|mi| crate::mem::read::<f32>(mi + 0x38)).unwrap_or(-0.5);
        let at = [centre[0], centre[1], p[2] - 1.0 - bottom + 0.05];
        let dir = [-f[1], f[0]];
        if let Some(v) = crate::spawn::spawn_vehicle_real(g, model, at, dir) {
            crate::nap(std::time::Duration::from_millis(1500));
            crate::spawn::vehicle_to_world(g, v, at, dir);
            return tr("spawned {name} (drivable)").replacen("{name}", name, 1);
        }
    }
    let dir = if kind == Kind::Vehicle { [-f[1], f[0]] } else { [-f[0], -f[1]] };
    match crate::spawn::spawn_centered(g, model, centre, p[2] - 1.0, dir) {
        Some(o) => {
            crate::props::remember(o);
            if kind == Kind::Vehicle { tr("spawned {name} (static: the real spawn failed)").replacen("{name}", name, 1) } else { tr("spawned {name}").replacen("{name}", name, 1) }
        }
        None => tr("{name}: spawn failed (see log)").replacen("{name}", name, 1),
    }
}

fn bring_nearest_vehicle(g: &Game, ped: u64, p: [f32; 3], f: [f32; 2]) -> String {
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    let pool = ptr(g.base + g.build.offsets.entity_pools + 2 * 8);
    let (storage, elem, n, flags, occ) = (ptr(pool), u64::from(read::<u32>(pool + 8).unwrap_or(0)), read::<u32>(pool + 0xc).unwrap_or(0), ptr(pool + 0x28), read::<u32>(pool + 0x30).unwrap_or(0));
    let mut best: Option<(f32, u64)> = None;
    for i in 0..u64::from(n) {
        if read::<u32>(flags + i * 4).unwrap_or(0) & occ != occ { continue }
        let v = storage + i * elem;
        let Some(q) = world_position(v) else { continue };
        let d = (q[0] - p[0]).hypot(q[1] - p[1]);
        if (3.0..400.0).contains(&d) && best.is_none_or(|b| d < b.0) { best = Some((d, v)) }
    }
    let Some((d, v)) = best else { return tr("no vehicle within 400 m").into() };
    let name = read::<u64>(ptr(v + 0x20) + 0x60).unwrap_or(0);
    let to = [p[0] + f[0] * 4.0, p[1] + f[1] * 4.0, p[2] + 0.3];
    let ok = crate::spawn::teleport(g, v, to);
    let _ = ped;
    log!("menu: brought vehicle {v:#x} (model {name:016x}) from {d:.0} m: {ok}");
    if ok { tr("brought a vehicle from {d} m (F to enter)").replacen("{d}", &format!("{d:.0}"), 1) } else { tr("teleport failed").into() }
}

pub(crate) fn run_action(g: &Game, i: usize) -> String {
    match i {
        98 => return crate::lang::step(true),
        42 => {
            let c = (CORNER.load(Ordering::Relaxed) + 1) % 4;
            CORNER.store(c, Ordering::Relaxed);
            return format!("{}: {}", tr("Menu"), tr(CORNERS[c]));
        }
        43 => return crate::toggles::cycle_fly(),
        46 => return crate::people::cycle_count(),
        55 => return crate::esp::cycle(),
        56 => return crate::esp::cycle_range(),
        64 => return quick_pick(true),
        66 => return crate::people::cycle_guard_count(),
        92 => return format!("{}: {}", tr("open the menu"), key_name(next_key(&KEY_OPEN, &KEY_ACT))),
        93 => return format!("{}: {}", tr("act on a prompt"), key_name(next_key(&KEY_ACT, &KEY_OPEN))),
        99 => return format!("{}: {}", tr(ROOT[99]), crate::hotkey::step_pad(true)),
        t @ (105 | 106) => return crate::toggles::cycle_level(t - 105),
        143 => return crate::toggles::step_vignette(true),
        234 => {
            crate::dashboard::MODERN_UI.store(true, Ordering::Relaxed);
            crate::dashboard::on_open();
            return tr("Modern dashboard (Mouse)").into();
        }
        237 => return crate::speedo::step_style(true),
        238 => return crate::speedo::step_pos(true),
        240 => return crate::kextras::step_super_jump(true),
        241 => return crate::kextras::step_run_speed(true),
        242 => return crate::kextras::toggle_one_hit(),
        243 => return crate::kextras::step_impact_gun(true),
        244 => return crate::kextras::deposit_buckme(g, 100_000),
        245 => return crate::kextras::deposit_buckme(g, 1_000_000),
        246 => return crate::kextras::step_veh_jump_height(true),
        247 => return crate::kextras::step_veh_grip(true),
        248 => return crate::kextras::step_veh_brake(true),
        249 => return crate::kextras::step_veh_power(true),
        250 => return crate::kextras::vehicle_jump(),
        251 => return crate::kextras::unlock_nearest_vehicle(),
        252 => return crate::kextras::toggle_no_key(),
        253 => return crate::kextras::save_current_vehicle(g),
        254 => return crate::kextras::step_gravity(true),
        255 => return crate::kextras::toggle_ghost_observer(),
        256 => return crate::kextras::toggle_clean_recording(),
        257 => return crate::kextras::reveal_map(),
        258 => return crate::catalog_extra::wear_nearest_npc_look(g),
        259 => return crate::catalog_extra::save_failsafe_point(g),
        260..=283 => return crate::sandbox::trigger_or_toggle(g, i - 260),
        285 => return crate::catalog_extra::restore_character_failsafe(g),
        286 => return crate::catalog_extra::play_random_animation(g),
        287 => return crate::catalog_extra::stop_animation(),
        288 => return crate::catalog_extra::animal_jump(),
        289 => return crate::catalog_extra::toggle_animal_fly(),
        290 => return crate::spooner::toggle_mode(),
        291 => return crate::spooner::select_aimed(),
        292 => return crate::spooner::toggle_hold(),
        293 => return crate::spooner::toggle_freeze_selected(),
        294 => return crate::spooner::ground_selected(g),
        295 => return crate::spooner::attach_selected_to_vehicle(),
        296 => return crate::spooner::detach_selected(),
        297 => return crate::spooner::delete_selected(),
        298 => return crate::kextras::step_explosion_type(true),
        299 => return crate::kextras::step_explosion_size(true),
        300 => return crate::kextras::toggle_explosion_sound(),
        301 => return crate::people::drop_current_weapon(),
        302 => return crate::people::remove_all_ammo(),
        303 => return crate::outfit::save_diving_suit(g),
        304 => return crate::outfit::wear_diving_suit(g),
        305 => return crate::outfit::wear_tactical(g),
        306 => return crate::outfit::take_off_diving_suit(g),
        307 => return crate::spawn::bombora_step(g, true),
        308 => return crate::spawn::bombora_inspect(g),
        309 => {
            let items = crate::spawn::bombora_replica();
            if items.is_empty() {
                return tr("inspect a Bombora first").into();
            }
            let r = spawn_entry(g, Kind::Vehicle, "Bombora", crate::spawn::BOMBORA, 5.0);
            let v = crate::spawn::LAST_VEHICLE.load(Ordering::Relaxed);
            if v != 0 {
                crate::spawn::install_items(g, v, &items);
            }
            return r;
        }
        _ => {}
    }
    let Some((ped, p, f)) = me(g) else { return tr("no player").into() };
    match i {
        226..=228 => crate::body::training_adjust(i - 226, 1),
        229 => crate::people::refill_ammo_only(g),
        230 => crate::people::change_nearby_clothes(g, true),
        231 => crate::people::change_nearby_clothes(g, false),
        232 => crate::car::high_beam(true),
        233 => crate::car::high_beam(false),
        235 => crate::car::turn_left(),
        236 => crate::car::turn_right(),
        t if t == TOGGLE + crate::toggles::JETPACK && !crate::toggles::is_on(crate::toggles::JETPACK) && crate::toggles::in_vehicle() => tr("get out of the car first").into(),
        k if k >= TOGGLE && (k - TOGGLE) < crate::toggles::NAMES.len() => format!("{} {}", tr(crate::toggles::NAMES[k - TOGGLE]), if crate::toggles::toggle(k - TOGGLE) { tr("on") } else { tr("off") }),
        40 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(v) => {
                let base = g.base;
                let r = crate::scriptthread::call(move || {
                    use crate::scriptthread::native;
                    let h = crate::scriptthread::handle_of(base, v);
                    let locked = native(0xB0DB_962C_3798_02EB, &h).is_some_and(|r| r[0] as u32 > 1);
                    native(0xF8A2_AA26_6908_7595, &[h[0], h[1], if locked { 1 } else { 2 }]);
                    native(0xB0DB_962C_3798_02EB, &h).map(|r| r[0] as u32)
                })
                .flatten();
                match r {
                    Some(s) => {
                        HERE.lock().unwrap().locked = s > 1;
                        if s > 1 { format!("{} ({s})", tr("car locked")) } else { format!("{} ({s})", tr("car unlocked")) }
                    }
                    None => tr("could not lock").into(),
                }
            }
            None => tr("get in or next to a car first").into(),
        },
        41 => crate::toggles::next_weather(),
        83 => crate::jiggle::cycle(g, 0),
        84 => crate::jiggle::cycle(g, 1),
        94..=96 => crate::body::step(i - 94, true),
        97 => crate::body::apply(g),
        85 => {
            crate::wallet::refresh(g);
            crate::wallet::BALANCES.lock().unwrap().clone()
        }
        86 => {
            static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
            if !ARMED.lock().unwrap().take().is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
                *ARMED.lock().unwrap() = Some(std::time::Instant::now());
                return tr("Press again to empty the bank (the money is gone for good)").into();
            }
            crate::wallet::empty_bank(g)
        }
        87 => crate::wanted::max_out(g, ped),
        88 => crate::people::copy_nearest(g),
        91 => {
            static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
            if !ARMED.lock().unwrap().take().is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3)) {
                *ARMED.lock().unwrap() = Some(std::time::Instant::now());
                return tr("Press again to unload Tekila Trainer (back after a game restart)").into();
            }
            request_unload()
        }
        89 => (0..crate::people::SAVED_COUNT).map(crate::people::saved_label).collect::<Vec<_>>().join(" | "),
        67 => crate::car::engine(),
        68 => crate::car::lights(),
        69 => crate::car::doors(),
        70 => crate::car::hazards(),
        71 => crate::car::bring_mine(g),
        72 => crate::car::autopilot(g),
        73 => crate::world::kill_near(g),
        74 => crate::world::nuke(g),
        75 => crate::world::clear_area(g),
        76 => crate::swap::switch_lead(),
        77 => crate::swap::play_nearest(g),
        78 => crate::swap::back_to_me(),
        81 => crate::swap::play_as(g, QUICK_PICKS[1].1, "Vicki"),
        82 => crate::swap::play_as(g, QUICK_PICKS[0].1, "Mandy"),
        44 => crate::people::spawn(g),
        63 => crate::people::spawn_enemies(g),
        57 => crate::outfit::next_outfit(g),
        58 => crate::outfit::remove_piece(g),
        59 => crate::outfit::put_back(g),
        60 if crate::outfit::active() => tr("Your outfit is already removed").into(),
        60 => crate::outfit::toggle(g),
        61 => crate::outfit::toggle_guards(g),
        47 => crate::people::bodyguards(g),
        48 => crate::people::dismiss(g),
        49 => crate::people::give_weapons(g),
        51 => crate::character::armour(g),
        52 => {
            let s = crate::wanted::next_crime_tier();
            HERE.lock().unwrap().crime = crate::wanted::CRIME_LOCK.load(Ordering::Relaxed);
            s
        }
        53 => match crate::spawn::route_end(&crate::spawn::MISSION_GPS_SLOTS) {
            Some([x, y, _]) => teleport_xy(g, ped, x, y, tr("the mission objective")),
            None => tr("no mission route on the GPS").into(),
        },
        54 => crate::people::act_on_nearby(g),
        62 => crate::mission::skip(),
        3 => bring_nearest_vehicle(g, ped, p, f),
        23 => crate::wanted::clear_all(),
        24 => {
            let n = crate::wanted::level(g, ped).unwrap_or(0) + 1;
            if !crate::wanted::set_level(g, ped, n) {
                return tr("could not set the wanted level").into();
            }
            crate::nap(std::time::Duration::from_millis(500));
            match crate::wanted::level(g, ped).unwrap_or(0) {
                0 => tr("wanted level stays 0 (never wanted or police ignore me is on)").into(),
                now => format!("{} {now}", tr("wanted level")),
            }
        }
        25 => {
            let on = !crate::wanted::NEVER.load(std::sync::atomic::Ordering::Relaxed);
            crate::wanted::set_never(g, ped, on);
            format!("{} {}", tr("never wanted"), if on { tr("on") } else { tr("off") })
        }
        26..=28 => {
            let f = [&crate::player::GOD, &crate::player::AMMO, &crate::player::STAMINA][i - 26];
            let on = !f.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
            match i {
                26 => crate::player::set_god(g, ped, on),
                27 => crate::player::set_ammo(g, ped, on),
                _ => crate::player::set_stamina(g, ped, on),
            }
            format!("{} {}", tr(ROOT[i]), if on { tr("on") } else { tr("off") })
        }
        29 => if crate::player::heal(g, ped) { tr("healed").into() } else { tr("could not heal").into() },
        30 => {
            if crate::player::fix_current_vehicle()
                || crate::spawn::nearest_vehicle(g, 5.0).is_some_and(|v| crate::player::fix_car(g, v))
            {
                tr("car repaired").into()
            } else {
                tr("get in or next to a car first").into()
            }
        }
        31 => time_of_day(g, true),
        32 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(v) => match crate::spawn::clear_slot(g, v, crate::spawn::TRACKER_SLOT) {
                0 => tr("this car has no tracker").into(),
                _ => tr("tracker removed").into(),
            },
            None => tr("get in or next to a car first").into(),
        },
        22 => match crate::spawn::nearest_vehicle(g, 3.0) {
            Some(veh) => crate::garage::make_active(g, ped, veh).unwrap_or_else(|e| format!("{}: {e}", tr("not made yours"))),
            None => tr("get in a car first").into(),
        },
        4 => {
            crate::props::remove_last();
            tr("removed last spawn").into()
        }
        5 | 6 => {
            let (e, car) = carried(g, ped);
            let p = if car { crate::game::world_position(e).unwrap_or(p) } else { p };
            let to = if i == 5 { [p[0] + f[0] * 50.0, p[1] + f[1] * 50.0, p[2]] } else { [p[0], p[1], p[2] + 20.0] };
            if !crate::positions::teleport(g, e, to) {
                return tr("teleport failed").into();
            }
            if car && i == 5 {
                crate::scriptthread::entity_cmd(g.base, e, crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY, &[0, 0, 0]);
            }
            format!("{}{}", tr(ROOT[i]), if car { tr(", with your car") } else { "" })
        }
        80 => {
            static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
            let armed = ARMED.lock().unwrap().take().is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(3));
            if !armed {
                *ARMED.lock().unwrap() = Some(std::time::Instant::now());
                return tr("Press again to reset everything").into();
            }
            crate::kextras::reset_all();
            crate::sandbox::reset_all();
            crate::spooner::reset_all();
            crate::settings::reset_all(g)
        }
        7 => (0..crate::positions::COUNT).map(crate::positions::label).collect::<Vec<_>>().join(" | "),
        8 => crate::positions::undo(g, ped),
        9 => teleport_waypoint(g, ped),
        10 => match crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed) {
            0 => tr("no vehicle spawned yet").into(),
            v if crate::spawn::seat_driver(g, ped, v) => tr("in the driver's seat").into(),
            _ => tr("could not seat the player").into(),
        },
        11 => tr("removed {n} spawned vehicles").replacen("{n}", &crate::spawn::delete_spawned_vehicles(g).to_string(), 1),
        12 => dirt_colour(g, true),
        13 => {
            let n = crate::wallet::fill_amount();
            if crate::spawn::give_cash(g, ped, n) { tr("wallet: +${n}").replacen("{n}", &n.to_string(), 1) } else { tr("the wallet is already full").into() }
        }
        90 if !crate::outfit::active() => tr("you are dressed").into(),
        90 => crate::outfit::toggle(g),
        36..=39 => {
            if !crate::toggles::in_vehicle() {
                return tr("get in a car first").into();
            }
            let before = if i == 38 { crate::toggles::fuel() } else { None };
            crate::toggles::once([crate::toggles::FLIP, crate::toggles::BOOST, crate::toggles::REFUEL, crate::toggles::FILTHY][i - 36]);
            if let Some(before) = before {
                crate::nap(std::time::Duration::from_millis(300));
                return crate::toggles::fuel().map_or_else(|| tr("tank full").to_string(), |f| format!("{} {} -> {f}", tr("tank"), before.split(" /").next().unwrap_or("")));
            }
            [tr("flipped"), tr("boost!"), tr("tank full"), tr("as filthy as it gets")][i - 36].to_string()
        }
        35 => match crate::wallet::fill_bank(g, ped) {
            Ok((a, b)) if b > a => tr("bank ${a} -> ${b}").replacen("{a}", &a.to_string(), 1).replacen("{b}", &b.to_string(), 1),
            Ok((a, _)) => tr("the bank is full (${a})").replacen("{a}", &a.to_string(), 1),
            Err(e) => e,
        },
        14 => {
            let v = crate::spawn::nearest_vehicle(g, 3.0).unwrap_or_else(|| crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed));
            if v == 0 {
                return tr("no vehicle").into();
            }
            crate::spawn::set_paint(g, v, None).map_or(tr("could not paint").into(), |h| format!("{} {h:#x}", tr("paint")))
        }
        15 => {
            let v = crate::spawn::nearest_vehicle(g, 3.0).unwrap_or_else(|| crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed));
            if v == 0 {
                return tr("no vehicle").into();
            }
            crate::spawn::set_finish(g, v, None).map_or(tr("could not change finish").into(), |h| format!("{} {h:#x}", tr("finish")))
        }
        16 => {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            let Some(hash) = crate::mem::read::<u64>(v + 0x20).and_then(|mi| crate::mem::read::<u64>(mi + 0x60)).filter(|_| v != 0) else { return tr("no vehicle spawned yet").into() };
            let presets = crate::spawn::presets_of(g, hash);
            if presets.is_empty() {
                return tr("this model has no variation presets").into();
            }
            let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % presets.len();
            crate::spawn::PRESET.store(presets[i], std::sync::atomic::Ordering::Relaxed);
            crate::spawn::delete_one(g, v);
            format!("{} {}/{} ({:#x}): {}", tr("variant"), i + 1, presets.len(), presets[i], spawn_entry(g, Kind::Vehicle, tr("variant"), hash, 5.0))
        }
        17 => {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            let Some(hash) = crate::mem::read::<u64>(v + 0x20).and_then(|mi| crate::mem::read::<u64>(mi + 0x60)).filter(|_| v != 0) else { return tr("no vehicle spawned yet").into() };
            let parts = crate::spawn::parts_of(g, hash);
            if parts.is_empty() {
                return tr("this model has no part presets").into();
            }
            let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % parts.len();
            let whole = crate::spawn::LAST_PRESET.load(std::sync::atomic::Ordering::Relaxed);
            crate::spawn::PRESET.store(whole, std::sync::atomic::Ordering::Relaxed);
            crate::spawn::HOLDER_SET.lock().unwrap().push((2, 0xffff_ffff_0000_0000 | u64::from(parts[i])));
            crate::spawn::delete_one(g, v);
            format!("{} {}/{} ({:#x}): {}", tr("upgrade"), i + 1, parts.len(), parts[i], spawn_entry(g, Kind::Vehicle, tr("upgrade"), hash, 5.0))
        }
        18 => {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            let Some(hash) = crate::mem::read::<u64>(v + 0x20).and_then(|mi| crate::mem::read::<u64>(mi + 0x60)).filter(|_| v != 0) else { return tr("no vehicle spawned yet").into() };
            let list = crate::spawn::unique_variants(g, hash);
            if list.is_empty() {
                return tr("no unique variants listed for this model").into();
            }
            let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % list.len();
            let (name, item, preset) = &list[i];
            crate::spawn::delete_one(g, v);
            let r = spawn_entry(g, Kind::Vehicle, tr("variant"), hash, 5.0);
            let v = crate::spawn::LAST_VEHICLE.load(std::sync::atomic::Ordering::Relaxed);
            let ok = if *preset { crate::spawn::apply_vehicle_preset(g, v, *item) > 0 } else { crate::spawn::install_item(g, v, *item) };
            if ok { format!("{name} ({}/{}): {r}", i + 1, list.len()) } else { format!("{name}: {}", tr("could not install")) }
        }
        19 | 33 => match crate::spawn::nearest_vehicle(g, 6.0) {
            Some(v) => crate::spawn::randomize(g, v, i == 33),
            None => tr("no vehicle within 6 m").into(),
        },
        _ => String::new(),
    }
}

fn step1(v: usize, n: usize, fwd: bool) -> usize {
    if fwd { v % n + 1 } else if v <= 1 { n } else { v - 1 }
}

// Time of day, hour by hour: TIME 0 = not set yet (the game's), k = hour k - 1.
const HOURS: usize = 24;
static TIME: AtomicUsize = AtomicUsize::new(0);

fn time_label() -> String {
    match TIME.load(Ordering::Relaxed) {
        0 => tr("game").to_string(),
        k => format!("{:02}:00", k - 1),
    }
}

fn time_of_day(g: &Game, fwd: bool) -> String {
    let k = match TIME.load(Ordering::Relaxed) {
        // The first press starts from noon (forward) or midnight (back).
        0 => if fwd { 13 } else { 1 },
        v => step1(v, HOURS, fwd),
    };
    TIME.store(k, Ordering::Relaxed);
    let h = (k - 1) as i32;
    crate::player::set_time(g, h);
    format!("{}: {h:02}:00", tr("time"))
}

const DIRTS: [(&str, [f32; 3]); 6] = [("red", [0.8, 0.02, 0.02]), ("blue", [0.02, 0.1, 0.8]), ("green", [0.05, 0.6, 0.08]), ("gold", [0.8, 0.55, 0.1]), ("white", [0.9, 0.9, 0.9]), ("black", [0.02, 0.02, 0.02])];
static DIRT: AtomicUsize = AtomicUsize::new(0);

fn dirt_colour(g: &Game, fwd: bool) -> String {
    let v = crate::spawn::LAST_VEHICLE.load(Ordering::Relaxed);
    if v == 0 {
        return tr("no vehicle spawned yet").into();
    }
    let k = step1(DIRT.load(Ordering::Relaxed), DIRTS.len(), fwd);
    DIRT.store(k, Ordering::Relaxed);
    let (name, rgb) = DIRTS[k - 1];
    if crate::spawn::set_dirt_colour(g, v, rgb) { format!("{} {name}", tr("dirt colour")) } else { tr("could not recolour").into() }
}

fn quick_pick(fwd: bool) -> String {
    let k = step1(QUICK.load(Ordering::Relaxed), QUICK_PICKS.len(), fwd);
    QUICK.store(k, Ordering::Relaxed);
    let (name, key) = QUICK_PICKS[k - 1];
    crate::people::choose(key, name)
}

fn slider(i: usize) -> Option<(Option<usize>, usize)> {
    use crate::{esp, jiggle, people, toggles};
    let at = |v: usize, n: usize| Some((Some(v % n), n));
    let at1 = |v: usize, n: usize| Some((v.checked_sub(1), n));
    match i {
        43 => at(toggles::FLY_SPEED.load(Ordering::Relaxed) as usize, toggles::FLY.len()),
        t @ (105 | 106) => at(toggles::LEVEL[t - 105].load(Ordering::Relaxed) as usize, toggles::LEVELS.len()),
        143 => at(toggles::VIGNETTE.load(Ordering::Relaxed) as usize, toggles::VIGNETTES.len()),
        41 => at(toggles::WEATHER.load(Ordering::Relaxed) as usize, toggles::WEATHERS.len()),
        55 => at(esp::MODE.load(Ordering::Relaxed), esp::MODES.len()),
        56 => at(esp::RANGE.load(Ordering::Relaxed), 4),
        46 => at(people::COUNT.load(Ordering::Relaxed), people::COUNTS.len()),
        66 => at(people::GUARD_COUNT.load(Ordering::Relaxed), people::GUARD_SIZES.len()),
        83 | 84 => at(jiggle::LEVEL[i - 83].load(Ordering::Relaxed), jiggle::LEVELS[i - 83]),
        94..=96 => Some(crate::body::slider(i - 94)),
        226..=228 => Some(crate::body::training_slider(i - 226)),
        237 => at(crate::speedo::style_idx(), crate::speedo::STYLE_COUNT),
        238 => at(crate::speedo::pos_idx(), crate::speedo::POS_COUNT),
        240 => at(crate::kextras::SUPER_JUMP_IDX.load(Ordering::Relaxed), 5),
        241 => at(crate::kextras::RUN_SPEED_IDX.load(Ordering::Relaxed), 6),
        243 => at(crate::kextras::IMPACT_GUN_IDX.load(Ordering::Relaxed), 6),
        246 => at(crate::kextras::VEH_JUMP_IDX.load(Ordering::Relaxed), 4),
        247 => at(crate::kextras::VEH_GRIP_IDX.load(Ordering::Relaxed), 6),
        307 => at1(crate::spawn::BOMBORA_IDX.load(Ordering::Relaxed), crate::spawn::BOMBORA_N.load(Ordering::Relaxed)),
        248 => at(crate::kextras::VEH_BRAKE_IDX.load(Ordering::Relaxed), 6),
        249 => at(crate::kextras::VEH_POWER_IDX.load(Ordering::Relaxed), 5),
        254 => at(crate::kextras::WORLD_GRAVITY_IDX.load(Ordering::Relaxed), 4),
        298 => at(crate::kextras::EXPLOSION_TYPE.load(Ordering::Relaxed), 81),
        299 => at(crate::kextras::EXPLOSION_SIZE_IDX.load(Ordering::Relaxed), 5),
        42 => at(CORNER.load(Ordering::Relaxed), CORNERS.len()),
        98 => Some((Some(crate::lang::slider().0), crate::lang::slider().1)),
        99 => at(crate::hotkey::pad_choice(), crate::hotkey::PAD_CHOICES.len()),
        52 => at(HERE.lock().unwrap().crime, 7),
        31 => at1(TIME.load(Ordering::Relaxed), HOURS),
        12 => at1(DIRT.load(Ordering::Relaxed), DIRTS.len()),
        64 => at1(QUICK.load(Ordering::Relaxed), QUICK_PICKS.len()),
        50 | 65 | 79 => at1(DASH_PICK[dash_pick_slot(i)].load(Ordering::Relaxed), 4),
        _ => None,
    }
}

/// Modern panel: last status picked per row (0 = none yet) for relationship, Jason and Lucia profiles.
static DASH_PICK: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

fn dash_pick_slot(id: usize) -> usize {
    match id { 50 => 0, 65 => 1, _ => 2 }
}

/// `+`/`-` on those rows cycles the four statuses and applies each one once, like the list in the compact menu.
fn dash_pick_step(id: usize, forward: bool) -> String {
    let slot = &DASH_PICK[dash_pick_slot(id)];
    let cur = slot.load(Ordering::Relaxed);
    let k = if forward { cur % 4 + 1 } else if cur <= 1 { 4 } else { cur - 1 };
    slot.store(k, Ordering::Relaxed);
    if id == 50 { crate::character::pick_bond(k) } else { crate::character::pick_temper_for(usize::from(id == 79), k) }
}

fn slide_back(g: &Game, i: usize) -> String {
    use crate::{esp, jiggle, people, toggles};
    match i {
        43 => toggles::prev_fly(),
        t @ (105 | 106) => toggles::prev_level(t - 105),
        143 => toggles::step_vignette(false),
        41 => toggles::prev_weather(),
        55 => esp::prev(),
        56 => esp::prev_range(),
        46 => people::prev_count(),
        66 => people::prev_guard_count(),
        83 | 84 => jiggle::prev(g, i - 83),
        94..=96 => crate::body::step(i - 94, false),
        226..=228 => crate::body::training_adjust(i - 226, -1),
        237 => crate::speedo::step_style(false),
        238 => crate::speedo::step_pos(false),
        240 => crate::kextras::step_super_jump(false),
        241 => crate::kextras::step_run_speed(false),
        243 => crate::kextras::step_impact_gun(false),
        246 => crate::kextras::step_veh_jump_height(false),
        247 => crate::kextras::step_veh_grip(false),
        307 => crate::spawn::bombora_step(g, false),
        248 => crate::kextras::step_veh_brake(false),
        249 => crate::kextras::step_veh_power(false),
        254 => crate::kextras::step_gravity(false),
        298 => crate::kextras::step_explosion_type(false),
        299 => crate::kextras::step_explosion_size(false),
        42 => {
            let c = (CORNER.load(Ordering::Relaxed) + CORNERS.len() - 1) % CORNERS.len();
            CORNER.store(c, Ordering::Relaxed);
            format!("{}: {}", tr("Menu"), tr(CORNERS[c]))
        }
        98 => crate::lang::step(false),
        99 => format!("{}: {}", tr(ROOT[99]), crate::hotkey::step_pad(false)),
        52 => {
            let s = crate::wanted::prev_crime_tier();
            HERE.lock().unwrap().crime = crate::wanted::CRIME_LOCK.load(Ordering::Relaxed);
            s
        }
        31 => time_of_day(g, false),
        12 => dirt_colour(g, false),
        64 => quick_pick(false),
        _ => String::new(),
    }
}

fn teleport_named(g: &Game, input: &str) -> String {
    let Some(catalog) = crate::props::data_text("locations.txt") else {
        return tr("Place locations.txt in the Tekila Trainer settings folder").into();
    };
    let words: Vec<_> = input.split_whitespace().collect();
    if words.is_empty() {
        return tr("Enter a location ID, name, district, region, or category").into();
    }
    let records: Vec<_> = catalog.lines().filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let columns: Vec<_> = line.split('|').map(str::trim).collect();
            let [id, x, y, z, region, district, category, _, name, ..] = columns.as_slice() else { return None };
            let position = [x.parse::<f32>().ok()?, y.parse::<f32>().ok()?, z.parse::<f32>().ok()?];
            if !position.iter().all(|v| v.is_finite()) {
                return None;
            }
            let name = name.trim_matches('"');
            let haystack = format!("{id} {name} {region} {district} {category}").to_lowercase();
            words.iter().all(|word| haystack.contains(&word.to_lowercase())).then_some((*id, name, position))
        }).collect();
    let picked = records.iter().find(|(id, name, _)| id.eq_ignore_ascii_case(input) || name.eq_ignore_ascii_case(input))
        .or_else(|| (records.len() == 1).then(|| &records[0]));
    match picked {
        Some((_, name, [x, y, z])) if *z == 0.0 => {
            let Some((ped, _, _)) = me(g) else { return tr("no player").into() };
            teleport_xy(g, ped, *x, *y, name)
        }
        Some((_, _, [x, y, z])) => teleport_coords(g, &format!("{x} {y} {z}")),
        None if records.is_empty() => tr("No matching location").into(),
        None => records.iter().take(5).map(|(id, name, _)| format!("{id} {name}")).collect::<Vec<_>>().join(" | "),
    }
}

fn teleport_coords(g: &Game, input: &str) -> String {
    let values: Vec<f32> = input.split_whitespace()
        .map(str::parse).collect::<Result<_, _>>().unwrap_or_default();
    let [x, y, z] = values.as_slice() else { return tr("Invalid coordinates").into() };
    if !values.iter().all(|v| v.is_finite()) {
        return tr("Invalid coordinates").into();
    }
    let Some((ped, _, _)) = me(g) else { return tr("no player").into() };
    let (entity, _) = carried(g, ped);
    if !crate::positions::teleport(g, entity, [*x, *y, *z]) {
        return tr("teleport failed").into();
    }
    format!("{x:.1}, {y:.1}, {z:.1}")
}

pub(crate) fn teleport_waypoint(g: &Game, ped: u64) -> String {
    let Some([x, y]) = crate::spawn::waypoint(g) else { return tr("no waypoint set on the map").into() };
    teleport_xy(g, ped, x, y, tr("the waypoint"))
}

fn teleport_xy(g: &Game, ped: u64, x: f32, y: f32, what: &str) -> String {
    let z = crate::spawn::ground_z(g, x, y, 1000.0).unwrap_or(100.0);
    let (e, car) = carried(g, ped);
    if !crate::positions::teleport(g, e, [x, y, z + 2.0]) {
        return tr("teleport failed").into();
    }
    let hold = |on: u64| crate::scriptthread::entity_cmd(g.base, e, 0x294E_68AB_8261_0485, &[on]);
    hold(1);
    crate::nap(std::time::Duration::from_millis(2000));
    if let Some(z2) = crate::spawn::ground_z(g, x, y, z + 50.0) {
        crate::spawn::teleport(g, e, [x, y, z2 + 1.2]);
    }
    hold(0);
    if car {
        crate::scriptthread::entity_cmd(g.base, e, crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY, &[0, 0, 0]);
    }
    log!("menu: teleport to {what} {x:.0}, {y:.0} (ground {z:.1}, car {car})");
    let (x, y) = (format!("{x:.0}"), format!("{y:.0}"));
    if car { tr("at {what} {x}, {y}, with your car").replacen("{what}", what, 1).replacen("{x}", &x, 1).replacen("{y}", &y, 1) } else { tr("at {what} {x}, {y}").replacen("{what}", what, 1).replacen("{x}", &x, 1).replacen("{y}", &y, 1) }
}

pub(crate) fn carried(g: &Game, ped: u64) -> (u64, bool) {
    match crate::toggles::in_vehicle().then(|| crate::spawn::nearest_vehicle(g, 3.0)).flatten() {
        Some(v) => (v, true),
        None => (ped, false),
    }
}

static TRACKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy, Default, PartialEq)]
struct Here {
    car: bool,
    damaged: bool,
    flipped: bool,
    wanted: bool,
    hurt: bool,
    locked: bool,
    inside: bool,
    bond: &'static str,
    partners: bool,
    tempers: [&'static str; 2],
    crime: usize,
    waypoint: bool,
    route: bool,
}
static HERE: Mutex<Here> = Mutex::new(Here { car: false, damaged: false, flipped: false, wanted: false, hurt: false, locked: false, inside: false, bond: "", partners: false, tempers: ["", ""], crime: 0, waypoint: false, route: false });

fn sense(g: &Game) -> Here {
    let near = crate::spawn::nearest_vehicle(g, 3.0);
    TRACKED.store(near.is_some_and(|v| crate::spawn::has_item(g, v, crate::spawn::ADVANCED_TRACKER)), Ordering::Relaxed);
    let base = g.base;
    crate::scriptthread::call(move || {
        use crate::scriptthread::{PLAYER_PED_ID, native};
        let lo = |r: Option<[u64; 4]>| r.map_or(0.0, |r| f32::from_bits(r[0] as u32));
        let Some(r) = native(PLAYER_PED_ID, &[]) else { return Here::default() };
        let p = [r[0], r[1]];
        let inside = native(0xE5D1_5782_9F6B_52FE, &[p[0], p[1], 0]).map(|r| [r[0], r[1]]).filter(|v| v[0] != 0);
        let car = inside.or(near.map(|v| crate::scriptthread::handle_of(base, v)));
        let int = |r: Option<[u64; 4]>| r.map_or(0, |r| r[0] as u32 as i32);
        let health = int(native(0x158C_3F08_7DC9_7878, &p));
        let max = int(native(0x17CD_B10C_B8FF_5BE9, &p));
        Here {
            car: car.is_some(),
            damaged: car.is_some_and(|v| {
                lo(native(0x81CC_3E91_BDEE_C47A, &v)) < 0.99
                    || crate::toggles::normalize_vehicle_health(lo(native(crate::scriptthread::GET_VEHICLE_ENGINE_HEALTH, &v))) < 0.99
                    || crate::toggles::normalize_vehicle_health(lo(native(crate::scriptthread::GET_VEHICLE_PETROL_TANK_HEALTH, &v))) < 0.99
            }),
            flipped: car.is_some_and(|v| lo(native(0xAE9F_3C41_A9C6_7419, &v)) < 0.5),
            wanted: int(native(0xF674_0262_543A_CD06, &p)) > 0 || crate::wanted::heat_left(p),
            hurt: max > 0 && health < max,
            locked: car.is_some_and(|v| native(0xB0DB_962C_3798_02EB, &v).is_some_and(|r| r[0] as u32 > 1)),
            inside: inside.is_some(),
            bond: crate::character::bond_label(),
            partners: crate::character::partners(),
            tempers: [crate::character::temper_label(0), crate::character::temper_label(1)],
            crime: crate::wanted::crime_tier(p),
            waypoint: native(crate::scriptthread::IS_WAYPOINT_ACTIVE, &[]).is_some_and(|r| r[0] & 0xff != 0),
            route: crate::spawn::MISSION_GPS_SLOTS.iter().any(|&s| native(0xA622_71C0_366E_CBA9, &[s]).is_some_and(|r| r[0] & 0xff != 0)),
        }
    })
    .unwrap_or_default()
}

fn applies(i: usize, h: &Here) -> bool {
    match i {
        32 => TRACKED.load(Ordering::Relaxed),
        30 => h.car,
        36 => h.car && h.flipped,
        37 | 38 | 39 | 40 | 12 | 14..=19 | 33 | 121 => h.car,
        67..=70 | 72 => h.inside,
        23 => h.wanted,
        29 => h.hurt,
        9 => true,
        53 => h.route,
        74 => h.waypoint,
        78 => crate::swap::is_borrowed(),

        48 => crate::people::has_guards(),
        _ => true,
    }
}

fn refresh_here(g: &Game) {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !MENU.lock().unwrap().open {
        return;
    }
    {
        let mut last = LAST.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let h = sense(g);
    let changed = std::mem::replace(&mut *HERE.lock().unwrap(), h) != h;
    let mut m = MENU.lock().unwrap();
    if changed && m.at.is_none() && m.var.is_none() && m.cars.is_none() && m.pick.is_none() && !m.slots && !m.saved {
        let level = m.sel.len() - 1;
        let was = m.rows.get(m.sel[level]).cloned();
        rebuild(&mut m);
        let at = was.and_then(|w| m.rows.iter().position(|r| std::mem::discriminant(r) == std::mem::discriminant(&w) && row_key(r) == row_key(&w)));
        m.sel[level] = at.unwrap_or(m.sel[level].min(m.rows.len().saturating_sub(1)));
    }
}

static PROMPT: Mutex<Option<(&'static str, Option<usize>, usize, std::time::Instant)>> = Mutex::new(None);
static TOAST_CLOSED: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
const PROMPT_FOR: std::time::Duration = std::time::Duration::from_secs(6);

fn watch(g: &Game) {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if MENU.lock().unwrap().open || crate::toggles::is_on(crate::toggles::HIDE_PROMPTS) {
        return;
    }
    {
        let mut last = LAST.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let tracked_before = TRACKED.load(Ordering::Relaxed);
    let h = sense(g);
    let before = std::mem::replace(&mut *HERE.lock().unwrap(), h);
    let tracked = TRACKED.load(Ordering::Relaxed);
    let new = if tracked && !tracked_before {
        Some((tr("Advanced tracker in this car"), None, 32))
    } else if h.car && h.flipped && !before.flipped {
        Some((tr("Car on its side"), Some(15), 36))
    } else if h.wanted && !before.wanted {
        Some((tr("Wanted: clear stars and heat"), Some(6), 23))
    } else if h.locked && !h.inside && !before.locked {
        Some((tr("Locked car"), Some(2), 40))
    } else {
        None
    };
    if let Some((text, section, action)) = new {
        *PROMPT.lock().unwrap() = Some((text, section, action, std::time::Instant::now()));
    }
}

fn closed_banner() -> Option<(String, bool)> {
    if !crate::toggles::is_on(crate::toggles::HIDE_PROMPTS) && let Some((t, ..)) = prompt() {
        return Some((t.to_string(), true));
    }
    let mut r = TOAST_CLOSED.lock().unwrap();
    if r.as_ref().is_some_and(|(_, t)| t.elapsed() > std::time::Duration::from_secs(3)) {
        *r = None;
    }
    r.as_ref().map(|(s, _)| (s.clone(), false))
}

fn prompt() -> Option<(&'static str, Option<usize>, usize)> {
    let mut p = PROMPT.lock().unwrap();
    if p.is_some_and(|(.., t)| t.elapsed() > PROMPT_FOR) {
        *p = None;
    }
    p.map(|(text, s, a, _)| (text, s, a))
}

fn row_key(r: &Row) -> usize {
    match r {
        Row::Action(i) | Row::Section(i) => *i,
        _ => usize::MAX,
    }
}

pub fn tick(g: &Game) {
    let now = [crate::pressed(KEY_OPEN.load(Ordering::Relaxed)), false, false, false, false, false];
    let press = KEYS.lock().unwrap().pop_front();
    let mut job: Option<Box<dyn FnOnce() -> String>> = None;
    crate::outfit::note_player(g);
    refresh_here(g);
    watch(g);
    {
        static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let down = crate::pressed(KEY_ACT.load(Ordering::Relaxed));
        if down && !HELD.swap(true, Ordering::Relaxed) {
            if let Some((_, _, action)) = prompt() {
                *PROMPT.lock().unwrap() = None;
                let s = run_action(g, action);
                log!("menu: prompt: {s}");
                MENU.lock().unwrap().status = s.clone();
                *TOAST_CLOSED.lock().unwrap() = Some((s, std::time::Instant::now()));
            }
        } else if !down {
            HELD.store(false, Ordering::Relaxed);
        }
    }
    {
        let mut m = MENU.lock().unwrap();
        let mut edge: Vec<bool> = (0..6).map(|k| now[k] && !m.keys[k]).collect();
        let back_key = press == Some(Key::Move(6));
        if let Some(Key::Move(k)) = press
            && k < 6
        {
            edge[k] = true;
        }
        m.keys = now;
        if edge[0] {
            RECORDING.store(false, Ordering::Relaxed);
            m.open = !m.open;
            OPEN.store(m.open, Ordering::Relaxed);
            end_search(&mut m);
            KEYS.lock().unwrap().clear();
            if m.open && m.cats[0].is_empty() {
                load_all(&mut m);
            }
            if m.open && crate::dashboard::MODERN_UI.load(Ordering::Relaxed) {
                crate::dashboard::on_open();
            }
            if m.rows.is_empty() {
                m.sel = vec![0];
                rebuild(&mut m);
            }
            if m.open && let Some((_, section, action)) = prompt() {
                *PROMPT.lock().unwrap() = None;
                go_to(&mut m, section, Row::Action(action));
            }
        }
        if !m.open {
            wake(false);
            return;
        }
        if crate::dashboard::MODERN_UI.load(Ordering::Relaxed) {
            drop(m);
            crate::dashboard::drain_commands(g);
            wake(MENU.lock().unwrap().open);
            return;
        }
        if m.search.is_some() {
            job = search_key(g, &mut m, press);
        } else {
            let n = m.rows.len().max(1);
            let level = m.sel.len() - 1;
            if edge[1] { m.sel[level] = (m.sel[level] + n - 1) % n }
            if edge[2] { m.sel[level] = (m.sel[level] + 1) % n }
            if let Some(Key::Jump(d)) = press { m.sel[level] = jump(m.sel[level], n, d) }
            if press == Some(Key::Tab) { start_search(&mut m) }
            let on_slider = match m.rows.get(m.sel[level]) {
                Some(&Row::Action(i)) if m.at.is_none() && slider(i).is_some() => Some(i),
                _ => None,
            };
            if edge[2 + 1] && let Some(i) = on_slider {
                let g = *g;
                job = Some(Box::new(move || slide_back(&g, i)));
            } else if (edge[2 + 1] || back_key) && level > 0 {
                m.sel.pop();
                if m.pick.take().is_some() || m.cars.take().is_some() || std::mem::take(&mut m.slots) || std::mem::take(&mut m.saved) {
                } else if m.var_group.take().is_some() {
                } else if m.var.take().is_none() && m.path.pop().is_none() && m.at.take().is_none() {
                    m.section = m.section.and_then(parent);
                }
                rebuild(&mut m);
            }
            if (edge[4] || edge[5]) && let Some(r) = m.rows.get(m.sel[level]).cloned() {
                job = activate(g, &mut m, r, edge[4]);
            }
        }
    }
    if let Some(job) = job {
        MENU.lock().unwrap().status = tr("working...").into();
        let s = job();
        log!("menu: {s}");
        MENU.lock().unwrap().status = s;
    }
    if MONEY_DIRTY.swap(false, Ordering::Relaxed) {
        crate::wallet::refresh(g);
    }
    wake(MENU.lock().unwrap().open);
}

fn start_search(m: &mut Menu) {
    m.search = Some(Search { command: None, text: String::new(), hits: Vec::new(), sel: 0 });
    TYPING.store(true, Ordering::Relaxed);
}

fn end_search(m: &mut Menu) {
    m.search = None;
    TYPING.store(false, Ordering::Relaxed);
}

fn set_search(m: &mut Menu, text: String) {
    let hits = search_hits(m.index.iter().map(|f| (f.hay.as_str(), f.sec.as_str())), &text);
    m.search = Some(Search { command: None, text, hits, sel: 0 });
}

fn go_to(m: &mut Menu, section: Option<usize>, row: Row) {
    (m.at, m.var, m.var_group, m.cars, m.pick, m.slots, m.saved) = (None, None, None, None, None, false, false);
    m.path.clear();
    m.section = None;
    rebuild(m);
    m.sel = vec![0];
    let select = |m: &mut Menu, row: &Row| {
        let level = m.sel.len() - 1;
        if let Some(i) = m.rows.iter().position(|r| std::mem::discriminant(r) == std::mem::discriminant(row) && row_key(r) == row_key(row)) {
            m.sel[level] = i;
        }
    };
    for k in section.map(chain).unwrap_or_default() {
        select(m, &Row::Section(k));
        m.section = Some(k);
        rebuild(m);
        m.sel.push(0);
    }
    select(m, &row);
}

fn search_key(g: &Game, m: &mut Menu, press: Option<Key>) -> Option<Box<dyn FnOnce() -> String>> {
    let s = m.search.as_mut()?;
    let press = press?;
    if let Some(command) = s.command {
        match press {
            Key::Char(c) if s.text.len() < 100 => s.text.push(c),
            Key::Bksp => { s.text.pop(); }
            Key::Esc | Key::Move(6) => end_search(m),
            Key::Move(5) => {
                let input = s.text.trim().to_string();
                let vehicle = find_vehicle_by_query(&m.cats[Kind::Vehicle as usize], &input)
                    .map(|e| (e.display_name().to_string(), e.hash, e.size));
                end_search(m);
                let g = *g;
                return Some(Box::new(move || match command {
                    200 => teleport_coords(&g, &input),
                    201 => crate::positions::rename_from_input(&input),
                    202 => match vehicle {
                        Some((name, hash, size)) => spawn_entry(&g, Kind::Vehicle, &name, hash, size),
                        None => tr("Model not found in vehicle catalog").into(),
                    },
                    204 => teleport_named(&g, &input),
                    207..=209 => crate::people::weapon_catalog_action(&g, command, &input),
                    211 => crate::people::command_npc(&input),
                    212 => crate::people::play_scenario(&g, &input),
                    223 => crate::people::apply_loadout_by_name(&g, &input),
                    224 => crate::people::save_weapon_kit(&g, &input),
                    225 => crate::people::load_weapon_kit(&g, &input),
                    _ => unreachable!(),
                }));
            }
            _ => {}
        }
        return None;
    }
    let n = s.hits.len().max(1);
    match press {
        Key::Char(c) if s.text.len() < 40 => {
            let t = format!("{}{c}", s.text);
            set_search(m, t);
        }
        Key::Esc => end_search(m),
        Key::Bksp | Key::Move(6) if s.text.is_empty() => end_search(m),
        Key::Bksp | Key::Move(6) => {
            let mut t = s.text.clone();
            t.pop();
            set_search(m, t);
        }
        Key::Move(1) => s.sel = (s.sel + n - 1) % n,
        Key::Move(2) => s.sel = (s.sel + 1) % n,
        Key::Jump(d) => s.sel = jump(s.sel, n, d),
        Key::Move(k @ (4 | 5)) => {
            let f = m.index.get(*s.hits.get(s.sel)?)?;
            let (section, row) = (f.section, f.row.clone());
            let opens = matches!(row, Row::Section(_) | Row::Action(0..=2 | 7 | 45 | 20 | 21 | 34 | 50 | 65 | 79 | 89));
            if !opens {
                return activate(g, m, row, k == 4);
            }
            end_search(m);
            go_to(m, section, row.clone());
            return activate(g, m, row, k == 4);
        }
        _ => {}
    }
    None
}

fn activate(g: &Game, m: &mut Menu, row: Row, right: bool) -> Option<Box<dyn FnOnce() -> String>> {
    let mut job: Option<Box<dyn FnOnce() -> String>> = None;
    match row {
        Row::Search => start_search(m),
        Row::Action(i @ (200..=202 | 204 | 207..=209 | 211 | 212 | 223..=225)) => {
            start_search(m);
            m.search.as_mut().unwrap().command = Some(i);
        }
        Row::Action(205) => {
            job = Some(Box::new(|| {
                close_with("");
                RECORDING.store(true, Ordering::Relaxed);
                String::new()
            }));
        }
        Row::Action(206) => job = Some(Box::new(reload_theme)),
        Row::Action(210) => {
            let g = *g;
            job = Some(Box::new(move || crate::people::scan_npcs(&g)));
        }
        Row::Action(i @ (213 | 214)) => job = Some(Box::new(move || crate::people::repeat_scenario(i == 214))),
        Row::Action(215) => job = Some(Box::new(|| {
            let on = crate::toggles::toggle_ghost();
            if on { close_with("Ghost Observer"); }
            tr(if on { "on" } else { "off" }).into()
        })),
        Row::Action(i @ 226..=228) => job = Some(Box::new(move || crate::body::training_adjust(i - 226, i32::from(right)))),
        Row::Action(216) => job = Some(Box::new(|| tr("Tekila Trainer — based on worldsmith by worldsmithh (GPL-3.0)").into())),
        Row::Action(i @ 217..=222) => {
            let g = *g;
            job = Some(Box::new(move || crate::people::apply_weapon_kit(&g, i - 217)));
        }
        Row::Action(203) => {
            speed_unit(true);
        }
        Row::Action(33) => {
            static CONFIRM_MAX_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let now = unsafe { GetTickCount64() };
            let until = CONFIRM_MAX_UNTIL.load(Ordering::Relaxed);
            if now >= until {
                CONFIRM_MAX_UNTIL.store(now.saturating_add(6000), Ordering::Relaxed);
                m.status = if crate::lang::is_pt() {
                    "Confirmar upgrade máximo? Pressione Enter novamente em até 6s".into()
                } else {
                    "Confirm max out upgrades? Press Enter again within 6s".into()
                };
                return None;
            }
            CONFIRM_MAX_UNTIL.store(0, Ordering::Relaxed);
            let g = *g;
            job = Some(Box::new(move || run_action(&g, 33)));
        }
        Row::Action(i) if i < 3 || i == 45 => {
            let i = if i == 45 { 3 } else { i };
            if i == 2 {
                crate::spawn::appearance(g);
            }
            m.at = Some([Kind::Prop, Kind::Building, Kind::Vehicle, Kind::Person][i]);
            m.path.clear();
            m.sel.push(0);
            rebuild(m);
        }
        Row::Section(k) => {
            m.section = Some(k);
            m.sel.push(0);
            rebuild(m);
            if SECTIONS.get(k).is_some_and(|s| s.0 == "Body") {
                job = Some(Box::new(|| {
                    crate::body::refresh_training();
                    String::new()
                }));
            }
        }
        Row::Group(t, _) => {
            m.path.push(t);
            m.sel.push(0);
            rebuild(m);
        }
        Row::Leaf(i) => {
            let kind = m.at.unwrap_or(Kind::Prop);
            let e = &m.cats[kind as usize][i];
            let (name, hash, size) = (e.display_name().to_string(), e.hash, e.size);
            if kind == Kind::Person {
                m.status = crate::people::choose(hash, &name);
                return None;
            }
            let variants = if kind == Kind::Vehicle && name != BOMBORA_KIT { crate::spawn::unique_variants(g, hash) } else { vec![] };
            if variants.is_empty() {
                let g = *g;
                job = Some(Box::new(move || spawn_entry(&g, kind, &name, hash, size)));
            } else {
                m.var = Some((i, variants));
                m.sel.push(0);
                rebuild(m);
            }
        }
        Row::VarGroup(g, _) => {
            m.var_group = Some(g);
            m.sel.push(0);
            rebuild(m);
        }
        Row::Var(k) => {
            if let Some((i, l)) = m.var.clone() {
                let e = &m.cats[Kind::Vehicle as usize][i];
                let (name, hash, size) = (e.display_name().to_string(), e.hash, e.size);
                let item = k.checked_sub(1).and_then(|j| l.get(j).cloned());
                let g = *g;
                job = Some(Box::new(move || match item {
                    None => spawn_entry(&g, Kind::Vehicle, &name, hash, size),
                    Some((set, item, preset)) => spawn_unique(&g, &name, hash, size, &set, item, preset),
                }));
            }
        }
        Row::Action(i @ (20 | 21 | 34)) => {
            m.cars = Some((i, owned_cars(g)));
            m.sel.push(0);
            rebuild(m);
        }
        Row::Action(i @ (50 | 65 | 79)) => {
            m.pick = Some(match i { 50 => 0, 65 => 1, _ => 2 });
            m.sel.push(0);
            rebuild(m);
        }
        Row::Action(7) => {
            m.slots = true;
            m.sel.push(0);
            rebuild(m);
        }
        Row::Slot(k) => {
            let g = *g;
            job = Some(Box::new(move || crate::positions::activate(&g, k, right)));
        }
        Row::Action(89) => {
            m.saved = true;
            m.sel.push(0);
            rebuild(m);
        }
        Row::Saved(k) => {
            let g = *g;
            job = Some(Box::new(move || crate::people::saved_activate(&g, k, right)));
        }
        Row::Pick(w, k) => job = Some(Box::new(move || if w == 0 { crate::character::pick_bond(k) } else { crate::character::pick_temper_for(w - 1, k) })),
        Row::Car(k) => {
            if let Some((what, l)) = m.cars.take()
                && let Some((root, label)) = l.get(k).cloned()
            {
                let g = *g;
                job = Some(Box::new(move || {
                    let Ok(ped) = crate::game::player_ped(&g) else { return tr("no player").into() };
                    match what {
                        21 => match crate::garage::remove_car(&g, ped, root) { Ok(n) => tr("removed {label} ({n} items)").replacen("{label}", label.as_str(), 1).replacen("{n}", &n.to_string(), 1), Err(e) => format!("{}: {e}", tr("remove failed")) },
                        34 => crate::garage::call_car(&g, ped, root).unwrap_or_else(|e| format!("{}: {e}", tr("call failed"))),
                        _ => match crate::garage::copy_car(&g, ped, root) { Ok(s) => format!("{label}: {s}"), Err(e) => format!("{}: {e}", tr("copy failed")) },
                    }
                }));
                m.sel.pop();
                rebuild(m);
            }
        }
        Row::Action(54) if right => job = Some(Box::new(crate::people::cycle_near)),
        Row::Action(i) if FLY_KEYS.iter().any(|f| f.0 == i) && !crate::toggles::is_on(i - TOGGLE) => {
            let g = *g;
            job = Some(Box::new(move || {
                let s = run_action(&g, i);
                if crate::toggles::is_on(i - TOGGLE) {
                    close_with(FLY_KEYS.iter().find(|f| f.0 == i).map_or("", |f| f.1));
                }
                s
            }));
        }
        Row::Action(47) if right => job = Some(Box::new(crate::people::cycle_squad)),
        Row::Action(i) => {
            let g = *g;
            job = Some(Box::new(move || run_action(&g, i)));
        }
    }
    job
}

const FLY_KEYS: [(usize, &str); 3] = [
    (TOGGLE + 35, "Free camera: WASD move, Space/Ctrl up/down, Shift faster, mouse look"),
    (TOGGLE + 39, "Fly: WASD along the camera, Space up, Ctrl down, Shift faster"),
    (TOGGLE + 23, "Noclip: WASD move, Space/Ctrl up/down, Shift faster"),
];

pub(crate) fn pad_back() {
    let root = {
        let m = MENU.lock().unwrap();
        m.at.is_none() && m.section.is_none() && m.pick.is_none() && !m.slots && !m.saved && m.cars.is_none() && m.var.is_none() && m.search.is_none()
    };
    remote(if root { "close" } else { "back" });
}

fn close_with(hint: &'static str) {
    let mut m = MENU.lock().unwrap();
    m.open = false;
    OPEN.store(false, Ordering::Relaxed);
    end_search(&mut m);
    KEYS.lock().unwrap().clear();
    *TOAST_CLOSED.lock().unwrap() = Some((tr(hint).to_string(), std::time::Instant::now()));
}

fn help(m: &Menu, r: &Row) -> &'static str {
    tr(help_en(m, r))
}

fn help_en(m: &Menu, r: &Row) -> &'static str {
    match r {
        Row::Section(k) => SECTIONS[*k].1,
        Row::Action(i) => match *i {
            143 => "Left / Right: the game's own, off, or a black, red, pink, cyan or orange edge (saved)",
            144 => "No banner while you play: the F6 offers (unlock, flip upright, clear wanted, tracker) stay off",
            142 => "No black bars at the top and bottom of the picture; off is the game's own",
            216 => "Tekila Trainer — based on worldsmith by worldsmithh (GPL-3.0)",
            303 => "Copies what you wear now: use it right after putting the suit on at a yellow dive cylinder",
            304 => "Puts the saved diving suit back on anywhere; save it once first",
            305 => "Tactical shirt, cargo pants, boots, body armor and a ski mask (Jason or Lucia)",
            306 => "Takes the diving suit off and puts back the clothes you wore before it",
            307 => "Left / Right applies one of 23 candidate presets to the Bombora near you, no respawn (experimental)",
            308 => "Writes the Bombora's installed items, slots and matching presets to tekila-bombora.json",
            309 => "Spawns a Bombora and installs the items found by the last inspect",
            234 => "Switches to the wide neon mouse dashboard with vehicle and weapon icons",
            237 => "Left / Right cycles twenty-two vehicle dashboard styles; saved between runs",
            238 => "Left / Right moves the speedometer HUD to 8 screen positions; saved between runs",
            226..=228 => "Left / Right adjusts the level; press Apply changes to apply",
            229 => "Refills ammo for the weapons you already own",
            217 => "Mission assault rifle loadout with full ammo",
            218 => "Tactical SMG loadout with full ammo",
            219 => "Pump shotgun breacher loadout with full ammo",
            220 => "Sniper recon loadout with full ammo",
            221 => "Heavy specialist loadout with full ammo",
            222 => "Street criminal loadout with full ammo",
            223 => "Apply any game loadout by name (e.g. lo_...) or 0xHEX hash",
            224 => "Saves your current weapons and attached upgrades into weapon-kits.txt",
            225 => "Equips a saved or custom kit from weapon-kits.txt (supports presets and attachments)",
            t @ TOGGLE.. => ["The clip never runs dry", "Never fall over", "Falls do not hurt", "Focus meter always full", "Explosions do not hurt you", "People walking around: Left / Right", "Moving cars: Left / Right; parked cars stay", "Nitrous never runs out", "Retired", "The police leave you alone", "Bullets explode", "The car you drive takes no damage", "Repairs the car you drive every second", "Keeps the car you drive spotless", "Everything moves in slow motion", "The clock stops", "Health comes back quickly", "Nobody reacts to you", "Hits, bumps and blasts do not knock you over", "Bullets do not hurt you", "Fire does not hurt you", "The tank of the car you drive stays full", "Clear sky, held", "Fly through anything: WASD, Space up, Ctrl down, Shift faster", "Weapons out where the game holsters them", "Retired: Reputation > Relationship status", "Keeps the suspect stars you have now", "Holds skip while a cutscene plays", "Presses Skip on the mission failed screen (offered from the third fail)", "First-person camera, on foot and in cars", "Cash on hand has no $20,000 cap", "Your speed in km/h and mph while you drive (menu closed)", "Sprint up to half again as fast", "You turn half see-through", "Drivers around you drive fast and hard", "Fly the camera: mouse turns, WASD, Space up, Ctrl down, Shift faster", "No HUD on screen", "Bullets set people on fire (the game's own cheat)", "Your punches and kicks send people flying", "Real flight: WASD along the camera, Space up, Ctrl down, Shift faster; no key hovers", "People within 40 m arm up and fight each other; off calms them", "Story characters around you can be killed (missions may break); off protects them again"].get(t - TOGGLE).copied().unwrap_or(""),
            2 => "Pick any vehicle by name",
            10 => "Sit in the vehicle you spawned last",
            3 => "Brings the closest car to you",
            22 => "The car you sit in becomes your active car",
            34 => "Delivers one of your garage cars to you",
            20 => "Duplicates an owned car into a free garage spot",
            21 => "Deletes an owned car for good",
            32 if TRACKED.load(Ordering::Relaxed) => "This car has an advanced tracker: remove it",
            32 => "Removes a tracker from the car you are in",
            19 => "A random look for the car you are in",
            33 => "Every part slot filled (a random part in each), new paint",
            90 => "Puts back the clothes Take off all clothes took off",
            12 => "Dirt colour of the last spawned vehicle: Left / Right",
            26 => "Nothing can hurt you",
            7 => "10 slots: Enter saves an empty one or takes you to a saved one; Right saves over it",
            5 => "50 m the way you face",
            6 => "Straight up 20 m",
            9 => "Jump to the waypoint you set on the map (your car comes along)",
            53 => "Jump to the end of the mission's GPS route",
            62 => "Skips the current mission stage, as the game's own skip",
            54 => "Right: next action; Enter: everyone within 30 m",
            55 => "Left / Right: people, vehicles, loot (guns, ammo, cash, drugs) or all: police blue, hostile red, dead grey",
            56 => "How far ESP looks: Left / Right",
            30 => "Repairs the car you are in or next to",
            36 => "Puts the car back on its wheels",
            37 => "A big push forward",
            38 => "Fills the tank",
            39 => "Every dirt layer maxed: dirt, mud, inside, wet",
            40 => "Locks or unlocks the car you are in or next to",
            41 => "Left / Right: weather, held and saved, snow included; Game hands it back",
            42 => "Where the menu sits on screen: Left / Right",
            80 => "Every toggle off, picks to defaults, Natural reputation, guards gone; saved positions and cars stay",
            43 => "Noclip and fly speed: Left / Right",
            83 => "Chest soft-body motion of adult bodies (everyone): Left / Right",
            84 => "Butt soft-body motion of adult bodies (everyone); above Game also more side to side: Left / Right",
            67 => "Starts or stops the engine of the car you are in",
            68 => "Headlights: game, always on, always off",
            69 => "Opens every door, hood and trunk, or shuts them",
            70 => "Both indicators blinking",
            71 => "Your active car, parked in front of you",
            73 => "Everyone within 50 m dies; not you, your bodyguards or story characters",
            74 => "Explosions at the map waypoint (at least 150 m away)",
            75 => "Removes cars and people around you (not yours); again for more",
            76 => "Play the other lead; not in missions, cutscenes or a car",
            77 => "Take over the closest person (10 m); save only as yourself",
            78 => "Back into your own character",
            81 | 82 => "Become her, dressed, beside you; Back to yourself returns and removes her",
            72 => "The car you are in drives you to the map waypoint; again to take over",
            44 => "Spawns Count of the chosen person around you",
            63 => "Count of the chosen person, armed, attack you from ~50 m (law models won't: a local is used)",
            64 => "Left / Right: who spawns and bodyguards are (chosen at once)",
            45 => "Pick who Spawn person and Bodyguards make",
            46 => "How many Spawn person makes: Left / Right",
            66 => "How many bodyguards the Bodyguards row brings: Left / Right",
            47 => "Right: chosen person / Mandy & Vicki; Enter: the armed guards (count on the next row)",
            57 => "Next outfit: the last spawned person (10 m), else whoever is within 3 m",
            58 => "One piece off: the last spawned (10 m), else whoever is within 3 m",
            59 => "Puts back what came off (same person rule)",
            60 => "Remove your full outfit and keep it for restoration",
            61 => "All clothes off the bodyguards (also new ones), or back on",
            48 => "Sends the bodyguards away",
            49 => "A full set of guns, ammo full",
            50 => "Jason & Lucia: pick a status once, the game continues from there",
            65 => "Jason's Criminal Profile (whoever you play): pick one once, the game continues from there",
            79 => "Lucia's Criminal Profile (whoever you play): pick one once, the game continues from there",
            51 => "Puts a vest on if you have none and fills it",
            52 => "How the law knows you (suspect stars): Left / Right",
            31 => "Hour of the day, 00:00 to 23:00: Left / Right",
            29 => "Full health",
            13 => "Tops your wallet up to $20,000, or adds $1,000,000 with No wallet limit on",
            35 => "Fills the unlocked checking deposit boxes",
            85 => "Cash on hand of the two character slots, then the shared bank (Enter reads again)",
            86 => "Removes every dollar in the bank account; press twice",
            87 => "As many stars as the game allows right now",
            88 => "The closest person (10 m) again, same model and outfit, 3 m in front of you",
            91 => "Stops Tekila Trainer and unloads it from the game; press twice",
            92 => "Enter: the next F-key for opening and closing the menu (saved)",
            94 => "Body fat level of the character you play: Left / Right, then Apply",
            95 => "Muscle level of the character you play: Left / Right, then Apply",
            96 => "The game's 17 body types (each sets its weight and muscle): Left / Right, then Apply",
            97 => "Applies body shape and training levels (strength, cardio, focus) now",
            93 => "Enter: the next F-key for doing what a prompt offers (saved)",
            99 => "Left / Right: buttons held together flip first person (saved); each still does its own thing in the game",
            98 => "Menu language: Left / Right (saved). Translations are made by players: see the project page",
            89 => "10 slots: Enter spawns a saved person (empty: saves the closest); Right saves over it",
            _ => "",
        },
        Row::Search => "Enter, or Tab on any page: type to find any row",
        Row::Slot(_) => "Enter: go there (empty: save here); Right: save here over it (your car comes along)",
        Row::Saved(_) => "Enter: spawn this person 3 m ahead (empty: save the closest); Right: save the closest over it",
        Row::Pick(_, 0) => "The game decides again: what it had is put back",
        Row::Pick(..) => "Forced now and put back whenever it drifts (saved)",
        _ if m.at.is_some() => "",
        _ => "",
    }
}

enum Tail {
    None,
    Toggle(bool),
    More(Option<usize>),
    Field(bool),
    Slider(String, Option<usize>, usize),
}

fn row_view(l: String) -> (String, Tail) {
    if let Some(t) = l.strip_suffix(": on") {
        return (t.into(), Tail::Toggle(true));
    }
    if let Some(t) = l.strip_suffix(": off") {
        return (t.into(), Tail::Toggle(false));
    }
    if let Some((t, rest)) = l.split_once("  \u{25b8}") {
        let n = rest.trim().trim_start_matches('(').trim_end_matches(')').parse().ok();
        return (t.into(), Tail::More(n));
    }
    (l, Tail::None)
}

static TOAST: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);

static BANNER_BIN: &[u8] = include_bytes!("banner.bin");
static BANNER: std::sync::OnceLock<Vec<(usize, usize, Vec<u32>)>> = std::sync::OnceLock::new();
static BANNER_AT: Mutex<Option<(usize, usize, Vec<u32>)>> = Mutex::new(None);

fn banner_levels() -> &'static [(usize, usize, Vec<u32>)] {
    BANNER.get_or_init(|| unsafe {
        use windows_sys::Win32::Storage::Compression::*;
        // Looked up at run time rather than imported: Wine's cabinet.dll has no Compression API, and
        // calling an import Wine lacks stops the process. Without these the menu just has no banner.
        type Create = unsafe extern "system" fn(COMPRESS_ALGORITHM, *const COMPRESS_ALLOCATION_ROUTINES, *mut DECOMPRESSOR_HANDLE) -> i32;
        type Unpack = unsafe extern "system" fn(DECOMPRESSOR_HANDLE, *const core::ffi::c_void, usize, *mut core::ffi::c_void, usize, *mut usize) -> i32;
        type Close = unsafe extern "system" fn(DECOMPRESSOR_HANDLE) -> i32;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        let name: Vec<u16> = "cabinet.dll".encode_utf16().chain(std::iter::once(0)).collect();
        let lib = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() {
            return Vec::new();
        }
        let (Some(create), Some(unpack), Some(close)) = (
            GetProcAddress(lib, c"CreateDecompressor".as_ptr().cast()),
            GetProcAddress(lib, c"Decompress".as_ptr().cast()),
            GetProcAddress(lib, c"CloseDecompressor".as_ptr().cast()),
        ) else {
            log!("menu: no Compression API in cabinet.dll (Wine?): menu without banner");
            return Vec::new();
        };
        type Proc = unsafe extern "system" fn() -> isize;
        let (create, unpack, close) = (
            std::mem::transmute::<Proc, Create>(create),
            std::mem::transmute::<Proc, Unpack>(unpack),
            std::mem::transmute::<Proc, Close>(close),
        );
        let mut d = std::ptr::null_mut();
        if create(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut d) == 0 {
            return Vec::new();
        }
        let mut n = 0usize;
        unpack(d, BANNER_BIN.as_ptr().cast(), BANNER_BIN.len(), std::ptr::null_mut(), 0, &mut n);
        let mut raw = vec![0u8; n];
        let ok = unpack(d, BANNER_BIN.as_ptr().cast(), BANNER_BIN.len(), raw.as_mut_ptr().cast(), n, &mut n) != 0;
        close(d);
        let u16_at = |i: usize| raw.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
        let count = if ok { u16_at(0) } else { 0 };
        let mut at = 2 + count * 4;
        let mut v = Vec::new();
        for k in 0..count {
            let (w, h) = (u16_at(2 + k * 4), u16_at(4 + k * 4));
            let Some(b) = raw.get(at..at + w * h * 4) else { break };
            v.push((w, h, b.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect()));
            at += w * h * 4;
        }
        log!("menu: banner levels {:?}", v.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>());
        v
    })
}

fn banner_height(w: i32) -> Option<i32> {
    banner_levels().first().map(|(bw, bh, _)| ((w as usize * bh + bw / 2) / bw) as i32)
}

fn resample(src: &[u32], sw: usize, sh: usize, w: usize, h: usize) -> Vec<u32> {
    if (sw, sh) == (w, h) {
        return src.to_vec();
    }
    let axis = |n_in: usize, n_out: usize| -> Vec<(usize, Vec<f32>)> {
        let scale = n_in as f32 / n_out as f32;
        let r = scale.max(1.0);
        (0..n_out)
            .map(|o| {
                let c = (o as f32 + 0.5) * scale - 0.5;
                let lo = (c - r).ceil().max(0.0) as usize;
                let hi = ((c + r).floor().max(0.0) as usize).min(n_in - 1);
                let mut wt: Vec<f32> = (lo..=hi).map(|i| (1.0 - (i as f32 - c).abs() / r).max(0.0)).collect();
                let sum = wt.iter().sum::<f32>().max(1e-6);
                wt.iter_mut().for_each(|x| *x /= sum);
                (lo, wt)
            })
            .collect()
    };
    let ch = |p: u32| [0, 8, 16, 24].map(|sh| ((p >> sh) & 0xff) as f32);
    let mut tmp = vec![[0f32; 4]; w * sh];
    let ax = axis(sw, w);
    for y in 0..sh {
        for (x, (lo, wt)) in ax.iter().enumerate() {
            let acc = &mut tmp[y * w + x];
            for (j, f) in wt.iter().enumerate() {
                let c = ch(src[y * sw + lo + j]);
                (0..4).for_each(|k| acc[k] += c[k] * f);
            }
        }
    }
    let mut out = vec![0u32; w * h];
    for (y, (lo, wt)) in axis(sh, h).iter().enumerate() {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for (j, f) in wt.iter().enumerate() {
                (0..4).for_each(|k| acc[k] += tmp[(lo + j) * w + x][k] * f);
            }
            out[y * w + x] = (0..4).fold(0, |p, k| p | ((acc[k].round().clamp(0.0, 255.0) as u32) << (k * 8)));
        }
    }
    out
}

fn draw_banner(px: &mut [u32], w: i32, under: u32) -> bool {
    let Some(h) = banner_height(w) else { return false };
    let (w, h) = (w as usize, h as usize);
    let mut at = BANNER_AT.lock().unwrap();
    if at.as_ref().is_none_or(|a| (a.0, a.1) != (w, h)) {
        let levels = banner_levels();
        let (sw, sh, src) = levels.iter().rev().find(|l| l.0 >= w).unwrap_or(&levels[0]);
        *at = Some((w, h, resample(src, *sw, *sh, w, h)));
    }
    let Some((_, _, b)) = at.as_ref() else { return false };
    for (d, &p) in px.iter_mut().zip(b) {
        let a = p >> 24;
        let c = |sh: u32| (((p >> sh) & 0xff) + ((under >> sh) & 0xff) * (255 - a) / 255).min(255) << sh;
        *d = c(16) | c(8) | c(0);
    }
    true
}

const CYAN: u32 = 0x2df0ff;
const MAGENTA: u32 = 0xff2e97;
const HOT_PINK: u32 = 0xff3d7f;
const ORANGE: u32 = 0xff8a2b;
const BAR: u32 = 0x0d0b1a;
const ROW: u32 = 0x080712;
const PANEL: u32 = 0x141024;
const DIM: u32 = 0x9ea3c4;

#[derive(Clone, Copy)]
struct Theme {
    cyan: u32,
    magenta: u32,
    orange: u32,
    bar: u32,
    row: u32,
    panel: u32,
    dim: u32,
}

const DEFAULT_THEME: Theme = Theme { cyan: CYAN, magenta: MAGENTA, orange: ORANGE, bar: GLASS_BAR, row: GLASS_ROW, panel: GLASS_PANEL, dim: GLASS_DIM };
static THEME: Mutex<Theme> = Mutex::new(DEFAULT_THEME);

fn reload_theme() -> String {
    let Some(text) = crate::log::beside("theme.ini").and_then(|p| std::fs::read_to_string(p).ok()) else {
        *THEME.lock().unwrap() = DEFAULT_THEME;
        return tr("Default theme restored").into();
    };
    let mut next = DEFAULT_THEME;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let field = match key.trim().to_ascii_lowercase().as_str() {
            "cyan" => &mut next.cyan,
            "magenta" => &mut next.magenta,
            "orange" => &mut next.orange,
            "bar" => &mut next.bar,
            "row" => &mut next.row,
            "panel" => &mut next.panel,
            "dim" => &mut next.dim,
            _ => continue,
        };
        let value = value.trim().trim_start_matches('#');
        let Ok(color) = u32::from_str_radix(value, 16) else { return tr("Invalid theme color").into() };
        if value.len() != 6 {
            return tr("Invalid theme color").into();
        }
        *field = color;
    }
    *THEME.lock().unwrap() = next;
    tr("Theme loaded").into()
}

/// Graphite defaults for the compact panel's minimal glass look; `theme.ini` still overrides them.
const GLASS_BAR: u32 = 0x111218;
const GLASS_ROW: u32 = 0x0b0c10;
const GLASS_PANEL: u32 = 0x16171d;
const GLASS_DIM: u32 = 0x8d91a0;

fn mix_rgb(c: u32, c2: u32, f: f32) -> u32 {
    let f = f.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        let (a, b) = (((c >> sh) & 0xff) as f32, ((c2 >> sh) & 0xff) as f32);
        ((a + (b - a) * f).round() as u32 & 0xff) << sh
    };
    ch(16) | ch(8) | ch(0)
}

/// How much of pixel (x, y) lies inside the rectangle once its corners are rounded: 1 inside,
/// 0 outside, in between on the curve, which is what keeps the corners smooth.
fn corner_cover(x: i32, y: i32, l: i32, t: i32, r: i32, b: i32, rt: i32, rb: i32) -> f32 {
    let half = ((r - l).min(b - t) / 2).max(0);
    let (rt, rb) = (rt.clamp(0, half) as f32, rb.clamp(0, half) as f32);
    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
    let (lf, tf, rf, bf) = (l as f32, t as f32, r as f32, b as f32);
    let (rad, ccy) = if cy < tf + rt {
        (rt, tf + rt)
    } else if cy > bf - rb {
        (rb, bf - rb)
    } else {
        return 1.0;
    };
    let ccx = if cx < lf + rad {
        lf + rad
    } else if cx > rf - rad {
        rf - rad
    } else {
        return 1.0;
    };
    let d = ((cx - ccx).powi(2) + (cy - ccy).powi(2)).sqrt();
    (rad - d + 0.5).clamp(0.0, 1.0)
}

/// Antialiased painting into a straight (not yet premultiplied) colour buffer and its alpha map.
struct Glass<'a> {
    px: &'a mut [u32],
    am: &'a mut [u8],
    w: i32,
    h: i32,
}

impl Glass<'_> {
    /// Paints `col` at coverage `a` over what is there (`replace` = what is there is a background
    /// this layer replaces, so a fully covered pixel takes the new alpha instead of stacking on it).
    fn put(&mut self, x: i32, y: i32, col: u32, a: f32, replace: bool) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let i = (y * self.w + x) as usize;
        let sa = a.min(1.0);
        let da = self.am[i] as f32 / 255.0;
        if da <= 0.0 || sa >= 1.0 || (replace && a >= 0.999) {
            self.px[i] = col & 0xffffff;
            self.am[i] = (sa * 255.0).round() as u8;
            return;
        }
        let oa = sa + da * (1.0 - sa);
        let d = self.px[i];
        let ch = |sh: u32| {
            let (sc, dc) = (((col >> sh) & 0xff) as f32, ((d >> sh) & 0xff) as f32);
            (((sc * sa + dc * da * (1.0 - sa)) / oa).round().min(255.0) as u32) << sh
        };
        self.px[i] = ch(16) | ch(8) | ch(0);
        self.am[i] = (oa * 255.0).round().min(255.0) as u8;
    }

    /// A rounded rectangle; `rt` / `rb` are the radii of its top and bottom corners. With `replace`
    /// the inside takes exactly alpha `a`, so translucent layers do not turn opaque by stacking.
    fn rrect(&mut self, l: i32, t: i32, r: i32, b: i32, rt: i32, rb: i32, col: u32, a: f32, replace: bool) {
        for y in t.max(0)..b.min(self.h) {
            for x in l.max(0)..r.min(self.w) {
                let cov = corner_cover(x, y, l, t, r, b, rt, rb);
                if cov >= 0.999 && replace {
                    let i = (y * self.w + x) as usize;
                    self.px[i] = col & 0xffffff;
                    self.am[i] = (a.min(1.0) * 255.0).round() as u8;
                } else if cov > 0.0 {
                    self.put(x, y, col, a * cov, false);
                }
            }
        }
    }

    /// A horizontal gradient (only for the header when the banner picture is missing).
    fn fill_h(&mut self, l: i32, t: i32, r: i32, b: i32, c0: u32, c1: u32) {
        let span = (r - l).max(1) as f32;
        for y in t.max(0)..b.min(self.h) {
            for x in l.max(0)..r.min(self.w) {
                let i = (y * self.w + x) as usize;
                self.px[i] = mix_rgb(c0, c1, (x - l) as f32 / span);
                self.am[i] = 255;
            }
        }
    }

    /// The banner covers the top `head` rows: make them opaque and round their top corners.
    fn mask_head(&mut self, head: i32, rad: i32) {
        for y in 0..head.min(self.h) {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                self.am[i] = (255.0 * corner_cover(x, y, 0, 0, self.w, head, rad, 0)).round() as u8;
            }
        }
    }

    /// A line with round ends, `rad` thick on each side of the centre line.
    fn capsule(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rad: f32, col: u32) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for y in (y0.min(y1) - rad - 1.0) as i32..=(y0.max(y1) + rad + 1.0) as i32 {
            for x in (x0.min(x1) - rad - 1.0) as i32..=(x0.max(x1) + rad + 1.0) as i32 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0);
                let d = ((px - x0 - t * dx).powi(2) + (py - y0 - t * dy).powi(2)).sqrt();
                self.put(x, y, col, (rad - d + 0.5).clamp(0.0, 1.0), false);
            }
        }
    }

    /// A circle outline of radius `r` (to the middle of the stroke) and stroke width `sw`.
    fn ring(&mut self, cx: f32, cy: f32, r: f32, sw: f32, col: u32) {
        let reach = r + sw;
        for y in (cy - reach - 1.0) as i32..=(cy + reach + 1.0) as i32 {
            for x in (cx - reach - 1.0) as i32..=(cx + reach + 1.0) as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                self.put(x, y, col, (sw / 2.0 - (d - r).abs() + 0.5).clamp(0.0, 1.0), false);
            }
        }
    }
}

fn render(client_h: i32) -> Option<(i32, i32, Vec<u32>)> {
    let theme = *THEME.lock().unwrap();
    unsafe {
        let (title, lines, sel, total, first, win, status, hint, foot_keys) = {
            let m = MENU.lock().unwrap();
            let glow = |r: &Row| matches!(r, Row::Action(32)) && TRACKED.load(Ordering::Relaxed);
            let line = |r: &Row, is_sel: bool| match r {
                Row::Search => (is_sel, String::new(), Tail::Field(false), false),
                &Row::Action(i) if let Some((at, n)) = slider(i) => {
                    let l = row_label(&m, r);
                    let (name, value) = l.rsplit_once(": ").map_or((l.clone(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
                    (is_sel, name, Tail::Slider(value, at, n), false)
                }
                _ => {
                    let (l, t) = row_view(row_label(&m, r));
                    (is_sel, l, t, glow(r))
                }
            };
            if let Some(s) = &m.search && let Some(command) = s.command {
                let hint = match command {
                    200 => tr("Enter X Y Z separated by spaces, then press Enter"),
                    201 => tr("Enter the slot number followed by its name"),
                    204 => tr("Enter a location ID, name, district, region, or category"),
                    207 => if crate::lang::is_pt() { "Digite o nome da arma (PT-BR ou EN)" } else { "Enter weapon name (PT-BR or EN)" },
                    208 | 209 => tr("Enter a name for the weapon set"),
                    211 => tr("Enter NPC number and freeze, unfreeze, flee, or attack"),
                    212 => tr("Enter a scenario name or hash, optionally prefixed by NPC number"),
                    223 => tr("Enter a loadout name (e.g. lo_...) or 0xHEX hash"),
                    224 => tr("Enter a name to save your current weapons and attachments"),
                    225 => tr("Enter a kit name from weapon-kits.txt"),
                    _ => tr("Enter the exact name shown in the vehicle catalog"),
                };
                (row_label(&m, &Row::Action(command)), vec![(false, s.text.clone(), Tail::Field(true), false)], 0, 1, 0, 1, m.status.clone(), hint.to_string(), 0)
            } else if let Some(s) = &m.search {
                let win = ROWS - 1;
                let first = s.sel.saturating_sub(win / 2).min(s.hits.len().saturating_sub(win));
                let mut lines = vec![(false, s.text.clone(), Tail::Field(true), false)];
                lines.extend(s.hits.iter().enumerate().skip(first).take(win).filter_map(|(i, &h)| {
                    let f = m.index.get(h)?;
                    let (sel, l, t, g) = line(&f.row, i == s.sel);
                    Some((sel, format!("{l}  \u{00b7} {}", section_name(f.section)), t, g))
                }));
                if s.hits.is_empty() && !s.text.trim().is_empty() {
                    lines.push((false, tr("Nothing matches. Try wanted, car, teleport").into(), Tail::None, false));
                }
                let hint = s.hits.get(s.sel).and_then(|&h| m.index.get(h)).map_or("", |f| help(&m, &f.row));
                let hint = if s.text.is_empty() { tr("Type a few letters: wanted, god, car, teleport, cash") } else { hint };
                (tr("Search").to_string(), lines, s.sel, s.hits.len(), first, win, m.status.clone(), hint.to_string(), 0)
            } else {
                let sel = *m.sel.last().unwrap_or(&0);
                let first = sel.saturating_sub(ROWS / 2).min(m.rows.len().saturating_sub(ROWS));
                let lines: Vec<(bool, String, Tail, bool)> = m.rows.iter().enumerate().skip(first).take(ROWS).map(|(i, r)| line(r, i == sel)).collect();
                let title = match (m.at, m.section) {
                    _ if m.slots => tr(ROOT[7]).to_string(),
                    _ if m.saved => tr(ROOT[89]).to_string(),
                    _ if m.pick.is_some() => match m.pick.unwrap_or(0) % 3 { 0 => tr(ROOT[50]).to_string(), w => format!("{}: {}", tr("Criminal status"), ["Jason", "Lucia"][w - 1]) },
                    (Some(k), _) => std::iter::once(tr(ROOT[k as usize]).to_string()).chain(m.path.iter().map(|p| group_label(p))).collect::<Vec<_>>().join("  /  "),
                    (None, Some(k)) => chain(k).iter().map(|&j| tr(SECTIONS[j].0)).collect::<Vec<_>>().join("  /  "),
                    _ => "Tekila Trainer".to_string(),
                };
                let hint = match m.rows.get(sel) {
                    Some(Row::Leaf(i)) if m.at == Some(Kind::Vehicle) => m.cats[Kind::Vehicle as usize]
                        .get(*i)
                        .map(|e| if e.display.is_some() { format!("{}  ·  {:#x}", e.name, e.hash) } else { format!("{:#x}", e.hash) })
                        .unwrap_or_default(),
                    Some(r) => help(&m, r).to_string(),
                    None => String::new(),
                };
                let keys = if matches!(m.rows.get(sel), Some(&Row::Action(i)) if m.at.is_none() && slider(i).is_some()) { 2 } else { 1 };
                (title, lines, sel, m.rows.len(), first, ROWS, m.status.clone(), hint, keys)
            }
        };
        let toast = {
            let mut t = TOAST.lock().unwrap();
            if t.as_ref().is_none_or(|(s, _)| *s != status) {
                *t = Some((status.clone(), std::time::Instant::now()));
            }
            t.as_ref().filter(|(s, at)| !s.is_empty() && (s == "working..." || at.elapsed().as_secs() < 4)).map(|(s, _)| s.clone())
        };

        let k = (client_h as f32 / 1080.0).clamp(0.7, 2.5);
        let s = |v: i32| (v as f32 * k).round() as i32;
        let pw = s(446);
        let (head, bar, rh, foot, gap, toast_h) = (banner_height(pw).unwrap_or(s(96)), s(42), s(36), s(36), s(8), s(44));
        let hint_h = if hint.is_empty() { 0 } else { s(36) };
        let rows_h = rh * (lines.len().max(1) as i32) + hint_h;
        let list_h = rows_h - hint_h;
        let panel_h = head + bar + rows_h + foot;
        let (w, hh) = (pw, panel_h + gap + toast_h);

        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -hh;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old_bmp = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * hh) as usize);
        let mut a_map = vec![0u8; (w * hh) as usize];

        // Minimal glass look: one graphite sheet with soft rounded corners, hairline separators and
        // a single accent colour (the theme's cyan). Every shape is antialiased by `Glass`.
        let white = 0xffffff;
        let line_col = mix_rgb(theme.panel, white, 0.08);
        let border_col = mix_rgb(theme.panel, white, 0.13);
        let raised = |f: f32| mix_rgb(theme.row, white, f);
        let rad = s(14);
        let scroll_w = if total > win { s(6) } else { 0 };
        let pad = s(22);
        let banner;
        {
            let mut g = Glass { px: &mut *px, am: &mut a_map, w, h: hh };
            banner = draw_banner(g.px, w, theme.bar);
            if !banner {
                g.fill_h(0, 0, w, head, theme.cyan, theme.magenta);
            }
            g.mask_head(head, rad);

            // Sheet: a 1 px border, then the glass inside it.
            g.rrect(0, head, w, panel_h, 0, rad, border_col, 0.95, false);
            g.rrect(1, head, w - 1, panel_h - 1, 0, rad - 1, theme.row, 0.86, true);
            // Header.
            g.rrect(1, head, w - 1, head + bar, 0, 0, theme.bar, 0.93, true);
            g.rrect(1, head + bar - 1, w - 1, head + bar, 0, 0, line_col, 1.0, true);
            let dot = s(6);
            let (dx, dy) = (pad, head + (bar - dot) / 2);
            g.rrect(dx, dy, dx + dot, dy + dot, dot / 2, dot / 2, theme.cyan, 1.0, false);

            for (i, (is_sel, _, tail, glow)) in lines.iter().enumerate() {
                let y = head + bar + rh * i as i32;
                let right = w - pad - scroll_w;
                if !matches!(tail, Tail::Field(_)) && (*is_sel || *glow) {
                    let (fill, mark) = if *is_sel { (raised(0.075), theme.cyan) } else { (mix_rgb(theme.row, theme.magenta, 0.2), theme.magenta) };
                    let (l, r) = (s(8), w - s(8) - scroll_w);
                    g.rrect(l, y + s(2), r, y + rh - s(2), s(8), s(8), fill, 0.93, true);
                    let mw = s(3).max(2);
                    g.rrect(l, y + s(10), l + mw, y + rh - s(10), mw / 2, mw / 2, mark, 1.0, false);
                }
                match tail {
                    Tail::Toggle(on) => {
                        let (sw, sh) = (s(34), s(18));
                        let (l, t) = (right - sw, y + (rh - sh) / 2);
                        let track = if *on { theme.cyan } else { raised(if *is_sel { 0.24 } else { 0.15 }) };
                        g.rrect(l, t, l + sw, t + sh, sh / 2, sh / 2, track, 1.0, false);
                        let kd = sh - s(6);
                        let kx = if *on { l + sw - s(3) - kd } else { l + s(3) };
                        let knob = if *on { white } else if *is_sel { 0xd6d8e0 } else { theme.dim };
                        g.rrect(kx, t + s(3), kx + kd, t + s(3) + kd, kd / 2, kd / 2, knob, 1.0, false);
                    }
                    Tail::Slider(_, at, n) => {
                        let bx = right - s(SLIDER_VALUE) - s(10) - s(SLIDER_BAR);
                        let (bw, th) = (s(SLIDER_BAR), s(4).max(2));
                        let ty = y + (rh - th) / 2;
                        g.rrect(bx, ty, bx + bw, ty + th, th / 2, th / 2, raised(0.16), 1.0, false);
                        if let Some(at) = at {
                            let f = if *n > 1 { *at as f32 / (*n - 1) as f32 } else { 1.0 };
                            let kx = bx + (bw as f32 * f.clamp(0.0, 1.0)).round() as i32;
                            g.rrect(bx, ty, kx.max(bx + th), ty + th, th / 2, th / 2, theme.cyan, 1.0, false);
                            let kd = s(12);
                            let knob = if *is_sel { white } else { theme.cyan };
                            g.rrect(kx - kd / 2, y + (rh - kd) / 2, kx - kd / 2 + kd, y + (rh - kd) / 2 + kd, kd / 2, kd / 2, knob, 1.0, false);
                        }
                    }
                    Tail::Field(typing) => {
                        let active = *typing || *is_sel;
                        let (bl, bt, br, bb) = (s(10), y + s(4), w - s(10) - scroll_w, y + rh - s(4));
                        let edge = if *typing { theme.cyan } else if active { mix_rgb(theme.cyan, theme.panel, 0.45) } else { border_col };
                        let bw = if *typing { s(2).max(1) } else { 1 };
                        let r = s(9);
                        g.rrect(bl, bt, br, bb, r, r, edge, 1.0, false);
                        g.rrect(bl + bw, bt + bw, br - bw, bb - bw, r - bw, r - bw, raised(if active { 0.07 } else { 0.035 }), 1.0, true);
                        let (cx, cy, rr) = ((bl + s(20)) as f32, (y + rh / 2 - s(1)) as f32, s(6) as f32);
                        let ring = if active { theme.cyan } else { theme.dim };
                        g.ring(cx, cy, rr, s(2).max(1) as f32, ring);
                        let o = rr * 0.72;
                        g.capsule(cx + o, cy + o, cx + o + s(4) as f32, cy + o + s(4) as f32, s(1).max(1) as f32, ring);
                    }
                    _ => {}
                }
            }
            if total > win {
                let (top, bottom) = (head + bar + s(6), head + bar + list_h - s(6));
                let track_h = (bottom - top).max(1);
                let th = (track_h as usize * win / total).max(s(20) as usize) as i32;
                let ty = top + ((track_h - th) as usize * first / (total - win).max(1)) as i32;
                let (l, r) = (w - s(7), w - s(4));
                g.rrect(l, top, r, bottom, (r - l) / 2, (r - l) / 2, raised(0.07), 1.0, true);
                g.rrect(l, ty, r, ty + th, (r - l) / 2, (r - l) / 2, theme.cyan, 0.9, false);
            }
            if hint_h > 0 {
                let ht = head + bar + list_h;
                g.rrect(1, ht, w - 1, head + bar + rows_h, 0, 0, theme.panel, 0.9, true);
                g.rrect(1, ht, w - 1, ht + 1, 0, 0, line_col, 1.0, true);
            }
            let ft = head + bar + rows_h;
            g.rrect(1, ft, w - 1, panel_h - 1, 0, rad - 1, theme.bar, 0.95, true);
            g.rrect(1, ft, w - 1, ft + 1, 0, 0, line_col, 1.0, true);

            if toast.is_some() {
                let tt = panel_h + gap;
                let r = s(12);
                g.rrect(0, tt, w, hh, r, r, border_col, 0.95, false);
                g.rrect(1, tt + 1, w - 1, hh - 1, r - 1, r - 1, theme.panel, 0.94, true);
                let mw = s(3).max(2);
                g.rrect(s(12), tt + s(12), s(12) + mw, hh - s(12), mw / 2, mw / 2, theme.cyan, 1.0, false);
            }
        }

        let bgr = |c: u32| ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff);
        let font = |size: i32, weight: i32, italic: bool, face: &'static str| { let face = crate::lang::font(face); CreateFontW(-s(size), 0, 0, 0, weight, italic as u32, 0, 0, DEFAULT_CHARSET as u32, 0, 0, crate::lang::font_quality(), 0, wide(face).as_ptr()) };
        let f_title = font(40, 800, false, "Segoe UI Black");
        let f_bar = font(14, 700, false, "Segoe UI");
        let f_row = font(18, 400, false, "Segoe UI");
        let f_row_sel = font(18, 600, false, "Segoe UI");
        let f_small = font(12, 600, false, "Segoe UI");
        let f_foot = font(13, 400, false, "Segoe UI");
        let f_arrow = font(24, 400, false, "Segoe UI");
        SetBkMode(dc, TRANSPARENT as i32);
        let text = |s_: &str, mut r: RECT, col: u32, f: HFONT, fmt: u32| {
            let t = wide(s_);
            SelectObject(dc, f);
            SetTextColor(dc, bgr(col));
            DrawTextW(dc, t.as_ptr(), (t.len() - 1) as i32, &mut r, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        };
        let rect = |l: i32, t: i32, r: i32, b: i32| RECT { left: l, top: t, right: r, bottom: b };
        let fg_main = 0xe6e7ee;
        if !banner {
            text("TEKILA TRAINER", rect(0, 0, w, head), white, f_title, DT_CENTER);
        }
        let counter = format!("{} / {}", (sel + 1).min(total), total);
        text(&title.to_uppercase(), rect(pad + s(14), head, w - pad - s(80), head + bar), 0xf2f3f7, f_bar, DT_LEFT);
        text(&counter, rect(w - pad - s(80), head, w - pad, head + bar), theme.dim, f_small, DT_RIGHT);
        for (i, (is_sel, l, tail, glow)) in lines.iter().enumerate() {
            let y = head + bar + rh * i as i32;
            let (fg, dim, f) = if *is_sel { (white, 0xc9ccd8, f_row_sel) } else if *glow { (white, 0xffc4dc, f_row) } else { (fg_main, theme.dim, f_row) };
            let right = w - pad - scroll_w;
            let mut label_end = right;
            match tail {
                Tail::Toggle(on) => {
                    let l = right - s(34);
                    text(if *on { tr("ON") } else { tr("OFF") }, rect(l - s(44), y, l - s(8), y + rh), if *on { theme.cyan } else { dim }, f_small, DT_RIGHT);
                    label_end = l - s(50);
                }
                Tail::More(n) => {
                    text("\u{203a}", rect(right - s(16), y - s(2), right, y + rh - s(2)), if *is_sel { white } else { theme.dim }, f_arrow, DT_RIGHT);
                    if let Some(n) = n {
                        text(&n.to_string(), rect(right - s(90), y, right - s(22), y + rh), dim, f_small, DT_RIGHT);
                    }
                    label_end = right - s(96);
                }
                Tail::Field(typing) => {
                    let active = *typing || *is_sel;
                    let (bl, br_) = (s(10), w - s(10) - scroll_w);
                    let tx = bl + s(38);
                    if *typing {
                        text(&format!("{l}|"), rect(tx, y, br_ - s(12), y + rh), white, f_row, DT_LEFT);
                    } else {
                        text(tr("type to find anything, e.g. wanted"), rect(tx, y, br_ - s(56), y + rh), theme.dim, f_foot, DT_LEFT);
                        text("Tab", rect(br_ - s(52), y, br_ - s(14), y + rh), if active { theme.cyan } else { theme.dim }, f_small, DT_RIGHT);
                    }
                    continue;
                }
                Tail::Slider(v, ..) => {
                    let vr = rect(right - s(SLIDER_VALUE), y, right, y + rh);
                    if *is_sel {
                        text(&format!("\u{2039} {v} \u{203a}"), vr, white, f_small, DT_RIGHT);
                    } else {
                        text(v, vr, 0xc9ccd8, f_small, DT_RIGHT);
                    }
                    label_end = right - s(SLIDER_VALUE) - s(20) - s(SLIDER_BAR);
                }
                Tail::None => {}
            }
            text(l, rect(pad, y, label_end, y + rh), fg, f, DT_LEFT);
        }
        if hint_h > 0 {
            text(&hint, rect(pad, head + bar + list_h, w - pad, head + bar + rows_h), 0xa9adbb, f_foot, DT_LEFT);
        }
        let close = key_name(KEY_OPEN.load(Ordering::Relaxed));
        let keys = match foot_keys {
            1 | 2 if crate::padmenu::active() => format!("\u{2191}\u{2193} {}   \u{2190}\u{2192} {}   A {}   B {}   Y {}   RB + \u{2190} {}", tr("Move"), tr("Change"), tr("Select"), tr("Back"), tr("Search"), tr("Close")),
            2 => format!("\u{2191}\u{2193} {}   \u{2190}\u{2192} {}   Bksp {}   Tab {}   {close} {}", tr("Move"), tr("Change"), tr("Back"), tr("Search"), tr("Close")),
            1 => format!("\u{2191}\u{2193} {}   \u{2192} {}   \u{2190} {}   Tab {}   {close} {}", tr("Move"), tr("Select"), tr("Back"), tr("Search"), tr("Close")),
            _ => format!("{}   \u{2191}\u{2193} {}   Enter {}   Esc {}", tr("Type to search"), tr("Move"), tr("Run"), tr("Cancel")),
        };
        text(&keys, rect(s(10), head + bar + rows_h, w - s(10), panel_h), theme.dim, f_foot, DT_CENTER);
        if let Some(t) = &toast {
            text(t, rect(s(26), panel_h + gap, w - pad, hh), 0xf4f4fa, f_row, DT_LEFT);
        }
        GdiFlush();
        for f in [f_title, f_bar, f_row, f_row_sel, f_small, f_foot, f_arrow] {
            DeleteObject(f);
        }

        for (p, &a) in px.iter_mut().zip(&a_map) {
            let m = |sh: u32| (((*p >> sh) & 0xff) * a as u32 / 255) << sh;
            *p = ((a as u32) << 24) | m(16) | m(8) | m(0);
        }

        let out = px.to_vec();
        SelectObject(dc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        Some((w, hh, out))
    }
}

const SLIDER_VALUE: i32 = 118;
const SLIDER_BAR: i32 = 64;

/// The banner is one picture for as long as it is up (six seconds for a prompt, three for a toast),
/// but the overlay window ticks every 50 ms: rendering it anew each tick was a device context, three
/// fonts, two bitmaps and an UpdateLayeredWindow twenty times a second, which the game feels as a
/// hitch the moment a prompt appears. Painted once per text, key set and height instead, and `draw`
/// uploads it again only when the picture or its place on screen changed.
fn render_prompt(client_h: i32, text: &str, keys: bool) -> Option<(i32, i32, Arc<Vec<u32>>)> {
    static FRAME: Mutex<Option<(String, bool, i32, Option<(i32, i32, Arc<Vec<u32>>)>)>> = Mutex::new(None);
    let id = format!("{text}\u{1}{}\u{1}{}\u{1}{}", KEY_ACT.load(Ordering::Relaxed), KEY_OPEN.load(Ordering::Relaxed), crate::lang::code());
    let mut frame = FRAME.lock().unwrap();
    if let Some((t, k, h, f)) = frame.as_ref() && *t == id && *k == keys && *h == client_h && f.is_some() {
        return f.clone();
    }
    let f = paint_prompt(client_h, text, keys).map(|(w, h, px)| (w, h, Arc::new(px)));
    *frame = Some((id, keys, client_h, f.clone()));
    f
}

fn paint_prompt(client_h: i32, text: &str, keys: bool) -> Option<(i32, i32, Vec<u32>)> {
    unsafe {
        let k = (client_h as f32 / 1080.0).clamp(0.7, 2.5);
        let s = |v: i32| (v as f32 * k).round() as i32;
        let (w, h) = (s(if keys { 470 } else { 380 }), s(52));
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                px[(y * w + x) as usize] = if x < s(5) {
                    let f = y as f32 / h as f32;
                    let mix = |a: u32, b: u32| (a as f32 + (b as f32 - a as f32) * f) as u32;
                    let ch = |sh: u32| mix((MAGENTA >> sh) & 0xff, (ORANGE >> sh) & 0xff) << sh;
                    ch(16) | ch(8) | ch(0)
                } else {
                    PANEL
                };
            }
        }
        let badges = [(RECT { left: w - s(206), top: s(14), right: w - s(170), bottom: h - s(14) }, key_name(KEY_ACT.load(Ordering::Relaxed)), tr("do it")), (RECT { left: w - s(104), top: s(14), right: w - s(68), bottom: h - s(14) }, key_name(KEY_OPEN.load(Ordering::Relaxed)), tr("menu"))];
        if keys {
            let br = CreateSolidBrush(0x00f4_f4f4);
            let pen = CreatePen(PS_NULL, 0, 0);
            let (ob, op) = (SelectObject(dc, br), SelectObject(dc, pen));
            for (b, ..) in &badges {
                RoundRect(dc, b.left, b.top, b.right, b.bottom, s(8), s(8));
            }
            SelectObject(dc, ob);
            SelectObject(dc, op);
            DeleteObject(br);
            DeleteObject(pen);
        }
        SetBkMode(dc, TRANSPARENT as i32);
        let font = |size: i32, weight: i32| CreateFontW(-s(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, crate::lang::font_quality(), 0, wide(crate::lang::font("Segoe UI")).as_ptr());
        let (fk, ft) = (font(16, 800), font(18, 600));
        let draw_text = |t: &str, mut r: RECT, col: u32, f: HFONT, fmt: u32| {
            let t = wide(t);
            SelectObject(dc, f);
            SetTextColor(dc, col);
            DrawTextW(dc, t.as_ptr(), (t.len() - 1) as i32, &mut r, fmt | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        };
        let fs = font(14, 600);
        if keys {
            for (b, key, what) in &badges {
                draw_text(key, *b, 0x0014_1010, fk, DT_CENTER);
                draw_text(what, RECT { left: b.right + s(6), top: 0, right: b.right + s(64), bottom: h }, 0x00b0_aaaa, fs, DT_LEFT);
            }
        }
        draw_text(text, RECT { left: s(22), top: 0, right: if keys { w - s(214) } else { w - s(14) }, bottom: h }, 0x00f4_f0f0, ft, DT_LEFT);
        GdiFlush();
        DeleteObject(fk);
        DeleteObject(ft);
        DeleteObject(fs);
        for y in 0..h {
            for x in 0..w {
                let p = &mut px[(y * w + x) as usize];
                let a: u32 = if x < s(5) { 255 } else { 232 };
                let m = |sh: u32| (((*p >> sh) & 0xff) * a / 255) << sh;
                *p = (a << 24) | m(16) | m(8) | m(0);
            }
        }
        let out = px.to_vec();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        Some((w, h, out))
    }
}

fn dial_colour(f: f32) -> u32 {
    let stops = [(0.0, CYAN), (0.4, MAGENTA), (0.7, HOT_PINK), (1.0, ORANGE)];
    let k = stops.windows(2).position(|w| f <= w[1].0).unwrap_or(2);
    let ((f0, a), (f1, b)) = (stops[k], stops[k + 1]);
    let t = ((f - f0) / (f1 - f0)).clamp(0.0, 1.0);
    let ch = |sh: u32| (((a >> sh) & 0xff) as f32 + (((b >> sh) & 0xff) as f32 - ((a >> sh) & 0xff) as f32) * t) as u32 & 0xff;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// What is the same on every tick at one size: the distance of every pixel from the centre, its
/// angle as a fraction of the dial and the dial colour there. A hypot, an atan2 and two colour
/// mixes per pixel were most of the gauge's cost per tick; they are worked out once per size and kept.
struct Dial {
    w: i32,
    r0: f32,
    r: Vec<f32>,
    f: Vec<f32>,
    col: Vec<u32>,
}

fn dial(w: i32) -> std::sync::Arc<Dial> {
    static KEPT: Mutex<Vec<std::sync::Arc<Dial>>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap();
    if let Some(d) = kept.iter().find(|d| d.w == w) {
        return d.clone();
    }
    let (cx, cy, r0) = (w as f32 / 2.0, w as f32 / 2.0, w as f32 / 2.0 - 1.0);
    let mut d = Dial { w, r0, r: vec![0.0; (w * w) as usize], f: vec![0.0; (w * w) as usize], col: vec![0; (w * w) as usize] };
    for y in 0..w {
        for x in 0..w {
            let (dx, dy) = (x as f32 + 0.5 - cx, cy - (y as f32 + 0.5));
            let i = (y * w + x) as usize;
            let r = dx.hypot(dy);
            d.r[i] = r;
            if r > r0 + 1.0 {
                continue;
            }
            let mut u = 225.0 - dy.atan2(dx).to_degrees();
            if u < 0.0 {
                u += 360.0;
            }
            let f = u / 270.0;
            d.f[i] = f;
            d.col[i] = if f <= 1.0 { dial_colour(f) } else { MAGENTA };
        }
    }
    let d = std::sync::Arc::new(d);
    if kept.len() >= 4 {
        kept.remove(0);
    }
    kept.push(d.clone());
    d
}

fn speed_unit(cycle: bool) -> (&'static str, f32) {
    static UNIT: AtomicUsize = AtomicUsize::new(0);
    let unit = if cycle { UNIT.fetch_add(1, Ordering::Relaxed).wrapping_add(1) } else { UNIT.load(Ordering::Relaxed) };
    [("km/h", 1.0), ("mph", 1.0 / 1.609344), ("m/s", 1.0 / 3.6)][unit % 3]
}

fn render_gauge(client_h: i32, speed: f32, top: f32, preview: bool) -> Option<(i32, i32, Vec<u32>)> {
    static PEAK_KMH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let speed_kmh = speed.round() as u32;
    let peak = PEAK_KMH.fetch_max(speed_kmh, Ordering::Relaxed).max(speed_kmh);
    static NEEDLE: Mutex<f32> = Mutex::new(0.0);
    let shown = {
        let mut n = NEEDLE.lock().unwrap();
        *n += (speed.clamp(0.0, top) - *n) * 0.3;
        *n
    };
    let cl = if preview {
        crate::toggles::ClusterState {
            fuel: Some(0.72), infinite_fuel: false, rpm: Some(3200.0), max_rpm: 7000.0,
            gear: 3, engine_health: 0.92, tank_health: 0.96, engine_on: true,
            door_open: false, ind_left: false, ind_right: false, hazards: false,
            lights_auto: true, lights_on: true, high_beam: false, nitrous: false, nitrous_level: Some(0.68),
        }
    } else {
        crate::toggles::cluster()
    };
    let redline_rpm = cl.max_rpm.clamp(4500.0, 14000.0);
    let rpm_top_k = ((redline_rpm / 1000.0).ceil() as i32).clamp(6, 12);
    let rpm_top = rpm_top_k as f32 * 1000.0;
    let rpm_val = cl.rpm.unwrap_or(0.0).max(0.0);
    static RPM_NEEDLE: Mutex<f32> = Mutex::new(0.0);
    let rpm_shown = {
        let mut rn = RPM_NEEDLE.lock().unwrap();
        let target = if cl.rpm.is_some() { rpm_val.clamp(0.0, rpm_top) } else { 0.0 };
        if (target - *rn).abs() > rpm_top * 0.55 {
            *rn = target;
        } else {
            *rn += (target - *rn) * 0.38;
        }
        *rn
    };
    let rpm_needle = (rpm_shown / rpm_top).clamp(0.0, 1.0);
    let redline_frac = ((redline_rpm * 0.85) / rpm_top).clamp(0.72, 0.90);
    let near_redline = cl.engine_on && cl.rpm.is_some() && rpm_val >= redline_rpm * 0.88;

    static FUEL_SHOWN: Mutex<f32> = Mutex::new(1.0);
    let fuel_shown = cl.fuel.map(|f| {
        let mut s_f = FUEL_SHOWN.lock().unwrap();
        if (*s_f - f).abs() > 0.35 {
            *s_f = f;
        } else {
            *s_f += (f - *s_f) * 0.25;
        }
        s_f.clamp(0.0, 1.0)
    });
    let blink = (unsafe { GetTickCount64() } / 380) % 2 == 0;
    let pt = crate::lang::code().starts_with("pt");

    if !preview && crate::speedo::style_idx() != 0 {
        let (unit, unit_ratio) = speed_unit(false);
        let input = crate::speedo::SpeedoInput {
            client_h,
            speed_display: speed * unit_ratio,
            speed_kmh: speed,
            top_kmh: top,
            shown_kmh: shown,
            unit,
            unit_ratio,
            rpm_val,
            rpm_shown,
            rpm_top,
            rpm_top_k,
            redline_frac,
            near_redline,
            fuel_shown,
            cl,
            radio: crate::media::hud_info(),
            blink,
            pt,
        };
        return crate::speedo::render_variant(&input);
    }

    let k = (client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(386.0).round() as i32;
    let top_h = s(36.0).round() as i32;
    let dial_d = s(202.0).round() as i32;
    let dial_x = s(14.0).round() as i32;
    let dial_y = top_h + s(4.0).round() as i32;
    let rpm_d = s(146.0).round() as i32;
    let rpm_x = w - rpm_d - s(14.0).round() as i32;
    let rpm_y = dial_y + s(38.0).round() as i32;
    let bot_y = dial_y + dial_d + s(4.0).round() as i32;
    let bot_h = s(48.0).round() as i32;
    let total_h = bot_y + bot_h + s(4.0).round() as i32;

    let d = dial(dial_d);
    let rd = dial(rpm_d);
    let (cx, cy, r0) = (dial_x as f32 + dial_d as f32 / 2.0, dial_y as f32 + dial_d as f32 / 2.0, d.r0);
    let (rcx, rcy, rr0) = (rpm_x as f32 + rpm_d as f32 / 2.0, rpm_y as f32 + rpm_d as f32 / 2.0, rd.r0);
    let step = if top <= 260.0 { 20.0 } else { 40.0 };
    let ang = |f: f32| (225.0 - 270.0 * f).to_radians();
    let at = |f: f32, r: f32| (cx + r * ang(f).cos(), cy - r * ang(f).sin());
    let rat = |f: f32, r: f32| (rcx + r * ang(f).cos(), rcy - r * ang(f).sin());

    let (gear_text, gear_col, gear_border): (String, u32, u32) = match cl.gear {
        crate::toggles::GEAR_PARK => ("P".into(), 0xffd23f, 0xffd23f),
        crate::toggles::GEAR_REVERSE => ("R".into(), 0xff3b6b, 0xff2455),
        crate::toggles::GEAR_NEUTRAL => ("N".into(), 0x00e5ff, 0x00e5ff),
        g @ 1..=12 => {
            if near_redline && blink {
                (g.to_string(), 0xff2455, 0xff2455)
            } else if near_redline {
                (g.to_string(), 0xff7b3b, 0xff2455)
            } else {
                (g.to_string(), 0xffffff, 0x5c44a8)
            }
        }
        _ => ("-".into(), DIM, 0x342857),
    };

    let mut cover = vec![0u32; (w * total_h) as usize];
    let pad_x = s(12.0);
    let col_gap = s(10.0);
    let col_w = (w as f32 - pad_x * 2.0 - col_gap * 2.0) / 3.0;
    let c0_l = pad_x;
    let c0_r = c0_l + col_w;
    let c1_l = c0_r + col_gap;
    let c1_r = c1_l + col_w;
    let c2_l = c1_r + col_gap;
    let c2_r = w as f32 - pad_x;
    let eng_pct = (cl.engine_health * 100.0).clamp(0.0, 100.0).round() as u32;
    let ltx = w as f32 * 0.72;
    let ty = top_h as f32 * 0.52;
    let gear_bx0 = rcx - s(17.0);
    let gear_bx1 = rcx + s(17.0);
    let gear_by0 = rcy + rr0 * 0.24;
    let gear_by1 = rcy + rr0 * 0.70;
    let gear_cy = (gear_by0 + gear_by1) * 0.5;

    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -total_h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00ff_ffff);
        let font = |size: f32, weight: i32| CreateFontW(-(s(size).round() as i32), 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, ANTIALIASED_QUALITY as u32, 0, wide("Segoe UI").as_ptr());
        let (big, gear_f, small, tiny, micro) = (font(40.0, 800), font(20.0, 800), font(11.5, 600), font(10.5, 700), font(9.5, 700));
        let put = |t: &str, x: f32, y: f32, f: HFONT| {
            let t = wide(t);
            SelectObject(dc, f);
            let mut r = RECT { left: (x - s(64.0)) as i32, top: (y - s(26.0)) as i32, right: (x + s(64.0)) as i32, bottom: (y + s(26.0)) as i32 };
            DrawTextW(dc, t.as_ptr(), (t.len() - 1) as i32, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        };

        // Top AUTO badge letter beside headlights icon when Auto mode is active
        if cl.lights_auto {
            put("A", ltx + s(13.5), ty + s(0.5), tiny);
        }

        // Main Speedometer dial labels
        let mut v = 0.0;
        while v <= top + 0.1 {
            let (x, y) = at(v / top, r0 * 0.62);
            put(&format!("{:.0}", v * speed_unit(false).1), x, y, small);
            v += step * if top >= 320.0 { 2.0 } else { 1.0 };
        }
        let (unit, ratio) = speed_unit(false);
        put(&format!("{:.0}", speed * ratio), cx, cy + r0 * 0.36, big);
        if !cl.engine_on {
            put(if pt { "MOTOR OFF" } else { "ENG OFF" }, cx, cy - r0 * 0.32, tiny);
        } else {
            put(&format!("{} {:.0}", tr("Peak"), peak as f32 * ratio), cx, cy - r0 * 0.33, small);
        }
        put(unit, cx, cy + r0 * 0.63, small);

        // Smaller RPM Tachometer sub-dial labels + live RPM header + Gear badge
        let rpm_hdr = if cl.rpm.is_some() {
            format!("{:.0} RPM", rpm_val)
        } else {
            "RPM --".into()
        };
        put(&rpm_hdr, rcx, dial_y as f32 + s(16.0), tiny);
        let tick_step = if rpm_top_k <= 9 { 1 } else { 2 };
        let mut rk = 0;
        while rk <= rpm_top_k {
            let rf = rk as f32 / rpm_top_k as f32;
            let (rx, ry) = rat(rf, rr0 * 0.60);
            put(&rk.to_string(), rx, ry, micro);
            rk += tick_step;
        }
        put("x1000", rcx, rcy - rr0 * 0.27, micro);
        put(&gear_text, rcx, gear_cy, gear_f);

        // Bottom integrated telemetry text: Fuel (left) + Nitro (center) + Engine health (right)
        SelectObject(dc, micro);
        let fuel_lbl = wide(if pt { "COMB." } else { "FUEL" });
        let mut rl = RECT {
            left: (c0_l + s(13.0)) as i32,
            top: bot_y + s(5.0).round() as i32,
            right: (c0_r - s(30.0)) as i32,
            bottom: bot_y + s(21.0).round() as i32,
        };
        DrawTextW(dc, fuel_lbl.as_ptr(), (fuel_lbl.len() - 1) as i32, &mut rl, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

        let fuel_pct_s = match fuel_shown {
            Some(frac) if cl.infinite_fuel => format!("∞{}%", (frac * 100.0).round() as u32),
            Some(frac) => format!("{}%", (frac * 100.0).round() as u32),
            None => "--".into(),
        };
        let fp_w = wide(&fuel_pct_s);
        let mut rfp = RECT {
            left: (c0_l + s(42.0)) as i32,
            top: bot_y + s(5.0).round() as i32,
            right: c0_r as i32,
            bottom: bot_y + s(21.0).round() as i32,
        };
        DrawTextW(dc, fp_w.as_ptr(), (fp_w.len() - 1) as i32, &mut rfp, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

        let nos_lbl = wide("NITRO");
        let mut rnl = RECT {
            left: (c1_l + s(12.0)) as i32,
            top: bot_y + s(5.0).round() as i32,
            right: (c1_r - s(26.0)) as i32,
            bottom: bot_y + s(21.0).round() as i32,
        };
        DrawTextW(dc, nos_lbl.as_ptr(), (nos_lbl.len() - 1) as i32, &mut rnl, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

        let nos_pct_s = if cl.nitrous {
            "∞".into()
        } else if let Some(nf) = cl.nitrous_level {
            format!("{}%", (nf * 100.0).clamp(0.0, 100.0).round() as u32)
        } else {
            "--".into()
        };
        let np_w = wide(&nos_pct_s);
        let mut rnp = RECT {
            left: (c1_l + s(44.0)) as i32,
            top: bot_y + s(5.0).round() as i32,
            right: c1_r as i32,
            bottom: bot_y + s(21.0).round() as i32,
        };
        DrawTextW(dc, np_w.as_ptr(), (np_w.len() - 1) as i32, &mut rnp, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

        let eng_lbl = wide(if pt { "MOTOR" } else { "ENG" });
        let mut rel = RECT {
            left: (c2_l + s(12.0)) as i32,
            top: bot_y + s(5.0).round() as i32,
            right: (c2_r - s(28.0)) as i32,
            bottom: bot_y + s(21.0).round() as i32,
        };
        DrawTextW(dc, eng_lbl.as_ptr(), (eng_lbl.len() - 1) as i32, &mut rel, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

        let eng_right_s = if cl.engine_on { format!("{eng_pct}%") } else { "OFF".into() };
        let eng_pct_w = wide(&eng_right_s);
        let mut rep = RECT {
            left: (c2_l + s(44.0)) as i32,
            top: bot_y + s(5.0).round() as i32,
            right: c2_r as i32,
            bottom: bot_y + s(21.0).round() as i32,
        };
        DrawTextW(dc, eng_pct_w.as_ptr(), (eng_pct_w.len() - 1) as i32, &mut rep, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

        GdiFlush();
        let n = cover.len();
        cover.copy_from_slice(std::slice::from_raw_parts(bits as *const u32, n));
        SelectObject(dc, old);
        DeleteObject(big);
        DeleteObject(gear_f);
        DeleteObject(small);
        DeleteObject(tiny);
        DeleteObject(micro);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }

    let sdf_rrect = |px_f: f32, py_f: f32, l: f32, t: f32, r: f32, b: f32, rr: f32| -> f32 {
        let cx_r = (l + r) * 0.5;
        let cy_r = (t + b) * 0.5;
        let hw = ((r - l) * 0.5 - rr).max(0.0);
        let hh = ((b - t) * 0.5 - rr).max(0.0);
        let qx = (px_f - cx_r).abs() - hw;
        let qy = (py_f - cy_r).abs() - hh;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rr
    };
    let lerp_col = |c0: u32, c1: u32, t: f32| -> u32 {
        let t = t.clamp(0.0, 1.0);
        let ch = |sh: u32| ((((c0 >> sh) & 0xff) as f32 * (1.0 - t) + ((c1 >> sh) & 0xff) as f32 * t) as u32) << sh;
        ch(16) | ch(8) | ch(0)
    };
    let seg_d = |px_f: f32, py_f: f32, ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let (dx, dy) = (bx - ax, by - ay);
        let l2 = dx * dx + dy * dy;
        let t = if l2 < 1e-5 { 0.0 } else { (((px_f - ax) * dx + (py_f - ay) * dy) / l2).clamp(0.0, 1.0) };
        (px_f - (ax + dx * t)).hypot(py_f - (ay + dy * t))
    };

    // Determine live telltale lamp colors
    let lamp_off: u32 = 0x2d244a;
    let left_col = if cl.ind_left && blink { 0x00ff88 } else { lamp_off };
    let right_col = if cl.ind_right && blink { 0x00ff88 } else { lamp_off };
    let left_lit = cl.ind_left && blink;
    let right_lit = cl.ind_right && blink;

    let eng_crit = cl.engine_health < 0.35 || (cl.tank_health < 0.35 && cl.engine_health < 0.90);
    let eng_warn = cl.engine_health < 0.65 || !cl.engine_on;
    let (eng_lamp_col, eng_lamp_lit) = if eng_crit {
        if blink { (0xff2455, true) } else { (0x4a1628, false) }
    } else if eng_warn {
        (0xffb020, true)
    } else {
        (lamp_off, false)
    };
    let (haz_col, haz_lit) = if cl.hazards && blink { (0xff2455, true) } else { (lamp_off, false) };
    let (door_col, door_lit) = if cl.door_open { (0xff9f1c, true) } else { (lamp_off, false) };
    let (light_col, light_lit) = if cl.high_beam {
        (0x38b6ff, true)
    } else if cl.lights_on {
        (0x00e676, true)
    } else if cl.lights_auto {
        if cl.engine_on { (0xffd23f, true) } else { (0xc9a230, false) }
    } else {
        (lamp_off, false)
    };

    // Bottom bar colors
    let fuel_frac = fuel_shown.unwrap_or(0.0);
    let fuel_low = fuel_shown.is_some() && !cl.infinite_fuel && fuel_frac <= 0.20;
    let (f_c0, f_c1, f_txt_col): (u32, u32, u32) = if fuel_shown.is_none() {
        (0x4a4068, 0x605485, DIM)
    } else if fuel_frac > 0.50 || cl.infinite_fuel {
        (0x00e5ff, 0x2ee6a6, 0x00e5ff)
    } else if fuel_frac > 0.20 {
        (0xff7b3b, 0xffbe42, 0xffbe42)
    } else if blink {
        (0xff1e56, 0xff5c8a, 0xff3b6b)
    } else {
        (0x99183a, 0xcc2952, 0xff6b8b)
    };

    let has_nos = cl.nitrous || cl.nitrous_level.is_some();
    let nos_frac = if cl.nitrous { 1.0 } else { cl.nitrous_level.unwrap_or(0.0).clamp(0.0, 1.0) };
    let nos_txt_col = if has_nos { 0x7dd3fc } else { DIM };

    let eng_frac = cl.engine_health.clamp(0.0, 1.0);
    let (e_c0, e_c1, e_txt_col, e_led_col): (u32, u32, u32, u32) = if !cl.engine_on {
        (0x4a3b5c, 0x6b4c5e, 0xff9f1c, 0xff4d6d)
    } else if cl.engine_health >= 0.65 {
        (0x00e5ff, 0x00e676, 0x2ee6a6, 0x00e676)
    } else if cl.engine_health >= 0.35 {
        (0xff7b3b, 0xffb020, 0xffb020, 0xffb020)
    } else if blink {
        (0xff1e56, 0xff4d6d, 0xff3b6b, 0xff2455)
    } else {
        (0x99183a, 0xcc2952, 0xff6b8b, 0x7a1630)
    };

    // Main Speedometer needle geometry
    let needle = shown / top;
    let (nx, ny) = at(needle, r0 * 0.80);
    let (vx, vy) = (nx - cx, -(ny - cy));
    let len2 = (vx * vx + vy * vy).max(1e-4);
    let half = s(2.2) + 0.5;
    let (sx, sy) = ((cx - vx * 0.12).min(nx) - half, (cy + vy * 0.12).min(ny) - half);
    let (ex, ey) = ((cx - vx * 0.12).max(nx) + half, (cy + vy * 0.12).max(ny) + half);
    let (x0, x1) = ((sx.floor() as i32 - 1).max(0), (ex.ceil() as i32 + 1).min(w - 1));
    let (y0, y1) = ((sy.floor() as i32 - 1).max(0), (ey.ceil() as i32 + 1).min(total_h - 1));

    // Smaller RPM Tachometer needle geometry
    let (rnx, rny) = rat(rpm_needle, rr0 * 0.78);
    let (rvx, rvy) = (rnx - rcx, -(rny - rcy));
    let rlen2 = (rvx * rvx + rvy * rvy).max(1e-4);
    let rhalf = s(1.7) + 0.5;
    let (rsx, rsy) = ((rcx - rvx * 0.12).min(rnx) - rhalf, (rcy + rvy * 0.12).min(rny) - rhalf);
    let (rex, rey) = ((rcx - rvx * 0.12).max(rnx) + rhalf, (rcy + rvy * 0.12).max(rny) + rhalf);
    let (rx0, rx1) = ((rsx.floor() as i32 - 1).max(0), (rex.ceil() as i32 + 1).min(w - 1));
    let (ry0, ry1) = ((rsy.floor() as i32 - 1).max(0), (rey.ceil() as i32 + 1).min(total_h - 1));
    let rpm_needle_col = if near_redline { 0xff2455 } else { 0x00e5ff };

    let pod_rad = s(18.0);
    let mut px = vec![0u32; (w * total_h) as usize];

    for y in 0..total_h {
        let py_f = y as f32 + 0.5;
        for x in 0..w {
            let px_f = x as f32 + 0.5;
            let pod_d = sdf_rrect(px_f, py_f, 1.5, 1.5, w as f32 - 1.5, total_h as f32 - 1.5, pod_rad);
            let pod_edge = (0.5 - pod_d).clamp(0.0, 1.0);
            if pod_edge <= 0.0 {
                continue;
            }
            let (mut c, mut a) = (0x0b0718u32, 0.88 * pod_edge);
            let mut over = |col: u32, cov: f32| {
                if cov > 0.0 {
                    let cov = cov.clamp(0.0, 1.0);
                    let mix = |sh: u32| ((((c >> sh) & 0xff) as f32 * (1.0 - cov) + ((col >> sh) & 0xff) as f32 * cov) as u32) << sh;
                    c = mix(16) | mix(8) | mix(0);
                    a = a + (1.0 - a) * cov;
                }
            };

            // Outer Vice Neon rim border (Cyan -> Hot Pink -> Coral Orange)
            let b_cov = (1.0 - (pod_d + s(0.9)).abs() / s(1.3)).clamp(0.0, 1.0) * 0.78 * pod_edge;
            if b_cov > 0.0 {
                let u = (px_f / w as f32).clamp(0.0, 1.0);
                let rim_col = if u < 0.5 {
                    lerp_col(0x00e5ff, HOT_PINK, u * 2.0)
                } else {
                    lerp_col(HOT_PINK, ORANGE, (u - 0.5) * 2.0)
                };
                over(rim_col, b_cov);
            }

            // Subtle header & footer glass dividers
            if (py_f - top_h as f32).abs() < 0.8 && px_f > pad_x && px_f < w as f32 - pad_x {
                over(0x2a2048, 0.7);
            }
            if (py_f - bot_y as f32).abs() < 0.8 && px_f > pad_x && px_f < w as f32 - pad_x {
                over(0x2a2048, 0.7);
            }

            // --- TOP TELLTALE INDICATOR BAR ---
            if y < top_h {
                // 1. Left turn arrow (x ~ 28)
                let lx = s(28.0);
                let l_stem = sdf_rrect(px_f, py_f, lx + s(1.0), ty - s(2.5), lx + s(10.0), ty + s(2.5), s(1.0));
                let l_tri = {
                    let dx = px_f - (lx - s(9.0));
                    let dy = (py_f - ty).abs();
                    if dx >= -0.5 && dx <= s(10.5) { (dy - dx * 0.72).max(-dx).max(dx - s(10.0)) } else { 99.0 }
                };
                let l_cov = (0.6 - l_stem.min(l_tri)).clamp(0.0, 1.0);
                if left_lit {
                    let glow = (1.0 - (px_f - lx).hypot(py_f - ty) / s(16.0)).clamp(0.0, 1.0);
                    over(0x00ff88, glow * glow * 0.30);
                }
                over(left_col, l_cov);

                // 2. Right turn arrow (x ~ w - 28)
                let rx_ = w as f32 - s(28.0);
                let r_stem = sdf_rrect(px_f, py_f, rx_ - s(10.0), ty - s(2.5), rx_ - s(1.0), ty + s(2.5), s(1.0));
                let r_tri = {
                    let dx = (rx_ + s(9.0)) - px_f;
                    let dy = (py_f - ty).abs();
                    if dx >= -0.5 && dx <= s(10.5) { (dy - dx * 0.72).max(-dx).max(dx - s(10.0)) } else { 99.0 }
                };
                let r_cov = (0.6 - r_stem.min(r_tri)).clamp(0.0, 1.0);
                if right_lit {
                    let glow = (1.0 - (px_f - rx_).hypot(py_f - ty) / s(16.0)).clamp(0.0, 1.0);
                    over(0x00ff88, glow * glow * 0.30);
                }
                over(right_col, r_cov);

                // 3. Check Engine icon (x ~ w * 0.27)
                let ex_ = w as f32 * 0.27;
                let e_body = sdf_rrect(px_f, py_f, ex_ - s(7.0), ty - s(4.5), ex_ + s(6.0), ty + s(5.5), s(1.8));
                let e_top = sdf_rrect(px_f, py_f, ex_ - s(3.5), ty - s(7.2), ex_ + s(2.5), ty - s(4.0), s(0.8));
                let e_nose = sdf_rrect(px_f, py_f, ex_ + s(5.5), ty - s(2.5), ex_ + s(9.2), ty + s(3.5), s(1.0));
                let e_tail = sdf_rrect(px_f, py_f, ex_ - s(9.5), ty - s(2.0), ex_ - s(6.5), ty + s(3.0), s(0.8));
                let e_cov = (0.6 - e_body.min(e_top).min(e_nose).min(e_tail)).clamp(0.0, 1.0);
                if eng_lamp_lit {
                    let glow = (1.0 - (px_f - ex_).hypot(py_f - ty) / s(14.0)).clamp(0.0, 1.0);
                    over(eng_lamp_col, glow * glow * 0.32);
                }
                over(eng_lamp_col, e_cov);

                // 4. Hazard warning triangle (x ~ w * 0.42)
                let hx_ = w as f32 * 0.42;
                let h_d = seg_d(px_f, py_f, hx_, ty - s(7.0), hx_ - s(8.0), ty + s(6.5))
                    .min(seg_d(px_f, py_f, hx_, ty - s(7.0), hx_ + s(8.0), ty + s(6.5)))
                    .min(seg_d(px_f, py_f, hx_ - s(8.0), ty + s(6.5), hx_ + s(8.0), ty + s(6.5)));
                let h_bang = seg_d(px_f, py_f, hx_, ty - s(2.2), hx_, ty + s(2.0))
                    .min((px_f - hx_).hypot(py_f - (ty + s(4.3))));
                let h_cov = (s(1.3) - h_d).clamp(0.0, 1.0).max((s(1.1) - h_bang).clamp(0.0, 1.0));
                if haz_lit {
                    let glow = (1.0 - (px_f - hx_).hypot(py_f - ty) / s(14.0)).clamp(0.0, 1.0);
                    over(haz_col, glow * glow * 0.34);
                }
                over(haz_col, h_cov);

                // 5. Door Ajar icon (x ~ w * 0.57)
                let dx_ = w as f32 * 0.57;
                let car_d = sdf_rrect(px_f, py_f, dx_ - s(4.0), ty - s(6.5), dx_ + s(4.0), ty + s(6.5), s(2.5));
                let car_stroke = (s(1.1) - car_d.abs()).clamp(0.0, 1.0);
                let wing_l = (s(1.2) - seg_d(px_f, py_f, dx_ - s(4.0), ty - s(2.0), dx_ - s(9.0), ty + s(2.5))).clamp(0.0, 1.0);
                let wing_r = (s(1.2) - seg_d(px_f, py_f, dx_ + s(4.0), ty - s(2.0), dx_ + s(9.0), ty + s(2.5))).clamp(0.0, 1.0);
                let d_cov = car_stroke.max(wing_l).max(wing_r);
                if door_lit {
                    let glow = (1.0 - (px_f - dx_).hypot(py_f - ty) / s(14.0)).clamp(0.0, 1.0);
                    over(door_col, glow * glow * 0.32);
                }
                over(door_col, d_cov);

                // 6. Headlights / Auto / High-beam icon (x ~ w * 0.72)
                let lamp_d = ((px_f - (ltx + s(2.0))).hypot(py_f - ty) - s(5.2)).max((ltx + s(2.0)) - px_f - s(1.0));
                let lamp_body = (0.6 - lamp_d).clamp(0.0, 1.0);
                let ray_tilt = if cl.high_beam { 0.0 } else { s(2.4) };
                let r1 = seg_d(px_f, py_f, ltx - s(2.5), ty - s(3.8), ltx - s(9.5), ty - s(3.8) + ray_tilt);
                let r2 = seg_d(px_f, py_f, ltx - s(2.5), ty, ltx - s(9.5), ty + ray_tilt);
                let r3 = seg_d(px_f, py_f, ltx - s(2.5), ty + s(3.8), ltx - s(9.5), ty + s(3.8) + ray_tilt);
                let lt_cov = lamp_body.max((s(1.1) - r1.min(r2).min(r3)).clamp(0.0, 1.0));
                if light_lit {
                    let glow = (1.0 - (px_f - ltx).hypot(py_f - ty) / s(14.0)).clamp(0.0, 1.0);
                    over(light_col, glow * glow * 0.32);
                }
                over(light_col, lt_cov);
                if cl.lights_auto {
                    let tc = (cover[(y * w + x) as usize] >> 8 & 0xff) as f32 / 255.0;
                    if tc > 0.0 {
                        let acol = if cl.engine_on { 0xffd23f } else { 0xc9a230 };
                        over(acol, tc);
                    }
                }
            }

            // --- LEFT MAIN SPEEDOMETER DIAL ---
            if y >= dial_y && y < dial_y + dial_d && x >= dial_x && x < dial_x + dial_d {
                let di = ((y - dial_y) * dial_d + (x - dial_x)) as usize;
                let r = d.r[di];
                if r <= r0 + 1.0 {
                    let (dx, dy) = (px_f - cx, cy - py_f);
                    let f = d.f[di];
                    let on_dial = f <= 1.0;
                    let edge = (r0 - r + 0.5).clamp(0.0, 1.0);
                    over(0x0d0920, 0.55 * edge);
                    let band = |lo: f32, hi: f32| ((r - lo + 0.5).min(hi - r + 0.5)).clamp(0.0, 1.0);
                    over(d.col[di], band(r0 - s(3.5), r0 - s(1.2)) * edge);
                    if on_dial {
                        over(if f <= needle { d.col[di] } else { 0x322548 }, band(r0 * 0.83, r0 * 0.88));
                        let along = |stp: f32| {
                            let t = f * top / stp;
                            (t - t.round()).abs() * stp / top * 270f32.to_radians() * r
                        };
                        let tick = |stp: f32, inner: f32, half: f32| (half + 0.5 - along(stp)).clamp(0.0, 1.0) * band(r0 * inner, r0 * 0.88);
                        over(0xf4f0f0, tick(step, 0.74, s(1.3)));
                        over(DIM, tick(step / 2.0, 0.79, s(0.75)));
                    }
                    let tc = (cover[(y * w + x) as usize] >> 8 & 0xff) as f32 / 255.0;
                    if tc > 0.0 {
                        let col = if !cl.engine_on && dy > r0 * 0.15 && dx.abs() < r0 * 0.45 {
                            0xffb020
                        } else if dx.abs() < r0 * 0.40 && dy < -r0 * 0.05 {
                            0xffffff
                        } else {
                            DIM
                        };
                        over(col, tc);
                    }
                    if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                        let t = ((dx * vx + dy * vy) / len2).clamp(-0.12, 1.0);
                        let dist = (dx - vx * t).hypot(dy - vy * t);
                        over(HOT_PINK, (half - dist).clamp(0.0, 1.0));
                    }
                    over(ORANGE, (s(6.0) + 0.5 - r).clamp(0.0, 1.0));
                }
            }

            // --- RIGHT RPM HEADER TEXT ABOVE SUB-DIAL ---
            if y >= dial_y && y < rpm_y && x >= rpm_x - s(10.0) as i32 {
                let tc = (cover[(y * w + x) as usize] >> 8 & 0xff) as f32 / 255.0;
                if tc > 0.0 {
                    let hcol = if near_redline { 0xff3b6b } else if cl.rpm.is_some() { 0x00e5ff } else { DIM };
                    over(hcol, tc);
                }
            }

            // --- RIGHT SMALLER RPM TACHOMETER + GEAR SUB-DIAL ---
            if y >= rpm_y && y < rpm_y + rpm_d && x >= rpm_x && x < rpm_x + rpm_d {
                let rdi = ((y - rpm_y) * rpm_d + (x - rpm_x)) as usize;
                let r = rd.r[rdi];
                if r <= rr0 + 1.0 {
                    let (dx, dy) = (px_f - rcx, rcy - py_f);
                    let f = rd.f[rdi];
                    let on_dial = f <= 1.0;
                    let in_redline = on_dial && f >= redline_frac;
                    let edge = (rr0 - r + 0.5).clamp(0.0, 1.0);
                    over(0x0d0920, 0.58 * edge);
                    let band = |lo: f32, hi: f32| ((r - lo + 0.5).min(hi - r + 0.5)).clamp(0.0, 1.0);
                    let ring_col = if in_redline { 0xff1e56 } else { rd.col[rdi] };
                    over(ring_col, band(rr0 - s(3.0), rr0 - s(1.0)) * edge);
                    if on_dial {
                        let track_col = if f <= rpm_needle {
                            if in_redline { 0xff1e56 } else { lerp_col(0x00e5ff, HOT_PINK, (f / redline_frac).clamp(0.0, 1.0)) }
                        } else if in_redline {
                            0x52152a
                        } else {
                            0x2d2244
                        };
                        over(track_col, band(rr0 * 0.81, rr0 * 0.88));
                        let k_f = rpm_top_k as f32;
                        let along = |stp: f32| {
                            let t = f * k_f / stp;
                            (t - t.round()).abs() * stp / k_f * 270f32.to_radians() * r
                        };
                        let tick = |stp: f32, inner: f32, half: f32| (half + 0.5 - along(stp)).clamp(0.0, 1.0) * band(rr0 * inner, rr0 * 0.88);
                        over(if in_redline { 0xff4d6d } else { 0xf4f0f0 }, tick(1.0, 0.72, s(1.1)));
                        over(if in_redline { 0xaa2244 } else { DIM }, tick(0.5, 0.77, s(0.65)));
                    }

                    // Gear indicator pill box in the lower center of the RPM dial
                    let gb_d = sdf_rrect(px_f, py_f, gear_bx0, gear_by0, gear_bx1, gear_by1, s(6.0));
                    let gb_fill = (0.5 - gb_d).clamp(0.0, 1.0);
                    if gb_fill > 0.0 {
                        over(0x130d26, 0.92 * gb_fill);
                    }
                    let gb_rim = (1.0 - (gb_d + s(0.6)).abs() / s(1.1)).clamp(0.0, 1.0);
                    if gb_rim > 0.0 {
                        over(gear_border, gb_rim * 0.85);
                    }

                    // Crisp text inside RPM dial (numbers, x1000, and gear letter/digit)
                    let tc = (cover[(y * w + x) as usize] >> 8 & 0xff) as f32 / 255.0;
                    if tc > 0.0 {
                        let col = if gb_fill > 0.1 {
                            gear_col
                        } else if in_redline {
                            0xff5c8a
                        } else {
                            DIM
                        };
                        over(col, tc);
                    }

                    // RPM needle (drawn behind gear pill so gear stays readable, or over pivot)
                    if gb_fill < 0.2 && (rx0..=rx1).contains(&x) && (ry0..=ry1).contains(&y) {
                        let t = ((dx * rvx + dy * rvy) / rlen2).clamp(-0.12, 1.0);
                        let dist = (dx - rvx * t).hypot(dy - rvy * t);
                        over(rpm_needle_col, (rhalf - dist).clamp(0.0, 1.0));
                    }
                    over(if near_redline { 0xff2455 } else { HOT_PINK }, (s(4.6) + 0.5 - r).clamp(0.0, 1.0));
                }
            }

            // --- BOTTOM INTEGRATED FUEL, NITRO & ENGINE DECK ---
            if y >= bot_y {
                let ft_t = bot_y as f32 + s(27.0);
                let ft_b = bot_y as f32 + s(37.0);
                let ft_rad = (ft_b - ft_t) * 0.5;

                // Mini fuel pump icon beside "COMB."
                let fpx = c0_l + s(4.5);
                let fpy = bot_y as f32 + s(13.0);
                let pump_body = sdf_rrect(px_f, py_f, fpx - s(3.5), fpy - s(4.8), fpx + s(2.2), fpy + s(4.8), s(0.9));
                let pump_hose = seg_d(px_f, py_f, fpx + s(2.4), fpy - s(1.8), fpx + s(4.8), fpy + s(2.2));
                let pump_cov = (0.6 - pump_body).clamp(0.0, 1.0).max((s(0.9) - pump_hose).clamp(0.0, 1.0));
                if pump_cov > 0.0 {
                    let pcol = if fuel_low && blink { 0xff2455 } else { f_txt_col };
                    over(pcol, pump_cov);
                }

                // Fuel bar track & fill
                let ft_cov = (0.5 - sdf_rrect(px_f, py_f, c0_l, ft_t, c0_r, ft_b, ft_rad)).clamp(0.0, 1.0);
                if ft_cov > 0.0 {
                    over(0x241a3d, ft_cov);
                    if fuel_shown.is_some() && fuel_frac > 0.005 {
                        let fill_r = c0_l + (c0_r - c0_l) * fuel_frac;
                        let f_edge = (fill_r - px_f + 0.5).clamp(0.0, 1.0) * ft_cov;
                        if f_edge > 0.0 {
                            let gt = (px_f - c0_l) / (c0_r - c0_l).max(1.0);
                            over(lerp_col(f_c0, f_c1, gt), f_edge);
                        }
                    }
                }

                // Mini lightning icon beside "NITRO"
                let npx = c1_l + s(5.0);
                let npy = bot_y as f32 + s(13.0);
                let n_d = seg_d(px_f, py_f, npx + s(1.5), npy - s(5.0), npx - s(2.6), npy + s(0.3))
                    .min(seg_d(px_f, py_f, npx - s(2.6), npy + s(0.3), npx + s(2.2), npy + s(0.3)))
                    .min(seg_d(px_f, py_f, npx + s(2.2), npy + s(0.3), npx - s(1.4), npy + s(5.0)));
                let n_cov = (s(1.1) - n_d).clamp(0.0, 1.0);
                if n_cov > 0.0 {
                    over(if has_nos { 0x38bdf8 } else { DIM }, n_cov);
                }

                // Nitro bar track & fill
                let nt_cov = (0.5 - sdf_rrect(px_f, py_f, c1_l, ft_t, c1_r, ft_b, ft_rad)).clamp(0.0, 1.0);
                if nt_cov > 0.0 {
                    over(0x241a3d, nt_cov);
                    if nos_frac > 0.005 {
                        let fill_r = c1_l + (c1_r - c1_l) * nos_frac;
                        let n_edge = (fill_r - px_f + 0.5).clamp(0.0, 1.0) * nt_cov;
                        if n_edge > 0.0 {
                            let gt = (px_f - c1_l) / (c1_r - c1_l).max(1.0);
                            over(lerp_col(0x00e5ff, 0xa855f7, gt), n_edge);
                        }
                    }
                }

                // Engine ON/OFF status LED beside "MOTOR"
                let mlx = c2_l + s(5.0);
                let mly = bot_y as f32 + s(13.0);
                let m_dist = (px_f - mlx).hypot(py_f - mly);
                let m_glow = (1.0 - m_dist / s(7.0)).clamp(0.0, 1.0);
                if m_glow > 0.0 {
                    over(e_led_col, m_glow * m_glow * 0.40);
                }
                let m_dot = (s(2.6) + 0.5 - m_dist).clamp(0.0, 1.0);
                if m_dot > 0.0 {
                    over(e_led_col, m_dot);
                }

                // Engine health bar track & fill
                let et_cov = (0.5 - sdf_rrect(px_f, py_f, c2_l, ft_t, c2_r, ft_b, ft_rad)).clamp(0.0, 1.0);
                if et_cov > 0.0 {
                    over(0x241a3d, et_cov);
                    if eng_frac > 0.005 {
                        let fill_r = c2_l + (c2_r - c2_l) * eng_frac;
                        let e_edge = (fill_r - px_f + 0.5).clamp(0.0, 1.0) * et_cov;
                        if e_edge > 0.0 {
                            let gt = (px_f - c2_l) / (c2_r - c2_l).max(1.0);
                            over(lerp_col(e_c0, e_c1, gt), e_edge);
                        }
                    }
                }

                // Crisp text overlay on bottom deck
                let tc = (cover[(y * w + x) as usize] >> 8 & 0xff) as f32 / 255.0;
                if tc > 0.0 {
                    let txt_col = if px_f < c0_r + col_gap * 0.5 {
                        if px_f > c0_l + s(48.0) { f_txt_col } else { 0xf4f0ff }
                    } else if px_f < c1_r + col_gap * 0.5 {
                        if px_f > c1_l + s(48.0) { nos_txt_col } else if has_nos { 0xbae6fd } else { DIM }
                    } else if px_f > c2_l + s(48.0) {
                        e_txt_col
                    } else {
                        0xf4f0ff
                    };
                    over(txt_col, tc);
                }
            }

            let a8 = (a.clamp(0.0, 1.0) * 255.0) as u32;
            let pm = |sh: u32| (((c >> sh) & 0xff) * a8 / 255) << sh;
            px[(y * w + x) as usize] = a8 << 24 | pm(16) | pm(8) | pm(0);
        }
    }

    Some((w, total_h, px))
}

pub(crate) fn render_classic_preview(client_h: i32) -> Option<(i32, i32, Vec<u32>)> {
    render_gauge(client_h, 86.0, 260.0, true)
}

static INTERACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static BLOCK_GRACE_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static GAME_HWND: AtomicUsize = AtomicUsize::new(0);
static ORIG_GAME_WNDPROC: AtomicUsize = AtomicUsize::new(0);
static IN_GAME_WNDPROC: AtomicUsize = AtomicUsize::new(0);
static CURSOR_SHOW_BUMPS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

const WM_TEKILA_INPUT_SYNC: u32 = WM_APP + 0x54;
const CLOSE_GRACE_MS: u64 = 250;

pub(crate) fn modern_interactive() -> bool {
    // The overlay lives in the game's process, so foreground-process checks cannot
    // distinguish clicks on the trainer from clicks on the game. Its interactive
    // state is the authoritative signal for suppressing game input.
    INTERACTIVE.load(Ordering::Relaxed)
        || (OPEN.load(Ordering::Relaxed) && crate::dashboard::MODERN_UI.load(Ordering::Relaxed))
}

pub(crate) fn block_game_input() -> bool {
    if modern_interactive() {
        return true;
    }
    let until = BLOCK_GRACE_UNTIL.load(Ordering::Relaxed);
    until != 0 && unsafe { GetTickCount64() } < until
}

fn arm_close_grace() {
    BLOCK_GRACE_UNTIL.store(unsafe { GetTickCount64() }.saturating_add(CLOSE_GRACE_MS), Ordering::Relaxed);
}

struct InFlightGuard;
impl Drop for InFlightGuard {
    fn drop(&mut self) {
        IN_GAME_WNDPROC.fetch_sub(1, Ordering::SeqCst);
    }
}

unsafe extern "system" fn game_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    IN_GAME_WNDPROC.fetch_add(1, Ordering::SeqCst);
    let _g = InFlightGuard;
    let orig = ORIG_GAME_WNDPROC.load(Ordering::SeqCst);
    if msg == WM_TEKILA_INPUT_SYNC {
        unsafe {
            if wp != 0 {
                ClipCursor(std::ptr::null());
                // Ensure the game UI thread's cursor display count is >= 0 so the cursor stays
                // visible even when moved outside the Tekila panel over the game window.
                let mut bumps = 0i32;
                for _ in 0..16 {
                    let c = ShowCursor(1);
                    if c > 0 {
                        ShowCursor(0);
                        break;
                    }
                    bumps += 1;
                    if c >= 0 {
                        break;
                    }
                }
                if bumps > 0 {
                    CURSOR_SHOW_BUMPS.fetch_add(bumps, Ordering::Relaxed);
                }
            } else {
                let bumps = CURSOR_SHOW_BUMPS.swap(0, Ordering::Relaxed);
                for _ in 0..bumps {
                    ShowCursor(0);
                }
            }
        }
        return 0;
    }
    if msg == WM_NCDESTROY {
        if GAME_HWND.load(Ordering::SeqCst) == hwnd as usize {
            GAME_HWND.store(0, Ordering::SeqCst);
            ORIG_GAME_WNDPROC.store(0, Ordering::SeqCst);
            CURSOR_SHOW_BUMPS.store(0, Ordering::Relaxed);
        }
    } else if msg == WM_ACTIVATE || msg == WM_ACTIVATEAPP {
        let becoming_active = if msg == WM_ACTIVATE { (wp & 0xffff) != 0 } else { wp != 0 };
        if becoming_active && OPEN.load(Ordering::Relaxed) {
            let h = HWND_.load(Ordering::Relaxed);
            if h != 0 {
                unsafe { PostMessageW(h as HWND, WM_WAKE, 0, 0) };
            }
        }
    } else if msg == WM_MOUSEACTIVATE
        && !crate::game_focused()
        && OPEN.load(Ordering::Relaxed)
        && crate::dashboard::MODERN_UI.load(Ordering::Relaxed)
    {
        // User clicked back onto the game window after clicking outside (e.g. desktop / 2nd monitor).
        // Activate the game cleanly (NEVER deadlock with MA_NOACTIVATEANDEAT!), eat the stray click
        // so the character does not attack, and wake the Modern UI overlay immediately.
        let h = HWND_.load(Ordering::Relaxed);
        if h != 0 {
            unsafe { PostMessageW(h as HWND, WM_WAKE, 0, 0) };
        }
        return MA_ACTIVATEANDEAT as LRESULT;
    } else if block_game_input() {
        unsafe {
            match msg {
                WM_INPUT => {
                    // Drop WM_INPUT directly without calling GetRawInputData so external input
                    // mods hooking GetRawInputData/NtUserGetRawInputData never observe mouse deltas.
                    DefWindowProcW(hwnd, msg, wp, lp);
                    return 0;
                }
                WM_MOUSEMOVE
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_LBUTTONDBLCLK
                | WM_RBUTTONDOWN
                | WM_RBUTTONUP
                | WM_RBUTTONDBLCLK
                | WM_MBUTTONDOWN
                | WM_MBUTTONUP
                | WM_MBUTTONDBLCLK
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
                | WM_XBUTTONDOWN
                | WM_XBUTTONUP
                | WM_XBUTTONDBLCLK
                | WM_NCMOUSEMOVE
                | WM_NCLBUTTONDOWN
                | WM_NCLBUTTONUP
                | WM_NCRBUTTONDOWN
                | WM_NCRBUTTONUP => {
                    return 0;
                }
                WM_MOUSEACTIVATE => {
                    // Game is already focused and Modern UI is open on top: keep the Tekila panel
                    // active & visible without passing the accidental outside click to the game.
                    let h = HWND_.load(Ordering::Relaxed);
                    if h != 0 {
                        PostMessageW(h as HWND, WM_WAKE, 0, 0);
                    }
                    return MA_NOACTIVATEANDEAT as LRESULT;
                }
                WM_SETCURSOR => {
                    SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
                    return 1;
                }
                WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR => {
                    let vk = wp as u16;
                    if msg == WM_CHAR || (!should_passthrough_ll_key(vk, false) && vk != KEY_OPEN.load(Ordering::Relaxed)) {
                        return 0;
                    }
                }
                _ => {}
            }
        }
    }
    unsafe {
        if orig != 0 {
            let f: WNDPROC = Some(std::mem::transmute::<usize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(orig));
            CallWindowProcW(f, hwnd, msg, wp, lp)
        } else {
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}

unsafe fn install_game_wndproc(gw: HWND) {
    if gw.is_null() {
        return;
    }
    let cur = GAME_HWND.load(Ordering::SeqCst);
    if cur == gw as usize {
        return;
    }
    unsafe {
        let our = game_wndproc as *const () as usize as isize;
        let prev = SetWindowLongPtrW(gw, GWLP_WNDPROC, our);
        if prev != 0 && prev != our {
            ORIG_GAME_WNDPROC.store(prev as usize, Ordering::SeqCst);
            GAME_HWND.store(gw as usize, Ordering::SeqCst);
            log!("menu: subclassed game window {:#x} for Modern UI mouse isolation", gw as usize);
        }
    }
}

fn remove_game_wndproc() {
    let gw = GAME_HWND.swap(0, Ordering::SeqCst) as HWND;
    let orig = ORIG_GAME_WNDPROC.swap(0, Ordering::SeqCst);
    if !gw.is_null() && orig != 0 {
        unsafe {
            set_truekeys_overlay_prop(gw, false);
            let our = game_wndproc as *const () as usize as isize;
            let bumps = CURSOR_SHOW_BUMPS.load(Ordering::Relaxed);
            if bumps > 0 {
                PostMessageW(gw, WM_TEKILA_INPUT_SYNC, 0, 0);
            }
            if GetWindowLongPtrW(gw, GWLP_WNDPROC) == our {
                SetWindowLongPtrW(gw, GWLP_WNDPROC, orig as isize);
            }
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(120);
        while IN_GAME_WNDPROC.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

const MAX_RAW_SINKS: usize = 16;
static RAW_SINK_HWND: [AtomicUsize; MAX_RAW_SINKS] = [const { AtomicUsize::new(0) }; MAX_RAW_SINKS];
static RAW_SINK_ORIG: [AtomicUsize; MAX_RAW_SINKS] = [const { AtomicUsize::new(0) }; MAX_RAW_SINKS];
static IN_RAW_SINK_WNDPROC: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy)]
struct SavedRid {
    flags: u32,
    target: usize,
}

struct RawCaptureSlot {
    active: bool,
    owner: usize,
    saved: Option<SavedRid>,
}

impl RawCaptureSlot {
    const fn new() -> Self {
        Self { active: false, owner: 0, saved: None }
    }
}

struct RawCaptureState {
    mouse: RawCaptureSlot,
    kbd: RawCaptureSlot,
}

static RAW_CAPTURE: Mutex<RawCaptureState> = Mutex::new(RawCaptureState {
    mouse: RawCaptureSlot::new(),
    kbd: RawCaptureSlot::new(),
});

struct RawSinkInFlightGuard;
impl Drop for RawSinkInFlightGuard {
    fn drop(&mut self) {
        IN_RAW_SINK_WNDPROC.fetch_sub(1, Ordering::SeqCst);
    }
}

unsafe extern "system" fn raw_sink_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    IN_RAW_SINK_WNDPROC.fetch_add(1, Ordering::SeqCst);
    let _g = RawSinkInFlightGuard;
    let h_key = hwnd as usize;
    let mut orig = 0usize;
    let mut slot_idx = None;
    for i in 0..MAX_RAW_SINKS {
        if RAW_SINK_HWND[i].load(Ordering::SeqCst) == h_key {
            orig = RAW_SINK_ORIG[i].load(Ordering::SeqCst);
            slot_idx = Some(i);
            break;
        }
    }
    if msg == WM_NCDESTROY {
        if let Some(i) = slot_idx {
            RAW_SINK_HWND[i].store(0, Ordering::SeqCst);
            RAW_SINK_ORIG[i].store(0, Ordering::SeqCst);
        }
    } else if block_game_input() {
        unsafe {
            match msg {
                WM_INPUT => {
                    // Drop WM_INPUT directly without calling GetRawInputData so external input
                    // mods hooking GetRawInputData/NtUserGetRawInputData never observe mouse deltas.
                    DefWindowProcW(hwnd, msg, wp, lp);
                    return 0;
                }
                WM_MOUSEMOVE
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_LBUTTONDBLCLK
                | WM_RBUTTONDOWN
                | WM_RBUTTONUP
                | WM_RBUTTONDBLCLK
                | WM_MBUTTONDOWN
                | WM_MBUTTONUP
                | WM_MBUTTONDBLCLK
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
                | WM_XBUTTONDOWN
                | WM_XBUTTONUP
                | WM_XBUTTONDBLCLK => {
                    return 0;
                }
                _ => {}
            }
        }
    }
    unsafe {
        if orig != 0 {
            let f: WNDPROC = Some(std::mem::transmute::<usize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(orig));
            CallWindowProcW(f, hwnd, msg, wp, lp)
        } else {
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}

unsafe fn subclass_raw_sink(target: HWND, overlay: HWND) {
    if target.is_null() || target == overlay || target as usize == GAME_HWND.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        if IsWindow(target) == 0 {
            return;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(target, &mut pid);
        if pid != GetCurrentProcessId() {
            return;
        }
        let key = target as usize;
        for slot in &RAW_SINK_HWND {
            if slot.load(Ordering::SeqCst) == key {
                return;
            }
        }
        let our = raw_sink_wndproc as *const () as usize as isize;
        let cur = GetWindowLongPtrW(target, GWLP_WNDPROC);
        let def_w = DefWindowProcW as *const () as usize as isize;
        let def_a = DefWindowProcA as *const () as usize as isize;
        let game_wp = game_wndproc as *const () as usize as isize;
        if cur == 0 || cur == our || cur == game_wp || cur == def_w || cur == def_a {
            return;
        }
        for i in 0..MAX_RAW_SINKS {
            if RAW_SINK_HWND[i].compare_exchange(0, key, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                RAW_SINK_ORIG[i].store(cur as usize, Ordering::SeqCst);
                let prev = SetWindowLongPtrW(target, GWLP_WNDPROC, our);
                if prev == 0 || prev == our {
                    RAW_SINK_HWND[i].store(0, Ordering::SeqCst);
                    RAW_SINK_ORIG[i].store(0, Ordering::SeqCst);
                } else {
                    RAW_SINK_ORIG[i].store(prev as usize, Ordering::SeqCst);
                }
                break;
            }
        }
    }
}

unsafe fn query_raw_devices() -> Vec<RAWINPUTDEVICE> {
    unsafe {
        let mut count = 0u32;
        let sz = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
        if GetRegisteredRawInputDevices(std::ptr::null_mut(), &mut count, sz) == u32::MAX && count == 0 {
            return Vec::new();
        }
        if count == 0 {
            return Vec::new();
        }
        let mut list: Vec<RAWINPUTDEVICE> = vec![std::mem::zeroed(); count as usize];
        let got = GetRegisteredRawInputDevices(list.as_mut_ptr(), &mut count, sz);
        if got == u32::MAX {
            return Vec::new();
        }
        list.truncate(got as usize);
        list
    }
}

unsafe fn query_raw_device(usage: u16) -> Option<RAWINPUTDEVICE> {
    unsafe { query_raw_devices() }
        .into_iter()
        .find(|d| d.usUsagePage == 0x01 && d.usUsage == usage)
}

unsafe fn install_raw_sinks(overlay: HWND) {
    unsafe {
        for dev in query_raw_devices() {
            if dev.usUsagePage == 0x01 && (dev.usUsage == 0x02 || dev.usUsage == 0x06) {
                subclass_raw_sink(dev.hwndTarget, overlay);
            }
        }
        let my_pid = GetCurrentProcessId();
        let mut child: HWND = std::ptr::null_mut();
        loop {
            child = FindWindowExW(HWND_MESSAGE, child, std::ptr::null(), std::ptr::null());
            if child.is_null() {
                break;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(child, &mut pid);
            if pid != my_pid {
                continue;
            }
            let mut cls_buf = [0u16; 128];
            let n = GetClassNameW(child, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
            if n == 0 {
                continue;
            }
            let cls = String::from_utf16_lossy(&cls_buf[..n]).to_ascii_lowercase();
            if cls.contains("raw")
                || cls.contains("mouse")
                || cls.contains("input")
                || cls.contains("truekey")
                || cls.contains("vise")
                || cls.contains("sdl")
            {
                subclass_raw_sink(child, overlay);
            }
        }
    }
}

fn remove_raw_sinks() {
    let mut restored_any = false;
    let our = raw_sink_wndproc as *const () as usize as isize;
    for i in 0..MAX_RAW_SINKS {
        let h = RAW_SINK_HWND[i].swap(0, Ordering::SeqCst) as HWND;
        let orig = RAW_SINK_ORIG[i].swap(0, Ordering::SeqCst);
        if !h.is_null() && orig != 0 {
            unsafe {
                if IsWindow(h) != 0 && GetWindowLongPtrW(h, GWLP_WNDPROC) == our {
                    SetWindowLongPtrW(h, GWLP_WNDPROC, orig as isize);
                    restored_any = true;
                }
            }
        }
    }
    if restored_any {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(120);
        while IN_RAW_SINK_WNDPROC.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

fn is_raw_sink_subclassed(target: HWND) -> bool {
    if target.is_null() {
        return false;
    }
    let key = target as usize;
    RAW_SINK_HWND.iter().any(|slot| slot.load(Ordering::SeqCst) == key)
}

unsafe fn sync_raw_slot(slot: &mut RawCaptureSlot, usage: u16, overlay: HWND, want: bool) {
    let sz = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
    unsafe {
        if want {
            if overlay.is_null() || IsWindow(overlay) == 0 {
                return;
            }
            let cur = query_raw_device(usage);
            let already_ours = cur.is_some_and(|d| d.hwndTarget == overlay);
            if !already_ours {
                if let Some(d) = cur {
                    subclass_raw_sink(d.hwndTarget, overlay);
                    // When the current Raw Input sink (e.g. NativeInputRawMouse / VodkaRawMouseInput)
                    // has been cleanly subclassed by `raw_sink_wndproc`, keep it registered so mods
                    // like native_input do not detect a stolen RID and fall back to pumping `gw`.
                    if is_raw_sink_subclassed(d.hwndTarget) {
                        return;
                    }
                    slot.saved = Some(SavedRid { flags: d.dwFlags, target: d.hwndTarget as usize });
                } else if !slot.active {
                    slot.saved = None;
                }
                // Redirect process-wide Raw Input for this HID usage to our overlay window WITHOUT
                // RIDEV_NOLEGACY so normal WM_MOUSEMOVE / WM_LBUTTONDOWN / WM_CHAR still reach Tekila,
                // while un-subclassed background HWND_MESSAGE raw-input threads receive zero WM_INPUT.
                let dev = RAWINPUTDEVICE {
                    usUsagePage: 0x01,
                    usUsage: usage,
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: overlay,
                };
                if RegisterRawInputDevices(&dev, 1, sz) != 0 {
                    slot.active = true;
                    slot.owner = overlay as usize;
                }
            }
        } else if slot.active {
            let saved = slot.saved.take();
            let owner = slot.owner;
            slot.active = false;
            slot.owner = 0;
            let cur = query_raw_device(usage);
            if cur.is_none() || cur.is_some_and(|d| d.hwndTarget as usize == owner) {
                if let Some(s) = saved
                    && (s.target == 0 || IsWindow(s.target as HWND) != 0)
                {
                    let dev = RAWINPUTDEVICE {
                        usUsagePage: 0x01,
                        usUsage: usage,
                        dwFlags: s.flags,
                        hwndTarget: s.target as HWND,
                    };
                    let _ = RegisterRawInputDevices(&dev, 1, sz);
                } else {
                    let dev = RAWINPUTDEVICE {
                        usUsagePage: 0x01,
                        usUsage: usage,
                        dwFlags: RIDEV_REMOVE,
                        hwndTarget: std::ptr::null_mut(),
                    };
                    let _ = RegisterRawInputDevices(&dev, 1, sz);
                }
            }
        }
    }
}

unsafe fn sync_raw_input_capture(overlay: HWND, want_mouse: bool, want_kbd: bool) {
    if want_mouse {
        unsafe { install_raw_sinks(overlay) };
    }
    let mut st = RAW_CAPTURE.lock().unwrap_or_else(|p| p.into_inner());
    unsafe {
        sync_raw_slot(&mut st.mouse, 0x02, overlay, want_mouse);
        sync_raw_slot(&mut st.kbd, 0x06, overlay, want_kbd);
    }
}

fn release_raw_input_capture() {
    let mut st = RAW_CAPTURE.lock().unwrap_or_else(|p| p.into_inner());
    unsafe {
        sync_raw_slot(&mut st.mouse, 0x02, std::ptr::null_mut(), false);
        sync_raw_slot(&mut st.kbd, 0x06, std::ptr::null_mut(), false);
    }
}

unsafe fn set_truekeys_overlay_prop(hwnd: HWND, on: bool) {
    if hwnd.is_null() {
        return;
    }
    const PROP: *const u8 = b"TekilaTrainerOpen\0".as_ptr();
    unsafe {
        if on {
            SetPropA(hwnd, PROP, 1usize as windows_sys::Win32::Foundation::HANDLE);
        } else {
            RemovePropA(hwnd, PROP);
        }
    }
}

unsafe fn set_interactive(h: HWND, want: bool, gw: Option<HWND>) {
    unsafe {
        let changed = INTERACTIVE.swap(want, Ordering::Relaxed) != want;
        if changed {
            let ex = if want {
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
            } else {
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW
            };
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex as isize);
            SetWindowPos(
                h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | if want { SWP_SHOWWINDOW } else { SWP_NOACTIVATE },
            );
            if want {
                set_truekeys_overlay_prop(h, true);
                if let Some(gw) = gw {
                    set_truekeys_overlay_prop(gw, true);
                }
                reset_ll_modifiers();
                LL_CAPS.store((GetKeyState(0x14) & 1) != 0, Ordering::Relaxed);
                sync_raw_input_capture(h, true, true);
                ClipCursor(std::ptr::null());
                SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
                SetForegroundWindow(h);
                SetFocus(h);
                if let Some(gw) = gw {
                    PostMessageW(gw, WM_TEKILA_INPUT_SYNC, 1, 0);
                }
            } else {
                set_truekeys_overlay_prop(h, false);
                reset_ll_modifiers();
                crate::dashboard::on_close();
                arm_close_grace();
                sync_raw_input_capture(h, false, false);
                if let Some(gw) = gw.or_else(crate::shot::game_window) {
                    set_truekeys_overlay_prop(gw, false);
                    PostMessageW(gw, WM_TEKILA_INPUT_SYNC, 0, 0);
                    if crate::game_focused() {
                        SetForegroundWindow(gw);
                        SetFocus(gw);
                    }
                }
            }
        } else if want {
            // Keep Raw Input diverted (in case a port re-registered it), cursor unclipped,
            // and focus on Tekila while Modern UI stays open.
            set_truekeys_overlay_prop(h, true);
            if let Some(gw) = gw {
                set_truekeys_overlay_prop(gw, true);
            }
            sync_raw_input_capture(h, true, true);
            ClipCursor(std::ptr::null());
            if let Some(gw) = gw
                && GetForegroundWindow() == gw
            {
                SetForegroundWindow(h);
                SetFocus(h);
            }
        }
    }
}

unsafe fn draw(h: HWND, origin: POINT, client_w: i32, client_h: i32) {
    unsafe {
        let open = MENU.lock().unwrap().open;
        let modern = open && crate::dashboard::MODERN_UI.load(Ordering::Relaxed);
        let banner = if open { None } else { closed_banner() };
        let gauge = (!open && banner.is_none()).then(crate::toggles::gauge).flatten();
        let frame = if modern {
            crate::dashboard::render(client_h).map(|(w, hh, px)| (w, hh, Arc::new(px)))
        } else if open {
            render(client_h).map(|(w, hh, px)| (w, hh, Arc::new(px)))
        } else if let Some((t, keys)) = banner {
            render_prompt(client_h, &t, keys)
        } else {
            gauge.and_then(|(v, top)| render_gauge(client_h, v, top, false)).map(|(w, hh, px)| (w, hh, Arc::new(px)))
        };
        let Some((w, hh, pixels)) = frame else { return };
        // Dock the HUD nearly flush with the bottom edge while retaining a tiny safe margin.
        let m = (client_h as f32 / 1080.0 * 2.0).round() as i32;
        let dst = if modern {
            if let Some((px_x, px_y)) = crate::dashboard::panel_offset() {
                POINT { x: px_x.clamp(origin.x, origin.x + (client_w - w).max(0)), y: px_y.clamp(origin.y, origin.y + (client_h - hh).max(0)) }
            } else {
                let dock = crate::dashboard::DOCK.load(Ordering::Relaxed) % 3;
                let x = match dock {
                    0 => origin.x + m / 2,
                    1 => origin.x + ((client_w - w) / 2).max(0),
                    _ => origin.x + (client_w - w - m / 2).max(0),
                };
                let y = origin.y + ((client_h - hh) / 2).max(0);
                POINT { x, y }
            }
        } else if gauge.is_some() {
            let (gx, gy) = crate::speedo::gauge_origin(
                crate::speedo::pos_idx(),
                origin.x,
                origin.y,
                client_w,
                client_h,
                w,
                hh,
            );
            POINT { x: gx, y: gy }
        } else {
            let c = CORNER.load(Ordering::Relaxed) % 4;
            POINT { x: if c & 1 == 1 { origin.x + client_w - w - m } else { origin.x + m }, y: if c & 2 == 2 { origin.y + client_h - hh - m } else { origin.y + m } }
        };
        let size = SIZE { cx: w, cy: hh };
        // A layered window keeps the picture it was given: upload a new one or a new place only.
        let mut uploaded = UPLOADED.lock().unwrap();
        if uploaded.as_ref().is_some_and(|(p, at, sz)| Arc::ptr_eq(p, &pixels) && (at.x, at.y, sz.cx, sz.cy) == (dst.x, dst.y, size.cx, size.cy)) {
            return;
        }
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -hh;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
            let old = SelectObject(dc, bmp);
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(h, screen, &dst, &size, dc, &src, 0, &blend, ULW_ALPHA);
            *uploaded = Some((pixels.clone(), dst, size));
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

pub fn snapshot(name: &str, client_h: i32) -> String {
    let Some((w, h, px)) = render(client_h) else { return "render failed".into() };
    let mut rgb = Vec::with_capacity(px.len() * 3);
    for p in px {
        let a = p >> 24;
        let c = |sh: u32| (((p >> sh) & 0xff) + 0x50 * (255 - a) / 255) as u8;
        rgb.extend([c(16), c(8), c(0)]);
    }
    let Some(out) = crate::log::beside(&format!("{name}.png")) else { return "no log folder".into() };
    crate::shot::save(&out, w as usize, h as usize, &rgb);
    out.display().to_string()
}

pub fn search_remote(text: &str) -> String {
    let mut m = MENU.lock().unwrap();
    if m.index.is_empty() {
        rebuild(&mut m);
    }
    if m.sel.is_empty() {
        m.sel = vec![0];
    }
    if m.open {
        start_search(&mut m);
    }
    set_search(&mut m, text.to_string());
    let s = m.search.as_ref().unwrap();
    let out: Vec<String> = s
        .hits
        .iter()
        .enumerate()
        .filter_map(|(i, &h)| m.index.get(h).map(|f| format!("{}{}  \u{00b7} {}", if i == s.sel { "> " } else { "" }, row_label(&m, &f.row), section_name(f.section))))
        .collect();
    if !m.open {
        m.search = None;
    }
    if out.is_empty() { tr("Nothing matches. Try wanted, car, teleport").into() } else { out.join(" | ") }
}

pub fn remote(what: &str) -> String {
    let key = match what {
        "open" | "close" => {
            let mut m = MENU.lock().unwrap();
            m.open = what == "open";
            OPEN.store(m.open, Ordering::Relaxed);
            end_search(&mut m);
            if m.open && m.cats[0].is_empty() {
                load_all(&mut m);
            }
            if m.rows.is_empty() {
                m.sel = vec![0];
                rebuild(&mut m);
            }
            return what.into();
        }
        "prompt" => {
            *PROMPT.lock().unwrap() = Some((tr("Car on its side"), Some(15), 36, std::time::Instant::now()));
            return "prompt shown".into();
        }
        "rows" => {
            let m = MENU.lock().unwrap();
            let sel = *m.sel.last().unwrap_or(&0);
            return m.rows.iter().enumerate().map(|(i, r)| format!("{}{}", if i == sel { "> " } else { "" }, row_label(&m, r))).collect::<Vec<_>>().join(" | ");
        }
        "up" => Key::Move(1),
        "down" => Key::Move(2),
        "back" => Key::Move(6),
        "left" => Key::Move(3),
        "right" => Key::Move(4),
        "enter" => Key::Move(4),
        "run" => Key::Move(5),
        "tab" => Key::Tab,
        "esc" => Key::Esc,
        "bksp" => Key::Bksp,
        "pgup" => Key::Jump(-10),
        "pgdn" => Key::Jump(10),
        "home" => Key::Jump(i32::MIN),
        "end" => Key::Jump(i32::MAX),
        _ => return "menu open|close|up|down|left|right|back|enter|run|tab|esc|bksp|pgup|pgdn|home|end|rows|search <text>|shot [name] [height]".into(),
    };
    KEYS.lock().unwrap().push_back(key);
    what.into()
}

/// How often the overlay window looks at the game while it has something to show, and how often
/// while it has not: in between those slower ticks the game thread wakes it (see `wake`).
const TICK: u32 = 50;
const IDLE_TICK: u32 = 100;
/// The message `wake` posts to the overlay window.
const WM_WAKE: u32 = WM_APP + 1;
/// Whether the overlay window is on [`TICK`]; it drops to [`IDLE_TICK`] on the first tick with nothing to show.
static FAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the overlay window has anything to show: the menu, a prompt or the speedometer.
static RECORDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

fn showing(open: bool) -> bool {
    !recording() && (open || closed_banner().is_some() || crate::toggles::gauge().is_some())
}

/// Wakes the overlay window the moment there is something to show: at [`IDLE_TICK`] it would
/// notice an opened menu or a new prompt up to that late, which is too slow for a key press.
/// Posted once per stretch of having something to show, not on every tick.
fn wake(open: bool) {
    static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !showing(open) {
        ASKED.store(false, Ordering::Relaxed);
    } else if !ASKED.swap(true, Ordering::Relaxed) {
        let h = HWND_.load(Ordering::Relaxed);
        if h != 0 {
            unsafe { PostMessageW(h as HWND, WM_WAKE, 0, 0) };
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::guard("menu window", || unsafe { wndproc_inner(h, msg, wp, lp) })
}

unsafe fn wndproc_inner(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        // Self-heal if an input mod (e.g. JF PC Native Controls' `window::take`) subclassed
        // Tekila Trainer's own overlay window (`unbk_trainer_menu`). Because JF remembers `h`
        // in its `TAKEN` table once, restoring our original `wndproc` prevents JF from
        // intercepting mouse movement, clicks, or diverted Raw Input meant for the Modern UI.
        let own_proc = wndproc as *const () as usize as isize;
        if msg != WM_NCDESTROY && GetWindowLongPtrW(h, GWLP_WNDPROC) != own_proc {
            SetWindowLongPtrW(h, GWLP_WNDPROC, own_proc);
        }
        match msg {
            WM_TIMER | WM_WAKE => {
                let open = showing(MENU.lock().unwrap().open) && crate::game_focused();
                if open && let Some(gw) = crate::shot::game_window() {
                    install_game_wndproc(gw);
                    if !FAST.swap(true, Ordering::Relaxed) {
                        SetTimer(h, 1, TICK, None);
                    }
                    let mut r: RECT = std::mem::zeroed();
                    GetClientRect(gw, &mut r);
                    let mut o = POINT { x: 0, y: 0 };
                    ClientToScreen(gw, &mut o);
                    SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
                    draw(h, o, r.right, r.bottom);
                    let modern = MENU.lock().unwrap().open && crate::dashboard::MODERN_UI.load(Ordering::Relaxed);
                    let was_visible = IsWindowVisible(h) != 0;
                    ShowWindow(h, if modern && !was_visible { SW_SHOW } else { SW_SHOWNOACTIVATE });
                    set_interactive(h, modern, Some(gw));
                } else {
                    set_interactive(h, false, crate::shot::game_window());
                    // Nothing to show any more: look at the game less often until `wake` is
                    // posted or one of those ticks finds something again.
                    if FAST.swap(false, Ordering::Relaxed) {
                        SetTimer(h, 1, IDLE_TICK, None);
                    }
                    ShowWindow(h, SW_HIDE);
                    *UPLOADED.lock().unwrap() = None;
                }
                0
            }
            WM_SETCURSOR if INTERACTIVE.load(Ordering::Relaxed) => {
                SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
                1
            }
            WM_MOUSEMOVE if INTERACTIVE.load(Ordering::Relaxed) => {
                let lx = (lp as i32 & 0xffff) as i16 as i32;
                let ly = ((lp as i32 >> 16) & 0xffff) as i16 as i32;
                let mut pt = POINT { x: lx, y: ly };
                ClientToScreen(h, &mut pt);
                if crate::dashboard::on_mouse_move(lx, ly, pt.x, pt.y) {
                    PostMessageW(h, WM_WAKE, 0, 0);
                }
                0
            }
            WM_LBUTTONDOWN if INTERACTIVE.load(Ordering::Relaxed) => {
                let lx = (lp as i32 & 0xffff) as i16 as i32;
                let ly = ((lp as i32 >> 16) & 0xffff) as i16 as i32;
                let mut pt = POINT { x: lx, y: ly };
                ClientToScreen(h, &mut pt);
                let mut wr: RECT = std::mem::zeroed();
                GetWindowRect(h, &mut wr);
                SetCapture(h);
                crate::dashboard::on_mouse_down(lx, ly, pt.x, pt.y, wr.left, wr.top);
                PostMessageW(h, WM_WAKE, 0, 0);
                0
            }
            WM_LBUTTONUP if INTERACTIVE.load(Ordering::Relaxed) => {
                ReleaseCapture();
                crate::dashboard::on_mouse_up();
                PostMessageW(h, WM_WAKE, 0, 0);
                0
            }
            WM_MOUSEWHEEL if INTERACTIVE.load(Ordering::Relaxed) => {
                let delta = ((wp >> 16) & 0xffff) as i16 as i32;
                crate::dashboard::on_mouse_wheel(delta);
                PostMessageW(h, WM_WAKE, 0, 0);
                0
            }
            WM_RBUTTONDOWN
            | WM_RBUTTONUP
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN
            | WM_MBUTTONUP
            | WM_MBUTTONDBLCLK
            | WM_XBUTTONDOWN
            | WM_XBUTTONUP
            | WM_XBUTTONDBLCLK
            | WM_MOUSEHWHEEL
                if INTERACTIVE.load(Ordering::Relaxed) =>
            {
                0
            }
            WM_TEKILA_LL_MOUSE if INTERACTIVE.load(Ordering::Relaxed) => {
                let sub = (wp & 0xFFFF) as u32;
                let (sx, sy) = unpack_screen_pt(lp);
                let mut local = POINT { x: sx, y: sy };
                ScreenToClient(h, &mut local);
                match sub {
                    WM_LBUTTONDOWN => {
                        let mut cr: RECT = std::mem::zeroed();
                        GetClientRect(h, &mut cr);
                        if local.x >= 0 && local.x < cr.right && local.y >= 0 && local.y < cr.bottom {
                            let mut wr: RECT = std::mem::zeroed();
                            GetWindowRect(h, &mut wr);
                            crate::dashboard::on_mouse_down(local.x, local.y, sx, sy, wr.left, wr.top);
                        }
                        PostMessageW(h, WM_WAKE, 0, 0);
                    }
                    WM_LBUTTONUP => {
                        crate::dashboard::on_mouse_up();
                        PostMessageW(h, WM_WAKE, 0, 0);
                    }
                    WM_MOUSEMOVE => {
                        if crate::dashboard::on_mouse_move(local.x, local.y, sx, sy) {
                            PostMessageW(h, WM_WAKE, 0, 0);
                        }
                    }
                    WM_MOUSEWHEEL => {
                        let delta = ((wp >> 16) & 0xFFFF) as u16 as i16 as i32;
                        crate::dashboard::on_mouse_wheel(delta);
                        PostMessageW(h, WM_WAKE, 0, 0);
                    }
                    _ => {}
                }
                0
            }
            WM_TEKILA_LL_KEY if INTERACTIVE.load(Ordering::Relaxed) => {
                let vk = wp as u16;
                let flags = lp as usize;
                let scan = ((flags >> 16) & 0xFFFF) as u32;
                let shift = (flags & 1) != 0;
                let ctrl = (flags & 2) != 0;
                let caps = (flags & 4) != 0;
                if crate::dashboard::on_key_down_ex(vk, ctrl) {
                    PostMessageW(h, WM_WAKE, 0, 0);
                } else if !ctrl {
                    let mut ks = [0u8; 256];
                    if shift {
                        ks[0x10] = 0x80;
                        ks[0xA0] = 0x80;
                    }
                    if caps {
                        ks[0x14] = 0x01;
                    }
                    let gw_tid = crate::shot::game_window()
                        .map(|gw| GetWindowThreadProcessId(gw, std::ptr::null_mut()))
                        .unwrap_or(0);
                    let hkl = GetKeyboardLayout(gw_tid);
                    let mut utf16 = [0u16; 8];
                    let n = ToUnicodeEx(vk as u32, scan, ks.as_ptr(), utf16.as_mut_ptr(), utf16.len() as i32, 0, hkl);
                    if n > 0 {
                        let mut any = false;
                        for res in char::decode_utf16(utf16[..n as usize].iter().copied()) {
                            if let Ok(ch) = res && !ch.is_control() {
                                crate::dashboard::on_char(ch);
                                any = true;
                            }
                        }
                        if any {
                            PostMessageW(h, WM_WAKE, 0, 0);
                        }
                    }
                }
                0
            }
            WM_KEYDOWN if INTERACTIVE.load(Ordering::Relaxed) => {
                if crate::dashboard::on_key_down(wp as u16) {
                    PostMessageW(h, WM_WAKE, 0, 0);
                }
                0
            }
            WM_CHAR if INTERACTIVE.load(Ordering::Relaxed) => {
                if let Some(ch) = char::from_u32(wp as u32) {
                    crate::dashboard::on_char(ch);
                    PostMessageW(h, WM_WAKE, 0, 0);
                }
                0
            }
            WM_INPUT => {
                DefWindowProcW(h, msg, wp, lp);
                0
            }
            WM_ACTIVATE => {
                if (wp & 0xffff) == 0 && INTERACTIVE.load(Ordering::Relaxed) {
                    PostMessageW(h, WM_WAKE, 0, 0);
                }
                0
            }
            WM_CLOSE => {
                set_interactive(h, false, crate::shot::game_window());
                DestroyWindow(h);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

pub fn install() {
    // Dedicated zero-lock thread for WH_KEYBOARD_LL + WH_MOUSE_LL so rendering / MENU mutex waits
    // in the overlay thread never trip Windows' 300ms LowLevelHooksTimeout and silently unhook us.
    let kb_t = std::thread::spawn(|| unsafe {
        let tid = GetCurrentThreadId();
        KB_TID.store(tid, Ordering::SeqCst);
        let inst = GetModuleHandleW(std::ptr::null());
        let khook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), inst, 0);
        if khook.is_null() {
            log!("menu: keyboard hook not set: menu keys also reach the game");
        }
        let mhook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll), inst, 0);
        if mhook.is_null() {
            log!("menu: mouse hook not set: menu clicks may also reach the game");
        }
        if khook.is_null() && mhook.is_null() {
            KB_TID.store(0, Ordering::SeqCst);
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !mhook.is_null() {
            UnhookWindowsHookEx(mhook);
        }
        if !khook.is_null() {
            UnhookWindowsHookEx(khook);
        }
        KB_TID.store(0, Ordering::SeqCst);
    });
    *KB_THREAD.lock().unwrap() = Some(kb_t);

    let t = std::thread::spawn(|| unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide(CLASS);
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let h = CreateWindowExW(ex, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 640, 480, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
        if h.is_null() {
            return log!("menu: overlay window not created");
        }
        SetTimer(h, 1, IDLE_TICK, None);
        HWND_.store(h as usize, Ordering::Relaxed);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        OPEN.store(false, Ordering::Relaxed);
        TYPING.store(false, Ordering::Relaxed);
        UnregisterClassW(class.as_ptr(), inst);
    });
    *THREAD.lock().unwrap() = Some(t);
    log!("menu: F8 opens the menu (arrows or numpad: up/down move, right/Enter/5 open or run (right/6 also: more on a slider), left/4 back or less on a slider, Backspace or numpad 0 back, PgUp/PgDn 10 rows, Home/End, Tab search)");
}

pub fn remove() {
    let tid = KB_TID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
    }
    if let Some(t) = KB_THREAD.lock().unwrap().take() {
        let _ = t.join();
    }
    let h = HWND_.swap(0, Ordering::Relaxed);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_CLOSE, 0, 0) };
    }
    if let Some(t) = THREAD.lock().unwrap().take() {
        let _ = t.join();
    }
    remove_game_wndproc();
    release_raw_input_capture();
    remove_raw_sinks();
}

// --- Bridge helpers for `dashboard.rs` ---

pub(crate) enum DashTail {
    None,
    Toggle(bool),
    Value(String),
}

pub(crate) fn row_view_pub(l: String) -> (String, DashTail) {
    if let Some(t) = l.strip_suffix(": on") {
        return (t.into(), DashTail::Toggle(true));
    }
    if let Some(t) = l.strip_suffix(": off") {
        return (t.into(), DashTail::Toggle(false));
    }
    if let Some((t, _)) = l.split_once("  \u{25b8}") {
        return (t.into(), DashTail::None);
    }
    if let Some((t, v)) = l.rsplit_once(": ") {
        return (t.into(), DashTail::Value(v.into()));
    }
    (l, DashTail::None)
}

pub(crate) fn vehicle_entries_snapshot() -> Vec<(String, String, String, u64, f32)> {
    let m = MENU.lock().unwrap();
    m.cats[2]
        .iter()
        .map(|e| {
            (
                e.path.first().cloned().unwrap_or_else(|| "Other".into()),
                e.name.clone(),
                e.display_name().to_string(),
                e.hash,
                e.size,
            )
        })
        .collect()
}

pub(crate) fn group_label_pub(t: &str) -> String {
    group_label(t)
}

pub(crate) fn class_rank_pub(group: &str) -> usize {
    class_rank(group)
}

pub(crate) fn status_snapshot() -> String {
    MENU.lock().unwrap().status.clone()
}

pub(crate) fn set_status(s: String) {
    MENU.lock().unwrap().status = s;
}

pub(crate) fn speed_unit_label() -> String {
    speed_unit(false).0.to_string()
}

pub(crate) fn cycle_speed_unit_from_dash() -> String {
    format!("{}: {}", tr("Speedometer unit"), speed_unit(true).0)
}

pub(crate) fn close_from_dash() {
    let mut m = MENU.lock().unwrap();
    m.open = false;
    OPEN.store(false, Ordering::Relaxed);
    end_search(&mut m);
    KEYS.lock().unwrap().clear();
    wake(false);
}

pub(crate) fn action_info_for_dash(id: usize) -> (String, String, Option<(Option<usize>, usize)>) {
    let m = MENU.lock().unwrap();
    let r = Row::Action(id);
    let mut label = row_label(&m, &r);
    if matches!(id, 50 | 65 | 79) {
        label = label.trim_end_matches(|c: char| c == '\u{25b8}' || c == ' ').to_string();
    }
    let desc = help(&m, &r).to_string();
    // People (105) and Traffic (106) store levels descending [100%, 50%, 25%, 0%];
    // flip the bar index in the Modern UI so 100% fills the bar and 0% empties it.
    let sl = slider(id).map(|(at, n)| {
        if matches!(id, 105 | 106) {
            (at.map(|v| n.saturating_sub(1).saturating_sub(v)), n)
        } else {
            (at, n)
        }
    });
    (label, desc, sl)
}

pub(crate) fn run_action_from_dash(g: &Game, id: usize) -> String {
    match id {
        203 => cycle_speed_unit_from_dash(),
        205 => {
            close_from_dash();
            RECORDING.store(true, Ordering::Relaxed);
            String::new()
        }
        206 => reload_theme(),
        210 => crate::people::scan_npcs(g),
        213 | 214 => crate::people::repeat_scenario(id == 214),
        215 => {
            let on = crate::toggles::toggle_ghost();
            if on {
                close_from_dash();
            }
            tr(if on { "on" } else { "off" }).into()
        }
        216 => tr("Tekila Trainer — based on worldsmith by worldsmithh (GPL-3.0)").into(),
        217..=222 => crate::people::apply_weapon_kit(g, id - 217),
        _ => run_action(g, id),
    }
}

pub(crate) fn slide_from_dash(g: &Game, id: usize, forward: bool) -> String {
    // People (105) and Traffic (106) store LEVELS = [100%, 50%, 25%, 0%], so
    // '+' should increase density (prev_level) and '-' should decrease it (cycle_level).
    if matches!(id, 50 | 65 | 79) {
        return dash_pick_step(id, forward);
    }
    let fwd = if matches!(id, 105 | 106) { !forward } else { forward };
    if fwd {
        run_action(g, id)
    } else {
        slide_back(g, id)
    }
}

pub(crate) fn search_action_ids(q: &str) -> Vec<usize> {
    let m = MENU.lock().unwrap();
    let hits = search_hits(m.index.iter().map(|f| (f.hay.as_str(), f.sec.as_str())), q);
    let mut out = Vec::new();
    for idx in hits {
        if let Some(f) = m.index.get(idx)
            && let Row::Action(id) = f.row
            && !matches!(id, 0..=2 | 7 | 20 | 21 | 34 | 45 | 89 | 200..=202 | 204 | 207..=209 | 211 | 212 | 223..=225)
            && !out.contains(&id)
        {
            out.push(id);
        }
    }
    out
}

pub(crate) fn draw_banner_at(px: &mut [u32], stride: i32, ox: i32, oy: i32, target_w: i32) -> Option<i32> {
    let h = banner_height(target_w)?;
    let (tw, th) = (target_w as usize, h as usize);
    let levels = banner_levels();
    let (sw, sh, src) = levels.iter().rev().find(|l| l.0 >= tw).unwrap_or(&levels[0]);
    let img = resample(src, *sw, *sh, tw, th);
    let bh = (px.len() as i32) / stride.max(1);
    for y in 0..th {
        let dy = oy + y as i32;
        if dy < 0 || dy >= bh {
            continue;
        }
        for x in 0..tw {
            let dx = ox + x as i32;
            if dx < 0 || dx >= stride {
                continue;
            }
            let p = img[y * tw + x];
            let a = p >> 24;
            if a == 0 {
                continue;
            }
            let dst = px[(dy * stride + dx) as usize];
            let c = |sh: u32| (((p >> sh) & 0xff) + ((dst >> sh) & 0xff) * (255 - a) / 255).min(255) << sh;
            px[(dy * stride + dx) as usize] = 0xff00_0000 | c(16) | c(8) | c(0);
        }
    }
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_unpacks_and_resizes() {
        let l = banner_levels();
        assert_eq!(l.iter().map(|x| x.0).collect::<Vec<_>>(), [1000, 750, 562, 422, 316]);
        assert!(l.iter().all(|(w, h, p)| p.len() == w * h && p.iter().all(|&c| c >> 24 == 255)));
        let flat = vec![0xff40_eeffu32; 20 * 4];
        assert!(resample(&flat, 20, 4, 13, 3).iter().chain(&resample(&flat, 20, 4, 31, 6)).all(|&c| c == 0xff40_eeff));
        let mut px = vec![0u32; 308 * 70];
        assert!(draw_banner(&mut px, 308, BAR) && banner_height(308) == Some(62) && banner_height(440) == Some(88));
    }

    #[test]
    #[ignore]
    fn menu_pngs() {
        let dir = std::path::PathBuf::from(std::env::var("WS_SHOT_DIR").unwrap_or(".".into()));
        crate::lang::set_code(&std::env::var("WS_SHOT_LANG").unwrap_or_default());
        for (name, section, row) in [("menu-player", 0, Row::Action(26)), ("menu-vehicles", 2, Row::Section(14)), ("menu-slider", 0, Row::Action(43)), ("menu-world-slider", 5, Row::Action(41))] {
            go_to(&mut MENU.lock().unwrap(), Some(section), row);
            let (w, h, px) = render(1080).unwrap();
            let rgb: Vec<u8> = px.iter().flat_map(|p| {
                let a = p >> 24;
                let c = |sh: u32| (((p >> sh) & 0xff) + 0x50 * (255 - a) / 255) as u8;
                [c(16), c(8), c(0)]
            }).collect();
            assert!(crate::shot::save(&dir.join(format!("{name}.png")), w as usize, h as usize, &rgb));
        }
    }

    #[test]
    fn sections_nest_and_keep_every_row() {
        let old = [26, 29, 51, 28, 103, 116, 132, 133, 129, 135, 136, 123, 43, 83, 84, 76, 77, 78, 138, 139, 81, 82, 50, 65, 79, 119, 120, 104, 101, 118, 102, 49, 27, 100, 110, 137, 124, 23, 24, 25, 109, 117, 52, 126, 64, 45, 46, 44, 63, 47, 66, 48, 61, 57, 58, 59, 54, 2, 10, 3, 40, 67, 68, 69, 70, 131, 4, 11, 71, 72, 22, 34, 20, 21, 32, 30, 36, 37, 38, 121, 111, 112, 107, 113, 39, 19, 33, 14, 15, 18, 16, 17, 12, 55, 56, 41, 122, 31, 115, 114, 105, 106, 134, 75, 73, 74, 0, 1, 53, 62, 128, 127, 9, 5, 6, 7, 13, 130, 35, 60];
        let all: Vec<usize> = SECTIONS.iter().flat_map(|x| x.2.iter().copied()).collect();
        assert!([85, 86, 87, 88, 89, 92, 93, 99, TOGGLE + 40, TOGGLE + 41, TOGGLE + crate::toggles::HIDE_PROMPTS].iter().all(|i| all.contains(i)));
        assert!(old.iter().all(|i| all.contains(i)), "{:?}", old.iter().filter(|i| !all.contains(i)).collect::<Vec<_>>());
        assert!((0..TOP).all(|k| parent(k).is_none()));
        assert!((TOP..SECTIONS.len()).all(|k| all.iter().filter(|&&i| i == SUB + k).count() == 1 && chain(k)[0] < TOP));
        assert_eq!(chain(15), [2, 15]);
        assert_eq!(SECTIONS[15].0, "Vehicle tuning");
        assert_eq!((SECTIONS[MONEY].0, SECTIONS[24].0, parent(24)), ("Money", "Keys", Some(11)));
        assert_eq!((SECTIONS[2].0, SECTIONS[6].0), ("Vehicles", "Police"));
        assert!([43, 105, 106, 143, 41, 55, 56, 46, 66, 83, 84, 52, 31, 12, 64].iter().all(|i| all.contains(i) || *i == 42));
        assert_eq!((step1(0, 4, true), step1(0, 4, false), step1(4, 4, true), step1(1, 4, false), step1(3, 4, false)), (1, 4, 1, 4, 2));
        assert!(slider(29).is_none() && slider(31) == Some((None, HOURS)));
    }

    #[test]
    fn every_slider_has_both_plus_and_minus_handlers() {
        let found: Vec<usize> = (0..320).filter(|&id| slider(id).is_some()).collect();
        assert_eq!(
            found,
            vec![12, 31, 41, 42, 43, 46, 50, 52, 55, 56, 64, 65, 66, 79, 83, 84, 94, 95, 96, 98, 99, 105, 106, 143, 226, 227, 228, 237, 238, 240, 241, 243, 246, 247, 248, 249, 254, 298, 299, 307],
            "update this test whenever adding/removing a slider so both + and - are verified"
        );
        // Verify pure-state sliders work in both directions via slide_back and forward actions.
        let dummy = Game {
            base: 0,
            build: &crate::build::BUILDS[0],
        };
        for id in [42, 43, 46, 55, 56, 64, 66, 98, 99, 105, 106, 143, 237, 238] {
            if id == 64 {
                // Quick pick starts unset (0) and wraps 1..=N once selected.
                let _ = slide_from_dash(&dummy, id, true);
            }
            let before = slider(id);
            let plus = slide_from_dash(&dummy, id, true);
            assert!(!plus.is_empty(), "slider {id} '+' returned empty");
            assert_ne!(slider(id), before, "slider {id} '+' did not advance");
            let minus = slide_from_dash(&dummy, id, false);
            assert!(!minus.is_empty(), "slider {id} '-' returned empty");
            assert_eq!(slider(id), before, "slider {id} '-' did not return to original");
        }
        // Verify People (105) & Traffic (106) dashboard visual bar & direction:
        // at default 100% (index 0), dashboard bar is full (3/4); '-' decreases to 50% (2/4) and '+' returns to 100% (3/4).
        for id in [105usize, 106usize] {
            crate::toggles::set_level(id - 105, 0);
            assert_eq!(action_info_for_dash(id).2, Some((Some(3), 4)));
            let minus_msg = slide_from_dash(&dummy, id, false);
            assert!(minus_msg.contains("50%"), "expected 50% after '-' on {id}, got {minus_msg}");
            assert_eq!(action_info_for_dash(id).2, Some((Some(2), 4)));
            let plus_msg = slide_from_dash(&dummy, id, true);
            assert!(plus_msg.contains("100%"), "expected 100% after '+' on {id}, got {plus_msg}");
            assert_eq!(action_info_for_dash(id).2, Some((Some(3), 4)));
        }
    }

    #[test]
    fn keys_cycle_and_skip_the_other() {
        use std::sync::atomic::AtomicU16;
        let (a, b) = (AtomicU16::new(0x7a), AtomicU16::new(0x7b));
        assert_eq!(super::next_key(&a, &b), 0x70);
        assert_eq!(super::next_key(&b, &a), 0x71);
        assert_eq!(super::key_name(0x77), "F8");
    }

    #[test]
    fn search_matches_words_synonyms_and_sections() {
        let rows = [("clear wanted level and heat", "police"), ("god mode", "player"), ("spawn a vehicle", "vehicles"), ("fix car", "car tuning"), ("to map waypoint", "teleport")];
        let find = |q: &str| search_hits(rows.iter().copied(), q);
        assert_eq!(find("WANTED"), [0]);
        assert_eq!(find("wanted clear"), [0]);
        assert_eq!(find("police"), [0]);
        assert_eq!(find("car"), [2, 3]);
        assert_eq!(find("tp"), [4]);
        assert_eq!(find("teleport"), [4]);
        assert!(find("xyzzy").is_empty());
        assert!(find("  ").is_empty());
        assert_eq!(jump(3, 20, 10), 13);
        assert_eq!(jump(3, 20, -10), 0);
        assert_eq!(jump(3, 20, i32::MAX), 19);
        assert_eq!(jump(3, 20, i32::MIN), 0);
    }

    fn english_keys() -> std::collections::BTreeSet<String> {
        use crate::{esp, jiggle, people, toggles};
        let mut v: Vec<&str> = Vec::new();
        v.extend(SECTIONS.iter().flat_map(|s| [s.0, s.1]));
        v.extend(ROOT.iter().copied().filter(|r| !["Jason", "Lucia"].contains(r)));
        v.extend(toggles::NAMES);
        v.extend(VEHICLE_CLASSES.iter().map(|c| c.1).chain(["Other", "D-pad down"]));
        v.extend(VAR_GROUPS.iter().chain(&CORNERS).chain(&jiggle::NAMES).chain(&jiggle::PART).chain(&people::NEAR_ACTIONS));
        v.extend(PEOPLE_GROUPS.iter().map(|g| g.1).chain(["Unnamed"]));
        v.extend(["game"].into_iter().chain(DIRTS.iter().map(|d| d.0)).chain(FLY_KEYS.iter().map(|f| f.1)));
        v.extend(toggles::WEATHERS.iter().map(|w| w.0).chain(toggles::VIGNETTES.iter().map(|w| w.0)).chain(toggles::FLY.iter().map(|w| w.0)).chain(esp::MODES.iter().map(|m| m.0)));
        v.extend(people::BUILTIN_KITS.iter().map(|k| k.0));
        v.extend(crate::character::STATES.into_iter().chain(crate::character::TEMPERS).chain(["Partners in Crime", "Breakdown", "Irredeemable", "Psycho (cracked)"]));
        {
            let m = MENU.lock().unwrap();
            let rows = (0..SECTIONS.len()).map(Row::Section).chain((0..TOGGLE + toggles::NAMES.len()).map(Row::Action)).chain((216..=233).map(Row::Action));
            for r in rows.chain([Row::Search, Row::Slot(0), Row::Saved(0), Row::Pick(0, 0), Row::Pick(0, 1)]) {
                v.push(help_en(&m, &r));
            }
            TRACKED.store(true, Ordering::Relaxed);
            v.push(help_en(&m, &Row::Action(32)));
            TRACKED.store(false, Ordering::Relaxed);
        }
        let retired = |s: &str| s.is_empty() || s.starts_with("Retired") || s.starts_with("(retired");
        let mut keys: std::collections::BTreeSet<String> = v.into_iter().filter(|s| !retired(s)).map(String::from).collect();
        for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let text = std::fs::read_to_string(e.unwrap().path()).unwrap_or_default();
            let src: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| [l, "
"]).collect();
            for (i, _) in src.match_indices("tr(\"") {
                if src[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let (mut s, mut it) = (String::new(), src[i + 4..].chars());
                while let Some(c) = it.next() {
                    match c {
                        '"' => break,
                        '\\' => s.extend(it.next()),
                        c => s.push(c),
                    }
                }
                keys.insert(s);
            }
        }
        keys
    }

    fn translations_dir() -> std::path::PathBuf {
        std::env::var_os("WORLDSMITH_TRANSLATIONS").map(std::path::PathBuf::from).unwrap_or_else(|| {
            let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
            [core.join("../translations"), core.join("../../worldsmith-public/translations")].into_iter().find(|d| d.is_dir()).unwrap_or_else(|| core.join("../translations"))
        })
    }

    #[test]
    fn every_language_has_every_string() {
        let keys = english_keys();
        let mut missing = Vec::new();
        for e in std::fs::read_dir(translations_dir()).into_iter().flatten().flatten() {
            let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if !name.ends_with(".toml") || name == "en.toml" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let have: std::collections::BTreeSet<&str> = text.lines().filter(|l| l.starts_with('"') && !l.trim_end().ends_with("= \"\"")).filter_map(|l| l[1..].split('"').next()).collect();
            let gone: Vec<&str> = keys.iter().map(String::as_str).filter(|k| !k.contains('"') && !have.contains(k)).collect();
            if !gone.is_empty() {
                missing.push(format!("{name}: {} missing: {gone:?}", gone.len()));
            }
        }
        assert!(missing.is_empty(), "translate every new string into every language:
{}", missing.join("
"));
    }

    #[test]
    fn en_toml() {
        let keys = english_keys();
        assert!(keys.len() > 300 && keys.contains("Invincible (god mode)") && keys.contains("Language") && keys.contains("ON"));
        assert!(!keys.contains("Jason") && !keys.contains("Mandy"), "game names are not ours to translate");
        let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let mut out = String::from(concat!(
            "# worldsmith menu text: the English originals. Written from the mod's code: do not edit by hand.\n",
            "#\n",
            "# To translate: copy this file to <language code>.toml (zh-CN.toml, de.toml, pt-BR.toml, ...),\n",
            "# set `language` to the language's own name, and translate the right-hand side of each line.\n",
            "# Keep the left-hand side exactly as it is. A line left out or empty shows the English.\n",
            "# Names from the game (people, vehicles, places) are not in here: they stay as the game has them.\n",
            "# How to send it: CONTRIBUTING.md.\n",
            "\n",
            "language = \"English\"\n",
            "# A Windows font for scripts Segoe UI lacks, e.g. \"Microsoft YaHei UI\" (Chinese), \"Yu Gothic UI\" (Japanese),\n",
            "# \"Malgun Gothic\" (Korean). Leave it out for Latin, Cyrillic or Greek.\n",
            "# font = \"\"\n",
            "\n",
            "[strings]\n",
        ));
        for k in &keys {
            out += &format!("{} = {}\n", q(k), q(k));
        }
        let dir = translations_dir();
        let path = dir.join("en.toml");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(out.as_str()) {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &out).unwrap();
            println!("{} written ({} strings): commit it", path.display(), keys.len());
        }
    }

    static RAW_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn raw_mouse_capture_diverts_and_restores_message_sink() {
        let _guard = RAW_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let msg_cls = wide("Message");
            let sink = CreateWindowExW(0, msg_cls.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
            assert!(!sink.is_null(), "failed to create HWND_MESSAGE sink");
            let overlay = CreateWindowExW(0, msg_cls.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
            assert!(!overlay.is_null(), "failed to create overlay test window");

            let orig = RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x02,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: sink,
            };
            let sz = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
            assert_ne!(RegisterRawInputDevices(&orig, 1, sz), 0, "initial mouse raw-input registration failed");
            assert_eq!(query_raw_device(0x02).map(|d| d.hwndTarget), Some(sink));

            // Divert to Tekila overlay while Modern UI is open
            sync_raw_input_capture(overlay, true, false);
            let diverted = query_raw_device(0x02).expect("mouse raw input should remain registered");
            assert_eq!(diverted.hwndTarget, overlay);
            assert_eq!(diverted.dwFlags, RIDEV_INPUTSINK);

            // Simulate VODKA re-registering mid-session; next tick must re-divert cleanly
            assert_ne!(RegisterRawInputDevices(&orig, 1, sz), 0);
            sync_raw_input_capture(overlay, true, false);
            assert_eq!(query_raw_device(0x02).map(|d| d.hwndTarget), Some(overlay));

            // Closing Modern UI must restore VODKA's exact HWND_MESSAGE sink and flags
            sync_raw_input_capture(overlay, false, false);
            let restored = query_raw_device(0x02).expect("original mouse raw input should be restored");
            assert_eq!(restored.hwndTarget, sink);
            assert_eq!(restored.dwFlags, RIDEV_INPUTSINK);

            // Clean up test registration and windows
            let rem = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_REMOVE, hwndTarget: std::ptr::null_mut() };
            let _ = RegisterRawInputDevices(&rem, 1, sz);
            DestroyWindow(overlay);
            DestroyWindow(sink);
        }
    }

    #[test]
    fn vehicle_display_names_parse_fallback_and_dual_search() {
        assert_eq!(format_vehicle_display_name("'19 Bravado Buffalo"), "Bravado Buffalo (2019)");
        assert_eq!(format_vehicle_display_name("'20 Declasse Impaler"), "Declasse Impaler (2020)");
        assert_eq!(format_vehicle_display_name("'64 Declasse Mamba GT"), "Declasse Mamba GT (1964)");
        assert_eq!(format_vehicle_display_name("'65 Vapid Dominator"), "Vapid Dominator (1965)");
        assert_eq!(format_vehicle_display_name("Progen Emerus"), "Progen Emerus");

        let tsv = "\
# comment
emerus\tProgen Emerus
buffalo4\t'19 Bravado Buffalo
mambagt\t'64 Declasse Mamba GT
badline_no_tab
empty_disp\t
";
        let map = parse_vehicle_display_names(tsv);
        assert_eq!(map.get("emerus").map(String::as_str), Some("Progen Emerus"));
        assert_eq!(map.get("buffalo4").map(String::as_str), Some("Bravado Buffalo (2019)"));
        assert_eq!(map.get("mambagt").map(String::as_str), Some("Declasse Mamba GT (1964)"));
        assert!(!map.contains_key("badline_no_tab"));
        assert!(!map.contains_key("empty_disp"));

        let mut entries = vec![
            Entry {
                name: "mambagt".into(),
                display: map.get("mambagt").cloned(),
                hash: 0x3344_5566,
                size: 4.3,
                path: vec!["Sports".into(), "mambagt".into()],
            },
            Entry {
                name: "buffalo4".into(),
                display: map.get("buffalo4").cloned(),
                hash: 0x4ee7_4355,
                size: 4.5,
                path: vec!["Sports".into(), "buffalo4".into()],
            },
            Entry {
                name: "unmapped_car".into(),
                display: map.get("unmapped_car").cloned(),
                hash: 0x1122_3344,
                size: 4.2,
                path: vec!["Sports".into(), "unmapped_car".into()],
            },
        ];
        // Alphabetical sort by manufacturer + model inside the same category.
        entries.sort_by(|a, b| a.display_name().to_ascii_lowercase().cmp(&b.display_name().to_ascii_lowercase()));
        assert_eq!(entries[0].display_name(), "Bravado Buffalo (2019)");
        assert_eq!(entries[1].display_name(), "Declasse Mamba GT (1964)");
        assert_eq!(entries[2].display_name(), "unmapped_car");

        // Search by real name, internal model, and year (4-digit or abbreviated) preserves hash.
        assert_eq!(find_vehicle_by_query(&entries, "buffalo4").map(|e| e.hash), Some(0x4ee7_4355));
        assert_eq!(find_vehicle_by_query(&entries, "Bravado Buffalo (2019)").map(|e| e.hash), Some(0x4ee7_4355));
        assert_eq!(find_vehicle_by_query(&entries, "2019").map(|e| e.hash), Some(0x4ee7_4355));
        assert_eq!(find_vehicle_by_query(&entries, "'64").map(|e| e.hash), Some(0x3344_5566));
        assert_eq!(find_vehicle_by_query(&entries, "unmapped_car").map(|e| e.hash), Some(0x1122_3344));
        assert!(vehicle_matches_query("Sports", "buffalo4", "Bravado Buffalo (2019)", "bravado 2019"));
        assert!(vehicle_matches_query("Sports", "buffalo4", "Bravado Buffalo (2019)", "'19"));
        assert!(vehicle_matches_query("Sports", "buffalo4", "Bravado Buffalo (2019)", "buffalo4"));
        assert!(!vehicle_matches_query("Sports", "buffalo4", "Bravado Buffalo (2019)", "1964"));
    }

    #[test]
    fn ll_keyboard_shield_blocks_gameplay_keys_and_allows_system_hotkeys() {
        // Gameplay & typing keys MUST be swallowed so GTA VI / TrueKeys / VODKA never see them
        for vk in [b'M' as u16, b'N' as u16, b'F' as u16, b'W' as u16, b'A' as u16, b'S' as u16, b'D' as u16, 0x20, 0x09, 0x1B, 0x0D, 0x08, 0x10, 0x11, 0x14] {
            assert!(!should_passthrough_ll_key(vk, false), "vk {vk:#x} must be shielded from game");
        }
        // System combos & Function keys (F8 toggle, F6 prompt, Alt+Tab, Alt+F4, Win) MUST pass through
        assert!(should_passthrough_ll_key(0x77, false)); // F8
        assert!(should_passthrough_ll_key(0x75, false)); // F6
        assert!(should_passthrough_ll_key(0x09, true));  // Alt+Tab
        assert!(should_passthrough_ll_key(0x73, true));  // Alt+F4
        assert!(should_passthrough_ll_key(0x5B, false)); // LWin
        assert!(should_passthrough_ll_key(0x12, false)); // Alt
        // Screen coordinate packing preserves negative multi-monitor and ultrawide coords exactly.
        for (x, y) in [(-1920, -400), (0, 0), (3440, 1440), (-1, 1080)] {
            assert_eq!(unpack_screen_pt(pack_screen_pt(x, y)), (x, y));
        }
        assert_eq!(mouse_btn_bit(WM_LBUTTONDOWN), MOUSE_BIT_L);
        assert_eq!(mouse_btn_bit(WM_LBUTTONUP), MOUSE_BIT_L);
        assert_eq!(mouse_btn_bit(WM_RBUTTONDOWN), MOUSE_BIT_R);
        assert_eq!(mouse_btn_bit(WM_MOUSEWHEEL), 0);
    }

    #[test]
    fn subclassed_raw_sink_blocks_wm_input_without_stealing_rid() {
        let _guard = RAW_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        static SINK_WM_INPUT_COUNT: AtomicU32 = AtomicU32::new(0);
        unsafe extern "system" fn fake_mod_sink_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if msg == WM_INPUT {
                SINK_WM_INPUT_COUNT.fetch_add(1, Ordering::SeqCst);
                return 0;
            }
            unsafe { DefWindowProcW(h, msg, wp, lp) }
        }
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let cls = wide("TekilaTestNativeInputRawMouse");
            let wc = WNDCLASSW { lpfnWndProc: Some(fake_mod_sink_proc), hInstance: inst, lpszClassName: cls.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            let sink = CreateWindowExW(0, cls.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
            assert!(!sink.is_null());
            let msg_cls = wide("Message");
            let overlay = CreateWindowExW(0, msg_cls.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
            assert!(!overlay.is_null());

            let sz = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
            let orig = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_INPUTSINK, hwndTarget: sink };
            assert_ne!(RegisterRawInputDevices(&orig, 1, sz), 0);

            sync_raw_input_capture(overlay, true, false);
            assert!(is_raw_sink_subclassed(sink), "custom raw-input sink must be subclassed");
            assert_eq!(
                query_raw_device(0x02).map(|d| d.hwndTarget),
                Some(sink),
                "subclassed raw-input sink must keep its RID so input mods do not fall back to the game window"
            );

            // While Modern UI is interactive, WM_INPUT to the sink MUST be dropped before reaching the mod.
            SINK_WM_INPUT_COUNT.store(0, Ordering::SeqCst);
            INTERACTIVE.store(true, Ordering::SeqCst);
            SendMessageW(sink, WM_INPUT, 0, 0);
            assert_eq!(SINK_WM_INPUT_COUNT.load(Ordering::SeqCst), 0);

            // When Modern UI is closed, WM_INPUT MUST pass through cleanly to the mod's original WndProc.
            INTERACTIVE.store(false, Ordering::SeqCst);
            BLOCK_GRACE_UNTIL.store(0, Ordering::SeqCst);
            OPEN.store(false, Ordering::SeqCst);
            SendMessageW(sink, WM_INPUT, 0, 0);
            assert_eq!(SINK_WM_INPUT_COUNT.load(Ordering::SeqCst), 1);

            sync_raw_input_capture(overlay, false, false);
            remove_raw_sinks();
            let rem = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_REMOVE, hwndTarget: std::ptr::null_mut() };
            let _ = RegisterRawInputDevices(&rem, 1, sz);
            DestroyWindow(overlay);
            DestroyWindow(sink);
            UnregisterClassW(cls.as_ptr(), inst);
        }
    }
}
