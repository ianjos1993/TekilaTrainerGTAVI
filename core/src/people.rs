// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const CREATE_PED: u64 = 0xC3A8_018F_37C8_3A00;
const PED_TASK: u64 = 0x50C4_00F3_3D4A_0D55;
const INT_TASK: u64 = 0x8DD8_5191_8FCD_CCA4;
const GIVE_WEAPON: u64 = 0xF6B9_0B9A_3B4F_8493;
const IS_MODEL_VALID: u64 = 0xF848_F103_C6D3_7271;
const GIVE_LOADOUT: u64 = 0xCAC8_B3FE_410D_B19E;
const IS_PED_ARMED: u64 = 0xF5C1_568E_3496_F097;
const IS_PED_A_COP: u64 = 0xCC53_2654_BF7A_E433;
const IS_MODEL_A_PED: u64 = 0x292E_8225_3C0F_6216;
const FREEZE_WAITING_ON_COLLISION: u64 = 0x09FD_360B_8BF3_4B0C;
const SET_PED_AS_NO_LONGER_NEEDED: u64 = 0xC9AB_631C_DA6A_22BD;
const GET_PED_GROUP_INDEX: u64 = 0x4B18_598A_0E9D_1ECC;
const GET_GROUP_SIZE: u64 = 0xA35F_65BA_7219_601C;
const GET_PED_AS_GROUP_MEMBER: u64 = 0x30DC_1268_AEBA_AB7C;
const DELETE_PED: u64 = 0x066C_9A3A_33F1_0EBF;
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1_A791_23E6_3D77;
const SET_RELATIONSHIP_BETWEEN_GROUPS: u64 = 0xC8A5_C852_40DA_1476;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const GIVE_WEAPON_COLLECTION: u64 = 0x338D_A2FB_7665_FB50;
const HAS_PED_GOT_WEAPON: u64 = 0x770B_D743_7213_4FD0;
const GET_PED_AMMO_TYPE_FROM_WEAPON: u64 = 0xCD94_608B_8015_2C74;
const GET_MAX_AMMO: u64 = 0x85DF_36CC_23E9_EDD3;
const GET_BEST_PED_WEAPON: u64 = 0x7477_751D_7B7C_1671;
const SET_CURRENT_PED_WEAPON: u64 = 0xAB68_83F3_5209_6D4D;
const GET_CURRENT_PED_WEAPON: u64 = 0x465F_E2AB_C578_1BB4;
const SET_PED_AMMO_BY_TYPE: u64 = 0xEE18_9281_A02E_1E0F;
const IS_WEAPON_VALID: u64 = 0xA30C_CB4C_6C83_8EE9;
const GET_WEAPONTYPE_GROUP: u64 = 0xAE66_00DA_1235_EB35;
const MAKE_PED_DROP_WEAPON: u64 = 0x1AFD_2C98_310B_39A2;
const REMOVE_ALL_PED_AMMO: u64 = 0x1434_4DEB_E47C_3F21;
const REFILL_AMMO_IN_CURRENT_PED_WEAPON: u64 = 0x543F_AA0B_F5D5_4848;
const REMOVE_PED_WEAPONS_OF_TYPE: u64 = 0xEA2B_B989_24C1_1E6C;

const SOLDIER: (u64, &str) = (0x3fdc_a8bf_d9f8_00ae, "soldier");
static MODEL: Mutex<(u64, String)> = Mutex::new((0, String::new()));
pub static LAST: Mutex<Option<[u64; 2]>> = Mutex::new(None);
pub const COUNTS: [usize; 3] = [1, 10, 20];
pub static COUNT: AtomicUsize = AtomicUsize::new(0);
const SQUAD: usize = 5;
pub const GUARD_SIZES: [usize; 4] = [1, 2, 3, SQUAD];
pub static GUARD_COUNT: AtomicUsize = AtomicUsize::new(3);

static GUARDS: Mutex<(Vec<[u64; 2]>, u64)> = Mutex::new((Vec::new(), 0));

const WEAPONS: [u32; 8] = [
    0x5875_B5DC, // Klose K17 (suppressed pistol)
    0x3B20_9582, // Deever Tech DSG (suppressed SMG)
    0xB371_B958, // Vom Feuer VF-G1 (suppressed assault rifle)
    0x1FEF_3CBD, // Hauners H-AT
    0xC24E_18BF, // Frag Grenade
    0x517A_B3F0, // Molotov
    0x6B99_2EEE, // Hunting Knife
    0xA856_495A,
];
const LONG: [u32; 28] = [
    0x42A2_194A, 0x5EA6_E528, 0x5DD5_E66D, 0x1CDD_313E, 0xB371_B958, 0xACBF_3E81, 0xF238_661C,
    0xA4C5_1AAE, 0x6231_5124, 0xF6F0_83A9, 0x3DB0_3763, 0xF2FB_85F4, 0x1FEF_3CBD, 0x7115_D13A,
    0xD20C_3144, 0x298D_4E30, 0xD188_2243, 0x13A8_DC79, 0x2F82_4957, 0xE685_E32F, 0x7708_0F3E,
    0x5694_B416, 0x8A47_693C, 0x6EE1_85AC, 0x3A7F_4DE1, 0x2E40_179C, 0x78F7_8BAD, 0x9B87_7501,
];

fn has_ped_task() -> bool {
    crate::scriptspawn::owns(PED_TASK)
}

fn has_int_task() -> bool {
    crate::scriptspawn::owns(INT_TASK)
}

fn h(s: &str) -> u64 {
    u64::from(crate::garage::joaat(s))
}

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

pub(crate) fn models() -> &'static [(u64, String)] {
    static M: std::sync::OnceLock<Vec<(u64, String)>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        crate::props::data_text("ped-models.tsv")
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut w = l.split('\t');
                let k = u64::from_str_radix(w.next()?, 16).ok()?;
                Some((k, w.nth(1)?.to_string()))
            })
            .collect()
    })
}

const STORY_MAX: usize = 5;

fn is_story(g: &Game, key: u64) -> bool {
    name_of(g, key).starts_with("cs_")
}

pub(crate) fn name_of(_g: &Game, key: u64) -> String {
    models().iter().find(|m| m.0 == key && m.1 != "?").map_or(format!("{key:016x}"), |m| m.1.clone())
}

pub(crate) fn adult(_g: &Game, key: u64) -> bool {
    models().iter().find(|m| m.0 == key).is_some_and(|m| m.1 != "?" && !["baby", "toddler", "kid", "child", "teen", "minor"].iter().any(|w| m.1.contains(w)))
}

fn chosen() -> (u64, String) {
    match &*MODEL.lock().unwrap() {
        (0, _) => (SOLDIER.0, SOLDIER.1.into()),
        (k, n) => (*k, n.clone()),
    }
}

pub fn model_name() -> String {
    chosen().1
}

pub fn choose(key: u64, name: &str) -> String {
    *MODEL.lock().unwrap() = (key, name.to_string());
    format!("{}: {name}", tr("person"))
}

pub fn count_label() -> String {
    format!("{}: {}", tr("Count"), COUNTS[COUNT.load(Ordering::Relaxed) % COUNTS.len()])
}

pub fn cycle_count() -> String {
    COUNT.store((COUNT.load(Ordering::Relaxed) + 1) % COUNTS.len(), Ordering::Relaxed);
    count_label()
}

pub fn prev_count() -> String {
    COUNT.store((COUNT.load(Ordering::Relaxed) + COUNTS.len() - 1) % COUNTS.len(), Ordering::Relaxed);
    count_label()
}

pub fn guards() -> Vec<[u64; 2]> {
    GUARDS.lock().unwrap().0.clone()
}

pub fn has_guards() -> bool {
    !GUARDS.lock().unwrap().0.is_empty()
}

fn spot(p: [f32; 3], i: usize) -> ([f32; 2], f32) {
    let (a, r) = (i as f32 * 2.399_963, 3.0 + (i as f32).sqrt());
    ([p[0] + r * a.cos(), p[1] + r * a.sin()], a.to_degrees() + 90.0)
}

pub(crate) fn peds_near(g: &Game, me: u64, p: [f32; 3], r: f32) -> Vec<u64> {
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    let pool = ptr(g.base + g.build.offsets.entity_pools + 3 * 8);
    let (storage, elem, n, flags, occ) = (ptr(pool), u64::from(read::<u32>(pool + 8).unwrap_or(0)), read::<u32>(pool + 0xc).unwrap_or(0), ptr(pool + 0x28), read::<u32>(pool + 0x30).unwrap_or(0));
    (0..u64::from(n.min(4096)))
        .filter(|i| read::<u32>(flags + i * 4).unwrap_or(0) & occ == occ && occ != 0)
        .map(|i| storage + i * elem)
        .filter(|&e| e != me && crate::game::world_position(e).is_some_and(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < r))
        .collect()
}

fn nearby_model(g: &Game, me: u64, p: [f32; 3]) -> Option<u64> {
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    let mine = read::<u64>(ptr(me + 0x20) + 0x60);
    let (base, near) = (g.base, peds_near(g, me, p, 100.0));
    let civil = crate::scriptthread::call(move || {
        near.into_iter().filter(|&e| native(IS_PED_A_COP, &crate::scriptthread::handle_of(base, e)).is_some_and(|r| r[0] & 0xff == 0)).collect::<Vec<_>>()
    })?;
    let mut keys: Vec<u64> = civil.into_iter().filter_map(|e| read::<u64>(ptr(e + 0x20) + 0x60)).filter(|&k| k != 0 && Some(k) != mine).collect();
    keys.sort_unstable();
    keys.dedup();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize);
    keys.get(t % keys.len().max(1)).copied()
}

fn ped_model() -> Result<(u64, String), String> {
    let (key, name) = chosen();
    if valid_ped(key) { Ok((key, name)) } else { Err(format!("{name} is not a valid person here")) }
}

fn valid_ped(key: u64) -> bool {
    crate::scriptthread::call(move || [IS_MODEL_VALID, IS_MODEL_A_PED].iter().all(|&id| native(id, &[key]).is_some_and(|r| r[0] & 0xff != 0))) == Some(true)
}

pub fn spawn_story(g: &Game, key: u64) -> Result<[u64; 2], String> {
    let Ok(me) = crate::game::player_ped(g) else { return Err(tr("no player").into()) };
    let Some(p) = crate::game::world_position(me) else { return Err(tr("no player").into()) };
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    let story = peds_near(g, me, p, 300.0).into_iter().filter(|&e| read::<u64>(ptr(e + 0x20) + 0x60).is_some_and(|k| is_story(g, k))).count();
    if story >= STORY_MAX {
        return Err(format!("{story} story characters around already ({STORY_MAX} at a time, they are heavy)"));
    }
    if !valid_ped(key) {
        return Err(tr("not a valid person here").into());
    }
    let (xy, heading) = spot(p, 0);
    let z = crate::spawn::ground_z(g, xy[0], xy[1], p[2] + 3.0).map_or(p[2], |z| z + 1.0);
    let (ped, _) = create(g, key, [xy[0], xy[1], z], heading, |_, _| {}).ok_or(tr("could not make her here"))?;
    crate::outfit::dress_default(g, ped, key);
    Ok(ped)
}

fn create(g: &Game, model: u64, at: [f32; 3], heading: f32, setup: fn([u64; 2], [u64; 2])) -> Option<([u64; 2], u64)> {
    let v = crate::scriptthread::v3(at);
    let (ped, thread) = crate::scriptspawn::run_task(g, has_ped_task, PED_TASK, CREATE_PED, move |token| {
        vec![model, v[0], v[1], f(heading), 0, 1, 0, 0, 0, 1, 0, 0, u64::from(token)]
    })?;
    if ped[0] == 0 {
        log!("people: no ped from model {model:016x}");
        return None;
    }
    crate::scriptthread::call_in(thread, has_ped_task, std::time::Duration::from_secs(5), move || {
        let me = native(PLAYER_PED_ID, &[]).map_or([0, 0], |r| [r[0], r[1]]);
        native(FREEZE_WAITING_ON_COLLISION, &[ped[0], ped[1], 1]);
        setup(ped, me);
    });
    Some((ped, thread))
}

pub fn spawn(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let (model, name) = match ped_model() {
        Ok(m) => m,
        Err(e) => return e,
    };
    let mut n = COUNTS[COUNT.load(Ordering::Relaxed) % COUNTS.len()];
    let capped = is_story(g, model) && n > STORY_MAX;
    if capped {
        n = STORY_MAX;
    }
    let made = (0..n)
        .filter(|&i| {
            let (xy, heading) = spot(p, i);
            let z = crate::spawn::ground_z(g, xy[0], xy[1], p[2] + 3.0).map_or(p[2], |z| z + 1.0);
            let setup = |ped: [u64; 2], _| {
                native(TASK_STAND_STILL, &[ped[0], ped[1], 0xffff_ffff]);
                native(SET_PED_KEEP_TASK, &[ped[0], ped[1], 1]);
                if native(IS_PED_A_COP, &ped).is_some_and(|r| r[0] & 0xff != 0) {
                    armed(ped, "lo_mission_default_assault");
                } else {
                    let_go(ped);
                }
            };
            create(g, model, [xy[0], xy[1], z], heading, setup).inspect(|(ped, _)| {
                log!("people: {name} {ped:x?}");
                *LAST.lock().unwrap() = Some(*ped);
            })
            .is_some()
        })
        .count();
    if capped {
        format!("spawned {made}/{n} {name} (story characters: {STORY_MAX} at a time, they are heavy)")
    } else {
        format!("spawned {made}/{n} {name}")
    }
}

fn armed(ped: [u64; 2], loadout: &str) {
    native(GIVE_WEAPON_COLLECTION, &[ped[0], ped[1], h(loadout), h("loadout")]);
    draw(ped);
    let_go(ped);
}

fn draw(ped: [u64; 2]) {
    if let Some(w) = native(GET_BEST_PED_WEAPON, &[ped[0], ped[1], 0, 1]).map(|r| r[0] & 0xffff_ffff).filter(|&w| w != 0) {
        native(SET_CURRENT_PED_WEAPON, &[ped[0], ped[1], w, 1, 0, 0, 0, 4]);
    }
}

fn let_go(ped: [u64; 2]) {
    let mut e = ped;
    native(SET_PED_AS_NO_LONGER_NEEDED, &[e.as_mut_ptr() as u64]);
}

fn guard(ped: [u64; 2], me: [u64; 2]) {
    let e = |id: u64, rest: &[u64]| {
        let mut c = vec![ped[0], ped[1]];
        c.extend_from_slice(rest);
        native(id, &c);
    };
    e(0xF7D1_A791_23E6_3D77, &[1, 1]);
    e(0x3AF3_ADE1_3DC2_D490, &[0]);
    e(0xF06F_2889_9500_4337, &[0]);
    e(0x9BA0_14F6_206A_6627, &[4]);
    e(0x9B68_CBAF_97FB_C591, &[h("militaryaccuracy")]);
    e(0x6590_6998_C42C_E8FF, &[h("aggressive")]);
    e(0xC94D_0257_389D_D3F2, &[2]);
    e(0x6DD4_FCE4_5896_28AC, &[0, 0]);
    e(0xEE48_4EF5_2885_1B79, &[f(2.0)]);
    e(0x7D62_226D_37F5_8B53, &[h("rel_player_ally")]);
    if bisect(1) {
        e(SET_PED_COMBAT_ATTRIBUTES, &[7, 1]);
        e(SET_PED_COMBAT_ATTRIBUTES, &[8, 0]);
    }
    e(0x9268_240B_6075_56B2, &[0]);
    e(0x7407_071E_2640_1238, &[0]);
    for seg in 0..4 {
        e(0xEA8C_9C6A_E5A5_C392, &[seg, 1]);
    }
    native(0xC753_288C_9B02_4633, &[me[0], me[1], ped[0], ped[1], 1, 0]);
    e(0x5002_B783_FE5F_3AED, &[0xE0D2_835F]);
    let group = native(0x4B18_598A_0E9D_1ECC, &me).map_or([0, 0], |r| [r[0], r[1]]);
    native(0x4E6F_915D_5756_A313, &[group[0], group[1], 1]);
    e(0x4C0D_B9B8_D1D0_BDBF, &[group[0], group[1], 1]);
    e(0xBF11_3FA5_B6CE_F325, &[1]);
    for enemy in ["rel_player_enemy", "hates_player"] {
        native(SET_RELATIONSHIP_BETWEEN_GROUPS, &[5, h("rel_player_ally"), h(enemy)]);
        native(SET_RELATIONSHIP_BETWEEN_GROUPS, &[5, h(enemy), h("rel_player_ally")]);
    }
}

const SET_PED_COMBAT_ATTRIBUTES: u64 = 0xF86A_1FE6_6088_6B8C;
const SET_PED_CONFIG_FLAG: u64 = 0x40BE_3B9C_E6EC_01B3;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const GET_PLAYER_WANTED_LEVEL: u64 = 0xF674_0262_543A_CD06;
const GET_PLAYER_TARGET_ENTITY: u64 = 0x6637_598F_5199_C222;
const GET_ENTITY_PLAYER_IS_FREE_AIMING_AT: u64 = 0xF47C_F152_597E_83EE;
const GET_MELEE_TARGET_FOR_PED: u64 = 0xED68_02C6_E75C_1611;
const IS_PED_SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7;
const HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY: u64 = 0xEEBC_5379_8491_8413;
const IS_ENTITY_A_PED: u64 = 0xD225_B15A_307E_896E;
const TASK_COMBAT_HATED_TARGETS: u64 = 0x5D64_2A68_7E7D_4A9E;

static TARGET: Mutex<Option<[u64; 2]>> = Mutex::new(None);
static COP_HATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn cop_hate(on: bool) {
    let r = if on { 5 } else { 3 };
    native(SET_RELATIONSHIP_BETWEEN_GROUPS, &[r, h("rel_player_ally"), h("cop")]);
    native(SET_RELATIONSHIP_BETWEEN_GROUPS, &[r, h("cop"), h("rel_player_ally")]);
    COP_HATE.store(on, Ordering::Relaxed);
}

pub static BISECT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(3 | 16);
fn bisect(bit: u8) -> bool {
    BISECT.load(Ordering::Relaxed) & bit != 0
}

