// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::icons::{self, ALL_WEAPON_CATS, VehicleIcon, WeaponIcon};
use crate::lang::tr;
use crate::locate::Game;
use crate::menu::{self, DashTail, Kind, SECTIONS, SUB, TOGGLE};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

/// True = Modern Neon Mouse Dashboard; False = Classic Compact Keyboard/Gamepad Menu.
pub static MODERN_UI: AtomicBool = AtomicBool::new(true);
/// Dock alignment: 0 = Left, 1 = Center, 2 = Right.
pub static DOCK: AtomicUsize = AtomicUsize::new(1);

// Tekila Vice Neon palette (0x00RRGGBB in pixel buffer, converted to BGR for GDI).
const BG_MAIN: u32 = 0x000A_0718;
const BG_SIDE: u32 = 0x0007_0512;
const BG_TOP: u32 = 0x000D_0920;
const BG_CARD: u32 = 0x0013_0E29;
const BG_CARD_HOV: u32 = 0x001E_1540;
const BG_INPUT: u32 = 0x000B_081C;
const BG_PILL: u32 = 0x0019_1333;
const BORDER_SUBTLE: u32 = 0x002B_2054;
const BORDER_GLOW: u32 = 0x00FF_2A85;
const CYAN: u32 = 0x0000_E5FF;
const MAGENTA: u32 = 0x00FF_2A85;
const CORAL: u32 = 0x00FF_7B3B;
const TEXT_HI: u32 = 0x00F6_F3FF;
const TEXT_MID: u32 = 0x00A6_9CC8;
const TEXT_DIM: u32 = 0x0071_6794;

fn rgb_to_bgr(c: u32) -> u32 {
    ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusInput {
    None,
    Global,
    Vehicle,
    Weapon,
    HashSpawn,
    ObjSearch,
    LandmarkSearch,
    AnimSearch,
    WardrobeSearch,
    KitName,
}

#[derive(Clone)]
pub enum DashCmd {
    RunAction(usize),
    Slide(usize, bool),
    SpawnVehicle { name: String, hash: u64, size: f32 },
    GiveWeapon { hash: u32, name: String },
    ApplyKit(usize),
    CycleSpeedUnit,
    ToggleAutoSupp,
    ToggleEquipHand,
    RefreshBody,
    CloseMenu,
    SwitchCompact,
    SpawnByHash(String),
    SpawnSpoonerObject { name: String, hash: u64 },
    TeleportLandmark(usize),
    PlayAnim(usize),
    StopAnim,
    RandomAnim,
    CycleAnimTarget,
    EquipWardrobe(usize),
    SpawnSavedVeh(usize),
    DeleteSavedVeh(usize),
    CycleKeybind(usize, bool),
    SpoonerDist(f32),
    SpoonerRot(f32, f32, f32),
    SandboxResetAll,
    StepLoadoutSlot(usize, bool),
    EquipBuilderLoadout,
    Profile(usize, usize),
    SaveBuilderLoadout(String),
    SaveCurrentLoadout(String),
    LoadBuilderFromBody,
    ClearBuilderLoadout,
    ApplySavedLoadout(usize),
    DeleteSavedLoadout(usize),
}

#[derive(Clone)]
enum HitAction {
    Tab(usize),
    SubTab(usize),
    SwitchCompact,
    CycleDock,
    Close,
    Focus(FocusInput),
    ClearSearch(FocusInput),
    ToggleVehClassDrop,
    PickVehClass(Option<String>),
    ToggleWepCatDrop,
    PickWepCat(Option<WeaponIcon>),
    Cmd(DashCmd),
    StartDrag,
    ConfirmRun(usize),
    CancelConfirm,
    ModalNoop,
    CategoryPanel(usize),
}

#[derive(Clone)]
struct HitBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    action: HitAction,
    tooltip: String,
    overlay_layer: bool,
}

struct DashState {
    tab: usize,             // 0..12 matching menu::SECTIONS top indices (default 2 = Vehicles)
    sub_tab: usize,         // 0 = primary view / spawner, 1+ = sub-sections
    scroll: i32,
    max_scroll: i32,
    hover_x: i32,
    hover_y: i32,
    focus: FocusInput,
    global_q: String,
    veh_q: String,
    kit_name: String,
    wep_q: String,
    hash_q: String,
    obj_q: String,
    landmark_q: String,
    anim_q: String,
    wardrobe_q: String,
    veh_class: Option<String>,
    veh_drop_open: bool,
    wep_cat: Option<WeaponIcon>,
    wep_drop_open: bool,
    weapons_cache: Vec<(u32, String, String, WeaponIcon)>,
    weapons_loaded: bool,
    hits: Vec<HitBox>,
    tooltip: String,
    dirty: bool,
    dragging: bool,
    drag_ox: i32,
    drag_oy: i32,
    custom_pos: Option<(i32, i32)>,
    last_w: i32,
    last_h: i32,
    fps: u32,
    fps_frames: u32,
    fps_t: Option<std::time::Instant>,
    confirm_action: Option<usize>,
}

static STATE: Mutex<DashState> = Mutex::new(DashState {
    tab: 2, // Vehicles first (hero grid!)
    sub_tab: 0,
    scroll: 0,
    max_scroll: 0,
    hover_x: -1,
    hover_y: -1,
    focus: FocusInput::None,
    global_q: String::new(),
    veh_q: String::new(),
    kit_name: String::new(),
    wep_q: String::new(),
    hash_q: String::new(),
    obj_q: String::new(),
    landmark_q: String::new(),
    anim_q: String::new(),
    wardrobe_q: String::new(),
    veh_class: None,
    veh_drop_open: false,
    wep_cat: None,
    wep_drop_open: false,
    weapons_cache: Vec::new(),
    weapons_loaded: false,
    hits: Vec::new(),
    tooltip: String::new(),
    dirty: true,
    dragging: false,
    drag_ox: 0,
    drag_oy: 0,
    custom_pos: None,
    last_w: 960,
    last_h: 650,
    fps: 0,
    fps_frames: 0,
    fps_t: None,
    confirm_action: None,
});

static QUEUE: Mutex<VecDeque<DashCmd>> = Mutex::new(VecDeque::new());
static TYPING_NOW: AtomicBool = AtomicBool::new(false);

/// Lock-free check used by the game's WndProc subclass and script thread to know when the user
/// is typing in a Modern UI search field.
pub fn is_typing() -> bool {
    TYPING_NOW.load(Ordering::Relaxed)
}

fn sync_typing(focus: FocusInput) {
    TYPING_NOW.store(focus != FocusInput::None, Ordering::Relaxed);
}

pub fn on_close() {
    TYPING_NOW.store(false, Ordering::Relaxed);
    if let Ok(mut st) = STATE.lock() {
        st.focus = FocusInput::None;
        st.dragging = false;
        st.veh_drop_open = false;
        st.wep_drop_open = false;
        st.confirm_action = None;
        st.hover_x = -1;
        st.hover_y = -1;
        st.tooltip.clear();
        st.dirty = true;
    }
}

fn category_caption(cat: WeaponIcon, pt: bool) -> &'static str {
    let default = icons::weapon_cat_label(cat, pt);
    if !pt { return default; }
    static CAPTIONS: std::sync::OnceLock<std::collections::HashMap<WeaponIcon, String>> = std::sync::OnceLock::new();
    CAPTIONS.get_or_init(|| {
        let data = crate::log::beside("catalog-labels.tsv")
            .and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
        let aliases = parse_catalog_labels(&data);
        ALL_WEAPON_CATS.iter().filter_map(|&kind| {
            let key = format!("category:{}", icons::weapon_cat_label(kind, false)).to_lowercase();
            aliases.get(&key).map(|v| (kind, (*v).to_string()))
        }).collect()
    }).get(&cat).map(String::as_str).unwrap_or(default)
}

fn parse_catalog_labels(data: &str) -> std::collections::HashMap<String, &str> {
    data.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let (id, label) = line.split_once('\t')?;
        let label = label.trim();
        let id = id.trim();
        if id.is_empty() || id.starts_with('#') || label.is_empty() ||
            label.chars().any(char::is_control) || label.chars().count() > 64 {
            return None;
        }
        Some((id.to_lowercase(), label))
    }).collect()
}

pub fn mark_dirty() {
    STATE.lock().unwrap().dirty = true;
}

pub fn panel_offset() -> Option<(i32, i32)> {
    STATE.lock().unwrap().custom_pos
}

pub fn reset_custom_pos() {
    STATE.lock().unwrap().custom_pos = None;
}

pub fn is_dragging() -> bool {
    STATE.lock().unwrap().dragging
}

pub fn on_open() {
    let need_weapons = {
        let mut st = STATE.lock().unwrap();
        st.dirty = true;
        st.veh_drop_open = false;
        st.wep_drop_open = false;
        st.confirm_action = None;
        if st.tab == 3 {
            QUEUE.lock().unwrap().push_back(DashCmd::RefreshBody);
        }
        !st.weapons_loaded
    };
    if need_weapons {
        // Runs IS_WEAPON_VALID batch filter on the script thread OUTSIDE the STATE lock.
        let aliases = crate::log::beside("catalog-labels.tsv")
            .and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
        let labels = parse_catalog_labels(&aliases);
        let list: Vec<(u32, String, String, WeaponIcon)> = crate::people::weapon_catalog_list()
            .into_iter()
            .map(|(h, en, pt)| {
                let c = icons::catalog_group(&en, &pt);
                let label = labels.get(&en.to_lowercase()).copied().unwrap_or(&pt);
                (h, en, label.to_owned(), c)
            })
            .collect();
        let mut st = STATE.lock().unwrap();
        if !list.is_empty() {
            st.weapons_cache = list;
            st.weapons_loaded = true;
        }
        st.dirty = true;
    }
}

pub fn on_mouse_move(x: i32, y: i32, screen_x: i32, screen_y: i32) -> bool {
    let mut st = STATE.lock().unwrap();
    if st.dragging {
        st.custom_pos = Some((screen_x - st.drag_ox, screen_y - st.drag_oy));
        st.dirty = true;
        return true;
    }
    if (st.hover_x - x).abs() > 1 || (st.hover_y - y).abs() > 1 {
        st.hover_x = x;
        st.hover_y = y;
        let tip = find_hit(&st.hits, x, y).map(|h| h.tooltip.clone()).unwrap_or_default();
        st.tooltip = tip;
        st.dirty = true;
        return true;
    }
    false
}

pub fn on_mouse_up() {
    let mut st = STATE.lock().unwrap();
    if st.dragging {
        st.dragging = false;
        st.dirty = true;
    }
}

pub fn on_mouse_wheel(delta: i32) {
    let mut st = STATE.lock().unwrap();
    if st.confirm_action.is_some() {
        return;
    }
    let step = if delta > 0 { -56 } else { 56 };
    st.scroll = (st.scroll + step).clamp(0, st.max_scroll.max(0));
    st.dirty = true;
}

pub fn on_mouse_down(x: i32, y: i32, screen_x: i32, screen_y: i32, win_x: i32, win_y: i32) {
    let hit = {
        let mut st = STATE.lock().unwrap();
        st.hover_x = x;
        st.hover_y = y;
        find_hit(&st.hits, x, y).map(|h| h.action.clone())
    };
    let mut st = STATE.lock().unwrap();
    st.dirty = true;
    let Some(act) = hit else {
        st.veh_drop_open = false;
        st.wep_drop_open = false;
        st.confirm_action = None;
        st.focus = FocusInput::None;
        sync_typing(st.focus);
        return;
    };
    match act {
        HitAction::Tab(t) => {
            st.tab = t;
            st.sub_tab = 0;
            st.scroll = 0;
            st.veh_drop_open = false;
            st.wep_drop_open = false;
            if t == 3 {
                QUEUE.lock().unwrap().push_back(DashCmd::RefreshBody);
            }
        }
        HitAction::SubTab(s) => {
            st.sub_tab = s;
            st.scroll = 0;
            st.veh_drop_open = false;
            st.wep_drop_open = false;
            if st.tab == 3 {
                QUEUE.lock().unwrap().push_back(DashCmd::RefreshBody);
            }
        }
        HitAction::SwitchCompact => {
            st.focus = FocusInput::None;
            sync_typing(st.focus);
            st.veh_drop_open = false;
            st.wep_drop_open = false;
            QUEUE.lock().unwrap().push_back(DashCmd::SwitchCompact);
        }
        HitAction::CycleDock => {
            let next = (DOCK.load(Ordering::Relaxed) + 1) % 3;
            DOCK.store(next, Ordering::Relaxed);
            st.custom_pos = None;
        }
        HitAction::Close => {
            st.focus = FocusInput::None;
            sync_typing(st.focus);
            QUEUE.lock().unwrap().push_back(DashCmd::CloseMenu);
        }
        HitAction::Focus(f) => {
            st.focus = f;
            sync_typing(st.focus);
            st.veh_drop_open = false;
            st.wep_drop_open = false;
        }
        HitAction::ClearSearch(f) => {
            match f {
                FocusInput::Global => st.global_q.clear(),
                FocusInput::Vehicle => st.veh_q.clear(),
                FocusInput::Weapon => st.wep_q.clear(),
                FocusInput::KitName => st.kit_name.clear(),
                FocusInput::HashSpawn => st.hash_q.clear(),
                FocusInput::ObjSearch => st.obj_q.clear(),
                FocusInput::LandmarkSearch => st.landmark_q.clear(),
                FocusInput::AnimSearch => st.anim_q.clear(),
                FocusInput::WardrobeSearch => st.wardrobe_q.clear(),
                FocusInput::None => {}
            }
            st.scroll = 0;
        }
        HitAction::ToggleVehClassDrop => {
            st.veh_drop_open = !st.veh_drop_open;
            st.wep_drop_open = false;
        }
        HitAction::PickVehClass(c) => {
            st.veh_class = c;
            st.veh_drop_open = false;
            st.scroll = 0;
        }
        HitAction::ToggleWepCatDrop => {
            st.wep_drop_open = !st.wep_drop_open;
            st.veh_drop_open = false;
        }
        HitAction::PickWepCat(c) => {
            st.wep_cat = c;
            st.wep_drop_open = false;
            st.scroll = 0;
        }
        HitAction::StartDrag => {
            st.dragging = true;
            st.drag_ox = screen_x - win_x;
            st.drag_oy = screen_y - win_y;
            st.veh_drop_open = false;
            st.wep_drop_open = false;
        }
        HitAction::Cmd(DashCmd::RunAction(33)) => {
            st.veh_drop_open = false;
            st.wep_drop_open = false;
            st.confirm_action = Some(33);
        }
        HitAction::Cmd(cmd) => {
            st.veh_drop_open = false;
            st.wep_drop_open = false;
            QUEUE.lock().unwrap().push_back(cmd);
        }
        HitAction::ConfirmRun(id) => {
            st.confirm_action = None;
            QUEUE.lock().unwrap().push_back(DashCmd::RunAction(id));
        }
        HitAction::CancelConfirm => {
            st.confirm_action = None;
        }
        HitAction::ModalNoop | HitAction::CategoryPanel(_) => {}
    }
}

fn clipboard_text() -> Option<String> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut core::ffi::c_void) -> i32;
        fn GetClipboardData(fmt: u32) -> *mut core::ffi::c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(hmem: *mut core::ffi::c_void) -> *const u16;
        fn GlobalUnlock(hmem: *mut core::ffi::c_void) -> i32;
    }
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(13 /* CF_UNICODETEXT */);
        let mut out = None;
        if !h.is_null() {
            let ptr = GlobalLock(h);
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 256 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s: String = String::from_utf16_lossy(slice)
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(64)
                    .collect();
                if !s.is_empty() {
                    out = Some(s);
                }
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

fn active_input_buf(st: &mut DashState) -> Option<&mut String> {
    match st.focus {
        FocusInput::Global => Some(&mut st.global_q),
        FocusInput::Vehicle => Some(&mut st.veh_q),
        FocusInput::Weapon => Some(&mut st.wep_q),
        FocusInput::KitName => Some(&mut st.kit_name),
        FocusInput::HashSpawn => Some(&mut st.hash_q),
        FocusInput::ObjSearch => Some(&mut st.obj_q),
        FocusInput::LandmarkSearch => Some(&mut st.landmark_q),
        FocusInput::AnimSearch => Some(&mut st.anim_q),
        FocusInput::WardrobeSearch => Some(&mut st.wardrobe_q),
        FocusInput::None => None,
    }
}

pub fn on_key_down(vk: u16) -> bool {
    let ctrl = unsafe { (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) as u16 & 0x8000) != 0 };
    on_key_down_ex(vk, ctrl)
}

