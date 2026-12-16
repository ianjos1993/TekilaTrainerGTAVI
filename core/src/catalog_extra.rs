// Tekila Trainer — Embedded Catalogs & Features:
//  - 1,414 named GTA VI Leonida landmarks (CC BY 4.0 GTADB.ORG via Kerosene)
//  - 1,424 playable scenario animations (MIT Kerosene)
//  - 4,800+ named Spooner objects (MIT Kerosene)
//  - 17,690 named wardrobe pieces (6,311 story + 11,379 NPC gear, MIT Kerosene)
//  - Spawn by Hash / Name (Vehicle, Ped, Object, Weapon, Clothing)
//  - Wear Their Look (look like any ped while staying Jason/Lucia) + Failsafe Restore + Animal Controls
// See NOTICE.md for full license & attribution notices.

use crate::kextras::player_ped;
use crate::locate::Game;
use crate::scriptthread::{SET_ENTITY_COORDS, native, v3};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const TASK_START_SCENARIO_IN_PLACE_HASH: u64 = 0xEDD6_EAB0_ADB4_ABC9;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const IS_MODEL_VALID: u64 = 0xF848_F103_C6D3_7271;
const IS_MODEL_A_VEHICLE: u64 = 0xD218_24F5_CAB0_9D98;
const IS_MODEL_A_PED: u64 = 0x292E_8225_3C0F_6216;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;

#[inline]
fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

#[inline]
fn is_pt() -> bool {
    crate::lang::code().starts_with("pt")
}

/// MurmurHash3_x64_128 (low 64 bits) of lowercase name — GTA VI's 64-bit model key!
pub fn model_key_64(name: &str) -> u64 {
    let lower: Vec<u8> = name.trim().bytes().map(|b| b.to_ascii_lowercase()).collect();
    let len = lower.len();
    let nblocks = len / 16;
    let mut h1: u64 = 0;
    let mut h2: u64 = 0;
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;

    for i in 0..nblocks {
        let mut k1 = u64::from_le_bytes(lower[i * 16..i * 16 + 8].try_into().unwrap());
        let mut k2 = u64::from_le_bytes(lower[i * 16 + 8..i * 16 + 16].try_into().unwrap());
        k1 = k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 ^= k1;
        h1 = h1.rotate_left(27).wrapping_add(h2).wrapping_mul(5).wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 ^= k2;
        h2 = h2.rotate_left(31).wrapping_add(h1).wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }

    let tail = &lower[nblocks * 16..];
    let mut k1: u64 = 0;
    let mut k2: u64 = 0;
    for (idx, &b) in tail.iter().enumerate() {
        if idx < 8 {
            k1 ^= u64::from(b) << (idx * 8);
        } else {
            k2 ^= u64::from(b) << ((idx - 8) * 8);
        }
    }
    if tail.len() > 8 {
        k2 = k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 ^= k2;
    }
    if !tail.is_empty() {
        k1 = k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 ^= k1;
    }
    h1 ^= len as u64;
    h2 ^= len as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    let fmix64 = |mut k: u64| -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    };
    h1 = fmix64(h1);
    h2 = fmix64(h2);
    h1.wrapping_add(h2)
}

// ============================================================================
// 1. 1,414 Named Landmarks (Teleport > Locations)
// ============================================================================

