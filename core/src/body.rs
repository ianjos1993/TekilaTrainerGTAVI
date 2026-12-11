// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use crate::scriptthread::{self as st, native};
use std::sync::Mutex;

const LEADS: [(u32, u32, u32); 2] = [
    (0x2FE5_AF54, 0xD058_819F, 0xB363_4B85),
    (0x257E_5BAC, 0x072B_3FF4, 0x2535_0E5C),
];
const GET_CURRENT_PLAYER_ID: u64 = 0x726F_FB79_50D1_EB82;
const BY_LEVELS: u64 = 0x2F98_9D70_04B0_7C3F;
const BY_TYPE: u64 = 0x27BF_C989_DE9F_7B5B;
const GET_STAT: u64 = 0x5BEA_2E0B_9957_1F5A;
const PLAYER_PED_ID: u64 = st::PLAYER_PED_ID;
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const IS_COLLISION_MARKED_OUTSIDE: u64 = 0xAE81_DA4D_0D6E_C694;
const START_PLAYER_TELEPORT_SWITCH: u64 = 0x0D8A_D851_9808_6247;
const SWITCH_STATE: u64 = 0xCED1_E239_92A1_AA21;
const IS_PLAYER_SWITCH_IN_PROGRESS: u64 = 0xAD68_86E2_12DF_34E0;
const STOP_PLAYER_SWITCH: u64 = 0xF965_36DD_12A0_B022;
const NO_HEADING: u32 = 0x40E9_0FDB;
const REDRESS: u32 = 6;
pub const TYPES: usize = 17;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    pub kind: u32,
    pub weight: u32,
    pub muscle: u32,
}

struct State {
    want: Option<(u32, Shape)>,
    shape_dirty: bool,
    training_ch: u32,
    training: [Option<u32>; 3],
    training_dirty: [bool; 3],
    orig: Vec<(u32, Shape)>,
    grid: Vec<(u32, Vec<(u32, u32, u32)>)>,
}
static S: Mutex<State> = Mutex::new(State {
    want: None,
    shape_dirty: false,
    training_ch: 0,
    training: [None; 3],
    training_dirty: [false; 3],
    orig: Vec::new(),
    grid: Vec::new(),
});

fn lead() -> Option<(u32, u32, u32)> {
    let id = st::cmd(GET_CURRENT_PLAYER_ID, &[])?[0] as u32;
    LEADS.iter().copied().find(|l| l.0 == id)
}

fn state(obj: u64, ch: u32, tag: u32) -> Option<(u64, u64, u64)> {
    if read::<u32>(obj + 0xc)? != ch || read::<u32>(obj + 0x14)? != tag {
        return None;
    }
    let s = read::<u64>(obj + 0x50).filter(|&p| crate::mem::ptr_ok(p))?;
    let list = read::<u64>(s + 0x70).filter(|&p| crate::mem::ptr_ok(p))?;
    let arr = read::<u64>(list + 8).filter(|&p| crate::mem::ptr_ok(p))?;
    let (cap, n) = (read::<u32>(arr + 8)?, read::<u32>(list + 0x10)?);
    let sh = shape_at(s)?;
    (read::<u32>(s + 8)? == ch && (1..=64).contains(&cap) && n <= cap && sh.kind < TYPES as u32 && sh.weight < 16 && sh.muscle < 16).then_some((s, list, arr))
}

fn shape_at(s: u64) -> Option<Shape> {
    Some(Shape { kind: read(s + 0xc)?, weight: read(s + 0x10)?, muscle: read(s + 0x1c)? })
}

fn objects(ch: u32, tag: u32) -> Vec<u64> {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery};
    let t = std::time::Instant::now();
    let (mut out, mut at, mut seen) = (Vec::new(), 0x1_0000u64, 0u64);
    while at < 0x7fff_0000_0000 {
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { VirtualQuery(at as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            break;
        }
        let (base, size) = (m.BaseAddress as u64, m.RegionSize as u64);
        if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE && m.Protect == PAGE_READWRITE && size <= 64 << 20 {
            if let Some(b) = crate::mem::read_bytes(base, size as usize) {
                seen += size;
                let u = |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
                for k in (0..b.len().saturating_sub(0x18)).step_by(8) {
                    if u(k + 0xc) == ch && u(k + 0x14) == tag && state(base + k as u64, ch, tag).is_some() {
                        out.push(base + k as u64);
                    }
                }
            }
        }
        at = base + size.max(0x1000);
    }
    log!("body: {:08x}: objects {out:x?} ({} MB in {} ms)", ch, seen >> 20, t.elapsed().as_millis());
    out
}

