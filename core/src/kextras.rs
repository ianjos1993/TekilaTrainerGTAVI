// Tekila Trainer — Kerosene-inspired Player, Weapons, Vehicle Pro, World, Director, Saved Vehicles & Keybinds.
// Built on worldsmith by worldsmithh (GPL-3.0-or-later) with methods researched/ported from
// Kerosene by ACDevkit and contributors (MIT), VISE (MIT), gta6master (MIT), and ScriptHook VI NativeDB (CC BY 4.0).
// See NOTICE.md for full attribution.

use crate::locate::Game;
use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, SET_ENTITY_COORDS, native, to_v3, v3};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

// --- Verified GTA VI 1.0.2.1 Native Hashes ---
const APPLY_FORCE_TO_ENTITY: u64 = 0xCCC0_F63B_0EA1_70A2;
const APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS: u64 = 0xACCB_24C8_CE25_8313;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const GET_ENTITY_SPEED_VECTOR: u64 = 0x95BE_623A_0D24_F67E;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;
const GET_ENTITY_UPRIGHT_VALUE: u64 = 0xAE9F_3C41_A9C6_7419;
const GET_ENTITY_SPEED: u64 = 0x5ACC_207E_0494_5AEF;
const IS_ENTITY_IN_AIR: u64 = 0xB68D_FF49_7791_C813;
const IS_ENTITY_IN_WATER: u64 = 0x53BB_98DC_221A_3EDA;
const IS_ENTITY_A_PED: u64 = 0xD225_B15A_307E_896E;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const SET_ENTITY_VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03;
const DELETE_ENTITY: u64 = 0x42E6_5B68_B32C_7387;
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;

const IS_PED_JUMPING: u64 = 0xFF5F_4068_3125_43A6;
const IS_PED_FALLING: u64 = 0x0E3B_205C_046D_5EFD;
const IS_PED_ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const IS_PED_SPRINTING: u64 = 0xD3F0_3E97_A81B_A832;
const IS_PED_RUNNING: u64 = 0xE890_D75D_3AD7_9003;
const IS_PED_WALKING: u64 = 0xD464_F8E5_21B3_E7B4;
const IS_PED_SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7;
const SET_PED_MOVE_RATE_OVERRIDE: u64 = 0x5AF5_C62E_F7A4_07F0;
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT: u64 = 0x16F5_45DA_2066_C11A;
const SET_RAGDOLL_BLOCKING_FLAGS: u64 = 0x988D_727B_D996_A138;
const CLEAR_PED_TASKS_IMMEDIATELY: u64 = 0x834C_DF67_555C_B075;

const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const MODIFY_VEHICLE_TOP_SPEED: u64 = 0x8B35_3295_CA52_6C73;
const SET_VEHICLE_CHEAT_POWER_INCREASE: u64 = 0xAD41_E5E7_3182_066B;
const GET_CONTROL_UNBOUND_NORMAL: u64 = 0x13AD_F63A_A47B_2F63;
const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
const CLEAR_VEHICLE_IMMOBILIZER_1: u64 = 0xE0EF_4FFB_6A7C_23C7;
const CLEAR_VEHICLE_IMMOBILIZER_2: u64 = 0xEF71_85CF_3B34_C7C6;

const INPUT_VEH_BRAKE: u64 = 0x6E1F_639B;
const INPUT_VEH_CAR_BRAKE: u64 = 0xD188_7B3F;
const INPUT_VEH_HANDBRAKE: u64 = 0x65D2_4C98;

const START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE: u64 = 0x5CE1_AA79_C886_F927;
const GET_SHAPE_TEST_RESULT: u64 = 0xAEF7_04E2_1217_5383;
const GET_GAMEPLAY_CAM_COORD: u64 = 0xF467_A691_A6AC_DFDF;
const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
const ADD_EXPLOSION: u64 = 0x6256_DACF_8290_A709;
const START_SCRIPT_FIRE: u64 = 0xFBAFC777_947C_9E81;

const SET_GRAVITY_LEVEL: u64 = 0x469B_4D71_49A5_CD26;
const GET_GAME_TIMER: u64 = 0x582C_0998_B098_1713;
const SET_MINIMAP_FOW_REVEAL_COORDINATE: u64 = 0xA991_3491_8CCB_7BFD;
const SET_MINIMAP_FOW_SHOULD_UPDATE: u64 = 0x0815_AC2C_9CD5_5EF4;

#[inline]
fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

#[inline]
fn is_pt() -> bool {
    crate::lang::code().starts_with("pt")
}

pub fn rot_to_dir(rot_deg: [f32; 3]) -> [f32; 3] {
    let rx = rot_deg[0].to_radians();
    let rz = rot_deg[2].to_radians();
    let cx = rx.cos();
    [-rz.sin() * cx, rz.cos() * cx, rx.sin()]
}

/// Shared camera raycast helper used by Impact Guns, One-Hit Kill, Sandbox Guns, and Spooner.
pub fn cam_raycast(max_dist: f32, ignore: [u64; 2]) -> Option<([f32; 3], [u64; 2])> {
    let from = to_v3(&native(GET_GAMEPLAY_CAM_COORD, &[])?);
    let rot = to_v3(&native(GET_GAMEPLAY_CAM_ROT, &[2])?);
    let dir = rot_to_dir(rot);
    let to = [from[0] + dir[0] * max_dist, from[1] + dir[1] * max_dist, from[2] + dir[2] * max_dist];
    let vf = v3(from);
    let vt = v3(to);
    let handle = native(
        START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE,
        &[vf[0], vf[1], vt[0], vt[1], u64::MAX, ignore[0], ignore[1], 7],
    )?[0];
    let mut hit = [0u64; 2];
    let mut end = [0u64; 2];
    let mut norm = [0u64; 2];
    let mut ent = [0u64; 2];
    let st = native(
        GET_SHAPE_TEST_RESULT,
        &[
            handle,
            hit.as_mut_ptr() as u64,
            end.as_mut_ptr() as u64,
            norm.as_mut_ptr() as u64,
            ent.as_mut_ptr() as u64,
            0,
        ],
    )?[0] as u32;
    if st != 2 || (hit[0] & 0xff) == 0 {
        return None;
    }
    Some((to_v3(&end), ent))
}

pub fn player_ped() -> Option<[u64; 2]> {
    let r = native(PLAYER_PED_ID, &[])?;
    (r[0] != 0 || r[1] != 0).then_some([r[0], r[1]])
}

pub fn player_vehicle(ped: [u64; 2]) -> Option<[u64; 2]> {
    let r = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])?;
    (r[0] != 0).then_some([r[0], r[1]])
}

pub fn entity_coords(e: [u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[e[0], e[1], 0]).map(|r| to_v3(&r))
}

pub fn entity_exists(e: [u64; 2]) -> bool {
    (e[0] != 0 || e[1] != 0) && native(DOES_ENTITY_EXIST, &e).is_some_and(|r| r[0] & 0xff != 0)
}

// ============================================================================
// 1. State Atomics & Sliders (Player, Weapons, Vehicles, World, Director)
// ============================================================================

pub static SUPER_JUMP_IDX: AtomicUsize = AtomicUsize::new(0);
const SUPER_JUMP_HEIGHTS: [f32; 5] = [0.0, 10.0, 20.0, 30.0, 50.0];

pub static RUN_SPEED_IDX: AtomicUsize = AtomicUsize::new(0);
const RUN_SPEED_MULTS: [f32; 6] = [1.0, 1.5, 2.0, 3.0, 4.0, 5.0];

pub static ONE_HIT_KILL: AtomicBool = AtomicBool::new(false);

pub static IMPACT_GUN_IDX: AtomicUsize = AtomicUsize::new(0);
const IMPACT_GUN_COUNT: usize = 6; // 0 Off, 1 Explosive, 2 Incendiary, 3 Teleport, 4 Delete, 5 Force
pub static EXPLOSION_TYPE: AtomicUsize = AtomicUsize::new(2); // 0..=80
pub static EXPLOSION_SIZE_IDX: AtomicUsize = AtomicUsize::new(1); // 0.5, 1.0, 2.0, 3.0, 5.0
const EXPLOSION_SIZES: [f32; 5] = [0.5, 1.0, 2.0, 3.0, 5.0];
pub static EXPLOSION_SOUND: AtomicBool = AtomicBool::new(true);