pub fn on_key_down_ex(vk: u16, ctrl: bool) -> bool {
    let mut st = STATE.lock().unwrap();
    match vk {
        0x1B => {
            // ESC
            if st.confirm_action.is_some() {
                st.confirm_action = None;
                st.dirty = true;
                return true;
            }
            if st.veh_drop_open || st.wep_drop_open {
                st.veh_drop_open = false;
                st.wep_drop_open = false;
                st.dirty = true;
                return true;
            }
            if st.focus != FocusInput::None {
                st.focus = FocusInput::None;
                sync_typing(st.focus);
                st.dirty = true;
                return true;
            }
            QUEUE.lock().unwrap().push_back(DashCmd::CloseMenu);
            true
        }
        0x0D => {
            // Enter confirms an open modal dialog or executes Hash Spawn
            if let Some(id) = st.confirm_action.take() {
                QUEUE.lock().unwrap().push_back(DashCmd::RunAction(id));
                st.dirty = true;
                return true;
            }
            if st.focus == FocusInput::HashSpawn && !st.hash_q.trim().is_empty() {
                let raw = st.hash_q.trim().to_string();
                QUEUE.lock().unwrap().push_back(DashCmd::SpawnByHash(raw));
                st.dirty = true;
                return true;
            }
            false
        }
        0x08 => {
            // Backspace
            if let Some(buf) = active_input_buf(&mut st) {
                buf.pop();
                st.scroll = 0;
                st.dirty = true;
                return true;
            }
            false
        }
        0x56 => {
            // Ctrl+V paste into active input field (especially Hash / Name spawner!)
            if ctrl {
                if st.focus == FocusInput::None && st.tab == TAB_SPOONER && st.sub_tab == 0 {
                    st.focus = FocusInput::HashSpawn;
                    sync_typing(st.focus);
                }
                if let Some(clip) = clipboard_text() && let Some(buf) = active_input_buf(&mut st) {
                    for ch in clip.chars() {
                        if buf.len() >= 64 {
                            break;
                        }
                        buf.push(ch);
                    }
                    st.scroll = 0;
                    st.dirty = true;
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

pub fn on_char(ch: char) {
    if ch.is_control() {
        return;
    }
    let mut st = STATE.lock().unwrap();
    if st.confirm_action.is_some() {
        return;
    }
    let target = match st.focus {
        FocusInput::None => {
            // Auto-focus active tab search when typing directly!
            if st.tab == 2 && st.sub_tab == 0 {
                st.focus = FocusInput::Vehicle;
                sync_typing(st.focus);
                Some(&mut st.veh_q)
            } else if st.tab == 1 && st.sub_tab == 0 {
                st.focus = FocusInput::Weapon;
                sync_typing(st.focus);
                Some(&mut st.wep_q)
            } else if st.tab == TAB_SPOONER && st.sub_tab == 0 {
                st.focus = FocusInput::HashSpawn;
                sync_typing(st.focus);
                Some(&mut st.hash_q)
            } else if st.tab == TAB_SPOONER && st.sub_tab == 1 {
                st.focus = FocusInput::ObjSearch;
                sync_typing(st.focus);
                Some(&mut st.obj_q)
            } else if st.tab == 7 && st.sub_tab == 1 {
                st.focus = FocusInput::LandmarkSearch;
                sync_typing(st.focus);
                Some(&mut st.landmark_q)
            } else if st.tab == 3 {
                let subs_n = sub_sections_of(3).len();
                let has_dir = SECTIONS[3].2.iter().any(|&i| i < SUB && !matches!(i, 0..=2 | 7 | 20 | 21 | 34 | 45 | 50 | 65 | 79 | 89 | 200..=202 | 204 | 207..=209 | 211 | 212 | 223..=225));
                let anim_idx = subs_n + usize::from(has_dir);
                let ward_idx = anim_idx + 1;
                if st.sub_tab == anim_idx {
                    st.focus = FocusInput::AnimSearch;
                    sync_typing(st.focus);
                    Some(&mut st.anim_q)
                } else if st.sub_tab == ward_idx {
                    st.focus = FocusInput::WardrobeSearch;
                    sync_typing(st.focus);
                    Some(&mut st.wardrobe_q)
                } else {
                    st.focus = FocusInput::Global;
                    sync_typing(st.focus);
                    Some(&mut st.global_q)
                }
            } else {
                st.focus = FocusInput::Global;
                sync_typing(st.focus);
                Some(&mut st.global_q)
            }
        }
        _ => active_input_buf(&mut st),
    };
    if let Some(buf) = target && buf.len() < 64 {
        buf.push(ch);
        st.scroll = 0;
        st.dirty = true;
    }
}

fn find_hit(hits: &[HitBox], x: i32, y: i32) -> Option<&HitBox> {
    // Check overlay layer (dropdowns) first, in reverse draw order!
    hits.iter()
        .rev()
        .find(|h| h.overlay_layer && x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h)
        .or_else(|| hits.iter().rev().find(|h| !h.overlay_layer && x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h))
}

/// Drains and executes one queued dashboard command on the worker thread.
pub fn drain_commands(g: &Game) {
    let Some(cmd) = QUEUE.lock().unwrap().pop_front() else { return };
    let msg: Option<String> = match cmd {
        DashCmd::RunAction(id) => Some(menu::run_action_from_dash(g, id)),
        DashCmd::Slide(id, forward) => Some(menu::slide_from_dash(g, id, forward)),
        DashCmd::SpawnVehicle { name, hash, size } => {
            menu::set_status(tr("working...").into());
            Some(menu::spawn_entry(g, Kind::Vehicle, &name, hash, size))
        }
        DashCmd::GiveWeapon { hash, name } => {
            menu::set_status(tr("working...").into());
            Some(crate::people::give_weapon_by_hash(g, hash, &name))
        }
        DashCmd::ApplyKit(idx) => {
            menu::set_status(tr("working...").into());
            Some(crate::people::apply_weapon_kit(g, idx))
        }
        DashCmd::CycleSpeedUnit => Some(menu::cycle_speed_unit_from_dash()),
        DashCmd::ToggleAutoSupp => {
            let v = !crate::people::AUTO_SUPPRESSOR.load(Ordering::Relaxed);
            crate::people::AUTO_SUPPRESSOR.store(v, Ordering::Relaxed);
            Some(format!("{}: {}", if is_pt() { "Silenciador automático" } else { "Auto suppressor" }, if v { tr("on") } else { tr("off") }))
        }
        DashCmd::ToggleEquipHand => {
            let v = !crate::people::EQUIP_IN_HAND.load(Ordering::Relaxed);
            crate::people::EQUIP_IN_HAND.store(v, Ordering::Relaxed);
            Some(format!("{}: {}", if is_pt() { "Equipar na mão" } else { "Equip in hand" }, if v { tr("on") } else { tr("off") }))
        }
        DashCmd::RefreshBody => {
            crate::body::refresh_training();
            None
        }
        DashCmd::CloseMenu => {
            menu::close_from_dash();
            None
        }
        DashCmd::SwitchCompact => {
            MODERN_UI.store(false, Ordering::Relaxed);
            mark_dirty();
            Some(if is_pt() { "Modo compacto ativado (setas/teclado)".into() } else { "Compact mode enabled (keyboard/gamepad)".into() })
        }
        DashCmd::SpawnByHash(raw) => {
            menu::set_status(tr("working...").into());
            Some(crate::catalog_extra::spawn_by_hash_or_name(g, &raw))
        }
        DashCmd::SpawnSpoonerObject { name, hash } => {
            menu::set_status(tr("working...").into());
            Some(crate::spooner::spawn_object_in_front(g, &name, hash))
        }
        DashCmd::TeleportLandmark(idx) => {
            menu::set_status(tr("working...").into());
            Some(crate::catalog_extra::teleport_landmark(g, idx))
        }
        DashCmd::PlayAnim(idx) => Some(crate::catalog_extra::play_animation(g, idx)),
        DashCmd::StopAnim => Some(crate::catalog_extra::stop_animation()),
        DashCmd::RandomAnim => Some(crate::catalog_extra::play_random_animation(g)),
        DashCmd::CycleAnimTarget => {
            let cur = crate::catalog_extra::ANIM_TARGET.load(Ordering::Relaxed);
            let next = (cur + 1) % 3;
            crate::catalog_extra::ANIM_TARGET.store(next, Ordering::Relaxed);
            let lbl = match (next, is_pt()) {
                (0, true) => "Alvo da animação: Você",
                (1, true) => "Alvo da animação: NPC mais próximo",
                (_, true) => "Alvo da animação: Todos por perto",
                (0, false) => "Anim target: You",
                (1, false) => "Anim target: Nearest NPC",
                (_, false) => "Anim target: Nearby NPCs",
            };
            Some(lbl.into())
        }
        DashCmd::EquipWardrobe(idx) => Some(crate::catalog_extra::equip_wardrobe_piece(g, idx)),
        DashCmd::SpawnSavedVeh(idx) => {
            menu::set_status(tr("working...").into());
            Some(crate::kextras::spawn_saved_vehicle(g, idx))
        }
        DashCmd::DeleteSavedVeh(idx) => Some(crate::kextras::delete_saved_vehicle(idx)),
        DashCmd::CycleKeybind(act_id, fwd) => Some(crate::kextras::cycle_keybind(act_id, fwd)),
        DashCmd::SpoonerDist(delta) => Some(crate::spooner::adjust_distance(delta)),
        DashCmd::SpoonerRot(dp, dr, dy) => Some(crate::spooner::rotate_selected(dp, dr, dy)),
        DashCmd::SandboxResetAll => {
            crate::sandbox::reset_all();
            Some(if is_pt() { "Todos os brinquedos Sandbox desligados".into() } else { "All Sandbox toys turned off".into() })
        }
        DashCmd::StepLoadoutSlot(slot, fwd) => Some(crate::people::step_builder_slot(slot, fwd)),
        DashCmd::EquipBuilderLoadout => {
            menu::set_status(tr("working...").into());
            Some(crate::people::apply_builder_loadout(g))
        }
        DashCmd::Profile(i, op) => Some(crate::people::profile_action(g, i, op)),
        DashCmd::SaveBuilderLoadout(name) => Some(crate::people::save_builder_loadout(&name)),
        DashCmd::SaveCurrentLoadout(name) => Some(crate::people::save_current_loadout(&name)),
        DashCmd::LoadBuilderFromBody => Some(crate::people::load_builder_from_carried()),
        DashCmd::ClearBuilderLoadout => Some(crate::people::clear_builder()),
        DashCmd::ApplySavedLoadout(idx) => {
            menu::set_status(tr("working...").into());
            Some(crate::people::apply_saved_loadout(g, idx))
        }
        DashCmd::DeleteSavedLoadout(idx) => Some(crate::people::delete_saved_loadout(idx)),
    };
    if let Some(m) = msg {
        menu::set_status(m);
    }
    mark_dirty();
}

fn is_pt() -> bool {
    crate::lang::code().starts_with("pt")
}

// --- Software 2D Drawing Primitives (on straight RGB u32 buffer, premultiplied once at end) ---

fn fill_rect(px: &mut [u32], bw: i32, bh: i32, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(bw);
    let y1 = (y + h).min(bh);
    for py in y0..y1 {
        let row = (py * bw) as usize;
        for pxx in x0..x1 {
            px[row + pxx as usize] = 0xff00_0000 | rgb;
        }
    }
}

fn fill_hgrad(px: &mut [u32], bw: i32, bh: i32, x: i32, y: i32, w: i32, h: i32, c0: u32, c1: u32) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(bw);
    let y1 = (y + h).min(bh);
    let denom = (w - 1).max(1) as f32;
    for pxx in x0..x1 {
        let t = ((pxx - x) as f32 / denom).clamp(0.0, 1.0);
        let ch = |sh: u32| {
            let a = ((c0 >> sh) & 0xff) as f32;
            let b = ((c1 >> sh) & 0xff) as f32;
            (a + (b - a) * t) as u32 & 0xff
        };
        let col = 0xff00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0);
        for py in y0..y1 {
            px[(py * bw + pxx) as usize] = col;
        }
    }
}

fn fill_round_rect(px: &mut [u32], bw: i32, bh: i32, x: i32, y: i32, w: i32, h: i32, r: i32, rgb: u32, border: Option<u32>) {
    fill_round_rect_clip(px, bw, bh, 0, bh, x, y, w, h, r, rgb, border);
}

#[allow(clippy::too_many_arguments)]
fn fill_round_rect_clip(px: &mut [u32], bw: i32, bh: i32, clip_y0: i32, clip_y1: i32, x: i32, y: i32, w: i32, h: i32, r: i32, rgb: u32, border: Option<u32>) {
    if w <= 0 || h <= 0 {
        return;
    }
    let r = r.min(w / 2).min(h / 2).max(0);
    let x0 = x.max(0);
    let y0 = y.max(0).max(clip_y0);
    let x1 = (x + w).min(bw);
    let y1 = (y + h).min(bh).min(clip_y1);
    let rf = r as f32;
    for py in y0..y1 {
        let ly = py - y;
        let dy = if ly < r {
            (r - ly) as f32 - 0.5
        } else if ly >= h - r {
            (ly - (h - r)) as f32 + 0.5
        } else {
            0.0
        };
        for pxx in x0..x1 {
            let lx = pxx - x;
            let dx = if lx < r {
                (r - lx) as f32 - 0.5
            } else if lx >= w - r {
                (lx - (w - r)) as f32 + 0.5
            } else {
                0.0
            };
            let dist = if dx > 0.0 && dy > 0.0 { dx.hypot(dy) } else { 0.0 };
            if dist > rf + 0.5 {
                continue;
            }
            let on_edge = if dx > 0.0 && dy > 0.0 {
                dist >= rf - 1.1
            } else {
                lx == 0 || lx == w - 1 || ly == 0 || ly == h - 1
            };
            let col = if on_edge { border.unwrap_or(rgb) } else { rgb };
            let cov = if dist > rf - 0.5 { (rf + 0.5 - dist).clamp(0.0, 1.0) } else { 1.0 };
            if cov >= 0.99 {
                px[(py * bw + pxx) as usize] = 0xff00_0000 | col;
            } else if cov > 0.01 {
                icons::blend_px(px, bw, bh, pxx, py, col, cov);
            }
        }
    }
}

fn fill_round_grad(px: &mut [u32], bw: i32, bh: i32, x: i32, y: i32, w: i32, h: i32, r: i32, c0: u32, c1: u32) {
    if w <= 0 || h <= 0 {
        return;
    }
    let r = r.min(w / 2).min(h / 2).max(0);
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(bw);
    let y1 = (y + h).min(bh);
    let rf = r as f32;
    let denom = (w - 1).max(1) as f32;
    for py in y0..y1 {
        let ly = py - y;
        let dy = if ly < r { (r - ly) as f32 - 0.5 } else if ly >= h - r { (ly - (h - r)) as f32 + 0.5 } else { 0.0 };
        for pxx in x0..x1 {
            let lx = pxx - x;
            let dx = if lx < r { (r - lx) as f32 - 0.5 } else if lx >= w - r { (lx - (w - r)) as f32 + 0.5 } else { 0.0 };
            let dist = if dx > 0.0 && dy > 0.0 { dx.hypot(dy) } else { 0.0 };
            if dist > rf + 0.5 {
                continue;
            }
            let t = (lx as f32 / denom).clamp(0.0, 1.0);
            let ch = |sh: u32| {
                let a = ((c0 >> sh) & 0xff) as f32;
                let b = ((c1 >> sh) & 0xff) as f32;
                (a + (b - a) * t) as u32 & 0xff
            };
            let col = (ch(16) << 16) | (ch(8) << 8) | ch(0);
            let cov = if dist > rf - 0.5 { (rf + 0.5 - dist).clamp(0.0, 1.0) } else { 1.0 };
            if cov >= 0.99 {
                px[(py * bw + pxx) as usize] = 0xff00_0000 | col;
            } else if cov > 0.01 {
                icons::blend_px(px, bw, bh, pxx, py, col, cov);
            }
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

struct TextDraw {
    text: String,
    rect: RECT,
    rgb: u32,
    size: u8, // 0=small(12), 1=body(14), 2=bold(14b), 3=title(18b), 4=tiny(11b)
    align: u32,
}

// Sidebar layout order (matching menu::SECTIONS top 0..12 + dedicated Sandbox tab)
const TAB_SANDBOX: usize = 12;
const TAB_SPOONER: usize = 13;
const SIDEBAR_TRAINER: [usize; 11] = [2, 1, 0, 3, 4, 5, 6, 7, 8, 9, TAB_SANDBOX];
const TAB_SPEEDO: usize = 14;
const SIDEBAR_SYSTEM: [usize; 3] = [10, TAB_SPEEDO, 11];

/// Rows the compact menu opens as a list or a text box: this panel has no list or box for them,
/// so they stay out of its sub-tabs (People and Jason & Lucia moved them into sub-sections).
fn dash_hidden(id: usize) -> bool {
    matches!(id, 45 | 50 | 65 | 79 | 89 | 211 | 212)
}

fn collect_section_items(sec_idx: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for &item in SECTIONS[sec_idx].2 {
        if item >= SUB {
            let sub_k = item - SUB;
            if sub_k < SECTIONS.len() {
                for &sub_item in SECTIONS[sub_k].2 {
                    if sub_item < SUB && !dash_hidden(sub_item) {
                        out.push(sub_item);
                    }
                }
            }
        } else if !dash_hidden(item) {
            out.push(item);
        }
    }
    out
}

fn sub_sections_of(sec_idx: usize) -> Vec<usize> {
    SECTIONS[sec_idx]
        .2
        .iter()
        .copied()
        .filter(|&i| i >= SUB && (i - SUB) < SECTIONS.len())
        .map(|i| i - SUB)
        .filter(|&k| !collect_section_items(k).is_empty())
        .collect()
}

pub fn render(client_h: i32) -> Option<(i32, i32, Vec<u32>)> {
    let k = (client_h as f32 / 1080.0).clamp(0.75, 2.0);
    let s = |v: i32| (v as f32 * k).round() as i32;
    let (w, h) = (s(960), s(650));

    // Snapshot state + vehicle list + status
    let (
        tab,
        sub_tab,
        scroll,
        hx,
        hy,
        focus,
        global_q,
        veh_q,
        wep_q,
        kit_name,
        hash_q,
        obj_q,
        landmark_q,
        anim_q,
        wardrobe_q,
        veh_class,
        veh_drop_open,
        wep_cat,
        wep_drop_open,
        weapons_cache,
        tooltip,
        fps,
        confirm_action,
    ) = {
        let mut st = STATE.lock().unwrap();
        st.last_w = w;
        st.last_h = h;
        st.fps_frames += 1;
        let now = std::time::Instant::now();
        match st.fps_t {
            None => st.fps_t = Some(now),
            Some(t) if t.elapsed().as_millis() >= 1000 => {
                st.fps = st.fps_frames;
                st.fps_frames = 0;
                st.fps_t = Some(now);
            }
            _ => {}
        }
        (
            st.tab,
            st.sub_tab,
            st.scroll,
            st.hover_x,
            st.hover_y,
            st.focus,
            st.global_q.clone(),
            st.veh_q.clone(),
            st.wep_q.clone(),
            st.kit_name.clone(),
            st.hash_q.clone(),
            st.obj_q.clone(),
            st.landmark_q.clone(),
            st.anim_q.clone(),
            st.wardrobe_q.clone(),
            st.veh_class.clone(),
            st.veh_drop_open,
            st.wep_cat,
            st.wep_drop_open,
            st.weapons_cache.clone(),
            st.tooltip.clone(),
            st.fps,
            st.confirm_action,
        )
    };

    let pt = is_pt();
    let vehicles = menu::vehicle_entries_snapshot();
    let status_text = menu::status_snapshot();

    let mut px = vec![0u32; (w * h) as usize];
    let mut texts: Vec<TextDraw> = Vec::with_capacity(256);
    let mut hits: Vec<HitBox> = Vec::with_capacity(256);

    let is_hov = |rx: i32, ry: i32, rw: i32, rh: i32| hx >= rx && hx < rx + rw && hy >= ry && hy < ry + rh;

    // 1. Main frame + sidebar + top bar + bottom footer
    let side_w = s(205);
    let top_h = s(52);
    let foot_h = s(36);
    fill_round_rect(&mut px, w, h, 0, 0, w, h, s(12), BG_MAIN, Some(BORDER_SUBTLE));
    fill_rect(&mut px, w, h, 1, 1, side_w - 1, h - 2, BG_SIDE);
    fill_rect(&mut px, w, h, side_w, 1, w - side_w - 1, top_h - 1, BG_TOP);
    fill_rect(&mut px, w, h, side_w, h - foot_h, w - side_w - 1, foot_h - 1, BG_TOP);
    // Neon divider lines
    fill_hgrad(&mut px, w, h, 1, 1, w - 2, s(3), MAGENTA, CYAN);
    fill_rect(&mut px, w, h, side_w, s(4), 1, h - s(5), BORDER_SUBTLE);
    fill_rect(&mut px, w, h, side_w + 1, top_h, w - side_w - 2, 1, BORDER_SUBTLE);
    fill_hgrad(&mut px, w, h, side_w + 1, h - foot_h, w - side_w - 2, 1, MAGENTA, CYAN);

    // 2. Tekila Trainer banner on top-left of sidebar
    let ban_w = side_w - s(16);
    let ban_h = menu::draw_banner_at(&mut px, w, s(8), s(10), ban_w).unwrap_or(s(44));
    hits.push(HitBox {
        x: 0,
        y: 0,
        w: side_w,
        h: ban_h + s(16),
        action: HitAction::StartDrag,
        tooltip: if pt { "Arraste para mover o painel".into() } else { "Drag to move panel".into() },
        overlay_layer: false,
    });

    // 3. Sidebar Navigation
    let mut sy = ban_h + s(16);
    let draw_side_header = |texts: &mut Vec<TextDraw>, sy: &mut i32, label: &str| {
        texts.push(TextDraw {
            text: label.to_string(),
            rect: RECT { left: s(14), top: *sy, right: side_w - s(10), bottom: *sy + s(16) },
            rgb: CYAN,
            size: 4,
            align: DT_LEFT,
        });
        *sy += s(18);
    };
    draw_side_header(&mut texts, &mut sy, "TEKILA TRAINER");
    for &sec_idx in &SIDEBAR_TRAINER {
        let item_h = s(29);
        let active = tab == sec_idx && global_q.is_empty();
        let hov = is_hov(s(8), sy, side_w - s(16), item_h);
        if active {
            fill_round_rect(&mut px, w, h, s(8), sy, side_w - s(16), item_h, s(7), 0x001E_133D, Some(0x0049_256E));
            fill_round_grad(&mut px, w, h, s(8), sy + s(4), s(4), item_h - s(8), s(2), MAGENTA, CORAL);
        } else if hov {
            fill_round_rect(&mut px, w, h, s(8), sy, side_w - s(16), item_h, s(7), BG_CARD, None);
        }
        let (label, tip) = if sec_idx == TAB_SANDBOX {
            let n = crate::sandbox::active_count();
            let lbl = if n > 0 { format!("Sandbox ({n})") } else { "Sandbox (24)".into() };
            let tp = if pt { "24 brinquedos de física: Tornado, Buraco Negro, Telecinese...".into() } else { "24 physics toys: Tornado, Black Hole, Telekinesis...".into() };
            (lbl, tp)
        } else if sec_idx == TAB_SPOONER {
            let on = crate::spooner::is_active();
            let lbl = if on {
                if pt { "Spooner & Hash ●".into() } else { "Spooner & Hash ●".into() }
            } else {
                "Spooner & Hash".into()
            };
            let tp = if pt { "Editor 3D (Spooner), 4.800+ objetos e Spawn por Hash (Ctrl+V)".into() } else { "3D Spooner Editor, 4,800+ objects & Spawn by Hash (Ctrl+V)".into() };
            (lbl, tp)
        } else {
            (tr(SECTIONS[sec_idx].0).to_string(), tr(SECTIONS[sec_idx].1).to_string())
        };
        texts.push(TextDraw {
            text: label,
            rect: RECT { left: s(20), top: sy, right: side_w - s(14), bottom: sy + item_h },
            rgb: if active { TEXT_HI } else if hov { 0x00E4_DCFF } else { TEXT_MID },
            size: if active { 2 } else { 1 },
            align: DT_LEFT,
        });
        hits.push(HitBox {
            x: s(8),
            y: sy,
            w: side_w - s(16),
            h: item_h,
            action: HitAction::Tab(sec_idx),
            tooltip: tip,
            overlay_layer: false,
        });
        sy += item_h + s(2);
    }
    sy += s(6);
    draw_side_header(&mut texts, &mut sy, if pt { "SISTEMA" } else { "SYSTEM" });
    for &sec_idx in &SIDEBAR_SYSTEM {
        let item_h = s(29);
        let active = tab == sec_idx && global_q.is_empty();
        let hov = is_hov(s(8), sy, side_w - s(16), item_h);
        if active {
            fill_round_rect(&mut px, w, h, s(8), sy, side_w - s(16), item_h, s(7), 0x001E_133D, Some(0x0049_256E));
            fill_round_grad(&mut px, w, h, s(8), sy + s(4), s(4), item_h - s(8), s(2), CYAN, MAGENTA);
        } else if hov {
            fill_round_rect(&mut px, w, h, s(8), sy, side_w - s(16), item_h, s(7), BG_CARD, None);
        }
        texts.push(TextDraw {
            text: tr(if sec_idx == TAB_SPEEDO { "Speedometer" } else { SECTIONS[sec_idx].0 }).to_string(),
            rect: RECT { left: s(20), top: sy, right: side_w - s(14), bottom: sy + item_h },
            rgb: if active { TEXT_HI } else if hov { 0x00E4_DCFF } else { TEXT_MID },
            size: if active { 2 } else { 1 },
            align: DT_LEFT,
        });
        hits.push(HitBox {
            x: s(8),
            y: sy,
            w: side_w - s(16),
            h: item_h,
            action: HitAction::Tab(sec_idx),
            tooltip: tr(if sec_idx == TAB_SPEEDO { "Speedometer" } else { SECTIONS[sec_idx].1 }).to_string(),
            overlay_layer: false,
        });
        sy += item_h + s(2);
    }
    // Sidebar footer hint
    texts.push(TextDraw {
        text: format!("F8 {}  ·  Tekila v{}", if pt { "Fechar" } else { "Close" }, env!("CARGO_PKG_VERSION")),
        rect: RECT { left: s(12), top: h - s(28), right: side_w - s(10), bottom: h - s(8) },
        rgb: TEXT_DIM,
        size: 0,
        align: DT_LEFT,
    });

    // 4. Top Header Bar (Drag zone + Global Search + Compact Toggle + Dock + Close)
    hits.push(HitBox {
        x: side_w,
        y: 0,
        w: w - side_w,
        h: top_h,
        action: HitAction::StartDrag,
        tooltip: if pt { "Arraste para mover o painel".into() } else { "Drag to move panel".into() },
        overlay_layer: false,
    });
    let gs_x = side_w + s(16);
    let gs_y = s(11);
    let gs_w = s(310);
    let gs_h = s(30);
    let gs_active = focus == FocusInput::Global;
    fill_round_rect(&mut px, w, h, gs_x, gs_y, gs_w, gs_h, s(7), BG_INPUT, Some(if gs_active { CYAN } else { BORDER_SUBTLE }));
    let gs_disp = if global_q.is_empty() {
        if gs_active { "|".to_string() } else if pt { "Buscar função, carro ou arma...".into() } else { "Search feature, vehicle, weapon...".into() }
    } else if gs_active {
        format!("{global_q}|")
    } else {
        global_q.clone()
    };
    texts.push(TextDraw {
        text: gs_disp,
        rect: RECT { left: gs_x + s(10), top: gs_y, right: gs_x + gs_w - s(26), bottom: gs_y + gs_h },
        rgb: if global_q.is_empty() { TEXT_DIM } else { TEXT_HI },
        size: 1,
        align: DT_LEFT,
    });
    hits.push(HitBox {
        x: gs_x,
        y: gs_y,
        w: gs_w,
        h: gs_h,
        action: HitAction::Focus(FocusInput::Global),
        tooltip: if pt { "Busca rápida global".into() } else { "Quick global search".into() },
        overlay_layer: false,
    });
    if !global_q.is_empty() {
        let cx = gs_x + gs_w - s(24);
        texts.push(TextDraw {
            text: "✕".into(),
            rect: RECT { left: cx, top: gs_y, right: cx + s(20), bottom: gs_y + gs_h },
            rgb: TEXT_MID,
            size: 0,
            align: DT_CENTER,
        });
        hits.push(HitBox { x: cx, y: gs_y, w: s(24), h: gs_h, action: HitAction::ClearSearch(FocusInput::Global), tooltip: String::new(), overlay_layer: false });
    }

    // Header right buttons: [Compacto] [Ancorar] [FPS] [X]
    let close_w = s(32);
    let close_x = w - s(12) - close_w;
    let close_hov = is_hov(close_x, gs_y, close_w, gs_h);
    fill_round_rect(&mut px, w, h, close_x, gs_y, close_w, gs_h, s(7), if close_hov { 0x0066_1836 } else { BG_PILL }, Some(if close_hov { MAGENTA } else { BORDER_SUBTLE }));
    texts.push(TextDraw { text: "✕".into(), rect: RECT { left: close_x, top: gs_y, right: close_x + close_w, bottom: gs_y + gs_h }, rgb: TEXT_HI, size: 2, align: DT_CENTER });
    hits.push(HitBox { x: close_x, y: gs_y, w: close_w, h: gs_h, action: HitAction::Close, tooltip: if pt { "Fechar menu (F8)".into() } else { "Close menu (F8)".into() }, overlay_layer: false });

    let dock_label = match (DOCK.load(Ordering::Relaxed) % 3, pt) {
        (0, true) => "Pos: Esq",
        (1, true) => "Pos: Centro",
        (_, true) => "Pos: Dir",
        (0, false) => "Dock: Left",
        (1, false) => "Dock: Center",
        (_, false) => "Dock: Right",
    };
    let dock_w = s(96);
    let dock_x = close_x - s(8) - dock_w;
    let dock_hov = is_hov(dock_x, gs_y, dock_w, gs_h);
    fill_round_rect(&mut px, w, h, dock_x, gs_y, dock_w, gs_h, s(7), if dock_hov { BG_CARD_HOV } else { BG_PILL }, Some(if dock_hov { CYAN } else { BORDER_SUBTLE }));
    texts.push(TextDraw { text: dock_label.into(), rect: RECT { left: dock_x, top: gs_y, right: dock_x + dock_w, bottom: gs_y + gs_h }, rgb: TEXT_HI, size: 0, align: DT_CENTER });
    hits.push(HitBox { x: dock_x, y: gs_y, w: dock_w, h: gs_h, action: HitAction::CycleDock, tooltip: if pt { "Alternar posição do painel (Esquerda / Centro / Direita)".into() } else { "Switch panel dock position".into() }, overlay_layer: false });

    let comp_w = s(106);
    let comp_x = dock_x - s(8) - comp_w;
    let comp_hov = is_hov(comp_x, gs_y, comp_w, gs_h);
    fill_round_grad(&mut px, w, h, comp_x, gs_y, comp_w, gs_h, s(7), if comp_hov { CORAL } else { MAGENTA }, if comp_hov { MAGENTA } else { CORAL });
    texts.push(TextDraw {
        text: if pt { "Modo Compacto" } else { "Compact Mode" }.into(),
        rect: RECT { left: comp_x, top: gs_y, right: comp_x + comp_w, bottom: gs_y + gs_h },
        rgb: 0x00FF_FFFF,
        size: 4,
        align: DT_CENTER,
    });
    hits.push(HitBox {
        x: comp_x,
        y: gs_y,
        w: comp_w,
        h: gs_h,
        action: HitAction::SwitchCompact,
        tooltip: if pt { "Voltar para o menu compacto clássico (teclado/controle)".into() } else { "Switch to classic compact menu (keyboard/gamepad)".into() },
        overlay_layer: false,
    });

    if fps > 0 {
        let fps_w = s(64);
        let fps_x = comp_x - s(8) - fps_w;
        texts.push(TextDraw {
            text: format!("{fps} UI"),
            rect: RECT { left: fps_x, top: gs_y, right: fps_x + fps_w, bottom: gs_y + gs_h },
            rgb: CYAN,
            size: 4,
            align: DT_RIGHT,
        });
    }

    // 5. Main Content Viewport
    let cx = side_w + s(18);
    let cy = top_h + s(12);
    let cw = w - side_w - s(36);
    let ch = h - top_h - foot_h - s(20);
    let clip_top = top_h + s(6);
    let clip_bot = h - foot_h - s(6);

    let mut scroll_clip: Option<(usize, usize, i32, i32)> = None;
    let content_h = if !global_q.is_empty() {
        // GLOBAL SEARCH VIEW (features + vehicles + weapons!)
        paint_global_search(
            &mut px,
            w,
            h,
            &mut texts,
            &mut hits,
            &mut scroll_clip,
            cx,
            cy,
            cw,
            clip_top,
            clip_bot,
            scroll,
            &global_q,
            &vehicles,
            &weapons_cache,
            hx,
            hy,
            s,
            pt,
        )
    } else if tab == 2 || tab == TAB_SPEEDO {
        // VEHICLES HERO VIEW
        paint_vehicles_tab(
            tab == TAB_SPEEDO,
            &mut px,
            w,
            h,
            &mut texts,
            &mut hits,
            &mut scroll_clip,
            cx,
            cy,
            cw,
            clip_top,
            clip_bot,
            sub_tab,
            scroll,
            focus,
            &veh_q,
            veh_class.as_deref(),
            veh_drop_open,
            &vehicles,
            hx,
            hy,
            s,
            pt,
        )
    } else if tab == 1 {
        // WEAPONS HERO VIEW
        paint_weapons_tab(
            &mut px,
            w,
            h,
            &mut texts,
            &mut hits,
            &mut scroll_clip,
            cx,
            cy,
            cw,
            clip_top,
            clip_bot,
            sub_tab,
            scroll,
            focus,
            &wep_q,
            &kit_name,
            wep_cat,
            wep_drop_open,
            &weapons_cache,
            hx,
            hy,
            s,
            pt,
        )
    } else if tab == TAB_SANDBOX {
        // SANDBOX (24 PHYSICS TOYS!)
        paint_sandbox_tab(
            &mut px,
            w,
            h,
            &mut texts,
            &mut hits,
            &mut scroll_clip,
            cx,
            cy,
            cw,
            clip_bot,
            scroll,
            hx,
            hy,
            s,
            pt,
        )
    } else if tab == TAB_SPOONER {
        // SPOONER 3D EDITOR + SPAWN BY HASH (Ctrl+V) + 4,800+ OBJECTS
        paint_spooner_hash_tab(
            &mut px,
            w,
            h,
            &mut texts,
            &mut hits,
            &mut scroll_clip,
            cx,
            cy,
            cw,
            clip_bot,
            sub_tab,
            scroll,
            focus,
            &hash_q,
            &obj_q,
            hx,
            hy,
            s,
            pt,
        )
    } else {
        // ALL OTHER SECTIONS (Player, Body & Clothes + Anims + Wardrobe 17k, People, World, Police, Teleport + Landmarks 1.4k, Money, Story, Camera & HUD, Menu + Keybinds)
        paint_generic_section(
            &mut px,
            w,
            h,
            &mut texts,
            &mut hits,
            &mut scroll_clip,
            tab,
            sub_tab,
            cx,
            cy,
            cw,
            clip_top,
            clip_bot,
            scroll,
            focus,
            &landmark_q,
            &anim_q,
            &wardrobe_q,
            hx,
            hy,
            s,
            pt,
        )
    };

    // Repaint clean bottom footer band & neon divider AFTER scrollable content so nothing can ever bleed into it!
    fill_rect(&mut px, w, h, side_w + 1, h - foot_h, w - side_w - 2, foot_h - 1, BG_TOP);
    fill_hgrad(&mut px, w, h, side_w + 1, h - foot_h, w - side_w - 2, 1, MAGENTA, CYAN);

    let max_scroll = (content_h - ch).max(0);

    // Scrollbar indicator if scrollable
    if max_scroll > 0 {
        let sb_x = w - s(8);
        let sb_h = ch;
        let thumb_h = ((ch as f32 / (ch + max_scroll) as f32) * sb_h as f32).max(s(28) as f32) as i32;
        let thumb_y = cy + ((scroll as f32 / max_scroll as f32) * (sb_h - thumb_h) as f32) as i32;
        fill_round_rect(&mut px, w, h, sb_x, cy, s(4), sb_h, s(2), 0x0016_102E, None);
        fill_round_grad(&mut px, w, h, sb_x, thumb_y, s(4), thumb_h, s(2), MAGENTA, CYAN);
    }

    // 6. Bottom Status / Toast Bar
    let foot_y = h - foot_h;
    let footer_msg = if !status_text.is_empty() {
        status_text
    } else if !tooltip.is_empty() {
        tooltip
    } else if pt {
        "Tekila Trainer — Baseado em worldsmith (GPL-3.0) · Use o scroll do mouse para navegar".into()
    } else {
        "Tekila Trainer — Based on worldsmith (GPL-3.0) · Scroll mouse wheel to browse".into()
    };
    texts.push(TextDraw {
        text: footer_msg,
        rect: RECT { left: side_w + s(18), top: foot_y, right: w - s(18), bottom: h },
        rgb: CYAN,
        size: 0,
        align: DT_LEFT,
    });

    // GDI draws text last. Keep the scroll indices and clip only earlier labels.
    let category_clip = hits.iter().find_map(|hit| match hit.action {
        HitAction::CategoryPanel(first) => Some((first, hit.x, hit.y, hit.w, hit.h)),
        _ => None,
    });
    // 6b. Confirmation modal overlay (e.g. Max out vehicle upgrades)
    let mut modal_clip: Option<(usize, i32, i32, i32, i32)> = None;
    if let Some(act_id) = confirm_action {
        let dim_rgb = |c: u32, mul: f32| -> u32 {
            let r = (((c >> 16) & 0xff) as f32 * mul) as u32;
            let g = (((c >> 8) & 0xff) as f32 * mul) as u32;
            let b = ((c & 0xff) as f32 * mul) as u32;
            (r << 16) | (g << 8) | b
        };
        for p in px.iter_mut() {
            let a = *p & 0xff00_0000;
            if a != 0 {
                *p = a | dim_rgb(*p & 0x00ff_ffff, 0.34);
            }
        }
        for td in texts.iter_mut() {
            td.rgb = dim_rgb(td.rgb, 0.38);
        }

        let mw = s(436);
        let mh = s(192);
        let mx = (w - mw) / 2;
        let my = (h - mh) / 2;
        modal_clip = Some((texts.len(), mx, my, mw, mh));

        // Neon outer glow + modal card + gradient top accent bar
        fill_round_rect(&mut px, w, h, mx - s(2), my - s(2), mw + s(4), mh + s(4), s(16), 0x001D_0D38, Some(MAGENTA));
        fill_round_rect(&mut px, w, h, mx, my, mw, mh, s(14), 0x0011_0B24, Some(CYAN));
        fill_hgrad(&mut px, w, h, mx + s(18), my + s(1), mw - s(36), s(3), MAGENTA, CYAN);

        let title = if pt { "Confirmar upgrade máximo?" } else { "Confirm max upgrades?" };
        let line1 = if pt { "Isso aplicará todos os upgrades de desempenho e" } else { "This will apply all performance and visual" };
        let line2 = if pt { "visuais máximos no veículo atual." } else { "max upgrades to your current vehicle." };
        texts.push(TextDraw {
            text: title.into(),
            rect: RECT { left: mx + s(24), top: my + s(22), right: mx + mw - s(24), bottom: my + s(50) },
            rgb: TEXT_HI,
            size: 2,
            align: DT_CENTER,
        });
        texts.push(TextDraw {
            text: line1.into(),
            rect: RECT { left: mx + s(24), top: my + s(60), right: mx + mw - s(24), bottom: my + s(82) },
            rgb: TEXT_MID,
            size: 0,
            align: DT_CENTER,
        });
        texts.push(TextDraw {
            text: line2.into(),
            rect: RECT { left: mx + s(24), top: my + s(82), right: mx + mw - s(24), bottom: my + s(104) },
            rgb: TEXT_MID,
            size: 0,
            align: DT_CENTER,
        });

        let by = my + mh - s(52);
        let bh_btn = s(34);
        let bw1 = (mw - s(60)) / 2;
        let bx1 = mx + s(24);
        let bx2 = bx1 + bw1 + s(12);
        let bw2 = mw - s(60) - bw1;

        let c_hov = is_hov(bx1, by, bw1, bh_btn);
        let ok_hov = is_hov(bx2, by, bw2, bh_btn);

        fill_round_rect(&mut px, w, h, bx1, by, bw1, bh_btn, s(8), if c_hov { BG_CARD_HOV } else { BG_PILL }, Some(if c_hov { TEXT_HI } else { BORDER_SUBTLE }));
        texts.push(TextDraw {
            text: if pt { "Cancelar (Esc)" } else { "Cancel (Esc)" }.into(),
            rect: RECT { left: bx1 + s(6), top: by, right: bx1 + bw1 - s(6), bottom: by + bh_btn },
            rgb: TEXT_HI,
            size: 4,
            align: DT_CENTER,
        });

        if ok_hov {
            fill_round_grad(&mut px, w, h, bx2, by, bw2, bh_btn, s(8), CYAN, MAGENTA);
        } else {
            fill_round_grad(&mut px, w, h, bx2, by, bw2, bh_btn, s(8), MAGENTA, CORAL);
        }
        texts.push(TextDraw {
            text: if pt { "Sim, aplicar" } else { "Yes, apply" }.into(),
            rect: RECT { left: bx2 + s(6), top: by, right: bx2 + bw2 - s(6), bottom: by + bh_btn },
            rgb: 0x00FF_FFFF,
            size: 4,
            align: DT_CENTER,
        });

        // Replace hitboxes while modal is active so clicks never leak behind it.
        hits.clear();
        hits.push(HitBox { x: 0, y: 0, w, h, action: HitAction::CancelConfirm, tooltip: String::new(), overlay_layer: true });
        hits.push(HitBox { x: mx, y: my, w: mw, h: mh, action: HitAction::ModalNoop, tooltip: String::new(), overlay_layer: true });
        hits.push(HitBox { x: bx1, y: by, w: bw1, h: bh_btn, action: HitAction::CancelConfirm, tooltip: String::new(), overlay_layer: true });
        hits.push(HitBox { x: bx2, y: by, w: bw2, h: bh_btn, action: HitAction::ConfirmRun(act_id), tooltip: String::new(), overlay_layer: true });
    }

    {
        let mut st = STATE.lock().unwrap();
        st.max_scroll = max_scroll;
        if st.scroll > max_scroll {
            st.scroll = max_scroll;
        }
        st.hits = hits;
        st.dirty = false;
    }

    // 7. Paint all text via GDI into DIBSection, then premultiply alpha for UpdateLayeredWindow!
    unsafe {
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
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
        SetBkMode(dc, TRANSPARENT as i32);
        let mk_font = |sz: i32, wt: i32| {
            CreateFontW(
                -s(sz),
                0,
                0,
                0,
                wt,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide(crate::lang::font("Segoe UI")).as_ptr(),
            )
        };
        let fonts = [mk_font(13, 500), mk_font(15, 500), mk_font(15, 700), mk_font(20, 700), mk_font(12, 700)];
        for (ti, td) in texts.iter().enumerate() {
            let clipped = scroll_clip.filter(|&(t0, t1, _, _)| ti >= t0 && ti < t1);
            let modal_exc = modal_clip.filter(|&(t_start, _, _, _, _)| ti < t_start);
            let panel = category_clip.filter(|&(first, _, _, _, _)| ti < first);
            let saved = if clipped.is_some() || modal_exc.is_some() || panel.is_some() {
                let sv = SaveDC(dc);
                if let Some((_, _, cy0, cy1)) = clipped {
                    IntersectClipRect(dc, side_w + 1, cy0, w - 1, cy1);
                }
                if let Some((_, x, y, width, height)) = panel {
                    ExcludeClipRect(dc, x, y, x + width, y + height);
                }
                if let Some((_, mx, my, mw, mh)) = modal_exc {
                    ExcludeClipRect(dc, mx, my, mx + mw, my + mh);
                }
                Some(sv)
            } else {
                None
            };
            SelectObject(dc, fonts[td.size as usize]);
            SetTextColor(dc, rgb_to_bgr(td.rgb));
            let wtxt = wide(&td.text);
            let mut r = td.rect;
            DrawTextW(dc, wtxt.as_ptr(), (wtxt.len() - 1) as i32, &mut r, td.align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            if let Some(sv) = saved {
                RestoreDC(dc, sv);
            }
        }
        GdiFlush();
        for f in fonts {
            DeleteObject(f);
        }
        let dib = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
        let mut out = vec![0u32; (w * h) as usize];
        // Premultiply alpha (242 opacity for body, 0 for transparent outside rounded corners)
        for i in 0..out.len() {
            let orig_a = px[i] >> 24;
            if orig_a == 0 {
                out[i] = 0;
                continue;
            }
            let a = (orig_a * 244 / 255).min(255);
            let p = dib[i];
            let pm = |sh: u32| (((p >> sh) & 0xff) * a / 255) << sh;
            out[i] = (a << 24) | pm(16) | pm(8) | pm(0);
        }
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        Some((w, h, out))
    }
}

// --- Helper: Draw OFF | ON Neon Pill Toggle ---

fn draw_pill_toggle(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    on: bool,
    s: impl Fn(i32) -> i32,
) {
    fill_round_rect(px, bw, bh, x, y, w, h, s(6), BG_INPUT, Some(if on { MAGENTA } else { BORDER_SUBTLE }));
    let half = w / 2;
    if on {
        fill_round_grad(px, bw, bh, x + half, y + 1, w - half - 1, h - 2, s(5), MAGENTA, CORAL);
    } else {
        fill_round_rect(px, bw, bh, x + 1, y + 1, half - 1, h - 2, s(5), 0x0024_1C42, None);
    }
    texts.push(TextDraw {
        text: "OFF".into(),
        rect: RECT { left: x, top: y, right: x + half, bottom: y + h },
        rgb: if on { TEXT_DIM } else { TEXT_HI },
        size: 4,
        align: DT_CENTER,
    });
    texts.push(TextDraw {
        text: "ON".into(),
        rect: RECT { left: x + half, top: y, right: x + w, bottom: y + h },
        rgb: if on { 0x00FF_FFFF } else { TEXT_DIM },
        size: 4,
        align: DT_CENTER,
    });
}

// --- Helper: Draw Action / Toggle / Slider Row Card ---

#[allow(clippy::too_many_arguments)]
fn draw_feature_row(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    hx: i32,
    hy: i32,
    s: &impl Fn(i32) -> i32,
    highlight_cta: bool,
) {
    let (label, desc, slider) = menu::action_info_for_dash(id);
    let hov = hx >= x && hx < x + w && hy >= y && hy < y + h;

    if highlight_cta {
        let (title, _) = menu::row_view_pub(label);
        fill_round_grad(px, bw, bh, x, y, w, h, s(8), if hov { CORAL } else { MAGENTA }, if hov { MAGENTA } else { CORAL });
        texts.push(TextDraw {
            text: title,
            rect: RECT { left: x + s(14), top: y, right: x + w - s(14), bottom: y + h },
            rgb: 0x00FF_FFFF,
            size: 2,
            align: DT_CENTER,
        });
        hits.push(HitBox { x, y, w, h, action: HitAction::Cmd(DashCmd::RunAction(id)), tooltip: desc, overlay_layer: false });
        return;
    }

    fill_round_rect(px, bw, bh, x, y, w, h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
    if let Some((val, steps)) = slider {
        // Parse slider labels directly via rsplit_once(": ") so values like "Off" are never
        // misclassified as a boolean toggle pill.
        let (title, val_text) = match label.rsplit_once(": ") {
            Some((t, v)) => (t.to_string(), v.to_string()),
            None => (label, val.map_or_else(|| "—".into(), |v| format!("{}/{steps}", v + 1))),
        };
        let right_w = s(204);
        texts.push(TextDraw {
            text: title,
            rect: RECT { left: x + s(14), top: y, right: x + w - right_w - s(8), bottom: y + h },
            rgb: TEXT_HI,
            size: 1,
            align: DT_LEFT,
        });
        // [- button] [value / bar] [+ button]
        let btn_w = s(32);
        let btn_h = s(28);
        let by = y + (h - btn_h) / 2;
        let bx_minus = x + w - right_w;
        let bx_plus = x + w - s(10) - btn_w;
        let hm = hx >= bx_minus && hx < bx_minus + btn_w && hy >= by && hy < by + btn_h;
        let hp = hx >= bx_plus && hx < bx_plus + btn_w && hy >= by && hy < by + btn_h;
        fill_round_rect(px, bw, bh, bx_minus, by, btn_w, btn_h, s(5), if hm { MAGENTA } else { BG_PILL }, Some(if hm { MAGENTA } else { BORDER_SUBTLE }));
        fill_round_rect(px, bw, bh, bx_plus, by, btn_w, btn_h, s(5), if hp { CYAN } else { BG_PILL }, Some(if hp { CYAN } else { BORDER_SUBTLE }));
        texts.push(TextDraw { text: "−".into(), rect: RECT { left: bx_minus, top: by, right: bx_minus + btn_w, bottom: by + btn_h }, rgb: TEXT_HI, size: 2, align: DT_CENTER });
        texts.push(TextDraw { text: "+".into(), rect: RECT { left: bx_plus, top: by, right: bx_plus + btn_w, bottom: by + btn_h }, rgb: if hp { BG_MAIN } else { TEXT_HI }, size: 2, align: DT_CENTER });
        hits.push(HitBox { x: bx_minus, y: by, w: btn_w, h: btn_h, action: HitAction::Cmd(DashCmd::Slide(id, false)), tooltip: desc.clone(), overlay_layer: false });
        hits.push(HitBox { x: bx_plus, y: by, w: btn_w, h: btn_h, action: HitAction::Cmd(DashCmd::Slide(id, true)), tooltip: desc, overlay_layer: false });

        let mid_x = bx_minus + btn_w + s(6);
        let mid_w = (bx_plus - s(6) - mid_x).max(s(40));
        texts.push(TextDraw {
            text: val_text,
            rect: RECT { left: mid_x, top: y + s(2), right: mid_x + mid_w, bottom: y + h - s(10) },
            rgb: CYAN,
            size: 0,
            align: DT_CENTER,
        });
        // Progress bar under value
        let bar_y = y + h - s(9);
        let bar_h = s(4);
        fill_round_rect(px, bw, bh, mid_x, bar_y, mid_w, bar_h, s(2), BG_INPUT, None);
        if let Some(v) = val && steps > 1 {
            let frac = (v as f32 / (steps - 1) as f32).clamp(0.0, 1.0);
            let fw = ((mid_w as f32) * frac).round() as i32;
            if fw > 2 {
                fill_round_grad(px, bw, bh, mid_x, bar_y, fw, bar_h, s(2), CYAN, MAGENTA);
            }
        }
        return;
    }

    let (title, tail) = menu::row_view_pub(label);
    if let DashTail::Toggle(on) = tail {
        let pw = s(84);
        let ph = s(26);
        texts.push(TextDraw {
            text: title,
            rect: RECT { left: x + s(14), top: y, right: x + w - pw - s(18), bottom: y + h },
            rgb: TEXT_HI,
            size: 1,
            align: DT_LEFT,
        });
        draw_pill_toggle(px, bw, bh, texts, x + w - pw - s(12), y + (h - ph) / 2, pw, ph, on, s);
        hits.push(HitBox { x, y, w, h, action: HitAction::Cmd(DashCmd::RunAction(id)), tooltip: desc, overlay_layer: false });
    } else {
        let right_val = match tail {
            DashTail::Value(v) => v,
            _ => if is_pt() { "Executar" } else { "Run" }.into(),
        };
        let bw_btn = s(110);
        let bh_btn = s(26);
        let bx = x + w - bw_btn - s(12);
        let by = y + (h - bh_btn) / 2;
        texts.push(TextDraw {
            text: title,
            rect: RECT { left: x + s(14), top: y, right: bx - s(10), bottom: y + h },
            rgb: TEXT_HI,
            size: 1,
            align: DT_LEFT,
        });
        fill_round_rect(px, bw, bh, bx, by, bw_btn, bh_btn, s(6), if hov { 0x002B_1D59 } else { BG_PILL }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
        texts.push(TextDraw {
            text: right_val,
            rect: RECT { left: bx + s(6), top: by, right: bx + bw_btn - s(6), bottom: by + bh_btn },
            rgb: if hov { TEXT_HI } else { CYAN },
            size: 0,
            align: DT_CENTER,
        });
        hits.push(HitBox { x, y, w, h, action: HitAction::Cmd(DashCmd::RunAction(id)), tooltip: desc, overlay_layer: false });
    }
}

// --- VEHICLES TAB (Quick Actions + Speedometer + 2-Column Icon Spawner Grid) ---

#[allow(clippy::too_many_arguments)]
fn paint_vehicles_tab(
    hud: bool,
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    scroll_clip: &mut Option<(usize, usize, i32, i32)>,
    cx: i32,
    cy: i32,
    cw: i32,
    _clip_top: i32,
    clip_bot: i32,
    sub_tab: usize,
    scroll: i32,
    focus: FocusInput,
    veh_q: &str,
    veh_class: Option<&str>,
    veh_drop_open: bool,
    vehicles: &[(String, String, String, u64, f32)],
    hx: i32,
    hy: i32,
    s: impl Fn(i32) -> i32,
    pt: bool,
) -> i32 {
    let mut y = cy;

    // Row 1: Quick Vehicle Actions + Speedometer Pill
    let act_h = s(32);
    let quick: [(&str, usize); 5] = if pt {
        [("Reparar", 30), ("Desvirar", 36), ("Entrar últ.", 10), ("Tunar máx", 33), ("Remover últ.", 4)]
    } else {
        [("Repair", 30), ("Flip", 36), ("Enter Last", 10), ("Max Out", 33), ("Delete", 4)]
    };
    let mut qx = cx;
    for (lbl, act_id) in quick.into_iter().filter(|_| !hud) {
        let qw = s(92);
        let hov = hx >= qx && hx < qx + qw && hy >= y && hy < y + act_h;
        fill_round_rect(px, bw, bh, qx, y, qw, act_h, s(7), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
        texts.push(TextDraw { text: lbl.into(), rect: RECT { left: qx + s(4), top: y, right: qx + qw - s(4), bottom: y + act_h }, rgb: TEXT_HI, size: 0, align: DT_CENTER });
        hits.push(HitBox { x: qx, y, w: qw, h: act_h, action: HitAction::Cmd(DashCmd::RunAction(act_id)), tooltip: lbl.into(), overlay_layer: false });
        qx += qw + s(6);
    }

    // Speedometer Quick Toggle + Unit on right side of row 1
    if hud {
        texts.push(TextDraw { text: tr("Speedometer").to_string(), rect: RECT { left: cx, top: y, right: cx + cw - s(240), bottom: y + act_h }, rgb: TEXT_HI, size: 2, align: DT_LEFT });
    }
    let speedo_on = crate::toggles::is_on(31);
    let unit_str = menu::speed_unit_label();
    let unit_w = s(56);
    let unit_x = cx + cw - unit_w;
    let uhov = hx >= unit_x && hx < unit_x + unit_w && hy >= y && hy < y + act_h;
    fill_round_rect(px, bw, bh, unit_x, y, unit_w, act_h, s(7), if uhov { BG_CARD_HOV } else { BG_PILL }, Some(if uhov { CYAN } else { BORDER_SUBTLE }));
    texts.push(TextDraw { text: unit_str, rect: RECT { left: unit_x, top: y, right: unit_x + unit_w, bottom: y + act_h }, rgb: CYAN, size: 4, align: DT_CENTER });
    hits.push(HitBox { x: unit_x, y, w: unit_w, h: act_h, action: HitAction::Cmd(DashCmd::CycleSpeedUnit), tooltip: if pt { "Trocar unidade do velocímetro (km/h / mph / m/s)".into() } else { "Cycle speedometer unit".into() }, overlay_layer: false });

    let sp_w = s(156);
    let sp_x = unit_x - s(6) - sp_w;
    fill_round_rect(px, bw, bh, sp_x, y, sp_w, act_h, s(7), BG_CARD, Some(if speedo_on { CYAN } else { BORDER_SUBTLE }));
    texts.push(TextDraw {
        text: if pt { "Velocímetro" } else { "Speedo" }.into(),
        rect: RECT { left: sp_x + s(8), top: y, right: sp_x + sp_w - s(66), bottom: y + act_h },
        rgb: TEXT_HI,
        size: 0,
        align: DT_LEFT,
    });
    draw_pill_toggle(px, bw, bh, texts, sp_x + sp_w - s(64), y + s(4), s(58), act_h - s(8), speedo_on, &s);
    hits.push(HitBox { x: sp_x, y, w: sp_w, h: act_h, action: HitAction::Cmd(DashCmd::RunAction(TOGGLE + 31)), tooltip: if pt { "Ativar/desativar velocímetro neon nos veículos".into() } else { "Toggle neon vehicle speedometer".into() }, overlay_layer: false });

    y += act_h + s(10);

    // A real rendered preview keeps the style selector easy to compare without entering the game.
    if hud {
        // Taller models (dual gauges) need a portrait preview area; the old 154px
        // card crushed them into an unreadable thumbnail.
        let ph = s(250);
        let hov = hx >= cx && hx < cx + cw && hy >= y && hy < y + ph;
        fill_round_rect(
            px,
            bw,
            bh,
            cx,
            y,
            cw,
            ph,
            s(9),
            if hov { BG_CARD_HOV } else { BG_CARD },
            Some(if hov { CYAN } else { BORDER_SUBTLE }),
        );
        let style = crate::speedo::style_idx();
        let title = if pt {
            "Prévia do velocímetro"
        } else {
            "Speedometer preview"
        };
        texts.push(TextDraw {
            text: title.into(),
            rect: RECT {
                left: cx + s(13),
                top: y + s(10),
                right: cx + cw - s(12),
                bottom: y + s(31),
            },
            rgb: TEXT_HI,
            size: 2,
            align: DT_LEFT,
        });
        texts.push(TextDraw {
            text: format!(
                "{}  ·  {}/{}",
                crate::speedo::style_label(style),
                style + 1,
                crate::speedo::STYLE_COUNT
            ),
            rect: RECT {
                left: cx + s(13),
                top: y + s(37),
                right: cx + cw - s(205),
                bottom: y + s(61),
            },
            rgb: CYAN,
            size: 1,
            align: DT_LEFT,
        });
        let btn_w = s(34);
        let btn_h = s(30);
        let by = y + s(84);
        let minus_x = cx + s(13);
        let plus_x = minus_x + btn_w + s(8);
        fill_round_rect(
            px,
            bw,
            bh,
            minus_x,
            by,
            btn_w,
            btn_h,
            s(6),
            BG_PILL,
            Some(BORDER_SUBTLE),
        );
        fill_round_rect(
            px,
            bw,
            bh,
            plus_x,
            by,
            btn_w,
            btn_h,
            s(6),
            BG_PILL,
            Some(BORDER_SUBTLE),
        );
        texts.push(TextDraw {
            text: "−".into(),
            rect: RECT {
                left: minus_x,
                top: by,
                right: minus_x + btn_w,
                bottom: by + btn_h,
            },
            rgb: TEXT_HI,
            size: 2,
            align: DT_CENTER,
        });
        texts.push(TextDraw {
            text: "+".into(),
            rect: RECT {
                left: plus_x,
                top: by,
                right: plus_x + btn_w,
                bottom: by + btn_h,
            },
            rgb: TEXT_HI,
            size: 2,
            align: DT_CENTER,
        });
        hits.push(HitBox {
            x: minus_x,
            y: by,
            w: btn_w,
            h: btn_h,
            action: HitAction::Cmd(DashCmd::Slide(237, false)),
            tooltip: if pt {
                "Estilo anterior"
            } else {
                "Previous style"
            }
            .into(),
            overlay_layer: false,
        });
        hits.push(HitBox {
            x: plus_x,
            y: by,
            w: btn_w,
            h: btn_h,
            action: HitAction::Cmd(DashCmd::Slide(237, true)),
            tooltip: if pt { "Próximo estilo" } else { "Next style" }.into(),
            overlay_layer: false,
        });
        texts.push(TextDraw {
            text: if pt {
                "Use +/− para comparar"
            } else {
                "Use +/− to compare"
            }
            .into(),
            rect: RECT {
                left: cx + s(13),
                top: y + s(116),
                right: cx + s(190),
                bottom: y + s(134),
            },
            rgb: TEXT_DIM,
            size: 0,
            align: DT_LEFT,
        });

        // Position selector (8 HUD anchors) + mini-screen indicator right inside the preview card
        let pos = crate::speedo::pos_idx();
        let py_lbl = y + s(146);
        texts.push(TextDraw {
            text: if pt { "Posição na tela" } else { "HUD position" }.into(),
            rect: RECT {
                left: cx + s(13),
                top: py_lbl,
                right: cx + cw - s(296),
                bottom: py_lbl + s(18),
            },
            rgb: TEXT_MID,
            size: 0,
            align: DT_LEFT,
        });
        texts.push(TextDraw {
            text: format!(
                "{}  ·  {}/{}",
                crate::speedo::pos_label(pos),
                pos + 1,
                crate::speedo::POS_COUNT
            ),
            rect: RECT {
                left: cx + s(13),
                top: py_lbl + s(19),
                right: cx + cw - s(296),
                bottom: py_lbl + s(40),
            },
            rgb: CYAN,
            size: 1,
            align: DT_LEFT,
        });
        let pby = py_lbl + s(48);
        fill_round_rect(px, bw, bh, minus_x, pby, btn_w, btn_h, s(6), BG_PILL, Some(BORDER_SUBTLE));
        fill_round_rect(px, bw, bh, plus_x, pby, btn_w, btn_h, s(6), BG_PILL, Some(BORDER_SUBTLE));
        texts.push(TextDraw {
            text: "−".into(),
            rect: RECT { left: minus_x, top: pby, right: minus_x + btn_w, bottom: pby + btn_h },
            rgb: TEXT_HI,
            size: 2,
            align: DT_CENTER,
        });
        texts.push(TextDraw {
            text: "+".into(),
            rect: RECT { left: plus_x, top: pby, right: plus_x + btn_w, bottom: pby + btn_h },
            rgb: TEXT_HI,
            size: 2,
            align: DT_CENTER,
        });
        hits.push(HitBox {
            x: minus_x,
            y: pby,
            w: btn_w,
            h: btn_h,
            action: HitAction::Cmd(DashCmd::Slide(238, false)),
            tooltip: if pt { "Posição anterior" } else { "Previous position" }.into(),
            overlay_layer: false,
        });
        hits.push(HitBox {
            x: plus_x,
            y: pby,
            w: btn_w,
            h: btn_h,
            action: HitAction::Cmd(DashCmd::Slide(238, true)),
            tooltip: if pt { "Próxima posição" } else { "Next position" }.into(),
            overlay_layer: false,
        });
        // Tiny screen diagram beside the position buttons (shows minimap, SMS area & cyan HUD marker)
        let (mx, my, mw, mh) = (plus_x + btn_w + s(14), pby - s(1), s(58), s(32));
        fill_round_rect(px, bw, bh, mx, my, mw, mh, s(4), 0x000D_0920, Some(BORDER_SUBTLE));
        // Minimap silhouette (bottom-left) & SMS/alert silhouette (bottom-right)
        fill_round_rect(px, bw, bh, mx + s(4), my + mh - s(9), s(11), s(6), s(1), 0x002D_2548, None);
        fill_round_rect(px, bw, bh, mx + mw - s(15), my + mh - s(9), s(11), s(6), s(1), 0x0028_1F3A, None);
        let (nx, ny) = crate::speedo::pos_preview_norm(pos);
        let dot_w = s(10);
        let dot_h = s(6);
        let dot_x = mx + s(3) + ((mw - s(6) - dot_w) as f32 * nx).round() as i32;
        let dot_y = my + s(3) + ((mh - s(6) - dot_h) as f32 * ny).round() as i32;
        fill_round_rect(px, bw, bh, dot_x, dot_y, dot_w, dot_h, s(2), CYAN, None);
        if let Some((sw, sh, src)) = crate::speedo::render_preview(style, 1080, pt) {
            let max_w = s(280) as f32;
            let max_h = s(232) as f32;
            let scale = (max_w / sw as f32).min(max_h / sh as f32);
            let dw = (sw as f32 * scale).round().max(1.0) as i32;
            let dh = (sh as f32 * scale).round().max(1.0) as i32;
            let dx = cx + cw - dw - s(10);
            let dy = y + (ph - dh) / 2;
            for yy in 0..dh {
                let sy = yy * sh / dh;
                for xx in 0..dw {
                    let sx = xx * sw / dw;
                    let p = src[(sy * sw + sx) as usize];
                    let a = (p >> 24) & 0xff;
                    if a == 0 {
                        continue;
                    }
                    let at = ((dy + yy) * bw + dx + xx) as usize;
                    if at >= px.len() {
                        continue;
                    }
                    let dst = px[at];
                    let inv = 255 - a;
                    let blend = |shift: u32| {
                        (((p >> shift) & 0xff) + (((dst >> shift) & 0xff) * inv + 127) / 255)
                            .min(255)
                            << shift
                    };
                    px[at] = 0xff00_0000 | blend(16) | blend(8) | blend(0);
                }
            }
        }
        return 0;
    }



    // Row 2: Sub-tabs [Spawner] [Tuning] [Aparência] [Salvos 1:1] + Quick Unlimited Nitro
    let saved_vehs = crate::kextras::saved_vehicles_snapshot();
    let sub_labels = if pt {
        [
            format!("Spawner ({})", vehicles.len()),
            "Tuning".into(),
            "Aparência".into(),
            format!("Salvos ({})", saved_vehs.len()),
        ]
    } else {
        [
            format!("Spawner ({})", vehicles.len()),
            "Tuning".into(),
            "Looks".into(),
            format!("Saved ({})", saved_vehs.len()),
        ]
    };
    let mut sx = cx;
    let sh = s(28);
    for (idx, lbl) in sub_labels.iter().enumerate() {
        let sw = s(128);
        let active = sub_tab == idx;
        let hov = hx >= sx && hx < sx + sw && hy >= y && hy < y + sh;
        if active {
            fill_round_grad(px, bw, bh, sx, y, sw, sh, s(6), MAGENTA, CORAL);
        } else {
            fill_round_rect(px, bw, bh, sx, y, sw, sh, s(6), if hov { BG_CARD_HOV } else { BG_PILL }, Some(BORDER_SUBTLE));
        }
        texts.push(TextDraw { text: lbl.clone(), rect: RECT { left: sx + s(4), top: y, right: sx + sw - s(4), bottom: y + sh }, rgb: if active { 0x00FF_FFFF } else { TEXT_MID }, size: 4, align: DT_CENTER });
        hits.push(HitBox { x: sx, y, w: sw, h: sh, action: HitAction::SubTab(idx), tooltip: String::new(), overlay_layer: false });
        sx += sw + s(6);
    }

    // Quick Unlimited Nitro toggle on the right of Row 2
    let nitro_on = crate::toggles::is_on(7);
    let nw = s(172);
    let nx = cx + cw - nw;
    let nhov = hx >= nx && hx < nx + nw && hy >= y && hy < y + sh;
    fill_round_rect(
        px,
        bw,
        bh,
        nx,
        y,
        nw,
        sh,
        s(7),
        if nhov { BG_CARD_HOV } else { BG_CARD },
        Some(if nitro_on || nhov { CYAN } else { BORDER_SUBTLE }),
    );
    texts.push(TextDraw {
        text: if pt { "Nitro infinito" } else { "Unlimited Nitro" }.into(),
        rect: RECT { left: nx + s(10), top: y, right: nx + nw - s(64), bottom: y + sh },
        rgb: if nitro_on { CYAN } else { TEXT_HI },
        size: 0,
        align: DT_LEFT,
    });
    draw_pill_toggle(px, bw, bh, texts, nx + nw - s(62), y + s(4), s(56), sh - s(8), nitro_on, &s);
    hits.push(HitBox {
        x: nx,
        y,
        w: nw,
        h: sh,
        action: HitAction::Cmd(DashCmd::RunAction(TOGGLE + 7)),
        tooltip: if pt {
            "Instala e mantém o nitro do veículo sempre cheio (infinito)".into()
        } else {
            "Fits nitrous kit and keeps vehicle nitrous always full".into()
        },
        overlay_layer: false,
    });

    y += sh + s(10);

    if sub_tab == 0 {
        // Search box + Class Filter dropdown
        let bar_h = s(32);
        let drop_w = s(190);
        let search_w = cw - drop_w - s(10);
        let s_active = focus == FocusInput::Vehicle;
        fill_round_rect(px, bw, bh, cx, y, search_w, bar_h, s(7), BG_INPUT, Some(if s_active { CYAN } else { BORDER_SUBTLE }));
        let q_disp = if veh_q.is_empty() {
            if s_active { "|".into() } else if pt { "Buscar veículo por nome ou classe...".into() } else { "Search vehicle by name or class...".into() }
        } else if s_active {
            format!("{veh_q}|")
        } else {
            veh_q.to_string()
        };
        texts.push(TextDraw { text: q_disp, rect: RECT { left: cx + s(10), top: y, right: cx + search_w - s(24), bottom: y + bar_h }, rgb: if veh_q.is_empty() { TEXT_DIM } else { TEXT_HI }, size: 1, align: DT_LEFT });
        hits.push(HitBox { x: cx, y, w: search_w, h: bar_h, action: HitAction::Focus(FocusInput::Vehicle), tooltip: String::new(), overlay_layer: false });
        if !veh_q.is_empty() {
            let clx = cx + search_w - s(24);
            texts.push(TextDraw { text: "✕".into(), rect: RECT { left: clx, top: y, right: clx + s(20), bottom: y + bar_h }, rgb: TEXT_MID, size: 0, align: DT_CENTER });
            hits.push(HitBox { x: clx, y, w: s(24), h: bar_h, action: HitAction::ClearSearch(FocusInput::Vehicle), tooltip: String::new(), overlay_layer: false });
        }

        let dx = cx + search_w + s(10);
        let dhov = hx >= dx && hx < dx + drop_w && hy >= y && hy < y + bar_h;
        fill_round_rect(px, bw, bh, dx, y, drop_w, bar_h, s(7), if dhov || veh_drop_open { BG_CARD_HOV } else { BG_CARD }, Some(if veh_drop_open { CYAN } else { BORDER_SUBTLE }));
        let cls_lbl = veh_class.map(menu::group_label_pub).unwrap_or_else(|| if pt { "Todas as classes".into() } else { "All classes".into() });
        texts.push(TextDraw { text: format!("{cls_lbl}  ▾"), rect: RECT { left: dx + s(10), top: y, right: dx + drop_w - s(8), bottom: y + bar_h }, rgb: TEXT_HI, size: 0, align: DT_LEFT });
        hits.push(HitBox { x: dx, y, w: drop_w, h: bar_h, action: HitAction::ToggleVehClassDrop, tooltip: if pt { "Filtrar por classe de veículo".into() } else { "Filter by vehicle class".into() }, overlay_layer: false });

        let drop_y = y + bar_h + s(4);
        y += bar_h + s(10);

        // Filter vehicles (matches display name, internal model name, and class)
        let filtered: Vec<&(String, String, String, u64, f32)> = vehicles
            .iter()
            .filter(|(cls, model, display, _, _)| {
                if let Some(want) = veh_class && cls != want {
                    return false;
                }
                menu::vehicle_matches_query(cls, model, display, veh_q)
            })
            .collect();

        // Info line
        texts.push(TextDraw {
            text: if pt {
                format!("{} exibidos · clique em um card para spawnar", filtered.len())
            } else {
                format!("{} shown · click any card to spawn", filtered.len())
            },
            rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(18) },
            rgb: TEXT_DIM,
            size: 0,
            align: DT_LEFT,
        });
        y += s(22);

        // 2-column scrollable grid of icon cards!
        let grid_top = y;
        let gap = s(10);
        let col_w = (cw - gap) / 2;
        let card_h = s(56);
        let row_step = card_h + s(8);
        let total_rows = (filtered.len() + 1) / 2;
        let t_start = texts.len();

        for (idx, (cls, model, display, hash, size)) in filtered.iter().enumerate() {
            let row = idx / 2;
            let col = idx % 2;
            let card_y = grid_top + row as i32 * row_step - scroll;
            if card_y + card_h <= grid_top || card_y >= clip_bot {
                continue;
            }
            let card_x = cx + col as i32 * (col_w + gap);
            let vis_y0 = card_y.max(grid_top);
            let vis_y1 = (card_y + card_h).min(clip_bot);
            let hov = !veh_drop_open && hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
            fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { BORDER_GLOW } else { BORDER_SUBTLE }));

            // Icon box (keeps internal model identifier for accurate silhouette/icon matching)
            let ix = card_x + s(7);
            let iy = card_y + s(6);
            let iw = s(76);
            let ih = card_h - s(12);
            fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, ix, iy, iw, ih, s(6), 0x000D_0920, Some(if hov { CYAN } else { 0x0024_1B47 }));
            let vicon: VehicleIcon = icons::vehicle_icon_for_class(cls, model);
            icons::draw_vehicle_icon(px, bw, bh, grid_top, clip_bot, vicon, model, ix, iy, iw, ih, hov);

            let cls_label = menu::group_label_pub(cls);
            let sub_line = if display.eq_ignore_ascii_case(model) {
                cls_label.clone()
            } else {
                format!("{cls_label} · {model}")
            };
            texts.push(TextDraw {
                text: display.clone(),
                rect: RECT { left: ix + iw + s(10), top: card_y + s(8), right: card_x + col_w - s(10), bottom: card_y + s(30) },
                rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
                size: 2,
                align: DT_LEFT,
            });
            texts.push(TextDraw {
                text: sub_line,
                rect: RECT { left: ix + iw + s(10), top: card_y + s(29), right: card_x + col_w - s(10), bottom: card_y + card_h - s(6) },
                rgb: if hov { CYAN } else { TEXT_MID },
                size: 0,
                align: DT_LEFT,
            });
            hits.push(HitBox {
                x: card_x,
                y: vis_y0,
                w: col_w,
                h: (vis_y1 - vis_y0).max(0),
                action: HitAction::Cmd(DashCmd::SpawnVehicle { name: display.clone(), hash: *hash, size: *size }),
                tooltip: if pt {
                    format!("Spawnar {display} [{model}] ({cls_label})")
                } else {
                    format!("Spawn {display} [{model}] ({cls_label})")
                },
                overlay_layer: false,
            });
        }
        *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));

        // Dropdown overlay if open
        if veh_drop_open {
            // Every class the catalog has, in the same order as the compact menu (it used to stop
            // at 13 and keep catalog order, so most classes were missing here).
            let mut classes: Vec<String> = Vec::new();
            for (cls, ..) in vehicles {
                if !classes.contains(cls) {
                    classes.push(cls.clone());
                }
            }
            classes.sort_by_key(|c| menu::class_rank_pub(c));
            let mut items: Vec<Option<String>> = vec![None];
            items.extend(classes.into_iter().map(Some));
            let item_h = s(24);
            let cols = if items.len() > 12 { 2 } else { 1 };
            let rows = items.len().div_ceil(cols) as i32;
            let col_w = drop_w;
            let panel_w = col_w * cols as i32;
            let px0 = dx + drop_w - panel_w;
            let dh = rows * item_h + s(8);
            hits.push(HitBox { x: px0, y: drop_y, w: panel_w, h: dh, action: HitAction::CategoryPanel(texts.len()), tooltip: String::new(), overlay_layer: true });
            fill_round_rect(px, bw, bh, px0, drop_y + s(3), panel_w, dh, s(8), 0x0006_0412, None);
            fill_round_rect(px, bw, bh, px0, drop_y, panel_w, dh, s(8), 0x0011_0C26, Some(CYAN));
            for (n, item) in items.into_iter().enumerate() {
                let (col, row) = ((n as i32) / rows, (n as i32) % rows);
                let ix = px0 + col * col_w;
                let iy = drop_y + s(4) + row * item_h;
                let sel = veh_class == item.as_deref();
                let ihov = hx >= ix + s(4) && hx < ix + col_w - s(4) && hy >= iy && hy < iy + item_h;
                if ihov || sel {
                    fill_round_rect(px, bw, bh, ix + s(4), iy, col_w - s(8), item_h, s(5), if ihov { 0x002B_1D59 } else { BG_CARD }, None);
                }
                let label = match &item {
                    Some(c) => menu::group_label_pub(c),
                    None => if pt { "Todas as classes" } else { "All classes" }.into(),
                };
                texts.push(TextDraw {
                    text: label,
                    rect: RECT { left: ix + s(12), top: iy, right: ix + col_w - s(8), bottom: iy + item_h },
                    rgb: if sel { CYAN } else { TEXT_HI },
                    size: 0,
                    align: DT_LEFT,
                });
                hits.push(HitBox { x: ix + s(4), y: iy, w: col_w - s(8), h: item_h, action: HitAction::PickVehClass(item), tooltip: String::new(), overlay_layer: true });
            }
        }
        return (grid_top - cy) + total_rows as i32 * row_step + s(12);
    }

    // Sub-tab 3: Saved Vehicles 1:1 (tekila-saved-vehicles.ini, up to 200 slots!)
    if sub_tab == 3 {
        let save_h = s(36);
        let shov = hx >= cx && hx < cx + cw && hy >= y && hy < y + save_h;
        fill_round_grad(px, bw, bh, cx, y, cw, save_h, s(8), if shov { CORAL } else { MAGENTA }, if shov { MAGENTA } else { CORAL });
        texts.push(TextDraw {
            text: if pt { "+ Salvar veículo atual (1:1 em tekila-saved-vehicles.ini)" } else { "+ Save current vehicle (1:1 in tekila-saved-vehicles.ini)" }.into(),
            rect: RECT { left: cx + s(12), top: y, right: cx + cw - s(12), bottom: y + save_h },
            rgb: 0x00FF_FFFF,
            size: 2,
            align: DT_CENTER,
        });
        hits.push(HitBox {
            x: cx,
            y,
            w: cw,
            h: save_h,
            action: HitAction::Cmd(DashCmd::RunAction(253)),
            tooltip: if pt { "Salva modelo e nitro do carro atual na lista de favoritos".into() } else { "Saves current vehicle model and nitrous to your favorites".into() },
            overlay_layer: false,
        });
        y += save_h + s(10);

        let list_top = y;
        if saved_vehs.is_empty() {
            texts.push(TextDraw {
                text: if pt { "Nenhum veículo salvo ainda. Entre em um carro e clique no botão acima!" } else { "No saved vehicles yet. Get in a car and click the button above!" }.into(),
                rect: RECT { left: cx + s(8), top: list_top + s(10), right: cx + cw - s(8), bottom: list_top + s(34) },
                rgb: TEXT_MID,
                size: 1,
                align: DT_CENTER,
            });
            return (list_top - cy) + s(50);
        }

        let row_h = s(44);
        let step = row_h + s(7);
        let t_start = texts.len();
        for (idx, sv) in saved_vehs.iter().enumerate() {
            let ry = list_top + idx as i32 * step - scroll;
            if ry + row_h <= list_top || ry >= clip_bot {
                continue;
            }
            let vis_y0 = ry.max(list_top);
            let vis_y1 = (ry + row_h).min(clip_bot);
            let del_w = s(36);
            let sp_w = s(104);
            let del_x = cx + cw - del_w - s(8);
            let sp_x = del_x - sp_w - s(8);
            let hov = hx >= cx && hx < cx + cw && hy >= vis_y0 && hy < vis_y1;
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, cx, ry, cw, row_h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { CYAN } else { BORDER_SUBTLE }));

            let sub_info = format!(
                "0x{:08X}{}",
                sv.model_hash as u32,
                if sv.nitrous { if pt { "  ·  Nitro" } else { "  ·  Nitrous" } } else { "" }
            );
            texts.push(TextDraw {
                text: sv.name.clone(),
                rect: RECT { left: cx + s(14), top: ry + s(4), right: sp_x - s(10), bottom: ry + s(24) },
                rgb: TEXT_HI,
                size: 2,
                align: DT_LEFT,
            });
            texts.push(TextDraw {
                text: sub_info,
                rect: RECT { left: cx + s(14), top: ry + s(23), right: sp_x - s(10), bottom: ry + row_h - s(4) },
                rgb: TEXT_MID,
                size: 0,
                align: DT_LEFT,
            });

            let btn_h = s(28);
            let by = ry + (row_h - btn_h) / 2;
            let sp_hov = hx >= sp_x && hx < sp_x + sp_w && hy >= vis_y0 && hy < vis_y1;
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, sp_x, by, sp_w, btn_h, s(6), if sp_hov { 0x002B_1D59 } else { BG_PILL }, Some(if sp_hov { CYAN } else { BORDER_SUBTLE }));
            texts.push(TextDraw {
                text: if pt { "Spawnar" } else { "Spawn" }.into(),
                rect: RECT { left: sp_x, top: by, right: sp_x + sp_w, bottom: by + btn_h },
                rgb: if sp_hov { 0x00FF_FFFF } else { CYAN },
                size: 4,
                align: DT_CENTER,
            });
            hits.push(HitBox {
                x: sp_x,
                y: vis_y0,
                w: sp_w,
                h: (vis_y1 - vis_y0).max(0),
                action: HitAction::Cmd(DashCmd::SpawnSavedVeh(idx)),
                tooltip: if pt { format!("Spawnar {}", sv.name) } else { format!("Spawn {}", sv.name) },
                overlay_layer: false,
            });

            let del_hov = hx >= del_x && hx < del_x + del_w && hy >= vis_y0 && hy < vis_y1;
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, del_x, by, del_w, btn_h, s(6), if del_hov { 0x0066_1836 } else { BG_PILL }, Some(if del_hov { MAGENTA } else { BORDER_SUBTLE }));
            texts.push(TextDraw {
                text: "✕".into(),
                rect: RECT { left: del_x, top: by, right: del_x + del_w, bottom: by + btn_h },
                rgb: TEXT_HI,
                size: 4,
                align: DT_CENTER,
            });
            hits.push(HitBox {
                x: del_x,
                y: vis_y0,
                w: del_w,
                h: (vis_y1 - vis_y0).max(0),
                action: HitAction::Cmd(DashCmd::DeleteSavedVeh(idx)),
                tooltip: if pt { "Excluir veículo salvo".into() } else { "Delete saved vehicle".into() },
                overlay_layer: false,
            });
        }
        *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
        return (list_top - cy) + saved_vehs.len() as i32 * step + s(12);
    }

    // Sub-tab 1 (Repair, Tuning & Controls: sections 26 + 15 + 17) or Sub-tab 2 (Looks & Garage: sections 16 + 14)
    let items: Vec<usize> = if sub_tab == 1 {
        let mut v = collect_section_items(26);
        v.extend(collect_section_items(15));
        v.extend(collect_section_items(17));
        v
    } else {
        let mut v = collect_section_items(16);
        v.extend(collect_section_items(14));
        v.extend([10, 4]); // Bring nearest vehicle, remove spawned
        v
    };
    let list_top = y;
    let row_h = s(42);
    let step = row_h + s(7);
    let t_start = texts.len();
    for (idx, &id) in items.iter().enumerate() {
        let ry = list_top + idx as i32 * step - scroll;
        if ry < list_top || ry + row_h > clip_bot {
            continue;
        }
        draw_feature_row(px, bw, bh, texts, hits, id, cx, ry, cw, row_h, hx, hy, &s, false);
    }
    *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
    (list_top - cy) + items.len() as i32 * step + s(12)
}