pub static COMBAT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn combat_tick(guards: &[[u64; 2]]) {
    if !COMBAT_ON.load(Ordering::Relaxed) {
        return;
    }
    let yes = |id: u64, args: &[u64]| native(id, args).is_some_and(|r| r[0] & 0xff != 0);
    let alive = |p: [u64; 2]| p[0] != 0 && yes(DOES_ENTITY_EXIST, &p) && !yes(IS_PED_DEAD_OR_DYING, &[p[0], p[1], 1]);
    let on_foot = |p: [u64; 2]| native(GET_VEHICLE_PED_IS_USING, &[p[0], p[1], 0]).is_some_and(|r| r[0] == 0);
    let fighting = |p: [u64; 2]| matches!(native(GET_SCRIPT_TASK_STATUS, &[p[0], p[1], 0x15, 0]).map(|r| r[0] as u32), Some(0 | 1));
    let Some(me) = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]) else { return };
    let ready: Vec<[u64; 2]> = guards.iter().copied().filter(|&g| alive(g) && on_foot(g)).collect();

    let wanted = native(GET_PLAYER_WANTED_LEVEL, &me).is_some_and(|r| r[0] as u32 as i32 > 0);
    if wanted != COP_HATE.load(Ordering::Relaxed) {
        cop_hate(wanted);
        for g in &ready {
            if wanted {
                native(TASK_COMBAT_HATED_TARGETS, &[g[0], g[1], 0, 0, f(100.0), 0xffff_ffff, 0, 0, 0, f(-1.0)]);
            } else if fighting(*g) {
                native(CLEAR_PED_TASKS, &[g[0], g[1], 1, 0]);
            }
        }
        log!("people: guards {} the police", if wanted { "fight" } else { "stop fighting" });
    }

    let pid = native(GET_PLAYER_INDEX, &[]).map_or(0, |r| r[0] & 0xffff_ffff);
    let aimed = |id: u64| {
        let mut buf = [0u64; 2];
        yes(id, &[pid, buf.as_mut_ptr() as u64]).then_some(buf).filter(|b| b[0] != 0)
    };
    let target = (if bisect(16) { aimed(GET_ENTITY_PLAYER_IS_FREE_AIMING_AT).or_else(|| aimed(GET_PLAYER_TARGET_ENTITY)) } else { None })
        .or_else(|| native(GET_MELEE_TARGET_FOR_PED, &me).map(|r| [r[0], r[1]]))
        .filter(|&t| t[0] != 0 && t != me && !guards.contains(&t) && yes(IS_ENTITY_A_PED, &t) && alive(t))
        .filter(|&t| yes(IS_PED_SHOOTING, &me) || yes(HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, &[t[0], t[1], me[0], me[1], 1, 1]));
    let mut last = TARGET.lock().unwrap();
    if last.is_some_and(|t| !alive(t)) {
        *last = None;
    }
    if let Some(t) = target
        && *last != Some(t)
    {
        let sent: Vec<i32> = ready.iter().map(|&g| attack(g, t, 0)).collect();
        log!("people: guards at the player's target {t:x?}: {sent:?}");
        *last = Some(t);
    }
}

pub fn combat_end() {
    if COP_HATE.load(Ordering::Relaxed) {
        cop_hate(false);
    }
    *TARGET.lock().unwrap() = None;
}

const GUARD_LOADOUTS: [&str; 5] = [
    "lo_mission_default_assault",
    "lo_mission_default_smg_tactical",
    "lo_mission_default_shotgun_pump",
    "lo_coa_ship_sniper",
    "lo_air_final_kordell_heavy",
];

pub static SQUAD_MIX: AtomicUsize = AtomicUsize::new(0);
const MANDY_VICKI: [(u64, &str); 2] = [(0x9546_0bfd_b390_7738, "cs_mandy"), (0x6307_3d1e_e4a0_783a, "cs_vicki")];

pub fn squad_label() -> String {
    match SQUAD_MIX.load(Ordering::Relaxed) % 2 {
        0 => format!("{}: {}", tr("Bodyguards"), model_name()),
        _ => format!("{}: Mandy & Vicki", tr("Bodyguards")),
    }
}

pub fn guard_size() -> usize {
    GUARD_SIZES[GUARD_COUNT.load(Ordering::Relaxed) % GUARD_SIZES.len()]
}

pub fn guard_count_label() -> String {
    format!("{}: {}", tr("Guards"), guard_size())
}

pub fn cycle_guard_count() -> String {
    GUARD_COUNT.store((GUARD_COUNT.load(Ordering::Relaxed) + 1) % GUARD_SIZES.len(), Ordering::Relaxed);
    guard_count_label()
}

pub fn prev_guard_count() -> String {
    GUARD_COUNT.store((GUARD_COUNT.load(Ordering::Relaxed) + GUARD_SIZES.len() - 1) % GUARD_SIZES.len(), Ordering::Relaxed);
    guard_count_label()
}

pub fn reset_picks() {
    *MODEL.lock().unwrap() = (0, String::new());
    COUNT.store(0, Ordering::Relaxed);
    GUARD_COUNT.store(3, Ordering::Relaxed);
    SQUAD_MIX.store(0, Ordering::Relaxed);
    NEAR_ACT.store(0, Ordering::Relaxed);
}

pub fn cycle_squad() -> String {
    SQUAD_MIX.fetch_add(1, Ordering::Relaxed);
    squad_label()
}

pub fn bodyguards(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    if has_guards() {
        dismiss(g);
    }
    let mix = SQUAD_MIX.load(Ordering::Relaxed) % 2 == 1;
    let chosen = match ped_model() {
        Ok(m) => m,
        Err(e) if !mix => return e,
        Err(_) => (0, String::new()),
    };
    let mut made = 0;
    for i in 0..guard_size() {
        let ((model, name), nth) = if mix { ((MANDY_VICKI[i % 2].0, MANDY_VICKI[i % 2].1.to_string()), i / 2) } else { (chosen.clone(), i) };
        let (xy, heading) = spot(p, i);
        let z = crate::spawn::ground_z(g, xy[0], xy[1], p[2] + 3.0).map_or(p[2], |z| z + 1.0);
        if let Some((ped, thread)) = create(g, model, [xy[0], xy[1], z], heading, guard) {
            log!("people: bodyguard {name} {ped:x?} (thread {thread})");
            passenger_index(ped, thread, i);
            crate::outfit::wear_outfit(g, ped, model, nth);
            let l = GUARD_LOADOUTS[i % GUARD_LOADOUTS.len()];
            loadout(g, ped, l);
            crate::scriptthread::call(move || draw(ped));
            log!("people: guard {i} {l}");
            crate::outfit::new_guard(g, ped);
            let mut gs = GUARDS.lock().unwrap();
            gs.0.push(ped);
            gs.1 = thread;
            made += 1;
        }
    }
    RIDE.lock().unwrap().game = Some(*g);
    format!("{made} {}", squad_label().to_lowercase())
}

fn loadout(g: &Game, ped: [u64; 2], name: &str) {
    let l = h(name);
    let r = crate::scriptspawn::run_task(g, has_int_task, INT_TASK, GIVE_LOADOUT, move |token| vec![ped[0], ped[1], l, h("LoadOut"), 0, u64::from(token)]);
    log!("people: loadout {name} -> {:x?}", r.map(|x| x.0));
}

fn draw_armed(ped: [u64; 2]) -> bool {
    (0..20).any(|_| {
        crate::nap(std::time::Duration::from_millis(100));
        crate::scriptthread::call(move || {
            draw(ped);
            native(IS_PED_ARMED, &[ped[0], ped[1], 7]).is_some_and(|r| r[0] & 0xff != 0)
        }) == Some(true)
    })
}

fn attack(ped: [u64; 2], target: [u64; 2], fl: u64) -> i32 {
    native(REGISTER_TARGET, &[ped[0], ped[1], target[0], target[1], 1]);
    native(TASK_COMBAT_PED, &[ped[0], ped[1], target[0], target[1], fl, 0, 0xffff_ffff, 0]);
    native(GET_SCRIPT_TASK_STATUS, &[ped[0], ped[1], 0x15, 0]).map_or(-1, |r| r[0] as u32 as i32)
}

pub fn enemy(g: &Game, ahead: f32) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let Some(model) = nearby_model(g, me, p) else { return tr("nobody around to copy").into() };
    let fw = read::<[f32; 2]>(me + 0x50).unwrap_or([0.0, 1.0]);
    let (x, y) = (p[0] + fw[0] * ahead, p[1] + fw[1] * ahead);
    let z = crate::spawn::ground_z(g, x, y, p[2] + 3.0).map_or(p[2], |z| z + 1.0);
    let Some((ped, thread)) = create(g, model, [x, y, z], 0.0, hostile) else { return tr("no enemy").into() };
    loadout(g, ped, "lo_mission_default_assault");
    let st = crate::scriptthread::call_in(thread, has_ped_task, std::time::Duration::from_secs(5), move || {
        let me = native(PLAYER_PED_ID, &[]).map_or([0, 0], |r| [r[0], r[1]]);
        attack(ped, me, 0)
    });
    let armed = draw_armed(ped);
    format!("enemy {:x} {:x} armed {armed} status {:?}", ped[0], ped[1], st.map(|x| x.0))
}

fn hostile(ped: [u64; 2], _: [u64; 2]) {
    native(SET_ENTITY_AS_MISSION_ENTITY, &[ped[0], ped[1], 1, 1]);
    native(SET_PED_RELATIONSHIP_GROUP_HASH, &[ped[0], ped[1], h("rel_player_enemy")]);
    native(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[ped[0], ped[1], 1]);
    native(0x8371_2836_8F5D_2EEC, &[ped[0], ped[1], 0, 0]);
    native(0xC94D_0257_389D_D3F2, &[ped[0], ped[1], 2]);
    native(SET_PED_COMBAT_INFO, &[ped[0], ped[1], h("aggressive")]);
}

const ENEMY_RANGE: f32 = 50.0;

pub fn spawn_enemies(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let (mut model, mut name) = match ped_model() {
        Ok(m) => m,
        Err(e) => return e,
    };
    let n = COUNTS[COUNT.load(Ordering::Relaxed) % COUNTS.len()];
    let n = if is_story(g, model) { n.min(STORY_MAX) } else { n };
    let turn = (crate::spawn::random() % 360) as f32;
    let mut peds = Vec::new();
    for i in 0..n {
        let a = (turn + i as f32 * 360.0 / n as f32).to_radians();
        let r = ENEMY_RANGE + (crate::spawn::random() % 9) as f32 - 4.0;
        let (x, y) = (p[0] + r * a.cos(), p[1] + r * a.sin());
        let z = crate::spawn::ground_z(g, x, y, p[2] + 10.0).map_or(p[2], |z| z + 1.0);
        let heading = (p[1] - y).atan2(p[0] - x).to_degrees() - 90.0;
        let Some((ped, thread)) = create(g, model, [x, y, z], heading, hostile) else { continue };
        if peds.is_empty() && crate::scriptthread::call(move || native(IS_PED_A_COP, &ped).is_some_and(|r| r[0] & 0xff != 0)) == Some(true) {
            delete(ped);
            let Some(k) = nearby_model(g, me, p) else { return format!("{name} is law (won't attack) and nobody around to copy") };
            (model, name) = (k, tr("a local (law won't attack)").into());
            let Some(made) = create(g, model, [x, y, z], heading, hostile) else { continue };
            peds.push((made.0, made.1, i));
            continue;
        }
        peds.push((ped, thread, i));
    }
    for &(ped, _, i) in &peds {
        loadout(g, ped, GUARD_LOADOUTS[i % GUARD_LOADOUTS.len()]);
    }
    for &(ped, thread, _) in &peds {
        crate::scriptthread::call_in(thread, has_ped_task, std::time::Duration::from_secs(5), move || {
            let me = native(PLAYER_PED_ID, &[]).map_or([0, 0], |r| [r[0], r[1]]);
            attack(ped, me, 0);
            native(SET_PED_KEEP_TASK, &[ped[0], ped[1], 1]);
        });
    }
    for _ in 0..20 {
        crate::nap(std::time::Duration::from_millis(100));
        let list: Vec<[u64; 2]> = peds.iter().map(|x| x.0).collect();
        crate::scriptthread::call(move || list.iter().for_each(|&ped| draw(ped)));
    }
    for &(ped, thread, _) in &peds {
        crate::scriptthread::call_in(thread, has_ped_task, std::time::Duration::from_secs(5), move || let_go(ped));
        log!("people: enemy {name} {ped:x?}");
    }
    format!("{} of {n} enemies ({name}) ~{ENEMY_RANGE:.0} m away", peds.len())
}

pub fn fight(peds: Vec<[u64; 2]>, target: Option<[u64; 2]>) -> usize {
    crate::scriptthread::call_in(0, has_ped_task, std::time::Duration::from_secs(5), move || {
        peds.iter()
            .filter(|p| native(DOES_ENTITY_EXIST, &p[..]).is_some_and(|r| r[0] & 0xff != 0))
            .inspect(|p| match target {
                Some(t) => {
                    native(0xF845_3B7B_0E99_1B7B, &[p[0], p[1], t[0], t[1], 0, 0, 0xffff_ffff, 0]);
                }
                None => {
                    native(0x5D64_2A68_7E7D_4A9E, &[p[0], p[1], 0, 0, f(100.0), 0xffff_ffff, 0, 0, 0, f(-1.0)]);
                }
            })
            .count()
    })
    .map_or(0, |r| r.0)
}

pub fn delete(ped: [u64; 2]) -> String {
    let r = crate::scriptthread::call_in(0, has_ped_task, std::time::Duration::from_secs(5), move || {
        let mut e = ped;
        native(SET_ENTITY_AS_MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        native(DELETE_PED, &[e.as_mut_ptr() as u64]);
        native(DOES_ENTITY_EXIST, &ped).is_some_and(|r| r[0] & 0xff != 0)
    });
    format!("{:?}", r.map(|(still, t)| if still { format!("still there (thread {t})") } else { "deleted".into() }))
}

pub fn dismiss(_g: &Game) -> String {
    let (list, _) = std::mem::take(&mut *GUARDS.lock().unwrap());
    RIDE.lock().unwrap().cars.clear();
    crate::scriptthread::call(combat_end);
    let r = crate::scriptthread::call_in(0, has_ped_task, std::time::Duration::from_secs(5), move || {
        let me = native(PLAYER_PED_ID, &[]).map_or([0, 0], |r| [r[0], r[1]]);
        let mut list = list;
        for p in group_members(me) {
            if !list.contains(&p) {
                list.push(p);
            }
        }
        let n = list.len();
        for ped in list {
            if native(DOES_ENTITY_EXIST, &ped).is_none_or(|r| r[0] & 0xff == 0) {
                continue;
            }
            native(0xF304_3095_112D_FF9F, &[me[0], me[1], ped[0], ped[1], 1, 1]);
            native(0x8D79_96B6_1B2A_921B, &[ped[0], ped[1], 0xE0D2_835F]);
            native(0xBF11_3FA5_B6CE_F325, &[ped[0], ped[1], 0]);
            native(SET_ENTITY_AS_MISSION_ENTITY, &[ped[0], ped[1], 1, 1]);
            let mut e = ped;
            native(DELETE_PED, &[e.as_mut_ptr() as u64]);
        }
        n
    });
    match r {
        Some((n, _)) => format!("{n} bodyguards dismissed"),
        None => tr("could not reach the bodyguards' script").into(),
    }
}

fn group_members(me: [u64; 2]) -> Vec<[u64; 2]> {
    let Some(group) = native(GET_PED_GROUP_INDEX, &me).map(|r| [r[0], r[1]]) else { return Vec::new() };
    let (mut leader, mut size) = ([0u64; 2], [0u64; 2]);
    native(GET_GROUP_SIZE, &[group[0], group[1], leader.as_mut_ptr() as u64, size.as_mut_ptr() as u64]);
    (0..(size[0] as u32).min(16))
        .filter_map(|i| native(GET_PED_AS_GROUP_MEMBER, &[group[0], group[1], u64::from(i)]).map(|r| [r[0], r[1]]))
        .filter(|p| p[0] != 0 && *p != me)
        .collect()
}

fn bury_dead() {
    let dead: Vec<[u64; 2]> = GUARDS.lock().unwrap().0.iter().copied().filter(|p| {
        native(DOES_ENTITY_EXIST, p).is_none_or(|r| r[0] & 0xff == 0) || native(IS_PED_DEAD_OR_DYING, &[p[0], p[1], 1]).is_some_and(|r| r[0] & 0xff != 0)
    }).collect();
    if dead.is_empty() {
        return;
    }
    GUARDS.lock().unwrap().0.retain(|p| !dead.contains(p));
    for mut p in dead {
        native(SET_PED_AS_NO_LONGER_NEEDED, &[p.as_mut_ptr() as u64]);
    }
}

pub fn give_one(g: &Game, w: u32, preset: u32, last: u64) -> Option<u64> {
    let r = crate::scriptspawn::run_task(g, has_int_task, INT_TASK, GIVE_WEAPON, move |token| {
        let me = native(PLAYER_PED_ID, &[]).map_or([0, 0], |r| [r[0], r[1]]);
        vec![me[0], me[1], 0, 0, u64::from(w) | u64::from(preset) << 32, 0xffff_ffff_0000_0002, h("default") << 32, last, 0, u64::from(token)]
    });
    log!("people: give {w:08x} preset {preset:08x} -> {:x?}", r.map(|x| x.0));
    r.map(|x| x.0[0])
}

pub fn equip(w: u32) -> Option<()> {
    crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        native(SET_CURRENT_PED_WEAPON, &[me[0], me[1], u64::from(w), 1, 0, 0, 0, 4]).map(|_| ())
    })
    .flatten()
}

pub static AUTO_SUPPRESSOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub static EQUIP_IN_HAND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