fn grid(ch: u32) -> Vec<(u32, u32, u32)> {
    if let Some(g) = S.lock().unwrap().grid.iter().find(|g| g.0 == ch) {
        return g.1.clone();
    }
    let v = st::call(move || {
        let mut v = Vec::new();
        for m in 0..8u32 {
            for w in 0..8u32 {
                let mut ok = 0u64;
                let r = native(BY_LEVELS, &[u64::from(ch), u64::from(m), u64::from(w), &mut ok as *mut u64 as u64]).map_or(0, |r| r[0]);
                if ok as u32 != 0 && crate::mem::ptr_ok(r) && let Some(k) = read::<u32>(r) {
                    v.push((m, w, k));
                }
            }
        }
        v
    })
    .unwrap_or_default();
    log!("body: {ch:08x} table (muscle, weight, type): {v:?}");
    if !v.is_empty() {
        S.lock().unwrap().grid.push((ch, v.clone()));
    }
    v
}

fn chosen() -> Result<(u32, u32, Shape), String> {
    let (_, ch, tag) = lead().ok_or(tr("not playing Jason or Lucia"))?;
    if let Some((c, sh)) = S.lock().unwrap().want
        && c == ch
    {
        return Ok((ch, tag, sh));
    }
    let o = *objects(ch, tag).first().ok_or(tr("body state not found"))?;
    let sh = state(o, ch, tag).and_then(|(s, ..)| shape_at(s)).ok_or(tr("body state moved, try again"))?;
    let mut s = S.lock().unwrap();
    if !s.orig.iter().any(|x| x.0 == ch) {
        s.orig.push((ch, sh));
    }
    s.want = Some((ch, sh));
    Ok((ch, tag, sh))
}

fn write(ch: u32, tag: u32, sh: Shape) -> Result<(usize, bool), String> {
    let objs = objects(ch, tag);
    if objs.is_empty() {
        return Err(tr("body state not found").into());
    }
    st::call(move || {
        let (mut n, mut held) = (0, false);
        for o in objs {
            let Some((s, list, arr)) = state(o, ch, tag) else { continue };
            held |= read::<u32>(o + 0x58).unwrap_or(0) != 0;
            let (cap, count) = (read::<u32>(arr + 8).unwrap_or(0), read::<u32>(list + 0x10).unwrap_or(0));
            let item = |i: u32| arr + 0x28 + 8 * u64::from(i);
            let have = (0..count).find(|&i| read::<u32>(item(i) + 4) == Some(REDRESS));
            if have.is_none() && count >= cap {
                continue;
            }
            unsafe {
                *((s + 0xc) as *mut u32) = sh.kind;
                *((s + 0x10) as *mut u32) = sh.weight;
                *((s + 0x1c) as *mut u32) = sh.muscle;
                match have {
                    Some(i) => *(item(i) as *mut u32) = 0,
                    None => {
                        *(item(count) as *mut u64) = u64::from(REDRESS) << 32;
                        *((list + 0x10) as *mut u32) = count + 1;
                    }
                }
            }
            n += 1;
        }
        (n, held)
    })
    .ok_or_else(|| tr("the script thread did not answer").to_string())
}