pub static VEH_JUMP_IDX: AtomicUsize = AtomicUsize::new(1); // default 5 m
const VEH_JUMP_HEIGHTS: [f32; 4] = [3.0, 5.0, 7.0, 10.0];

pub static VEH_GRIP_IDX: AtomicUsize = AtomicUsize::new(0);
const VEH_GRIP_MULTS: [f32; 6] = [1.0, 1.5, 2.0, 3.0, 4.0, 5.0];

pub static VEH_BRAKE_IDX: AtomicUsize = AtomicUsize::new(0);
const VEH_BRAKE_MULTS: [f32; 6] = [1.0, 2.0, 3.0, 5.0, 10.0, 0.0]; // 0.0 = Instant

pub static VEH_POWER_IDX: AtomicUsize = AtomicUsize::new(0);
const VEH_POWER_PCTS: [f32; 5] = [0.0, 50.0, 100.0, 200.0, 500.0];
/// Per-frame engine torque multiplier passed to `SET_VEHICLE_CHEAT_POWER_INCREASE` (game adds to 1.0).
const VEH_POWER_MULTS: [f32; 5] = [1.0, 1.75, 2.5, 4.0, 8.0];
/// Clamped top-speed bonus (0..=100%) accepted by `MODIFY_VEHICLE_TOP_SPEED` on build 1.0.2.1.
const VEH_TOP_SPEED_PCTS: [f32; 5] = [0.0, 25.0, 50.0, 75.0, 100.0];

const STOCK_BRAKE_MPS2: f32 = 12.0;

#[derive(Clone, Copy, Default)]
struct PowerOverrideState {
    veh: [u64; 2],
    active: bool,
    top_speed_pct: i32,
}

static POWER_STATE: Mutex<PowerOverrideState> = Mutex::new(PowerOverrideState {
    veh: [0, 0],
    active: false,
    top_speed_pct: 0,
});

/// Computes damped lateral slip velocity when Grip > 1x so cornering feels planted even at city speeds.
fn compute_grip_velocity(vel: [f32; 3], fwd: [f32; 3], mult: f32, dt: f32) -> Option<[f32; 3]> {
    if mult <= 1.01 || dt <= 0.0 {
        return None;
    }
    let fn_len = fwd[0].hypot(fwd[1]);
    if fn_len < 0.05 {
        return None;
    }
    let (fx, fy) = (fwd[0] / fn_len, fwd[1] / fn_len);
    let ahead = vel[0] * fx + vel[1] * fy;
    if ahead < 1.5 {
        return None;
    }
    let lat_x = vel[0] - fx * ahead;
    let lat_y = vel[1] - fy * ahead;
    let lat_spd = lat_x.hypot(lat_y);
    if lat_spd < 0.35 {
        return None;
    }
    let damp = ((mult - 1.0) * 1.8 * dt).clamp(0.0, 0.55);
    Some([vel[0] - lat_x * damp, vel[1] - lat_y * damp, vel[2]])
}

/// Computes velocity retention factor for Brake Power (`mult == 0.0` => instant stop).
fn compute_brake_keep(ground: f32, mult: f32, dt: f32) -> f32 {
    if mult <= 0.0 || ground <= 0.0 {
        return 0.0;
    }
    let dv = (mult - 1.0) * STOCK_BRAKE_MPS2 * dt.clamp(0.0, 0.1);
    (ground - dv).max(0.0) / ground
}

fn control_pressed(hash: u64) -> bool {
    native(GET_CONTROL_UNBOUND_NORMAL, &[0, hash])
        .map(|r| f32::from_bits(r[0] as u32))
        .is_some_and(|v| v.is_finite() && v > 0.20)
}

fn clear_power_override(st: &mut PowerOverrideState) {
    if (st.active || st.top_speed_pct != 0) && entity_exists(st.veh) {
        native(SET_VEHICLE_CHEAT_POWER_INCREASE, &[st.veh[0], st.veh[1], f(0.0)]);
        native(MODIFY_VEHICLE_TOP_SPEED, &[st.veh[0], st.veh[1], f(0.0)]);
    }
    *st = PowerOverrideState::default();
}

pub static WORLD_GRAVITY_IDX: AtomicUsize = AtomicUsize::new(0);
pub static GHOST_OBSERVER: AtomicBool = AtomicBool::new(false);
pub static CLEAN_RECORDING: AtomicBool = AtomicBool::new(false);
pub static NO_KEY_AUTO: AtomicBool = AtomicBool::new(false);

pub fn super_jump_label() -> String {
    let i = SUPER_JUMP_IDX.load(Ordering::Relaxed) % SUPER_JUMP_HEIGHTS.len();
    let v = if i == 0 {
        if is_pt() { "Desligado".into() } else { "Off".into() }
    } else {
        format!("{:.0} m", SUPER_JUMP_HEIGHTS[i])
    };
    format!("{}: {v}", if is_pt() { "Super pulo" } else { "Super Jump" })
}

pub fn step_super_jump(fwd: bool) -> String {
    let n = SUPER_JUMP_HEIGHTS.len();
    let cur = SUPER_JUMP_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    SUPER_JUMP_IDX.store(next, Ordering::Relaxed);
    super_jump_label()
}

pub fn run_speed_label() -> String {
    let i = RUN_SPEED_IDX.load(Ordering::Relaxed) % RUN_SPEED_MULTS.len();
    let v = if i == 0 {
        if is_pt() { "Normal (1x)".into() } else { "Stock (1x)".into() }
    } else {
        format!("{}x", RUN_SPEED_MULTS[i])
    };
    format!("{}: {v}", if is_pt() { "Velocidade corrida" } else { "Run speed" })
}

pub fn step_run_speed(fwd: bool) -> String {
    let n = RUN_SPEED_MULTS.len();
    let cur = RUN_SPEED_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    RUN_SPEED_IDX.store(next, Ordering::Relaxed);
    run_speed_label()
}

pub fn impact_gun_label() -> String {
    let i = IMPACT_GUN_IDX.load(Ordering::Relaxed) % IMPACT_GUN_COUNT;
    let pt = is_pt();
    let v = match i {
        0 => if pt { "Desligado" } else { "Off" },
        1 => if pt { "Explosiva" } else { "Explosive" },
        2 => if pt { "Incendiária" } else { "Incendiary" },
        3 => if pt { "Arma Teleporte" } else { "Teleport Gun" },
        4 => if pt { "Arma Deletar" } else { "Delete Gun" },
        _ => if pt { "Arma de Força" } else { "Force Gun" },
    };
    format!("{}: {v}", if pt { "Munição especial" } else { "Impact Gun" })
}

pub fn step_impact_gun(fwd: bool) -> String {
    let cur = IMPACT_GUN_IDX.load(Ordering::Relaxed) % IMPACT_GUN_COUNT;
    let next = if fwd { (cur + 1) % IMPACT_GUN_COUNT } else { (cur + IMPACT_GUN_COUNT - 1) % IMPACT_GUN_COUNT };
    IMPACT_GUN_IDX.store(next, Ordering::Relaxed);
    impact_gun_label()
}

pub fn toggle_one_hit() -> String {
    let on = !ONE_HIT_KILL.load(Ordering::Relaxed);
    ONE_HIT_KILL.store(on, Ordering::Relaxed);
    format!(
        "{}: {}",
        if is_pt() { "Morte em 1 tiro" } else { "One-Hit Kill" },
        if on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
    )
}

pub fn explosion_type_label() -> String {
    let t = EXPLOSION_TYPE.load(Ordering::Relaxed) % 81;
    format!("{}: #{t}", if is_pt() { "Tipo da explosão" } else { "Explosion type" })
}

pub fn step_explosion_type(fwd: bool) -> String {
    let cur = EXPLOSION_TYPE.load(Ordering::Relaxed) % 81;
    let next = if fwd { (cur + 1) % 81 } else { (cur + 80) % 81 };
    EXPLOSION_TYPE.store(next, Ordering::Relaxed);
    explosion_type_label()
}

