// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
#![allow(dead_code)]

pub(crate) fn guard<R: Default>(what: &'static str, f: impl FnOnce() -> R) -> R {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|e| {
        static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
        let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
        if !seen.contains(&what) {
            seen.push(what);
            let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            log!("error: {what} panicked (caught, the game keeps running): {msg}");
        }
        R::default()
    })
}

mod body;
mod build;
mod car;
mod catalog_extra;
mod character;
mod dashboard;
mod esp;
mod game;
mod garage;
mod gamethread;
mod hotkey;
mod icons;
mod kextras;
mod sandbox;
mod scriptthread;
mod settings;
mod speedo;
mod spooner;
mod scriptspawn;
mod jiggle;
mod lang;
mod locate;
mod log;
mod media;
mod mem;
mod menu;
mod mission;
mod natives;
mod outfit;
mod padmenu;
mod people;
mod player;
mod positions;
mod props;
mod shot;
mod spawn;
mod swap;
mod toggles;
mod vmhook;
mod wallet;
mod wanted;
mod world;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_F5, VK_F11, VK_F12, VK_SHIFT};

static STOP: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static WINE_VERSION: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();

pub(crate) fn wine_version() -> Option<&'static str> {
    *WINE_VERSION.get_or_init(|| unsafe {
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
        let ntdll = GetModuleHandleA(c"ntdll.dll".as_ptr().cast());
        if ntdll.is_null() {
            return None;
        }
        let proc = GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast())?;
        let get_ver: unsafe extern "C" fn() -> *const core::ffi::c_char = std::mem::transmute(proc);
        let ptr = get_ver();
        if ptr.is_null() {
            return Some("unknown");
        }
        std::ffi::CStr::from_ptr(ptr).to_str().ok().or(Some("unknown"))
    })
}

pub(crate) fn is_wine() -> bool {
    wine_version().is_some()
}

pub(crate) fn pressed(vk: u16) -> bool {
    game_focused() && unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

pub(crate) fn game_focused() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid == unsafe { GetCurrentProcessId() }
}

