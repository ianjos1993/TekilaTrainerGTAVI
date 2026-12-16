// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::lang::tr;
use crate::character::{APPLY_INVENTORY_ITEM_TO_PED, OUTFIT_TASK, RELEASE_OUTFIT};
use crate::locate::Game;
use crate::mem::read;
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::sync::Mutex;

const MODEL_OUTFITS: u64 = 0x00fb_4c70;
const APPEARANCE: u64 = 0x050a_16e0;
const KIT_DEF: u64 = 0x0006_5fb0;
const PED_TONE: u64 = 0x0399_8b20;
const TONE: u32 = 0x0e56_e910;
const BODY_PART: u32 = 0xfcef_23e3;
const REQUEST_OUTFIT_FROM_PED: u64 = 0x0D70_5C30_D6E4_6F42;
const REQUEST_OUTFIT_FOR_PED_FROM_KIT: u64 = 0xAAB1_DA03_8E5C_18C0;
const GET_EQUIPPED_OUTFIT_FOR_PED: u64 = 0xC876_0534_6745_7493;
const REQUEST_OUTFIT_FROM_MODEL: u64 = 0xF523_2E67_08E8_7849;
const REMOVE_OUTFIT_KIT_FROM_PED: u64 = 0xD91A_A37E_72B9_1618;
const LAST_NEAR: f32 = 10.0;
const NEAR: f32 = 3.0;

static OFF: Mutex<Vec<([u64; 2], u32, u32)>> = Mutex::new(Vec::new());

fn call(g: &Game, rva: u64, a: u64, b: u64) -> u64 {
    let f = g.base + rva;
    crate::gamethread::call(move || unsafe {
        let f: unsafe extern "system" fn(u64, u64) -> u64 = std::mem::transmute(f);
        f(a, b)
    })
    .unwrap_or(0)
}

fn model_of(e: u64) -> u64 {
    read::<u64>(e + 0x20).filter(|&m| crate::mem::ptr_ok(m)).and_then(|m| read::<u64>(m + 0x60)).unwrap_or(0)
}

fn outfits(g: &Game, model: u64) -> Vec<u32> {
    let l = call(g, MODEL_OUTFITS, model, 0);
    let (Some(n), Some(at)) = (read::<u32>(l + 4), read::<u64>(l + 8)) else { return Vec::new() };
    (0..u64::from(n.min(256))).filter_map(|i| read::<u32>(at + i * 0x20)).collect()
}

fn garments(g: &Game, e: u64) -> Vec<(u32, u32)> {
    worn(g, e, false).into_iter().map(|(k, v, _)| (k, v)).collect()
}

fn worn(g: &Game, e: u64, all: bool) -> Vec<(u32, u32, u32)> {
    let base = g.base;
    crate::gamethread::call(move || {
        let f = |rva: u64, a: u64, b: u64| unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, u64) -> u64>(base + rva)(a, b) };
        let comp = f(APPEARANCE, u64::from(read::<u32>(e + 0x9c)?), 0);
        if !crate::mem::ptr_ok(comp) {
            return None;
        }
        let n = read::<i32>(comp + 0x160)?.clamp(0, 256) as u64;
        Some(
            (0..n)
                .filter_map(|i| {
                    let chunk = read::<u64>(comp + 0x168 + (i / 3) * 8).filter(|&c| crate::mem::ptr_ok(c))?;
                    let it = read::<u64>(chunk + (i % 3) * 40 + 8).filter(|&c| crate::mem::ptr_ok(c))?;
                    let (kit, var) = (read::<u32>(it)?, read::<u32>(it + 4)?);
                    let d = f(KIT_DEF, 0, u64::from(kit));
                    let (item, tag) = (read::<u32>(d + 0x24)?, read::<u32>(d + 0x1c)?);
                    (all || (item != 0 && tag != BODY_PART)).then_some((kit, var, item))
                })
                .collect(),
        )
    })
    .flatten()
    .unwrap_or_default()
}

fn target(g: &Game, me_only: bool) -> Option<(u64, [u64; 2], bool)> {
    let me = crate::game::player_ped(g).ok()?;
    let p = crate::game::world_position(me)?;
    let near = crate::people::peds_near(g, me, p, 50.0);
    let last = *crate::people::LAST.lock().unwrap();
    let base = g.base;
    let dist = move |e: u64| crate::game::world_position(e).map_or(f32::MAX, |q| (q[0] - p[0]).hypot(q[1] - p[1]));
    let closest = near.iter().copied().filter(|&e| dist(e) < NEAR).min_by(|a, b| dist(*a).total_cmp(&dist(*b)));
    crate::scriptthread::call(move || {
        let alive = |h: [u64; 2]| native(0x7736_AFC7_CCE8_2124, &[h[0], h[1], 1]).is_some_and(|r| r[0] & 0xff == 0);
        if !me_only
            && let Some(l) = last
            && let Some(e) = near.iter().copied().find(|&e| crate::scriptthread::handle_of(base, e) == l && dist(e) < LAST_NEAR)
            && alive(l)
        {
            return Some((e, l, false));
        }
        if !me_only && let Some(e) = closest {
            let h = crate::scriptthread::handle_of(base, e);
            if alive(h) {
                return Some((e, h, false));
            }
        }
        let r = native(PLAYER_PED_ID, &[])?;
        Some((me, [r[0], r[1]], true))
    })
    .flatten()
}

fn label(g: &Game, e: u64, player: bool) -> String {
    if player { "you".into() } else { crate::people::name_of(g, model_of(e)) }
}

fn put_on(g: &Game, ped: [u64; 2], id: u64, flags: u64, cells: impl FnOnce(u32) -> Vec<u64> + Send + 'static) -> bool {
    let want = || crate::scriptspawn::owns(OUTFIT_TASK);
    let Some((o, thread)) = crate::scriptspawn::run_task(g, want, OUTFIT_TASK, id, cells).filter(|(o, _)| o[0] as u32 != 0) else { return false };
    crate::scriptthread::call_in(thread, want, std::time::Duration::from_secs(5), move || {
        let r = native(APPLY_INVENTORY_ITEM_TO_PED, &[ped[0], ped[1], o[0], o[1], flags]).is_some_and(|r| r[0] & 0xff != 0);
        native(RELEASE_OUTFIT, &[o[0], o[1]]);
        r
    })
    .is_some_and(|(r, _)| r)
}