pub fn explosion_size_label() -> String {
    let i = EXPLOSION_SIZE_IDX.load(Ordering::Relaxed) % EXPLOSION_SIZES.len();
    format!("{}: {:.1}x", if is_pt() { "Tamanho da explosão" } else { "Explosion size" }, EXPLOSION_SIZES[i])
}

pub fn step_explosion_size(fwd: bool) -> String {
    let n = EXPLOSION_SIZES.len();
    let cur = EXPLOSION_SIZE_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    EXPLOSION_SIZE_IDX.store(next, Ordering::Relaxed);
    explosion_size_label()
}

pub fn toggle_explosion_sound() -> String {
    let on = !EXPLOSION_SOUND.load(Ordering::Relaxed);
    EXPLOSION_SOUND.store(on, Ordering::Relaxed);
    format!(
        "{}: {}",
        if is_pt() { "Som da explosão" } else { "Explosion sound" },
        if on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
    )
}

pub fn veh_jump_height_label() -> String {
    let i = VEH_JUMP_IDX.load(Ordering::Relaxed) % VEH_JUMP_HEIGHTS.len();
    format!("{}: {:.0} m", if is_pt() { "Altura pulo veículo" } else { "Vehicle Jump height" }, VEH_JUMP_HEIGHTS[i])
}

pub fn step_veh_jump_height(fwd: bool) -> String {
    let n = VEH_JUMP_HEIGHTS.len();
    let cur = VEH_JUMP_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    VEH_JUMP_IDX.store(next, Ordering::Relaxed);
    veh_jump_height_label()
}

pub fn veh_grip_label() -> String {
    let i = VEH_GRIP_IDX.load(Ordering::Relaxed) % VEH_GRIP_MULTS.len();
    let v = if i == 0 {
        if is_pt() { "Padrão (1x)".into() } else { "Stock (1x)".into() }
    } else {
        format!("{}x", VEH_GRIP_MULTS[i])
    };
    format!("{}: {v}", if is_pt() { "Aderência (Grip)" } else { "Vehicle Grip" })
}

pub fn step_veh_grip(fwd: bool) -> String {
    let n = VEH_GRIP_MULTS.len();
    let cur = VEH_GRIP_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    VEH_GRIP_IDX.store(next, Ordering::Relaxed);
    veh_grip_label()
}

pub fn veh_brake_label() -> String {
    let i = VEH_BRAKE_IDX.load(Ordering::Relaxed) % VEH_BRAKE_MULTS.len();
    let pt = is_pt();
    let v = match i {
        0 => if pt { "Padrão" } else { "Stock" },
        1 => "2x",
        2 => "3x",
        3 => "5x",
        4 => "10x",
        _ => if pt { "Instantâneo" } else { "Instant" },
    };
    format!("{}: {v}", if pt { "Potência de freio" } else { "Brake Power" })
}

pub fn step_veh_brake(fwd: bool) -> String {
    let n = VEH_BRAKE_MULTS.len();
    let cur = VEH_BRAKE_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    VEH_BRAKE_IDX.store(next, Ordering::Relaxed);
    veh_brake_label()
}

pub fn veh_power_label() -> String {
    let i = VEH_POWER_IDX.load(Ordering::Relaxed) % VEH_POWER_PCTS.len();
    let v = if i == 0 {
        if is_pt() { "Padrão".into() } else { "Stock".into() }
    } else {
        format!("+{:.0}%", VEH_POWER_PCTS[i])
    };
    format!("{}: {v}", if is_pt() { "Potência / Vel. Máx." } else { "Top Speed Boost" })
}

pub fn step_veh_power(fwd: bool) -> String {
    let n = VEH_POWER_PCTS.len();
    let cur = VEH_POWER_IDX.load(Ordering::Relaxed) % n;
    let next = if fwd { (cur + 1) % n } else { (cur + n - 1) % n };
    VEH_POWER_IDX.store(next, Ordering::Relaxed);
    veh_power_label()
}

pub fn gravity_label() -> String {
    let i = WORLD_GRAVITY_IDX.load(Ordering::Relaxed) % 4;
    let pt = is_pt();
    let v = match i {
        0 => "Normal",
        1 => if pt { "Baixa" } else { "Low" },
        2 => if pt { "Lunar" } else { "Moon" },
        _ => if pt { "Zero" } else { "Zero" },
    };
    format!("{}: {v}", if pt { "Gravidade do mundo" } else { "World Gravity" })
}

pub fn step_gravity(fwd: bool) -> String {
    let cur = WORLD_GRAVITY_IDX.load(Ordering::Relaxed) % 4;
    let next = if fwd { (cur + 1) % 4 } else { (cur + 3) % 4 };
    WORLD_GRAVITY_IDX.store(next, Ordering::Relaxed);
    crate::scriptthread::call(move || {
        native(SET_GRAVITY_LEVEL, &[next as u64]);
    });
    gravity_label()
}

pub fn toggle_ghost_observer() -> String {
    let on = !GHOST_OBSERVER.load(Ordering::Relaxed);
    GHOST_OBSERVER.store(on, Ordering::Relaxed);
    // Sync freecam toggle (35) and visibility
    if on != crate::toggles::is_on(35) {
        let _ = crate::toggles::toggle(35);
    }
    crate::scriptthread::call(move || {
        if let Some(p) = player_ped() {
            native(SET_ENTITY_VISIBLE, &[p[0], p[1], u64::from(!on), 0]);
        }
    });
    format!(
        "{}: {}",
        if is_pt() { "Observador Fantasma" } else { "Ghost Observer" },
        if on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
    )
}

pub fn toggle_clean_recording() -> String {
    let on = !CLEAN_RECORDING.load(Ordering::Relaxed);
    CLEAN_RECORDING.store(on, Ordering::Relaxed);
    // Synchronize Hide HUD (36) + Hide Prompts (44)
    if on != crate::toggles::is_on(36) {
        let _ = crate::toggles::toggle(36);
    }
    if on != crate::toggles::is_on(crate::toggles::HIDE_PROMPTS) {
        let _ = crate::toggles::toggle(crate::toggles::HIDE_PROMPTS);
    }
    format!(
        "{}: {}",
        if is_pt() { "Modo Gravação Limpa" } else { "Clean Recording Mode" },
        if on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
    )
}

pub fn toggle_no_key() -> String {
    let on = !NO_KEY_AUTO.load(Ordering::Relaxed);
    NO_KEY_AUTO.store(on, Ordering::Relaxed);
    if on {
        let _ = unlock_nearest_vehicle();
    }
    format!(
        "{}: {}",
        if is_pt() { "Sem chave (destravar tudo)" } else { "No Key Needed" },
        if on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
    )
}

// ============================================================================
// 2. Instant Actions: Vehicle Jump, Unlock No Key, Reveal Map, BuckMe Deposit
// ============================================================================

struct VJumpTrack {
    active: bool,
    veh: [u64; 2],
    t0: Option<Instant>,
    want: f32,
    added: f32,
    rose: bool,
}

static VJUMP: Mutex<VJumpTrack> = Mutex::new(VJumpTrack {
    active: false,
    veh: [0, 0],
    t0: None,
    want: 0.0,
    added: 0.0,
    rose: false,
});