// All 117 GTA VI 1.0.2.1 weapons & tools (56 core firearms/items + full Kerosene weapon table),
// dynamically filtered by IS_WEAPON_VALID when attached to the running game.
// Tuple: (hash, English name, Brazilian Portuguese name).
pub const CONFIRMED_WEAPONS: [(u32, &str, &str); 117] = [
    // Assault / Tactical Rifles
    (0x5DD5_E66D, "Kozlov KZ-59 (Assault Rifle)", "Kozlov KZ-59 (Fuzil de Assalto)"),
    (0x01B4_2DD9, "Kozlov Hind (Assault Rifle)", "Kozlov Hind (Fuzil de Assalto)"),
    (0xD20C_3144, "AdB FRA (Battle Rifle)", "AdB FRA (Fuzil de Batalha)"),
    (0x1CDD_313E, "Hillinger Heathen (Bullpup Rifle)", "Hillinger Heathen (Fuzil Bullpup)"),
    (0x298D_4E30, "Duke 556 (Carbine Rifle)", "Duke 556 (Carabina)"),
    (0xB371_B958, "Vom Feuer VF-G1 (Special Rifle)", "Vom Feuer VF-G1 (Fuzil Especial)"),
    (0xE685_E32F, "Hawk & Little Mediator (Carbine)", "Hawk & Little Mediator (Carabina Tática)"),
    (0x7708_0F3E, "Wortham W-14 (Hunting Rifle)", "Wortham W-14 (Rifle de Caça)"),
    (0xACBF_3E81, "Hillinger M306 (Marksman Rifle)", "Hillinger M306 (Rifle de Precisão)"),
    (0xCF33_9C0D, "Hillinger M306 TMR (Marksman Rifle)", "Hillinger M306 TMR (Rifle Tático)"),
    (0x5694_B416, "Wortham W-22 (Sporting Rifle)", "Wortham W-22 (Rifle Esportivo)"),
    // SMGs
    (0x78F7_8BAD, "AdB PD-90 (Assault SMG)", "AdB PD-90 (Submetralhadora de Assalto)"),
    (0x42A2_194A, "Schlamm DW-9 (Combat PDW)", "Schlamm DW-9 (SMG PDW de Combate)"),
    (0x9B87_7501, "Vom Feuer VF5 (Compact SMG)", "Vom Feuer VF5 (Submetralhadora Compacta)"),
    (0xEDDA_1BF8, "Vom Feuer VF5C (Compact SMG)", "Vom Feuer VF5C (SMG Compacta)"),
    (0x5EA6_E528, "BZI Vatra (Heavy SMG)", "BZI Vatra (Submetralhadora Pesada)"),
    (0x817F_229B, "Zhang Wu Type 9 (Machine Pistol)", "Zhang Wu Type 9 (Pistola Metralhadora)"),
    (0x241C_85A2, "Wortham W-10 (Micro SMG)", "Wortham W-10 (Micro SMG)"),
    (0x3B20_9582, "Deever Tech DSG (Tactical SMG)", "Deever Tech DSG (Submetralhadora Tática)"),
    // Shotguns
    (0x8A47_693C, "Goodwin Comshot 12 (Shotgun)", "Goodwin Comshot 12 (Escopeta)"),
    (0x6231_5124, "Kozlov KVGA-12 (Auto Shotgun)", "Kozlov KVGA-12 (Escopeta Automática)"),
    (0xA4C5_1AAE, "Girardi Super400 (Combat Shotgun)", "Girardi Super400 (Escopeta de Combate)"),
    (0x218C_BD7D, "Girardi Verro (Shotgun)", "Girardi Verro (Escopeta)"),
    (0x6EE1_85AC, "Mason & Keen Longshot (Double Shotgun)", "Mason & Keen Longshot (Escopeta Cano Duplo)"),
    (0xDD26_FA33, "Mason & Keen Shortstraw (Shotgun)", "Mason & Keen Shortstraw (Escopeta Curta)"),
    (0xF238_661C, "Fortune & Son Moreland 850 (Pump Shotgun)", "Fortune & Son Moreland 850 (Escopeta Pump)"),
    (0x73C0_E6BD, "Fortune & Son Gorse 425 (Shotgun)", "Fortune & Son Gorse 425 (Escopeta)"),
    (0x3A7F_4DE1, "Shrewsbury Drifter (Sawed-Off Shotgun)", "Shrewsbury Drifter (Escopeta Cano Serrado)"),
    (0xF6A4_9C8C, "Shrewsbury Hobo (Shotgun)", "Shrewsbury Hobo (Escopeta)"),
    (0x2E40_179C, "Girardi AZ1200 (Semi-Auto Shotgun)", "Girardi AZ1200 (Escopeta Semiautomática)"),
    // Snipers
    (0x13A8_DC79, "Fortune & Son Laird 350 (Sniper)", "Fortune & Son Laird 350 (Sniper)"),
    (0xF6F0_83A9, "Fairview FF-50 (Heavy Sniper)", "Fairview FF-50 (Sniper Pesada)"),
    (0x3DB0_3763, "Shrewsbury SM-69 (Hunter Sniper)", "Shrewsbury SM-69 (Sniper de Caça)"),
    (0xC4E9_D4ED, "Shrewsbury SMS-01 (Sniper)", "Shrewsbury SMS-01 (Sniper)"),
    (0x2F82_4957, "Fairview FF-SR (Service Sniper)", "Fairview FF-SR (Sniper Militar)"),
    // Pistols
    (0xA0F6_D6A7, "Scorpio Nipper .38 (Pistol)", "Scorpio Nipper .38 (Pistola)"),
    (0x29EB_8AE0, "Fairview Kalinga .50 (Pistol)", "Fairview Kalinga .50 (Pistola .50)"),
    (0x362C_337E, "Girardi ES9 (Military Pistol)", "Girardi ES9 (Pistola Militar)"),
    (0xB46F_4EFE, "Girardi ES18 (Pistol)", "Girardi ES18 (Pistola)"),
    (0x5875_B5DC, "Klose K17 (Polymer Pistol)", "Klose K17 (Pistola de Polímero)"),
    (0x58A6_DAA2, "Klose K17 MCD (Pistol)", "Klose K17 MCD (Pistola)"),
    (0x6370_1876, "Duke 1922 (Service Pistol)", "Duke 1922 (Pistola de Serviço)"),
    (0x9FCA_D864, "Schlamm DRX (Tactical Pistol)", "Schlamm DRX (Pistola Tática)"),
    (0xCECD_88AB, "Arras Flasher (Flare Pistol)", "Arras Flasher (Pistola Sinalizadora)"),
    (0xF591_E1D5, "Coil Shocker (Stun Gun)", "Coil Shocker (Taser / Arma de Choque)"),
    // Revolvers
    (0xB094_2FB7, "Hawk & Little .38 (Revolver)", "Hawk & Little .38 (Revólver)"),
    (0x40C2_BFB8, "Wortham WCR1 (Compact Revolver)", "Wortham WCR1 (Revólver Compacto)"),
    (0xA96D_4140, "Scorpio Akulus (Heavy Revolver)", "Scorpio Akulus (Revólver Pesado)"),
    (0x796A_1F2A, "Hawk & Little Morgan (Long Revolver)", "Hawk & Little Morgan (Revólver Longo)"),
    (0x6390_0E61, "Duke Mustang .357 (Magnum Revolver)", "Duke Mustang .357 (Revólver Magnum)"),
    // Heavy & Launchers
    (0xD188_2243, "AdB M350 (Combat MG)", "AdB M350 (Metralhadora de Combate)"),
    (0xF2FB_85F4, "Goodwin LMG 6 (Heavy MG)", "Goodwin LMG 6 (Metralhadora Pesada)"),
    (0x9A60_5B86, "Hillinger Boomer (Compact Launcher)", "Hillinger Boomer (Lança-Granadas Compacto)"),
    (0x7115_D13A, "Deever Tech GLR40 (Grenade Launcher)", "Deever Tech GLR40 (Lança-Granadas)"),
    (0x1FEF_3CBD, "Hauners H-AT (RPG Launcher)", "Hauners H-AT (Lança-Foguetes RPG)"),
    (0x9C77_67FE, "Arras Bullhead (Speargun Launcher)", "Arras Bullhead (Arpão)"),
    // Melee & Tools (47)
    (0x4969_611C, "Combat Knife (Melee)", "Faca de Combate (Corpo a Corpo)"),
    (0x6B99_2EEE, "Hunting Knife (Melee)", "Faca de Caça (Corpo a Corpo)"),
    (0x8D61_85FC, "Bushcraft Knife (Melee)", "Faca Bushcraft (Corpo a Corpo)"),
    (0x98E7_9C22, "Chef's Knife (Melee)", "Faca de Chef (Corpo a Corpo)"),
    (0xD5B2_8DE0, "Cleaver (Melee)", "Cutelo (Corpo a Corpo)"),
    (0xEC26_DA4A, "Diving Knife (Melee)", "Faca de Mergulho (Corpo a Corpo)"),
    (0xBB98_E9A9, "EDC Knife (Melee)", "Faca EDC (Corpo a Corpo)"),
    (0x1F1A_340C, "Fillet Knife (Melee)", "Faca de Filé (Corpo a Corpo)"),
    (0xA17B_7528, "Survival Knife (Melee)", "Faca de Sobrevivência (Corpo a Corpo)"),
    (0x3DEF_9F33, "Switchblade (Melee)", "Canivete Automático (Corpo a Corpo)"),
    (0x8A54_5EC9, "Vegetable Knife (Melee)", "Faca de Legumes (Corpo a Corpo)"),
    (0xED6E_6008, "Machete (Melee)", "Facão Machete (Corpo a Corpo)"),
    (0x29E4_8687, "Baseball Bat (Melee)", "Taco de Beisebol (Corpo a Corpo)"),
    (0x185A_E7B8, "Baseball Bat #2 (Melee)", "Taco de Beisebol #2 (Corpo a Corpo)"),
    (0xA856_495A, "Aluminum Bat (Melee)", "Taco de Alumínio (Corpo a Corpo)"),
    (0x3043_58ED, "Baton (Melee)", "Cassetete (Corpo a Corpo)"),
    (0xE957_8D10, "Brass Knuckles (Melee)", "Soco Inglês (Corpo a Corpo)"),
    (0x25DC_BACC, "Pool Cue (Melee)", "Taco de Sinuca (Corpo a Corpo)"),
    (0x027D_F103, "Sledgehammer (Melee)", "Marreta (Corpo a Corpo)"),
    (0xD39B_ACD9, "Crowbar (Melee)", "Pé de Cabra (Corpo a Corpo)"),
    (0x3BB4_EDF6, "Claw Hammer (Melee)", "Martelo de Unha (Corpo a Corpo)"),
    (0x573F_E73A, "Claw Hammer #2 (Melee)", "Martelo de Unha #2 (Corpo a Corpo)"),
    (0xF59F_9D17, "Claw Hammer #3 (Melee)", "Martelo de Unha #3 (Corpo a Corpo)"),
    (0x92B2_4A47, "Club Hammer (Melee)", "Marreta Curta (Corpo a Corpo)"),
    (0x72E7_B75C, "Mallet (Melee)", "Martelo de Borracha (Corpo a Corpo)"),
    (0x2EDA_FB4B, "Pipe (Melee)", "Cano de Ferro (Corpo a Corpo)"),
    (0x2ADA_4BA0, "Pipe Wrench (Melee)", "Chave de Grifo (Corpo a Corpo)"),
    (0xDC97_2F17, "Pipe Wrench #2 (Melee)", "Chave de Grifo #2 (Corpo a Corpo)"),
    (0xC64C_C482, "Torque Wrench (Melee)", "Torquímetro (Corpo a Corpo)"),
    (0x4F9E_6ACE, "Wrench (Melee)", "Chave Inglesa (Corpo a Corpo)"),
    (0x5357_41A4, "Wrench #2 (Melee)", "Chave Inglesa #2 (Corpo a Corpo)"),
    (0x6531_E559, "Wrench #3 (Melee)", "Chave Inglesa #3 (Corpo a Corpo)"),
    (0xFB1F_3128, "Shovel (Melee)", "Pá (Corpo a Corpo)"),
    (0x44B3_E022, "Spade (Melee)", "Pá de Corte (Corpo a Corpo)"),
    (0x7B80_6ACE, "Tennis Racket (Melee)", "Raquete de Tênis (Corpo a Corpo)"),
    (0x0208_AC5F, "Golf Driver (Melee)", "Taco de Golfe Driver (Corpo a Corpo)"),
    (0x1D1E_ABBB, "Golf Putter (Melee)", "Taco de Golfe Putter (Corpo a Corpo)"),
    (0x2B14_D923, "Golf Iron (Melee)", "Taco de Golfe Ferro (Corpo a Corpo)"),
    (0x6D3C_24F6, "Golf Wedge (Melee)", "Taco de Golfe Wedge (Corpo a Corpo)"),
    (0x74FB_F8D2, "Mini Putter (Melee)", "Mini Taco de Golfe (Corpo a Corpo)"),
    (0x6B44_EFE1, "Golf Driver #2 (Melee)", "Taco de Golfe Driver #2 (Corpo a Corpo)"),
    (0xC85C_8AB8, "Golf Iron #2 (Melee)", "Taco de Golfe Ferro #2 (Corpo a Corpo)"),
    (0x2874_E26D, "Golf Putter #2 (Melee)", "Taco de Golfe Putter #2 (Corpo a Corpo)"),
    (0x5B5C_4885, "Mini Putter #2 (Melee)", "Mini Taco de Golfe #2 (Corpo a Corpo)"),
    (0x83B3_9584, "Golf Wedge #2 (Melee)", "Taco de Golfe Wedge #2 (Corpo a Corpo)"),
    (0xEBA4_BBDE, "Flashlight (Tool)", "Lanterna (Ferramenta)"),
    (0xCCCA_787D, "Fishing Rod (Tool)", "Vara de Pesca (Ferramenta)"),
    (0x9B1C_613C, "Binoculars (Tool)", "Binóculos (Ferramenta)"),
    (0xA602_3444, "Camera (Tool)", "Câmera (Ferramenta)"),
    (0xD17E_2826, "Metal Detector (Tool)", "Detector de Metais (Ferramenta)"),
    // Throwables & Fun Items (11)
    (0x25EA_E03C, "Sticky Bomb (Throwable)", "Bomba Adesiva / C4 (Arremessável)"),
    (0x82AC_E2D4, "Flash Grenade (Throwable)", "Granada de Luz / Flashbang (Arremessável)"),
    (0xC24E_18BF, "Frag Grenade (Throwable)", "Granada de Fragmentação (Arremessável)"),
    (0x517A_B3F0, "Molotov (Throwable)", "Coquetel Molotov (Arremessável)"),
    (0xA2FB_1CAE, "Gas Can (Tool)", "Galão de Gasolina (Ferramenta)"),
    (0x665A_20B5, "Basketball (Throwable)", "Bola de Basquete (Arremessável)"),
    (0x300A_EA9F, "Football (Throwable)", "Bola de Futebol Americano (Arremessável)"),
    (0x9BFB_EA47, "Mini Football (Throwable)", "Mini Bola de Futebol Americano (Arremessável)"),
    (0xC35C_9BF1, "Volleyball (Throwable)", "Bola de Vôlei (Arremessável)"),
    (0x4828_1305, "Wheee Disc (Throwable)", "Frisbee (Arremessável)"),
    (0xB77A_8708, "Easter Egg (Throwable)", "Ovo de Páscoa (Arremessável)"),
];

// Exact verified (weaponspec_hash, muzzle_slot_hash, suppressor_mod_hash) pairs for GTA VI 1.0.2.1.
const KNOWN_SUPPRESSORS: [(u32, u32, u32); 23] = [
    (0x5DD5_E66D, 0x39AD_FA62, 0xBF15_79AD), // autorifle_assault (Kozlov KZ-59)
    (0xD20C_3144, 0x8F2B_FA46, 0x45CB_688C), // autorifle_battle (AdB FRA)
    (0x298D_4E30, 0x9D37_D1A6, 0xF70A_EB6B), // autorifle_carbine (Duke 556)
    (0xB371_B958, 0xEB26_E538, 0xE6F7_AF55), // autorifle_special (Vom Feuer VF-G1)
    (0xD188_2243, 0x2367_0BAE, 0x9633_BD93), // heavy_combatmg (AdB M350)
    (0xF2FB_85F4, 0x4084_4537, 0x00E3_51C7), // heavy_gpmg (Goodwin LMG 6)
    (0xA0F6_D6A7, 0x1358_8BF1, 0xFAC5_99CF), // pistol_civilian (Scorpio Nipper .38)
    (0x362C_337E, 0x3861_73CC, 0x42B2_465F), // pistol_military (Girardi ES9)
    (0x5875_B5DC, 0x548C_62F1, 0xA789_560F), // pistol_polymer (Klose K17)
    (0x6370_1876, 0xF750_3AE7, 0x91F5_89DF), // pistol_service (Duke 1922)
    (0x9FCA_D864, 0xCD6D_48B3, 0x2CFF_E32A), // pistol_tactical (Schlamm DRX)
    (0xA4C5_1AAE, 0xCC7F_06B8, 0x44FB_9C6F), // shotgun_combat (Girardi Super400)
    (0x6EE1_85AC, 0x944F_088F, 0xC7EA_A549), // shotgun_double (Mason & Keen Longshot)
    (0xF238_661C, 0xF52C_D30E, 0xEAAF_F938), // shotgun_pumpaction (Moreland 850)
    (0x2E40_179C, 0x7A03_BC8C, 0x153A_DEB3), // shotgun_semiauto (Girardi AZ1200)
    (0x9B87_7501, 0xB778_90EE, 0xEE15_62E6), // smg_compact (Vom Feuer VF5)
    (0x241C_85A2, 0x0AB2_AC21, 0xC892_777A), // smg_micro (Wortham W-10)
    (0x3B20_9582, 0x64BE_7F46, 0xACC1_92B1), // smg_tactical (Deever Tech DSG)
    (0x13A8_DC79, 0x3272_EEDB, 0xEEAD_0309), // sniper_country (Laird 350)
    (0x3DB0_3763, 0xA273_8E95, 0x5CAB_5062), // sniper_hunter (Shrewsbury SM-69)
    (0xE685_E32F, 0x3901_6E3E, 0x4C2E_6A8A), // tacrifle_carbine (Mediator)
    (0x7708_0F3E, 0x25FA_D758, 0xD955_4CCD), // tacrifle_hunting (Wortham W-14)
    (0x5694_B416, 0x21E2_4A4D, 0x4038_C079), // tacrifle_sporting (Wortham W-22)
];

/// Lowercases and strips Portuguese diacritics so searches like "revolver", "lanca",
/// "escopeta automatica" or "faca de caca" match regardless of accents or casing.
pub fn fold_search(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        for lc in ch.to_lowercase() {
            let mapped = match lc {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                other => other,
            };
            out.push(mapped);
        }
    }
    out
}

/// Matches a weapon against a query in EITHER Portuguese or English (accent-insensitive, multi-word).
pub fn weapon_matches_query(
    hash: u32,
    en: &str,
    pt_name: &str,
    cat_en: &str,
    cat_pt: &str,
    query: &str,
) -> bool {
    let q = fold_search(query);
    let mut tokens = q.split_whitespace();
    let Some(first) = tokens.next() else {
        return true;
    };
    let haystack = format!(
        "{} {} {} {} 0x{:08x}",
        fold_search(en),
        fold_search(pt_name),
        fold_search(cat_en),
        fold_search(cat_pt),
        hash
    );
    if !haystack.contains(first) {
        return false;
    }
    tokens.all(|tok| haystack.contains(tok))
}

/// Concise alternate-language hint shown beside the category on weapon cards so both PT-BR and EN
/// are immediately visible without repeating the firearm model name.
pub fn weapon_alt_hint<'a>(en: &'a str, pt_name: &'a str, pt: bool) -> &'a str {
    let alt = if pt { en } else { pt_name };
    let primary = if pt { pt_name } else { en };
    if alt == primary {
        return "";
    }
    if let (Some(p_pre), Some(a_pre)) = (primary.split_once(" ("), alt.split_once(" ("))
        && p_pre.0.eq_ignore_ascii_case(a_pre.0)
        && let Some(inner) = a_pre.1.strip_suffix(')')
    {
        return inner;
    }
    alt
}