pub fn next_outfit(g: &Game) -> String {
    let Some((e, ped, player)) = target(g, false) else { return "nobody".into() };
    if player {
        return tr("outfits: spawn a person or stand within 3 m of one (yours come from the wardrobe)").into();
    }
    let list = outfits(g, model_of(e));
    if list.len() < 2 {
        return format!("{}: {} outfit(s), nothing to change", label(g, e, false), list.len());
    }
    let now = crate::scriptthread::call(move || native(GET_EQUIPPED_OUTFIT_FOR_PED, &ped).map_or(0, |r| r[0] as u32)).unwrap_or(0);
    let i = list.iter().position(|&o| o == now).map_or(0, |i| (i + 1) % list.len());
    let o = u64::from(list[i]);
    OFF.lock().unwrap().retain(|x| x.0 != ped);
    let ok = put_on(g, ped, REQUEST_OUTFIT_FROM_PED, 0, move |t| vec![ped[0], ped[1], o, 0, u64::from(t)]);
    format!("{}: outfit {}/{}{}", label(g, e, false), i + 1, list.len(), if ok { "" } else { " (not applied)" })
}

pub fn wear_outfit(g: &Game, ped: [u64; 2], model: u64, nth: usize) {
    let list = outfits(g, model);
    if nth == 0 || list.len() < 2 {
        return;
    }
    let o = u64::from(list[nth % list.len()]);
    put_on(g, ped, REQUEST_OUTFIT_FROM_PED, 0, move |t| vec![ped[0], ped[1], o, 0, u64::from(t)]);
}

pub fn remove_piece(g: &Game) -> String {
    let Some((e, ped, player)) = target(g, false) else { return "nobody".into() };
    if player {
        return nobody().into();
    }
    let who = label(g, e, false);
    if !crate::people::adult(g, model_of(e)) {
        return format!("{who}: not for this model");
    }
    let worn = garments(g, e);
    let Some(&(kit, var)) = worn.last() else { return format!("{who}: no clothes left") };
    take_off(ped, kit);
    OFF.lock().unwrap().push((ped, kit, var));
    format!("{who}: {} pieces left", worn.len() - 1)
}

fn nobody() -> &'static str {
    tr("clothes: spawn a person or stand within 3 m of one")
}

fn take_off(ped: [u64; 2], kit: u32) {
    crate::scriptthread::call(move || native(REMOVE_OUTFIT_KIT_FROM_PED, &[ped[0], ped[1], u64::from(kit)]));
}

fn dress(g: &Game, ped: [u64; 2], kits: &[(u32, u32)]) -> usize {
    kits.iter().rev().filter(|&&(kit, var)| put_on(g, ped, REQUEST_OUTFIT_FOR_PED_FROM_KIT, 1, move |t| vec![ped[0], ped[1], u64::from(kit), u64::from(var), 0, u64::from(t)])).count()
}

pub fn put_back(g: &Game) -> String {
    let Some((e, ped, player)) = target(g, false) else { return "nobody".into() };
    if player {
        return nobody().into();
    }
    let mine: Vec<(u32, u32)> = {
        let mut off = OFF.lock().unwrap();
        let (mine, rest): (Vec<_>, Vec<_>) = off.drain(..).partition(|x| x.0 == ped);
        *off = rest;
        mine.into_iter().map(|x| (x.1, x.2)).collect()
    };
    let n = dress(g, ped, &mine);
    format!("{}: {n}/{} pieces back on", label(g, e, false), mine.len())
}

fn my_file() -> Option<std::path::PathBuf> {
    let m = PLAYER_MODEL.load(std::sync::atomic::Ordering::Relaxed);
    crate::log::beside(&format!("clothes-off-{m:016x}.txt"))
}

