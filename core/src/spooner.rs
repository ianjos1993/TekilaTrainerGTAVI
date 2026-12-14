// Tekila Trainer — Spooner: Free-Cam 3D Object / Vehicle / Ped Placer & Editor.
// Inspired by Kerosene's Spooner by Kyuhl & ACDevkit (MIT). See NOTICE.md.

use crate::kextras::{cam_raycast, entity_coords, entity_exists, player_ped, player_vehicle, rot_to_dir};
use crate::locate::Game;
use crate::scriptthread::{SET_ENTITY_COORDS, native, to_v3, v3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
const GET_ENTITY_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
const SET_ENTITY_ROTATION: u64 = 0x0121_BBE1_6337_CEB2;
const ATTACH_ENTITY_TO_ENTITY: u64 = 0x54F8_6920_9464_42C7;
const DETACH_ENTITY: u64 = 0x4071_352C_9B32_1629;
const DELETE_ENTITY: u64 = 0x42E6_5B68_B32C_7387;
const GET_GAMEPLAY_CAM_COORD: u64 = 0xF467_A691_A6AC_DFDF;
const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;

#[inline]
fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

#[inline]
fn is_pt() -> bool {
    crate::lang::code().starts_with("pt")
}

pub static ACTIVE: AtomicBool = AtomicBool::new(false);

struct SpoonerState {
    selected: Option<[u64; 2]>,
    holding: bool,
    hold_dist: f32,
    frozen: bool,
    yaw_deg: f32,
    pitch_deg: f32,
    roll_deg: f32,
    spawned: Vec<[u64; 2]>,
    last_key_ms: u64,
}

static STATE: Mutex<SpoonerState> = Mutex::new(SpoonerState {
    selected: None,
    holding: false,
    hold_dist: 8.0,
    frozen: true,
    yaw_deg: 0.0,
    pitch_deg: 0.0,
    roll_deg: 0.0,
    spawned: Vec::new(),
    last_key_ms: 0,
});

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn toggle_mode() -> String {
    let on = !ACTIVE.load(Ordering::Relaxed);
    ACTIVE.store(on, Ordering::Relaxed);
    // Sync freecam toggle (35) so user can fly freely around the scene!
    if on != crate::toggles::is_on(35) {
        let _ = crate::toggles::toggle(35);
    }
    if !on {
        let mut st = STATE.lock().unwrap();
        st.holding = false;
    }
    if on {
        if is_pt() {
            "Modo Spooner LIGADO (WASD voa · G segurar/soltar · F congelar · Del apagar)".into()
        } else {
            "Spooner Mode ON (WASD fly · G grab/drop · F freeze · Del delete)".into()
        }
    } else if is_pt() {
        "Modo Spooner DESLIGADO".into()
    } else {
        "Spooner Mode OFF".into()
    }
}

pub fn status_summary(pt: bool) -> String {
    let st = STATE.lock().unwrap();
    let mode = if is_active() { if pt { "ATIVO" } else { "ON" } } else { if pt { "OFF" } else { "OFF" } };
    let sel = if let Some(e) = st.selected {
        format!("0x{:X} ({:.1} m{})", e[0] as u32, st.hold_dist, if st.holding { if pt { " · Segurando" } else { " · Holding" } } else { "" })
    } else if pt {
        "Nenhuma entidade".into()
    } else {
        "No entity selected".into()
    };
    format!("Spooner: {mode} · {sel} · {}: {}", if pt { "Criados" } else { "Spawned" }, st.spawned.len())
}

pub fn select_aimed() -> String {
    let res = crate::scriptthread::call(|| {
        let ped = player_ped()?;
        let (at, ent) = cam_raycast(120.0, ped)?;
        if !entity_exists(ent) || ent == ped {
            return None;
        }
        let from = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r)).unwrap_or(at);
        let dist = ((at[0] - from[0]).powi(2) + (at[1] - from[1]).powi(2) + (at[2] - from[2]).powi(2)).sqrt().clamp(2.5, 80.0);
        let rot = native(GET_ENTITY_ROTATION, &[ent[0], ent[1], 2]).map(|r| to_v3(&r)).unwrap_or([0.0; 3]);
        Some((ent, dist, rot))
    })
    .flatten();
    if let Some((ent, dist, rot)) = res {
        let mut st = STATE.lock().unwrap();
        st.selected = Some(ent);
        st.hold_dist = dist;
        st.pitch_deg = rot[0];
        st.roll_deg = rot[1];
        st.yaw_deg = rot[2];
        if is_pt() { format!("Spooner: selecionado 0x{:X} ({dist:.1} m)", ent[0] as u32) } else { format!("Spooner: selected 0x{:X} ({dist:.1} m)", ent[0] as u32) }
    } else if is_pt() {
        "Spooner: mire em um objeto, veículo ou NPC".into()
    } else {
        "Spooner: aim at an object, vehicle or ped".into()
    }
}