#[derive(Clone, Debug)]
pub struct Landmark {
    pub name: String,
    pub region: String,
    pub category: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

static LANDMARKS_RAW: &str = include_str!("../data/locations.txt");
static LANDMARKS: OnceLock<Vec<Landmark>> = OnceLock::new();

pub fn landmarks() -> &'static [Landmark] {
    LANDMARKS.get_or_init(|| {
        let mut out = Vec::with_capacity(1500);
        for line in LANDMARKS_RAW.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = t.split('|').collect();
            if cols.len() < 9 {
                continue;
            }
            let (Ok(x), Ok(y), Ok(z)) = (cols[1].parse::<f32>(), cols[2].parse::<f32>(), cols[3].parse::<f32>()) else {
                continue;
            };
            let region = cols[4].trim().to_string();
            let category = cols[6].trim().to_string();
            let name = cols[8].trim().trim_matches('"').to_string();
            if !name.is_empty() {
                out.push(Landmark { name, region, category, x, y, z });
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    })
}

pub fn teleport_landmark(g: &Game, idx: usize) -> String {
    let Some(lm) = landmarks().get(idx) else {
        return if is_pt() { "Local não encontrado".into() } else { "Location not found".into() };
    };
    let z = if lm.z.abs() < 0.01 {
        crate::spawn::ground_z(g, lm.x, lm.y, 650.0).unwrap_or(35.0) + 1.0
    } else {
        lm.z + 0.5
    };
    let (x, y) = (lm.x, lm.y);
    let ok = crate::scriptthread::call(move || {
        let ped = player_ped()?;
        let mover = crate::kextras::player_vehicle(ped).unwrap_or(ped);
        let vc = v3([x, y, z]);
        native(SET_ENTITY_COORDS, &[mover[0], mover[1], vc[0], vc[1], 0, 0, 0, 1]);
        Some(true)
    })
    .flatten()
    .unwrap_or(false);
    if ok {
        if is_pt() { format!("Teleportado para {} ({})", lm.name, lm.region) } else { format!("Teleported to {} ({})", lm.name, lm.region) }
    } else if is_pt() {
        "Falha ao teleportar".into()
    } else {
        "Teleport failed".into()
    }
}

// ============================================================================
// 2. 1,424 Scenario Animations
// ============================================================================

#[derive(Clone, Debug)]
pub struct AnimEntry {
    pub hash: u32,
    pub group: String,
    pub name: String,
}

static ANIMS_RAW: &str = include_str!("../data/animations.txt");
static ANIMS: OnceLock<Vec<AnimEntry>> = OnceLock::new();
pub static ANIM_TARGET: AtomicUsize = AtomicUsize::new(0); // 0 You, 1 Nearest Ped, 2 Nearby
static LAST_ANIM: Mutex<Option<(u32, String)>> = Mutex::new(None);

pub fn animations() -> &'static [AnimEntry] {
    ANIMS.get_or_init(|| {
        let mut out = Vec::with_capacity(1450);
        for line in ANIMS_RAW.lines() {
            let mut it = line.split('|');
            let (Some(h), Some(grp), Some(name)) = (it.next(), it.next(), it.next()) else { continue };
            let Ok(hash) = u32::from_str_radix(h.trim().trim_start_matches("0x"), 16) else { continue };
            out.push(AnimEntry { hash, group: grp.to_string(), name: name.to_string() });
        }
        out
    })
}

pub fn play_animation(g: &Game, idx: usize) -> String {
    let Some(a) = animations().get(idx) else {
        return if is_pt() { "Animação inválida".into() } else { "Invalid animation".into() };
    };
    let h = a.hash;
    let name = a.name.clone();
    *LAST_ANIM.lock().unwrap() = Some((h, name.clone()));
    let mode = ANIM_TARGET.load(Ordering::Relaxed) % 3;
    let near_handles: Vec<[u64; 2]> = if mode == 0 {
        Vec::new()
    } else if let Ok(me) = crate::game::player_ped(g)
        && let Some(pos) = crate::game::world_position(me)
    {
        let lim = if mode == 1 { 1 } else { 20 };
        crate::people::peds_near(g, me, pos, 25.0)
            .into_iter()
            .take(lim)
            .map(|p| crate::scriptthread::handle_of(g.base, p))
            .filter(|x| *x != [0, 0])
            .collect()
    } else {
        Vec::new()
    };
    crate::scriptthread::call(move || {
        let targets = if mode == 0 {
            player_ped().into_iter().collect::<Vec<_>>()
        } else {
            near_handles
        };
        for p in targets {
            native(CLEAR_PED_TASKS, &[p[0], p[1], 1, 0]);
            native(
                TASK_START_SCENARIO_IN_PLACE_HASH,
                &[p[0], p[1], u64::from(h), u64::MAX, 1, 0, f(-1.0), 0],
            );
        }
    });
    if is_pt() { format!("Animação: {name}") } else { format!("Animation: {name}") }
}