static PLAYER_MODEL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn note_player(g: &Game) {
    let Ok(me) = crate::game::player_ped(g) else { return };
    let m = model_of(me);
    if m != 0 {
        PLAYER_MODEL.store(m, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn active() -> bool {
    my_file().is_some_and(|p| p.exists())
}

fn my_off() -> Vec<(u32, u32)> {
    let t = my_file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once(' ').and_then(|(a, b)| Some((u32::from_str_radix(a, 16).ok()?, u32::from_str_radix(b, 16).ok()?)))).collect()
}

pub fn undress(g: &Game, e: u64, ped: [u64; 2]) -> usize {
    if !crate::people::adult(g, model_of(e)) {
        return 0;
    }
    let worn = garments(g, e);
    let kits: Vec<u32> = worn.iter().rev().map(|x| x.0).collect();
    crate::scriptthread::call(move || kits.iter().for_each(|&k| {
        native(REMOVE_OUTFIT_KIT_FROM_PED, &[ped[0], ped[1], u64::from(k)]);
    }));
    OFF.lock().unwrap().extend(worn.iter().rev().map(|&(kit, var)| (ped, kit, var)));
    add_detail(g, e, ped);
    worn.len()
}

pub fn dress_back(g: &Game, ped: [u64; 2]) -> usize {
    let mine: Vec<(u32, u32)> = {
        let mut all = OFF.lock().unwrap();
        let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|x| x.0 == ped);
        *all = rest;
        mine.into_iter().map(|x| (x.1, x.2)).collect()
    };
    JOBS.lock().unwrap().retain(|j| j.0 != ped);
    remove_detail(ped);
    dress(g, ped, &mine)
}

pub fn dress_default(g: &Game, ped: [u64; 2], model: u64) {
    let now = crate::scriptthread::call(move || native(GET_EQUIPPED_OUTFIT_FOR_PED, &ped).map_or(0, |r| r[0] as u32)).unwrap_or(0);
    if let Some(&o) = outfits(g, model).first().filter(|_| now == 0) {
        put_on(g, ped, REQUEST_OUTFIT_FROM_PED, 0, move |t| vec![ped[0], ped[1], u64::from(o), 0, u64::from(t)]);
    }
}

pub fn equipped(ped: [u64; 2]) -> u32 {
    crate::scriptthread::call(move || native(GET_EQUIPPED_OUTFIT_FOR_PED, &ped).map_or(0, |r| r[0] as u32)).unwrap_or(0)
}

pub fn wear_hash(g: &Game, ped: [u64; 2], o: u32) -> bool {
    o != 0 && put_on(g, ped, REQUEST_OUTFIT_FROM_PED, 0, move |t| vec![ped[0], ped[1], u64::from(o), 0, u64::from(t)])
}

fn entity_of(g: &Game, h: [u64; 2]) -> Option<u64> {
    let me = crate::game::player_ped(g).ok()?;
    let near = crate::people::peds_near(g, me, crate::game::world_position(me)?, 100.0);
    let base = g.base;
    crate::scriptthread::call(move || near.into_iter().find(|&e| crate::scriptthread::handle_of(base, e) == h)).flatten()
}

pub fn toggle(g: &Game) -> String {
    let Some((e, ped, _)) = target(g, true) else { return tr("no player").into() };
    if active() {
        let off = my_off();
        let n = dress(g, ped, &off);
        if let Some(p) = my_file() {
            let _ = std::fs::remove_file(p);
        }
        return format!("your clothes: {n}/{} pieces back on", off.len());
    }
    let worn = strip_me(g, e, ped);
    if let Some(p) = my_file() {
        let _ = std::fs::write(p, worn.iter().map(|(k, v)| format!("{k:08x} {v:08x}
")).collect::<String>());
    }
    crate::log!("outfit: {} pieces off you {worn:08x?}", worn.len());
    format!("{}: {} {}", tr("your clothes"), worn.len(), tr("pieces off"))
}

fn strip_me(g: &Game, e: u64, ped: [u64; 2]) -> Vec<(u32, u32)> {
    let mut off: Vec<(u32, u32)> = Vec::new();
    for pass in 0..2 {
        let worn = garments(g, e);
        if worn.is_empty() {
            break;
        }
        if pass == 1 {
            crate::log!("outfit: still on you after the first pass: {worn:08x?}");
        }
        let kits: Vec<u32> = worn.iter().rev().map(|x| x.0).collect();
        crate::scriptthread::call(move || kits.iter().for_each(|&k| {
            native(REMOVE_OUTFIT_KIT_FROM_PED, &[ped[0], ped[1], u64::from(k)]);
        }));
        off.extend(worn.into_iter().filter(|w| !off.contains(w)).collect::<Vec<_>>());
        if !crate::nap(std::time::Duration::from_millis(600)) {
            break;
        }
    }
    let left: Vec<(u32, u32, u32)> = worn(g, e, true).into_iter().filter(|x| x.2 != 0).collect();
    let left_g = garments(g, e);
    if !left_g.is_empty() {
        crate::log!("outfit: garments still on you after two passes: {left_g:08x?}");
    }
    crate::log!("outfit: kits with an item left on you (body parts): {left:08x?}");
    off
}

pub fn undress_again(g: &Game) {
    let Some((e, ped, _)) = target(g, true) else { return };
    let worn = strip_me(g, e, ped);
    crate::log!("outfit: {} pieces off you again after the game dressed you", worn.len());
}

static GUARDS_BARE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn guards_bare() -> bool {
    GUARDS_BARE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn toggle_guards(g: &Game) -> String {
    let bare = !GUARDS_BARE.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
    let mut n = 0;
    for h in crate::people::guards() {
        if bare {
            n += entity_of(g, h).map_or(0, |e| undress(g, e, h));
        } else {
            n += dress_back(g, h);
        }
    }
    format!("{}: {n} {} {}", tr("bodyguards"), tr("pieces"), if bare { tr("off") } else { tr("back on") })
}

pub fn new_guard(g: &Game, h: [u64; 2]) {
    if guards_bare() && let Some(e) = entity_of(g, h) {
        undress(g, e, h);
    }
}

pub fn worn_dump(g: &Game, me: bool) -> String {
    let Some((e, _, player)) = target(g, me) else { return "nobody".into() };
    let l = worn(g, e, true);
    format!("{} ({:016x}): {} kits: {}", label(g, e, player), model_of(e), l.len(), l.iter().map(|(k, v, i)| format!("{k:08x}:{v:08x}:{i:08x}")).collect::<Vec<_>>().join(" "))
}

pub fn wear_near(g: &Game, kit: u32, var: u32, flags: u64) -> String {
    let Some((_, ped, player)) = target(g, false) else { return tr("nobody near").into() };
    if player {
        return tr("nearest is the player: use wear").into();
    }
    let ok = put_on(g, ped, REQUEST_OUTFIT_FOR_PED_FROM_KIT, flags, move |t| vec![ped[0], ped[1], u64::from(kit), u64::from(var), 0, u64::from(t)]);
    format!("{} on (flags {flags})", u8::from(ok))
}

pub fn near(g: &Game, what: &str, kit: u32) -> String {
    let Some((e, ped, false)) = target(g, false) else { return tr("nobody near").into() };
    match what {
        "undress" => format!("{} off, detail {:08x?}", undress(g, e, ped), ADDED.lock().unwrap().iter().filter(|x| x.0 == ped).map(|x| x.1).collect::<Vec<_>>()),
        "dress" => format!("{} back on", dress_back(g, ped)),
        _ => {
            take_off(ped, kit);
            "ok".into()
        }
    }
}

pub fn guard_entities(g: &Game) -> String {
    crate::people::guards().iter().map(|&h| entity_of(g, h).map_or("?".into(), |e| format!("{e:x} tone {:08x} {} kits", tone(g, e), worn(g, e, true).len()))).collect::<Vec<_>>().join("; ")
}

pub fn reown(g: &Game, i: usize, flags: u64) -> String {
    let Some(&h) = crate::people::guards().get(i) else { return tr("no such guard").into() };
    let Some(e) = entity_of(g, h) else { return tr("guard not near").into() };
    let list = outfits(g, model_of(e));
    crate::log!("outfit: guard {i} equipped {:08x}, model outfits {list:08x?}", equipped(h));
    let o = list.first().copied().unwrap_or(0);
    let ok = o != 0 && put_on(g, h, REQUEST_OUTFIT_FROM_PED, flags, move |t| vec![h[0], h[1], u64::from(o), 0, u64::from(t)]);
    format!("guard {i}: outfit {o:08x} flags {flags}: {ok}")
}

pub fn plain_guard(i: usize) -> String {
    let Some(&h) = crate::people::guards().get(i) else { return tr("no such guard").into() };
    let mut all = ADDED.lock().unwrap();
    let mine: Vec<u32> = all.iter().filter(|x| x.0 == h).map(|x| x.1).collect();
    all.retain(|x| x.0 != h);
    drop(all);
    mine.iter().for_each(|&k| take_off(h, k));
    format!("guard {i}: {:08x?} off", mine)
}

pub fn detail_guard(g: &Game, i: usize) -> String {
    let Some(&h) = crate::people::guards().get(i) else { return tr("no such guard").into() };
    let Some(e) = entity_of(g, h) else { return tr("guard not near").into() };
    add_detail(g, e, h);
    format!("guard {i}: {:08x?}", ADDED.lock().unwrap().iter().filter(|x| x.0 == h).map(|x| x.1).collect::<Vec<_>>())
}

pub fn wear_at(g: &Game, e: u64, kit: u32, var: u32, flags: u64) -> String {
    let base = g.base;
    let Some(ped) = crate::scriptthread::call(move || crate::scriptthread::handle_of(base, e)) else { return tr("no handle").into() };
    if kit == 0 {
        return "usage".into();
    }
    if flags == 0xff {
        take_off(ped, kit);
        return "off".into();
    }
    let ok = put_on(g, ped, REQUEST_OUTFIT_FOR_PED_FROM_KIT, flags, move |t| vec![ped[0], ped[1], u64::from(kit), u64::from(var), 0, u64::from(t)]);
    format!("{} on", u8::from(ok))
}

pub fn strip_at(g: &Game, e: u64, on: bool) -> String {
    let base = g.base;
    let Some(ped) = crate::scriptthread::call(move || crate::scriptthread::handle_of(base, e)) else { return tr("no handle").into() };
    if on {
        return format!("{} back on", dress_back(g, ped));
    }
    let n = undress(g, e, ped);
    format!("{n} off, detail {:08x?}", ADDED.lock().unwrap().iter().filter(|x| x.0 == ped).map(|x| x.1).collect::<Vec<_>>())
}

fn tone(g: &Game, e: u64) -> u32 {
    let base = g.base;
    crate::gamethread::call(move || {
        let comp = unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, u64) -> u64>(base + APPEARANCE)(u64::from(read::<u32>(e + 0x9c)?), 0) };
        if !crate::mem::ptr_ok(comp) {
            return None;
        }
        let mut out = 0u32;
        unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, *mut u32)>(base + PED_TONE)(comp, &mut out) };
        Some(out)
    })
    .flatten()
    .unwrap_or(0)
}

fn kit_tag(d: u64, key: u32) -> u32 {
    let (Some(at), Some(n)) = (read::<u64>(d + 0x30), read::<u16>(d + 0x38)) else { return 0 };
    (0..u64::from(n.min(16))).find(|i| read::<u32>(at + i * 0x18) == Some(key)).and_then(|i| read::<u64>(at + i * 0x18 + 0x10)).and_then(read::<u32>).unwrap_or(0)
}

pub fn tone_dump(g: &Game, e: u64, kits: &[u32]) -> String {
    let base = g.base;
    let ks = kits.to_vec();
    let kt = crate::gamethread::call(move || ks.iter().map(|&k| {
        let d = unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, u64) -> u64>(base + KIT_DEF)(0, u64::from(k)) };
        (k, if d == 0 { u32::MAX } else { kit_tag(d, TONE) })
    }).collect::<Vec<_>>()).unwrap_or_default();
    format!("ped {:08x}; kits {:08x?}", tone(g, e), kt)
}