pub fn toggle_hold() -> String {
    let mut st = STATE.lock().unwrap();
    if st.selected.is_none() {
        drop(st);
        let msg = select_aimed();
        let mut st2 = STATE.lock().unwrap();
        if st2.selected.is_some() {
            st2.holding = true;
            return if is_pt() { "Spooner: segurando entidade na mira".into() } else { "Spooner: holding aimed entity".into() };
        }
        return msg;
    }
    st.holding = !st.holding;
    if st.holding {
        if is_pt() { "Spooner: movendo entidade com a câmera".into() } else { "Spooner: dragging entity with camera".into() }
    } else if is_pt() {
        "Spooner: entidade solta".into()
    } else {
        "Spooner: entity released".into()
    }
}

pub fn adjust_distance(delta: f32) -> String {
    let mut st = STATE.lock().unwrap();
    st.hold_dist = (st.hold_dist + delta).clamp(2.0, 90.0);
    format!("Spooner dist: {:.1} m", st.hold_dist)
}

pub fn rotate_selected(dp: f32, dr: f32, dy: f32) -> String {
    let mut st = STATE.lock().unwrap();
    let Some(ent) = st.selected else {
        return if is_pt() { "Nenhuma entidade selecionada".into() } else { "No entity selected".into() };
    };
    st.pitch_deg = (st.pitch_deg + dp) % 360.0;
    st.roll_deg = (st.roll_deg + dr) % 360.0;
    st.yaw_deg = (st.yaw_deg + dy) % 360.0;
    let (p, r, y) = (st.pitch_deg, st.roll_deg, st.yaw_deg);
    drop(st);
    crate::scriptthread::call(move || {
        if entity_exists(ent) {
            let rv = v3([p, r, y]);
            native(SET_ENTITY_ROTATION, &[ent[0], ent[1], rv[0], rv[1], 2, 1]);
        }
    });
    format!("Spooner rot: ({p:.0}°, {r:.0}°, {y:.0}°)")
}

pub fn toggle_freeze_selected() -> String {
    let mut st = STATE.lock().unwrap();
    let Some(ent) = st.selected else {
        return if is_pt() { "Nenhuma entidade selecionada".into() } else { "No entity selected".into() };
    };
    st.frozen = !st.frozen;
    let fr = st.frozen;
    drop(st);
    crate::scriptthread::call(move || {
        if entity_exists(ent) {
            native(FREEZE_ENTITY_POSITION, &[ent[0], ent[1], u64::from(fr)]);
        }
    });
    if fr {
        if is_pt() { "Spooner: entidade congelada".into() } else { "Spooner: entity frozen".into() }
    } else if is_pt() {
        "Spooner: entidade descongelada".into()
    } else {
        "Spooner: entity unfrozen".into()
    }
}

pub fn ground_selected(g: &Game) -> String {
    let ent = match STATE.lock().unwrap().selected {
        Some(e) => e,
        None => return if is_pt() { "Nenhuma entidade selecionada".into() } else { "No entity selected".into() },
    };
    let pos = crate::scriptthread::call(move || entity_coords(ent)).flatten();
    let Some(c) = pos else {
        return if is_pt() { "Entidade não existe mais".into() } else { "Entity no longer exists".into() };
    };
    let gz = crate::spawn::ground_z(g, c[0], c[1], c[2] + 5.0).unwrap_or(c[2]);
    crate::scriptthread::call(move || {
        if entity_exists(ent) {
            let vc = v3([c[0], c[1], gz]);
            native(SET_ENTITY_COORDS, &[ent[0], ent[1], vc[0], vc[1], 0, 0, 0, 1]);
        }
    });
    if is_pt() { format!("Spooner: apoiado no chão (Z={gz:.1})") } else { format!("Spooner: placed on ground (Z={gz:.1})") }
}

pub fn attach_selected_to_vehicle() -> String {
    let ent = match STATE.lock().unwrap().selected {
        Some(e) => e,
        None => return if is_pt() { "Nenhuma entidade selecionada".into() } else { "No entity selected".into() },
    };
    let ok = crate::scriptthread::call(move || {
        let ped = player_ped()?;
        let target = player_vehicle(ped).unwrap_or(ped);
        if !entity_exists(ent) || ent == target {
            return Some(false);
        }
        let off = v3([0.0, 0.0, 1.5]);
        let rot = v3([0.0; 3]);
        native(
            ATTACH_ENTITY_TO_ENTITY,
            &[ent[0], ent[1], target[0], target[1], 0, off[0], off[1], rot[0], rot[1], 0, 0, 0, 0, 2, 1],
        );
        Some(true)
    })
    .flatten()
    .unwrap_or(false);
    if ok {
        STATE.lock().unwrap().holding = false;
        if is_pt() { "Spooner: anexado ao seu veículo/personagem!".into() } else { "Spooner: attached to your vehicle/player!".into() }
    } else if is_pt() {
        "Não foi possível anexar".into()
    } else {
        "Could not attach entity".into()
    }
}

pub fn detach_selected() -> String {
    let ent = match STATE.lock().unwrap().selected {
        Some(e) => e,
        None => return if is_pt() { "Nenhuma entidade selecionada".into() } else { "No entity selected".into() },
    };
    crate::scriptthread::call(move || {
        if entity_exists(ent) {
            native(DETACH_ENTITY, &[ent[0], ent[1], 1, 1]);
        }
    });
    if is_pt() { "Spooner: entidade desanexada".into() } else { "Spooner: entity detached".into() }
}