// --- WEAPONS TAB (Quick Toggles + Working Kits + 2-Column Icon Grid) ---

#[allow(clippy::too_many_arguments)]
fn paint_weapons_tab(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    scroll_clip: &mut Option<(usize, usize, i32, i32)>,
    cx: i32,
    cy: i32,
    cw: i32,
    _clip_top: i32,
    clip_bot: i32,
    sub_tab: usize,
    scroll: i32,
    focus: FocusInput,
    wep_q: &str,
    kit_name: &str,
    wep_cat: Option<WeaponIcon>,
    wep_drop_open: bool,
    weapons: &[(u32, String, String, WeaponIcon)],
    hx: i32,
    hy: i32,
    s: impl Fn(i32) -> i32,
    pt: bool,
) -> i32 {
    let mut y = cy;

    // Row 1: 4 Quick Toggles (Infinite Ammo, No Reload, Auto Suppressor, Equip in Hand)
    let t_h = s(34);
    let gap = s(8);
    let tw = (cw - gap * 3) / 4;
    let toggles: [(&str, bool, DashCmd); 4] = [
        (if pt { "Mun. infinita" } else { "Inf. ammo" }, crate::player::AMMO.load(Ordering::Relaxed), DashCmd::RunAction(27)),
        (if pt { "Sem recarga" } else { "No reload" }, crate::toggles::is_on(0), DashCmd::RunAction(TOGGLE)),
        (if pt { "Silenciador" } else { "Suppressor" }, crate::people::AUTO_SUPPRESSOR.load(Ordering::Relaxed), DashCmd::ToggleAutoSupp),
        (if pt { "Na mão" } else { "In hand" }, crate::people::EQUIP_IN_HAND.load(Ordering::Relaxed), DashCmd::ToggleEquipHand),
    ];
    for (i, (lbl, on, cmd)) in toggles.into_iter().enumerate() {
        let tx = cx + i as i32 * (tw + gap);
        fill_round_rect(px, bw, bh, tx, y, tw, t_h, s(7), BG_CARD, Some(if on { MAGENTA } else { BORDER_SUBTLE }));
        texts.push(TextDraw { text: lbl.into(), rect: RECT { left: tx + s(8), top: y, right: tx + tw - s(64), bottom: y + t_h }, rgb: TEXT_HI, size: 0, align: DT_LEFT });
        draw_pill_toggle(px, bw, bh, texts, tx + tw - s(60), y + s(5), s(54), t_h - s(10), on, &s);
        hits.push(HitBox { x: tx, y, w: tw, h: t_h, action: HitAction::Cmd(cmd), tooltip: lbl.into(), overlay_layer: false });
    }
    y += t_h + s(10);

    // Row 2: Kits Prontos Strip (Give All, Refill Ammo, 6 Builtin Kits!)
    let kh = s(30);
    let kit_btns: [(&str, DashCmd); 8] = [
        (if pt { "Dar todas" } else { "Give all" }, DashCmd::RunAction(49)),
        (if pt { "Recarregar" } else { "Refill" }, DashCmd::RunAction(229)),
        (if pt { "Assalto" } else { "Assault" }, DashCmd::ApplyKit(0)),
        ("SMG", DashCmd::ApplyKit(1)),
        (if pt { "Escopeta" } else { "Shotgun" }, DashCmd::ApplyKit(2)),
        ("Sniper", DashCmd::ApplyKit(3)),
        (if pt { "Pesado" } else { "Heavy" }, DashCmd::ApplyKit(4)),
        ("Criminal", DashCmd::ApplyKit(5)),
    ];
    let kgap = s(6);
    let kw = (cw - kgap * 7) / 8;
    for (i, (lbl, cmd)) in kit_btns.into_iter().enumerate() {
        let kx = cx + i as i32 * (kw + kgap);
        let hov = hx >= kx && hx < kx + kw && hy >= y && hy < y + kh;
        if i == 0 {
            fill_round_grad(px, bw, bh, kx, y, kw, kh, s(6), if hov { CORAL } else { MAGENTA }, if hov { MAGENTA } else { CORAL });
        } else {
            fill_round_rect(px, bw, bh, kx, y, kw, kh, s(6), if hov { BG_CARD_HOV } else { BG_PILL }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
        }
        texts.push(TextDraw { text: lbl.into(), rect: RECT { left: kx + s(2), top: y, right: kx + kw - s(2), bottom: y + kh }, rgb: if i == 0 { 0x00FF_FFFF } else { TEXT_HI }, size: 4, align: DT_CENTER });
        hits.push(HitBox { x: kx, y, w: kw, h: kh, action: HitAction::Cmd(cmd), tooltip: if pt { format!("Equipar {lbl} (com silenciador se ativo)") } else { format!("Equip {lbl}") }, overlay_layer: false });
    }
    y += kh + s(10);

    // Row 3: Sub-tabs [Arsenal (N)] [Loadouts (6 slots)] [Balas & Opções]
    let saved_los = crate::people::saved_loadouts_snapshot();
    let sub_labels = if pt {
        [
            format!("Arsenal ({})", weapons.len()),
            format!("Loadouts ({})", saved_los.len()),
            "Balas & Opções".into(),
        ]
    } else {
        [
            format!("Weapons ({})", weapons.len()),
            format!("Loadouts ({})", saved_los.len()),
            "Bullets & Options".into(),
        ]
    };
    let mut sx = cx;
    let sh = s(28);
    for (idx, lbl) in sub_labels.iter().enumerate() {
        let sw = s(154);
        let active = sub_tab == idx;
        let hov = hx >= sx && hx < sx + sw && hy >= y && hy < y + sh;
        if active {
            fill_round_grad(px, bw, bh, sx, y, sw, sh, s(6), MAGENTA, CORAL);
        } else {
            fill_round_rect(px, bw, bh, sx, y, sw, sh, s(6), if hov { BG_CARD_HOV } else { BG_PILL }, Some(BORDER_SUBTLE));
        }
        texts.push(TextDraw { text: lbl.clone(), rect: RECT { left: sx + s(6), top: y, right: sx + sw - s(6), bottom: y + sh }, rgb: if active { 0x00FF_FFFF } else { TEXT_MID }, size: 4, align: DT_CENTER });
        hits.push(HitBox { x: sx, y, w: sw, h: sh, action: HitAction::SubTab(idx), tooltip: String::new(), overlay_layer: false });
        sx += sw + s(8);
    }
    // Quick Drop Current Weapon & Remove All Ammo pills on right of Row 3
    let qaw = s(106);
    let qax2 = cx + cw - qaw;
    let qax1 = qax2 - qaw - s(6);
    for (qx, lbl, act_id, tip) in [
        (qax1, if pt { "Soltar arma" } else { "Drop gun" }, 301usize, if pt { "Solta a arma atual da mão" } else { "Drops weapon in hand" }),
        (qax2, if pt { "Zerar mun." } else { "Empty ammo" }, 302usize, if pt { "Remove toda munição" } else { "Removes all ammo" }),
    ] {
        let qh = hx >= qx && hx < qx + qaw && hy >= y && hy < y + sh;
        fill_round_rect(px, bw, bh, qx, y, qaw, sh, s(6), if qh { BG_CARD_HOV } else { BG_PILL }, Some(if qh { CYAN } else { BORDER_SUBTLE }));
        texts.push(TextDraw { text: lbl.into(), rect: RECT { left: qx + s(4), top: y, right: qx + qaw - s(4), bottom: y + sh }, rgb: if qh { 0x00FF_FFFF } else { TEXT_MID }, size: 4, align: DT_CENTER });
        hits.push(HitBox { x: qx, y, w: qaw, h: sh, action: HitAction::Cmd(DashCmd::RunAction(act_id)), tooltip: tip.into(), overlay_layer: false });
    }
    y += sh + s(10);

    if sub_tab == 0 {
        // Search + Category Filter Dropdown
        let bar_h = s(32);
        let drop_w = s(212);
        let search_w = cw - drop_w - s(10);
        let s_active = focus == FocusInput::Weapon;
        fill_round_rect(px, bw, bh, cx, y, search_w, bar_h, s(7), BG_INPUT, Some(if s_active { CYAN } else { BORDER_SUBTLE }));
        let q_disp = if wep_q.is_empty() {
            if s_active { "|".into() } else if pt { "Buscar arma (PT-BR ou EN)...".into() } else { "Search weapon (EN or PT-BR)...".into() }
        } else if s_active {
            format!("{wep_q}|")
        } else {
            wep_q.to_string()
        };
        texts.push(TextDraw { text: q_disp, rect: RECT { left: cx + s(10), top: y, right: cx + search_w - s(24), bottom: y + bar_h }, rgb: if wep_q.is_empty() { TEXT_DIM } else { TEXT_HI }, size: 1, align: DT_LEFT });
        hits.push(HitBox { x: cx, y, w: search_w, h: bar_h, action: HitAction::Focus(FocusInput::Weapon), tooltip: String::new(), overlay_layer: false });
        if !wep_q.is_empty() {
            let clx = cx + search_w - s(24);
            texts.push(TextDraw { text: "✕".into(), rect: RECT { left: clx, top: y, right: clx + s(20), bottom: y + bar_h }, rgb: TEXT_MID, size: 0, align: DT_CENTER });
            hits.push(HitBox { x: clx, y, w: s(24), h: bar_h, action: HitAction::ClearSearch(FocusInput::Weapon), tooltip: String::new(), overlay_layer: false });
        }

        let dx = cx + search_w + s(10);
        let dhov = hx >= dx && hx < dx + drop_w && hy >= y && hy < y + bar_h;
        fill_round_rect(px, bw, bh, dx, y, drop_w, bar_h, s(7), if dhov || wep_drop_open { BG_CARD_HOV } else { BG_CARD }, Some(if wep_drop_open { CYAN } else { BORDER_SUBTLE }));
        let cat_lbl = wep_cat.map(|c| category_caption(c, pt)).unwrap_or(if pt { "Todas as categorias" } else { "All categories" });
        texts.push(TextDraw { text: format!("{cat_lbl}  ▾"), rect: RECT { left: dx + s(10), top: y, right: dx + drop_w - s(8), bottom: y + bar_h }, rgb: TEXT_HI, size: 0, align: DT_LEFT });
        hits.push(HitBox { x: dx, y, w: drop_w, h: bar_h, action: HitAction::ToggleWepCatDrop, tooltip: if pt { "Filtrar por tipo de arma".into() } else { "Filter by weapon category".into() }, overlay_layer: false });

        let drop_y = y + bar_h + s(4);
        y += bar_h + s(10);

        let mut filtered: Vec<&(u32, String, String, WeaponIcon)> = weapons
            .iter()
            .filter(|(hash, en, pt_n, cat)| {
                if let Some(want) = wep_cat && *cat != want {
                    return false;
                }
                crate::people::weapon_matches_query(
                    *hash,
                    en,
                    pt_n,
                    category_caption(*cat, false),
                    category_caption(*cat, true),
                    wep_q,
                )
            })
            .collect();
        filtered.sort_by(|a, b| {
            let la = if pt { &a.2 } else { &a.1 };
            let lb = if pt { &b.2 } else { &b.1 };
            crate::people::fold_search(la).cmp(&crate::people::fold_search(lb))
        });

        texts.push(TextDraw {
            text: if pt {
                format!("{} exibidas · busca em PT-BR e EN · clique para receber com munição cheia", filtered.len())
            } else {
                format!("{} shown · search in EN or PT-BR · click to receive with full ammo", filtered.len())
            },
            rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(18) },
            rgb: TEXT_DIM,
            size: 0,
            align: DT_LEFT,
        });
        y += s(22);

        let grid_top = y;
        let gap = s(10);
        let col_w = (cw - gap) / 2;
        let card_h = s(54);
        let row_step = card_h + s(8);
        let total_rows = (filtered.len() + 1) / 2;
        let t_start = texts.len();

        for (idx, (hash, en, pt_n, cat)) in filtered.iter().enumerate() {
            let row = idx / 2;
            let col = idx % 2;
            let card_y = grid_top + row as i32 * row_step - scroll;
            if card_y + card_h <= grid_top || card_y >= clip_bot {
                continue;
            }
            let card_x = cx + col as i32 * (col_w + gap);
            let vis_y0 = card_y.max(grid_top);
            let vis_y1 = (card_y + card_h).min(clip_bot);
            let hov = !wep_drop_open && hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
            fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { BORDER_GLOW } else { BORDER_SUBTLE }));

            let ix = card_x + s(7);
            let iy = card_y + s(6);
            let iw = s(76);
            let ih = card_h - s(12);
            let text_x = if icons::draw_weapon_icon(px, bw, bh, grid_top, clip_bot, *hash, ix, iy, iw, ih) {
                ix + iw + s(10)
            } else { ix + s(4) };

            let disp = if pt { pt_n } else { en };
            let alt_hint = crate::people::weapon_alt_hint(en, pt_n, pt);
            let cat_str = category_caption(*cat, pt);
            let sub_line = if alt_hint.is_empty() {
                cat_str.to_string()
            } else {
                format!("{cat_str}  ·  {alt_hint}")
            };

            texts.push(TextDraw {
                text: disp.clone(),
                rect: RECT { left: text_x, top: card_y + s(7), right: card_x + col_w - s(10), bottom: card_y + s(29) },
                rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
                size: 2,
                align: DT_LEFT,
            });
            texts.push(TextDraw {
                text: sub_line,
                rect: RECT { left: text_x, top: card_y + s(28), right: card_x + col_w - s(10), bottom: card_y + card_h - s(6) },
                rgb: if hov { CYAN } else { TEXT_MID },
                size: 0,
                align: DT_LEFT,
            });
            hits.push(HitBox {
                x: card_x,
                y: vis_y0,
                w: col_w,
                h: (vis_y1 - vis_y0).max(0),
                action: HitAction::Cmd(DashCmd::GiveWeapon { hash: *hash, name: disp.clone() }),
                tooltip: if pt { format!("Entregar {pt_n} ({en})") } else { format!("Give {en} ({pt_n})") },
                overlay_layer: false,
            });
        }
        *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));

        if wep_drop_open {
            let item_h = s(22).min((clip_bot - drop_y - s(8)) / (ALL_WEAPON_CATS.len() as i32 + 1));
            let dh = (ALL_WEAPON_CATS.len() as i32 + 1) * item_h + s(8);
            hits.push(HitBox { x: dx, y: drop_y, w: drop_w, h: dh, action: HitAction::CategoryPanel(texts.len()), tooltip: String::new(), overlay_layer: true });
            fill_round_rect(px, bw, bh, dx, drop_y + s(3), drop_w, dh, s(8), 0x0006_0412, None);
            fill_round_rect(px, bw, bh, dx, drop_y, drop_w, dh, s(8), 0x0011_0C26, Some(CYAN));
            let mut dy = drop_y + s(4);
            let ahov = hx >= dx + s(4) && hx < dx + drop_w - s(4) && hy >= dy && hy < dy + item_h;
            if ahov || wep_cat.is_none() {
                fill_round_rect(px, bw, bh, dx + s(4), dy, drop_w - s(8), item_h, s(5), if ahov { 0x002B_1D59 } else { BG_CARD }, None);
            }
            texts.push(TextDraw {
                text: if pt { "Todas as categorias" } else { "All categories" }.into(),
                rect: RECT { left: dx + s(12), top: dy, right: dx + drop_w - s(8), bottom: dy + item_h },
                rgb: if wep_cat.is_none() { CYAN } else { TEXT_HI },
                size: 0,
                align: DT_LEFT,
            });
            hits.push(HitBox { x: dx + s(4), y: dy, w: drop_w - s(8), h: item_h, action: HitAction::PickWepCat(None), tooltip: String::new(), overlay_layer: true });
            dy += item_h;
            for cat in ALL_WEAPON_CATS {
                let sel = wep_cat == Some(cat);
                let ihov = hx >= dx + s(4) && hx < dx + drop_w - s(4) && hy >= dy && hy < dy + item_h;
                if ihov || sel {
                    fill_round_rect(px, bw, bh, dx + s(4), dy, drop_w - s(8), item_h, s(5), if ihov { 0x002B_1D59 } else { BG_CARD }, None);
                }
                texts.push(TextDraw {
                    text: format!("{}  ({})", category_caption(cat, pt), weapons.iter().filter(|w| w.3 == cat).count()),
                    rect: RECT { left: dx + s(12), top: dy, right: dx + drop_w - s(8), bottom: dy + item_h },
                    rgb: if sel { CYAN } else { TEXT_HI },
                    size: 0,
                    align: DT_LEFT,
                });
                hits.push(HitBox { x: dx + s(4), y: dy, w: drop_w - s(8), h: item_h, action: HitAction::PickWepCat(Some(cat)), tooltip: String::new(), overlay_layer: true });
                dy += item_h;
            }
        }
        return (grid_top - cy) + total_rows as i32 * row_step + s(12);
    }

    // Sub-tab 1: 6-Slot Body Loadout Builder + Carried Summary + Saved Loadouts (Kerosene-style + Auto Suppressor!)
    if sub_tab == 1 {
        draw_search_input(px, bw, bh, texts, hits, cx, y, cw, s(32), focus,
            FocusInput::KitName, kit_name, tr("Loadout name (optional)"), &s);
        let list_top = y + s(40);
        let mut cy_cur = list_top - scroll;
        let t_start = texts.len();

        // Card 1: Currently carried on body (live summary)
        let (in_hand, [longs, hands, melee, throw]) = crate::people::carried_body_summary(pt);
        let sum_h = s(98);
        if cy_cur + sum_h > list_top && cy_cur < clip_bot {
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, cx, cy_cur, cw, sum_h, s(8), BG_CARD, Some(CYAN));
            texts.push(TextDraw {
                text: if pt { format!("Carregando no corpo  ·  Na mão: {in_hand}") } else { format!("Carried on body  ·  In hand: {in_hand}") },
                rect: RECT { left: cx + s(12), top: cy_cur + s(6), right: cx + cw - s(12), bottom: cy_cur + s(26) },
                rgb: CYAN,
                size: 2,
                align: DT_LEFT,
            });
            let half = (cw - s(32)) / 2;
            let rows_info = [
                (if pt { format!("Longas (2): {longs}") } else { format!("Long guns (2): {longs}") }, cx + s(12), cy_cur + s(30), half),
                (if pt { format!("Pistolas (2): {hands}") } else { format!("Handguns (2): {hands}") }, cx + s(20) + half, cy_cur + s(30), half),
                (if pt { format!("Corpo a corpo: {melee}") } else { format!("Melee (1): {melee}") }, cx + s(12), cy_cur + s(58), half),
                (if pt { format!("Arremessável: {throw}") } else { format!("Throwable (1): {throw}") }, cx + s(20) + half, cy_cur + s(58), half),
            ];
            for (txt, rx, ry, rw) in rows_info {
                texts.push(TextDraw {
                    text: txt,
                    rect: RECT { left: rx, top: ry, right: rx + rw, bottom: ry + s(22) },
                    rgb: TEXT_HI,
                    size: 0,
                    align: DT_LEFT,
                });
            }
        }
        cy_cur += sum_h + s(10);

        // Card 2: 6-Slot Builder rows (2 columns x 3 rows = 6 slots!)
        let slot_names: [&str; 6] = if pt {
            ["Arma Longa 1", "Arma Longa 2", "Pistola 1", "Pistola 2", "Corpo a Corpo", "Arremessável"]
        } else {
            ["Long Gun 1", "Long Gun 2", "Handgun 1", "Handgun 2", "Melee", "Throwable"]
        };
        let sgap = s(8);
        let col_w = (cw - sgap) / 2;
        let slot_h = s(44);
        let slot_step = slot_h + s(6);
        for slot in 0..6 {
            let row = slot as i32 / 2;
            let col = slot as i32 % 2;
            let ry = cy_cur + row * slot_step;
            if ry + slot_h <= list_top || ry >= clip_bot {
                continue;
            }
            let rx = cx + col * (col_w + sgap);
            let vis_y0 = ry.max(list_top);
            let vis_y1 = (ry + slot_h).min(clip_bot);
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, rx, ry, col_w, slot_h, s(7), BG_CARD, Some(BORDER_SUBTLE));
            let btn_w = s(28);
            let btn_h = s(26);
            let by = ry + (slot_h - btn_h) / 2;
            let bx_plus = rx + col_w - s(8) - btn_w;
            let bx_minus = bx_plus - s(134) - btn_w;
            let hm = hx >= bx_minus && hx < bx_minus + btn_w && hy >= vis_y0 && hy < vis_y1;
            let hp = hx >= bx_plus && hx < bx_plus + btn_w && hy >= vis_y0 && hy < vis_y1;
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, bx_minus, by, btn_w, btn_h, s(5), if hm { MAGENTA } else { BG_PILL }, Some(if hm { MAGENTA } else { BORDER_SUBTLE }));
            fill_round_rect_clip(px, bw, bh, list_top, clip_bot, bx_plus, by, btn_w, btn_h, s(5), if hp { CYAN } else { BG_PILL }, Some(if hp { CYAN } else { BORDER_SUBTLE }));
            texts.push(TextDraw { text: slot_names[slot].into(), rect: RECT { left: rx + s(10), top: ry, right: bx_minus - s(6), bottom: ry + slot_h }, rgb: TEXT_HI, size: 0, align: DT_LEFT });
            texts.push(TextDraw { text: "−".into(), rect: RECT { left: bx_minus, top: by, right: bx_minus + btn_w, bottom: by + btn_h }, rgb: TEXT_HI, size: 2, align: DT_CENTER });
            texts.push(TextDraw { text: "+".into(), rect: RECT { left: bx_plus, top: by, right: bx_plus + btn_w, bottom: by + btn_h }, rgb: if hp { BG_MAIN } else { TEXT_HI }, size: 2, align: DT_CENTER });
            let val_s = crate::people::builder_slot_value(slot, pt);
            texts.push(TextDraw {
                text: val_s,
                rect: RECT { left: bx_minus + btn_w + s(4), top: ry, right: bx_plus - s(4), bottom: ry + slot_h },
                rgb: CYAN,
                size: 0,
                align: DT_CENTER,
            });
            hits.push(HitBox { x: bx_minus, y: vis_y0, w: btn_w, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::StepLoadoutSlot(slot, false)), tooltip: String::new(), overlay_layer: false });
            hits.push(HitBox { x: bx_plus, y: vis_y0, w: btn_w, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::StepLoadoutSlot(slot, true)), tooltip: String::new(), overlay_layer: false });
        }
        cy_cur += 3 * slot_step + s(6);

        // Action strip for Builder: [Equipar Loadout] [Salvar Builder] [Salvar atual] [Ler corpo] [Limpar]
        let abh = s(32);
        if cy_cur + abh > list_top && cy_cur < clip_bot {
            let vis_y0 = cy_cur.max(list_top);
            let vis_y1 = (cy_cur + abh).min(clip_bot);
            let btns: [(&str, DashCmd, bool); 5] = [
                (if pt { "Equipar Loadout" } else { "Equip Loadout" }, DashCmd::EquipBuilderLoadout, true),
                (if pt { "Salvar Builder" } else { "Save Builder" }, DashCmd::SaveBuilderLoadout(kit_name.to_owned()), false),
                (if pt { "Salvar atual" } else { "Save Carried" }, DashCmd::SaveCurrentLoadout(kit_name.to_owned()), false),
                (if pt { "Ler do corpo" } else { "From Body" }, DashCmd::LoadBuilderFromBody, false),
                (if pt { "Limpar" } else { "Clear" }, DashCmd::ClearBuilderLoadout, false),
            ];
            let bgap = s(6);
            let bw5 = (cw - bgap * 4) / 5;
            for (i, (lbl, cmd, primary)) in btns.into_iter().enumerate() {
                let bx = cx + i as i32 * (bw5 + bgap);
                let hov = hx >= bx && hx < bx + bw5 && hy >= vis_y0 && hy < vis_y1;
                if primary {
                    fill_round_grad(px, bw, bh, bx, cy_cur, bw5, abh, s(6), if hov { CORAL } else { MAGENTA }, if hov { MAGENTA } else { CORAL });
                } else {
                    fill_round_rect_clip(px, bw, bh, list_top, clip_bot, bx, cy_cur, bw5, abh, s(6), if hov { BG_CARD_HOV } else { BG_PILL }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
                }
                texts.push(TextDraw { text: lbl.into(), rect: RECT { left: bx + s(3), top: cy_cur, right: bx + bw5 - s(3), bottom: cy_cur + abh }, rgb: if primary || hov { 0x00FF_FFFF } else { TEXT_HI }, size: 4, align: DT_CENTER });
                hits.push(HitBox { x: bx, y: vis_y0, w: bw5, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(cmd), tooltip: lbl.into(), overlay_layer: false });
            }
        }
        cy_cur += abh + s(12);

        let labels = if pt { ["Salvar", "Carregar", "Editar", "Restaurar"] }
                     else { ["Save", "Load", "Edit", "Restore"] };
        let tips = if pt { ["Salvar os seis campos neste perfil", "Aplicar o perfil salvo", "Abrir no editor", "Abrir a versão anterior no editor"] }
                   else { ["Save editor slots to profile", "Apply saved profile", "Open in editor", "Open previous version in editor"] };
        for (i, name) in crate::people::profile_names(pt).into_iter().enumerate() {
            let h = s(34);
            let top = cy_cur.max(list_top);
            let bot = (cy_cur + h).min(clip_bot);
            if bot > top {
                let step = s(90);
                let start = cx + cw - step * 4;
                fill_round_rect_clip(px,bw,bh,list_top,clip_bot,cx,cy_cur,cw,h,s(6),BG_CARD,Some(BORDER_SUBTLE));
                texts.push(TextDraw { text:name.into(), rect:RECT {left:cx+s(10),top:cy_cur,right:start-s(4),bottom:cy_cur+h},rgb:TEXT_HI,size:1,align:DT_LEFT });
                for (op, label) in labels.iter().enumerate() {
                    let x = start + step * op as i32;
                    let w = step - s(4);
                    let hover = hx >= x && hx < x+w && hy >= top && hy < bot;
                    fill_round_rect_clip(px,bw,bh,list_top,clip_bot,x,cy_cur+s(3),w,h-s(6),s(5),BG_PILL,Some(if hover {CYAN} else {BORDER_SUBTLE}));
                    texts.push(TextDraw {text:(*label).into(), rect:RECT {left:x,top:cy_cur,right:x+w,bottom:cy_cur+h},rgb:if hover {CYAN} else {TEXT_HI},size:4,align:DT_CENTER});
                    hits.push(HitBox {x,y:top,w,h:bot-top,action:HitAction::Cmd(DashCmd::Profile(i,op)),tooltip:tips[op].into(),overlay_layer:false});
                }
            }
            cy_cur += h + s(5);
        }
        cy_cur += s(8);

        // Saved Loadouts list (tekila-loadouts.ini)
        if cy_cur + s(20) > list_top && cy_cur < clip_bot {
            texts.push(TextDraw {
                text: if pt { format!("LOADOUTS SALVOS ({}) · tekila-loadouts.ini", saved_los.len()) } else { format!("SAVED LOADOUTS ({}) · tekila-loadouts.ini", saved_los.len()) },
                rect: RECT { left: cx, top: cy_cur, right: cx + cw, bottom: cy_cur + s(20) },
                rgb: CYAN,
                size: 4,
                align: DT_LEFT,
            });
        }
        cy_cur += s(24);
        if saved_los.is_empty() {
            if cy_cur + s(28) > list_top && cy_cur < clip_bot {
                texts.push(TextDraw {
                    text: if pt { "Nenhum loadout salvo. Monte acima ou clique em 'Salvar atual'!" } else { "No saved loadouts yet. Build one above or click 'Save Carried'!" }.into(),
                    rect: RECT { left: cx, top: cy_cur, right: cx + cw, bottom: cy_cur + s(26) },
                    rgb: TEXT_DIM,
                    size: 0,
                    align: DT_LEFT,
                });
            }
            cy_cur += s(30);
        } else {
            let row_h = s(46);
            let step = row_h + s(6);
            for (idx, lo) in saved_los.iter().enumerate() {
                if cy_cur + row_h > list_top && cy_cur < clip_bot {
                    let vis_y0 = cy_cur.max(list_top);
                    let vis_y1 = (cy_cur + row_h).min(clip_bot);
                    let del_w = s(34);
                    let eq_w = s(96);
                    let del_x = cx + cw - del_w - s(8);
                    let eq_x = del_x - eq_w - s(8);
                    let hov = hx >= cx && hx < cx + cw && hy >= vis_y0 && hy < vis_y1;
                    fill_round_rect_clip(px, bw, bh, list_top, clip_bot, cx, cy_cur, cw, row_h, s(7), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
                    texts.push(TextDraw { text: lo.name.clone(), rect: RECT { left: cx + s(12), top: cy_cur + s(4), right: eq_x - s(8), bottom: cy_cur + s(24) }, rgb: TEXT_HI, size: 2, align: DT_LEFT });
                    texts.push(TextDraw { text: crate::people::saved_loadout_summary(lo, pt), rect: RECT { left: cx + s(12), top: cy_cur + s(24), right: eq_x - s(8), bottom: cy_cur + row_h - s(4) }, rgb: TEXT_MID, size: 0, align: DT_LEFT });
                    let by = cy_cur + (row_h - s(28)) / 2;
                    let eq_hov = hx >= eq_x && hx < eq_x + eq_w && hy >= vis_y0 && hy < vis_y1;
                    fill_round_rect_clip(px, bw, bh, list_top, clip_bot, eq_x, by, eq_w, s(28), s(6), if eq_hov { 0x002B_1D59 } else { BG_PILL }, Some(if eq_hov { CYAN } else { BORDER_SUBTLE }));
                    texts.push(TextDraw { text: if pt { "Equipar" } else { "Equip" }.into(), rect: RECT { left: eq_x, top: by, right: eq_x + eq_w, bottom: by + s(28) }, rgb: if eq_hov { 0x00FF_FFFF } else { CYAN }, size: 4, align: DT_CENTER });
                    hits.push(HitBox { x: eq_x, y: vis_y0, w: eq_w, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::ApplySavedLoadout(idx)), tooltip: lo.name.clone(), overlay_layer: false });
                    let del_hov = hx >= del_x && hx < del_x + del_w && hy >= vis_y0 && hy < vis_y1;
                    fill_round_rect_clip(px, bw, bh, list_top, clip_bot, del_x, by, del_w, s(28), s(6), if del_hov { 0x0066_1836 } else { BG_PILL }, Some(if del_hov { MAGENTA } else { BORDER_SUBTLE }));
                    texts.push(TextDraw { text: "✕".into(), rect: RECT { left: del_x, top: by, right: del_x + del_w, bottom: by + s(28) }, rgb: TEXT_HI, size: 4, align: DT_CENTER });
                    hits.push(HitBox { x: del_x, y: vis_y0, w: del_w, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::DeleteSavedLoadout(idx)), tooltip: if pt { "Apagar loadout".into() } else { "Delete loadout".into() }, overlay_layer: false });
                }
                cy_cur += step;
            }
        }
        *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
        return (cy_cur + scroll - cy) + s(12);
    }

    // Sub-tab 2: Bullets & Options (Section 13 + Weapons Anywhere)
    let mut items = collect_section_items(13);
    items.push(TOGGLE + 24);
    let list_top = y;
    let row_h = s(42);
    let step = row_h + s(7);
    let t_start = texts.len();
    for (idx, &id) in items.iter().enumerate() {
        let ry = list_top + idx as i32 * step - scroll;
        if ry < list_top || ry + row_h > clip_bot {
            continue;
        }
        draw_feature_row(px, bw, bh, texts, hits, id, cx, ry, cw, row_h, hx, hy, &s, false);
    }
    *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
    (list_top - cy) + items.len() as i32 * step + s(12)
}