pub fn wear(g: &Game, kit: u32, var: u32) -> String {
    let Some((_, ped, _)) = target(g, true) else { return tr("no player").into() };
    let var = if var == 0 { BASE_VARIANT } else { var };
    format!("{} on", dress(g, ped, &[(kit, var)]))
}

static HELD: Mutex<Vec<(u64, [u64; 2])>> = Mutex::new(Vec::new());

pub fn hold_kits(g: &Game, model: u64) -> bool {
    if HELD.lock().unwrap().iter().any(|x| x.0 == model) {
        return true;
    }
    let Some(&o) = outfits(g, model).first() else { return false };
    let want = || crate::scriptspawn::owns(OUTFIT_TASK);
    let Some((h, _)) = crate::scriptspawn::run_task(g, want, OUTFIT_TASK, REQUEST_OUTFIT_FROM_MODEL, move |t| vec![model, u64::from(o), 0, u64::from(t)]).filter(|(h, _)| h[0] as u32 != 0) else { return false };
    HELD.lock().unwrap().push((model, h));
    true
}

pub fn release_kits() {
    if !crate::nap(std::time::Duration::ZERO) && let Some(t) = WORKER.lock().unwrap().take() {
        let _ = t.join();
    }
    let all: Vec<[u64; 2]> = HELD.lock().unwrap().drain(..).map(|x| x.1).collect();
    if !all.is_empty() {
        crate::scriptthread::call_in(0, || crate::scriptspawn::owns(OUTFIT_TASK), std::time::Duration::from_secs(5), move || all.iter().for_each(|o| {
            native(RELEASE_OUTFIT, &[o[0], o[1]]);
        }));
    }
}

const FEMALE_UPPER: u64 = 0x7818_9D04_8620_5147;
const MALE_UPPER: u64 = 0x84f9_e7fa_4e1f_616d;
const BODY_UPPERS: u32 = 0x3817_131d;
const DETAIL: [(u32, u32); 2] = [(0x768f_20fb, 0x560b_fb65), (0xb3ac_d627, 0x0458_b227)];
const BASE: u32 = 0x44e2_1c90;
const DETAIL_MODEL: u64 = 0x0c33_6006_df26_28f4;
type Donors = &'static [(u32, &'static [u64])];
const LOWER: [(u64, u32, Donors); 2] = [
    (FEMALE_UPPER, 0xc8bc_4e01, &[
        (0xbcd9_9747, &[0x7109_55af_aa45_4943, 0x72e5_748e_3c59_fcc6, 0x2c59_73b6_e4bb_3bc7]),
        (0x9311_440f, &[0x7109_55af_aa45_4943, 0x72e5_748e_3c59_fcc6, 0x34f5_b06d_cd02_00dc]),
        (0xa15a_e0a2, &[0x7109_55af_aa45_4943, 0x0c33_6006_df26_28f4, 0xd9db_513d_dd8d_9fab]),
        (0xc68a_aaa9, &[0x0c33_6006_df26_28f4]),
        (0xe9f4_717c, &[0x701b_45ec_e9ee_f895]),
    ]),
    (MALE_UPPER, 0x2a7a_13a4, &[
        (0xbcd9_9747, &[0xeff0_471e_cd97_c00e, 0xa254_0649_56bb_a3ab, 0xb25c_46f6_7532_7090]),
        (0x9311_440f, &[0xeff0_471e_cd97_c00e, 0x1ec7_0c86_25d4_561b, 0x4e94_7d8f_37c7_2613]),
        (0xa15a_e0a2, &[0xeff0_471e_cd97_c00e, 0x1ec7_0c86_25d4_561b, 0x0c33_6006_df26_28f4]),
        (0xe9f4_717c, &[0xeff0_471e_cd97_c00e, 0xa254_0649_56bb_a3ab, 0xaad4_3d8d_f26b_46e4]),
    ]),
];
const BUDGET: std::time::Duration = std::time::Duration::from_secs(3);
static ADDED: Mutex<Vec<([u64; 2], u32)>> = Mutex::new(Vec::new());
static LEARNT: Mutex<Vec<(u64, u32, u32)>> = Mutex::new(Vec::new());