pub fn vehicle_jump() -> String {
    let h = VEH_JUMP_HEIGHTS[VEH_JUMP_IDX.load(Ordering::Relaxed) % VEH_JUMP_HEIGHTS.len()];
    let res = crate::scriptthread::call(move || {
        let Some(p) = player_ped() else { return Err("no player") };
        let Some(v) = player_vehicle(p) else { return Err("no vehicle") };
        if native(IS_ENTITY_IN_AIR, &v).is_some_and(|r| r[0] & 0xff != 0) {
            return Err("in air");
        }
        let want = (2.0 * 9.81 * h).sqrt();
        let impulse = v3([0.0, 0.0, want]);
        native(
            APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS,
            &[v[0], v[1], 1, impulse[0], impulse[1], 0, 0, 1, 0],
        );
        if let Ok(mut st) = VJUMP.lock() {
            *st = VJumpTrack {
                active: true,
                veh: v,
                t0: Some(Instant::now()),
                want,
                added: 0.0,
                rose: false,
            };
        }
        Ok(())
    });
    match res {
        Some(Ok(())) => if is_pt() { format!("Pulo no veículo ({h:.0} m)!") } else { format!("Vehicle Jump ({h:.0} m)!") },
        Some(Err("no vehicle")) => if is_pt() { "Entre em um veículo primeiro".into() } else { "Get in a vehicle first".into() },
        Some(Err("in air")) => if is_pt() { "Veículo já está no ar".into() } else { "Vehicle is already airborne".into() },
        _ => if is_pt() { "Não foi possível pular".into() } else { "Could not jump".into() },
    }
}

pub fn unlock_nearest_vehicle() -> String {
    let ok = crate::scriptthread::call(|| {
        let Some(p) = player_ped() else { return false };
        let target = player_vehicle(p).or_else(|| {
            let c = entity_coords(p)?;
            let vc = v3(c);
            let r = native(crate::scriptthread::GET_CLOSEST_VEHICLE, &[vc[0], vc[1], f(15.0), 0, 70])?;
            (r[0] != 0 || r[1] != 0).then_some([r[0], r[1]])
        });
        let Some(v) = target else { return false };
        native(SET_VEHICLE_DOORS_LOCKED, &[v[0], v[1], 1]);
        native(CLEAR_VEHICLE_IMMOBILIZER_1, &[v[0], v[1], 0]);
        native(CLEAR_VEHICLE_IMMOBILIZER_2, &[v[0], v[1], 0]);
        true
    })
    .unwrap_or(false);
    if ok {
        if is_pt() { "Veículo destravado (sem chave necessária)".into() } else { "Vehicle unlocked (no key needed)".into() }
    } else {
        if is_pt() { "Nenhum veículo próximo encontrado".into() } else { "No nearby vehicle found".into() }
    }
}

// Frame-budgeted Reveal Map state (runs across frames on scriptthread tick!)
const FOG_MAP_HASH: u64 = 0x3654_8962;
const MAP_X0: f32 = -10500.0;
const MAP_X1: f32 = 3800.0;
const MAP_Y0: f32 = -8700.0;
const MAP_Y1: f32 = 9600.0;
const FOW_STEP: f32 = 25.0;

struct RevealJob {
    active: bool,
    x: f32,
    y: f32,
    sent: u32,
}
static REVEAL_JOB: Mutex<RevealJob> = Mutex::new(RevealJob { active: false, x: MAP_X0, y: MAP_Y0, sent: 0 });
static REVEAL_CONFIRM_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

pub fn reveal_map() -> String {
    if REVEAL_JOB.lock().unwrap().active {
        return if is_pt() { "Revelando o mapa em andamento...".into() } else { "Already revealing the map...".into() };
    }
    let now = Instant::now();
    let armed = {
        let mut g = REVEAL_CONFIRM_UNTIL.lock().unwrap();
        if g.is_some_and(|t| now < t) {
            *g = None;
            true
        } else {
            *g = Some(now + Duration::from_secs(6));
            false
        }
    };
    if !armed {
        return if is_pt() {
            "Confirmar Revelar Mapa? Clique novamente em até 6s (salva no seu save)".into()
        } else {
            "Confirm Reveal Map? Click again within 6s (persists in save)".into()
        };
    }
    let mut job = REVEAL_JOB.lock().unwrap();
    *job = RevealJob { active: true, x: MAP_X0, y: MAP_Y0, sent: 0 };
    crate::log!("kextras: reveal map started");
    if is_pt() {
        "Revelando todo o mapa de Leonida em segundo plano...".into()
    } else {
        "Revealing the entire Leonida map in background...".into()
    }
}

pub fn deposit_buckme(g: &Game, amount: i64) -> String {
    let Ok(ped) = crate::game::player_ped(g) else {
        return if is_pt() { "Nenhum personagem ativo".into() } else { "No player character".into() };
    };
    let all = crate::garage::items(g, ped);
    const BANKS: u32 = 0x33D9_3B8C;
    const CASH: u32 = 0x7C40_7083;
    const BOXES: [(u32, u32, i64); 4] = [
        (0x2645_7c8e, 0x0068_54cf, 15_000),
        (0x3389_4998, 0x81cc_2559, 85_000),
        (0x00fc_0216, 0x9e5f_7b71, 400_000),
        (0xdb44_180c, 0x33af_f5cf, 1_500_000),
    ];
    let mut rem = amount;
    let mut added = 0i64;
    for (hash, slot, cap) in BOXES {
        if rem <= 0 {
            break;
        }
        let Some(box_it) = all
            .iter()
            .find(|it| it.hash == hash && all.iter().any(|p| p.ptr == it.parent && p.hash == BANKS))
        else {
            continue;
        };
        let cur: i64 = all
            .iter()
            .filter(|it| it.hash == CASH && it.parent == box_it.ptr && it.slot == slot)
            .filter_map(|it| crate::mem::read::<i64>(it.ptr + 0x18))
            .sum();
        let space = (cap - cur.clamp(0, cap)).max(0);
        let give = rem.min(space);
        if give > 0 && crate::garage::create_stack(g, ped, box_it.ptr, slot, CASH, give).is_ok() {
            rem -= give;
            added += give;
        }
    }
    crate::wallet::refresh(g);
    if added > 0 {
        if is_pt() {
            format!("BuckMe: +${added} depositados (gastável no banco/celular)")
        } else {
            format!("BuckMe: +${added} deposited (spendable)")
        }
    } else if is_pt() {
        "BuckMe já está no limite atual da história".into()
    } else {
        "BuckMe account is already at its current story cap".into()
    }
}

// ============================================================================
// 3. Saved Vehicles 1:1 (up to 200 entries in tekila-saved-vehicles.ini)
// ============================================================================

#[derive(Clone, Debug)]
pub struct SavedVehicle {
    pub name: String,
    pub model_hash: u64,
    pub nitrous: bool,
}

static SAVED_VEHS: Mutex<Option<Vec<SavedVehicle>>> = Mutex::new(None);

fn saved_vehs_path() -> PathBuf {
    crate::log::beside("tekila-saved-vehicles.ini").unwrap_or_else(|| PathBuf::from("tekila-saved-vehicles.ini"))
}

fn ensure_saved_vehs_loaded(guard: &mut Option<Vec<SavedVehicle>>) -> &mut Vec<SavedVehicle> {
    if guard.is_none() {
        let mut list = Vec::new();
        if let Ok(txt) = std::fs::read_to_string(saved_vehs_path()) {
            for line in txt.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                let mut parts = t.split('|');
                let (Some(name), Some(hex)) = (parts.next(), parts.next()) else { continue };
                let Ok(model_hash) = u64::from_str_radix(hex.trim_start_matches("0x"), 16) else { continue };
                let nitrous = parts.next().is_some_and(|v| v == "1");
                list.push(SavedVehicle { name: name.to_string(), model_hash, nitrous });
            }
        }
        *guard = Some(list);
    }
    guard.as_mut().unwrap()
}

fn persist_saved_vehs(list: &[SavedVehicle]) {
    let mut out = String::from("# Tekila Trainer — Saved Vehicles (name|model_hex|nitrous)\n");
    for v in list.iter().take(200) {
        out.push_str(&format!("{}|0x{:016X}|{}\n", v.name.replace('|', " "), v.model_hash, u8::from(v.nitrous)));
    }
    let _ = std::fs::write(saved_vehs_path(), out);
}

pub fn saved_vehicles_snapshot() -> Vec<SavedVehicle> {
    let mut g = SAVED_VEHS.lock().unwrap();
    ensure_saved_vehs_loaded(&mut g).clone()
}

