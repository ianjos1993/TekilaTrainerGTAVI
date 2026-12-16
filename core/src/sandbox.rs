// Tekila Trainer — Sandbox: ALL 24 Physics & Chaos Toys.
// Built on worldsmith by worldsmithh (GPL-3.0-or-later) with toy designs & 1.0.2.1 native
// behavior inspired by Kerosene by ACDevkit & Gamen0ut (MIT). See NOTICE.md.

use crate::kextras::{cam_raycast, entity_coords, entity_exists, player_ped, player_vehicle, rot_to_dir};
use crate::locate::Game;
use crate::scriptthread::{SET_ENTITY_COORDS, native, to_v3, v3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const APPLY_FORCE_TO_ENTITY: u64 = 0xCCC0_F63B_0EA1_70A2;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const SET_ENTITY_HAS_GRAVITY: u64 = 0x5EF7_C058_F312_48D7;
const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
const DELETE_ENTITY: u64 = 0x42E6_5B68_B32C_7387;
const IS_ENTITY_A_PED: u64 = 0xD225_B15A_307E_896E;
const IS_ENTITY_IN_AIR: u64 = 0xB68D_FF49_7791_C813;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;
const IS_PED_SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7;
const IS_PED_ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
const IS_PED_IN_MELEE_COMBAT: u64 = 0xE152_AEA6_B1DF_64D3;
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const SET_PED_COMBAT_ATTRIBUTES: u64 = 0xF86A_1FE6_6088_6B8C;
const TASK_COMBAT_PED: u64 = 0xF845_3B7B_0E99_1B7B;
const GET_GAMEPLAY_CAM_COORD: u64 = 0xF467_A691_A6AC_DFDF;
const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
const SHAKE_GAMEPLAY_CAM: u64 = 0xAFAD_FAD6_264C_E4B9;
const START_SCRIPT_FIRE: u64 = 0xFBAFC777_947C_9E81;
const START_ENTITY_FIRE: u64 = 0x5BB2_97DD_3B23_8BE7;
const ADD_EXPLOSION: u64 = 0x6256_DACF_8290_A709;
const SET_VEHICLE_GRAVITY: u64 = 0x588A_DBCC_60B3_3179;
const GET_GAME_TIMER: u64 = 0x582C_0998_B098_1713;
const CLEAR_PED_TASKS_IMMEDIATELY: u64 = 0x834C_DF67_555C_B075;

#[inline]
fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

#[inline]
fn is_pt() -> bool {
    crate::lang::code().starts_with("pt")
}

static GAME_REF: Mutex<Option<Game>> = Mutex::new(None);

pub fn set_game(g: Game) {
    *GAME_REF.lock().unwrap() = Some(g);
}

fn game_copy() -> Option<Game> {
    *GAME_REF.lock().unwrap()
}

pub const TOY_COUNT: usize = 24;

/// Metadata for all 24 Sandbox toys: `(is_toggle, pt_name, en_name, pt_desc, en_desc)`.
pub const TOYS: [(bool, &str, &str, &str, &str); TOY_COUNT] = [
    (false, "Onda de Choque", "Shockwave", "Empurrão radial instantâneo em todos ao redor", "Instant radial blast pushing nearby peds & vehicles"),
    (false, "Dash (Impulso)", "Dash", "Salto/impulso rápido na direção da câmera ou do carro", "Quick burst forward along camera or vehicle heading"),
    (false, "Assento Ejetor", "Ejector Seat", "Ejeta você direto para o alto fora do veículo", "Launches you straight up out of your vehicle"),
    (false, "Ground Slam", "Ground Slam", "No ar a pé: cai em alta velocidade com onda de choque", "In mid-air on foot: slam straight down with shockwave"),
    (true, "Campo de Força", "Force Field", "Repele continuamente tudo que chegar perto", "Continuously repels nearby peds and vehicles"),
    (true, "Inversor de Gravidade", "Gravity Inverter", "Flutua pessoas e carros ao redor até o teto", "Floats nearby peds and vehicles upward"),
    (true, "Arma de Veículos", "Vehicle Gun", "Cada tiro dispara um carro na direção da mira", "Each shot launches a vehicle along your aim"),
    (true, "Chuva de Carros", "Car Rain", "Faz carros caírem do céu ao seu redor", "Rains vehicles from the sky around you"),
    (true, "Chuva de NPCs", "Ped Rain", "Faz NPCs caírem do céu ao seu redor", "Rains NPCs from the sky around you"),
    (true, "Chuva de Meteoros", "Meteor Shower", "Explosões caindo ao redor (fora do raio seguro)", "Explosions raining around you outside safe radius"),
    (true, "Tornado", "Tornado", "Vórtice que gira, levanta e arremessa tudo perto", "Wandering funnel that spirals, lifts & flings entities"),
    (true, "Buraco Negro", "Black Hole", "Puxa tudo para onde você mira e engole no centro", "Pulls everything to your aim point and swallows it"),
    (true, "Telecinese", "Telekinesis", "Segura o alvo mirado no ar; atire para arremessar", "Levitates aimed entity; shoot to launch it"),
    (true, "Rastro de Fogo", "Fire Trail", "Deixa chamas por onde você corre ou dirige", "Leaves flames behind you as you run or drive"),
    (true, "Super Soco", "Super Punch", "Socos lançam alvos longe com impacto forte", "Melee hits launch targets flying away"),
    (true, "Toque Incendiário", "Ignition Touch", "NPCs que chegarem perto pegam fogo", "Nearby/touched peds burst into flames"),
    (true, "Explosões em Cadeia", "Chain Explosions", "Carros danificados explodem carros vizinhos", "Wrecked vehicles ignite neighboring vehicles"),
    (true, "Modo Zumbi", "Zombie Mode", "NPCs ao redor avançam furiosos contra você", "Nearby peds rush aggressively to attack"),
    (true, "Arma Congelante", "Freeze Gun", "Atire para congelar/descongelar qualquer entidade", "Shoot any entity to toggle freeze in place"),
    (true, "Arma Gravitacional", "Gravity Gun", "Atire para tirar a gravidade e fazer flutuar", "Shoot entity to remove gravity and lift it"),
    (true, "Arma Ragdoll", "Ragdoll Gun", "Atire em NPCs para derrubá-los sem matar", "Shoot peds to knock them flying"),
    (true, "Arma de Dinheiro", "Money Gun", "Cada tiro gera um prop/efeito de grana no ponto", "Each shot spawns a cash/loot drop at impact"),
    (true, "Terremoto", "Earthquake", "Treme a câmera, sacode carros e derruba NPCs", "Shakes camera, bounces cars and knocks peds"),
    (true, "Carros Baixa Grav.", "Low-Gravity Cars", "Carros ao redor flutuam como na Lua", "Nearby vehicles float with moon-like gravity"),
];

static TOGGLE_BITS: AtomicU32 = AtomicU32::new(0);
static LAST_TICK_MS: AtomicU32 = AtomicU32::new(0);
static LAST_RAIN_MS: AtomicU32 = AtomicU32::new(0);
static LAST_GUN_MS: AtomicU32 = AtomicU32::new(0);
static LAST_TRAIL_MS: AtomicU32 = AtomicU32::new(0);
static SLAM_ACTIVE: AtomicBool = AtomicBool::new(false);

struct SandboxState {
    floaters: Vec<[u64; 2]>,
    frozen: Vec<[u64; 2]>,
    low_grav_vehs: Vec<[u64; 2]>,
    tk_held: Option<[u64; 2]>,
    tornado_pos: Option<[f32; 3]>,
    tornado_ang: f32,
    rng: u64,
    pending_spawns: Vec<(u8, [f32; 3], [f32; 3])>, // 0=veh_gun, 1=car_rain, 2=ped_rain, 3=money_prop
}

static STATE: Mutex<SandboxState> = Mutex::new(SandboxState {
    floaters: Vec::new(),
    frozen: Vec::new(),
    low_grav_vehs: Vec::new(),
    tk_held: None,
    tornado_pos: None,
    tornado_ang: 0.0,
    rng: 0x9E37_79B9_7F4A_7C15,
    pending_spawns: Vec::new(),
});

fn next_rand(st: &mut SandboxState) -> f32 {
    st.rng ^= st.rng << 13;
    st.rng ^= st.rng >> 7;
    st.rng ^= st.rng << 17;
    ((st.rng >> 40) as f32) / ((1u64 << 24) as f32)
}

pub fn is_on(idx: usize) -> bool {
    idx < 32 && (TOGGLE_BITS.load(Ordering::Relaxed) & (1u32 << idx)) != 0
}

pub fn active_count() -> usize {
    TOGGLE_BITS.load(Ordering::Relaxed).count_ones() as usize
}

fn push_entity(e: [u64; 2], fx: f32, fy: f32, fz: f32) {
    let fv = v3([fx, fy, fz]);
    let z0 = v3([0.0; 3]);
    native(APPLY_FORCE_TO_ENTITY, &[e[0], e[1], 1, fv[0], fv[1], z0[0], z0[1], 0, 0, 1, 1, 0, 1]);
}

/// Collects nearby non-player peds and non-player vehicles within `radius` using Tekila's pool scanner.
fn gather_nearby(radius: f32, want_peds: bool, want_vehs: bool) -> Vec<([u64; 2], [f32; 3], bool)> {
    let Some(g) = game_copy() else { return Vec::new() };
    let Ok(me_ptr) = crate::game::player_ped(&g) else { return Vec::new() };
    let Some(me_pos) = crate::game::world_position(me_ptr) else { return Vec::new() };
    let me_h = player_ped().unwrap_or([0, 0]);
    let my_veh = player_vehicle(me_h);
    let guards = crate::people::guards();
    let mut out = Vec::new();
    if want_peds {
        for p in crate::people::peds_near(&g, me_ptr, me_pos, radius).into_iter().take(40) {
            let h = crate::scriptthread::handle_of(g.base, p);
            if h == [0, 0] || h == me_h || guards.contains(&h) || !entity_exists(h) {
                continue;
            }
            if let Some(pos) = entity_coords(h) {
                out.push((h, pos, true));
            }
        }
    }
    if want_vehs {
        for v in crate::spawn::vehicles_near(&g, [me_pos[0], me_pos[1]], radius).into_iter().take(28) {
            let h = crate::scriptthread::handle_of(g.base, v);
            if h == [0, 0] || Some(h) == my_veh || !entity_exists(h) {
                continue;
            }
            if let Some(pos) = entity_coords(h) {
                out.push((h, pos, false));
            }
        }
    }
    out
}

pub fn trigger_or_toggle(g: &Game, idx: usize) -> String {
    set_game(*g);
    if idx >= TOY_COUNT {
        return String::new();
    }
    let (is_tog, pt_n, en_n, _, _) = TOYS[idx];
    let name = if is_pt() { pt_n } else { en_n };
    if is_tog {
        let bit = 1u32 << idx;
        let prev = TOGGLE_BITS.fetch_xor(bit, Ordering::Relaxed);
        let now_on = (prev & bit) == 0;
        if !now_on {
            // Cleanup when turning off gravity/telekinesis/tornado toys
            if idx == 5 {
                let list = std::mem::take(&mut STATE.lock().unwrap().floaters);
                crate::scriptthread::call(move || {
                    for e in list {
                        if entity_exists(e) {
                            native(SET_ENTITY_HAS_GRAVITY, &[e[0], e[1], 1]);
                        }
                    }
                });
            } else if idx == 12 {
                STATE.lock().unwrap().tk_held = None;
            } else if idx == 10 {
                STATE.lock().unwrap().tornado_pos = None;
            } else if idx == 23 {
                let list = std::mem::take(&mut STATE.lock().unwrap().low_grav_vehs);
                crate::scriptthread::call(move || {
                    for e in list {
                        if entity_exists(e) {
                            native(SET_VEHICLE_GRAVITY, &[e[0], e[1], 1]);
                        }
                    }
                });
            }
        }
        return format!(
            "{name}: {}",
            if now_on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
        );
    }

    // One-shot actions (0..=3)
    match idx {
        0 => {
            // Shockwave
            let n = crate::scriptthread::call(|| {
                let Some(p) = player_ped() else { return 0usize };
                let Some(c) = entity_coords(p) else { return 0 };
                let near = gather_nearby(18.0, true, true);
                let count = near.len();
                for (e, pos, _) in near {
                    let dx = pos[0] - c[0];
                    let dy = pos[1] - c[1];
                    let l = dx.hypot(dy).max(0.1);
                    let k = 45.0 * (1.0 - 0.45 * (l / 18.0).min(1.0));
                    push_entity(e, (dx / l) * k, (dy / l) * k, k * 0.38);
                }
                let blast = v3([c[0], c[1], c[2] - 6.0]);
                native(ADD_EXPLOSION, &[blast[0], blast[1], 2, f(0.5), 1, 1, f(0.6)]);
                count
            })
            .unwrap_or(0);
            if is_pt() { format!("Onda de Choque: {n} alvos arremessados!") } else { format!("Shockwave: {n} targets pushed!") }
        }
        1 => {
            // Dash
            let ok = crate::scriptthread::call(|| {
                let Some(p) = player_ped() else { return false };
                let mover = player_vehicle(p).unwrap_or(p);
                let dir = if mover == p {
                    native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| rot_to_dir(to_v3(&r))).unwrap_or([0.0, 1.0, 0.0])
                } else {
                    native(GET_ENTITY_FORWARD_VECTOR, &mover).map(|r| to_v3(&r)).unwrap_or([0.0, 1.0, 0.0])
                };
                let speed = if mover == p { 26.0 } else { 42.0 };
                let vel = v3([dir[0] * speed, dir[1] * speed, (dir[2] * speed).max(2.5)]);
                native(SET_ENTITY_VELOCITY, &[mover[0], mover[1], vel[0], vel[1]]);
                true
            })
            .unwrap_or(false);
            if ok {
                if is_pt() { "Dash aplicado!".into() } else { "Dash triggered!".into() }
            } else {
                if is_pt() { "Sem personagem ativo".into() } else { "No player".into() }
            }
        }
        2 => {
            // Ejector Seat
            let ok = crate::scriptthread::call(|| {
                let Some(p) = player_ped() else { return false };
                let Some(v) = player_vehicle(p) else { return false };
                let Some(c) = entity_coords(v) else { return false };
                native(CLEAR_PED_TASKS_IMMEDIATELY, &[p[0], p[1], 0, 0]);
                let up = v3([c[0], c[1], c[2] + 2.4]);
                native(SET_ENTITY_COORDS, &[p[0], p[1], up[0], up[1], 0, 0, 0, 1]);
                let vel = v3([0.0, 0.0, 34.0]);
                native(SET_ENTITY_VELOCITY, &[p[0], p[1], vel[0], vel[1]]);
                let vc = v3(c);
                native(ADD_EXPLOSION, &[vc[0], vc[1], 2, f(0.8), 1, 0, f(0.5)]);
                true
            })
            .unwrap_or(false);
            if ok {
                if is_pt() { "Assento ejetor disparado!".into() } else { "Ejector seat fired!".into() }
            } else {
                if is_pt() { "Entre em um veículo primeiro".into() } else { "Get in a vehicle first".into() }
            }
        }
        3 => {
            // Ground Slam
            let ok = crate::scriptthread::call(|| {
                let Some(p) = player_ped() else { return false };
                if native(IS_PED_ON_FOOT, &p).is_none_or(|r| r[0] & 0xff == 0) {
                    return false;
                }
                let vel = v3([0.0, 0.0, -35.0]);
                native(SET_ENTITY_VELOCITY, &[p[0], p[1], vel[0], vel[1]]);
                SLAM_ACTIVE.store(true, Ordering::Relaxed);
                true
            })
            .unwrap_or(false);
            if ok {
                if is_pt() { "Ground Slam ativado!".into() } else { "Ground Slam engaged!".into() }
            } else {
                if is_pt() { "Precisa estar a pé para o Ground Slam".into() } else { "Must be on foot for Ground Slam".into() }
            }
        }
        _ => String::new(),
    }
}