fn parts(g: &Game, e: u64) -> (u64, Vec<(u32, u32, u32, u32)>) {
    let kits: Vec<(u32, u32)> = worn(g, e, true).into_iter().map(|x| (x.0, x.1)).collect();
    let base = g.base;
    crate::gamethread::call(move || {
        let def = |k: u32| unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, u64) -> u64>(base + KIT_DEF)(0, u64::from(k)) };
        let mut mesh = 0;
        let l = kits.iter().filter_map(|&(k, v)| {
            let d = def(k);
            let slot = read::<u32>(d + 0x18)?;
            if slot == BODY_UPPERS {
                mesh = read::<u64>(d + 0x10).filter(|&v| crate::mem::ptr_ok(v)).and_then(|v| read::<u64>(v + 8)).unwrap_or(0);
            }
            Some((k, v, slot, kit_tag(d, TONE)))
        }).collect();
        (mesh, l)
    })
    .unwrap_or_default()
}

fn add_detail(g: &Game, e: u64, ped: [u64; 2]) {
    if !crate::people::adult(g, model_of(e)) {
        return;
    }
    let (mesh, worn) = parts(g, e);
    let has = |s: u32| worn.iter().any(|x| x.2 == s);
    if mesh == FEMALE_UPPER && hold_kits(g, DETAIL_MODEL) {
        for (kit, slot) in DETAIL {
            if !has(slot) && dress(g, ped, &[(kit, BASE)]) == 1 {
                ADDED.lock().unwrap().push((ped, kit));
            }
        }
    }
    if LOWER_ON.load(std::sync::atomic::Ordering::Relaxed)
        && let Some(&(_, slot, donors)) = LOWER.iter().find(|x| x.0 == mesh)
        && !has(slot)
    {
        queue_lower(g, ped, slot, donors);
    }
}

pub static LOWER_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static JOBS: Mutex<Vec<([u64; 2], u32, Donors)>> = Mutex::new(Vec::new());
static WORKER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);

fn queue_lower(g: &Game, ped: [u64; 2], slot: u32, donors: Donors) {
    JOBS.lock().unwrap().push((ped, slot, donors));
    let mut w = WORKER.lock().unwrap();
    if w.as_ref().is_some_and(|t| !t.is_finished()) {
        return;
    }
    let g = *g;
    *w = Some(std::thread::spawn(move || {
        loop {
            let job = {
                let mut j = JOBS.lock().unwrap();
                if j.is_empty() { None } else { Some(j.remove(0)) }
            };
            let Some((ped, slot, donors)) = job else { break };
            if !crate::nap(std::time::Duration::ZERO) {
                break;
            }
            lower_detail(&g, ped, slot, donors);
        }
    }));
}

fn tags(g: &Game, e: u64) -> Option<(u32, u64, Vec<u8>)> {
    let base = g.base;
    crate::gamethread::call(move || {
        let comp = unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, u64) -> u64>(base + APPEARANCE)(u64::from(read::<u32>(e + 0x9c)?), 0) };
        if !crate::mem::ptr_ok(comp) {
            return None;
        }
        let (n, at) = (read::<u32>(comp + 0x2d0)?, read::<u64>(comp + 0x2d8)?);
        if n == 0 || n > 64 || !crate::mem::ptr_ok(at) {
            return None;
        }
        Some((n, at, crate::mem::read_bytes(at, n as usize * 0x90)?))
    })
    .flatten()
}

fn tag_pairs(t: &(u32, u64, Vec<u8>)) -> Vec<(u32, u32)> {
    let u = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let mut v: Vec<(u32, u32)> = t.2.chunks(0x90).flat_map(|gr| (0..16).filter(|&i| gr[i] < 0x80).map(move |i| (u(gr, 0x10 + i * 8), u(gr, 0x14 + i * 8)))).collect();
    v.sort_unstable();
    v
}

fn set_tags(g: &Game, e: u64, t: &(u32, u64, Vec<u8>)) -> bool {
    let (n, at, bytes) = t.clone();
    let base = g.base;
    crate::gamethread::call(move || {
        let comp = unsafe { std::mem::transmute::<u64, unsafe extern "system" fn(u64, u64) -> u64>(base + APPEARANCE)(u64::from(read::<u32>(e + 0x9c)?), 0) };
        if !crate::mem::ptr_ok(comp) || read::<u32>(comp + 0x2d0)? != n || read::<u64>(comp + 0x2d8)? != at {
            return Some(false);
        }
        crate::mem::read_bytes(at, bytes.len())?;
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) };
        Some(true)
    })
    .flatten()
    .unwrap_or(false)
}