// --- REUSABLE SEARCH INPUT BAR ---

#[allow(clippy::too_many_arguments)]
fn draw_search_input(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    focus: FocusInput,
    want_focus: FocusInput,
    query: &str,
    placeholder: &str,
    s: &impl Fn(i32) -> i32,
) {
    let active = focus == want_focus;
    fill_round_rect(px, bw, bh, x, y, w, h, s(7), BG_INPUT, Some(if active { CYAN } else { BORDER_SUBTLE }));
    let disp = if query.is_empty() {
        if active { "|".into() } else { placeholder.to_string() }
    } else if active {
        format!("{query}|")
    } else {
        query.to_string()
    };
    texts.push(TextDraw {
        text: disp,
        rect: RECT { left: x + s(10), top: y, right: x + w - s(26), bottom: y + h },
        rgb: if query.is_empty() { TEXT_DIM } else { TEXT_HI },
        size: 1,
        align: DT_LEFT,
    });
    hits.push(HitBox { x, y, w, h, action: HitAction::Focus(want_focus), tooltip: placeholder.to_string(), overlay_layer: false });
    if !query.is_empty() {
        let clx = x + w - s(24);
        texts.push(TextDraw { text: "✕".into(), rect: RECT { left: clx, top: y, right: clx + s(20), bottom: y + h }, rgb: TEXT_MID, size: 0, align: DT_CENTER });
        hits.push(HitBox { x: clx, y, w: s(24), h, action: HitAction::ClearSearch(want_focus), tooltip: String::new(), overlay_layer: false });
    }
}