/// Runs every frame on the script thread (only does work when at least one toy is active!).
pub fn tick() {
    let bits = TOGGLE_BITS.load(Ordering::Relaxed);
    let slam = SLAM_ACTIVE.load(Ordering::Relaxed);
    if bits == 0 && !slam {
        return;
    }
    let Some(ped) = player_ped() else { return };
    let Some(me_pos) = entity_coords(ped) else { return };
    let now_ms = native(GET_GAME_TIMER, &[]).map_or(0u32, |r| r[0] as u32);

    // Ground Slam landing shockwave
    if slam && native(IS_ENTITY_IN_AIR, &ped).is_some_and(|r| r[0] & 0xff == 0) {
        SLAM_ACTIVE.store(false, Ordering::Relaxed);
        for (e, pos, _) in gather_nearby(16.0, true, true) {
            let dx = pos[0] - me_pos[0];
            let dy = pos[1] - me_pos[1];
            let l = dx.hypot(dy).max(0.1);
            push_entity(e, (dx / l) * 50.0, (dy / l) * 50.0, 18.0);
        }
        let vc = v3([me_pos[0], me_pos[1], me_pos[2] - 4.0]);
        native(ADD_EXPLOSION, &[vc[0], vc[1], 2, f(0.8), 1, 0, f(1.0)]);
    }

    let tick_10hz = now_ms.saturating_sub(LAST_TICK_MS.load(Ordering::Relaxed)) >= 100;
    if tick_10hz {
        LAST_TICK_MS.store(now_ms, Ordering::Relaxed);
    }

    // 4: Force Field (10 Hz)
    if (bits & (1 << 4)) != 0 && tick_10hz {
        for (e, pos, _) in gather_nearby(7.5, true, true) {
            let dx = pos[0] - me_pos[0];
            let dy = pos[1] - me_pos[1];
            let l = dx.hypot(dy).max(0.1);
            push_entity(e, (dx / l) * 14.0, (dy / l) * 14.0, 3.0);
        }
    }

    // 5: Gravity Inverter
    if (bits & (1 << 5)) != 0 {
        let mut st = STATE.lock().unwrap();
        if tick_10hz {
            st.floaters.retain(|&e| entity_exists(e));
            for (e, _, is_ped) in gather_nearby(28.0, true, true) {
                if st.floaters.len() >= 48 {
                    break;
                }
                if !st.floaters.contains(&e) {
                    native(SET_ENTITY_HAS_GRAVITY, &[e[0], e[1], 0]);
                    if is_ped {
                        native(SET_PED_CAN_RAGDOLL, &[e[0], e[1], 1]);
                    }
                    push_entity(e, 0.0, 0.0, 6.0);
                    st.floaters.push(e);
                }
            }
        }
        for &e in &st.floaters {
            if let Some(p) = entity_coords(e) {
                let vz = if p[2] >= me_pos[2] + 15.0 { 0.0 } else { 4.5 };
                let vel = v3([0.0, 0.0, vz]);
                native(SET_ENTITY_VELOCITY, &[e[0], e[1], vel[0], vel[1]]);
            }
        }
    }

    // 10: Tornado (vortex funnel spinning entities upward)
    if (bits & (1 << 10)) != 0 {
        let mut st = STATE.lock().unwrap();
        st.tornado_ang += 0.06;
        let center = *st.tornado_pos.get_or_insert([me_pos[0] + 18.0, me_pos[1], me_pos[2]]);
        let nx = center[0] + st.tornado_ang.cos() * 0.25;
        let ny = center[1] + st.tornado_ang.sin() * 0.25;
        st.tornado_pos = Some([nx, ny, me_pos[2]]);
        drop(st);
        if tick_10hz {
            for (e, pos, _) in gather_nearby(36.0, true, true) {
                let dx = pos[0] - nx;
                let dy = pos[1] - ny;
                let dist = dx.hypot(dy).max(0.5);
                if dist < 24.0 {
                    let tx = -dy / dist;
                    let ty = dx / dist;
                    let pull = -10.0 * (1.0 - dist / 24.0);
                    let spin = 18.0;
                    let lift = if pos[2] > me_pos[2] + 22.0 { -4.0 } else { 14.0 };
                    push_entity(e, (dx / dist) * pull + tx * spin, (dy / dist) * pull + ty * spin, lift);
                }
            }
        }
    }

    // 11: Black Hole (pulls everything to aimed point, swallows core)
    if (bits & (1 << 11)) != 0 && tick_10hz {
        if let Some(from) = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r))
            && let Some(rot) = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| to_v3(&r))
        {
            let dir = rot_to_dir(rot);
            let bh = [from[0] + dir[0] * 26.0, from[1] + dir[1] * 26.0, from[2] + dir[2] * 26.0];
            for (e, pos, _) in gather_nearby(45.0, true, true) {
                let (dx, dy, dz) = (bh[0] - pos[0], bh[1] - pos[1], bh[2] - pos[2]);
                let d = (dx * dx + dy * dy + dz * dz).sqrt().max(0.1);
                if d < 2.2 {
                    let mut del = e;
                    native(DELETE_ENTITY, &[del.as_mut_ptr() as u64]);
                } else if d < 35.0 {
                    let k = 28.0 / d;
                    push_entity(e, dx * k, dy * k, dz * k);
                }
            }
        }
    }

    // 12: Telekinesis (hold aimed entity in front of camera; shoot to launch)
    if (bits & (1 << 12)) != 0 {
        let mut st = STATE.lock().unwrap();
        if st.tk_held.is_some_and(|e| !entity_exists(e)) {
            st.tk_held = None;
        }
        if st.tk_held.is_none() && tick_10hz {
            if let Some((_, ent)) = cam_raycast(55.0, ped)
                && entity_exists(ent)
                && ent != ped
                && Some(ent) != player_vehicle(ped)
            {
                st.tk_held = Some(ent);
            }
        }
        if let Some(ent) = st.tk_held
            && let Some(from) = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r))
            && let Some(rot) = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| to_v3(&r))
        {
            let dir = rot_to_dir(rot);
            if native(IS_PED_SHOOTING, &ped).is_some_and(|r| r[0] & 0xff != 0) {
                let vel = v3([dir[0] * 65.0, dir[1] * 65.0, dir[2] * 65.0 + 6.0]);
                native(SET_ENTITY_VELOCITY, &[ent[0], ent[1], vel[0], vel[1]]);
                st.tk_held = None;
            } else if let Some(cur) = entity_coords(ent) {
                let tgt = [from[0] + dir[0] * 10.0, from[1] + dir[1] * 10.0, from[2] + dir[2] * 10.0];
                let vel = v3([(tgt[0] - cur[0]) * 8.0, (tgt[1] - cur[1]) * 8.0, (tgt[2] - cur[2]) * 8.0]);
                native(SET_ENTITY_VELOCITY, &[ent[0], ent[1], vel[0], vel[1]]);
            }
        }
    }

    // 13: Fire Trail
    if (bits & (1 << 13)) != 0 && now_ms.saturating_sub(LAST_TRAIL_MS.load(Ordering::Relaxed)) >= 220 {
        LAST_TRAIL_MS.store(now_ms, Ordering::Relaxed);
        let fw = native(GET_ENTITY_FORWARD_VECTOR, &ped).map(|r| to_v3(&r)).unwrap_or([0.0, 1.0, 0.0]);
        let fp = v3([me_pos[0] - fw[0] * 2.2, me_pos[1] - fw[1] * 2.2, me_pos[2] - 0.8]);
        native(START_SCRIPT_FIRE, &[fp[0], fp[1], f(10.0), 0, f(1.0), 0]);
    }

    // 14: Super Punch
    if (bits & (1 << 14)) != 0 && tick_10hz && native(IS_PED_IN_MELEE_COMBAT, &ped).is_some_and(|r| r[0] & 0xff != 0) {
        let fw = native(GET_ENTITY_FORWARD_VECTOR, &ped).map(|r| to_v3(&r)).unwrap_or([0.0, 1.0, 0.0]);
        for (e, pos, _) in gather_nearby(4.5, true, true) {
            let dx = pos[0] - me_pos[0];
            let dy = pos[1] - me_pos[1];
            if dx * fw[0] + dy * fw[1] > 0.0 {
                push_entity(e, fw[0] * 48.0, fw[1] * 48.0, 14.0);
            }
        }
    }

    // 15: Ignition Touch
    if (bits & (1 << 15)) != 0 && tick_10hz {
        for (e, _, is_ped) in gather_nearby(3.2, true, false) {
            if is_ped {
                native(START_ENTITY_FIRE, &e);
            }
        }
    }

    // 16: Chain Explosions
    if (bits & (1 << 16)) != 0 && tick_10hz {
        let vehs = gather_nearby(35.0, false, true);
        for &(v, pos, _) in &vehs {
            let hp = native(crate::scriptthread::GET_VEHICLE_ENGINE_HEALTH, &v).map_or(1000.0, |r| f32::from_bits(r[0] as u32));
            if hp < 200.0 {
                for &(other, opos, _) in &vehs {
                    if other != v && (opos[0] - pos[0]).hypot(opos[1] - pos[1]) < 10.0 {
                        let vo = v3(opos);
                        native(ADD_EXPLOSION, &[vo[0], vo[1], 2, f(1.0), 1, 0, f(0.5)]);
                    }
                }
            }
        }
    }

    // 17: Zombie Mode
    if (bits & (1 << 17)) != 0 && tick_10hz {
        for (e, _, is_ped) in gather_nearby(30.0, true, false) {
            if is_ped {
                native(SET_PED_COMBAT_ATTRIBUTES, &[e[0], e[1], 46, 1]);
                native(TASK_COMBAT_PED, &[e[0], e[1], ped[0], ped[1], 0, 16]);
            }
        }
    }

    // 22: Earthquake
    if (bits & (1 << 22)) != 0 && tick_10hz {
        let name = b"SMALL_EXPLOSION_SHAKE\0";
        native(SHAKE_GAMEPLAY_CAM, &[name.as_ptr() as u64, f(0.45)]);
        let mut st = STATE.lock().unwrap();
        let rx = (next_rand(&mut st) - 0.5) * 10.0;
        let ry = (next_rand(&mut st) - 0.5) * 10.0;
        drop(st);
        for (e, _, is_ped) in gather_nearby(32.0, true, true) {
            push_entity(e, rx, ry, if is_ped { 3.0 } else { 5.5 });
        }
    }

    // 23: Low-Gravity Cars
    if (bits & (1 << 23)) != 0 && tick_10hz {
        let mut st = STATE.lock().unwrap();
        st.low_grav_vehs.retain(|&e| entity_exists(e));
        for (v, _, _) in gather_nearby(40.0, false, true) {
            if !st.low_grav_vehs.contains(&v) && st.low_grav_vehs.len() < 40 {
                native(SET_VEHICLE_GRAVITY, &[v[0], v[1], 0]);
                st.low_grav_vehs.push(v);
            }
            push_entity(v, 0.0, 0.0, -0.35);
        }
    }

    // Periodic Rain / Meteor Shower (7, 8, 9) every 750ms
    let rain_bits = bits & ((1 << 7) | (1 << 8) | (1 << 9));
    if rain_bits != 0 && now_ms.saturating_sub(LAST_RAIN_MS.load(Ordering::Relaxed)) >= 750 {
        LAST_RAIN_MS.store(now_ms, Ordering::Relaxed);
        let mut st = STATE.lock().unwrap();
        let ang = next_rand(&mut st) * std::f32::consts::TAU;
        let dist = 12.0 + next_rand(&mut st) * 28.0;
        let (rx, ry) = (me_pos[0] + ang.cos() * dist, me_pos[1] + ang.sin() * dist);
        if (bits & (1 << 9)) != 0 {
            let va = v3([rx, ry, me_pos[2]]);
            native(ADD_EXPLOSION, &[va[0], va[1], 2, f(1.6), 1, 0, f(1.0)]);
        }
        if (bits & (1 << 7)) != 0 && st.pending_spawns.len() < 4 {
            st.pending_spawns.push((1, [rx, ry, me_pos[2] + 38.0], [0.0, 0.0, -10.0]));
        }
        if (bits & (1 << 8)) != 0 && st.pending_spawns.len() < 4 {
            st.pending_spawns.push((2, [rx, ry, me_pos[2] + 24.0], [0.0, 0.0, -4.0]));
        }
    }

    // Gun toys: Vehicle Gun (6), Freeze Gun (18), Gravity Gun (19), Ragdoll Gun (20), Money Gun (21)
    let gun_bits = bits & ((1 << 6) | (1 << 18) | (1 << 19) | (1 << 20) | (1 << 21));
    if gun_bits != 0
        && now_ms.saturating_sub(LAST_GUN_MS.load(Ordering::Relaxed)) >= 140
        && native(IS_PED_SHOOTING, &ped).is_some_and(|r| r[0] & 0xff != 0)
    {
        LAST_GUN_MS.store(now_ms, Ordering::Relaxed);
        if (bits & (1 << 6)) != 0
            && let Some(from) = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r))
            && let Some(rot) = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| to_v3(&r))
        {
            let dir = rot_to_dir(rot);
            let mut st = STATE.lock().unwrap();
            if st.pending_spawns.len() < 4 {
                st.pending_spawns.push((
                    0,
                    [from[0] + dir[0] * 7.0, from[1] + dir[1] * 7.0, from[2] + dir[2] * 7.0],
                    [dir[0] * 75.0, dir[1] * 75.0, dir[2] * 75.0],
                ));
            }
        }
        if let Some((at, ent)) = cam_raycast(300.0, ped) {
            if (bits & (1 << 18)) != 0 && entity_exists(ent) && ent != ped {
                let mut st = STATE.lock().unwrap();
                if let Some(pos) = st.frozen.iter().position(|&x| x == ent) {
                    st.frozen.remove(pos);
                    native(FREEZE_ENTITY_POSITION, &[ent[0], ent[1], 0]);
                } else {
                    st.frozen.push(ent);
                    native(FREEZE_ENTITY_POSITION, &[ent[0], ent[1], 1]);
                }
            }
            if (bits & (1 << 19)) != 0 && entity_exists(ent) && ent != ped {
                native(SET_ENTITY_HAS_GRAVITY, &[ent[0], ent[1], 0]);
                push_entity(ent, 0.0, 0.0, 9.0);
            }
            if (bits & (1 << 20)) != 0
                && entity_exists(ent)
                && ent != ped
                && native(IS_ENTITY_A_PED, &ent).is_some_and(|r| r[0] & 0xff != 0)
            {
                native(SET_PED_CAN_RAGDOLL, &[ent[0], ent[1], 1]);
                push_entity(ent, 0.0, 0.0, 8.0);
            }
            if (bits & (1 << 21)) != 0 {
                let mut st = STATE.lock().unwrap();
                if st.pending_spawns.len() < 4 {
                    st.pending_spawns.push((3, [at[0], at[1], at[2] + 0.4], [0.0; 3]));
                }
            }
        }
    }
}