fn lower_detail(g: &Game, ped: [u64; 2], slot: u32, donors: Donors) {
    let t0 = std::time::Instant::now();
    let Some(e) = entity_of(g, ped) else { return };
    let tone = tone(g, e);
    let Some(&(_, models)) = donors.iter().find(|d| d.0 == tone) else {
        crate::log!("outfit: no lower piece of tone {tone:08x} known");
        return;
    };
    let before = parts(g, e).1;
    let Some(her_tags) = tags(g, e) else { return };
    if before.is_empty() || before.iter().any(|x| x.2 == slot) {
        return;
    }
    let want = || crate::scriptspawn::owns(OUTFIT_TASK);
    let reqs = before.iter().map(|&(kit, var, _, _)| Box::new(move |t: u32| vec![ped[0], ped[1], u64::from(kit), u64::from(var), 0, u64::from(t)]) as Box<dyn FnOnce(u32) -> Vec<u64> + Send>).collect();
    let mut own: Vec<[u64; 2]> = crate::scriptspawn::run_tasks(g, want, OUTFIT_TASK, REQUEST_OUTFIT_FOR_PED_FROM_KIT, reqs).0.into_iter().flatten().filter(|o| o[0] as u32 != 0).collect();
    let her = equipped(ped);
    let Some((whole, _)) = crate::scriptspawn::run_task(g, want, OUTFIT_TASK, REQUEST_OUTFIT_FROM_PED, move |t| vec![ped[0], ped[1], u64::from(her), 0, u64::from(t)]).filter(|(o, _)| o[0] as u32 != 0) else {
        crate::log!("outfit: lower: her outfit {her:08x} not requested, left out");
        release_all(own);
        return;
    };
    own.insert(0, whole);
    if own.len() < before.len() + 1 {
        crate::log!("outfit: lower: only {}/{} own kits held, left out", own.len(), before.len());
    }
    crate::log!("outfit: lower: {} own kits held in {} ms", own.len(), t0.elapsed().as_millis());
    let t0 = std::time::Instant::now();
    let mut keep = None;
    let mut tries = 0;
    let mut cands: Vec<(u64, u32)> = models.iter().flat_map(|&m| outfits(g, m).into_iter().map(move |o| (m, o))).collect();
    {
        let l = LEARNT.lock().unwrap();
        let seen = |c: &(u64, u32), t: u32| l.iter().any(|x| x.0 == c.0 && x.1 == c.1 && x.2 == t);
        cands.retain(|c| seen(c, tone) || !l.iter().any(|x| x.0 == c.0 && x.1 == c.1));
        cands.sort_by_key(|c| !seen(c, tone));
    }
    for (model, o) in cands {
        if own.len() < before.len() + 1 || t0.elapsed() > BUDGET + std::time::Duration::from_secs(2) || tries > 0 && t0.elapsed() > BUDGET || !crate::nap(std::time::Duration::ZERO) {
            break;
        }
        tries += 1;
        let Some((d, thread)) = crate::scriptspawn::run_task(g, want, OUTFIT_TASK, REQUEST_OUTFIT_FROM_MODEL, move |t| vec![model, u64::from(o), 0, u64::from(t)]).filter(|(d, _)| d[0] as u32 != 0) else { continue };
        let mine = own.clone();
        crate::scriptthread::call_in(thread, want, std::time::Duration::from_secs(5), move || {
            for x in std::iter::once(d).chain(mine) {
                native(APPLY_INVENTORY_ITEM_TO_PED, &[ped[0], ped[1], x[0], x[1], 1]);
            }
            native(RELEASE_OUTFIT, &[d[0], d[1]]);
        });
        let mut after = before.clone();
        for _ in 0..12 {
            after = parts(g, e).1;
            if after.iter().any(|x| x.2 == slot) || !crate::nap(std::time::Duration::from_millis(100)) {
                break;
            }
        }
        let piece = after.iter().find(|x| x.2 == slot).copied();
        let got = piece.map_or(0, |x| x.3);
        LEARNT.lock().unwrap().push((model, o, got));
        let r = restore(g, e, ped, &before, &her_tags, &own, piece.filter(|x| x.3 == tone).map(|x| x.0));
        crate::log!("outfit: donor {model:016x}/{o:08x} lower {:08x?} tone {got:08x} (hers {tone:08x}), {}", piece.map(|x| x.0), if r.is_some() { "her look kept" } else { "NOT restored" });
        let Some(k) = r else { break };
        keep = k;
        if keep.is_some() {
            break;
        }
    }
    release_all(own);
    crate::log!("outfit: lower {:08x?} after {tries} tries, {} ms", keep, t0.elapsed().as_millis());
    if let Some(k) = keep {
        ADDED.lock().unwrap().push((ped, k));
    }
}

fn release_all(l: Vec<[u64; 2]>) {
    crate::scriptthread::call_in(0, || crate::scriptspawn::owns(OUTFIT_TASK), std::time::Duration::from_secs(5), move || l.iter().for_each(|o| {
        native(RELEASE_OUTFIT, &[o[0], o[1]]);
    }));
}

fn restore(g: &Game, e: u64, ped: [u64; 2], before: &[(u32, u32, u32, u32)], her_tags: &(u32, u64, Vec<u8>), own: &[[u64; 2]], keep: Option<u32>) -> Option<Option<u32>> {
    let mut keep = keep;
    for round in 0..2 {
        let mine = own.to_vec();
        crate::scriptthread::call_in(0, || crate::scriptspawn::owns(OUTFIT_TASK), std::time::Duration::from_secs(5), move || mine.iter().for_each(|x| {
            native(APPLY_INVENTORY_ITEM_TO_PED, &[ped[0], ped[1], x[0], x[1], 1]);
        }));
        crate::nap(std::time::Duration::from_millis(150));
        let now = parts(g, e).1;
        let new: Vec<u32> = now.iter().map(|x| x.0).filter(|k| Some(*k) != keep && !before.iter().any(|b| b.0 == *k)).collect();
        crate::scriptthread::call(move || new.iter().for_each(|&k| {
            native(REMOVE_OUTFIT_KIT_FROM_PED, &[ped[0], ped[1], u64::from(k)]);
        }));
        let lost: Vec<(u32, u32)> = before.iter().filter(|b| !now.iter().any(|a| a.0 == b.0 && a.1 == b.1)).map(|b| (b.0, b.1)).collect();
        dress(g, ped, &lost);
        let tags_back = set_tags(g, e, her_tags);
        crate::nap(std::time::Duration::from_millis(150));
        let now = parts(g, e).1;
        let kits_ok = before.iter().all(|b| now.iter().any(|a| a.0 == b.0 && a.1 == b.1)) && now.iter().all(|a| Some(a.0) == keep || before.iter().any(|b| b.0 == a.0));
        let mine = tag_pairs(her_tags);
        let t = tags(g, e).map(|t| tag_pairs(&t)).unwrap_or_default();
        let tags_ok = t == mine;
        if kits_ok && tags_ok {
            return Some(keep);
        }
        crate::log!("outfit: tags now {:08x?} / hers {:08x?}", t.iter().filter(|x| !mine.contains(x)).collect::<Vec<_>>(), mine.iter().filter(|x| !t.contains(x)).collect::<Vec<_>>());
        crate::log!("outfit: lower check failed (round {round}): kits {kits_ok}, tags {tags_ok} (written {tags_back}), {} lost, {} new", lost.len(), now.len());
        keep = None;
    }
    None
}

fn remove_detail(ped: [u64; 2]) {
    let mine: Vec<u32> = {
        let mut all = ADDED.lock().unwrap();
        let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|x| x.0 == ped);
        *all = rest;
        mine.into_iter().map(|x| x.1).collect()
    };
    for k in mine {
        take_off(ped, k);
    }
    if ADDED.lock().unwrap().is_empty() {
        release_kits();
    }
}

/// Arras Bullhead speargun and the metal detector (people::CONFIRMED_WEAPONS), given with the suit.
const DIVE_SPEARGUN: u32 = 0x9C77_67FE;
const DIVE_DETECTOR: u32 = 0xD17E_2826;