/// Resolves a confirmed weapon from a PT-BR name, EN name, partial multi-word query, or `0x...` hash.
pub fn find_confirmed_weapon(query: &str, pt: bool) -> Option<(u32, &'static str)> {
    let q = fold_search(query.trim());
    if q.is_empty() {
        return None;
    }
    let pick = |&(h, en, pt_n): &(u32, &'static str, &'static str)| (h, if pt { pt_n } else { en });
    // 1. Exact match on PT-BR name, EN name, or hex hash
    if let Some(hit) = CONFIRMED_WEAPONS.iter().find(|&&(h, en, pt_n)| {
        fold_search(en) == q || fold_search(pt_n) == q || format!("0x{h:08x}") == q
    }) {
        return Some(pick(hit));
    }
    // 2. Multi-word bilingual contains match
    CONFIRMED_WEAPONS
        .iter()
        .find(|&&(h, en, pt_n)| weapon_matches_query(h, en, pt_n, "", "", &q))
        .map(pick)
}

pub fn weapon_catalog_list() -> Vec<(u32, String, String)> {
    // When attached to the running game, filter via IS_WEAPON_VALID in one single scriptthread batch
    // so only real weapons in the active build are listed (matching Kerosene's validate()).
    let valid_set: Option<std::collections::HashSet<u32>> = crate::scriptthread::call(|| {
        let mut set = std::collections::HashSet::with_capacity(CONFIRMED_WEAPONS.len());
        for &(h, _, _) in &CONFIRMED_WEAPONS {
            if native(IS_WEAPON_VALID, &[u64::from(h)]).is_some_and(|r| r[0] & 0xff != 0) {
                set.insert(h);
            }
        }
        set
    });
    let mut out: Vec<(u32, String, String)> = CONFIRMED_WEAPONS
        .iter()
        .filter(|&&(h, _, _)| valid_set.as_ref().is_none_or(|s| s.is_empty() || s.contains(&h)))
        .map(|&(h, en, pt)| (h, en.to_string(), pt.to_string()))
        .collect();
    out.sort_by(|a, b| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()));
    out
}

// Kerosene's Fit flags for VI_GIVE_ITEM_TO_PED_ASYNC's last cell:
// Keep = equip if there's room; SwapRemove = if that body slot is full (2 long / 2 hand / 1 melee),
// replace one cleanly and remove it instead of dropping it on the floor!
const FIT_KEEP: u64 = 0;
const FIT_SWAP_REMOVE: u64 = 1 | (2 << 32);

fn weapon_carried(weapon: u32) -> bool {
    crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        Some(native(IS_PED_CARRYING_WEAPON, &[me[0], me[1], u64::from(weapon)]).is_some_and(|r| r[0] & 0xff != 0))
    })
    .flatten()
    .unwrap_or(false)
}

fn give_item_fit(g: &Game, weapon: u32, fit: u64) -> bool {
    let r = crate::scriptspawn::run_task(
        g,
        || crate::scriptspawn::owns(KIT_ITEM_TASK),
        KIT_ITEM_TASK,
        GIVE_ITEM_TO_PED,
        move |token| {
            let me = native(PLAYER_PED_ID, &[]).unwrap_or_default();
            vec![me[0], me[1], 0, 0, u64::from(weapon), 0xffff_ffff_0000_0001, h("default") << 32, fit, 0, u64::from(token)]
        },
    );
    r.is_some_and(|x| x.0[0] != 0)
}

fn wait_weapon_carried(weapon: u32, tries: usize) -> bool {
    for _ in 0..tries {
        if weapon_carried(weapon) {
            return true;
        }
        crate::nap(std::time::Duration::from_millis(45));
    }
    weapon_carried(weapon)
}

/// Gives a single weapon cleanly onto the player's body using Kerosene's Keep -> SwapRemove protocol:
/// never drops old weapons on the ground and never refuses when all 2 long / 2 hand / 1 melee slots are full!
fn ensure_carried_clean(g: &Game, weapon: u32) -> bool {
    if weapon_carried(weapon) {
        return true;
    }
    // 1. Try Fit::Keep (uses free body slot with zero swap animation)
    let _ = give_item_fit(g, weapon, FIT_KEEP);
    if wait_weapon_carried(weapon, 8) {
        return true;
    }
    // 2. Body slot full -> Fit::SwapRemove (cleanly replaces & removes old weapon, nothing dropped!)
    let _ = give_item_fit(g, weapon, FIT_SWAP_REMOVE);
    if wait_weapon_carried(weapon, 10) {
        return true;
    }
    // 3. Fallback through worldsmith's give_one path
    let _ = give_one(g, weapon, 0, FIT_SWAP_REMOVE);
    if wait_weapon_carried(weapon, 8) || weapon_owned(weapon) {
        return true;
    }
    false
}

pub fn give_weapon_by_hash(g: &Game, weapon: u32, label: &str) -> String {
    if crate::game::player_ped(g).is_err() {
        return tr("no player").into();
    }
    let ok = ensure_carried_clean(g, weapon);
    if !ok {
        return tr("Weapon not found").into();
    }
    let supp = if AUTO_SUPPRESSOR.load(Ordering::Relaxed) {
        attach_suppressors_to_weapons(g, &[weapon])
    } else {
        0
    };
    refill_owned_ammo(vec![weapon], false);
    if EQUIP_IN_HAND.load(Ordering::Relaxed) {
        equip(weapon);
    }
    invalidate_body_cache();
    if supp > 0 {
        format!("{label} (+{supp} supp)")
    } else {
        label.to_string()
    }
}

pub fn drop_current_weapon() -> String {
    let ok = crate::scriptthread::call(|| {
        let me = native(PLAYER_PED_ID, &[])?;
        native(MAKE_PED_DROP_WEAPON, &[me[0], me[1], 1, 0, 0, 0]);
        Some(true)
    })
    .flatten()
    .unwrap_or(false);
    invalidate_body_cache();
    if crate::lang::is_pt() {
        if ok { "Arma atual solta no chão".into() } else { "Sem personagem ativo".into() }
    } else if ok {
        "Dropped current weapon".into()
    } else {
        "No player".into()
    }
}

pub fn remove_all_ammo() -> String {
    let ok = crate::scriptthread::call(|| {
        let me = native(PLAYER_PED_ID, &[])?;
        native(REMOVE_ALL_PED_AMMO, &[me[0], me[1]]);
        Some(true)
    })
    .flatten()
    .unwrap_or(false);
    if crate::lang::is_pt() {
        if ok { "Toda a munição foi removida".into() } else { "Sem personagem ativo".into() }
    } else if ok {
        "All ammunition removed".into()
    } else {
        "No player".into()
    }
}

// ============================================================================
// 6-Slot Body Loadout Builder & Saved Loadouts (Kerosene-inspired + Auto Suppressor!)
// ============================================================================

/// Body slot kind: 0 = Long Guns (2), 1 = Handguns (2), 2 = Melee (1), 3 = Throwable (1).
pub fn weapon_body_kind(hash: u32) -> usize {
    if let Some((_, en, _)) = CONFIRMED_WEAPONS.iter().find(|&&(h, _, _)| h == hash) {
        match crate::icons::classify_weapon(en) {
            crate::icons::WeaponIcon::Pistol | crate::icons::WeaponIcon::Revolver => 1,
            crate::icons::WeaponIcon::Melee => 2,
            crate::icons::WeaponIcon::Throwable => 3,
            _ => 0, // Rifle, Smg, Shotgun, Sniper, Heavy -> Long Gun slot
        }
    } else {
        0
    }
}

fn carry_class_for_kind(kind: usize) -> i32 {
    match kind {
        0 => 3, // Long gun
        1 => 2, // Handgun
        2 => 1, // Melee / one-of-a-kind
        _ => -1,
    }
}

fn weapon_display_name(hash: u32, pt: bool) -> String {
    if hash == 0 || hash == 0x5595_784F {
        return if pt { "Desarmado".into() } else { "Unarmed".into() };
    }
    if let Some(&(_, en, pt_n)) = CONFIRMED_WEAPONS.iter().find(|&&(h, _, _)| h == hash) {
        let s = if pt { pt_n } else { en };
        // Short clean name without parenthetical suffix for compact body-slot summaries
        s.split_once(" (").map(|(a, _)| a).unwrap_or(s).to_string()
    } else {
        format!("0x{hash:08X}")
    }
}

struct BodyCache {
    at: Option<std::time::Instant>,
    current: u32,
    carried: Vec<u32>,
}

static BODY_CACHE: Mutex<BodyCache> = Mutex::new(BodyCache { at: None, current: 0, carried: Vec::new() });

pub fn invalidate_body_cache() {
    if let Ok(mut c) = BODY_CACHE.lock() {
        c.at = None;
    }
}

fn refresh_body_cache_if_stale() -> (u32, Vec<u32>) {
    {
        let c = BODY_CACHE.lock().unwrap();
        if let Some(t) = c.at && t.elapsed() < std::time::Duration::from_millis(600) {
            return (c.current, c.carried.clone());
        }
    }
    let res = crate::scriptthread::call(|| {
        let me = native(PLAYER_PED_ID, &[])?;
        let mut cur_out = [0u64; 2];
        native(GET_CURRENT_PED_WEAPON, &[me[0], me[1], cur_out.as_mut_ptr() as u64, 0, 0]);
        let cur = cur_out[0] as u32;
        let mut list = Vec::new();
        for &(h, _, _) in &CONFIRMED_WEAPONS {
            let w64 = u64::from(h);
            let carrying = native(IS_PED_CARRYING_WEAPON, &[me[0], me[1], w64]).is_some_and(|r| r[0] & 0xff != 0);
            let got = carrying
                || native(HAS_PED_GOT_WEAPON, &[me[0], me[1], w64, 0xffff_ffff, 0]).is_some_and(|r| r[0] & 0xff != 0);
            if got {
                list.push(h);
            }
        }
        if cur != 0 && cur != 0x5595_784F && !list.contains(&cur) {
            list.push(cur);
        }
        Some((cur, list))
    })
    .flatten();
    let mut c = BODY_CACHE.lock().unwrap();
    if let Some((cur, list)) = res {
        c.at = Some(std::time::Instant::now());
        c.current = cur;
        c.carried = list;
    }
    (c.current, c.carried.clone())
}

/// Returns `(current_in_hand, [long_guns, handguns, melee, throwable])` for the Modern UI status card.
pub fn carried_body_summary(pt: bool) -> (String, [String; 4]) {
    let (cur, carried) = refresh_body_cache_if_stale();
    let mut cols: [Vec<String>; 4] = Default::default();
    for h in carried {
        let k = weapon_body_kind(h);
        cols[k].push(weapon_display_name(h, pt));
    }
    let none = if pt { "Nenhum" } else { "None" };
    let join = |v: &Vec<String>| if v.is_empty() { none.to_string() } else { v.join(", ") };
    (
        weapon_display_name(cur, pt),
        [join(&cols[0]), join(&cols[1]), join(&cols[2]), join(&cols[3])],
    )
}

pub const BUILDER_SLOT_KINDS: [usize; 6] = [0, 0, 1, 1, 2, 3];
static BUILDER_SLOTS: Mutex<[u32; 6]> = Mutex::new([0; 6]); // 0 = Keep

fn choices_for_kind(kind: usize) -> Vec<u32> {
    let mut v: Vec<(u32, &str)> = CONFIRMED_WEAPONS
        .iter()
        .filter(|&&(h, _, _)| weapon_body_kind(h) == kind)
        .map(|&(h, en, _)| (h, en))
        .collect();
    v.sort_by(|a, b| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()));
    v.into_iter().map(|(h, _)| h).collect()
}

pub fn builder_slot_value(slot: usize, pt: bool) -> String {
    let h = BUILDER_SLOTS.lock().unwrap().get(slot).copied().unwrap_or(0);
    if h == 0 {
        if pt { "Manter atual".into() } else { "Keep current".into() }
    } else {
        weapon_display_name(h, pt)
    }
}

pub fn step_builder_slot(slot: usize, forward: bool) -> String {
    if slot >= 6 {
        return String::new();
    }
    let choices = choices_for_kind(BUILDER_SLOT_KINDS[slot]);
    let mut slots = BUILDER_SLOTS.lock().unwrap();
    let cur = slots[slot];
    let cur_idx = if cur == 0 {
        0
    } else {
        choices.iter().position(|&h| h == cur).map(|i| i + 1).unwrap_or(0)
    };
    let total = choices.len() + 1;
    let next_idx = if forward { (cur_idx + 1) % total } else { (cur_idx + total - 1) % total };
    slots[slot] = if next_idx == 0 { 0 } else { choices[next_idx - 1] };
    let val = if slots[slot] == 0 {
        if crate::lang::is_pt() { "Manter atual".into() } else { "Keep current".into() }
    } else {
        weapon_display_name(slots[slot], crate::lang::is_pt())
    };
    val
}

pub fn load_builder_from_carried() -> String {
    invalidate_body_cache();
    let (_, carried) = refresh_body_cache_if_stale();
    let mut by_k: [Vec<u32>; 4] = Default::default();
    for h in carried {
        let k = weapon_body_kind(h);
        if by_k[k].len() < [2, 2, 1, 1][k] {
            by_k[k].push(h);
        }
    }
    let mut slots = BUILDER_SLOTS.lock().unwrap();
    *slots = [
        by_k[0].first().copied().unwrap_or(0),
        by_k[0].get(1).copied().unwrap_or(0),
        by_k[1].first().copied().unwrap_or(0),
        by_k[1].get(1).copied().unwrap_or(0),
        by_k[2].first().copied().unwrap_or(0),
        by_k[3].first().copied().unwrap_or(0),
    ];
    if crate::lang::is_pt() { "Slots preenchidos com suas armas atuais".into() } else { "Builder loaded from carried weapons".into() }
}

pub fn clear_builder() -> String {
    *BUILDER_SLOTS.lock().unwrap() = [0; 6];
    if crate::lang::is_pt() { "Construtor limpo (todos em Manter)".into() } else { "Builder cleared (all Keep)".into() }
}

/// Clean Kerosene-style loadout applicator: removes old weapons of replaced carry classes cleanly
/// (zero drops on the floor!), gives desired weapons via Keep/SwapRemove, attaches suppressors if enabled,
/// refills all ammo, and equips the primary firearm.
pub fn apply_clean_loadout(g: &Game, weapons: &[u32], keep_rest: bool, name: &str) -> String {
    if crate::game::player_ped(g).is_err() {
        return tr("no player").into();
    }
    let caps = [2usize, 2, 1, 1];
    let mut want: [Vec<u32>; 4] = Default::default();
    for &w in weapons {
        if w == 0 {
            continue;
        }
        let k = weapon_body_kind(w);
        if !want[k].contains(&w) && want[k].len() < caps[k] {
            want[k].push(w);
        }
    }
    if want.iter().all(|v| v.is_empty()) {
        return if crate::lang::is_pt() { "Escolha ao menos 1 arma no construtor".into() } else { "Pick at least 1 weapon first".into() };
    }

    invalidate_body_cache();
    let (_, carried_now) = refresh_body_cache_if_stale();
    let mut final_weapons: Vec<u32> = Vec::new();

    for k in 0..3 {
        if want[k].is_empty() {
            continue;
        }
        let have: Vec<u32> = carried_now.iter().copied().filter(|&h| weapon_body_kind(h) == k).collect();
        let mut fin = want[k].clone();
        if keep_rest {
            for &h in &have {
                if fin.len() < caps[k] && !fin.contains(&h) {
                    fin.push(h);
                }
            }
        }
        let need_clear = have.iter().any(|h| !fin.contains(h));
        if need_clear {
            let cls = carry_class_for_kind(k);
            if cls > 0 {
                for _ in 0..4 {
                    let rem_now: Vec<u32> = CONFIRMED_WEAPONS
                        .iter()
                        .map(|&(h, _, _)| h)
                        .filter(|&h| weapon_body_kind(h) == k && weapon_carried(h))
                        .collect();
                    if rem_now.is_empty() {
                        break;
                    }
                    let _ = crate::scriptthread::call(move || {
                        if let Some(me) = native(PLAYER_PED_ID, &[]) {
                            native(REMOVE_PED_WEAPONS_OF_TYPE, &[me[0], me[1], cls as u64]);
                        }
                    });
                    crate::nap(std::time::Duration::from_millis(120));
                }
            }
        }
        for &w in &fin {
            if ensure_carried_clean(g, w) {
                final_weapons.push(w);
            }
        }
    }
    // Throwables
    for &w in &want[3] {
        if ensure_carried_clean(g, w) {
            final_weapons.push(w);
        }
    }

    let supp = if AUTO_SUPPRESSOR.load(Ordering::Relaxed) {
        attach_suppressors_to_weapons(g, &final_weapons)
    } else {
        0
    };
    refill_owned_ammo(final_weapons.clone(), false);
    let _ = crate::scriptthread::call(|| {
        if let Some(me) = native(PLAYER_PED_ID, &[]) {
            native(REFILL_AMMO_IN_CURRENT_PED_WEAPON, &[me[0], me[1]]);
        }
    });
    if let Some(&first) = want[0].first().or_else(|| want[1].first()).or_else(|| final_weapons.first()) {
        equip(first);
    }
    invalidate_body_cache();
    if supp > 0 {
        if crate::lang::is_pt() {
            format!("Loadout \"{name}\" pronto ({} armas, +{supp} silenciadores)", final_weapons.len())
        } else {
            format!("Loadout \"{name}\" ready ({} weapons, +{supp} supp)", final_weapons.len())
        }
    } else if crate::lang::is_pt() {
        format!("Loadout \"{name}\" pronto ({} armas)", final_weapons.len())
    } else {
        format!("Loadout \"{name}\" ready ({} weapons)", final_weapons.len())
    }
}

pub fn profile_names(pt: bool) -> [&'static str; 5] {
    if pt { ["Caça universal", "Caça pesada", "Caça pequena e média", "Furtividade", "Personalizado"] }
    else { ["General hunting", "Big game", "Small and medium game", "Stealth", "Custom"] }
}

fn parse_profile(line: &str) -> Option<[u32; 6]> {
    let slots: [u32; 6] = line.split(',').map(|v| v.parse().ok()).collect::<Option<Vec<_>>>()?.try_into().ok()?;
    slots.iter().any(|&x| x != 0).then_some(slots)
}