// --- TAB 12: SANDBOX (24 PHYSICS TOYS) ---

#[allow(clippy::too_many_arguments)]
fn paint_sandbox_tab(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    scroll_clip: &mut Option<(usize, usize, i32, i32)>,
    cx: i32,
    cy: i32,
    cw: i32,
    clip_bot: i32,
    scroll: i32,
    hx: i32,
    hy: i32,
    s: impl Fn(i32) -> i32,
    pt: bool,
) -> i32 {
    let mut y = cy;
    let active_n = crate::sandbox::active_count();
    texts.push(TextDraw {
        text: if pt { format!("Sandbox · 24 Brinquedos ({active_n} ativos)") } else { format!("Sandbox · 24 Toys ({active_n} active)") },
        rect: RECT { left: cx, top: y, right: cx + cw - s(160), bottom: y + s(26) },
        rgb: TEXT_HI,
        size: 3,
        align: DT_LEFT,
    });
    texts.push(TextDraw {
        text: if pt { "4 ações instantâneas + 20 modos contínuos de caos e física" } else { "4 one-shot powers + 20 continuous physics & chaos toys" }.into(),
        rect: RECT { left: cx, top: y + s(25), right: cx + cw - s(160), bottom: y + s(43) },
        rgb: TEXT_MID,
        size: 0,
        align: DT_LEFT,
    });

    // Reset all Sandbox toys button
    let rst_w = s(148);
    let rst_h = s(32);
    let rst_x = cx + cw - rst_w;
    let rst_y = y + s(4);
    let rhov = hx >= rst_x && hx < rst_x + rst_w && hy >= rst_y && hy < rst_y + rst_h;
    if active_n > 0 {
        fill_round_grad(px, bw, bh, rst_x, rst_y, rst_w, rst_h, s(7), if rhov { CORAL } else { MAGENTA }, if rhov { MAGENTA } else { CORAL });
    } else {
        fill_round_rect(px, bw, bh, rst_x, rst_y, rst_w, rst_h, s(7), if rhov { BG_CARD_HOV } else { BG_PILL }, Some(BORDER_SUBTLE));
    }
    texts.push(TextDraw {
        text: if pt { "Desligar tudo" } else { "Turn all off" }.into(),
        rect: RECT { left: rst_x + s(4), top: rst_y, right: rst_x + rst_w - s(4), bottom: rst_y + rst_h },
        rgb: if active_n > 0 { 0x00FF_FFFF } else { TEXT_MID },
        size: 4,
        align: DT_CENTER,
    });
    hits.push(HitBox {
        x: rst_x,
        y: rst_y,
        w: rst_w,
        h: rst_h,
        action: HitAction::Cmd(DashCmd::SandboxResetAll),
        tooltip: if pt { "Desativa todos os brinquedos ativos do Sandbox".into() } else { "Turns off every active Sandbox toy".into() },
        overlay_layer: false,
    });

    y += s(50);
    let grid_top = y;
    let gap = s(8);
    let cols = 3i32;
    let col_w = (cw - gap * (cols - 1)) / cols;
    let card_h = s(64);
    let row_step = card_h + s(8);
    let t_start = texts.len();

    for (idx, &(is_toggle, pt_n, en_n, pt_d, en_d)) in crate::sandbox::TOYS.iter().enumerate() {
        let row = idx as i32 / cols;
        let col = idx as i32 % cols;
        let card_y = grid_top + row * row_step - scroll;
        if card_y + card_h <= grid_top || card_y >= clip_bot {
            continue;
        }
        let card_x = cx + col * (col_w + gap);
        let vis_y0 = card_y.max(grid_top);
        let vis_y1 = (card_y + card_h).min(clip_bot);
        let hov = hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
        let on = is_toggle && crate::sandbox::is_on(idx);
        let bg = if on {
            0x0024_1244
        } else if hov {
            BG_CARD_HOV
        } else {
            BG_CARD
        };
        let border = if on {
            MAGENTA
        } else if hov {
            CYAN
        } else {
            BORDER_SUBTLE
        };
        fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(8), bg, Some(border));

        let name = if pt { pt_n } else { en_n };
        let desc = if pt { pt_d } else { en_d };
        let badge_w = s(52);
        let badge_h = s(20);
        let bx = card_x + col_w - badge_w - s(8);
        let by = card_y + s(8);
        if is_toggle {
            fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, bx, by, badge_w, badge_h, s(5), if on { MAGENTA } else { BG_INPUT }, Some(if on { CORAL } else { BORDER_SUBTLE }));
            texts.push(TextDraw {
                text: if on { "ON" } else { "OFF" }.into(),
                rect: RECT { left: bx, top: by, right: bx + badge_w, bottom: by + badge_h },
                rgb: if on { 0x00FF_FFFF } else { TEXT_DIM },
                size: 4,
                align: DT_CENTER,
            });
        } else {
            fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, bx, by, badge_w, badge_h, s(5), if hov { CYAN } else { 0x0012_2B45 }, Some(CYAN));
            texts.push(TextDraw {
                text: if pt { "USAR" } else { "FIRE" }.into(),
                rect: RECT { left: bx, top: by, right: bx + badge_w, bottom: by + badge_h },
                rgb: if hov { BG_MAIN } else { CYAN },
                size: 4,
                align: DT_CENTER,
            });
        }

        texts.push(TextDraw {
            text: name.into(),
            rect: RECT { left: card_x + s(10), top: card_y + s(7), right: bx - s(4), bottom: card_y + s(29) },
            rgb: if on || hov { 0x00FF_FFFF } else { TEXT_HI },
            size: 2,
            align: DT_LEFT,
        });
        texts.push(TextDraw {
            text: desc.into(),
            rect: RECT { left: card_x + s(10), top: card_y + s(32), right: card_x + col_w - s(10), bottom: card_y + card_h - s(6) },
            rgb: if on { CYAN } else { TEXT_MID },
            size: 0,
            align: DT_LEFT,
        });
        hits.push(HitBox {
            x: card_x,
            y: vis_y0,
            w: col_w,
            h: (vis_y1 - vis_y0).max(0),
            action: HitAction::Cmd(DashCmd::RunAction(260 + idx)),
            tooltip: desc.into(),
            overlay_layer: false,
        });
    }
    *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));
    let total_rows = ((crate::sandbox::TOY_COUNT as i32) + cols - 1) / cols;
    (grid_top - cy) + total_rows * row_step + s(12)
}