pub fn save_current_vehicle(g: &Game) -> String {
    let res = crate::scriptthread::call(|| {
        let p = player_ped()?;
        let v = player_vehicle(p)?;
        let model = native(GET_ENTITY_MODEL, &v)?[0];
        Some(model)
    })
    .flatten();
    let Some(model_hash) = res else {
        return if is_pt() { "Entre em um veículo para salvar".into() } else { "Get in a vehicle to save it".into() };
    };
    let vname = crate::menu::vehicle_entries_snapshot()
        .into_iter()
        .find(|(_, _, _, h, _)| *h == model_hash)
        .map(|(_, _, d, _, _)| d)
        .unwrap_or_else(|| format!("Veh_{:08X}", model_hash as u32));
    let has_nos = crate::toggles::cluster().nitrous_level.is_some();
    let _ = g;
    let mut guard = SAVED_VEHS.lock().unwrap();
    let list = ensure_saved_vehs_loaded(&mut guard);
    if list.len() >= 200 {
        return if is_pt() { "Limite de 200 veículos salvos atingido".into() } else { "200 saved vehicles limit reached".into() };
    }
    let label = format!("{} #{}", vname, list.len() + 1);
    list.push(SavedVehicle { name: label.clone(), model_hash, nitrous: has_nos });
    persist_saved_vehs(list);
    if is_pt() { format!("Veículo salvo: {label}") } else { format!("Vehicle saved: {label}") }
}

pub fn spawn_saved_vehicle(g: &Game, idx: usize) -> String {
    let list = saved_vehicles_snapshot();
    let Some(v) = list.get(idx).cloned() else {
        return if is_pt() { "Veículo salvo não encontrado".into() } else { "Saved vehicle not found".into() };
    };
    let msg = crate::menu::spawn_entry(g, crate::menu::Kind::Vehicle, &v.name, v.model_hash, 4.5);
    if v.nitrous {
        crate::scriptthread::call(|| {
            if let Some(p) = player_ped() && let Some(veh) = player_vehicle(p) {
                native(0x2004_0CD6_E831_8D64, &[veh[0], veh[1], u64::from(0x3F80_0000u32)]);
                native(0xF860_8BD9_6BB7_A1E7, &[veh[0], veh[1], f(1.0)]);
            }
        });
    }
    msg
}

pub fn delete_saved_vehicle(idx: usize) -> String {
    let mut guard = SAVED_VEHS.lock().unwrap();
    let list = ensure_saved_vehs_loaded(&mut guard);
    if idx >= list.len() {
        return if is_pt() { "Slot inválido".into() } else { "Invalid slot".into() };
    }
    let removed = list.remove(idx);
    persist_saved_vehs(list);
    if is_pt() { format!("Removido: {}", removed.name) } else { format!("Removed: {}", removed.name) }
}

// ============================================================================
// 4. Custom Key Bindings (bind ANY action ID to any VK key!)
// ============================================================================

/// Curated list of bindable VK codes (`F1..F12`, `Numpad 0..9`, `Insert`, `Home`, `End`, `PgUp`, `PgDn`, `X`, `Z`, `J`, `K`).
pub const BINDABLE_KEYS: &[(u16, &str)] = &[
    (0x00, "Nenhum"),
    (0x70, "F1"), (0x71, "F2"), (0x72, "F3"), (0x73, "F4"), (0x74, "F5"),
    (0x75, "F6"), (0x76, "F7"), (0x78, "F9"), (0x79, "F10"), (0x7B, "F12"),
    (0x60, "Num 0"), (0x61, "Num 1"), (0x62, "Num 2"), (0x63, "Num 3"), (0x64, "Num 4"),
    (0x65, "Num 5"), (0x66, "Num 6"), (0x67, "Num 7"), (0x68, "Num 8"), (0x69, "Num 9"),
    (0x2D, "Insert"), (0x24, "Home"), (0x23, "End"), (0x21, "PgUp"), (0x22, "PgDn"),
    (0x4A, "J"), (0x4B, "K"), (0x5A, "Z"), (0x58, "X"),
];

/// Favorite quick-bindable action catalog: `(action_id, pt_label, en_label)`.
pub const BINDABLE_ACTIONS: &[(usize, &str, &str)] = &[
    (250, "Pulo no veículo", "Vehicle Jump"),
    (260, "Sandbox: Onda de Choque", "Sandbox: Shockwave"),
    (261, "Sandbox: Dash (Impulso)", "Sandbox: Dash"),
    (262, "Sandbox: Assento Ejetor", "Sandbox: Ejector Seat"),
    (263, "Sandbox: Ground Slam", "Sandbox: Ground Slam"),
    (290, "Modo Spooner (Editor 3D)", "Spooner Mode (3D Editor)"),
    (30, "Consertar veículo", "Fix vehicle"),
    (37, "Impulso no veículo", "Vehicle boost"),
    (9, "Teleporte ao Waypoint", "Teleport to waypoint"),
    (29, "Curar vida", "Heal player"),
    (23, "Limpar procurado", "Clear wanted"),
    (251, "Destravar veículo (sem chave)", "Unlock vehicle (no key)"),
    (100 + 7, "Nitro infinito", "Unlimited nitrous"),
    (100 + 23, "Noclip", "Noclip"),
    (255, "Observador Fantasma", "Ghost Observer"),
    (256, "Modo Gravação Limpa", "Clean Recording Mode"),
];

static KEYBINDS: Mutex<Option<BTreeMap<usize, u16>>> = Mutex::new(None);
static KB_WAS_DOWN: Mutex<BTreeMap<u16, bool>> = Mutex::new(BTreeMap::new());
static KB_QUEUE: Mutex<Vec<usize>> = Mutex::new(Vec::new());

fn keybinds_path() -> PathBuf {
    crate::log::beside("tekila-keybinds.ini").unwrap_or_else(|| PathBuf::from("tekila-keybinds.ini"))
}

fn ensure_kb_loaded(guard: &mut Option<BTreeMap<usize, u16>>) -> &mut BTreeMap<usize, u16> {
    if guard.is_none() {
        let mut map = BTreeMap::new();
        if let Ok(txt) = std::fs::read_to_string(keybinds_path()) {
            for line in txt.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                if let Some((a, b)) = t.split_once('=')
                    && let (Ok(act), Ok(vk)) = (a.trim().parse::<usize>(), u16::from_str_radix(b.trim().trim_start_matches("0x"), 16))
                    && vk != 0
                {
                    map.insert(act, vk);
                }
            }
        }
        *guard = Some(map);
    }
    guard.as_mut().unwrap()
}

fn persist_kb(map: &BTreeMap<usize, u16>) {
    let mut out = String::from("# Tekila Trainer — Custom Key Bindings (action_id=0xVK)\n");
    for (act, vk) in map {
        if *vk != 0 {
            out.push_str(&format!("{act}=0x{vk:02X}\n"));
        }
    }
    let _ = std::fs::write(keybinds_path(), out);
}

pub fn keybind_name(vk: u16) -> &'static str {
    BINDABLE_KEYS.iter().find(|(k, _)| *k == vk).map(|(_, n)| *n).unwrap_or("—")
}

pub fn keybind_for(action_id: usize) -> u16 {
    let mut g = KEYBINDS.lock().unwrap();
    *ensure_kb_loaded(&mut g).get(&action_id).unwrap_or(&0)
}

pub fn cycle_keybind(action_id: usize, forward: bool) -> String {
    let mut g = KEYBINDS.lock().unwrap();
    let map = ensure_kb_loaded(&mut g);
    let cur = *map.get(&action_id).unwrap_or(&0);
    let idx = BINDABLE_KEYS.iter().position(|(k, _)| *k == cur).unwrap_or(0);
    let n = BINDABLE_KEYS.len();
    let next_idx = if forward { (idx + 1) % n } else { (idx + n - 1) % n };
    let (vk, name) = BINDABLE_KEYS[next_idx];
    if vk == 0 {
        map.remove(&action_id);
    } else {
        map.insert(action_id, vk);
    }
    persist_kb(map);
    if is_pt() { format!("Atalho definido: {name}") } else { format!("Hotkey set: {name}") }
}