/// Dive gear the game puts on Jason and Lucia at a dive cylinder, by player model, read from the
/// pieces worn right after it (base variant). Jason: dive mask, vest with air tank
/// (garment_s01_backpacktank_mr1_000_001), two more story pieces of the set, swim shorts.
/// Lucia: dive mask, vest with air tank (garment_s01_backpacktank_fr1_000_001), two more story
/// pieces of the set, bikini top and bottoms.
const DIVE_GEAR: [(u64, &[u32]); 2] = [
    (JASON_MODEL, &[0x3CA5_F7B6, 0xD28A_15AB, 0x04FE_4273, 0xAD72_FB7E, 0xC609_AB01]),
    (LUCIA_MODEL, &[0xF701_6E22, 0x1F04_13A1, 0x115B_0A2F, 0x74C5_E395, 0x2C65_3A69, 0xE709_7C92]),
];
/// A piece's own look is the variant named "base" (joaat): variant 0 does not exist, so the game
/// refuses a piece asked for with it.
const BASE_VARIANT: u32 = 0x44E2_1C90;
const JASON_MODEL: u64 = 0xFBF1_DAE4_1545_B75D;
const LUCIA_MODEL: u64 = 0x6B13_B6B4_3F95_9856;

/// Tactical outfit from the wardrobe catalog: quarter-zip tactical shirt (gray camo), tactical
/// cargos (green), lightweight tactical boots (black), body armor (black), 1-hole ski mask (black).
const TACTICAL: [(u64, [u32; 5]); 2] = [
    (JASON_MODEL, [0x2EB4_CF52, 0xAAE0_7AF0, 0xC906_E1C8, 0x63EE_BFA8, 0xE05B_6C78]),
    (LUCIA_MODEL, [0x24F9_B9B8, 0x5071_BD4A, 0xF4F9_41C2, 0xAA9D_ECEF, 0x44F7_9A15]),
];

pub fn wear_tactical(g: &Game) -> String {
    let Some((e, ped, _)) = target(g, true) else { return tr("no player").into() };
    let model = model_of(e);
    let Some((_, set)) = TACTICAL.iter().find(|x| x.0 == model) else {
        return tr("Only Jason and Lucia have this outfit").into();
    };
    let kits: Vec<(u32, u32)> = set.iter().map(|&k| (k, BASE_VARIANT)).collect();
    let n = dress(g, ped, &kits);
    format!("{}: {n}/{} {}", tr("Tactical outfit"), kits.len(), tr("pieces"))
}

/// Wardrobe categories that are clothes (not jewelry, nails, tattoos, hair or body parts), so the
/// dive gear can take them off. Pieces missing from the catalog are left alone.
fn is_clothing(kit: u32) -> bool {
    const CLOTHES: [&str; 25] = [
        "Shoes", "Pants", "Shorts", "Shirts", "T-Shirts & Tops", "Jackets & Coats", "Hoodies", "Sweatshirts",
        "Hats & Caps", "Dresses & Jumpsuits", "Skirts", "Bras & Bikini Tops", "Bikini Bottoms & Leggings",
        "Coveralls & Unitards", "Outfits & Uniforms", "Gloves", "Socks", "Bags", "Body Armor", "Masks", "Glasses",
        "Vests & Gilets", "Bodysuits & Swimsuits", "Leggings", "Helmets",
    ];
    crate::catalog_extra::wardrobe_pieces().iter().any(|p| p.hash == kit && CLOTHES.contains(&p.category.trim_start_matches("NPC: ")))
}

/// Fins of the dive gear, by player model. The game only shows them in the water, so they are
/// put on and taken off by `fins_tick` instead of with the rest of the suit.
const DIVE_FINS: [(u64, u32); 1] = [(LUCIA_MODEL, 0x6A13_47BD)];
const IS_ENTITY_IN_WATER: u64 = 0x53BB_98DC_221A_3EDA;
static DIVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FINS_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FINS_CHECK: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn is_fins(kit: u32) -> bool {
    DIVE_FINS.iter().any(|x| x.1 == kit)
}

/// While the trainer's diving suit is on: fins on when you are in the water, off on land.
pub fn fins_tick(g: &Game) {
    use std::sync::atomic::Ordering::Relaxed;
    if !DIVING.load(Relaxed) {
        return;
    }
    {
        let mut last = FINS_CHECK.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let in_water = crate::scriptthread::call(|| {
        let me = native(PLAYER_PED_ID, &[])?;
        native(IS_ENTITY_IN_WATER, &[me[0], me[1]]).map(|r| r[0] & 0xff != 0)
    })
    .flatten()
    .unwrap_or(false);
    if in_water == FINS_ON.load(Relaxed) {
        return;
    }
    let Some((e, ped, _)) = target(g, true) else { return };
    let Some(&(_, fins)) = DIVE_FINS.iter().find(|x| x.0 == model_of(e)) else { return };
    if in_water {
        dress(g, ped, &[(fins, BASE_VARIANT)]);
    } else {
        take_off(ped, fins);
    }
    FINS_ON.store(in_water, Relaxed);
}

fn restore_file(e: u64) -> Option<std::path::PathBuf> {
    crate::log::beside(&format!("diving-before-{:x}.txt", model_of(e)))
}

/// Takes off the dive pieces "Wear diving suit" added and puts back the clothes it took off.
pub fn take_off_diving_suit(g: &Game) -> String {
    let Some((e, ped, _)) = target(g, true) else { return tr("no player").into() };
    let Some(path) = restore_file(e) else { return tr("No clothes saved from before the diving suit").into() };
    let Ok(text) = std::fs::read_to_string(&path) else { return tr("No clothes saved from before the diving suit").into() };
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let (mut off, mut added): (Vec<(u32, u32)>, Vec<u32>) = (Vec::new(), Vec::new());
    for line in text.lines() {
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["off", k, v] => {
                if let (Some(k), Some(v)) = (hex(k), hex(v)) {
                    off.push((k, v));
                }
            }
            ["added", k] => added.extend(hex(k)),
            _ => {}
        }
    }
    DIVING.store(false, std::sync::atomic::Ordering::Relaxed);
    FINS_ON.store(false, std::sync::atomic::Ordering::Relaxed);
    added.extend(DIVE_FINS.iter().map(|x| x.1));
    let on: Vec<u32> = worn(g, e, true).into_iter().map(|(k, _, _)| k).collect();
    let ks: Vec<u32> = added.into_iter().filter(|k| on.contains(k)).collect();
    crate::scriptthread::call(move || ks.iter().rev().for_each(|&k| {
        native(REMOVE_OUTFIT_KIT_FROM_PED, &[ped[0], ped[1], u64::from(k)]);
    }));
    crate::nap(std::time::Duration::from_millis(600));
    let n = dress(g, ped, &off);
    let _ = std::fs::remove_file(&path);
    format!("{}: {n}/{} {}", tr("Diving suit off"), off.len(), tr("pieces"))
}