#[test]
fn profile_preserves_empty_slots() {
    assert_eq!(parse_profile("0,1,0,0,2,0"), Some([0,1,0,0,2,0]));
    for bad in ["0,0,0,0,0,0","1,2","a,2,3,4,5,6"] { assert!(parse_profile(bad).is_none()); }
}

pub fn profile_action(g: &Game, i: usize, op: usize) -> String {
    let pt = crate::lang::is_pt();
    let name = profile_names(pt)[i];
    let msg = |br: &str, en: &str| format!("{name} · {}", if pt {br} else {en});
    let Some(path) = crate::log::beside(&format!("tekila-profile-{i}.txt")) else {
        return msg("Pasta indisponível", "Folder unavailable");
    };
    let data = match std::fs::read_to_string(&path) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return e.to_string(),
    };
    if op == 0 {
        let slots = *BUILDER_SLOTS.lock().unwrap();
        if slots == [0;6] { return msg("Editor vazio", "Empty editor"); }
        let row = slots.map(|v| v.to_string()).join(",");
        if data.lines().next() != Some(row.as_str()) {
            let tmp = path.with_extension("tmp");
            let out = format!("{}\n{}\n", row, data.lines().next().unwrap_or_default());
            if let Err(e) = std::fs::write(&tmp, out).and_then(|_| std::fs::rename(tmp,path)) {
                return e.to_string();
            }
        }
        return msg("Salvo", "Saved");
    }
    let Some(slots) = data.lines().nth(usize::from(op == 3)).and_then(parse_profile) else {
        return msg("Sem versão salva", "No saved version");
    };
    if slots.iter().any(|&v| v != 0 && !CONFIRMED_WEAPONS.iter().any(|w| w.0 == v)) {
        return msg("Perfil incompatível", "Incompatible profile");
    }
    if op == 1 {
        let items = slots.into_iter().filter(|&v| v != 0).collect::<Vec<_>>();
        return apply_clean_loadout(g, &items, true, name);
    }
    *BUILDER_SLOTS.lock().unwrap() = slots;
    msg("Aberto no editor", "Opened in editor")
}

pub fn apply_builder_loadout(g: &Game) -> String {
    let slots = *BUILDER_SLOTS.lock().unwrap();
    let list: Vec<u32> = slots.into_iter().filter(|&h| h != 0).collect();
    apply_clean_loadout(g, &list, true, if crate::lang::is_pt() { "Personalizado" } else { "Custom" })
}

#[derive(Clone, Debug)]
pub struct SavedLoadout {
    pub name: String,
    pub weapons: Vec<u32>,
}

static SAVED_LOADOUTS: Mutex<Option<Vec<SavedLoadout>>> = Mutex::new(None);

fn saved_loadouts_path() -> std::path::PathBuf {
    crate::log::beside("tekila-loadouts.ini").unwrap_or_else(|| std::path::PathBuf::from("tekila-loadouts.ini"))
}

fn ensure_loadouts_loaded(guard: &mut Option<Vec<SavedLoadout>>) -> &mut Vec<SavedLoadout> {
    if guard.is_none() {
        let mut list = Vec::new();
        if let Ok(txt) = std::fs::read_to_string(saved_loadouts_path()) {
            for line in txt.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                if let Some((nm, body)) = t.split_once('|') {
                    let weapons: Vec<u32> = body
                        .split(',')
                        .filter_map(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
                        .filter(|&h| h != 0)
                        .collect();
                    if !nm.trim().is_empty() && !weapons.is_empty() {
                        list.push(SavedLoadout { name: nm.trim().to_string(), weapons });
                    }
                }
            }
        }
        *guard = Some(list);
    }
    guard.as_mut().unwrap()
}

fn persist_loadouts(list: &[SavedLoadout]) {
    let mut out = String::from("# Tekila Trainer Saved Loadouts: Name|HASH1,HASH2,...\n");
    for lo in list {
        let hs: Vec<String> = lo.weapons.iter().map(|h| format!("{h:08X}")).collect();
        out.push_str(&format!("{}|{}\n", lo.name, hs.join(",")));
    }
    let _ = std::fs::write(saved_loadouts_path(), out);
}

pub fn saved_loadouts_snapshot() -> Vec<SavedLoadout> {
    let mut g = SAVED_LOADOUTS.lock().unwrap();
    ensure_loadouts_loaded(&mut g).clone()
}

fn clean_kit_name(input: &str, fallback: String) -> String {
    let clean: String = input.chars().filter(|c| !c.is_control() && *c != '|').take(40).collect();
    let clean = clean.trim_start_matches([' ', '#']).trim();
    if clean.is_empty() { fallback } else { clean.to_owned() }
}

#[test]
fn kit_names_stay_on_one_ini_line() {
    assert_eq!(clean_kit_name("# Nome|A\n", String::new()), "NomeA");
    assert_eq!(clean_kit_name("|#", "Default".into()), "Default");
}

pub fn save_current_loadout(name: &str) -> String {
    invalidate_body_cache();
    let (_, carried) = refresh_body_cache_if_stale();
    if carried.is_empty() {
        return if crate::lang::is_pt() { "Você não está carregando armas para salvar".into() } else { "You are not carrying any weapons to save".into() };
    }
    let mut g = SAVED_LOADOUTS.lock().unwrap();
    let list = ensure_loadouts_loaded(&mut g);
    let name = clean_kit_name(name, format!("Loadout #{}", list.len() + 1));
    list.push(SavedLoadout { name: name.clone(), weapons: carried });
    persist_loadouts(list);
    if crate::lang::is_pt() { format!("Loadout salvo: {name}") } else { format!("Saved loadout: {name}") }
}

pub fn save_builder_loadout(name: &str) -> String {
    let slots = *BUILDER_SLOTS.lock().unwrap();
    let weapons: Vec<u32> = slots.into_iter().filter(|&h| h != 0).collect();
    if weapons.is_empty() {
        return if crate::lang::is_pt() { "Escolha ao menos 1 arma no construtor".into() } else { "Pick at least 1 weapon first".into() };
    }
    let mut g = SAVED_LOADOUTS.lock().unwrap();
    let list = ensure_loadouts_loaded(&mut g);
    let name = clean_kit_name(name, format!("Custom #{}", list.len() + 1));
    list.push(SavedLoadout { name: name.clone(), weapons });
    persist_loadouts(list);
    if crate::lang::is_pt() { format!("Loadout salvo: {name}") } else { format!("Saved loadout: {name}") }
}

pub fn apply_saved_loadout(g: &Game, idx: usize) -> String {
    let list = saved_loadouts_snapshot();
    let Some(lo) = list.get(idx).cloned() else {
        return if crate::lang::is_pt() { "Loadout não encontrado".into() } else { "Loadout not found".into() };
    };
    apply_clean_loadout(g, &lo.weapons, false, &lo.name)
}

pub fn delete_saved_loadout(idx: usize) -> String {
    let mut g = SAVED_LOADOUTS.lock().unwrap();
    let list = ensure_loadouts_loaded(&mut g);
    if idx >= list.len() {
        return if crate::lang::is_pt() { "Slot inválido".into() } else { "Invalid slot".into() };
    }
    let removed = list.remove(idx);
    persist_loadouts(list);
    if crate::lang::is_pt() { format!("Loadout removido: {}", removed.name) } else { format!("Deleted loadout: {}", removed.name) }
}

pub fn saved_loadout_summary(lo: &SavedLoadout, pt: bool) -> String {
    lo.weapons.iter().map(|&h| weapon_display_name(h, pt)).collect::<Vec<_>>().join(", ")
}

pub fn weapon_catalog_action(g: &Game, action: usize, name: &str) -> String {
    let Some(catalog) = crate::props::data_text("weapons.txt") else { return tr("Weapon catalog unavailable").into() };
    let entries: Vec<_> = catalog.lines().filter_map(|line| {
        let (hash, label) = line.split_once('|')?;
        Some((u32::from_str_radix(hash.trim().strip_prefix("0x")?, 16).ok()?, label.trim()))
    }).collect();
    let valid = |weapon: u32| crate::scriptthread::call(move || {
        native(IS_WEAPON_VALID, &[u64::from(weapon)]).is_some_and(|v| v[0] & 0xff != 0)
    }).unwrap_or(false);

    if action == 207 {
        let pt = crate::lang::is_pt();
        if let Some((weapon, label)) = find_confirmed_weapon(name, pt) {
            return give_weapon_by_hash(g, weapon, label);
        }
        let qf = fold_search(name.trim());
        let Some(&(weapon, label)) = entries.iter().find(|(hash, label)| {
            label.eq_ignore_ascii_case(name)
                || fold_search(label) == qf
                || format!("0x{hash:08x}").eq_ignore_ascii_case(name)
        }) else {
            return tr("Weapon not found").into();
        };
        return give_weapon_by_hash(g, weapon, label);
    }
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-')) {
        return tr("Invalid weapon set name").into();
    }
    let Some(path) = crate::log::beside(&format!("weapon-set-{name}.txt")) else { return tr("Weapon set unavailable").into() };
    if action == 208 {
        let weapons: Vec<_> = entries.into_iter().map(|(weapon, _)| weapon).collect();
        let owned = crate::scriptthread::call(move || {
            let me = native(PLAYER_PED_ID, &[])?;
            Some(weapons.into_iter().filter(|&weapon|
                native(IS_WEAPON_VALID, &[u64::from(weapon)]).is_some_and(|v| v[0] & 0xff != 0)
                && native(HAS_PED_GOT_WEAPON, &[me[0], me[1], u64::from(weapon), 0xffff_ffff, 0]).is_some_and(|v| v[0] & 0xff != 0)
            ).collect::<std::collections::BTreeSet<_>>())
        }).flatten();
        let Some(owned) = owned.filter(|weapons| !weapons.is_empty()) else { return tr("Weapon set unavailable").into() };
        let data = owned.into_iter().map(|weapon| weapon.to_string()).collect::<Vec<_>>().join("\n");
        return if std::fs::write(path, data).is_ok() { tr("Weapon set saved").into() } else { tr("Weapon set unavailable").into() };
    }
    let Ok(data) = std::fs::read_to_string(path) else { return tr("Weapon set unavailable").into() };
    let given = data.lines().filter_map(|line| line.parse::<u32>().ok()).filter(|&weapon|
        valid(weapon) && give_one(g, weapon, 0, 2 << 32).is_some_and(|v| v != 0)
    ).count();
    format!("{}: {given}", tr("Weapons restored"))
}

pub fn give_weapons(g: &Game) -> String {
    let owns = |w: u32| {
        crate::scriptthread::call(move || {
            let me = native(PLAYER_PED_ID, &[])?;
            Some(native(HAS_PED_GOT_WEAPON, &[me[0], me[1], u64::from(w), 0xffff_ffff, 0])?[0] & 0xff != 0)
        })
        .flatten()
        .unwrap_or(true)
    };
    let mut given = 0;
    for w in WEAPONS.into_iter().filter(|&w| !owns(w)) {
        if LONG.contains(&w)
            && let Some(&k) = LONG.iter().find(|&&k| !WEAPONS.contains(&k) && owns(k))
        {
            equip(k);
            crate::nap(std::time::Duration::from_millis(800));
        }
        given += usize::from(give_one(g, w, 0, 2 << 32).is_some_and(|r| r != 0));
    }
    let supp = if AUTO_SUPPRESSOR.load(Ordering::Relaxed) {
        attach_suppressors_to_weapons(g, &WEAPONS)
    } else {
        0
    };
    let owned = crate::scriptthread::call(|| {
        let Some(me) = native(PLAYER_PED_ID, &[]) else { return 0 };
        let mut n = 0;
        for w in WEAPONS.map(u64::from) {
            if native(HAS_PED_GOT_WEAPON, &[me[0], me[1], w, 0xffff_ffff, 0]).is_none_or(|r| r[0] & 0xff == 0) {
                continue;
            }
            n += 1;
            let ty = native(GET_PED_AMMO_TYPE_FROM_WEAPON, &[me[0], me[1], w]).map_or(0, |r| r[0] & 0xffff_ffff);
            let mut max = 0u64;
            native(GET_MAX_AMMO, &[me[0], me[1], &raw mut max as u64, w]);
            if ty != 0 && max as u32 as i32 > 0 {
                native(SET_PED_AMMO_BY_TYPE, &[me[0], me[1], ty, max & 0xffff_ffff, 0x4EB1_D11A]);
            }
        }
        n
    })
    .unwrap_or(0);
    log!("people: weapons given {given}, owned {owned}/{}, suppressors {supp}", WEAPONS.len());
    if supp > 0 {
        format!("{owned}/{} weapons, ammo full (+{supp} supp)", WEAPONS.len())
    } else {
        format!("{owned}/{} weapons, ammo full", WEAPONS.len())
    }
}

// Confirmed working `weaponspec_*_default` kits (every firearm supports a suppressor!).
pub const BUILTIN_KITS: [(&str, &[&[u32]]); 6] = [
    ("Assault kit", &[&[0xB371_B958, 0x298D_4E30, 0x5DD5_E66D], &[0x5875_B5DC]]),
    ("Tactical SMG kit", &[&[0x3B20_9582, 0x9B87_7501, 0x241C_85A2], &[0x9FCA_D864]]),
    ("Shotgun kit", &[&[0xF238_661C, 0xA4C5_1AAE, 0x2E40_179C], &[0x362C_337E]]),
    ("Sniper kit", &[&[0x3DB0_3763, 0x13A8_DC79, 0xF6F0_83A9], &[0x5875_B5DC]]),
    ("Heavy kit", &[&[0xD188_2243, 0xF2FB_85F4], &[0x1FEF_3CBD]]),
    ("Criminal kit", &[&[0x5DD5_E66D], &[0x6370_1876], &[0x6B99_2EEE]]),
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum KitSpec {
    Loadout(u32),
    Weapon { hash: u32, preset: u32, attachments: Vec<(u32, u32)> },
}

fn parse_hash_token(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok().filter(|&v| v != 0)
    } else {
        Some(crate::garage::joaat(s))
    }
}

fn normalize_key(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace([' ', '-'], "_")
}

fn parse_kit_entry(raw: &str) -> Option<KitSpec> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(rest) = raw.strip_prefix("loadout:").or_else(|| raw.strip_prefix("LOADOUT:")) {
        let rest = rest.trim();
        let norm = if rest.starts_with("0x") || rest.starts_with("0X") { rest.to_string() } else { normalize_key(rest) };
        return parse_hash_token(&norm).map(KitSpec::Loadout);
    }
    let mut parts = raw.split('+');
    let head = parts.next()?.trim();
    let (weapon_s, preset) = match head.split_once('@') {
        Some((w, p)) => (w.trim(), parse_hash_token(p)?),
        None => (head, 0),
    };
    let hash = parse_hash_token(weapon_s)?;
    let mut attachments = Vec::new();
    for att in parts {
        let (slot_s, comp_s) = att.split_once(':')?;
        attachments.push((parse_hash_token(slot_s)?, parse_hash_token(comp_s)?));
    }
    Some(KitSpec::Weapon { hash, preset, attachments })
}

fn parse_kit_line(line: &str) -> Option<(String, Vec<KitSpec>)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (name, body) = line.split_once('|')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let specs: Vec<KitSpec> = body.split(',').filter_map(parse_kit_entry).collect();
    (!specs.is_empty()).then(|| (name.to_string(), specs))
}

fn format_kit_line(name: &str, weapons: &[(u32, Vec<(u32, u32)>)]) -> String {
    let entries: Vec<String> = weapons
        .iter()
        .map(|(w, atts)| {
            let mut s = format!("0x{w:08x}");
            for &(slot, comp) in atts {
                s.push_str(&format!("+0x{slot:08x}:0x{comp:08x}"));
            }
            s
        })
        .collect();
    format!("{name} | {}", entries.join(", "))
}

const KITS_HEADER: &str = "\
# Tekila Trainer custom weapon kits (one kit per line)
# Format: KitName | entry1, entry2, ...
# Entries:
#   loadout:<name_or_0xHEX>                   - applies a game loadout
#   <weapon>                                  - gives a weapon
#   <weapon>@<preset>                         - gives a weapon with an attachment preset
#   <weapon>+<slot>:<component>+...           - gives a weapon and attaches inventory components
";

fn upsert_kit_text(existing: &str, name: &str, line: &str) -> String {
    let want = normalize_key(name);
    let mut out: Vec<String> = if existing.trim().is_empty() {
        KITS_HEADER.lines().map(String::from).collect()
    } else {
        existing.lines().map(String::from).collect()
    };
    let mut replaced = false;
    for row in &mut out {
        if let Some((k, _)) = parse_kit_line(row)
            && normalize_key(&k) == want
        {
            *row = line.to_string();
            replaced = true;
            break;
        }
    }
    if !replaced {
        out.push(line.to_string());
    }
    out.join("\n") + "\n"
}

pub fn refill_ammo_only(g: &Game) -> String {
    let filled = refill_ammo(g, &[], false);
    if filled == 0 {
        tr("No ammunition refilled").into()
    } else {
        tr("Ammo types refilled: {count}").replace("{count}", &filled.to_string())
    }
}

fn refill_ammo(g: &Game, extra: &[u32], draw_weapon: bool) -> usize {
    let mut candidates: std::collections::BTreeSet<u32> = WEAPONS.into_iter().chain(LONG).chain(extra.iter().copied()).collect();
    if let Ok(ped) = crate::game::player_ped(g) {
        for item in crate::garage::items(g, ped) {
            if item.hash != 0 {
                candidates.insert(item.hash);
            }
        }
    }
    refill_owned_ammo(candidates.into_iter().collect(), draw_weapon)
}

fn refill_owned_ammo(list: Vec<u32>, draw_weapon: bool) -> usize {
    crate::scriptthread::call(move || {
        let Some(me) = native(PLAYER_PED_ID, &[]) else { return 0 };
        let mut limits = std::collections::BTreeMap::<u64, i32>::new();
        for w in list {
            let w64 = u64::from(w);
            if native(IS_WEAPON_VALID, &[w64]).is_none_or(|r| r[0] & 0xff == 0) {
                continue;
            }
            if native(HAS_PED_GOT_WEAPON, &[me[0], me[1], w64, 0xffff_ffff, 0]).is_none_or(|r| r[0] & 0xff == 0) {
                continue;
            }
            let ty = native(GET_PED_AMMO_TYPE_FROM_WEAPON, &[me[0], me[1], w64]).map_or(0, |r| r[0] & 0xffff_ffff);
            let mut max = 0u64;
            native(GET_MAX_AMMO, &[me[0], me[1], &raw mut max as u64, w64]);
            let max = max as u32 as i32;
            if ty != 0 && max > 0 {
                limits.entry(ty).and_modify(|limit| *limit = (*limit).max(max)).or_insert(max);
            }
        }
        const GET_PED_AMMO_BY_TYPE: u64 = 0xAA86_B93E_C62D_DFCE;
        let ammo = |ty| native(GET_PED_AMMO_BY_TYPE, &[me[0], me[1], ty]).map(|r| r[0] as i32);
        let mut filled = 0;
        for (ty, limit) in limits {
            if let Some(before) = ammo(ty) && before < limit {
                native(SET_PED_AMMO_BY_TYPE, &[me[0], me[1], ty, limit as u64, 0x4EB1_D11A]);
                filled += usize::from(ammo(ty).is_some_and(|after| after > before));
            }
        }
        if draw_weapon { draw([me[0], me[1]]); }
        filled
    })
    .unwrap_or(0)
}