fn switch_here() -> Option<String> {
    let started = st::call(|| {
        let me = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])?;
        if let Some(why) = crate::swap::busy(me) {
            return Some(Err(why));
        }
        let at = native(st::GET_ENTITY_COORDS, &[me[0], me[1], 0])?;
        let model = native(GET_ENTITY_MODEL, &me)?[0];
        let indoor = native(IS_COLLISION_MARKED_OUTSIDE, &[at[0], at[1]]).is_some_and(|r| r[0] & 0xff == 0);
        let p: [u64; 8] = [at[0], at[1], at[0], at[1], model, 0, u64::from(NO_HEADING) | (u64::from(indoor) << 32), 0];
        native(START_PLAYER_TELEPORT_SWITCH, &[p.as_ptr() as u64])?;
        Some(Ok(native(IS_PLAYER_SWITCH_IN_PROGRESS, &[]).is_some_and(|r| r[0] & 0xff != 0)))
    })
    .flatten();
    match started {
        Some(Ok(true)) => {}
        Some(Err(why)) => return Some(why.into()),
        _ => return Some(tr("the switch did not start").into()),
    }
    let t = std::time::Instant::now();
    loop {
        crate::nap(std::time::Duration::from_millis(100));
        let r = st::call(|| (native(IS_PLAYER_SWITCH_IN_PROGRESS, &[]).is_some_and(|r| r[0] & 0xff != 0), native(SWITCH_STATE, &[]).map_or(-1, |r| r[0] as i32)));
        let Some((on, stage)) = r else { continue };
        if !on || stage == 7 || t.elapsed().as_secs() >= 30 {
            if on {
                st::cmd(STOP_PLAYER_SWITCH, &[]);
            }
            log!("body: switch ended at stage {stage} after {} ms", t.elapsed().as_millis());
            return None;
        }
    }
}

fn set(ch: u32, tag: u32, id: u32, sh: Shape) -> String {
    let (n, held) = match write(ch, tag, sh) {
        Ok((0, _)) => return tr("body state busy, try again").into(),
        Ok(x) => x,
        Err(e) => return e,
    };
    log!("body: {ch:08x} set {sh:?} in {n} copies (held {held})");
    if held {
        return tr("body set; the game holds it now, it changes after the mission (or the next sleep)").into();
    }
    if let Some(why) = switch_here() {
        log!("body: no switch: {why}");
        return format!("{} ({why})", tr("body set; it changes at the next sleep"));
    }
    crate::nap(std::time::Duration::from_millis(500));
    let stat = |k: u64| st::cmd(GET_STAT, &[u64::from(id), k]).map_or(-1, |r| r[0] as i32);
    let entry = st::call(move || {
        let mut ok = 0u64;
        let r = native(BY_TYPE, &[u64::from(ch), u64::from(sh.kind), &mut ok as *mut u64 as u64]).map_or(0, |r| r[0]);
        (ok as u32 != 0 && crate::mem::ptr_ok(r)).then(|| (read::<u32>(r + 8).unwrap_or(0) as i32, read::<u32>(r + 0xc).unwrap_or(0) as i32))
    })
    .flatten();
    let (m, w) = (stat(29), stat(14));
    log!("body: stats muscle {m} weight {w}, table {entry:?}");
    if entry == Some((m, w)) { format!("{} {m}%, {} {w}%", tr("body applied: muscle"), tr("weight")) } else { tr("body set; it changes at the next sleep").into() }
}

pub fn apply(g: &Game) -> String {
    let msg = apply_all();
    if crate::outfit::active() {
        crate::outfit::undress_again(g);
    }
    msg
}