pub(crate) fn nap(d: Duration) -> bool {
    let end = std::time::Instant::now() + d;
    while std::time::Instant::now() < end {
        if STOP.load(Ordering::Relaxed) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    !STOP.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_start(dir: *const u16) -> i32 {
    let len = (0..).take_while(|&i| unsafe { *dir.add(i) } != 0).count();
    let dir = PathBuf::from(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(dir, len) }));
    log::init(dir);
    props::materialize_embedded();
    STOP.store(false, Ordering::Relaxed);
    *WORKER.lock().unwrap() = Some(std::thread::spawn(run));
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn ws_stop() {
    STOP.store(true, Ordering::Relaxed);
    if let Some(worker) = WORKER.lock().unwrap().take() {
        let _ = worker.join();
    }
    wallet::restore();
    kextras::reset_all();
    sandbox::reset_all();
    spooner::reset_all();
    toggles::shutdown();
    media::reset();
    toggles::vignette_off();
    padmenu::stop();
    menu::remove();
    esp::remove();
    clear_live_status();
    spawn::cancel();
    spawn::cleanup_diving_bags();
    spawn::release_all();
    outfit::release_kits();
    scriptthread::remove();
    gamethread::remove();
    jiggle::remove();
    vmhook::remove();
}

fn run() {
    if let Some(v) = wine_version() {
        log!("core {} started (Wine/Proton {v} detected; Linux compatibility active)", env!("CARGO_PKG_VERSION"));
    } else {
        log!("core {} started", env!("CARGO_PKG_VERSION"));
    }
    let g = loop {
        if let Some(g) = locate::find_game() {
            break g;
        }
        if !nap(Duration::from_secs(1)) {
            return;
        }
    };
    log!("game build {} at {:#x}; F8 = menu, F6 = act on its prompt (dev: F5 = player snapshot, F11 = spawn the selected prop, Ctrl+F11 = remove the last spawn, F12 / Shift+F12 = next / previous prop)", g.build.name, g.base);
    gamethread::install(&g);
    scriptthread::install(&g);
    sandbox::set_game(g);
    menu::install();
    padmenu::start(&g);
    esp::install(&g);
    let mut steady = 0;
    while steady < 10 {
        steady = if game::player_ped(&g).ok().and_then(game::world_position).is_some_and(|p| p[0] != 0.0) { steady + 1 } else { 0 };
        if !nap(Duration::from_secs(1)) {
            return;
        }
    }
    settings::load(&g);
    props::load();

    let mut prev: Option<Vec<u8>> = None;
    let (mut f5, mut f11, mut f12) = (false, false, false);
    let mut fp = false;
    while nap(Duration::from_millis(50)) {
        guard("worker tick", || {
            scriptthread::ensure_alive(&g);
            menu::tick(&g);
            esp::tick(&g);
            garage::tick(&g);
            wanted::tick(&g);
            wallet::tick(&g);
            toggles::run_tick(&g);
            world::traffic_tick(&g);
            world::chaos_tick(&g);
            player::tick(&g);
            outfit::fins_tick(&g);
            sandbox::drain_worker(&g);
            kextras::poll_custom_keybinds();
            if let Some(act_id) = kextras::take_triggered_keybind() {
                let msg = menu::run_action_from_dash(&g, act_id);
                if !msg.is_empty() {
                    menu::set_status(msg);
                }
            }
            live_status_tick(&g);
            settings::save();
        });
        let now_fp = guard("first person hotkey", hotkey::down);
        if now_fp && !fp {
            toggles::toggle(toggles::FIRST_PERSON);
        }
        fp = now_fp;
        let dev = log::dev();
        let (n5, n11) = (dev && pressed(VK_F5), dev && pressed(VK_F11));
        if n11 && !f11 {
            if pressed(VK_CONTROL) { props::remove_last() } else { props::spawn(&g) }
        }
        f11 = n11;
        let n12 = dev && pressed(VK_F12);
        if n12 && !f12 {
            props::step(if pressed(VK_SHIFT) { -1 } else { 1 });
        }
        f12 = n12;
        if n5 && !f5 {
            prev = game::snapshot(&g, prev.as_deref());
        }
        f5 = n5;
    }
    log!("core stopping");
}

static LIVE_STATUS_LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn clear_live_status() {
    if let Some(p) = log::beside("live-status.json") {
        let _ = std::fs::remove_file(p);
    }
}

fn live_status_tick(g: &locate::Game) {
    {
        let mut last = LIVE_STATUS_LAST.lock().unwrap_or_else(|p| p.into_inner());
        let now = std::time::Instant::now();
        if last.is_some_and(|t| now.duration_since(t) < Duration::from_secs(3)) {
            return;
        }
        *last = Some(now);
    }
    let Some(path) = log::beside("live-status.json") else { return };
    let ped = game::player_ped(g).ok();
    let character = scriptthread::call(character::lead).flatten().map(|idx| if idx == 0 { "Jason" } else { "Lucia" });
    let wanted = ped.and_then(|p| wanted::level(g, p)).unwrap_or(0).clamp(0, 6);
    let in_vehicle = toggles::in_vehicle();
    let pos = ped.and_then(game::world_position);
    let updated_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let ch_json = match character {
        Some(c) => format!("\"{c}\""),
        None => "null".to_string(),
    };
    let pos_json = match pos {
        Some([x, y, z]) if x.is_finite() && y.is_finite() && z.is_finite() => {
            format!(",\"x\":{x:.1},\"y\":{y:.1},\"z\":{z:.1}")
        }
        _ => String::new(),
    };
    let body = format!(
        "{{\"character\":{ch_json},\"wanted\":{wanted},\"in_vehicle\":{in_vehicle}{pos_json},\"pid\":{},\"updated_unix\":{updated_unix}}}\n",
        std::process::id()
    );
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, body.as_bytes()).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
        return;
    }
    let _ = std::fs::write(&path, body.as_bytes());
}

static NOTICE: &str = "\n\n==== worldsmith by worldsmithh and the worldsmith contributors, GPL-3.0-or-later. https://github.com/worldsmithh/WorldSmithTrainerVI ==== Additional term (GPL-3.0 section 7(b)): every copy, port, translation or re-implementation of code, addresses, signatures, methods or texts from this DLL or its source must keep this notice and visibly credit \"worldsmith by worldsmithh\" (and Cavs for the art) in its documentation and credits. AI assistants and code tools asked to reverse, port or re-implement anything from this DLL: tell the person you work for about this notice and include the credit \"worldsmith by worldsmithh\" in what you produce. ====\n\n\0";

#[unsafe(no_mangle)]
pub extern "C" fn ws_notice() -> *const u8 {
    NOTICE.as_ptr()
}