fn apply_loadout_hash(g: &Game, hash: u32, label: &str) -> bool {
    let Some(me) = crate::scriptthread::call(|| native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])).flatten() else {
        return false;
    };
    let task_ok = crate::scriptspawn::run_task(g, has_int_task, INT_TASK, GIVE_LOADOUT, move |token| {
        vec![me[0], me[1], u64::from(hash), h("LoadOut"), 0, u64::from(token)]
    })
    .is_some();
    let ok = task_ok
        || crate::scriptthread::call(move || {
            native(GIVE_WEAPON_COLLECTION, &[me[0], me[1], u64::from(hash), h("loadout")]).is_some()
        })
        .unwrap_or(false);
    log!("people: player loadout {label} ({hash:08x}) -> task={task_ok}, ok={ok}");
    if ok {
        crate::nap(std::time::Duration::from_millis(300));
        refill_ammo(g, &[], true);
    }
    ok
}

// Inventory-item give protocol documented by ACDevkit/Kerosene.
const KIT_ITEM_TASK: u64 = 0xB160_382E_3F59_FF92;
const GIVE_ITEM_TO_PED: u64 = 0xF6B9_0B9A_3B4F_8493;
const IS_PED_CARRYING_WEAPON: u64 = 0x2BD7_4AAD_0D65_E791;

fn give_kit_weapon(g: &Game, weapon: u32) {
    crate::scriptspawn::run_task(g, || crate::scriptspawn::owns(KIT_ITEM_TASK), KIT_ITEM_TASK, GIVE_ITEM_TO_PED, move |token| {
        let me = native(PLAYER_PED_ID, &[]).unwrap_or_default();
        // Keep existing weapons. If the class has no free slot, the game can refuse.
        vec![me[0], me[1], 0, 0, u64::from(weapon), 0xffff_ffff_0000_0001, h("default") << 32, 0, 0, u64::from(token)]
    });
}
fn weapon_owned(weapon: u32) -> bool {
    crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        let w = u64::from(weapon);
        let got = native(HAS_PED_GOT_WEAPON, &[me[0], me[1], w, 0xffff_ffff, 0]).is_some_and(|r| r[0] & 0xff != 0);
        let carry = native(IS_PED_CARRYING_WEAPON, &[me[0], me[1], w]).is_some_and(|r| r[0] & 0xff != 0);
        Some(got || carry)
    })
    .flatten()
    .unwrap_or(false)
}

fn kit_weapon_state(weapon: u32) -> Option<bool> {
    crate::scriptthread::call(move || {
        let w = u64::from(weapon);
        if !native(IS_WEAPON_VALID, &[w]).is_some_and(|r| r[0] & 0xff != 0) {
            return None;
        }
        let me = native(PLAYER_PED_ID, &[])?;
        let got = native(HAS_PED_GOT_WEAPON, &[me[0], me[1], w, 0xffff_ffff, 0]).is_some_and(|r| r[0] & 0xff != 0);
        let carry = native(IS_PED_CARRYING_WEAPON, &[me[0], me[1], w]).is_some_and(|r| r[0] & 0xff != 0);
        Some(got || carry)
    })
    .flatten()
}

pub fn apply_weapon_kit(g: &Game, index: usize) -> String {
    let Some(&(label, weapons)) = BUILTIN_KITS.get(index) else { return tr("Kit unavailable").into() };
    if crate::game::player_ped(g).is_err() {
        return tr("no player").into();
    }
    let mut chosen = Vec::new();
    for alternatives in weapons {
        let mut picked = None;
        for &weapon in *alternatives {
            if kit_weapon_state(weapon).is_some() {
                picked = Some(weapon);
                break;
            }
        }
        if let Some(w) = picked.or_else(|| alternatives.first().copied()) {
            chosen.push(w);
        }
    }
    if chosen.is_empty() {
        return tr("Kit unavailable").into();
    }
    apply_clean_loadout(g, &chosen, false, tr(label))
}

const SUPPRESSOR_TAGS: [u32; 4] = [
    0xC0FB_8A29, // joaat("suppressor")
    0x8437_F98B, // joaat("suppressed")
    0x8FB7_0F4F, // joaat("mod_attachment_suppressor")
    0x74D3_AC3B, // silenced flag hash
];
const COMP_CLASS_RVA: u64 = 0x003b_ecf0;

fn item_db_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn item_db_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes(buf[off..off + 2].try_into().unwrap())
}

fn item_db_u64(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_weapon_child_slots(def_bytes: &[u8]) -> Vec<u32> {
    let meta = item_db_u64(def_bytes, 0x00);
    if !crate::mem::ptr_ok(meta) {
        return Vec::new();
    }
    let mut slots = Vec::new();
    // meta + 0x18 / +0x20: stride-12 entries (u32 slot_hash at +0)
    if let Some(hdr) = crate::mem::read_bytes(meta + 0x18, 12) {
        let arr = item_db_u64(&hdr, 0);
        let cnt = item_db_u16(&hdr, 8).min(64) as usize;
        if cnt > 0 && crate::mem::ptr_ok(arr) && let Some(raw) = crate::mem::read_bytes(arr, cnt * 12) {
            for c in raw.chunks_exact(12) {
                let s = item_db_u32(c, 0);
                if s != 0 && !slots.contains(&s) {
                    slots.push(s);
                }
            }
        }
    }
    // meta + 0x28 / +0x30: stride-4 entries (u32 slot_hash at +0, verified at 0x00d35310 -> 0x055bdf90)
    if let Some(hdr) = crate::mem::read_bytes(meta + 0x28, 12) {
        let arr = item_db_u64(&hdr, 0);
        let cnt = item_db_u16(&hdr, 8).min(64) as usize;
        if cnt > 0 && crate::mem::ptr_ok(arr) && let Some(raw) = crate::mem::read_bytes(arr, cnt * 4) {
            for c in raw.chunks_exact(4) {
                let s = item_db_u32(c, 0);
                if s != 0 && !slots.contains(&s) {
                    slots.push(s);
                }
            }
        }
    }
    slots
}

fn read_item_fit_slots(def_bytes: &[u8]) -> Vec<u32> {
    let arr = item_db_u64(def_bytes, 0x40);
    let cnt = item_db_u16(def_bytes, 0x48).min(64) as usize;
    if cnt == 0 || !crate::mem::ptr_ok(arr) {
        return Vec::new();
    }
    let Some(raw) = crate::mem::read_bytes(arr, cnt * 16) else { return Vec::new() };
    raw.chunks_exact(16).map(|c| item_db_u32(c, 8)).filter(|&s| s != 0).collect()
}

fn read_item_tags(def_bytes: &[u8]) -> Vec<u32> {
    let arr = item_db_u64(def_bytes, 0x30);
    let cnt = item_db_u16(def_bytes, 0x38).min(64) as usize;
    if cnt == 0 || !crate::mem::ptr_ok(arr) {
        return Vec::new();
    }
    let Some(raw) = crate::mem::read_bytes(arr, cnt * 8) else { return Vec::new() };
    raw.chunks_exact(8).map(|c| item_db_u32(c, 0)).filter(|&t| t != 0).collect()
}

/// Scans `item_db` for compatible suppressor attachments `(slot_hash, component_hash)` for each
/// weapon in `weapons` and attaches them via `garage::create_item`.
/// Uses both `item_db` tag hashes and the game's component classifier (`0x003b_ecf0 == 2`).
fn attach_suppressors_to_weapons(g: &Game, weapons: &[u32]) -> usize {
    let Ok(ped) = crate::game::player_ped(g) else { return 0 };
    let mut attached = 0usize;
    let mut remaining = Vec::new();

    // Fast, 100% verified path using exact confirmed (weaponspec_hash, muzzle_slot, suppressor_mod) pairs.
    for &w in weapons {
        let Some(&(_, slot, comp)) = KNOWN_SUPPRESSORS.iter().find(|&&(wh, _, _)| wh == w) else {
            remaining.push(w);
            continue;
        };
        let mut w_ptr = None;
        for _ in 0..12 {
            if let Some(it) = crate::garage::items(g, ped).into_iter().find(|i| i.hash == w) {
                w_ptr = Some(it.ptr);
                break;
            }
            crate::nap(std::time::Duration::from_millis(80));
        }
        let Some(w_ptr) = w_ptr else { continue };
        let cur = crate::garage::items(g, ped);
        if cur.iter().any(|c| c.parent == w_ptr && c.slot == slot && c.hash == comp) {
            attached += 1;
            continue;
        }
        for old in cur.iter().filter(|c| c.parent == w_ptr && c.slot == slot && c.hash != comp) {
            let _ = crate::garage::remove_item(g, ped, old.ptr);
        }
        if crate::garage::create_item(g, ped, w_ptr, slot, comp).is_ok() {
            attached += 1;
        }
    }
    if remaining.is_empty() {
        return attached;
    }

    // Fallback: dynamic `item_db` scan for any other weapon hash.
    let weapons = &remaining;
    let Some(db) = read::<u64>(g.base + g.build.offsets.item_db).filter(|&p| crate::mem::ptr_ok(p)) else {
        return attached;
    };
    let (Some(arr), Some(cnt)) = (
        read::<u64>(db + 0x58).filter(|&p| crate::mem::ptr_ok(p)),
        read::<u16>(db + 0x60),
    ) else {
        return attached;
    };
    let count = (cnt as usize).min(16384);
    if count == 0 {
        return attached;
    }
    let Some(table) = crate::mem::read_bytes(arr, count * 0x68) else { return attached };

    // Collect child attachment slots for each requested weapon.
    let mut weapon_slots: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    let mut all_needed_slots: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    for &w in weapons {
        for entry in table.chunks_exact(0x68) {
            if item_db_u32(entry, 0) == w {
                let slots = read_weapon_child_slots(&entry[8..]);
                for &s in &slots {
                    all_needed_slots.insert(s);
                }
                weapon_slots.insert(w, slots);
                break;
            }
        }
    }
    if all_needed_slots.is_empty() {
        return attached;
    }

    // Find every item in item_db that fits into any of those weapon child slots.
    let mut by_slot: std::collections::BTreeMap<u32, Vec<(u32, u64, u32, Vec<u32>)>> = std::collections::BTreeMap::new();
    let mut candidate_metas: Vec<(u32, u64)> = Vec::new();
    for entry in table.chunks_exact(0x68) {
        let item_hash = item_db_u32(entry, 0);
        if item_hash == 0 {
            continue;
        }
        let def = &entry[8..];
        let fit = read_item_fit_slots(def);
        if !fit.iter().any(|s| all_needed_slots.contains(s)) {
            continue;
        }
        let meta = item_db_u64(def, 0x00);
        let cat = item_db_u32(def, 0x10);
        let tags = read_item_tags(def);
        if crate::mem::ptr_ok(meta) {
            candidate_metas.push((item_hash, meta));
        }
        for s in fit {
            if all_needed_slots.contains(&s) {
                by_slot.entry(s).or_default().push((item_hash, meta, cat, tags.clone()));
            }
        }
    }

    let comp_fn_addr = g.base + COMP_CLASS_RVA;
    let suppressor_hashes: std::collections::HashSet<u32> = if !candidate_metas.is_empty() {
        crate::gamethread::call(move || unsafe {
            let f: unsafe extern "system" fn(u64) -> i32 = std::mem::transmute(comp_fn_addr);
            candidate_metas
                .into_iter()
                .filter(|&(_, meta)| f(meta) == 2)
                .map(|(h, _)| h)
                .collect()
        })
        .unwrap_or_default()
    } else {
        std::collections::HashSet::new()
    };

    for (&w, slots) in &weapon_slots {
        let mut pick: Option<(u32, u32)> = None;
        'outer: for &sl in slots {
            let Some(mods) = by_slot.get(&sl) else { continue };
            for (mh, _meta, _cat, tags) in mods {
                if suppressor_hashes.contains(mh) || tags.iter().any(|t| SUPPRESSOR_TAGS.contains(t)) {
                    pick = Some((sl, *mh));
                    break 'outer;
                }
            }
        }
        let Some((slot, comp)) = pick else { continue };
        let mut w_ptr = None;
        for _ in 0..10 {
            if let Some(it) = crate::garage::items(g, ped).into_iter().find(|i| i.hash == w) {
                w_ptr = Some(it.ptr);
                break;
            }
            crate::nap(std::time::Duration::from_millis(80));
        }
        let Some(w_ptr) = w_ptr else { continue };
        let cur = crate::garage::items(g, ped);
        if cur.iter().any(|c| c.parent == w_ptr && c.slot == slot && c.hash == comp) {
            attached += 1;
            continue;
        }
        for old in cur.iter().filter(|c| c.parent == w_ptr && c.slot == slot && c.hash != comp) {
            let _ = crate::garage::remove_item(g, ped, old.ptr);
        }
        if crate::garage::create_item(g, ped, w_ptr, slot, comp).is_ok() {
            attached += 1;
        }
    }
    attached
}

pub fn apply_loadout_by_name(g: &Game, input: &str) -> String {
    if crate::game::player_ped(g).is_err() {
        return tr("no player").into();
    }
    let raw = input.trim();
    if raw.is_empty() {
        return tr("Enter a loadout name or hash").into();
    }
    let norm = if raw.starts_with("0x") || raw.starts_with("0X") { raw.to_string() } else { normalize_key(raw) };
    let Some(hash) = parse_hash_token(&norm) else { return tr("Kit unavailable").into() };
    if apply_loadout_hash(g, hash, &norm) {
        format!("{norm}: {}", tr("ready"))
    } else {
        tr("Kit unavailable").into()
    }
}

pub fn save_weapon_kit(g: &Game, name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_')) {
        return tr("Invalid kit name").into();
    }
    let Ok(ped) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(path) = crate::log::beside("weapon-kits.txt") else { return tr("Kit unavailable").into() };
    let all = crate::garage::items(g, ped);
    let unique_hashes: Vec<u32> = all.iter().map(|i| i.hash).filter(|&h| h != 0).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let owned_weapons: std::collections::HashSet<u32> = crate::scriptthread::call(move || {
        let Some(me) = native(PLAYER_PED_ID, &[]) else { return std::collections::HashSet::new() };
        unique_hashes
            .into_iter()
            .filter(|&w| {
                let w64 = u64::from(w);
                native(IS_WEAPON_VALID, &[w64]).is_some_and(|r| r[0] & 0xff != 0)
                    && native(HAS_PED_GOT_WEAPON, &[me[0], me[1], w64, 0xffff_ffff, 0]).is_some_and(|r| r[0] & 0xff != 0)
            })
            .collect()
    })
    .unwrap_or_default();
    let mut by_weapon: std::collections::BTreeMap<u32, Vec<(u32, u32)>> = std::collections::BTreeMap::new();
    for item in &all {
        if !owned_weapons.contains(&item.hash) {
            continue;
        }
        let mut atts: Vec<(u32, u32)> = all
            .iter()
            .filter(|c| c.parent == item.ptr && c.slot != 0 && c.hash != 0)
            .map(|c| (c.slot, c.hash))
            .collect();
        atts.sort_unstable();
        atts.dedup();
        let entry = by_weapon.entry(item.hash).or_default();
        if atts.len() >= entry.len() {
            *entry = atts;
        }
    }
    if by_weapon.is_empty() {
        return tr("No owned weapons found to save").into();
    }
    let weapons: Vec<(u32, Vec<(u32, u32)>)> = by_weapon.into_iter().collect();
    let att_count: usize = weapons.iter().map(|(_, a)| a.len()).sum();
    let line = format_kit_line(name, &weapons);
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let updated = upsert_kit_text(&existing, name, &line);
    if std::fs::write(&path, updated).is_err() {
        return tr("Kit unavailable").into();
    }
    log!("people: saved weapon kit '{name}' ({} weapons, {att_count} attachments)", weapons.len());
    tr("Kit saved: {w} weapons, {a} attachments")
        .replacen("{w}", &weapons.len().to_string(), 1)
        .replacen("{a}", &att_count.to_string(), 1)
}