fn apply_all() -> String {
    let Some((pid, ch, tag)) = lead() else {
        return tr("not playing Jason or Lucia").into();
    };
    let (shape_dirty, training_dirty, training_vals) = {
        let s = S.lock().unwrap();
        let has_shape = s.want.is_some_and(|(c, _)| c == ch);
        let td = if s.training_ch == ch { s.training_dirty } else { [false; 3] };
        let tv = if s.training_ch == ch { s.training } else { [None; 3] };
        (s.shape_dirty && has_shape, td, tv)
    };
    let any_training = training_dirty.iter().any(|&d| d);

    // If only training levels changed (no body shape change), apply directly to `s` + stat IDs
    // in a single pass with no player-switch stutter.
    if any_training && !shape_dirty {
        let objs = objects(ch, tag);
        let mut applied_names = Vec::new();
        let mut live_wrote = 0usize;
        if !objs.is_empty() {
            let td = training_dirty;
            let tv = training_vals;
            live_wrote = st::call(move || {
                let mut n = 0usize;
                for o in objs {
                    let Some((s, _, _)) = state(o, ch, tag) else { continue };
                    unsafe {
                        for k in 0..3 {
                            if td[k] && let Some(v) = tv[k] {
                                *((s + TRAINING_OFFSETS[k]) as *mut u32) = v;
                            }
                        }
                    }
                    n += 1;
                }
                n
            })
            .unwrap_or(0);
        }
        let stat_hits = st::call(move || {
            let mut hits = 0usize;
            for k in 0..3 {
                if training_dirty[k] && let Some(v) = training_vals[k] {
                    let id = [TRAINING_LEVEL, TRAINING_ITEMS[k], tag, u32::MAX];
                    if native(STAT_ID_SET_INT, &[id.as_ptr() as u64, u64::from(v)])
                        .is_some_and(|r| r[0] & 0xff != 0)
                    {
                        hits += 1;
                    }
                }
            }
            hits
        })
        .unwrap_or(0);
        if live_wrote == 0 && stat_hits == 0 {
            return tr("The game did not confirm the new training level").into();
        }
        {
            let mut st_lock = S.lock().unwrap();
            if st_lock.training_ch == ch {
                st_lock.training_dirty = [false; 3];
            }
            if training_dirty[0]
                && let Some(str_lvl) = training_vals[0]
                && let Some((c, ref mut sh)) = st_lock.want
                && c == ch
            {
                sh.muscle = str_lvl;
            }
        }
        for k in 0..3 {
            if training_dirty[k] && let Some(v) = training_vals[k] {
                applied_names.push(format!("{}: {}/{}", training_name(k), v + 1, TRAINING_STEPS[k]));
            }
        }
        log!("body: applied training ch={ch:#x} live={live_wrote} stat={stat_hits} ({})", applied_names.join(", "));
        return format!("{} ({})", tr("Changes applied"), applied_names.join(", "));
    }

    // Body shape changed (or user clicked Apply directly): apply body shape AND any staged training levels together.
    let (ch, tag, mut sh) = match chosen() {
        Ok(x) => x,
        Err(e) => return e,
    };
    if training_dirty[0] && let Some(str_lvl) = training_vals[0] {
        sh.muscle = str_lvl;
    }
    let msg = set(ch, tag, pid, sh);

    // Also write Cardio/Focus live + mirror all staged training stats.
    if any_training {
        let objs = objects(ch, tag);
        if !objs.is_empty() {
            let td = training_dirty;
            let tv = training_vals;
            let _ = st::call(move || {
                for o in objs {
                    let Some((s, _, _)) = state(o, ch, tag) else { continue };
                    unsafe {
                        for k in 0..3 {
                            if td[k] && let Some(v) = tv[k] {
                                *((s + TRAINING_OFFSETS[k]) as *mut u32) = v;
                            }
                        }
                    }
                }
            });
        }
        let _ = st::call(move || {
            for k in 0..3 {
                if training_dirty[k] && let Some(v) = training_vals[k] {
                    let id = [TRAINING_LEVEL, TRAINING_ITEMS[k], tag, u32::MAX];
                    native(STAT_ID_SET_INT, &[id.as_ptr() as u64, u64::from(v)]);
                }
            }
        });
    } else {
        // Mirror muscle -> Strength stat when body shape applied
        let m = sh.muscle;
        let _ = st::call(move || {
            let id = [TRAINING_LEVEL, TRAINING_ITEMS[0], tag, u32::MAX];
            native(STAT_ID_SET_INT, &[id.as_ptr() as u64, u64::from(m)]);
        });
    }
    let mut st_lock = S.lock().unwrap();
    st_lock.shape_dirty = false;
    if st_lock.training_ch == ch {
        st_lock.training_dirty = [false; 3];
        st_lock.training[0] = Some(sh.muscle.min(4));
    }
    msg
}