// --- TAB 13: SPOONER 3D EDITOR + SPAWN BY HASH (Ctrl+V) + 4,800+ OBJECTS ---

#[allow(clippy::too_many_arguments)]
fn paint_spooner_hash_tab(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    scroll_clip: &mut Option<(usize, usize, i32, i32)>,
    cx: i32,
    cy: i32,
    cw: i32,
    clip_bot: i32,
    sub_tab: usize,
    scroll: i32,
    focus: FocusInput,
    hash_q: &str,
    obj_q: &str,
    hx: i32,
    hy: i32,
    s: impl Fn(i32) -> i32,
    pt: bool,
) -> i32 {
    let mut y = cy;
    let objs = crate::catalog_extra::spooner_objects();
    let sub_labels = if pt {
        ["Spawn Hash & Spooner 3D".into(), format!("Objetos ({})", objs.len())]
    } else {
        ["Spawn Hash & 3D Spooner".into(), format!("Objects ({})", objs.len())]
    };
    let mut sx = cx;
    let sh = s(28);
    for (idx, lbl) in sub_labels.iter().enumerate() {
        let sw = s(210);
        let active = sub_tab == idx;
        let hov = hx >= sx && hx < sx + sw && hy >= y && hy < y + sh;
        if active {
            fill_round_grad(px, bw, bh, sx, y, sw, sh, s(6), MAGENTA, CORAL);
        } else {
            fill_round_rect(px, bw, bh, sx, y, sw, sh, s(6), if hov { BG_CARD_HOV } else { BG_PILL }, Some(BORDER_SUBTLE));
        }
        texts.push(TextDraw { text: lbl.clone(), rect: RECT { left: sx + s(6), top: y, right: sx + sw - s(6), bottom: y + sh }, rgb: if active { 0x00FF_FFFF } else { TEXT_MID }, size: 4, align: DT_CENTER });
        hits.push(HitBox { x: sx, y, w: sw, h: sh, action: HitAction::SubTab(idx), tooltip: String::new(), overlay_layer: false });
        sx += sw + s(8);
    }
    y += sh + s(12);

    if sub_tab == 0 {
        // Card 1: Spawn by Hash / Name (supports Ctrl+V paste + Enter!)
        let c1_h = s(104);
        fill_round_rect(px, bw, bh, cx, y, cw, c1_h, s(9), BG_CARD, Some(CYAN));
        texts.push(TextDraw {
            text: if pt { "Spawnar por Hash ou Nome (Ctrl+V para colar)" } else { "Spawn by Hash or Name (Ctrl+V to paste)" }.into(),
            rect: RECT { left: cx + s(14), top: y + s(10), right: cx + cw - s(14), bottom: y + s(30) },
            rgb: TEXT_HI,
            size: 2,
            align: DT_LEFT,
        });
        let inp_y = y + s(36);
        let inp_h = s(34);
        let btn_w = s(156);
        let inp_w = cw - btn_w - s(36);
        draw_search_input(
            px,
            bw,
            bh,
            texts,
            hits,
            cx + s(14),
            inp_y,
            inp_w,
            inp_h,
            focus,
            FocusInput::HashSpawn,
            hash_q,
            if pt { "Ex: 0x1234ABCD, adder, weapon_pistol, nome de prop..." } else { "e.g. 0x1234ABCD, adder, weapon_pistol, prop name..." },
            &s,
        );
        let bx = cx + s(14) + inp_w + s(8);
        let bhov = hx >= bx && hx < bx + btn_w && hy >= inp_y && hy < inp_y + inp_h;
        fill_round_grad(px, bw, bh, bx, inp_y, btn_w, inp_h, s(7), if bhov { CORAL } else { MAGENTA }, if bhov { MAGENTA } else { CORAL });
        texts.push(TextDraw {
            text: if pt { "Spawnar / Aplicar" } else { "Spawn / Apply" }.into(),
            rect: RECT { left: bx + s(4), top: inp_y, right: bx + btn_w - s(4), bottom: inp_y + inp_h },
            rgb: 0x00FF_FFFF,
            size: 4,
            align: DT_CENTER,
        });
        hits.push(HitBox {
            x: bx,
            y: inp_y,
            w: btn_w,
            h: inp_h,
            action: HitAction::Cmd(DashCmd::SpawnByHash(hash_q.trim().to_string())),
            tooltip: if pt { "Detecta automaticamente: Veículo, NPC, Objeto, Arma ou Peça de Roupa".into() } else { "Auto-detects Vehicle, Ped, Object, Weapon or Clothing piece".into() },
            overlay_layer: false,
        });
        texts.push(TextDraw {
            text: if pt { "Aceita 0xHEX, decimal ou nome (MurmurHash3 64-bit / JOAAT) · detecta tipo automaticamente" } else { "Accepts 0xHEX, decimal or name (MurmurHash3 64-bit / JOAAT) · auto-detects type" }.into(),
            rect: RECT { left: cx + s(14), top: y + s(76), right: cx + cw - s(14), bottom: y + c1_h - s(6) },
            rgb: TEXT_DIM,
            size: 0,
            align: DT_LEFT,
        });
        y += c1_h + s(12);

        // Card 2: Spooner 3D Entity Editor
        let spoon_on = crate::spooner::is_active();
        let c2_h = s(238);
        fill_round_rect(px, bw, bh, cx, y, cw, c2_h, s(9), BG_CARD, Some(if spoon_on { MAGENTA } else { BORDER_SUBTLE }));
        texts.push(TextDraw {
            text: if pt { "Modo Spooner · Editor de Entidades 3D" } else { "Spooner Mode · 3D Entity Editor" }.into(),
            rect: RECT { left: cx + s(14), top: y + s(10), right: cx + cw - s(110), bottom: y + s(32) },
            rgb: TEXT_HI,
            size: 2,
            align: DT_LEFT,
        });
        let pw = s(84);
        let ph = s(26);
        let px_t = cx + cw - pw - s(14);
        let py_t = y + s(10);
        draw_pill_toggle(px, bw, bh, texts, px_t, py_t, pw, ph, spoon_on, &s);
        hits.push(HitBox {
            x: px_t,
            y: py_t,
            w: pw,
            h: ph,
            action: HitAction::Cmd(DashCmd::RunAction(290)),
            tooltip: if pt { "Ativa/desativa câmera livre do Spooner (G segurar, F congelar, Del apagar)".into() } else { "Toggles Spooner free-cam editor (G hold, F freeze, Del delete)".into() },
            overlay_layer: false,
        });
        texts.push(TextDraw {
            text: crate::spooner::status_summary(pt),
            rect: RECT { left: cx + s(14), top: y + s(36), right: cx + cw - s(14), bottom: y + s(56) },
            rgb: CYAN,
            size: 0,
            align: DT_LEFT,
        });

        let draw_btn_row = |px: &mut [u32], texts: &mut Vec<TextDraw>, hits: &mut Vec<HitBox>, ry: i32, btns: &[(&str, DashCmd)]| {
            let bgap = s(8);
            let n = btns.len() as i32;
            let bw_btn = (cw - s(28) - bgap * (n - 1)) / n;
            let bh_btn = s(36);
            for (i, (lbl, cmd)) in btns.iter().enumerate() {
                let bx = cx + s(14) + i as i32 * (bw_btn + bgap);
                let hov = hx >= bx && hx < bx + bw_btn && hy >= ry && hy < ry + bh_btn;
                fill_round_rect(px, bw, bh, bx, ry, bw_btn, bh_btn, s(7), if hov { BG_CARD_HOV } else { BG_PILL }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
                texts.push(TextDraw {
                    text: (*lbl).into(),
                    rect: RECT { left: bx + s(4), top: ry, right: bx + bw_btn - s(4), bottom: ry + bh_btn },
                    rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
                    size: 0,
                    align: DT_CENTER,
                });
                hits.push(HitBox { x: bx, y: ry, w: bw_btn, h: bh_btn, action: HitAction::Cmd(cmd.clone()), tooltip: (*lbl).into(), overlay_layer: false });
            }
        };

        let row_a: [(&str, DashCmd); 4] = if pt {
            [("Selecionar mira", DashCmd::RunAction(291)), ("Segurar/Soltar (G)", DashCmd::RunAction(292)), ("Congelar (F)", DashCmd::RunAction(293)), ("Pousar no chão", DashCmd::RunAction(294))]
        } else {
            [("Select aimed", DashCmd::RunAction(291)), ("Hold/Drop (G)", DashCmd::RunAction(292)), ("Freeze (F)", DashCmd::RunAction(293)), ("Place on ground", DashCmd::RunAction(294))]
        };
        let row_b: [(&str, DashCmd); 4] = if pt {
            [("Anexar ao carro", DashCmd::RunAction(295)), ("Desanexar", DashCmd::RunAction(296)), ("Apagar (Del)", DashCmd::RunAction(297)), ("Distância +2m", DashCmd::SpoonerDist(2.0))]
        } else {
            [("Attach to car", DashCmd::RunAction(295)), ("Detach", DashCmd::RunAction(296)), ("Delete (Del)", DashCmd::RunAction(297)), ("Distance +2m", DashCmd::SpoonerDist(2.0))]
        };
        let row_c: [(&str, DashCmd); 4] = if pt {
            [("Distância -2m", DashCmd::SpoonerDist(-2.0)), ("Girar Yaw -15°", DashCmd::SpoonerRot(0.0, 0.0, -15.0)), ("Girar Yaw +15°", DashCmd::SpoonerRot(0.0, 0.0, 15.0)), ("Inclinar Pitch +15°", DashCmd::SpoonerRot(15.0, 0.0, 0.0))]
        } else {
            [("Distance -2m", DashCmd::SpoonerDist(-2.0)), ("Rotate Yaw -15°", DashCmd::SpoonerRot(0.0, 0.0, -15.0)), ("Rotate Yaw +15°", DashCmd::SpoonerRot(0.0, 0.0, 15.0)), ("Tilt Pitch +15°", DashCmd::SpoonerRot(15.0, 0.0, 0.0))]
        };
        draw_btn_row(px, texts, hits, y + s(66), &row_a);
        draw_btn_row(px, texts, hits, y + s(112), &row_b);
        draw_btn_row(px, texts, hits, y + s(158), &row_c);
        texts.push(TextDraw {
            text: if pt { "No Modo Spooner: WASD voa câmera · G segura/solta · PgUp/PgDn aproxima/afasta · F congela · Del apaga" } else { "In Spooner Mode: WASD flies cam · G hold/drop · PgUp/PgDn distance · F freeze · Del delete" }.into(),
            rect: RECT { left: cx + s(14), top: y + s(204), right: cx + cw - s(14), bottom: y + c2_h - s(6) },
            rgb: TEXT_DIM,
            size: 0,
            align: DT_LEFT,
        });
        return (y - cy) + c2_h + s(16);
    }

    // Sub-tab 1: 4,800+ Searchable Spooner Objects
    let bar_h = s(32);
    draw_search_input(
        px,
        bw,
        bh,
        texts,
        hits,
        cx,
        y,
        cw,
        bar_h,
        focus,
        FocusInput::ObjSearch,
        obj_q,
        if pt { "Buscar entre 4.800+ objetos (ex: ramp, chair, palm, barrel, sign)..." } else { "Search 4,800+ objects (e.g. ramp, chair, palm, barrel, sign)..." },
        &s,
    );
    y += bar_h + s(8);
    let ql = obj_q.to_ascii_lowercase();
    let filtered: Vec<&crate::catalog_extra::SpoonerObject> = objs
        .iter()
        .filter(|o| ql.is_empty() || o.name.to_ascii_lowercase().contains(&ql))
        .collect();
    texts.push(TextDraw {
        text: if pt { format!("{} objetos exibidos · clique para spawnar na sua frente", filtered.len()) } else { format!("{} objects shown · click to spawn in front of you", filtered.len()) },
        rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(18) },
        rgb: TEXT_DIM,
        size: 0,
        align: DT_LEFT,
    });
    y += s(22);

    let grid_top = y;
    let gap = s(8);
    let col_w = (cw - gap) / 2;
    let card_h = s(44);
    let row_step = card_h + s(6);
    let t_start = texts.len();
    for (idx, obj) in filtered.iter().enumerate() {
        let row = idx as i32 / 2;
        let col = idx as i32 % 2;
        let card_y = grid_top + row * row_step - scroll;
        if card_y + card_h <= grid_top || card_y >= clip_bot {
            continue;
        }
        let card_x = cx + col * (col_w + gap);
        let vis_y0 = card_y.max(grid_top);
        let vis_y1 = (card_y + card_h).min(clip_bot);
        let hov = hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
        fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(7), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
        texts.push(TextDraw {
            text: obj.name.clone(),
            rect: RECT { left: card_x + s(10), top: card_y + s(4), right: card_x + col_w - s(64), bottom: card_y + s(24) },
            rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
            size: 1,
            align: DT_LEFT,
        });
        texts.push(TextDraw {
            text: format!("0x{:08X}", obj.hash as u32),
            rect: RECT { left: card_x + s(10), top: card_y + s(24), right: card_x + col_w - s(64), bottom: card_y + card_h - s(4) },
            rgb: TEXT_DIM,
            size: 0,
            align: DT_LEFT,
        });
        texts.push(TextDraw {
            text: if pt { "Spawnar" } else { "Spawn" }.into(),
            rect: RECT { left: card_x + col_w - s(62), top: card_y, right: card_x + col_w - s(8), bottom: card_y + card_h },
            rgb: if hov { MAGENTA } else { CYAN },
            size: 4,
            align: DT_RIGHT,
        });
        hits.push(HitBox {
            x: card_x,
            y: vis_y0,
            w: col_w,
            h: (vis_y1 - vis_y0).max(0),
            action: HitAction::Cmd(DashCmd::SpawnSpoonerObject { name: obj.name.clone(), hash: obj.hash }),
            tooltip: format!("{} (0x{:X})", obj.name, obj.hash),
            overlay_layer: false,
        });
    }
    *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));
    let total_rows = (filtered.len() as i32 + 1) / 2;
    (grid_top - cy) + total_rows * row_step + s(12)
}