pub fn stop_animation() -> String {
    crate::scriptthread::call(|| {
        if let Some(p) = player_ped() {
            native(CLEAR_PED_TASKS, &[p[0], p[1], 1, 0]);
        }
    });
    if is_pt() { "Animação interrompida".into() } else { "Animation stopped".into() }
}

pub fn play_random_animation(g: &Game) -> String {
    let list = animations();
    if list.is_empty() {
        return String::new();
    }
    let idx = (crate::spawn::random() as usize) % list.len();
    play_animation(g, idx)
}

// ============================================================================
// 3. 4,800+ Spooner Objects + 17,690 Wardrobe Pieces
// ============================================================================

#[derive(Clone, Debug)]
pub struct SpoonerObject {
    pub category: String,
    pub name: String,
    pub hash: u64,
}

static OBJECTS_RAW: &str = include_str!("../data/objects.txt");
static OBJECTS: OnceLock<Vec<SpoonerObject>> = OnceLock::new();

pub fn spooner_objects() -> &'static [SpoonerObject] {
    OBJECTS.get_or_init(|| {
        let mut out = Vec::with_capacity(5000);
        for line in OBJECTS_RAW.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = t.split('|').collect();
            if cols.len() < 2 {
                continue;
            }
            let category = cols[0].trim().to_string();
            let name = cols[1].trim().to_string();
            let hash = cols
                .get(2)
                .and_then(|s| u64::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
                .unwrap_or_else(|| model_key_64(&name));
            if !name.is_empty() {
                out.push(SpoonerObject { category, name, hash });
            }
        }
        out
    })
}

#[derive(Clone, Debug)]
pub struct WardrobePiece {
    pub hash: u32,
    pub category: String,
    pub gender: u8, // 1 = Male/Jason, 2 = Female/Lucia, 0/3 = Any
    pub name: String,
}

static WARDROBE_RAW: &str = include_str!("../data/wardrobe_pieces.txt");
static WARDROBE: OnceLock<Vec<WardrobePiece>> = OnceLock::new();

pub fn wardrobe_pieces() -> &'static [WardrobePiece] {
    WARDROBE.get_or_init(|| {
        let mut out = Vec::with_capacity(18000);
        for line in WARDROBE_RAW.lines() {
            let mut it = line.split('|');
            let (Some(h), Some(cat), Some(gend), Some(name)) = (it.next(), it.next(), it.next(), it.next()) else {
                continue;
            };
            let Ok(hash) = u32::from_str_radix(h.trim().trim_start_matches("0x"), 16) else { continue };
            let gender = gend.trim().parse::<u8>().unwrap_or(0);
            out.push(WardrobePiece { hash, category: cat.to_string(), gender, name: name.to_string() });
        }
        out
    })
}

pub fn equip_wardrobe_piece(g: &Game, idx: usize) -> String {
    let Some(piece) = wardrobe_pieces().get(idx) else {
        return if is_pt() { "Peça inválida".into() } else { "Invalid piece".into() };
    };
    let msg = crate::outfit::wear(g, piece.hash, 0);
    if is_pt() { format!("Peça aplicada: {} ({msg})", piece.name) } else { format!("Equipped: {} ({msg})", piece.name) }
}

// ============================================================================
// 4. Spawn by Hash / Name (Auto-detects Vehicle, Ped, Object, Weapon, Clothing!)
// ============================================================================

#[derive(Debug, PartialEq, Eq)]
pub enum ParsedHashInput {
    Empty,
    Number { val: u64, wide: bool },
    Name(String),
}