pub fn step(k: usize, fwd: bool) -> String {
    let (ch, _, mut sh) = match chosen() {
        Ok(x) => x,
        Err(e) => return e,
    };
    let g = grid(ch);
    if g.is_empty() {
        return tr("the game's fitness table did not answer").into();
    }
    let n = steps(&g)[k] as u32;
    let next = |v: u32| if fwd { (v + 1) % n } else { (v + n - 1) % n };
    match k {
        0 => sh.weight = next(sh.weight.min(n - 1)),
        1 => sh.muscle = next(sh.muscle.min(n - 1)),
        _ => {
            sh.kind = next(sh.kind.min(n - 1));
            if let Some(&(m, w, _)) = g.iter().find(|x| x.2 == sh.kind) {
                (sh.muscle, sh.weight) = (m, w);
            }
        }
    }
    if k < 2 && let Some(&(.., t)) = g.iter().find(|x| x.0 == sh.muscle && x.1 == sh.weight) {
        sh.kind = t;
    }
    {
        let mut s = S.lock().unwrap();
        s.want = Some((ch, sh));
        s.shape_dirty = true;
        if s.training_ch == ch {
            s.training[0] = Some(sh.muscle.min(4));
        }
    }
    format!("{} ({})", label(k), tr("press Apply changes"))
}

fn steps(g: &[(u32, u32, u32)]) -> [usize; 3] {
    let max = |f: fn(&(u32, u32, u32)) -> u32| g.iter().map(f).max().map_or(1, |x| x as usize + 1);
    [max(|x| x.1), max(|x| x.0), max(|x| x.2)]
}

pub fn slider(k: usize) -> (Option<usize>, usize) {
    let s = S.lock().unwrap();
    let n = s.want.and_then(|(ch, _)| s.grid.iter().find(|g| g.0 == ch)).map_or([4, 5, TYPES], |g| steps(&g.1));
    let v = s.want.map(|(_, sh)| [sh.weight, sh.muscle, sh.kind][k] as usize);
    (v.map(|v| v.min(n[k] - 1)), n[k])
}

pub fn label(k: usize) -> String {
    let name = tr(["Weight", "Muscle", "Body type"][k]);
    match S.lock().unwrap().want {
        None => format!("{name}: {}", tr("(Right to read)")),
        Some((_, sh)) if k == 2 && sh.kind == 16 => format!("{name}: {}", tr("bodybuilder")),
        Some((_, sh)) => format!("{name}: {}", [sh.weight, sh.muscle, sh.kind][k]),
    }
}

pub fn reset() {
    let orig = {
        let mut s = S.lock().unwrap();
        s.want = None;
        s.shape_dirty = false;
        s.training_ch = 0;
        s.training = [None; 3];
        s.training_dirty = [false; 3];
        std::mem::take(&mut s.orig)
    };
    let id = lead().map(|l| l.1);
    for (ch, sh) in orig {
        let Some(&(pid, _, tag)) = LEADS.iter().find(|l| l.1 == ch) else { continue };
        if Some(ch) == id {
            log!("body: reset: {}", set(ch, tag, pid, sh));
        } else {
            log!("body: reset {ch:08x}: {:?}", write(ch, tag, sh));
        }
    }
}

// Fitness levels live in the body state struct `s` (at +0x1c Strength 0..=4,
// +0x28 Cardio 0..=3, +0x34 Focus 0..=3) and are mirrored to the game's named
// stat IDs (0x29bf_0dee). See NOTICE.md for worldsmith attribution.
const TRAINING_ITEMS: [u32; 3] = [0xba36_579a, 0x151f_a137, 0xe391_e9e5];
const TRAINING_OFFSETS: [u64; 3] = [0x1c, 0x28, 0x34];
const TRAINING_STEPS: [usize; 3] = [5, 4, 4];
const TRAINING_LEVEL: u32 = 0x29bf_0dee;
const STAT_ID_GET_INT: u64 = 0x37FD_10C1_8980_43D5;
const STAT_ID_SET_INT: u64 = 0x6A19_A111_5B22_0A20;