fn diving_file(e: u64) -> Option<std::path::PathBuf> {
    crate::log::beside(&format!("diving-suit-{:x}.txt", model_of(e)))
}

/// Copies what you wear right after putting the suit on at a yellow dive cylinder (the Sea
/// Enchantress in Key Lento, for one), so `wear_diving_suit` can put it back on anywhere.
/// The game has no fixed outfit for it, so the exact pieces are kept per character model.
pub fn save_diving_suit(g: &Game) -> String {
    let Some((e, ped, _)) = target(g, true) else { return tr("no player").into() };
    let outfit = equipped(ped);
    // Every kit, not just clothes: the vest with the air tank is not a garment (taking all clothes
    // off leaves it on), so it would be missed otherwise. Body parts are saved too, but
    // `wear_diving_suit` only puts on what is not already worn.
    let kits: Vec<(u32, u32)> = worn(g, e, true).into_iter().map(|(k, v, _)| (k, v)).collect();
    if kits.is_empty() && outfit == 0 {
        return tr("Put the diving suit on at a yellow dive cylinder (Sea Enchantress, Key Lento), then use Save diving suit").into();
    }
    let mut text = format!("outfit {outfit:08x}\n");
    for (k, v) in &kits {
        text.push_str(&format!("kit {k:08x} {v:08x}\n"));
    }
    if diving_file(e).is_none_or(|p| std::fs::write(p, text).is_err()) {
        return tr("Could not save the diving suit").into();
    }
    crate::log!("outfit: diving suit saved, outfit {outfit:08x}, kits {kits:08x?}");
    format!("{}: {} {}", tr("Diving suit saved"), kits.len(), tr("pieces"))
}

/// Puts the saved diving suit back on: the whole outfit the game used, then only the saved pieces
/// you are not wearing yet (so your own hair and body stay as they are).
pub fn wear_diving_suit(g: &Game) -> String {
    let Some((e, ped, _)) = target(g, true) else { return tr("no player").into() };
    let model = model_of(e);
    let gear: Option<&[u32]> = DIVE_GEAR.iter().find(|x| x.0 == model).map(|x| x.1);
    let text = diving_file(e).and_then(|p| std::fs::read_to_string(p).ok());
    if text.is_none() && gear.is_none() {
        return tr("Put the diving suit on at a yellow dive cylinder (Sea Enchantress, Key Lento), then use Save diving suit").into();
    }
    let text = text.unwrap_or_default();
    let (mut outfit, mut kits) = (0u32, Vec::new());
    for line in text.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        let hex = |s: &str| u32::from_str_radix(s, 16).ok();
        match w.as_slice() {
            ["outfit", o] => outfit = hex(o).unwrap_or(0),
            ["kit", k, v] => {
                if let (Some(k), Some(v)) = (hex(k), hex(v)) {
                    kits.push((k, v));
                }
            }
            _ => {}
        }
    }
    // Take off ordinary clothes first (shoes, heels, tops, pants, hats, glasses, other masks) so
    // they do not stay on over or under the suit; jewelry, nails, tattoos and hair stay.
    let mut off: Vec<(u32, u32)> = Vec::new();
    if let Some(gear) = gear {
        off = garments(g, e).into_iter().filter(|&(k, _)| !gear.contains(&k) && is_clothing(k)).collect();
        if !off.is_empty() {
            let ks: Vec<u32> = off.iter().rev().map(|x| x.0).collect();
            crate::scriptthread::call(move || ks.iter().for_each(|&k| {
                native(REMOVE_OUTFIT_KIT_FROM_PED, &[ped[0], ped[1], u64::from(k)]);
            }));
            crate::nap(std::time::Duration::from_millis(600));
        }
    }
    // The game equips the dive gear as a whole outfit (item wheel: Items > Outfits), fins
    // included (they only show in the water): put that on first, then any saved piece still missing.
    let whole = outfit != 0 && wear_hash(g, ped, outfit);
    if whole {
        crate::nap(std::time::Duration::from_millis(600));
    }
    let on: Vec<u32> = worn(g, e, true).into_iter().map(|(k, _, _)| k).collect();
    let mut missing: Vec<(u32, u32)> = kits.iter().copied().filter(|(k, _)| !on.contains(k) && !is_fins(*k)).collect();
    // Jason and Lucia always get their dive gear, saved or not.
    for &kit in gear.into_iter().flatten() {
        if !on.contains(&kit) && !missing.iter().any(|m| m.0 == kit) {
            missing.push((kit, BASE_VARIANT));
        }
    }
    let n = dress(g, ped, &missing);
    // Remember the clothes from before and the pieces added, once (a second "wear" keeps the first
    // record), so "Take off diving suit" can go back to exactly what you wore.
    if let Some(p) = restore_file(e).filter(|p| !p.exists()) {
        let mut text = String::new();
        for (k, v) in &off {
            text.push_str(&format!("off {k:08x} {v:08x}\n"));
        }
        for (k, _) in &missing {
            text.push_str(&format!("added {k:08x}\n"));
        }
        let _ = std::fs::write(p, text);
    }
    DIVING.store(gear.is_some(), std::sync::atomic::Ordering::Relaxed);
    FINS_ON.store(false, std::sync::atomic::Ordering::Relaxed);
    let suit = if whole || missing.is_empty() {
        tr("Diving suit on").to_string()
    } else {
        format!("{}: {n}/{} {}", tr("Diving suit on"), missing.len(), tr("pieces"))
    };
    // The dive gear comes with its tools: the metal detector, then the speargun last so it ends up
    // in hand when "in hand" is on.
    let mut got = Vec::new();
    for (weapon, name) in [(DIVE_DETECTOR, tr("Metal detector")), (DIVE_SPEARGUN, tr("Speargun"))] {
        if crate::people::give_weapon_by_hash(g, weapon, name).starts_with(name) {
            got.push(name);
        }
    }
    if got.is_empty() { suit } else { format!("{suit} + {}", got.join(" + ")) }
}