pub fn parse_hash_input(raw: &str) -> ParsedHashInput {
    let s = raw.trim().trim_matches(|c| matches!(c, '"' | '\'' | ',' | ';' | '#')).trim();
    if s.is_empty() {
        return ParsedHashInput::Empty;
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
        && let Ok(v) = u64::from_str_radix(hex, 16)
    {
        return ParsedHashInput::Number { val: v, wide: hex.len() > 8 };
    }
    if s.starts_with('-')
        && let Ok(v) = s.parse::<i64>()
    {
        let wide = v < i32::MIN as i64;
        return ParsedHashInput::Number { val: if wide { v as u64 } else { u64::from(v as i32 as u32) }, wide };
    }
    if s.chars().all(|c| c.is_ascii_hexdigit()) && !s.chars().all(|c| c.is_ascii_digit()) && s.len() <= 16
        && let Ok(v) = u64::from_str_radix(s, 16)
    {
        return ParsedHashInput::Number { val: v, wide: s.len() > 8 };
    }
    if s.chars().all(|c| c.is_ascii_digit()) && (s.len() == 8 || s.len() == 16)
        && let Ok(v) = u64::from_str_radix(s, 16)
    {
        return ParsedHashInput::Number { val: v, wide: s.len() > 8 };
    }
    if s.chars().all(|c| c.is_ascii_digit())
        && let Ok(v) = s.parse::<u64>()
    {
        return ParsedHashInput::Number { val: v, wide: v > u32::MAX as u64 };
    }
    ParsedHashInput::Name(s.to_string())
}

pub fn spawn_by_hash_or_name(g: &Game, raw: &str) -> String {
    match parse_hash_input(raw) {
        ParsedHashInput::Empty => {
            if is_pt() { "Digite ou cole (Ctrl+V) um hash ou nome".into() } else { "Type or paste (Ctrl+V) a hash or name".into() }
        }
        ParsedHashInput::Name(name) => {
            // 1. Check weapon catalog by name
            let ql = name.to_lowercase();
            if let Some((wh, en, pt_n)) = crate::people::weapon_catalog_list()
                .into_iter()
                .find(|(_, e, p)| e.eq_ignore_ascii_case(&name) || p.eq_ignore_ascii_case(&name))
            {
                return crate::people::give_weapon_by_hash(g, wh, if is_pt() { &pt_n } else { &en });
            }
            // 2. Check vehicle catalog by internal model or display name
            if let Some((_, _, vd, vh, vs)) = crate::menu::vehicle_entries_snapshot()
                .into_iter()
                .find(|(_, m, d, _, _)| m.eq_ignore_ascii_case(&name) || d.eq_ignore_ascii_case(&name))
            {
                return crate::menu::spawn_entry(g, crate::menu::Kind::Vehicle, &vd, vh, vs);
            }
            // 3. Try MurmurHash3 64-bit model key (Vehicle -> Ped -> Object)
            let key = model_key_64(&name);
            if let Some(msg) = try_spawn_model_key(g, &name, key) {
                return msg;
            }
            // 4. Try Wardrobe piece by exact or partial match
            if let Some((idx, _)) = wardrobe_pieces().iter().enumerate().find(|(_, p)| p.name.to_lowercase().contains(&ql)) {
                return equip_wardrobe_piece(g, idx);
            }
            // 5. Try 32-bit JOAAT weapon or clothing item
            let h32 = crate::garage::joaat(&name);
            crate::outfit::wear(g, h32, 0)
        }
        ParsedHashInput::Number { val, wide } => {
            if wide {
                if let Some(msg) = try_spawn_model_key(g, &format!("0x{val:016X}"), val) {
                    return msg;
                }
                if is_pt() { format!("Modelo 0x{val:016X} não existe nesta build") } else { format!("Model 0x{val:016X} not in this build") }
            } else {
                let h32 = val as u32;
                // Check weapon first
                if crate::people::weapon_catalog_list().iter().any(|(h, _, _)| *h == h32) {
                    return crate::people::give_weapon_by_hash(g, h32, &format!("0x{h32:08X}"));
                }
                // Check wardrobe / clothing item
                crate::outfit::wear(g, h32, 0)
            }
        }
    }
}

fn try_spawn_model_key(g: &Game, label: &str, key: u64) -> Option<String> {
    let kind = crate::scriptthread::call(move || {
        if native(IS_MODEL_A_VEHICLE, &[key]).is_some_and(|r| r[0] & 0xff != 0) {
            1
        } else if native(IS_MODEL_A_PED, &[key]).is_some_and(|r| r[0] & 0xff != 0) {
            2
        } else if native(IS_MODEL_VALID, &[key]).is_some_and(|r| r[0] & 0xff != 0) {
            3
        } else {
            0
        }
    })
    .unwrap_or(0);
    match kind {
        1 => Some(crate::menu::spawn_entry(g, crate::menu::Kind::Vehicle, label, key, 4.5)),
        2 => Some(crate::people::spawn_copy(g, key, 0)),
        3 => Some(crate::spooner::spawn_object_in_front(g, label, key)),
        _ => {
            // Fallback: check game's model table directly
            if crate::spawn::model_by_hash(g, key).is_some() {
                Some(crate::spooner::spawn_object_in_front(g, label, key))
            } else {
                None
            }
        }
    }
}

// ============================================================================
// 5. Wear Their Look + Restore Character (Failsafe) + Animal Controls
// ============================================================================

static FAILSAFE_OUTFIT: Mutex<Option<(u64, u32)>> = Mutex::new(None);
pub static ANIMAL_FLY: AtomicBool = AtomicBool::new(false);

/// Applies the nearest NPC's look directly onto Jason/Lucia while KEEPING Jason/Lucia's identity
/// (missions, phone, shops, and BuckMe stay 100% functional!).
pub fn wear_nearest_npc_look(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else {
        return if is_pt() { "Sem personagem ativo".into() } else { "No player".into() };
    };
    let Some(pos) = crate::game::world_position(me) else {
        return if is_pt() { "Posição indisponível".into() } else { "No position".into() };
    };
    let near = crate::people::peds_near(g, me, pos, 25.0);
    let Some(&npc) = near.first() else {
        return if is_pt() { "Nenhum NPC próximo encontrado".into() } else { "No nearby NPC found".into() };
    };
    // Save failsafe restore point before modifying look!
    let _ = save_failsafe_point(g);
    let npc_model = crate::mem::read::<u64>(npc + 0x20)
        .filter(|&m| crate::mem::ptr_ok(m))
        .and_then(|m| crate::mem::read::<u64>(m + 0x60))
        .unwrap_or(0);
    let Some(ped) = crate::scriptthread::call(player_ped).flatten() else {
        return if is_pt() { "Sem ped do jogador".into() } else { "No player ped".into() };
    };
    if npc_model != 0 {
        crate::outfit::wear_outfit(g, ped, npc_model, 0);
        if is_pt() {
            "Wear Their Look aplicado! Você continua sendo Jason/Lucia (missões e celular intactos).".into()
        } else {
            "Wear Their Look applied! You stay Jason/Lucia (story & phone intact).".into()
        }
    } else if is_pt() {
        "Não foi possível ler o visual deste NPC".into()
    } else {
        "Could not read this NPC's look".into()
    }
}

pub fn save_failsafe_point(g: &Game) -> String {
    let Ok(me) = crate::game::player_ped(g) else {
        return if is_pt() { "Sem personagem ativo".into() } else { "No player".into() };
    };
    let my_model = crate::mem::read::<u64>(me + 0x20)
        .filter(|&m| crate::mem::ptr_ok(m))
        .and_then(|m| crate::mem::read::<u64>(m + 0x60))
        .unwrap_or(0);
    let eq = crate::scriptthread::call(|| player_ped().map(crate::outfit::equipped))
        .flatten()
        .unwrap_or(0);
    if my_model != 0 {
        *FAILSAFE_OUTFIT.lock().unwrap() = Some((my_model, eq));
        if is_pt() { "Ponto de restauração (Failsafe) salvo!".into() } else { "Failsafe restore point saved!".into() }
    } else if is_pt() {
        "Não foi possível salvar ponto de restauração".into()
    } else {
        "Could not save restore point".into()
    }
}

/// Restores Jason/Lucia cleanly if invisible or broken after Wear Their Look / clothing changes!
pub fn restore_character_failsafe(g: &Game) -> String {
    // First bring back original protagonist if transformed
    let _ = crate::swap::back_to_me();
    let snap = *FAILSAFE_OUTFIT.lock().unwrap();
    let Some(ped) = crate::scriptthread::call(player_ped).flatten() else {
        return if is_pt() { "Sem personagem ativo".into() } else { "No player".into() };
    };
    let my_model = crate::game::player_ped(g)
        .ok()
        .and_then(|me| crate::mem::read::<u64>(me + 0x20))
        .filter(|&m| crate::mem::ptr_ok(m))
        .and_then(|m| crate::mem::read::<u64>(m + 0x60))
        .unwrap_or(0);
    if let Some((m, eq)) = snap {
        if eq != 0 && crate::outfit::wear_hash(g, ped, eq) {
            return if is_pt() { "Personagem restaurado pelo Failsafe!".into() } else { "Character restored via Failsafe!".into() };
        }
        crate::outfit::dress_default(g, ped, m);
    } else if my_model != 0 {
        crate::outfit::dress_default(g, ped, my_model);
    }
    let _ = crate::outfit::dress_back(g, ped);
    if is_pt() {
        "Failsafe concluído! Salve o jogo para fixar o visual restaurado.".into()
    } else {
        "Failsafe complete! Save the game to lock in the restored look.".into()
    }
}

pub fn animal_jump() -> String {
    crate::scriptthread::call(|| {
        if let Some(p) = player_ped() {
            let fw = native(GET_ENTITY_FORWARD_VECTOR, &p).map(|r| crate::scriptthread::to_v3(&r)).unwrap_or([0.0, 1.0, 0.0]);
            let vel = v3([fw[0] * 6.0, fw[1] * 6.0, 9.5]);
            native(SET_ENTITY_VELOCITY, &[p[0], p[1], vel[0], vel[1]]);
        }
    });
    if is_pt() { "Animal: pulo executado!".into() } else { "Animal: jump!".into() }
}

pub fn toggle_animal_fly() -> String {
    let on = !ANIMAL_FLY.load(Ordering::Relaxed);
    ANIMAL_FLY.store(on, Ordering::Relaxed);
    if on != crate::toggles::is_on(39) {
        let _ = crate::toggles::toggle(39); // reuse smooth flight engine
    }
    format!(
        "{}: {}",
        if is_pt() { "Voo animal" } else { "Animal Flight" },
        if on { if is_pt() { "ligado" } else { "on" } } else { if is_pt() { "desligado" } else { "off" } }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_kerosene_catalogs_parse_completely() {
        assert!(landmarks().len() >= 1400, "landmarks={}", landmarks().len());
        assert!(animations().len() >= 1400, "anims={}", animations().len());
        assert!(spooner_objects().len() >= 4500, "objects={}", spooner_objects().len());
        assert!(wardrobe_pieces().len() >= 17000, "wardrobe={}", wardrobe_pieces().len());
    }

    #[test]
    fn parses_hex_decimal_and_names_for_spawn_by_hash() {
        assert_eq!(parse_hash_input("0x5A25A67E"), ParsedHashInput::Number { val: 0x5A25A67E, wide: false });
        assert_eq!(parse_hash_input("0x0123456789ABCDEF"), ParsedHashInput::Number { val: 0x0123456789ABCDEF, wide: true });
        assert_eq!(parse_hash_input("banshee"), ParsedHashInput::Name("banshee".into()));
        assert_eq!(parse_hash_input("  "), ParsedHashInput::Empty);
        assert_ne!(model_key_64("banshee"), 0);
        assert_eq!(model_key_64("BANSHEE"), model_key_64("banshee"));
    }
}