fn read_training_stat(k: usize, tag: u32) -> Option<u32> {
    let id = [TRAINING_LEVEL, TRAINING_ITEMS[k], tag, u32::MAX];
    let mut level = -1i32;
    let result = native(STAT_ID_GET_INT, &[id.as_ptr() as u64, &mut level as *mut i32 as u64])?;
    let max = TRAINING_STEPS[k] as i32;
    (result[0] & 0xff != 0 && (0..max).contains(&level)).then_some(level as u32)
}

fn read_body_and_training_live(ch: u32, tag: u32) -> Option<(Shape, [Option<u32>; 3])> {
    let o = *objects(ch, tag).first()?;
    let (s, _, _) = state(o, ch, tag)?;
    let sh = shape_at(s)?;
    let mut out = [None; 3];
    for k in 0..3 {
        let max = TRAINING_STEPS[k] as u32;
        out[k] = read::<u32>(s + TRAINING_OFFSETS[k]).filter(|&v| v < max);
    }
    Some((sh, out))
}

/// Reads body shape + all 3 training levels (Strength 1..5, Cardio 1..4, Focus 1..4) once
/// when entering the Body submenu so scrolling sliders causes zero memory scans or stutter.
pub fn refresh_training() {
    let Some((_, ch, tag)) = lead() else { return };
    let live = read_body_and_training_live(ch, tag);
    let mut found = live.map_or([None; 3], |(_, t)| t);
    if found.iter().any(|v| v.is_none()) {
        if let Some(stats) = st::call(move || {
            let mut s = [None; 3];
            for k in 0..3 {
                s[k] = read_training_stat(k, tag);
            }
            s
        }) {
            for k in 0..3 {
                if found[k].is_none() {
                    found[k] = stats[k];
                }
            }
        }
    }
    let mut st_lock = S.lock().unwrap();
    if let Some((sh, _)) = live {
        if !st_lock.orig.iter().any(|x| x.0 == ch) {
            st_lock.orig.push((ch, sh));
        }
        if st_lock.want.map(|(c, _)| c) != Some(ch) || !st_lock.shape_dirty {
            st_lock.want = Some((ch, sh));
            st_lock.shape_dirty = false;
        }
    }
    if st_lock.training_ch != ch || !st_lock.training_dirty.iter().any(|&d| d) {
        st_lock.training_ch = ch;
        st_lock.training = found;
        st_lock.training_dirty = [false; 3];
    }
}

/// Stages a training level change in memory (`k`: 0=Strength 1..5, 1=Cardio 1..4, 2=Focus 1..4)
/// with zero memory scans and zero stutter. Applied only when clicking "Apply changes".
pub fn training_adjust(k: usize, delta: i32) -> String {
    let Some((_, ch, _)) = lead() else {
        return tr("Training level unavailable for the current character").into();
    };
    let need_refresh = {
        let s = S.lock().unwrap();
        s.training_ch != ch || s.training[k].is_none()
    };
    if need_refresh {
        refresh_training();
    }
    let steps = TRAINING_STEPS[k] as i32;
    let desired = {
        let mut s = S.lock().unwrap();
        let cur = s.training[k].unwrap_or(0) as i32;
        let next = if delta == 0 {
            (cur + 1) % steps
        } else {
            (cur + delta).clamp(0, steps - 1)
        } as u32;
        s.training_ch = ch;
        s.training[k] = Some(next);
        s.training_dirty[k] = true;
        if k == 0 && let Some((c, ref mut sh)) = s.want && c == ch {
            sh.muscle = next;
        }
        next
    };
    format!("{}: {}/{steps} ({})", training_name(k), desired + 1, tr("press Apply changes"))
}

fn training_name(k: usize) -> &'static str {
    [tr("Strength training"), tr("Cardio training"), tr("Focus training")][k]
}

pub fn training_slider(k: usize) -> (Option<usize>, usize) {
    (S.lock().unwrap().training[k].map(|v| v as usize), TRAINING_STEPS[k])
}

pub fn training_label(k: usize) -> String {
    let (val, steps) = training_slider(k);
    let value = val.map_or_else(|| "—".into(), |level| format!("{}/{steps}", level + 1));
    format!("{}: {value}", training_name(k))
}