pub fn poll_custom_keybinds() {
    if crate::dashboard::is_typing() || crate::menu::is_open() {
        return;
    }
    let snapshot: Vec<(usize, u16)> = {
        let mut g = KEYBINDS.lock().unwrap();
        ensure_kb_loaded(&mut g).iter().map(|(&a, &v)| (a, v)).collect()
    };
    if snapshot.is_empty() {
        return;
    }
    let mut down_map = KB_WAS_DOWN.lock().unwrap();
    for (act, vk) in snapshot {
        if vk == 0 {
            continue;
        }
        let now_down = crate::pressed(vk);
        let was_down = *down_map.get(&vk).unwrap_or(&false);
        down_map.insert(vk, now_down);
        if now_down && !was_down {
            KB_QUEUE.lock().unwrap().push(act);
        }
    }
}

pub fn take_triggered_keybind() -> Option<usize> {
    let mut q = KB_QUEUE.lock().unwrap();
    if q.is_empty() { None } else { Some(q.remove(0)) }
}

// ============================================================================
// 5. Per-Frame Script-Thread Tick
// ============================================================================

struct JumpState {
    active: bool,
    t0: Option<Instant>,
    want_vz: f32,
    fwd_xy: [f32; 2],
    peak_z: f32,
    z0: f32,
}
static JUMP_ST: Mutex<JumpState> = Mutex::new(JumpState {
    active: false,
    t0: None,
    want_vz: 0.0,
    fwd_xy: [0.0, 0.0],
    peak_z: 0.0,
    z0: 0.0,
});

static LAST_SHOT_MS: AtomicU64 = AtomicU64::new(0);
static LAST_GRIP_MS: AtomicI32 = AtomicI32::new(-1);
static LAST_BRAKE_MS: AtomicI32 = AtomicI32::new(-1);
static LAST_SLOW_MS: AtomicU32 = AtomicU32::new(0);