// --- GENERIC SECTION VIEW (Player, Body & Clothes + Anims + Wardrobe 17k, People, World, Police, Teleport + Landmarks 1.4k, Money, Story, Camera & HUD, Menu + Keybinds) ---

#[allow(clippy::too_many_arguments)]
fn paint_generic_section(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    scroll_clip: &mut Option<(usize, usize, i32, i32)>,
    tab: usize,
    sub_tab: usize,
    cx: i32,
    cy: i32,
    cw: i32,
    _clip_top: i32,
    clip_bot: i32,
    scroll: i32,
    focus: FocusInput,
    landmark_q: &str,
    anim_q: &str,
    wardrobe_q: &str,
    hx: i32,
    hy: i32,
    s: impl Fn(i32) -> i32,
    pt: bool,
) -> i32 {
    let mut y = cy;
    texts.push(TextDraw {
        text: tr(SECTIONS[tab].0).to_string(),
        rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(26) },
        rgb: TEXT_HI,
        size: 3,
        align: DT_LEFT,
    });
    texts.push(TextDraw {
        text: tr(SECTIONS[tab].1).to_string(),
        rect: RECT { left: cx, top: y + s(25), right: cx + cw, bottom: y + s(43) },
        rgb: TEXT_MID,
        size: 0,
        align: DT_LEFT,
    });
    y += s(48);

    // Collect standard sub-sections + any special rich sub-tabs for Teleport (tab 7), Character (tab 3), Menu (tab 11)
    let subs = sub_sections_of(tab);
    let direct: Vec<usize> = SECTIONS[tab].2.iter().copied().filter(|&i| i < SUB && !matches!(i, 0..=2 | 7 | 20 | 21 | 34 | 45 | 50 | 65 | 79 | 89 | 200..=202 | 204 | 207..=209 | 211 | 212 | 223..=225)).collect();

    #[derive(Clone)]
    enum SubKind {
        Direct,
        Section(usize),
        Landmarks,
        Anims,
        Wardrobe,
        Keybinds,
    }
    let mut pills: Vec<(String, String, SubKind)> = Vec::new();
    let has_special = matches!(tab, 3 | 7 | 11);
    if !subs.is_empty() || has_special {
        if !direct.is_empty() {
            pills.push((if pt { "Geral".into() } else { "General".into() }, String::new(), SubKind::Direct));
        }
        for sub_k in subs {
            pills.push((tr(SECTIONS[sub_k].0).to_string(), tr(SECTIONS[sub_k].1).to_string(), SubKind::Section(sub_k)));
        }
        if tab == 3 {
            pills.push((
                if pt { format!("Animações ({})", crate::catalog_extra::animations().len()) } else { format!("Anims ({})", crate::catalog_extra::animations().len()) },
                if pt { "1.424 cenários e animações".into() } else { "1,424 scenarios & animations".into() },
                SubKind::Anims,
            ));
            pills.push((
                if pt { "Guarda-Roupa (17k)".into() } else { "Wardrobe (17k)".into() },
                if pt { "17.690 peças de roupa (história + NPCs)".into() } else { "17,690 wardrobe pieces (story + NPCs)".into() },
                SubKind::Wardrobe,
            ));
        } else if tab == 7 {
            pills.push((
                if pt { format!("Locais ({})", crate::catalog_extra::landmarks().len()) } else { format!("Landmarks ({})", crate::catalog_extra::landmarks().len()) },
                if pt { "1.414 locais nomeados de Leonida com teleporte seguro".into() } else { "1,414 named Leonida landmarks with safe ground-Z".into() },
                SubKind::Landmarks,
            ));
        } else if tab == 11 {
            pills.push((
                if pt { "Atalhos (Teclas)".into() } else { "Hotkeys".into() },
                if pt { "Definir teclas de atalho personalizadas".into() } else { "Configure custom hotkeys".into() },
                SubKind::Keybinds,
            ));
        }
    }

    let mut selected_kind = SubKind::Direct;
    if !pills.is_empty() {
        let gap = s(6);
        let n = pills.len() as i32;
        let sw = ((cw - gap * (n - 1)) / n).min(s(154));
        let sh = s(28);
        let mut sx = cx;
        for (pill_idx, (lbl, tip, kind)) in pills.iter().enumerate() {
            let act = sub_tab == pill_idx;
            let hov = hx >= sx && hx < sx + sw && hy >= y && hy < y + sh;
            if act {
                fill_round_grad(px, bw, bh, sx, y, sw, sh, s(6), MAGENTA, CORAL);
                selected_kind = kind.clone();
            } else {
                fill_round_rect(px, bw, bh, sx, y, sw, sh, s(6), if hov { BG_CARD_HOV } else { BG_PILL }, Some(BORDER_SUBTLE));
            }
            texts.push(TextDraw { text: lbl.clone(), rect: RECT { left: sx + s(4), top: y, right: sx + sw - s(4), bottom: y + sh }, rgb: if act { 0x00FF_FFFF } else { TEXT_MID }, size: 4, align: DT_CENTER });
            hits.push(HitBox { x: sx, y, w: sw, h: sh, action: HitAction::SubTab(pill_idx), tooltip: tip.clone(), overlay_layer: false });
            sx += sw + gap;
        }
        y += sh + s(12);
    }

    // Dispatch special rich sub-tabs!
    match selected_kind {
        SubKind::Landmarks => {
            let bar_h = s(32);
            draw_search_input(
                px, bw, bh, texts, hits, cx, y, cw, bar_h, focus, FocusInput::LandmarkSearch, landmark_q,
                if pt { "Buscar entre 1.414 locais de Leonida (ex: Vice Beach, Airport, Keys, Club)..." } else { "Search 1,414 Leonida landmarks (e.g. Vice Beach, Airport, Keys, Club)..." },
                &s,
            );
            y += bar_h + s(8);
            let ql = landmark_q.to_ascii_lowercase();
            let all = crate::catalog_extra::landmarks();
            let filtered: Vec<(usize, &crate::catalog_extra::Landmark)> = all
                .iter()
                .enumerate()
                .filter(|(_, l)| ql.is_empty() || l.name.to_ascii_lowercase().contains(&ql) || l.category.to_ascii_lowercase().contains(&ql))
                .collect();
            texts.push(TextDraw {
                text: if pt { format!("{} locais · clique para teleportar (seu carro vai junto)", filtered.len()) } else { format!("{} landmarks · click to teleport (car comes along)", filtered.len()) },
                rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(18) },
                rgb: TEXT_DIM,
                size: 0,
                align: DT_LEFT,
            });
            y += s(22);
            let grid_top = y;
            let gap = s(8);
            let col_w = (cw - gap) / 2;
            let card_h = s(48);
            let row_step = card_h + s(6);
            let t_start = texts.len();
            for (pos, (real_idx, lm)) in filtered.iter().enumerate() {
                let row = pos as i32 / 2;
                let col = pos as i32 % 2;
                let card_y = grid_top + row * row_step - scroll;
                if card_y + card_h <= grid_top || card_y >= clip_bot {
                    continue;
                }
                let card_x = cx + col * (col_w + gap);
                let vis_y0 = card_y.max(grid_top);
                let vis_y1 = (card_y + card_h).min(clip_bot);
                let hov = hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(7), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
                texts.push(TextDraw {
                    text: lm.name.clone(),
                    rect: RECT { left: card_x + s(10), top: card_y + s(5), right: card_x + col_w - s(54), bottom: card_y + s(25) },
                    rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
                    size: 2,
                    align: DT_LEFT,
                });
                texts.push(TextDraw {
                    text: format!("{}  ·  {:.0}, {:.0}", lm.category, lm.x, lm.y),
                    rect: RECT { left: card_x + s(10), top: card_y + s(25), right: card_x + col_w - s(54), bottom: card_y + card_h - s(5) },
                    rgb: if hov { CYAN } else { TEXT_MID },
                    size: 0,
                    align: DT_LEFT,
                });
                texts.push(TextDraw {
                    text: "TP".into(),
                    rect: RECT { left: card_x + col_w - s(46), top: card_y, right: card_x + col_w - s(10), bottom: card_y + card_h },
                    rgb: if hov { MAGENTA } else { CYAN },
                    size: 4,
                    align: DT_RIGHT,
                });
                hits.push(HitBox {
                    x: card_x,
                    y: vis_y0,
                    w: col_w,
                    h: (vis_y1 - vis_y0).max(0),
                    action: HitAction::Cmd(DashCmd::TeleportLandmark(*real_idx)),
                    tooltip: format!("{} ({})", lm.name, lm.category),
                    overlay_layer: false,
                });
            }
            *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));
            let total_rows = (filtered.len() as i32 + 1) / 2;
            return (grid_top - cy) + total_rows * row_step + s(12);
        }
        SubKind::Anims => {
            // Controls row: [Target: You / Nearest / Nearby] [Random] [Stop]
            let bh_top = s(30);
            let tgt = crate::catalog_extra::ANIM_TARGET.load(Ordering::Relaxed);
            let tgt_lbl = match (tgt, pt) {
                (0, true) => "Alvo: Você",
                (1, true) => "Alvo: NPC próx.",
                (_, true) => "Alvo: Perto",
                (0, false) => "Target: You",
                (1, false) => "Target: Nearest",
                (_, false) => "Target: Nearby",
            };
            let btns: [(&str, DashCmd); 3] = [
                (tgt_lbl, DashCmd::CycleAnimTarget),
                (if pt { "Aleatória" } else { "Random" }, DashCmd::RandomAnim),
                (if pt { "Parar animação" } else { "Stop animation" }, DashCmd::StopAnim),
            ];
            let bgap = s(8);
            let bw3 = (cw - bgap * 2) / 3;
            for (i, (lbl, cmd)) in btns.into_iter().enumerate() {
                let bx = cx + i as i32 * (bw3 + bgap);
                let hov = hx >= bx && hx < bx + bw3 && hy >= y && hy < y + bh_top;
                fill_round_rect(px, bw, bh, bx, y, bw3, bh_top, s(7), if hov { BG_CARD_HOV } else { BG_PILL }, Some(if hov { CYAN } else { BORDER_SUBTLE }));
                texts.push(TextDraw { text: lbl.into(), rect: RECT { left: bx + s(4), top: y, right: bx + bw3 - s(4), bottom: y + bh_top }, rgb: if i == 0 { CYAN } else { TEXT_HI }, size: 4, align: DT_CENTER });
                hits.push(HitBox { x: bx, y, w: bw3, h: bh_top, action: HitAction::Cmd(cmd), tooltip: lbl.into(), overlay_layer: false });
            }
            y += bh_top + s(8);

            let bar_h = s(32);
            draw_search_input(
                px, bw, bh, texts, hits, cx, y, cw, bar_h, focus, FocusInput::AnimSearch, anim_q,
                if pt { "Buscar entre 1.424 animações (ex: dance, sit, smoke, yoga, guitar)..." } else { "Search 1,424 animations (e.g. dance, sit, smoke, yoga, guitar)..." },
                &s,
            );
            y += bar_h + s(8);
            let ql = anim_q.to_ascii_lowercase();
            let all = crate::catalog_extra::animations();
            let filtered: Vec<(usize, &crate::catalog_extra::AnimEntry)> = all
                .iter()
                .enumerate()
                .filter(|(_, a)| ql.is_empty() || a.name.to_ascii_lowercase().contains(&ql) || a.group.to_ascii_lowercase().contains(&ql))
                .collect();
            let grid_top = y;
            let gap = s(8);
            let col_w = (cw - gap) / 2;
            let card_h = s(44);
            let row_step = card_h + s(6);
            let t_start = texts.len();
            for (pos, (real_idx, a)) in filtered.iter().enumerate() {
                let row = pos as i32 / 2;
                let col = pos as i32 % 2;
                let card_y = grid_top + row * row_step - scroll;
                if card_y + card_h <= grid_top || card_y >= clip_bot {
                    continue;
                }
                let card_x = cx + col * (col_w + gap);
                let vis_y0 = card_y.max(grid_top);
                let vis_y1 = (card_y + card_h).min(clip_bot);
                let hov = hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(7), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
                texts.push(TextDraw {
                    text: a.name.clone(),
                    rect: RECT { left: card_x + s(10), top: card_y + s(4), right: card_x + col_w - s(54), bottom: card_y + s(24) },
                    rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
                    size: 1,
                    align: DT_LEFT,
                });
                texts.push(TextDraw {
                    text: a.group.clone(),
                    rect: RECT { left: card_x + s(10), top: card_y + s(24), right: card_x + col_w - s(54), bottom: card_y + card_h - s(4) },
                    rgb: if hov { CYAN } else { TEXT_MID },
                    size: 0,
                    align: DT_LEFT,
                });
                texts.push(TextDraw {
                    text: "▶".into(),
                    rect: RECT { left: card_x + col_w - s(44), top: card_y, right: card_x + col_w - s(10), bottom: card_y + card_h },
                    rgb: if hov { MAGENTA } else { CYAN },
                    size: 2,
                    align: DT_RIGHT,
                });
                hits.push(HitBox {
                    x: card_x,
                    y: vis_y0,
                    w: col_w,
                    h: (vis_y1 - vis_y0).max(0),
                    action: HitAction::Cmd(DashCmd::PlayAnim(*real_idx)),
                    tooltip: format!("{} ({}, 0x{:08X})", a.name, a.group, a.hash),
                    overlay_layer: false,
                });
            }
            *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));
            let total_rows = (filtered.len() as i32 + 1) / 2;
            return (grid_top - cy) + total_rows * row_step + s(12);
        }
        SubKind::Wardrobe => {
            let bar_h = s(32);
            draw_search_input(
                px, bw, bh, texts, hits, cx, y, cw, bar_h, focus, FocusInput::WardrobeSearch, wardrobe_q,
                if pt { "Buscar entre 17.690 peças (ex: jacket, bikini, cap, shades, boots, police)..." } else { "Search 17,690 wardrobe pieces (e.g. jacket, bikini, cap, shades, boots, police)..." },
                &s,
            );
            y += bar_h + s(8);
            let ql = wardrobe_q.to_ascii_lowercase();
            let all = crate::catalog_extra::wardrobe_pieces();
            let filtered: Vec<(usize, &crate::catalog_extra::WardrobePiece)> = all
                .iter()
                .enumerate()
                .filter(|(_, w)| ql.is_empty() || w.name.to_ascii_lowercase().contains(&ql) || w.category.to_ascii_lowercase().contains(&ql))
                .take(400)
                .collect();
            texts.push(TextDraw {
                text: if pt {
                    format!("{} exibidas (total {}) · digite para filtrar · clique para vestir", filtered.len(), all.len())
                } else {
                    format!("{} shown ({} total) · type to filter · click to wear", filtered.len(), all.len())
                },
                rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(18) },
                rgb: TEXT_DIM,
                size: 0,
                align: DT_LEFT,
            });
            y += s(22);
            let grid_top = y;
            let gap = s(8);
            let col_w = (cw - gap) / 2;
            let card_h = s(46);
            let row_step = card_h + s(6);
            let t_start = texts.len();
            for (pos, (real_idx, wp)) in filtered.iter().enumerate() {
                let row = pos as i32 / 2;
                let col = pos as i32 % 2;
                let card_y = grid_top + row * row_step - scroll;
                if card_y + card_h <= grid_top || card_y >= clip_bot {
                    continue;
                }
                let card_x = cx + col * (col_w + gap);
                let vis_y0 = card_y.max(grid_top);
                let vis_y1 = (card_y + card_h).min(clip_bot);
                let hov = hx >= card_x && hx < card_x + col_w && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, grid_top, clip_bot, card_x, card_y, col_w, card_h, s(7), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
                let g_tag = match wp.gender {
                    1 => "M",
                    2 => "F",
                    _ => "U",
                };
                texts.push(TextDraw {
                    text: wp.name.clone(),
                    rect: RECT { left: card_x + s(10), top: card_y + s(4), right: card_x + col_w - s(64), bottom: card_y + s(24) },
                    rgb: if hov { 0x00FF_FFFF } else { TEXT_HI },
                    size: 1,
                    align: DT_LEFT,
                });
                texts.push(TextDraw {
                    text: format!("{}  ·  [{}]", wp.category, g_tag),
                    rect: RECT { left: card_x + s(10), top: card_y + s(25), right: card_x + col_w - s(64), bottom: card_y + card_h - s(4) },
                    rgb: if hov { CYAN } else { TEXT_MID },
                    size: 0,
                    align: DT_LEFT,
                });
                texts.push(TextDraw {
                    text: if pt { "Vestir" } else { "Wear" }.into(),
                    rect: RECT { left: card_x + col_w - s(56), top: card_y, right: card_x + col_w - s(8), bottom: card_y + card_h },
                    rgb: if hov { MAGENTA } else { CYAN },
                    size: 4,
                    align: DT_RIGHT,
                });
                hits.push(HitBox {
                    x: card_x,
                    y: vis_y0,
                    w: col_w,
                    h: (vis_y1 - vis_y0).max(0),
                    action: HitAction::Cmd(DashCmd::EquipWardrobe(*real_idx)),
                    tooltip: format!("{} ({}, 0x{:08X})", wp.name, wp.category, wp.hash),
                    overlay_layer: false,
                });
            }
            *scroll_clip = Some((t_start, texts.len(), grid_top, clip_bot));
            let total_rows = (filtered.len() as i32 + 1) / 2;
            return (grid_top - cy) + total_rows * row_step + s(12);
        }
        SubKind::Keybinds => {
            texts.push(TextDraw {
                text: if pt { "Use − / + para vincular qualquer tecla rápida (salvo em tekila-keybinds.ini)" } else { "Use − / + to bind any hotkey (saved in tekila-keybinds.ini)" }.into(),
                rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(18) },
                rgb: TEXT_DIM,
                size: 0,
                align: DT_LEFT,
            });
            y += s(24);
            let list_top = y;
            let row_h = s(42);
            let step = row_h + s(7);
            let t_start = texts.len();
            for (idx, &(act_id, pt_lbl, en_lbl)) in crate::kextras::BINDABLE_ACTIONS.iter().enumerate() {
                let ry = list_top + idx as i32 * step - scroll;
                if ry + row_h <= list_top || ry >= clip_bot {
                    continue;
                }
                let vis_y0 = ry.max(list_top);
                let vis_y1 = (ry + row_h).min(clip_bot);
                let hov = hx >= cx && hx < cx + cw && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, list_top, clip_bot, cx, ry, cw, row_h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { CYAN } else { BORDER_SUBTLE }));

                let vk = crate::kextras::keybind_for(act_id);
                let kname = if vk == 0 {
                    if pt { "Nenhum" } else { "None" }
                } else {
                    crate::kextras::keybind_name(vk)
                };
                let right_w = s(190);
                texts.push(TextDraw {
                    text: if pt { pt_lbl } else { en_lbl }.into(),
                    rect: RECT { left: cx + s(14), top: ry, right: cx + cw - right_w - s(8), bottom: ry + row_h },
                    rgb: TEXT_HI,
                    size: 1,
                    align: DT_LEFT,
                });
                let btn_w = s(32);
                let btn_h = s(28);
                let by = ry + (row_h - btn_h) / 2;
                let bx_minus = cx + cw - right_w;
                let bx_plus = cx + cw - s(10) - btn_w;
                let hm = hx >= bx_minus && hx < bx_minus + btn_w && hy >= vis_y0 && hy < vis_y1;
                let hp = hx >= bx_plus && hx < bx_plus + btn_w && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, list_top, clip_bot, bx_minus, by, btn_w, btn_h, s(5), if hm { MAGENTA } else { BG_PILL }, Some(if hm { MAGENTA } else { BORDER_SUBTLE }));
                fill_round_rect_clip(px, bw, bh, list_top, clip_bot, bx_plus, by, btn_w, btn_h, s(5), if hp { CYAN } else { BG_PILL }, Some(if hp { CYAN } else { BORDER_SUBTLE }));
                texts.push(TextDraw { text: "−".into(), rect: RECT { left: bx_minus, top: by, right: bx_minus + btn_w, bottom: by + btn_h }, rgb: TEXT_HI, size: 2, align: DT_CENTER });
                texts.push(TextDraw { text: "+".into(), rect: RECT { left: bx_plus, top: by, right: bx_plus + btn_w, bottom: by + btn_h }, rgb: if hp { BG_MAIN } else { TEXT_HI }, size: 2, align: DT_CENTER });
                let mid_x = bx_minus + btn_w + s(6);
                let mid_w = (bx_plus - s(6) - mid_x).max(s(40));
                texts.push(TextDraw {
                    text: kname.into(),
                    rect: RECT { left: mid_x, top: ry, right: mid_x + mid_w, bottom: ry + row_h },
                    rgb: if vk == 0 { TEXT_DIM } else { CYAN },
                    size: 2,
                    align: DT_CENTER,
                });
                hits.push(HitBox { x: bx_minus, y: vis_y0, w: btn_w, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::CycleKeybind(act_id, false)), tooltip: String::new(), overlay_layer: false });
                hits.push(HitBox { x: bx_plus, y: vis_y0, w: btn_w, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::CycleKeybind(act_id, true)), tooltip: String::new(), overlay_layer: false });
            }
            *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
            return (list_top - cy) + crate::kextras::BINDABLE_ACTIONS.len() as i32 * step + s(12);
        }
        SubKind::Section(sub_k) => {
            let active_items = collect_section_items(sub_k);
            let list_top = y;
            let row_h = s(42);
            let step = row_h + s(7);
            let t_start = texts.len();
            for (idx, &id) in active_items.iter().enumerate() {
                let ry = list_top + idx as i32 * step - scroll;
                if ry < list_top || ry + row_h > clip_bot {
                    continue;
                }
                let cta = id == 97;
                draw_feature_row(px, bw, bh, texts, hits, id, cx, ry, cw, row_h, hx, hy, &s, cta);
            }
            *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
            return (list_top - cy) + active_items.len() as i32 * step + s(12);
        }
        SubKind::Direct => {}
    }

    let active_items = direct;

    let list_top = y;
    let row_h = s(42);
    let step = row_h + s(7);
    let t_start = texts.len();
    for (idx, &id) in active_items.iter().enumerate() {
        let ry = list_top + idx as i32 * step - scroll;
        if ry < list_top || ry + row_h > clip_bot {
            continue;
        }
        let cta = id == 97; // Highlight "Aplicar alterações" with neon gradient!
        draw_feature_row(px, bw, bh, texts, hits, id, cx, ry, cw, row_h, hx, hy, &s, cta);
    }
    *scroll_clip = Some((t_start, texts.len(), list_top, clip_bot));
    (list_top - cy) + active_items.len() as i32 * step + s(12)
}