/// Runs on the worker thread to fulfill queued spawns from Vehicle Gun, Car Rain, Ped Rain & Money Gun!
pub fn drain_worker(g: &Game) {
    let job = {
        let mut st = STATE.lock().unwrap();
        if st.pending_spawns.is_empty() { None } else { Some(st.pending_spawns.remove(0)) }
    };
    let Some((kind, pos, vel)) = job else { return };
    match kind {
        0 | 1 => {
            // Vehicle Gun / Car Rain: pick a random vehicle from loaded catalog
            let vehs = crate::menu::vehicle_entries_snapshot();
            if vehs.is_empty() {
                return;
            }
            let idx = (crate::spawn::random() as usize) % vehs.len();
            let (_, _, _, hash, _) = vehs[idx];
            if let Some(model) = crate::spawn::model_by_hash(g, hash)
                && let Some(ent) = crate::spawn::spawn_vehicle_real(g, model, pos, [vel[0], vel[1]])
            {
                let h = crate::scriptthread::handle_of(g.base, ent);
                if h != [0, 0] {
                    crate::scriptthread::call(move || {
                        let vv = v3(vel);
                        native(SET_ENTITY_VELOCITY, &[h[0], h[1], vv[0], vv[1]]);
                    });
                }
            }
        }
        2 => {
            // Ped Rain: spawn a random nearby ped
            let _ = crate::people::spawn(g);
        }
        3 => {
            // Money Gun: spawn cash prop at hit position (falls back to prop_cash_pile_01)
            let hash = crate::catalog_extra::model_key_64("prop_cash_pile_01");
            if let Some(model) = crate::spawn::model_by_hash(g, hash) {
                let _ = crate::spawn::spawn_centered(g, model, [pos[0], pos[1]], pos[2], [0.0, 1.0]);
            }
        }
        _ => {}
    }
}

pub fn reset_all() {
    TOGGLE_BITS.store(0, Ordering::Relaxed);
    SLAM_ACTIVE.store(false, Ordering::Relaxed);
    let (fl, fr, lg) = {
        let mut st = STATE.lock().unwrap();
        st.tk_held = None;
        st.tornado_pos = None;
        st.pending_spawns.clear();
        (
            std::mem::take(&mut st.floaters),
            std::mem::take(&mut st.frozen),
            std::mem::take(&mut st.low_grav_vehs),
        )
    };
    crate::scriptthread::call(move || {
        for e in fl {
            if entity_exists(e) {
                native(SET_ENTITY_HAS_GRAVITY, &[e[0], e[1], 1]);
            }
        }
        for e in fr {
            if entity_exists(e) {
                native(FREEZE_ENTITY_POSITION, &[e[0], e[1], 0]);
            }
        }
        for e in lg {
            if entity_exists(e) {
                native(SET_VEHICLE_GRAVITY, &[e[0], e[1], 1]);
            }
        }
    });
}