pub fn tick() {
    // 1. Frame-budgeted Reveal Map step (~4ms per frame -> zero stutter!)
    {
        if let Ok(mut job) = REVEAL_JOB.try_lock() && job.active {
            let deadline = Instant::now() + Duration::from_millis(4);
            let mut batch = 0u32;
            while job.y <= MAP_Y1 {
                while job.x <= MAP_X1 {
                    let pt = v3([job.x, job.y, 0.0]);
                    native(SET_MINIMAP_FOW_REVEAL_COORDINATE, &[pt[0], pt[1], FOG_MAP_HASH]);
                    job.x += FOW_STEP;
                    job.sent += 1;
                    batch += 1;
                    if (batch & 63) == 0 && Instant::now() >= deadline {
                        break;
                    }
                }
                if job.x > MAP_X1 {
                    job.x = MAP_X0;
                    job.y += FOW_STEP;
                } else {
                    break;
                }
            }
            if job.y > MAP_Y1 {
                native(SET_MINIMAP_FOW_SHOULD_UPDATE, &[1, FOG_MAP_HASH]);
                crate::log!("kextras: reveal map finished ({} coords)", job.sent);
                crate::menu::set_status(if is_pt() {
                    "Mapa inteiro revelado! Abra o mapa de pausa.".into()
                } else {
                    "Entire map revealed! Open the pause map.".into()
                });
                job.active = false;
            }
        }
    }

    let Some(ped) = player_ped() else { return };
    let now_ms = native(GET_GAME_TIMER, &[]).map_or_else(
        || unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() as i32 },
        |r| r[0] as i32,
    );

    // 2. Stronger No Ragdoll reinforcement when No Ragdoll toggle (1) is active
    if crate::toggles::is_on(1) {
        const BLOCK: u64 = 0x3FFFF & !(1 << 12);
        native(SET_PED_CAN_RAGDOLL, &[ped[0], ped[1], 0]);
        native(SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, &[ped[0], ped[1], 0]);
        native(SET_RAGDOLL_BLOCKING_FLAGS, &[ped[0], ped[1], BLOCK]);
    }

    // 3. Run Speed controller (up to 5x)
    let r_idx = RUN_SPEED_IDX.load(Ordering::Relaxed) % RUN_SPEED_MULTS.len();
    if r_idx > 0 {
        let mult = RUN_SPEED_MULTS[r_idx];
        native(SET_PED_MOVE_RATE_OVERRIDE, &[ped[0], ped[1], f(mult.min(1.15))]);
        let on_foot = native(IS_PED_ON_FOOT, &ped).is_some_and(|r| r[0] & 0xff != 0);
        let in_air = native(IS_ENTITY_IN_AIR, &ped).is_some_and(|r| r[0] & 0xff != 0);
        let rag = native(IS_PED_RAGDOLL, &ped).is_some_and(|r| r[0] & 0xff != 0);
        if on_foot && !in_air && !rag && !crate::toggles::is_on(23) {
            let base = if native(IS_PED_SPRINTING, &ped).is_some_and(|r| r[0] & 0xff != 0) {
                7.0
            } else if native(IS_PED_RUNNING, &ped).is_some_and(|r| r[0] & 0xff != 0) {
                4.5
            } else if native(IS_PED_WALKING, &ped).is_some_and(|r| r[0] & 0xff != 0) {
                1.6
            } else {
                0.0
            };
            if base > 0.0
                && let Some(sv) = native(GET_ENTITY_SPEED_VECTOR, &[ped[0], ped[1], 0]).map(|r| to_v3(&r))
                && let Some(fw) = native(GET_ENTITY_FORWARD_VECTOR, &ped).map(|r| to_v3(&r))
            {
                let hs = sv[0].hypot(sv[1]);
                if hs >= 0.5 * base {
                    let target = base * mult;
                    let force = ((target - hs).max(0.0) / 0.8).min(55.0);
                    if force > 0.1 {
                        let lx = (sv[0] * fw[1] - sv[1] * fw[0]) / hs;
                        let ly = (sv[0] * fw[0] + sv[1] * fw[1]) / hs;
                        let fv = v3([lx * force, ly * force, 0.0]);
                        let z0 = v3([0.0, 0.0, 0.0]);
                        native(
                            APPLY_FORCE_TO_ENTITY,
                            &[ped[0], ped[1], 1, fv[0], fv[1], z0[0], z0[1], 0, 1, 1, 1, 0, 1],
                        );
                    }
                }
            }
        }
    }

    // 4. Super Jump physics shaper
    let sj_idx = SUPER_JUMP_IDX.load(Ordering::Relaxed) % SUPER_JUMP_HEIGHTS.len();
    if sj_idx > 0 {
        let want_h = SUPER_JUMP_HEIGHTS[sj_idx];
        let mut js = JUMP_ST.lock().unwrap();
        let jumping = native(IS_PED_JUMPING, &ped).is_some_and(|r| r[0] & 0xff != 0);
        let in_air = native(IS_ENTITY_IN_AIR, &ped).is_some_and(|r| r[0] & 0xff != 0);
        let on_foot = native(IS_PED_ON_FOOT, &ped).is_some_and(|r| r[0] & 0xff != 0);
        if !js.active && on_foot && jumping && in_air {
            let want_vz = (2.0 * 9.81 * want_h).sqrt();
            let fw = native(GET_ENTITY_FORWARD_VECTOR, &ped).map(|r| to_v3(&r)).unwrap_or([0.0, 1.0, 0.0]);
            let pos = entity_coords(ped).unwrap_or([0.0; 3]);
            let fwd_spd = (want_vz * 0.45).min(18.0);
            *js = JumpState {
                active: true,
                t0: Some(Instant::now()),
                want_vz,
                fwd_xy: [fw[0] * fwd_spd, fw[1] * fwd_spd],
                peak_z: pos[2],
                z0: pos[2],
            };
            let vel = v3([js.fwd_xy[0], js.fwd_xy[1], want_vz]);
            native(SET_ENTITY_VELOCITY, &[ped[0], ped[1], vel[0], vel[1]]);
        } else if js.active {
            let dt = js.t0.map_or(10.0, |t| t.elapsed().as_secs_f32());
            let pos = entity_coords(ped).unwrap_or([0.0; 3]);
            js.peak_z = js.peak_z.max(pos[2]);
            if !on_foot || dt > 6.5 {
                js.active = false;
            } else if dt <= 0.14 && in_air {
                let vel = v3([js.fwd_xy[0], js.fwd_xy[1], js.want_vz]);
                native(SET_ENTITY_VELOCITY, &[ped[0], ped[1], vel[0], vel[1]]);
            } else if in_air {
                // Fight GTA VI's 3x jump downforce so high jumps reach their target altitude
                let target_vz = js.want_vz - 9.81 * dt;
                if let Some(sv) = native(GET_ENTITY_SPEED_VECTOR, &[ped[0], ped[1], 0]).map(|r| to_v3(&r)) {
                    let dz = (target_vz - sv[2]).clamp(-12.0, 18.0);
                    let fv = v3([(js.fwd_xy[0] - sv[0]) * 0.25, (js.fwd_xy[1] - sv[1]) * 0.25, dz * 0.85]);
                    let z0 = v3([0.0; 3]);
                    native(APPLY_FORCE_TO_ENTITY, &[ped[0], ped[1], 1, fv[0], fv[1], z0[0], z0[1], 0, 0, 1, 1, 0, 1]);
                }
            } else {
                // Safe touchdown recovery from high drop
                if js.peak_z - pos[2] >= 3.5 {
                    native(CLEAR_PED_TASKS_IMMEDIATELY, &[ped[0], ped[1], 0, 0]);
                    let z0 = v3([0.0; 3]);
                    native(SET_ENTITY_VELOCITY, &[ped[0], ped[1], z0[0], z0[1]]);
                }
                js.active = false;
            }
        }
    }

    // 5. One-Hit Kill & Impact Gun (Explosive / Incendiary / Teleport / Delete / Force)
    let impact = IMPACT_GUN_IDX.load(Ordering::Relaxed) % IMPACT_GUN_COUNT;
    let one_hit = ONE_HIT_KILL.load(Ordering::Relaxed);
    if (one_hit || impact != 0) && native(IS_PED_SHOOTING, &ped).is_some_and(|r| r[0] & 0xff != 0) {
        let prev = LAST_SHOT_MS.load(Ordering::Relaxed);
        let cur = now_ms.max(0) as u64;
        if cur.saturating_sub(prev) >= 75 {
            LAST_SHOT_MS.store(cur, Ordering::Relaxed);
            if let Some((at, ent)) = cam_raycast(500.0, ped) {
                if one_hit
                    && entity_exists(ent)
                    && ent != ped
                    && native(IS_ENTITY_A_PED, &ent).is_some_and(|r| r[0] & 0xff != 0)
                {
                    native(SET_ENTITY_HEALTH, &[ent[0], ent[1], 0, ped[0], ped[1], 0, 0]);
                }
                let mc = entity_coords(ped).unwrap_or([0.0; 3]);
                let dist_sq = (at[0] - mc[0]).powi(2) + (at[1] - mc[1]).powi(2) + (at[2] - mc[2]).powi(2);
                match impact {
                    1 => {
                        let sz = EXPLOSION_SIZES[EXPLOSION_SIZE_IDX.load(Ordering::Relaxed) % EXPLOSION_SIZES.len()];
                        let safe_sq = 9.0 * sz.max(1.0);
                        if dist_sq >= safe_sq {
                            let va = v3(at);
                            let et = (EXPLOSION_TYPE.load(Ordering::Relaxed) % 81) as u64;
                            let snd = u64::from(EXPLOSION_SOUND.load(Ordering::Relaxed));
                            native(ADD_EXPLOSION, &[va[0], va[1], et, f(sz), snd, 0, f(0.8)]);
                        }
                    }
                    2 if dist_sq >= 9.0 => {
                        let va = v3(at);
                        native(START_SCRIPT_FIRE, &[va[0], va[1], f(25.0), 0, f(1.0), 0]);
                    }
                    3 => {
                        let mover = player_vehicle(ped).unwrap_or(ped);
                        let va = v3([at[0], at[1], at[2] + 1.0]);
                        native(SET_ENTITY_COORDS, &[mover[0], mover[1], va[0], va[1], 0, 0, 0, 1]);
                    }
                    4 if entity_exists(ent) && ent != ped && Some(ent) != player_vehicle(ped) => {
                        let mut del = ent;
                        native(DELETE_ENTITY, &[del.as_mut_ptr() as u64]);
                    }
                    5 if entity_exists(ent) && ent != ped => {
                        if let Some(from) = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| to_v3(&r)) {
                            let (dx, dy, dz) = (at[0] - from[0], at[1] - from[1], at[2] - from[2]);
                            let l = (dx * dx + dy * dy + dz * dz).sqrt().max(0.01);
                            let sc = 65.0 / l;
                            let fv = v3([dx * sc, dy * sc, dz * sc + 10.0]);
                            let z0 = v3([0.0; 3]);
                            native(APPLY_FORCE_TO_ENTITY, &[ent[0], ent[1], 1, fv[0], fv[1], z0[0], z0[1], 0, 0, 1, 1, 0, 1]);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // 6. Vehicle Pro physics (Grip downforce + lateral traction, Brake Power, Engine Power / Top Speed, Vehicle Jump, Auto No-Key)
    if let Some(veh) = player_vehicle(ped) {
        let is_driver = native(GET_PED_IN_VEHICLE_SEAT, &[veh[0], veh[1], u64::from((-1i32) as u32)])
            .is_some_and(|r| [r[0], r[1]] == ped || (r[0] != 0 && r[0] == ped[0]));
        if is_driver {
            // Vehicle Jump climb top-up
            if let Ok(mut vj) = VJUMP.try_lock() && vj.active {
                let dt = vj.t0.map_or(10.0, |t| t.elapsed().as_secs_f32());
                if vj.veh != veh || dt > 0.30 {
                    vj.active = false;
                } else if let Some(sv) = native(GET_ENTITY_SPEED_VECTOR, &[veh[0], veh[1], 0]).map(|r| to_v3(&r)) {
                    if sv[2] > 0.2 * vj.want {
                        vj.rose = true;
                    }
                    if vj.rose {
                        let missing = (vj.want - 9.81 * dt) - sv[2];
                        let room = 0.5 * vj.want - vj.added;
                        if missing > 0.25 && room > 0.0 {
                            let add = missing.min(room);
                            let iv = v3([0.0, 0.0, add]);
                            native(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[veh[0], veh[1], 1, iv[0], iv[1], 0, 0, 1, 0]);
                            vj.added += add;
                        }
                    }
                }
            }

            // Grip (responsive downforce + lateral slip damping when not handbraking)
            let g_idx = VEH_GRIP_IDX.load(Ordering::Relaxed) % VEH_GRIP_MULTS.len();
            if g_idx > 0 {
                let prev = LAST_GRIP_MS.swap(now_ms, Ordering::Relaxed);
                let step = if prev < 0 { 0 } else { now_ms - prev };
                if (1..=250).contains(&step) {
                    let spd = native(GET_ENTITY_SPEED, &veh).map_or(0.0, |r| f32::from_bits(r[0] as u32));
                    let in_air = native(IS_ENTITY_IN_AIR, &veh).is_some_and(|r| r[0] & 0xff != 0);
                    let in_water = native(IS_ENTITY_IN_WATER, &veh).is_some_and(|r| r[0] & 0xff != 0);
                    let upright = native(GET_ENTITY_UPRIGHT_VALUE, &veh).map_or(1.0, |r| f32::from_bits(r[0] as u32));
                    if spd >= 1.5 && !in_air && !in_water && upright >= 0.35 {
                        let mult = VEH_GRIP_MULTS[g_idx];
                        let k = (spd / 12.0).min(1.0);
                        let dt = (step as f32 / 1000.0).min(0.1);
                        let dv = (mult - 1.0) * 11.5 * k * dt;
                        let iv = v3([0.0, 0.0, -dv]);
                        native(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[veh[0], veh[1], 1, iv[0], iv[1], 0, 1, 1, 0]);
                        let handbraking = (!crate::dashboard::is_typing() && crate::pressed(0x20))
                            || control_pressed(INPUT_VEH_HANDBRAKE);
                        if !handbraking
                            && let Some(vel) = native(GET_ENTITY_SPEED_VECTOR, &[veh[0], veh[1], 0]).map(|r| to_v3(&r))
                            && let Some(fwd) = native(GET_ENTITY_FORWARD_VECTOR, &veh).map(|r| to_v3(&r))
                            && let Some(nv) = compute_grip_velocity(vel, fwd, mult, dt)
                        {
                            let vpack = v3(nv);
                            native(SET_ENTITY_VELOCITY, &[veh[0], veh[1], vpack[0], vpack[1]]);
                        }
                    }
                }
            } else {
                LAST_GRIP_MS.store(-1, Ordering::Relaxed);
            }

            // Brake Power (keyboard S, controller LT, or native brake action while moving forward)
            let b_idx = VEH_BRAKE_IDX.load(Ordering::Relaxed) % VEH_BRAKE_MULTS.len();
            if b_idx > 0 {
                let prev = LAST_BRAKE_MS.swap(now_ms, Ordering::Relaxed);
                let step = if prev < 0 { 0 } else { now_ms - prev };
                let braking = (!crate::dashboard::is_typing() && !crate::menu::is_open() && crate::pressed(0x53))
                    || control_pressed(INPUT_VEH_BRAKE)
                    || control_pressed(INPUT_VEH_CAR_BRAKE);
                if (1..=250).contains(&step) && braking {
                    let in_air = native(IS_ENTITY_IN_AIR, &veh).is_some_and(|r| r[0] & 0xff != 0);
                    if !in_air
                        && let Some(vel) = native(GET_ENTITY_SPEED_VECTOR, &[veh[0], veh[1], 0]).map(|r| to_v3(&r))
                        && let Some(fwd) = native(GET_ENTITY_FORWARD_VECTOR, &veh).map(|r| to_v3(&r))
                    {
                        let ahead = vel[0] * fwd[0] + vel[1] * fwd[1];
                        let ground = vel[0].hypot(vel[1]);
                        if ahead >= 1.0 && ground >= 1.0 {
                            let keep = compute_brake_keep(ground, VEH_BRAKE_MULTS[b_idx], step as f32 / 1000.0);
                            let nv = v3([vel[0] * keep, vel[1] * keep, vel[2]]);
                            native(SET_ENTITY_VELOCITY, &[veh[0], veh[1], nv[0], nv[1]]);
                        }
                    }
                }
            } else {
                LAST_BRAKE_MS.store(-1, Ordering::Relaxed);
            }

            // Engine Power (per-frame torque multiplier) + Top Speed Boost (clamped 0..=100%, clean reset)
            let p_idx = VEH_POWER_IDX.load(Ordering::Relaxed) % VEH_POWER_PCTS.len();
            if let Ok(mut pst) = POWER_STATE.try_lock() {
                if pst.veh != veh && (pst.active || pst.top_speed_pct != 0) {
                    clear_power_override(&mut pst);
                }
                if p_idx > 0 {
                    pst.veh = veh;
                    native(SET_VEHICLE_CHEAT_POWER_INCREASE, &[veh[0], veh[1], f(VEH_POWER_MULTS[p_idx] - 1.0)]);
                    pst.active = true;
                    let want_top = VEH_TOP_SPEED_PCTS[p_idx].round() as i32;
                    if pst.top_speed_pct != want_top {
                        native(MODIFY_VEHICLE_TOP_SPEED, &[veh[0], veh[1], f(VEH_TOP_SPEED_PCTS[p_idx])]);
                        pst.top_speed_pct = want_top;
                    }
                } else if pst.active || pst.top_speed_pct != 0 {
                    clear_power_override(&mut pst);
                }
            }

            // Slow periodic refresh (2 Hz): keep Top Speed applied + Auto No-Key
            let now_u = now_ms.max(0) as u32;
            if now_u.saturating_sub(LAST_SLOW_MS.load(Ordering::Relaxed)) >= 500 {
                LAST_SLOW_MS.store(now_u, Ordering::Relaxed);
                if p_idx > 0 {
                    native(MODIFY_VEHICLE_TOP_SPEED, &[veh[0], veh[1], f(VEH_TOP_SPEED_PCTS[p_idx])]);
                }
                if NO_KEY_AUTO.load(Ordering::Relaxed) {
                    native(SET_VEHICLE_DOORS_LOCKED, &[veh[0], veh[1], 1]);
                    native(CLEAR_VEHICLE_IMMOBILIZER_1, &[veh[0], veh[1], 0]);
                    native(CLEAR_VEHICLE_IMMOBILIZER_2, &[veh[0], veh[1], 0]);
                }
            }
        } else if let Ok(mut pst) = POWER_STATE.try_lock()
            && (pst.active || pst.top_speed_pct != 0)
        {
            clear_power_override(&mut pst);
        }
    } else if let Ok(mut pst) = POWER_STATE.try_lock()
        && (pst.active || pst.top_speed_pct != 0)
    {
        clear_power_override(&mut pst);
    }
}

pub fn reset_all() {
    SUPER_JUMP_IDX.store(0, Ordering::Relaxed);
    RUN_SPEED_IDX.store(0, Ordering::Relaxed);
    ONE_HIT_KILL.store(false, Ordering::Relaxed);
    IMPACT_GUN_IDX.store(0, Ordering::Relaxed);
    EXPLOSION_TYPE.store(2, Ordering::Relaxed);
    EXPLOSION_SIZE_IDX.store(1, Ordering::Relaxed);
    EXPLOSION_SOUND.store(true, Ordering::Relaxed);
    VEH_GRIP_IDX.store(0, Ordering::Relaxed);
    VEH_BRAKE_IDX.store(0, Ordering::Relaxed);
    VEH_POWER_IDX.store(0, Ordering::Relaxed);
    WORLD_GRAVITY_IDX.store(0, Ordering::Relaxed);
    NO_KEY_AUTO.store(false, Ordering::Relaxed);
    if GHOST_OBSERVER.swap(false, Ordering::Relaxed) {
        crate::scriptthread::call(|| {
            if let Some(p) = player_ped() {
                native(SET_ENTITY_VISIBLE, &[p[0], p[1], 1, 0]);
            }
        });
    }
    CLEAN_RECORDING.store(false, Ordering::Relaxed);
    crate::scriptthread::call(|| {
        if let Ok(mut pst) = POWER_STATE.try_lock() {
            clear_power_override(&mut pst);
        }
        native(SET_GRAVITY_LEVEL, &[0]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grip_damps_lateral_slip_without_affecting_straight_line_or_stock() {
        assert!(compute_grip_velocity([10.0, 5.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.016).is_none());
        let damped = compute_grip_velocity([6.0, 20.0, -0.5], [0.0, 1.0, 0.0], 3.0, 0.05)
            .expect("lateral slip should be damped");
        assert!(damped[0] < 6.0 && damped[0] > 0.0);
        assert!((damped[1] - 20.0).abs() < 1e-4);
        assert!((damped[2] - -0.5).abs() < 1e-4);
    }

    #[test]
    fn brake_keep_scales_with_multiplier_and_stops_on_instant() {
        assert_eq!(compute_brake_keep(20.0, 0.0, 0.016), 0.0);
        let k2 = compute_brake_keep(20.0, 2.0, 0.05);
        let k5 = compute_brake_keep(20.0, 5.0, 0.05);
        assert!(k2 < 1.0 && k5 < k2 && k5 >= 0.0);
        assert_eq!(VEH_POWER_MULTS.len(), VEH_POWER_PCTS.len());
        assert_eq!(VEH_TOP_SPEED_PCTS.len(), VEH_POWER_PCTS.len());
        assert!(VEH_TOP_SPEED_PCTS.iter().all(|&p| (0.0..=100.0).contains(&p)));
        assert_eq!(GET_VEHICLE_PED_IS_USING, 0xE5D1_5782_9F6B_52FE);
        assert_eq!(SET_VEHICLE_CHEAT_POWER_INCREASE, 0xAD41_E5E7_3182_066B);
        assert_eq!(MODIFY_VEHICLE_TOP_SPEED, 0x8B35_3295_CA52_6C73);
    }
}