// --- GLOBAL SEARCH VIEW (Features + Vehicles + Weapons in one unified list!) ---

#[allow(clippy::too_many_arguments)]
fn paint_global_search(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    texts: &mut Vec<TextDraw>,
    hits: &mut Vec<HitBox>,
    scroll_clip: &mut Option<(usize, usize, i32, i32)>,
    cx: i32,
    cy: i32,
    cw: i32,
    clip_top: i32,
    clip_bot: i32,
    scroll: i32,
    q: &str,
    vehicles: &[(String, String, String, u64, f32)],
    weapons: &[(u32, String, String, WeaponIcon)],
    hx: i32,
    hy: i32,
    s: impl Fn(i32) -> i32,
    pt: bool,
) -> i32 {
    let ql = q.to_ascii_lowercase();
    let mut y = cy - scroll;
    let row_h = s(44);
    let step = row_h + s(7);
    let t_start = texts.len();

    // 1. Matching vehicles (up to 16; matches display name, internal model name, and class)
    let vhits: Vec<_> = vehicles
        .iter()
        .filter(|(cls, model, display, _, _)| menu::vehicle_matches_query(cls, model, display, q))
        .take(16)
        .collect();
    if !vhits.is_empty() {
        if y + s(20) > clip_top && y < clip_bot {
            texts.push(TextDraw { text: if pt { format!("VEÍCULOS ({})", vhits.len()) } else { format!("VEHICLES ({})", vhits.len()) }, rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(20) }, rgb: CYAN, size: 4, align: DT_LEFT });
        }
        y += s(24);
        for (cls, model, display, hash, size) in vhits {
            if y + row_h > clip_top && y < clip_bot {
                let vis_y0 = y.max(clip_top);
                let vis_y1 = (y + row_h).min(clip_bot);
                let hov = hx >= cx && hx < cx + cw && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, clip_top, clip_bot, cx, y, cw, row_h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
                let ix = cx + s(8);
                let iy = y + s(6);
                let iw = s(48);
                let ih = row_h - s(12);
                icons::draw_vehicle_icon(px, bw, bh, clip_top, clip_bot, icons::vehicle_icon_for_class(cls, model), model, ix, iy, iw, ih, hov);
                let cls_lbl = menu::group_label_pub(cls);
                let row_txt = if display.eq_ignore_ascii_case(model) {
                    format!("{display}  ·  {cls_lbl}")
                } else {
                    format!("{display} ({model})  ·  {cls_lbl}")
                };
                texts.push(TextDraw { text: row_txt, rect: RECT { left: ix + iw + s(10), top: y, right: cx + cw - s(90), bottom: y + row_h }, rgb: TEXT_HI, size: 2, align: DT_LEFT });
                texts.push(TextDraw { text: if pt { "Spawnar" } else { "Spawn" }.into(), rect: RECT { left: cx + cw - s(84), top: y, right: cx + cw - s(10), bottom: y + row_h }, rgb: CYAN, size: 0, align: DT_RIGHT });
                hits.push(HitBox { x: cx, y: vis_y0, w: cw, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::SpawnVehicle { name: display.clone(), hash: *hash, size: *size }), tooltip: format!("{display} [{model}]"), overlay_layer: false });
            }
            y += step;
        }
        y += s(6);
    }

    // 2. Matching weapons (up to 16, bilingual PT-BR + EN)
    let whits: Vec<_> = weapons
        .iter()
        .filter(|(hash, en, pt_n, cat)| {
            crate::people::weapon_matches_query(
                *hash,
                en,
                pt_n,
                category_caption(*cat, false),
                category_caption(*cat, true),
                q,
            )
        })
        .take(16)
        .collect();
    if !whits.is_empty() {
        if y + s(20) > clip_top && y < clip_bot {
            texts.push(TextDraw { text: if pt { format!("ARMAS ({})", whits.len()) } else { format!("WEAPONS ({})", whits.len()) }, rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(20) }, rgb: MAGENTA, size: 4, align: DT_LEFT });
        }
        y += s(24);
        for (hash, en, pt_n, cat) in whits {
            if y + row_h > clip_top && y < clip_bot {
                let vis_y0 = y.max(clip_top);
                let vis_y1 = (y + row_h).min(clip_bot);
                let hov = hx >= cx && hx < cx + cw && hy >= vis_y0 && hy < vis_y1;
                fill_round_rect_clip(px, bw, bh, clip_top, clip_bot, cx, y, cw, row_h, s(8), if hov { BG_CARD_HOV } else { BG_CARD }, Some(if hov { MAGENTA } else { BORDER_SUBTLE }));
                let ix = cx + s(8);
                let iy = y + s(6);
                let iw = s(48);
                let ih = row_h - s(12);
                let text_x = if icons::draw_weapon_icon(px, bw, bh, clip_top, clip_bot, *hash, ix, iy, iw, ih) {
                    ix + iw + s(10)
                } else { ix + s(4) };
                let disp = if pt { pt_n } else { en };
                let alt_hint = crate::people::weapon_alt_hint(en, pt_n, pt);
                let label = if alt_hint.is_empty() {
                    format!("{disp}  ·  {}", category_caption(*cat, pt))
                } else {
                    format!("{disp}  ·  {alt_hint}  ·  {}", category_caption(*cat, pt))
                };
                texts.push(TextDraw { text: label, rect: RECT { left: text_x, top: y, right: cx + cw - s(90), bottom: y + row_h }, rgb: TEXT_HI, size: 2, align: DT_LEFT });
                texts.push(TextDraw { text: if pt { "Equipar" } else { "Equip" }.into(), rect: RECT { left: cx + cw - s(84), top: y, right: cx + cw - s(10), bottom: y + row_h }, rgb: CYAN, size: 0, align: DT_RIGHT });
                hits.push(HitBox { x: cx, y: vis_y0, w: cw, h: (vis_y1 - vis_y0).max(0), action: HitAction::Cmd(DashCmd::GiveWeapon { hash: *hash, name: disp.clone() }), tooltip: if pt { format!("{pt_n} ({en})") } else { format!("{en} ({pt_n})") }, overlay_layer: false });
            }
            y += step;
        }
        y += s(6);
    }

    // 3. Matching Trainer features
    let fhits = menu::search_action_ids(&ql);
    if !fhits.is_empty() {
        if y + s(20) > clip_top && y < clip_bot {
            texts.push(TextDraw { text: if pt { format!("FUNÇÕES ({})", fhits.len()) } else { format!("FEATURES ({})", fhits.len()) }, rect: RECT { left: cx, top: y, right: cx + cw, bottom: y + s(20) }, rgb: CORAL, size: 4, align: DT_LEFT });
        }
        y += s(24);
        for id in fhits.into_iter().take(24) {
            if y >= clip_top && y + row_h <= clip_bot {
                draw_feature_row(px, bw, bh, texts, hits, id, cx, y, cw, row_h, hx, hy, &s, id == 97);
            }
            y += step;
        }
    }

    *scroll_clip = Some((t_start, texts.len(), clip_top, clip_bot));
    (y + scroll - cy) + s(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn catalog_labels_ignore_blank_or_invalid_rows() {
        let names = parse_catalog_labels("# comment\nExample\tModelo A\nOther\t\nBad\tx\ty");
        assert_eq!(names.len(), 1);
        assert_eq!(names["example"], "Modelo A");
    }

    #[test]
    fn dropdown_blocks_clicks_through_padding() {
        let area = |action, overlay_layer| HitBox {
            x: 10, y: 10, w: 80, h: 60, action, overlay_layer, tooltip: String::new()
        };
        let hits = [area(HitAction::Close, false), area(HitAction::CategoryPanel(3), true)];
        assert!(matches!(find_hit(&hits, 11, 11).unwrap().action, HitAction::CategoryPanel(3)));
    }

    #[test]
    fn max_upgrades_requires_confirmation_and_supports_cancel_and_confirm() {
        let _guard = TEST_LOCK.lock().unwrap();
        // Render Vehicles tab once so hitboxes are populated
        {
            let mut s = STATE.lock().unwrap();
            s.tab = 2;
            s.sub_tab = 0;
            s.global_q.clear();
            s.confirm_action = None;
        }
        QUEUE.lock().unwrap().clear();
        let _ = render(1080).expect("render vehicles tab");

        // Find the Max out (action 33) button hitbox
        let hb = {
            let st = STATE.lock().unwrap();
            st.hits
                .iter()
                .find(|h| matches!(h.action, HitAction::Cmd(DashCmd::RunAction(33))))
                .cloned()
                .expect("Max out button hitbox should exist on Vehicles tab")
        };

        // Clicking it must NOT queue RunAction(33) immediately — it opens confirmation modal
        on_mouse_down(hb.x + 4, hb.y + 4, 0, 0, 0, 0);
        assert_eq!(STATE.lock().unwrap().confirm_action, Some(33));
        assert!(QUEUE.lock().unwrap().is_empty());

        // ESC dismisses modal without closing menu
        assert!(on_key_down(0x1B));
        assert_eq!(STATE.lock().unwrap().confirm_action, None);
        assert!(QUEUE.lock().unwrap().is_empty());

        // Clicking again -> rendering modal -> clicking ConfirmRun(33) queues RunAction(33)
        let _ = render(1080).unwrap();
        on_mouse_down(hb.x + 4, hb.y + 4, 0, 0, 0, 0);
        assert_eq!(STATE.lock().unwrap().confirm_action, Some(33));
        let _ = render(1080).unwrap();
        let ok_hb = {
            let st = STATE.lock().unwrap();
            st.hits
                .iter()
                .find(|h| matches!(h.action, HitAction::ConfirmRun(33)))
                .cloned()
                .expect("ConfirmRun(33) button should exist inside modal")
        };
        on_mouse_down(ok_hb.x + 4, ok_hb.y + 4, 0, 0, 0, 0);
        assert_eq!(STATE.lock().unwrap().confirm_action, None);
        assert!(matches!(QUEUE.lock().unwrap().pop_front(), Some(DashCmd::RunAction(33))));
    }

    #[test]
    fn renders_all_new_v130_tabs_and_subtabs_without_overlap() {
        let _guard = TEST_LOCK.lock().unwrap();
        let views = [
            (TAB_SANDBOX, 0usize),
            (TAB_SPEEDO, 0),
            (1, 0), // Weapons -> Arsenal (117)
            (1, 1), // Weapons -> Loadouts (6 slots)
            (1, 2), // Weapons -> Bullets & Options
            (2, 3), // Vehicles -> Saved 1:1
            (7, 1), // Teleport -> 1,414 Landmarks
            (3, 4), // Character -> 1,424 Animations
            (3, 5), // Character -> 17,690 Wardrobe
            (11, 3), // Menu -> Custom Keybinds
        ];
        for (t, st) in views {
            {
                let mut s = STATE.lock().unwrap();
                s.tab = t;
                s.sub_tab = st;
                s.scroll = 0;
                s.global_q.clear();
                s.confirm_action = None;
            }
            let (w, h, px) = render(1080).expect("render new v1.3.0 view");
            assert_eq!((w, h), (960, 650));
            assert_eq!(px.len(), (w * h) as usize);
            assert!(!STATE.lock().unwrap().hits.is_empty(), "hitboxes populated for tab={t} sub={st}");
        }
    }
}