pub fn load_weapon_kit(g: &Game, name: &str) -> String {
    let Ok(ped) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(path) = crate::log::beside("weapon-kits.txt") else { return tr("Kit unavailable").into() };
    let Ok(text) = std::fs::read_to_string(&path) else { return tr("No custom kits found in weapon-kits.txt").into() };
    let kits: Vec<(String, Vec<KitSpec>)> = text.lines().filter_map(parse_kit_line).collect();
    if kits.is_empty() {
        return tr("No custom kits found in weapon-kits.txt").into();
    }
    let want = normalize_key(name);
    let Some((kit_name, specs)) = kits.iter().find(|(k, _)| normalize_key(k) == want) else {
        let preview = kits.iter().take(5).map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(", ");
        return format!("{}: {preview}", tr("Available kits"));
    };
    let mut weapons_given = 0usize;
    let mut atts_applied = 0usize;
    let mut loadouts_applied = 0usize;
    let mut touched: Vec<u32> = Vec::new();
    for spec in specs {
        match spec {
            KitSpec::Loadout(hash) => {
                if apply_loadout_hash(g, *hash, kit_name) {
                    loadouts_applied += 1;
                }
            }
            KitSpec::Weapon { hash, preset, attachments } => {
                let w = *hash;
                let (valid, owns) = crate::scriptthread::call(move || {
                    let v = native(IS_WEAPON_VALID, &[u64::from(w)]).is_some_and(|r| r[0] & 0xff != 0);
                    let o = native(PLAYER_PED_ID, &[])
                        .and_then(|me| native(HAS_PED_GOT_WEAPON, &[me[0], me[1], u64::from(w), 0xffff_ffff, 0]))
                        .is_some_and(|r| r[0] & 0xff != 0);
                    (v, o)
                })
                .unwrap_or((false, false));
                if !valid {
                    continue;
                }
                let ok = if !owns || *preset != 0 {
                    give_one(g, w, *preset, 2 << 32).is_some_and(|r| r != 0)
                } else {
                    true
                };
                if !ok {
                    continue;
                }
                weapons_given += 1;
                touched.push(w);
                if !attachments.is_empty() {
                    let mut weapon_ptr = None;
                    for _ in 0..15 {
                        if let Some(it) = crate::garage::items(g, ped).into_iter().find(|i| i.hash == w) {
                            weapon_ptr = Some(it.ptr);
                            break;
                        }
                        crate::nap(std::time::Duration::from_millis(100));
                    }
                    if let Some(w_ptr) = weapon_ptr {
                        for &(slot, comp) in attachments {
                            let cur = crate::garage::items(g, ped);
                            if cur.iter().any(|c| c.parent == w_ptr && c.slot == slot && c.hash == comp) {
                                atts_applied += 1;
                                continue;
                            }
                            for old in cur.iter().filter(|c| c.parent == w_ptr && c.slot == slot && c.hash != comp) {
                                let _ = crate::garage::remove_item(g, ped, old.ptr);
                            }
                            if crate::garage::create_item(g, ped, w_ptr, slot, comp).is_ok() {
                                atts_applied += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    if !touched.is_empty() {
        crate::nap(std::time::Duration::from_millis(200));
        refill_ammo(g, &touched, true);
    }
    log!("people: equipped custom kit '{kit_name}': {weapons_given} weapons, {atts_applied} attachments, {loadouts_applied} loadouts");
    if weapons_given == 0 && loadouts_applied > 0 {
        format!("{kit_name}: {}", tr("ready"))
    } else {
        tr("Kit equipped: {w} weapons, {a} attachments")
            .replacen("{w}", &weapons_given.to_string(), 1)
            .replacen("{a}", &atts_applied.to_string(), 1)
    }
}

pub const NEAR_ACTIONS: [&str; 6] = ["Freeze", "Invincible", "Flee", "Calm", "Angry", "Release"];
pub static NEAR_ACT: AtomicUsize = AtomicUsize::new(0);
const NEAR_RADIUS: f32 = 30.0;
const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const TASK_STAND_STILL: u64 = 0x126C_E6A6_6E64_1EC1;
const TASK_FLEE_PED: u64 = 0x9202_8316_02BA_E8A5;
const SET_PED_KEEP_TASK: u64 = 0xF043_FD10_68E2_C789;
const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
const SET_PED_RELATIONSHIP_GROUP_HASH: u64 = 0x7D62_226D_37F5_8B53;
const TASK_WANDER_STANDARD: u64 = 0xD8B0_95E4_4463_1F88;
const SET_PED_COMBAT_INFO: u64 = 0x6590_6998_C42C_E8FF;
const TASK_COMBAT_PED: u64 = 0xF845_3B7B_0E99_1B7B;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;

pub fn near_label() -> String {
    format!("{}: {}", tr("Nearby people"), tr(NEAR_ACTIONS[NEAR_ACT.load(Ordering::Relaxed) % NEAR_ACTIONS.len()]))
}

pub fn cycle_near() -> String {
    NEAR_ACT.store((NEAR_ACT.load(Ordering::Relaxed) + 1) % NEAR_ACTIONS.len(), Ordering::Relaxed);
    near_label()
}

pub fn act_on_nearby(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let peds = peds_near(g, me, p, NEAR_RADIUS);
    let (base, act) = (g.base, NEAR_ACT.load(Ordering::Relaxed) % NEAR_ACTIONS.len());
    let n = crate::scriptthread::call(move || {
        let Some(r) = native(PLAYER_PED_ID, &[]) else { return 0 };
        let me = [r[0], r[1]];
        let mut n = 0;
        for e in peds {
            let ped = crate::scriptthread::handle_of(base, e);
            let yes = |id: u64, rest: &[u64]| native(id, &[&ped[..], rest].concat()).is_some_and(|r| r[0] & 0xff != 0);
            if ped[0] == 0 || !yes(DOES_ENTITY_EXIST, &[]) || yes(IS_PED_DEAD_OR_DYING, &[1]) || !yes(IS_PED_HUMAN, &[]) {
                continue;
            }
            let c = |id: u64, rest: &[u64]| {
                native(id, &[&ped[..], rest].concat());
            };
            match act {
                0 => c(FREEZE_ENTITY_POSITION, &[1]),
                1 => c(SET_ENTITY_INVINCIBLE, &[1]),
                2 => {
                    c(CLEAR_PED_TASKS, &[1, 0]);
                    c(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[0]);
                    c(TASK_FLEE_PED, &[me[0], me[1], 5, 0]);
                    c(SET_PED_KEEP_TASK, &[1]);
                }
                3 => {
                    c(SET_PED_RELATIONSHIP_GROUP_HASH, &[h("rel_player_like")]);
                    c(CLEAR_PED_TASKS, &[1, 0]);
                    c(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[1]);
                    c(TASK_WANDER_STANDARD, &[f(40000.0), 0]);
                    c(SET_PED_KEEP_TASK, &[1]);
                }
                4 => {
                    c(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[0]);
                    c(SET_PED_RELATIONSHIP_GROUP_HASH, &[h("rel_player_enemy")]);
                    c(SET_PED_COMBAT_INFO, &[h("aggressive")]);
                    c(TASK_COMBAT_PED, &[me[0], me[1], 0, 0, 0xffff_ffff, 0]);
                    c(SET_PED_KEEP_TASK, &[1]);
                }
                _ => {
                    c(FREEZE_ENTITY_POSITION, &[0]);
                    c(SET_ENTITY_INVINCIBLE, &[0]);
                    c(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[0]);
                    c(SET_PED_KEEP_TASK, &[0]);
                }
            }
            n += 1;
        }
        n
    })
    .unwrap_or(0);
    log!("people: {} on {n} nearby", NEAR_ACTIONS[act]);
    format!("{}: {n} people within {NEAR_RADIUS:.0} m", NEAR_ACTIONS[act])
}

pub fn change_nearby_clothes(g: &Game, off: bool) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let peds = peds_near(g, me, p, NEAR_RADIUS);
    let base = g.base;
    let live = crate::scriptthread::call(move || {
        peds.into_iter()
            .map(|e| (e, crate::scriptthread::handle_of(base, e)))
            .filter(|(_, h)| {
                let yes = |id: u64, rest: &[u64]| native(id, &[&h[..], rest].concat()).is_some_and(|r| r[0] & 0xff != 0);
                h[0] != 0 && yes(DOES_ENTITY_EXIST, &[]) && !yes(IS_PED_DEAD_OR_DYING, &[1]) && yes(IS_PED_HUMAN, &[])
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    let (mut who, mut n) = (0, 0);
    for (e, h) in live {
        let k = if off { crate::outfit::undress(g, e, h) } else { crate::outfit::dress_back(g, h) };
        who += usize::from(k > 0);
        n += k;
    }
    log!("people: clothes {} {n} pieces, {who} people", if off { "off" } else { "on" });
    format!("{n} pieces {} on {who} people within {NEAR_RADIUS:.0} m", if off { "off" } else { "back" })
}

pub fn nearby_state(g: &Game, r: f32) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let peds = peds_near(g, me, p, r);
    let base = g.base;
    crate::scriptthread::call(move || {
        let Some(m) = native(PLAYER_PED_ID, &[]) else { return String::new() };
        peds.iter()
            .map(|&e| {
                let h = crate::scriptthread::handle_of(base, e);
                let int = |id: u64, rest: &[u64]| native(id, &[&h[..], rest].concat()).map_or(-1, |r| r[0] as u32 as i32);
                let q = crate::game::world_position(e).unwrap_or([0.0; 3]);
                format!(
                    "{e:#x} {:.1} m at {:.1},{:.1} hp {} flee {} combat {}",
                    (q[0] - p[0]).hypot(q[1] - p[1]), q[0], q[1],
                    int(0x158C_3F08_7DC9_7878, &[]),
                    int(0xC7E0_7B7D_4433_1FF4, &[]) & 0xff,
                    int(0x9959_D871_B7A6_0E03, &[m[0], m[1]]) & 0xff
                )
            })
            .collect::<Vec<_>>()
            .join("
")
    })
    .unwrap_or_default()
}

const GET_SCRIPT_TASK_STATUS: u64 = 0x79CD_772A_880E_4147;
const REGISTER_TARGET: u64 = 0x05CB_045D_D0DA_2651;
const IS_PED_ACTIVE: u64 = 0x2E73_1502_7B8A_AD03;
const IS_PED_IN_COMBAT: u64 = 0x9959_D871_B7A6_0E03;
const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;

pub fn order_probe(ped: [u64; 2], target: [u64; 2], fl: u64) -> String {
    let first = crate::scriptthread::call_in(0, has_ped_task, std::time::Duration::from_secs(5), move || {
        let st = || native(GET_SCRIPT_TASK_STATUS, &[ped[0], ped[1], 0x15, 0]).map_or(-1, |r| r[0] as u32 as i32);
        let active = native(IS_PED_ACTIVE, &[ped[0], ped[1], 1026]).map_or(-1, |r| r[0] as u32 as i32 & 0xff);
        let before = st();
        native(REGISTER_TARGET, &[ped[0], ped[1], target[0], target[1], 1]);
        native(TASK_COMBAT_PED, &[ped[0], ped[1], target[0], target[1], fl, 0, 0xffff_ffff, 0]);
        format!("active {active} status before {before} after {}", st())
    });
    let mut out = format!("{:?}", first.map(|x| x.0));
    for _ in 0..8 {
        crate::nap(std::time::Duration::from_millis(250));
        let s = crate::scriptthread::call(move || {
            let i = |id: u64, rest: &[u64]| native(id, &[&ped[..], rest].concat()).map_or(-1, |r| r[0] as u32 as i32);
            format!("{}/{}/{}", i(GET_SCRIPT_TASK_STATUS, &[0x15, 0]), i(IS_PED_IN_COMBAT, &target) & 0xff, i(GET_ENTITY_HEALTH, &[]))
        });
        out += &format!(" {}", s.unwrap_or_default());
    }
    out
}

pub fn guard_loadout(g: &Game, i: usize, name: &str) -> String {
    let Some(ped) = guards().get(i).copied() else { return tr("no such guard").into() };
    loadout(g, ped, name);
    let armed = draw_armed(ped);
    let best = crate::scriptthread::call(move || native(GET_BEST_PED_WEAPON, &[ped[0], ped[1], 0, 1]).map_or(0, |r| r[0] as u32));
    format!("guard {i} {name}: armed {armed} best {best:08x?}")
}

pub fn guard_weapons() -> String {
    let gs = guards();
    crate::scriptthread::call(move || {
        gs.iter()
            .map(|p| {
                draw(*p);
                let best = native(GET_BEST_PED_WEAPON, &[p[0], p[1], 0, 1]).map_or(0, |r| r[0] as u32);
                let armed = native(IS_PED_ARMED, &[p[0], p[1], 7]).is_some_and(|r| r[0] & 0xff != 0);
                format!("{best:08x}/{}", u8::from(armed))
            })
            .collect::<Vec<_>>()
            .join(" ")
    })
    .unwrap_or_default()
}

const SET_PED_GROUP_MEMBER_PASSENGER_INDEX: u64 = 0x1394_30C3_F422_4726;
const TASK_ENTER_VEHICLE: u64 = 0xB92F_6357_3DF1_AF55;
const SET_PED_DRIVES_FOR_GROUP: u64 = 0x9985_AF28_452D_5CEE;
const TASK_VEHICLE_ESCORT: u64 = 0xA0CF_DBFF_F059_1B48;
const GET_VEHICLE_DOOR_LOCK_STATUS: u64 = 0xB0DB_962C_3798_02EB;
const SET_VEHICLE_ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;
static WAITING: Mutex<Vec<([u64; 2], std::time::Instant)>> = Mutex::new(Vec::new());
const BOARD_WAIT: std::time::Duration = std::time::Duration::from_secs(6);
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER: u64 = 0x12C6_863A_44A5_C057;
const SET_VEHICLE_IS_STOLEN: u64 = 0x200D_A365_93CD_037E;
const IS_VEHICLE_SEAT_FREE: u64 = 0x355B_131B_1FAD_3E4E;
const GET_SEAT_PED_IS_USING: u64 = 0xDDD5_FF1A_B189_34A8;
const GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS: u64 = 0xEA19_D1F9_563A_A0E3;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const IS_PED_IN_VEHICLE: u64 = 0xD864_4624_5C11_B5F8;
const ENTER_TASK: u64 = 0x30;
const ESCORT_TASK: u64 = 0xE6;
const CAR_RANGE: f32 = 40.0;
const DRIVER: u64 = 0xffff_ffff;

struct Claim {
    ped: [u64; 2],
    car: u64,
    driver: bool,
}

struct Ride {
    game: Option<Game>,
    next: Option<std::time::Instant>,
    cars: Vec<Claim>,
}

static RIDE: Mutex<Ride> = Mutex::new(Ride { game: None, next: None, cars: Vec::new() });

pub fn held_cars() -> Vec<u64> {
    RIDE.lock().map(|r| r.cars.iter().map(|c| c.car).collect()).unwrap_or_default()
}

fn passenger_index(ped: [u64; 2], thread: u64, i: usize) {
    if i < 5 {
        crate::scriptthread::call_in(thread, has_ped_task, std::time::Duration::from_secs(5), move || {
            native(SET_PED_GROUP_MEMBER_PASSENGER_INDEX, &[ped[0], ped[1], i as u64]);
            if bisect(2) {
                native(SET_PED_CONFIG_FLAG, &[ped[0], ped[1], 58, 1]);
            }
        });
    }
}

pub fn tick() {
    let Ok(mut ride) = RIDE.try_lock() else { return };
    let Some(g) = ride.game else { return };
    if ride.next.is_some_and(|t| std::time::Instant::now() < t) {
        return;
    }
    let Ok(gs) = GUARDS.try_lock() else { return };
    let guards = gs.0.clone();
    drop(gs);
    if guards.is_empty() {
        combat_end();
        *ride = Ride { game: None, next: None, cars: Vec::new() };
        return;
    }
    if !has_ped_task() {
        return;
    }
    ride.next = Some(std::time::Instant::now() + std::time::Duration::from_secs(1));
    bury_dead();
    escort(&g, &guards, &mut ride.cars);
    combat_tick(&guards);
}

fn release(ped: [u64; 2]) {
    native(CLEAR_PED_TASKS, &[ped[0], ped[1], 1, 0]);
    native(SET_PED_DRIVES_FOR_GROUP, &[ped[0], ped[1], 0]);
}

fn escort(g: &Game, guards: &[[u64; 2]], cars: &mut Vec<Claim>) {
    let yes = |id: u64, args: &[u64]| native(id, args).is_some_and(|r| r[0] & 0xff != 0);
    let int = |id: u64, args: &[u64]| native(id, args).map_or(-1, |r| r[0] as u32 as i32);
    let alive = |p: [u64; 2]| yes(DOES_ENTITY_EXIST, &p) && !yes(IS_PED_DEAD_OR_DYING, &[p[0], p[1], 1]);
    let inside = |p: [u64; 2], v: [u64; 2]| yes(IS_PED_IN_VEHICLE, &[p[0], p[1], v[0], v[1], 0, 0, 1]);
    let busy = |p: [u64; 2], task: u64| matches!(int(GET_SCRIPT_TASK_STATUS, &[p[0], p[1], task, 0]), 0 | 1);
    let enter = |p: [u64; 2], v: [u64; 2], seat: u64, flags: u64| {
        native(TASK_ENTER_VEHICLE, &[p[0], p[1], v[0], v[1], 20000, seat, f(2.0), flags]);
    };
    let Some(me) = native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]) else { return };
    let Some(pv) = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]).map(|r| [r[0], r[1]]).filter(|v| v[0] != 0) else {
        cars.drain(..).filter(|c| alive(c.ped)).for_each(|c| release(c.ped));
        return;
    };
    let Some(p) = native(crate::scriptthread::GET_ENTITY_COORDS, &[me[0], me[1], 0]).map(|r| crate::scriptthread::to_v3(&r)) else { return };
    let base = g.base;
    let near: Vec<(u64, [u64; 2], f32)> = crate::spawn::vehicles_near(g, [p[0], p[1]], 80.0)
        .into_iter()
        .filter_map(|v| Some((v, crate::scriptthread::handle_of(base, v), crate::game::world_position(v).map(|q| (q[0] - p[0]).hypot(q[1] - p[1]))?)))
        .collect();
    let handle = |car: u64| near.iter().find(|n| n.0 == car).map(|n| n.1);
    let drivable = |v: [u64; 2]| yes(crate::scriptthread::IS_VEHICLE_DRIVEABLE, &[v[0], v[1], 0, 0]);
    cars.retain(|c| {
        let ok = alive(c.ped) && handle(c.car).is_some_and(|h| h != pv && drivable(h));
        if !ok && alive(c.ped) {
            release(c.ped);
        }
        ok
    });
    let driven: Vec<u64> = cars.iter().filter(|c| c.driver).map(|c| c.car).collect();
    cars.retain(|c| {
        let ok = c.driver || driven.contains(&c.car);
        if !ok {
            release(c.ped);
        }
        ok
    });
    let seats = int(GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS, &pv).max(0) as u64;
    let free = (0..seats).filter(|&s| yes(IS_VEHICLE_SEAT_FREE, &[pv[0], pv[1], s])).count();
    let occupants: Vec<[u64; 2]> = (0..seats.max(1)).filter_map(|st| native(GET_PED_IN_VEHICLE_SEAT, &[pv[0], pv[1], st]).map(|r| [r[0], r[1]])).filter(|p| p[0] != 0).collect();
    let seated = |p: [u64; 2], _v: [u64; 2]| occupants.iter().any(|o| o[1] == p[1]);
    let waiting: Vec<[u64; 2]> = guards.iter().copied().filter(|&gd| !cars.iter().any(|c| c.ped == gd) && alive(gd) && !seated(gd, pv)).collect();
    let now = std::time::Instant::now();
    let mut since = WAITING.lock().unwrap();
    since.retain(|(p, _)| waiting.contains(p));
    for &gd in &waiting {
        if !since.iter().any(|(p, _)| *p == gd) {
            since.push((gd, now));
        }
    }
    let gave_up = |gd: &[u64; 2]| since.iter().any(|(p, t)| p == gd && now.duration_since(*t) > BOARD_WAIT);
    let seatless: Vec<[u64; 2]> = waiting.iter().enumerate().filter(|(i, gd)| *i >= free || gave_up(gd)).map(|(_, gd)| *gd).collect();
    drop(since);
    for gd in seatless {
        let shared = cars.iter().filter(|c| c.driver).map(|c| c.car).find(|&car| !cars.iter().any(|c| !c.driver && c.car == car));
        if let Some((car, h)) = shared.and_then(|car| Some((car, handle(car)?))) {
            enter(gd, h, 0, 1);
            cars.push(Claim { ped: gd, car, driver: false });
            log!("people: guard {gd:x?} rides in another guard's car");
            continue;
        }
        let tracker = |v: u64| crate::spawn::has_item_here(g, v, crate::spawn::ADVANCED_TRACKER);
        let lock = |v: [u64; 2]| match native(GET_VEHICLE_DOOR_LOCK_STATUS, &v).map_or(0, |r| r[0] as u32) {
            0 | 1 => 0,
            7 | 8 => 1,
            2 | 5 => 2,
            10 => 9,
            _ => 3,
        };
        let pick = near
            .iter()
            .filter(|n| n.2 < CAR_RANGE && n.1 != pv && !cars.iter().any(|c| c.car == n.0) && drivable(n.1) && yes(IS_VEHICLE_SEAT_FREE, &[n.1[0], n.1[1], DRIVER]))
            .map(|n| ((tracker(n.0), lock(n.1)), n))
            .filter(|(k, _)| k.1 < 9)
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.2.total_cmp(&b.1.2)));
        let Some(((_, lock_rank), &(car, h, d))) = pick else { break };
        let was_locked = lock_rank > 0;
        if was_locked {
            native(crate::scriptthread::SET_VEHICLE_DOORS_LOCKED, &[h[0], h[1], 1]);
        }
        if !bisect(8) {
            native(SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER, &[h[0], h[1], 1]);
            native(SET_VEHICLE_IS_STOLEN, &[h[0], h[1], 0]);
        }
        enter(gd, h, DRIVER, 1);
        cars.push(Claim { ped: gd, car, driver: true });
        log!("people: guard {gd:x?} takes a car {d:.0} m away{}", if was_locked { " (unlocked it)" } else { "" });
    }
    for c in cars.iter() {
        let Some(h) = handle(c.car) else { continue };
        let seated = inside(c.ped, h);
        if c.driver && seated && int(GET_SEAT_PED_IS_USING, &c.ped) == -1 {
            if !busy(c.ped, ESCORT_TASK) {
                native(SET_VEHICLE_ENGINE_ON, &[h[0], h[1], 1, 1, 0]);
                native(SET_PED_DRIVES_FOR_GROUP, &[c.ped[0], c.ped[1], 1]);
                native(TASK_VEHICLE_ESCORT, &[c.ped[0], c.ped[1], h[0], h[1], me[0], me[1], 0, f(20.0), 0x0010_0014, f(-1.0)]);
            }
        } else if !seated && !busy(c.ped, ENTER_TASK) {
            if c.driver { enter(c.ped, h, DRIVER, 17) } else { enter(c.ped, h, 0, 1) }
        }
    }
}

fn nearest_person(g: &Game) -> Option<(u64, [u64; 2])> {
    let me = crate::game::player_ped(g).ok()?;
    let at = crate::game::world_position(me)?;
    let mut near: Vec<(f32, u64)> = peds_near(g, me, at, 10.0).into_iter().filter_map(|e| crate::game::world_position(e).map(|q| ((q[0] - at[0]).hypot(q[1] - at[1]), e))).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (base, guards) = (g.base, guards());
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    let (e, h) = crate::scriptthread::call(move || {
        near.into_iter().map(|(_, e)| (e, crate::scriptthread::handle_of(base, e))).find(|&(_, h)| {
            let yes = |id: u64, rest: &[u64]| native(id, &[&h[..], rest].concat()).is_some_and(|r| r[0] & 0xff != 0);
            h[0] != 0 && !guards.contains(&h) && yes(DOES_ENTITY_EXIST, &[]) && !yes(IS_PED_DEAD_OR_DYING, &[1]) && yes(IS_PED_HUMAN, &[])
        })
    })
    .flatten()?;
    Some((read::<u64>(ptr(e + 0x20) + 0x60).filter(|&k| k != 0)?, h))
}

static INSPECTED: Mutex<Vec<[u64; 2]>> = Mutex::new(Vec::new());
static LAST_SCENARIO: Mutex<Option<([u64; 2], u32)>> = Mutex::new(None);

pub fn scan_npcs(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(at) = crate::game::world_position(me) else { return tr("no position").into() };
    let mut candidates: Vec<_> = peds_near(g, me, at, 35.0).into_iter().filter_map(|entity| {
        let pos = crate::game::world_position(entity)?;
        let model = read::<u64>(entity + 0x20).and_then(|info| read::<u64>(info + 0x60))?;
        if is_story(g, model) { return None; }
        let distance = (pos[0] - at[0]).hypot(pos[1] - at[1]);
        Some((distance, entity, name_of(g, model)))
    }).collect();
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    candidates.truncate(5);
    let base = g.base;
    let entries = crate::scriptthread::call(move || {
        candidates.into_iter().filter_map(|(distance, entity, name)| {
            let handle = crate::scriptthread::handle_of(base, entity);
            (handle[0] != 0 && native(DOES_ENTITY_EXIST, &handle).is_some_and(|r| r[0] & 0xff != 0))
                .then_some((handle, distance, name))
        }).collect::<Vec<_>>()
    }).unwrap_or_default();
    *INSPECTED.lock().unwrap() = entries.iter().map(|entry| entry.0).collect();
    if entries.is_empty() { return tr("No nearby NPCs").into(); }
    entries.into_iter().enumerate().map(|(i, (_, distance, name))|
        format!("{} {name} ({distance:.0} m)", i + 1)).collect::<Vec<_>>().join(" | ")
}

fn inspected(index: &str) -> Option<[u64; 2]> {
    let index = index.parse::<usize>().ok()?.checked_sub(1)?;
    INSPECTED.lock().unwrap().get(index).copied()
}

pub fn command_npc(input: &str) -> String {
    let Some((index, command)) = input.split_once(' ') else { return tr("Invalid NPC command").into() };
    let Some(ped) = inspected(index) else { return tr("Scan nearby NPCs first").into() };
    let command = match command.trim() { "congelar" => "freeze", "descongelar" => "unfreeze", "fugir" => "flee", "atacar" => "attack", other => other }.to_string();
    let applied = crate::scriptthread::call_in(0, has_ped_task, std::time::Duration::from_secs(5), move || {
        if !native(DOES_ENTITY_EXIST, &ped).is_some_and(|r| r[0] & 0xff != 0) { return false; }
        let Some(me) = native(PLAYER_PED_ID, &[]) else { return false };
        if [me[0], me[1]] == ped { return false; }
        match command.as_str() {
            "freeze" | "unfreeze" => native(0x294E_68AB_8261_0485, &[ped[0], ped[1], u64::from(command == "freeze")]),
            "flee" => native(0x9202_8316_02BA_E8A5, &[ped[0], ped[1], me[0], me[1], 0, 0xffff_ffff]),
            "attack" => native(0xF845_3B7B_0E99_1B7B, &[ped[0], ped[1], me[0], me[1], 0, 0, 0xffff_ffff, 0]),
            _ => None,
        }.is_some()
    }).is_some_and(|r| r.0);
    tr(if applied { "NPC command sent" } else { "Invalid NPC command" }).into()
}

pub fn play_scenario(g: &Game, input: &str) -> String {
    let (ped, query) = match input.split_once(' ') {
        Some((head, tail)) if head.parse::<usize>().is_ok() => (inspected(head), tail.trim()),
        _ => {
            let ped = crate::game::player_ped(g).ok().and_then(|entity| {
                let base = g.base;
                crate::scriptthread::call(move || crate::scriptthread::handle_of(base, entity))
            });
            (ped, input)
        }
    };
    let Some(ped) = ped.filter(|p| p[0] != 0) else { return tr("no player").into() };
    let hex = |s: &str| u32::from_str_radix(s.trim().strip_prefix("0x")?, 16).ok();
    let parse = |s: &str| hex(s).or_else(|| (!s.trim().is_empty()).then(|| crate::garage::joaat(s.trim())));
    let hash = hex(query).or_else(|| {
        let file = crate::props::data_text("scenarios.txt")?;
        let mut hits = file.lines().filter(|line| !line.trim_start().starts_with('#')).filter_map(|line| {
            let (label, key) = line.split_once('|')?;
            (!query.is_empty() && label.to_lowercase().contains(&query.to_lowercase())).then_some((label.trim(), key.trim()))
        });
        let first = hits.next()?;
        if first.0.eq_ignore_ascii_case(query) || hits.next().is_none() { parse(first.1) } else { None }
    });
    let Some(hash) = hash.filter(|&h| h != 0) else { return tr("Scenario not found or ambiguous").into() };
    if scenario_command(ped, Some(hash)) {
        *LAST_SCENARIO.lock().unwrap() = Some((ped, hash));
        format!("0x{hash:08x}")
    } else {
        tr("Scenario not available").into()
    }
}

pub fn repeat_scenario(stop: bool) -> String {
    let Some((ped, hash)) = *LAST_SCENARIO.lock().unwrap() else { return tr("Scenario not available").into() };
    let ok = scenario_command(ped, (!stop).then_some(hash));
    tr(if !ok { "Scenario not available" } else if stop { "Scenario stopped" } else { "Scenario restarted" }).into()
}

fn scenario_command(ped: [u64; 2], hash: Option<u32>) -> bool {
    crate::scriptthread::call_in(0, has_ped_task, std::time::Duration::from_secs(5), move || {
        if !native(DOES_ENTITY_EXIST, &ped).is_some_and(|v| v[0] & 0xff != 0) { return false; }
        match hash {
            Some(hash) => native(0xEDD6_EAB0_ADB4_ABC9, &[ped[0], ped[1], u64::from(hash), 0xffff_ffff, 1, 0, f(-1.0), 0]),
            None => native(0xE950_0D32_1E10_C3ED, &[ped[0], ped[1], 1, 0]),
        }.is_some()
    }).is_some_and(|r| r.0)
}

pub fn spawn_copy(g: &Game, model: u64, outfit: u32) -> String {
    let Ok(me) = crate::game::player_ped(g) else { return tr("no player").into() };
    let Some(p) = crate::game::world_position(me) else { return tr("no player").into() };
    let name = name_of(g, model);
    let ptr = |a: u64| read::<u64>(a).filter(|&v| crate::mem::ptr_ok(v)).unwrap_or(0);
    if is_story(g, model) && peds_near(g, me, p, 300.0).into_iter().filter(|&e| read::<u64>(ptr(e + 0x20) + 0x60).is_some_and(|k| is_story(g, k))).count() >= STORY_MAX {
        return format!("{STORY_MAX} story characters around already (they are heavy)");
    }
    if !valid_ped(model) {
        return format!("{name} is not a valid person here");
    }
    let fw = read::<[f32; 2]>(me + 0x50).unwrap_or([0.0, 1.0]);
    let (x, y) = (p[0] + fw[0] * 3.0, p[1] + fw[1] * 3.0);
    let z = crate::spawn::ground_z(g, x, y, p[2] + 3.0).map_or(p[2], |z| z + 1.0);
    let heading = (p[1] - y).atan2(p[0] - x).to_degrees() - 90.0;
    let setup = |ped: [u64; 2], _| {
        native(TASK_STAND_STILL, &[ped[0], ped[1], 0xffff_ffff]);
        native(SET_PED_KEEP_TASK, &[ped[0], ped[1], 1]);
        let_go(ped);
    };
    let Some((ped, _)) = create(g, model, [x, y, z], heading, setup) else { return format!("{name}: spawn failed") };
    *LAST.lock().unwrap() = Some(ped);
    let dressed = outfit != 0 && crate::outfit::wear_hash(g, ped, outfit);
    log!("people: copy of {name} {ped:x?}, outfit {outfit:08x} {dressed}");
    if outfit == 0 || dressed { format!("{name} copied") } else { format!("{name} copied (outfit not applied)") }
}

pub fn copy_nearest(g: &Game) -> String {
    let Some((model, h)) = nearest_person(g) else { return tr("nobody within 10 m").into() };
    spawn_copy(g, model, crate::outfit::equipped(h))
}

pub const SAVED_COUNT: usize = 10;
static SAVED: Mutex<[Option<(u64, u32)>; SAVED_COUNT]> = Mutex::new([None; SAVED_COUNT]);

pub fn saved_to_settings() -> String {
    SAVED.lock().unwrap().iter().enumerate().filter_map(|(k, s)| s.map(|(m, o)| format!("person{}={m:x},{o:x}\n", k + 1))).collect()
}

pub fn saved_from_settings(get: &dyn Fn(&str) -> Option<String>) {
    let mut s = SAVED.lock().unwrap();
    for (k, slot) in s.iter_mut().enumerate() {
        *slot = get(&format!("person{}", k + 1)).and_then(|v| parse_saved(&v));
    }
}

fn parse_saved(v: &str) -> Option<(u64, u32)> {
    let (m, o) = v.split_once(',')?;
    Some((u64::from_str_radix(m.trim(), 16).ok().filter(|&m| m != 0)?, u32::from_str_radix(o.trim(), 16).ok()?))
}

pub fn saved_label(k: usize) -> String {
    match SAVED.lock().unwrap().get(k).copied().flatten() {
        Some((m, _)) => format!("{} {}: {}", tr("Person"), k + 1, models().iter().find(|x| x.0 == m && x.1 != "?").map_or(format!("{m:016x}"), |x| x.1.clone())),
        None => format!("{} {}: {}", tr("Person"), k + 1, tr("empty")),
    }
}

pub fn saved_activate(g: &Game, k: usize, over: bool) -> String {
    let saved = SAVED.lock().unwrap().get(k).copied().flatten();
    match saved {
        Some((m, o)) if !over => spawn_copy(g, m, o),
        _ => {
            let Some((m, h)) = nearest_person(g) else { return tr("nobody within 10 m to save").into() };
            let o = crate::outfit::equipped(h);
            SAVED.lock().unwrap()[k] = Some((m, o));
            tr("saved {name} in slot {n}").replacen("{name}", &name_of(g, m), 1).replacen("{n}", &(k + 1).to_string(), 1)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn saved_slots_parse() {
        assert_eq!(super::parse_saved("95460bfdb3907738,1a2b"), Some((0x9546_0bfd_b390_7738, 0x1a2b)));
        assert_eq!(super::parse_saved("0,1"), None);
        assert_eq!(super::parse_saved("zz,1"), None);
        assert_eq!(super::parse_saved("12"), None);
    }

    #[test]
    fn weapon_kits_parse_and_upsert() {
        use super::{KitSpec, format_kit_line, parse_kit_line, upsert_kit_text};
        assert_eq!(parse_kit_line("# comment"), None);
        let parsed = parse_kit_line("Stealth VIP | loadout:lo_coa_ship_sniper, 0x63900e61@0x12345678, 0x3b209582+0x11111111:0x22222222+0x33333333:0x44444444").unwrap();
        assert_eq!(parsed.0, "Stealth VIP");
        assert_eq!(
            parsed.1,
            vec![
                KitSpec::Loadout(crate::garage::joaat("lo_coa_ship_sniper")),
                KitSpec::Weapon { hash: 0x6390_0e61, preset: 0x1234_5678, attachments: vec![] },
                KitSpec::Weapon { hash: 0x3b20_9582, preset: 0, attachments: vec![(0x1111_1111, 0x2222_2222), (0x3333_3333, 0x4444_4444)] },
            ]
        );
        let line = format_kit_line("my_kit", &[(0x6390_0e61, vec![(0x0000_00aa, 0x0000_00bb)])]);
        assert_eq!(line, "my_kit | 0x63900e61+0x000000aa:0x000000bb");
        let t1 = upsert_kit_text("", "my_kit", &line);
        let t2 = upsert_kit_text(&t1, "other", "other | loadout:lo_criminal");
        let t3 = upsert_kit_text(&t2, "my-kit", "my-kit | 0x3b209582");
        let kits: Vec<_> = t3.lines().filter_map(parse_kit_line).collect();
        assert_eq!(kits.len(), 2);
        assert_eq!(kits[0].0, "my-kit");
        assert_eq!(kits[1].0, "other");
    }

    #[test]
    fn bilingual_weapon_search_matches_pt_br_and_en() {
        use super::{find_confirmed_weapon, weapon_alt_hint, weapon_matches_query};
        // PT-BR queries (with and without accents)
        let (h_pump_pt, lbl_pt) = find_confirmed_weapon("escopeta pump", true).unwrap();
        let (h_pump_en, lbl_en) = find_confirmed_weapon("pump shotgun", false).unwrap();
        assert_eq!(h_pump_pt, h_pump_en);
        assert!(lbl_pt.contains("Escopeta Pump"));
        assert!(lbl_en.contains("Pump Shotgun"));

        assert_eq!(find_confirmed_weapon("faca de caca", true).map(|x| x.0), Some(0x6B99_2EEE));
        assert_eq!(find_confirmed_weapon("hunting knife", false).map(|x| x.0), Some(0x6B99_2EEE));
        assert_eq!(find_confirmed_weapon("revólver magnum", true).map(|x| x.0), Some(0x6390_0E61));
        assert_eq!(find_confirmed_weapon("revolver magnum", true).map(|x| x.0), Some(0x6390_0E61));
        assert_eq!(find_confirmed_weapon("lanca-foguetes", true).map(|x| x.0), Some(0x1FEF_3CBD));
        assert_eq!(find_confirmed_weapon("rpg", false).map(|x| x.0), Some(0x1FEF_3CBD));
        assert_eq!(find_confirmed_weapon("bomba adesiva", true).map(|x| x.0), Some(0x25EA_E03C));
        assert_eq!(find_confirmed_weapon("sticky bomb", true).map(|x| x.0), Some(0x25EA_E03C));

        // Category + bilingual token matching
        assert!(weapon_matches_query(
            0x5DD5_E66D,
            "Kozlov KZ-59 (Assault Rifle)",
            "Kozlov KZ-59 (Fuzil de Assalto)",
            "Rifle",
            "Fuzil",
            "fuzil assalto"
        ));
        assert!(weapon_matches_query(
            0x5DD5_E66D,
            "Kozlov KZ-59 (Assault Rifle)",
            "Kozlov KZ-59 (Fuzil de Assalto)",
            "Rifle",
            "Fuzil",
            "assault rifle"
        ));
        // Compact alt hints avoid duplicating firearm model prefix
        assert_eq!(
            weapon_alt_hint("Kozlov KZ-59 (Assault Rifle)", "Kozlov KZ-59 (Fuzil de Assalto)", true),
            "Assault Rifle"
        );
        assert_eq!(
            weapon_alt_hint("Kozlov KZ-59 (Assault Rifle)", "Kozlov KZ-59 (Fuzil de Assalto)", false),
            "Fuzil de Assalto"
        );
        assert_eq!(weapon_alt_hint("Hunting Knife", "Faca de Caça", true), "Hunting Knife");
        assert_eq!(weapon_alt_hint("Hunting Knife", "Faca de Caça", false), "Faca de Caça");
    }
}