pub fn delete_selected() -> String {
    let ent = {
        let mut st = STATE.lock().unwrap();
        st.holding = false;
        st.selected.take()
    };
    let Some(mut e) = ent else {
        return if is_pt() { "Nenhuma entidade selecionada".into() } else { "No entity selected".into() };
    };
    crate::scriptthread::call(move || {
        if entity_exists(e) {
            native(DELETE_ENTITY, &[e.as_mut_ptr() as u64]);
        }
    });
    STATE.lock().unwrap().spawned.retain(|&x| x != e);
    if is_pt() { "Spooner: entidade removida".into() } else { "Spooner: entity deleted".into() }
}

pub fn spawn_object_in_front(g: &Game, name: &str, hash: u64) -> String {
    let Some(model) = crate::spawn::model_by_hash(g, hash) else {
        return if is_pt() { format!("{name}: modelo não encontrado nesta build") } else { format!("{name}: model not in this build") };
    };
    let cam = crate::scriptthread::call(|| {
        let from = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r))?;
        let rot = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| to_v3(&r))?;
        let dir = rot_to_dir(rot);
        Some(([from[0] + dir[0] * 6.5, from[1] + dir[1] * 6.5, from[2] + dir[2] * 6.5], [dir[0], dir[1]]))
    })
    .flatten();
    let (at, dir) = match cam {
        Some(v) => v,
        None => {
            let Ok(me) = crate::game::player_ped(g) else {
                return if is_pt() { "Sem personagem ativo".into() } else { "No player".into() };
            };
            let Some(p) = crate::game::world_position(me) else {
                return if is_pt() { "Posição indisponível".into() } else { "Position unavailable".into() };
            };
            ([p[0] + 4.0, p[1], p[2]], [1.0, 0.0])
        }
    };
    let Some(ent_ptr) = crate::spawn::spawn_centered(g, model, [at[0], at[1]], at[2], dir) else {
        return if is_pt() { format!("Falha ao spawnar {name}") } else { format!("Failed to spawn {name}") };
    };
    crate::props::remember(ent_ptr);
    let h = crate::scriptthread::handle_of(g.base, ent_ptr);
    if h != [0, 0] {
        let mut st = STATE.lock().unwrap();
        st.selected = Some(h);
        st.hold_dist = 6.5;
        st.frozen = true;
        st.spawned.push(h);
        drop(st);
        crate::scriptthread::call(move || {
            native(FREEZE_ENTITY_POSITION, &[h[0], h[1], 1]);
        });
    }
    if is_pt() { format!("Spooner: {name} criado e selecionado!") } else { format!("Spooner: {name} spawned & selected!") }
}

/// Runs on the script thread while Spooner Mode is active: drags held entity & listens to quick keys (`G`, `F`, `Del`, `PgUp/PgDn`).
pub fn tick() {
    if !is_active() {
        return;
    }
    let (holding, sel, dist) = {
        let st = STATE.lock().unwrap();
        (st.holding, st.selected, st.hold_dist)
    };
    if holding
        && let Some(ent) = sel
        && entity_exists(ent)
        && let Some(from) = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r))
        && let Some(rot) = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| to_v3(&r))
    {
        let dir = rot_to_dir(rot);
        let tgt = v3([from[0] + dir[0] * dist, from[1] + dir[1] * dist, from[2] + dir[2] * dist]);
        native(SET_ENTITY_COORDS, &[ent[0], ent[1], tgt[0], tgt[1], 0, 0, 0, 1]);
    }
    if crate::dashboard::is_typing() || crate::menu::is_open() {
        return;
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut st = STATE.lock().unwrap();
    if now_ms.saturating_sub(st.last_key_ms) < 220 {
        return;
    }
    if crate::pressed(0x47) {
        // G = Grab / Release
        st.last_key_ms = now_ms;
        drop(st);
        let m = toggle_hold();
        crate::menu::set_status(m);
    } else if crate::pressed(0x46) {
        // F = Freeze toggle
        st.last_key_ms = now_ms;
        drop(st);
        let m = toggle_freeze_selected();
        crate::menu::set_status(m);
    } else if crate::pressed(0x2E) {
        // Del = Delete selected
        st.last_key_ms = now_ms;
        drop(st);
        let m = delete_selected();
        crate::menu::set_status(m);
    } else if crate::pressed(0x21) {
        // PgUp = Push farther
        st.hold_dist = (st.hold_dist + 1.5).clamp(2.0, 90.0);
        st.last_key_ms = now_ms;
    } else if crate::pressed(0x22) {
        // PgDn = Pull closer
        st.hold_dist = (st.hold_dist - 1.5).clamp(2.0, 90.0);
        st.last_key_ms = now_ms;
    }
}

pub fn reset_all() {
    ACTIVE.store(false, Ordering::Relaxed);
    let mut st = STATE.lock().unwrap();
    st.holding = false;
    st.selected = None;
}
