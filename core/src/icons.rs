// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum VehicleIcon {
    Super,
    Sport,
    Muscle,
    Sedan,
    Suv,
    Pickup,
    Compact,
    Van,
    Truck,
    Moto,
    Boat,
    Heli,
    Plane,
    Military,
    Emergency,
    Cycle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum WeaponIcon {
    Pistol,
    Revolver,
    Smg,
    Shotgun,
    Rifle,
    Sniper,
    Heavy,
    Melee,
    Throwable,
}

pub fn vehicle_icon_for_class(class_name: &str, model: &str) -> VehicleIcon {
    let m = model.to_ascii_lowercase();
    let infer_from_model = || -> VehicleIcon {
        if m.contains("heli") || m.contains("mav") || m.contains("buzz") || m.contains("chopper") || m.contains("frogger") || m.contains("valkyrie") || m.contains("cargobob") || m.contains("savage") {
            VehicleIcon::Heli
        } else if m.contains("jet") || m.contains("plane") || m.contains("lazer") || m.contains("hydra") || m.contains("shamal") || m.contains("luxor") || m.contains("titan") || m.contains("dodo") || m.contains("cuban") || m.contains("mallard") || m.contains("vestra") || m.contains("besra") {
            VehicleIcon::Plane
        } else if m.contains("boat") || m.contains("dinghy") || m.contains("shark") || m.contains("tug") || m.contains("airgator") || m.contains("squalo") || m.contains("jetmax") || m.contains("marquis") || m.contains("suntrap") || m.contains("tropic") || m.contains("seashark") || m.contains("longfin") || m.contains("speeder") {
            VehicleIcon::Boat
        } else if m.contains("police") || m.contains("pol") && (m.contains("cruiser") || m.contains("gaunt") || m.contains("inter") || m.contains("car")) || m.contains("ambu") || m.contains("fire") || m.contains("sheriff") || m.contains("fbi") || m.contains("pranger") || m.contains("riot") {
            VehicleIcon::Emergency
        } else if m.contains("tank") || m.contains("apc") || m.contains("rhino") || m.contains("insurgent") || m.contains("khanjali") || m.contains("barracks") || m.contains("crusader") || m.contains("halftrack") {
            VehicleIcon::Military
        } else if m.contains("bmx") || m.contains("cruiser") && !m.contains("police") || m.contains("scorcher") || m.contains("tribike") || m.contains("fixter") {
            VehicleIcon::Cycle
        } else if m.contains("bike") || m.contains("bati") || m.contains("sanchez") || m.contains("akuma") || m.contains("pcj") || m.contains("hakuchou") || m.contains("faggio") || m.contains("sanchez") || m.contains("ruffian") || m.contains("vader") || m.contains("daemon") || m.contains("bagger") || m.contains("hexer") || m.contains("double") || m.contains("nemesis") || m.contains("carbonrs") {
            VehicleIcon::Moto
        } else if m.contains("pickup") || m.contains("bison") || m.contains("rebel") || m.contains("sandking") || m.contains("caracara") || m.contains("bobcat") || m.contains("sadler") || m.contains("yosemite") || m.contains("walton") || m.contains("rancher") || m.contains("picador") || m.contains("kamacho") || m.contains("riata") || m.contains("bodhi") {
            VehicleIcon::Pickup
        } else if m.contains("van") || m.contains("burrito") || m.contains("pony") || m.contains("rumpo") || m.contains("speedo") || m.contains("youga") || m.contains("boxville") || m.contains("camper") || m.contains("journey") || m.contains("minivan") || m.contains("paradise") {
            VehicleIcon::Van
        } else if m.contains("truck") || m.contains("hauler") || m.contains("mule") || m.contains("phantom") || m.contains("dump") || m.contains("packer") || m.contains("benson") || m.contains("biff") || m.contains("pounder") || m.contains("flatbed") || m.contains("mixer") || m.contains("rubble") || m.contains("tiptruck") || m.contains("tractor") || m.contains("bus") || m.contains("coach") {
            VehicleIcon::Truck
        } else if m.contains("patriot") || m.contains("granger") || m.contains("cavalcade") || m.contains("baller") || m.contains("mesa") || m.contains("dubsta") || m.contains("landstalker") || m.contains("gresley") || m.contains("huntley") || m.contains("rocoto") || m.contains("serrano") || m.contains("seminole") || m.contains("radi") || m.contains("bjxl") || m.contains("fq2") || m.contains("habanero") || m.contains("jubilee") || m.contains("toros") || m.contains("rebla") || m.contains("novak") || m.contains("parkland") || m.contains("schutzen") {
            VehicleIcon::Suv
        } else if m.contains("impaler") || m.contains("gauntlet") || m.contains("vigero") || m.contains("dominator") || m.contains("sabre") || m.contains("dukes") || m.contains("stallion") || m.contains("buccaneer") || m.contains("tampa") || m.contains("phoenix") || m.contains("ruiner") || m.contains("blade") || m.contains("chino") || m.contains("vamos") || m.contains("tulip") || m.contains("ellie") || m.contains("deviant") || m.contains("hermes") || m.contains("hustler") || m.contains("nightshade") || m.contains("virgo") || m.contains("voodoo") || m.contains("lowline") {
            VehicleIcon::Muscle
        } else if m.contains("adder") || m.contains("zentorno") || m.contains("turismo") || m.contains("infernus") || m.contains("cheetah") || m.contains("entity") || m.contains("osiris") || m.contains("t20") || m.contains("reaper") || m.contains("tempesta") || m.contains("vagner") || m.contains("krieger") || m.contains("emerus") || m.contains("ignus") || m.contains("torero") || m.contains("vacca") || m.contains("voltic") || m.contains("bullet") || m.contains("banshee") || m.contains("mambagt") {
            VehicleIcon::Super
        } else if m.contains("jugular") || m.contains("comet") || m.contains("elegy") || m.contains("coquette") || m.contains("jester") || m.contains("feltzer") || m.contains("carbonizzare") || m.contains("massacro") || m.contains("seven70") || m.contains("pariah") || m.contains("itali") || m.contains("neo") || m.contains("schafter") || m.contains("kuruma") || m.contains("sultan") || m.contains("futo") || m.contains("penumbra") || m.contains("mamba") || m.contains("gt") || m.contains("coupe") || m.contains("sentinel") || m.contains("zion") || m.contains("felon") {
            VehicleIcon::Sport
        } else if m.contains("blista") || m.contains("issi") || m.contains("panto") || m.contains("prairie") || m.contains("rhapsody") || m.contains("brioso") || m.contains("dilettante") || m.contains("asbo") || m.contains("kanjo") || m.contains("club") || m.contains("weevil") || m.contains("greta") {
            VehicleIcon::Compact
        } else {
            VehicleIcon::Sedan
        }
    };
    match class_name {
        "Super" => VehicleIcon::Super,
        "Sports" | "Sports classics" | "Coupes" => VehicleIcon::Sport,
        "Muscle cars" => VehicleIcon::Muscle,
        "Compacts" => VehicleIcon::Compact,
        "Pickups" => VehicleIcon::Pickup,
        "SUVs" | "Off-road" => VehicleIcon::Suv,
        "Vans" | "Service" => VehicleIcon::Van,
        "Commercial" | "Industrial" | "Utility" | "Trains" => VehicleIcon::Truck,
        "Motorcycles" => VehicleIcon::Moto,
        "Cycles" => VehicleIcon::Cycle,
        "Boats" => VehicleIcon::Boat,
        "Helicopters" => VehicleIcon::Heli,
        "Planes" => VehicleIcon::Plane,
        "Emergency" => VehicleIcon::Emergency,
        "Military" | "Armored" | "Weaponized" => VehicleIcon::Military,
        "Sedans" => infer_from_model(),
        _ => infer_from_model(),
    }
}

pub fn classify_weapon(name: &str) -> WeaponIcon {
    let n = name.to_ascii_lowercase();
    // 1. Specific melee/tool checks first so "flashlight" doesn't hit "flash" and "combat" doesn't hit "bat"!
    if n.contains("(melee)")
        || n.contains("knife")
        || n.contains("faca")
        || n.contains("baseball bat")
        || n.contains("baton")
        || n.contains("crowbar")
        || n.contains("hammer")
        || n.contains("hatchet")
        || n.contains("machete")
        || n.contains("wrench")
        || n.contains("axe")
        || n.contains("bottle")
        || n.contains("blade")
        || n.contains("knuckle")
        || n.contains("pool cue")
        || n.contains("flashlight")
        || n.contains("fishing rod")
        || n.contains("golf")
        || n.contains("shovel")
    {
        WeaponIcon::Melee
    // 2. Throwables
    } else if n.contains("(throwable)")
        || n.contains("molotov")
        || n.contains("sticky bomb")
        || n.contains("frag grenade")
        || n.contains("flash grenade")
        || n.contains("c4")
        || n.contains("smoke")
        || n.contains("mine")
        || (n.contains("flare") && !n.contains("pistol"))
        || (n.contains("grenade") && !n.contains("launcher"))
    {
        WeaponIcon::Throwable
    // 3. Snipers (before Heavy so "Heavy Sniper" stays Sniper!)
    } else if n.contains("sniper")
        || n.contains("ff-50")
        || n.contains("ff-sr")
        || n.contains("laird")
        || n.contains("sm-69")
        || n.contains("bfg")
        || n.contains(".338")
        || n.contains("precis")
    {
        WeaponIcon::Sniper
    // 4. SMGs (before Heavy so "Heavy SMG" & "Combat PDW" stay SMG!)
    } else if n.contains("smg")
        || n.contains("pdw")
        || n.contains("dsg")
        || n.contains("machine pistol")
        || n.contains("uzi")
        || n.contains("submachine")
        || n.contains("mp5")
        || n.contains("pd-90")
        || n.contains("vf5")
        || n.contains("w-10")
        || n.contains("vatra")
    {
        WeaponIcon::Smg
    // 5. Shotguns (before Heavy/Combat)
    } else if n.contains("shotgun")
        || n.contains("pump")
        || n.contains("escopeta")
        || n.contains("sawed")
        || n.contains("comshot")
        || n.contains("kvga-12")
        || n.contains("super400")
        || n.contains("moreland")
        || n.contains("az1200")
    {
        WeaponIcon::Shotgun
    // 6. Heavy & Launchers (including Combat MG / Heavy MG / LMG)
    } else if n.contains("launcher")
        || n.contains("rocket")
        || n.contains("rpg")
        || n.contains("h-at")
        || n.contains("glr40")
        || n.contains("speargun")
        || n.contains("boomer")
        || n.contains("minigun")
        || n.contains("railgun")
        || n.contains("flamethrower")
        || n.contains("combat mg")
        || n.contains("heavy mg")
        || n.contains("lmg")
        || n.contains("m350")
    {
        WeaponIcon::Heavy
    // 7. Rifles
    } else if n.contains("rifle")
        || n.contains("assault")
        || n.contains("carbine")
        || n.contains("marksman")
        || n.contains("bullpup")
        || n.contains("vf-g1")
        || n.contains("duke 556")
        || n.contains("fra ")
        || n.contains("w-14")
        || n.contains("w-22")
        || n.contains("kz-59")
        || n.contains("fuzil")
    {
        WeaponIcon::Rifle
    // 8. Revolvers
    } else if n.contains("revolver")
        || n.contains("revólver")
        || n.contains("magnum")
        || n.contains("mustang")
        || n.contains("wcr1")
        || n.contains("akulus")
        || n.contains("morgan")
        || n.contains(".357")
        || n.contains(".44")
    {
        WeaponIcon::Revolver
    } else {
        WeaponIcon::Pistol
    }
}

/// Exact embedded studio icon slot (0..16) for each vehicle class.
fn vehicle_atlas_slot(kind: VehicleIcon) -> usize {
    match kind {
        VehicleIcon::Super => 0,
        VehicleIcon::Sport => 1,
        VehicleIcon::Muscle => 2,
        VehicleIcon::Sedan => 3,
        VehicleIcon::Suv => 4,
        VehicleIcon::Pickup => 5,
        VehicleIcon::Compact => 6,
        VehicleIcon::Van => 7,
        VehicleIcon::Truck => 8,
        VehicleIcon::Moto => 9,
        VehicleIcon::Cycle => 10,
        VehicleIcon::Boat => 11,
        VehicleIcon::Heli => 12,
        VehicleIcon::Plane => 13,
        VehicleIcon::Emergency => 14,
        VehicleIcon::Military => 15,
    }
}

/// Exact embedded studio icon slot (16..48) matching every specific weapon archetype.
fn weapon_atlas_slot(kind: WeaponIcon, name: &str) -> usize {
    let n = name.to_ascii_lowercase();
    match kind {
        WeaponIcon::Rifle => {
            if n.contains("bullpup") || n.contains("heathen") {
                18
            } else if n.contains("battle") || n.contains("fra") {
                17
            } else if n.contains("hunting") || n.contains("marksman") || n.contains("sporting") || n.contains("w-14") || n.contains("w-22") || n.contains("m306") {
                20
            } else if n.contains("carbine") || n.contains("special") || n.contains("556") || n.contains("vf-g1") || n.contains("mediator") {
                19
            } else {
                16 // AK-style assault rifle (Kozlov KZ-59)
            }
        }
        WeaponIcon::Smg => {
            if n.contains("micro") || n.contains("machine pistol") || n.contains("w-10") || n.contains("type 9") || n.contains("uzi") {
                23
            } else if n.contains("compact") || n.contains("tactical") || n.contains("vf5") || n.contains("dsg") {
                22
            } else {
                21 // MP5-style assault/heavy SMG & PDW
            }
        }
        WeaponIcon::Shotgun => {
            if n.contains("double") || n.contains("sawed") || n.contains("longshot") || n.contains("drifter") {
                25
            } else {
                24
            }
        }
        WeaponIcon::Sniper => {
            if n.contains("heavy") || n.contains("ff-50") || n.contains(".50") {
                27
            } else {
                26
            }
        }
        WeaponIcon::Pistol => {
            if n.contains("stun") || n.contains("shocker") || n.contains("taser") {
                29
            } else {
                28
            }
        }
        WeaponIcon::Revolver => 30,
        WeaponIcon::Heavy => {
            if n.contains("mg") || n.contains("m350") || n.contains("lmg") {
                31
            } else if n.contains("speargun") || n.contains("bullhead") {
                34
            } else if n.contains("compact launcher") || n.contains("boomer") {
                35
            } else if n.contains("grenade") || n.contains("glr40") {
                33
            } else {
                32 // RPG launcher
            }
        }
        WeaponIcon::Melee => {
            if n.contains("baseball") {
                36
            } else if n.contains("baton") {
                37
            } else if n.contains("knuckle") {
                39
            } else if n.contains("pool") {
                40
            } else if n.contains("flashlight") {
                41
            } else if n.contains("fishing") {
                42
            } else if n.contains("crowbar") || n.contains("wrench") {
                43
            } else {
                38 // Hunting knife
            }
        }
        WeaponIcon::Throwable => {
            if n.contains("sticky") || n.contains("c4") {
                44
            } else if n.contains("flash") {
                45
            } else if n.contains("molotov") {
                47
            } else {
                46 // Frag grenade
            }
        }
    }
}

struct EmbeddedAtlas {
    count: usize,
    w: usize,
    h: usize,
    argb: Vec<u32>,
}

fn embedded_atlas() -> Option<&'static EmbeddedAtlas> {
    static ATLAS: OnceLock<Option<EmbeddedAtlas>> = OnceLock::new();
    ATLAS
        .get_or_init(|| {
            use windows_sys::Win32::Storage::Compression::{
                COMPRESS_ALGORITHM_LZMS, CloseDecompressor, CreateDecompressor, Decompress,
            };
            const PACK: &[u8] = include_bytes!("icons.bin");
            if PACK.len() < 14 || &PACK[0..4] != b"TKI1" {
                return None;
            }
            let count = u16::from_le_bytes([PACK[4], PACK[5]]) as usize;
            let w = u16::from_le_bytes([PACK[6], PACK[7]]) as usize;
            let h = u16::from_le_bytes([PACK[8], PACK[9]]) as usize;
            let raw_len = u32::from_le_bytes([PACK[10], PACK[11], PACK[12], PACK[13]]) as usize;
            if count == 0 || w == 0 || h == 0 || raw_len != count * w * h * 4 {
                return None;
            }
            let mut dec = std::ptr::null_mut();
            let mut raw = vec![0u8; raw_len];
            let mut out = 0usize;
            let ok = unsafe {
                CreateDecompressor(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut dec) != 0 && {
                    let r = Decompress(
                        dec,
                        PACK[14..].as_ptr().cast(),
                        PACK.len() - 14,
                        raw.as_mut_ptr().cast(),
                        raw_len,
                        &mut out,
                    ) != 0;
                    CloseDecompressor(dec);
                    r && out == raw_len
                }
            };
            if !ok {
                return None;
            }
            let argb: Vec<u32> = raw
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            Some(EmbeddedAtlas { count, w, h, argb })
        })
        .as_ref()
}

#[allow(clippy::too_many_arguments)]
fn draw_embedded_slot(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    slot: usize,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    active: bool,
) -> bool {
    let Some(atlas) = embedded_atlas() else { return false };
    if slot >= atlas.count {
        return false;
    }
    let slice = &atlas.argb[slot * atlas.w * atlas.h..(slot + 1) * atlas.w * atlas.h];
    let pad = 2;
    let max_w = (rw - pad * 2).max(1) as f32;
    let max_h = (rh - pad * 2).max(1) as f32;
    let scale = (max_w / atlas.w as f32).min(max_h / atlas.h as f32);
    let dw = (atlas.w as f32 * scale).round().max(1.0) as i32;
    let dh = (atlas.h as f32 * scale).round().max(1.0) as i32;
    let dx0 = rx + (rw - dw) / 2;
    let dy0 = ry + (rh - dh) / 2;
    let sw = atlas.w as f32;
    let sh = atlas.h as f32;
    let boost = if active { 1.16f32 } else { 1.0 };

    for y in 0..dh {
        let py = dy0 + y;
        if py < clip_y0 || py >= clip_y1 || py < 0 || py >= bh {
            continue;
        }
        let fy = ((y as f32 + 0.5) * sh / dh as f32 - 0.5).clamp(0.0, sh - 1.001);
        let y0 = fy as usize;
        let y1 = (y0 + 1).min(atlas.h - 1);
        let wy = fy - y0 as f32;

        for x in 0..dw {
            let pxx = dx0 + x;
            if pxx < 0 || pxx >= bw {
                continue;
            }
            let fx = ((x as f32 + 0.5) * sw / dw as f32 - 0.5).clamp(0.0, sw - 1.001);
            let x0 = fx as usize;
            let x1 = (x0 + 1).min(atlas.w - 1);
            let wx = fx - x0 as f32;

            let p00 = slice[y0 * atlas.w + x0];
            let p10 = slice[y0 * atlas.w + x1];
            let p01 = slice[y1 * atlas.w + x0];
            let p11 = slice[y1 * atlas.w + x1];

            let bilerp = |shift: u32| -> f32 {
                let c00 = ((p00 >> shift) & 0xff) as f32;
                let c10 = ((p10 >> shift) & 0xff) as f32;
                let c01 = ((p01 >> shift) & 0xff) as f32;
                let c11 = ((p11 >> shift) & 0xff) as f32;
                let top = c00 + (c10 - c00) * wx;
                let bot = c01 + (c11 - c01) * wx;
                top + (bot - top) * wy
            };

            let a = bilerp(24) / 255.0;
            if a > 0.015 {
                let r = (bilerp(16) * boost).min(255.0) as u32;
                let g = (bilerp(8) * boost).min(255.0) as u32;
                let b = (bilerp(0) * boost).min(255.0) as u32;
                blend_px(px, bw, bh, pxx, py, (r << 16) | (g << 8) | b, a);
            }
        }
    }
    true
}

pub fn weapon_cat_label(cat: WeaponIcon, pt: bool) -> &'static str {
    match (cat, pt) {
        (WeaponIcon::Pistol, true) => "Pistola",
        (WeaponIcon::Pistol, false) => "Pistol",
        (WeaponIcon::Revolver, true) => "Revólver",
        (WeaponIcon::Revolver, false) => "Revolver",
        (WeaponIcon::Smg, _) => "SMG",
        (WeaponIcon::Shotgun, true) => "Escopeta",
        (WeaponIcon::Shotgun, false) => "Shotgun",
        (WeaponIcon::Rifle, true) => "Fuzil",
        (WeaponIcon::Rifle, false) => "Rifle",
        (WeaponIcon::Sniper, _) => "Sniper",
        (WeaponIcon::Heavy, true) => "Pesada",
        (WeaponIcon::Heavy, false) => "Heavy",
        (WeaponIcon::Melee, true) => "Corpo a corpo",
        (WeaponIcon::Melee, false) => "Melee",
        (WeaponIcon::Throwable, true) => "Arremessável",
        (WeaponIcon::Throwable, false) => "Throwable",
    }
}

pub const ALL_WEAPON_CATS: [WeaponIcon; 9] = [
    WeaponIcon::Pistol,
    WeaponIcon::Revolver,
    WeaponIcon::Smg,
    WeaponIcon::Shotgun,
    WeaponIcon::Rifle,
    WeaponIcon::Sniper,
    WeaponIcon::Heavy,
    WeaponIcon::Melee,
    WeaponIcon::Throwable,
];

pub fn pretty_vehicle_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4);
    let mut prev_alpha = false;
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch == '_' || ch == '-' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
                prev_alpha = false;
            }
            continue;
        }
        if ch.is_ascii_digit() && prev_alpha && !prev_space {
            out.push(' ');
            prev_space = true;
        }
        if prev_space {
            out.push(ch.to_ascii_uppercase());
            prev_space = false;
        } else {
            out.push(ch);
        }
        prev_alpha = ch.is_ascii_alphabetic();
    }
    out
}

// --- Custom PNG & BMP icon cache (`%LOCALAPPDATA%/Tekila Trainer/icons/{vehicles,weapons}/<name>.{png,bmp}`) ---

struct CachedIcon {
    w: usize,
    h: usize,
    argb: Vec<u32>,
}

static CUSTOM_ICONS: Mutex<Option<HashMap<String, Option<CachedIcon>>>> = Mutex::new(None);

fn load_png(path: &std::path::Path) -> Option<CachedIcon> {
    let file = std::fs::File::open(path).ok()?;
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let out_info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..out_info.buffer_size()];
    let mut argb = vec![0u32; w * h];
    match out_info.color_type {
        png::ColorType::Rgba => {
            for (i, c) in bytes.chunks_exact(4).enumerate().take(argb.len()) {
                argb[i] = ((c[3] as u32) << 24) | ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
            }
        }
        png::ColorType::Rgb => {
            for (i, c) in bytes.chunks_exact(3).enumerate().take(argb.len()) {
                argb[i] = 0xff00_0000 | ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for (i, c) in bytes.chunks_exact(2).enumerate().take(argb.len()) {
                let g = c[0] as u32;
                argb[i] = ((c[1] as u32) << 24) | (g << 16) | (g << 8) | g;
            }
        }
        png::ColorType::Grayscale => {
            for (i, &g) in bytes.iter().enumerate().take(argb.len()) {
                let g = g as u32;
                argb[i] = 0xff00_0000 | (g << 16) | (g << 8) | g;
            }
        }
        _ => return None,
    }
    Some(CachedIcon { w, h, argb })
}

fn load_bmp(path: &std::path::Path) -> Option<CachedIcon> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 54 || &data[0..2] != b"BM" {
        return None;
    }
    let off = u32::from_le_bytes(data[10..14].try_into().ok()?) as usize;
    let w = i32::from_le_bytes(data[18..22].try_into().ok()?);
    let h_raw = i32::from_le_bytes(data[22..26].try_into().ok()?);
    let bpp = u16::from_le_bytes(data[28..30].try_into().ok()?);
    let comp = u32::from_le_bytes(data[30..34].try_into().ok()?);
    if w <= 0 || w > 1024 || h_raw == 0 || h_raw.abs() > 1024 || (bpp != 24 && bpp != 32) || (comp != 0 && comp != 3) {
        return None;
    }
    let (wu, hu) = (w as usize, h_raw.unsigned_abs() as usize);
    let top_down = h_raw < 0;
    let stride = ((wu * (bpp as usize / 8) + 3) / 4) * 4;
    if off + stride * hu > data.len() {
        return None;
    }
    let mut argb = vec![0u32; wu * hu];
    for y in 0..hu {
        let sy = if top_down { y } else { hu - 1 - y };
        let row = &data[off + sy * stride..off + (sy + 1) * stride];
        for x in 0..wu {
            let i = x * (bpp as usize / 8);
            let (b, g, r) = (row[i] as u32, row[i + 1] as u32, row[i + 2] as u32);
            let a = if bpp == 32 { row[i + 3] as u32 } else { 255 };
            argb[y * wu + x] = (a << 24) | (r << 16) | (g << 8) | b;
        }
    }
    Some(CachedIcon { w: wu, h: hu, argb })
}

fn load_icon_candidates(dir: &std::path::Path, kind_dir: &str, candidates: &[String]) -> Option<CachedIcon> {
    let base = dir.join(kind_dir);
    for stem in candidates {
        let p_png = base.join(format!("{stem}.png"));
        if p_png.is_file() && let Some(img) = load_png(&p_png) {
            return Some(img);
        }
        let p_bmp = base.join(format!("{stem}.bmp"));
        if p_bmp.is_file() && let Some(img) = load_bmp(&p_bmp) {
            return Some(img);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn try_draw_custom(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    kind_dir: &str,
    cache_key: &str,
    candidates: &[String],
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
) -> bool {
    let mut cache = CUSTOM_ICONS.lock().unwrap();
    let map = cache.get_or_insert_with(HashMap::new);
    let entry = map.entry(cache_key.to_string()).or_insert_with(|| {
        let dir = crate::log::beside("icons")?;
        load_icon_candidates(&dir, kind_dir, candidates)
    });
    let Some(img) = entry.as_ref() else { return false };
    let pad = 3;
    let max_w = (rw - pad * 2).max(1) as f32;
    let max_h = (rh - pad * 2).max(1) as f32;
    let scale = (max_w / img.w as f32).min(max_h / img.h as f32);
    let dw = (img.w as f32 * scale).round().max(1.0) as i32;
    let dh = (img.h as f32 * scale).round().max(1.0) as i32;
    let dx0 = rx + (rw - dw) / 2;
    let dy0 = ry + (rh - dh) / 2;
    for y in 0..dh {
        let py = dy0 + y;
        if py < clip_y0 || py >= clip_y1 || py < 0 || py >= bh {
            continue;
        }
        let sy = (y as usize * img.h) / dh as usize;
        for x in 0..dw {
            let pxx = dx0 + x;
            if pxx < 0 || pxx >= bw {
                continue;
            }
            let sx = (x as usize * img.w) / dw as usize;
            let c = img.argb[sy * img.w + sx];
            let a = (c >> 24) as f32 / 255.0;
            if a > 0.01 {
                blend_px(px, bw, bh, pxx, py, c & 0x00ff_ffff, a);
            }
        }
    }
    true
}

// --- Anti-aliased vector icon primitives with vertical viewport clipping ---

#[inline]
pub fn blend_px(px: &mut [u32], bw: i32, bh: i32, x: i32, y: i32, rgb: u32, a: f32) {
    if x < 0 || y < 0 || x >= bw || y >= bh || a <= 0.001 {
        return;
    }
    let a = a.clamp(0.0, 1.0);
    let idx = (y * bw + x) as usize;
    let dst = px[idx];
    let da = (dst >> 24) as f32 / 255.0;
    let inv = 1.0 - a;
    let ch = |sh: u32| {
        let s = ((rgb >> sh) & 0xff) as f32;
        let d = ((dst >> sh) & 0xff) as f32;
        (s * a + d * inv).clamp(0.0, 255.0) as u32
    };
    let out_a = ((a + da * inv).clamp(0.0, 1.0) * 255.0) as u32;
    px[idx] = (out_a << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0);
}

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 < 1e-6 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) };
    (px - (ax + dx * t)).hypot(py - (ay + dy * t))
}

struct Canvas<'a> {
    px: &'a mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    ox: f32,
    oy: f32,
    sx: f32,
    sy: f32,
}

impl<'a> Canvas<'a> {
    fn map(&self, u: f32, v: f32) -> (f32, f32) {
        (self.ox + u * self.sx, self.oy + v * self.sy)
    }

    fn put(&mut self, x: i32, y: i32, rgb: u32, a: f32) {
        if y >= self.clip_y0 && y < self.clip_y1 {
            blend_px(self.px, self.bw, self.bh, x, y, rgb, a);
        }
    }

    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, rgb: u32, alpha: f32) {
        let (ax, ay) = self.map(x0, y0);
        let (bx, by) = self.map(x1, y1);
        let r = (thick * self.sy * 0.5).max(0.75);
        let pad = r + 1.5;
        let min_x = (ax.min(bx) - pad).floor() as i32;
        let max_x = (ax.max(bx) + pad).ceil() as i32;
        let min_y = ((ay.min(by) - pad).floor() as i32).max(self.clip_y0);
        let max_y = ((ay.max(by) + pad).ceil() as i32).min(self.clip_y1 - 1);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = seg_dist(x as f32 + 0.5, y as f32 + 0.5, ax, ay, bx, by);
                let cov = (r + 0.65 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.put(x, y, rgb, cov * alpha);
                }
            }
        }
    }

    fn poly_fill(&mut self, pts: &[(f32, f32)], rgb: u32, alpha: f32) {
        if pts.len() < 3 {
            return;
        }
        let m: Vec<(f32, f32)> = pts.iter().map(|&(u, v)| self.map(u, v)).collect();
        let min_y = (m.iter().map(|p| p.1).fold(f32::INFINITY, f32::min).floor() as i32).max(self.clip_y0);
        let max_y = (m.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max).ceil() as i32).min(self.clip_y1 - 1);
        let mut xs = Vec::with_capacity(8);
        for y in min_y..=max_y {
            let yf = y as f32 + 0.5;
            xs.clear();
            let mut j = m.len() - 1;
            for i in 0..m.len() {
                let (xi, yi) = m[i];
                let (xj, yj) = m[j];
                if (yi > yf) != (yj > yf) {
                    xs.push(xi + (yf - yi) * (xj - xi) / (yj - yi));
                }
                j = i;
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for pair in xs.chunks_exact(2) {
                let x0 = pair[0].floor() as i32;
                let x1 = pair[1].ceil() as i32;
                for x in x0..x1 {
                    self.put(x, y, rgb, alpha);
                }
            }
        }
    }

    fn poly_stroke(&mut self, pts: &[(f32, f32)], closed: bool, thick: f32, rgb: u32, alpha: f32) {
        for w in pts.windows(2) {
            self.line(w[0].0, w[0].1, w[1].0, w[1].1, thick, rgb, alpha);
        }
        if closed && pts.len() >= 3 {
            let a = pts[pts.len() - 1];
            let b = pts[0];
            self.line(a.0, a.1, b.0, b.1, thick, rgb, alpha);
        }
    }

    fn rect_fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: u32, alpha: f32) {
        let (ax, ay) = self.map(x0, y0);
        let (bx, by) = self.map(x1, y1);
        let (x_min, x_max) = (ax.min(bx).floor() as i32, ax.max(bx).ceil() as i32);
        let y_min = (ay.min(by).floor() as i32).max(self.clip_y0);
        let y_max = (ay.max(by).ceil() as i32).min(self.clip_y1);
        for y in y_min..y_max {
            for x in x_min..x_max {
                self.put(x, y, rgb, alpha);
            }
        }
    }

    fn wheel(&mut self, cx: f32, cy: f32, rad: f32, body: u32, hub: u32) {
        let (mx, my) = self.map(cx, cy);
        let mr = rad * self.sy;
        let hw = (0.055 * self.sy * 0.5).max(0.8);
        let pad = mr + hw + 1.5;
        let min_x = (mx - pad).floor() as i32;
        let max_x = (mx + pad).ceil() as i32;
        let min_y = ((my - pad).floor() as i32).max(self.clip_y0);
        let max_y = ((my + pad).ceil() as i32).min(self.clip_y1 - 1);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let d = (x as f32 + 0.5 - mx).hypot(y as f32 + 0.5 - my);
                let fcov = (mr - hw + 0.5 - d).clamp(0.0, 1.0);
                if fcov > 0.0 {
                    self.put(x, y, DARK_FILL, fcov);
                }
                let hub_cov = (mr * 0.42 - d).clamp(0.0, 1.0);
                if hub_cov > 0.0 {
                    self.put(x, y, hub, hub_cov * 0.85);
                }
                let rcov = (hw + 0.65 - (d - mr).abs()).clamp(0.0, 1.0);
                if rcov > 0.0 {
                    self.put(x, y, body, rcov);
                }
            }
        }
    }
}

const WHITE: u32 = 0x00EE_EAFF;
const BODY_FILL: u32 = 0x0026_1E47;
const GLASS_FILL: u32 = 0x000E_2E4A;
const CYAN: u32 = 0x0000_E5FF;
const MAGENTA: u32 = 0x00FF_2A85;
const CORAL: u32 = 0x00FF_8A4C;
const DARK_FILL: u32 = 0x000B_0819;

#[allow(clippy::too_many_arguments)]
pub fn draw_vehicle_icon(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    kind: VehicleIcon,
    model: &str,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    active: bool,
) {
    let low = model.to_ascii_lowercase().replace([' ', '/', '\\', ':'], "_");
    let cands = [low.clone(), format!("{kind:?}").to_ascii_lowercase()];
    if try_draw_custom(px, bw, bh, clip_y0, clip_y1, "vehicles", &format!("v/{low}"), &cands, rx, ry, rw, rh) {
        return;
    }
    if draw_embedded_slot(px, bw, bh, clip_y0, clip_y1, vehicle_atlas_slot(kind), rx, ry, rw, rh, active) {
        return;
    }
    let accent = if active { MAGENTA } else { CYAN };
    let body = if active { 0x00FF_FFFF } else { WHITE };
    let fill = if active { 0x0037_2159 } else { BODY_FILL };
    let mut c = Canvas {
        px,
        bw,
        bh,
        clip_y0,
        clip_y1,
        ox: rx as f32 + rw as f32 * 0.08,
        oy: ry as f32 + rh as f32 * 0.10,
        sx: rw as f32 * 0.84,
        sy: rh as f32 * 0.80,
    };
    match kind {
        VehicleIcon::Super => {
            let hull = [(0.05, 0.72), (0.09, 0.50), (0.34, 0.34), (0.64, 0.34), (0.86, 0.52), (0.96, 0.62), (0.95, 0.72)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.34, 0.48), (0.42, 0.37), (0.63, 0.37), (0.76, 0.48)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.03, 0.45, 0.14, 0.45, 0.06, MAGENTA, 0.98); // aero wing
            c.line(0.86, 0.59, 0.94, 0.61, 0.05, CYAN, 0.98); // LED headlight
            c.line(0.07, 0.57, 0.13, 0.57, 0.05, CORAL, 0.95); // taillight
            c.wheel(0.24, 0.73, 0.135, body, accent);
            c.wheel(0.77, 0.73, 0.135, body, accent);
        }
        VehicleIcon::Sport => {
            let hull = [(0.06, 0.72), (0.09, 0.50), (0.28, 0.33), (0.64, 0.33), (0.82, 0.50), (0.95, 0.56), (0.95, 0.72)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.29, 0.48), (0.35, 0.36), (0.62, 0.36), (0.75, 0.48)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.49, 0.35, 0.49, 0.48, 0.04, body, 0.85);
            c.line(0.87, 0.58, 0.94, 0.59, 0.05, CYAN, 0.95);
            c.wheel(0.24, 0.73, 0.13, body, accent);
            c.wheel(0.76, 0.73, 0.13, body, accent);
        }
        VehicleIcon::Muscle => {
            let hull = [(0.05, 0.72), (0.06, 0.49), (0.26, 0.33), (0.58, 0.33), (0.74, 0.48), (0.95, 0.49), (0.95, 0.72)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.26, 0.48), (0.32, 0.36), (0.56, 0.36), (0.68, 0.48)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.76, 0.45, 0.86, 0.45, 0.055, CORAL, 0.95); // hood scoop
            c.wheel(0.24, 0.73, 0.14, body, accent);
            c.wheel(0.77, 0.73, 0.13, body, accent);
        }
        VehicleIcon::Sedan => {
            let hull = [(0.06, 0.72), (0.09, 0.50), (0.26, 0.32), (0.66, 0.32), (0.81, 0.50), (0.94, 0.54), (0.94, 0.72)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.27, 0.48), (0.32, 0.35), (0.64, 0.35), (0.75, 0.48)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.49, 0.34, 0.49, 0.48, 0.04, body, 0.85);
            c.line(0.86, 0.58, 0.93, 0.58, 0.045, accent, 0.95);
            c.wheel(0.24, 0.73, 0.13, body, accent);
            c.wheel(0.76, 0.73, 0.13, body, accent);
        }
        VehicleIcon::Compact => {
            let hull = [(0.13, 0.72), (0.15, 0.45), (0.29, 0.29), (0.65, 0.29), (0.78, 0.48), (0.88, 0.54), (0.88, 0.72)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.28, 0.47), (0.34, 0.33), (0.62, 0.33), (0.73, 0.47)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.wheel(0.28, 0.73, 0.125, body, accent);
            c.wheel(0.73, 0.73, 0.125, body, accent);
        }
        VehicleIcon::Suv => {
            let hull = [(0.07, 0.71), (0.09, 0.28), (0.64, 0.28), (0.78, 0.46), (0.94, 0.50), (0.94, 0.71)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.14, 0.46), (0.15, 0.32), (0.62, 0.32), (0.73, 0.46)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.40, 0.30, 0.40, 0.46, 0.04, body, 0.85);
            c.line(0.14, 0.24, 0.58, 0.24, 0.04, accent, 0.9); // roof rails
            c.wheel(0.24, 0.74, 0.145, body, accent);
            c.wheel(0.77, 0.74, 0.145, body, accent);
        }
        VehicleIcon::Pickup => {
            let hull = [(0.06, 0.71), (0.06, 0.48), (0.42, 0.48), (0.44, 0.29), (0.68, 0.29), (0.79, 0.47), (0.94, 0.50), (0.94, 0.71)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.47, 0.47), (0.48, 0.33), (0.66, 0.33), (0.74, 0.47)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.wheel(0.24, 0.74, 0.145, body, accent);
            c.wheel(0.77, 0.74, 0.145, body, accent);
        }
        VehicleIcon::Van => {
            let hull = [(0.07, 0.71), (0.07, 0.27), (0.72, 0.27), (0.89, 0.47), (0.93, 0.71)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.59, 0.47), (0.59, 0.31), (0.71, 0.31), (0.84, 0.47)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.14, 0.50, 0.54, 0.50, 0.045, accent, 0.85);
            c.wheel(0.24, 0.74, 0.135, body, accent);
            c.wheel(0.76, 0.74, 0.135, body, accent);
        }
        VehicleIcon::Truck => {
            let box_pts = [(0.05, 0.70), (0.05, 0.24), (0.61, 0.24), (0.61, 0.70)];
            let cab_pts = [(0.61, 0.70), (0.61, 0.35), (0.82, 0.35), (0.94, 0.52), (0.94, 0.70)];
            c.poly_fill(&box_pts, fill, 0.92);
            c.poly_fill(&cab_pts, fill, 0.92);
            c.poly_fill(&[(0.66, 0.51), (0.66, 0.39), (0.80, 0.39), (0.89, 0.51)], GLASS_FILL, 0.95);
            c.poly_stroke(&box_pts, true, 0.055, body, 0.96);
            c.poly_stroke(&cab_pts, true, 0.055, body, 0.96);
            c.line(0.13, 0.46, 0.53, 0.46, 0.05, accent, 0.85);
            c.wheel(0.22, 0.74, 0.135, body, accent);
            c.wheel(0.78, 0.74, 0.135, body, accent);
        }
        VehicleIcon::Emergency => {
            let hull = [(0.06, 0.72), (0.09, 0.50), (0.27, 0.33), (0.66, 0.33), (0.82, 0.50), (0.94, 0.55), (0.94, 0.72)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&[(0.28, 0.48), (0.33, 0.36), (0.64, 0.36), (0.75, 0.48)], GLASS_FILL, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.line(0.39, 0.25, 0.47, 0.25, 0.08, MAGENTA, 1.0);
            c.line(0.49, 0.25, 0.57, 0.25, 0.08, CYAN, 1.0);
            c.wheel(0.24, 0.73, 0.13, body, accent);
            c.wheel(0.76, 0.73, 0.13, body, accent);
        }
        VehicleIcon::Military => {
            let hull = [(0.10, 0.61), (0.19, 0.44), (0.78, 0.44), (0.89, 0.61)];
            let tur = [(0.29, 0.44), (0.35, 0.27), (0.62, 0.27), (0.66, 0.44)];
            c.poly_fill(&hull, fill, 0.95);
            c.poly_fill(&tur, fill, 0.95);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.poly_stroke(&tur, true, 0.055, body, 0.96);
            c.line(0.64, 0.33, 0.96, 0.29, 0.07, CORAL, 0.98);
            c.poly_stroke(&[(0.11, 0.63), (0.88, 0.63), (0.83, 0.80), (0.16, 0.80)], true, 0.06, accent, 0.96);
        }
        VehicleIcon::Moto => {
            c.wheel(0.21, 0.71, 0.155, body, accent);
            c.wheel(0.79, 0.71, 0.155, body, accent);
            let fairing = [(0.34, 0.44), (0.58, 0.40), (0.76, 0.54), (0.52, 0.64)];
            c.poly_fill(&fairing, fill, 0.95);
            c.poly_stroke(&[(0.21, 0.71), (0.40, 0.46), (0.64, 0.42), (0.79, 0.71)], false, 0.06, body, 0.96);
            c.line(0.60, 0.28, 0.72, 0.46, 0.06, accent, 0.96);
            c.line(0.26, 0.45, 0.48, 0.45, 0.075, MAGENTA, 0.95);
        }
        VehicleIcon::Cycle => {
            c.wheel(0.23, 0.69, 0.155, body, accent);
            c.wheel(0.77, 0.69, 0.155, body, accent);
            c.poly_stroke(&[(0.23, 0.69), (0.44, 0.41), (0.67, 0.41), (0.49, 0.69), (0.23, 0.69)], false, 0.05, accent, 0.95);
            c.line(0.64, 0.33, 0.77, 0.69, 0.05, body, 0.96);
        }
        VehicleIcon::Boat => {
            let hull = [(0.05, 0.56), (0.95, 0.50), (0.82, 0.73), (0.14, 0.73)];
            let cab = [(0.26, 0.55), (0.40, 0.34), (0.66, 0.34), (0.74, 0.52)];
            c.poly_fill(&hull, fill, 0.92);
            c.poly_fill(&cab, GLASS_FILL, 0.9);
            c.poly_stroke(&hull, true, 0.055, body, 0.96);
            c.poly_stroke(&cab, false, 0.05, body, 0.95);
            c.line(0.08, 0.84, 0.36, 0.79, 0.05, accent, 0.92);
            c.line(0.36, 0.79, 0.64, 0.84, 0.05, accent, 0.92);
            c.line(0.64, 0.84, 0.92, 0.79, 0.05, accent, 0.92);
        }
        VehicleIcon::Heli => {
            let body_pts = [(0.34, 0.37), (0.70, 0.37), (0.88, 0.54), (0.74, 0.65), (0.34, 0.61)];
            c.poly_fill(&body_pts, fill, 0.94);
            c.poly_fill(&[(0.56, 0.40), (0.70, 0.40), (0.83, 0.53), (0.56, 0.53)], GLASS_FILL, 0.95);
            c.poly_stroke(&body_pts, true, 0.055, body, 0.96);
            c.line(0.12, 0.21, 0.90, 0.21, 0.06, accent, 0.98);
            c.line(0.52, 0.21, 0.52, 0.37, 0.055, body, 0.96);
            c.line(0.08, 0.48, 0.34, 0.50, 0.055, body, 0.96);
            c.line(0.08, 0.35, 0.08, 0.57, 0.055, MAGENTA, 0.98);
            c.line(0.32, 0.77, 0.82, 0.77, 0.05, body, 0.92);
        }
        VehicleIcon::Plane => {
            let fuse = [(0.08, 0.55), (0.42, 0.48), (0.88, 0.48), (0.94, 0.54), (0.86, 0.58), (0.12, 0.58)];
            c.poly_fill(&fuse, fill, 0.95);
            c.poly_stroke(&fuse, true, 0.05, body, 0.96);
            c.line(0.42, 0.52, 0.60, 0.20, 0.08, accent, 0.96);
            c.line(0.42, 0.54, 0.58, 0.83, 0.08, accent, 0.96);
            c.line(0.10, 0.54, 0.19, 0.31, 0.065, MAGENTA, 0.98);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_weapon_icon(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    kind: WeaponIcon,
    name: &str,
    hash: u32,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    active: bool,
) {
    let snake = name.to_ascii_lowercase().replace([' ', '-', '/', '\\', '.', ':'], "_");
    let compact: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    let cands = [
        snake.clone(),
        format!("weapon_{compact}"),
        format!("weapon_{snake}"),
        format!("0x{hash:08x}"),
        format!("{kind:?}").to_ascii_lowercase(),
    ];
    if try_draw_custom(px, bw, bh, clip_y0, clip_y1, "weapons", &format!("w/{hash:08x}"), &cands, rx, ry, rw, rh) {
        return;
    }
    if draw_embedded_slot(px, bw, bh, clip_y0, clip_y1, weapon_atlas_slot(kind, name), rx, ry, rw, rh, active) {
        return;
    }
    let accent = if active { MAGENTA } else { CYAN };
    let body = if active { 0x00FF_FFFF } else { WHITE };
    let fill = if active { 0x0037_2159 } else { BODY_FILL };
    let mut c = Canvas {
        px,
        bw,
        bh,
        clip_y0,
        clip_y1,
        ox: rx as f32 + rw as f32 * 0.08,
        oy: ry as f32 + rh as f32 * 0.10,
        sx: rw as f32 * 0.84,
        sy: rh as f32 * 0.80,
    };
    match kind {
        WeaponIcon::Pistol => {
            let slide = [(0.16, 0.28), (0.72, 0.28), (0.72, 0.45), (0.16, 0.45)];
            let grip = [(0.20, 0.45), (0.37, 0.45), (0.30, 0.82), (0.14, 0.80)];
            c.poly_fill(&slide, body, 0.94);
            c.poly_fill(&grip, fill, 0.95);
            c.poly_stroke(&grip, true, 0.055, body, 0.96);
            c.rect_fill(0.73, 0.31, 0.94, 0.41, accent, 0.95); // suppressor
            c.poly_stroke(&[(0.37, 0.46), (0.50, 0.46), (0.48, 0.58), (0.35, 0.58)], false, 0.04, accent, 0.9); // trigger guard
        }
        WeaponIcon::Revolver => {
            let grip = [(0.24, 0.44), (0.37, 0.48), (0.24, 0.82), (0.12, 0.74)];
            c.poly_fill(&grip, fill, 0.95);
            c.poly_stroke(&grip, true, 0.055, body, 0.96);
            c.rect_fill(0.32, 0.30, 0.56, 0.52, accent, 0.92); // cylinder
            c.rect_fill(0.56, 0.32, 0.92, 0.42, body, 0.96); // long barrel
            c.line(0.24, 0.32, 0.32, 0.38, 0.06, CORAL, 0.95); // hammer
        }
        WeaponIcon::Smg => {
            let rec = [(0.17, 0.30), (0.71, 0.30), (0.71, 0.49), (0.17, 0.49)];
            c.poly_fill(&rec, body, 0.94);
            c.rect_fill(0.71, 0.34, 0.94, 0.43, accent, 0.95); // suppressor/barrel
            c.line(0.05, 0.37, 0.17, 0.37, 0.06, body, 0.88); // folding stock
            c.line(0.05, 0.37, 0.05, 0.52, 0.06, body, 0.88);
            c.line(0.55, 0.49, 0.62, 0.82, 0.085, CORAL, 0.96); // long mag
            c.line(0.27, 0.49, 0.22, 0.76, 0.08, body, 0.96); // grip
        }
        WeaponIcon::Shotgun => {
            let stock = [(0.04, 0.56), (0.28, 0.41), (0.31, 0.51), (0.08, 0.68)];
            c.poly_fill(&stock, fill, 0.95);
            c.poly_stroke(&stock, true, 0.05, body, 0.96);
            c.rect_fill(0.27, 0.37, 0.94, 0.46, body, 0.96); // barrel
            c.rect_fill(0.49, 0.46, 0.76, 0.56, accent, 0.95); // pump forend
        }
        WeaponIcon::Rifle => {
            let stock = [(0.04, 0.41), (0.24, 0.37), (0.24, 0.54), (0.04, 0.61)];
            c.poly_fill(&stock, fill, 0.95);
            c.poly_stroke(&stock, true, 0.05, body, 0.96);
            c.rect_fill(0.24, 0.35, 0.68, 0.50, body, 0.95); // receiver
            c.rect_fill(0.34, 0.27, 0.54, 0.34, accent, 0.92); // holographic sight
            c.rect_fill(0.68, 0.38, 0.96, 0.45, accent, 0.96); // barrel + suppressor
            c.line(0.52, 0.50, 0.59, 0.81, 0.08, CORAL, 0.96); // curved mag
            c.line(0.31, 0.50, 0.26, 0.74, 0.07, body, 0.96); // grip
        }
        WeaponIcon::Sniper => {
            let stock = [(0.04, 0.56), (0.26, 0.42), (0.28, 0.53), (0.06, 0.68)];
            c.poly_fill(&stock, fill, 0.95);
            c.poly_stroke(&stock, true, 0.05, body, 0.96);
            c.rect_fill(0.25, 0.40, 0.62, 0.51, body, 0.95);
            c.rect_fill(0.62, 0.42, 0.97, 0.48, body, 0.96); // long barrel
            c.rect_fill(0.30, 0.22, 0.62, 0.31, accent, 0.96); // optic scope
            c.line(0.38, 0.31, 0.38, 0.40, 0.045, accent, 0.9);
            c.line(0.54, 0.31, 0.54, 0.40, 0.045, accent, 0.9);
            c.line(0.71, 0.50, 0.78, 0.78, 0.05, MAGENTA, 0.95); // bipod
        }
        WeaponIcon::Heavy => {
            c.rect_fill(0.08, 0.33, 0.82, 0.57, body, 0.94);
            c.poly_fill(&[(0.82, 0.30), (0.97, 0.45), (0.82, 0.60)], CORAL, 0.98); // warhead
            c.rect_fill(0.03, 0.29, 0.09, 0.61, accent, 0.95);
            c.line(0.40, 0.57, 0.36, 0.80, 0.08, body, 0.96);
            c.line(0.64, 0.57, 0.64, 0.78, 0.075, body, 0.96);
        }
        WeaponIcon::Melee => {
            let blade = [(0.38, 0.52), (0.88, 0.16), (0.79, 0.38), (0.46, 0.60)];
            c.poly_fill(&blade, body, 0.96);
            c.line(0.14, 0.79, 0.38, 0.54, 0.10, CORAL, 0.96); // handle
            c.line(0.33, 0.45, 0.49, 0.61, 0.065, accent, 0.98); // guard
        }
        WeaponIcon::Throwable => {
            c.wheel(0.49, 0.58, 0.24, body, fill);
            c.rect_fill(0.41, 0.24, 0.57, 0.35, accent, 0.96);
            c.line(0.57, 0.28, 0.72, 0.42, 0.06, CORAL, 0.96);
            c.line(0.32, 0.58, 0.66, 0.58, 0.045, accent, 0.9);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icon_atlas_unpacks_all_48_icons() {
        let atlas = embedded_atlas().expect("icons.bin should unpack cleanly");
        assert_eq!(atlas.count, 48);
        assert_eq!((atlas.w, atlas.h), (88, 48));
        assert_eq!(atlas.argb.len(), 48 * 88 * 48);
        for slot in 0..48 {
            let cell = &atlas.argb[slot * atlas.w * atlas.h..(slot + 1) * atlas.w * atlas.h];
            let opaque = cell.iter().filter(|&&c| (c >> 24) > 200).count();
            let transparent = cell.iter().filter(|&&c| (c >> 24) == 0).count();
            assert!(opaque > 80, "slot {slot} has too few opaque pixels ({opaque})");
            assert!(transparent > 100, "slot {slot} has too few transparent pixels ({transparent})");
        }
    }

    #[test]
    fn weapon_classification_and_slots_are_exact() {
        assert_eq!(classify_weapon("AdB M350 (Combat MG)"), WeaponIcon::Heavy);
        assert_eq!(weapon_atlas_slot(WeaponIcon::Heavy, "AdB M350 (Combat MG)"), 31);
        assert_eq!(classify_weapon("BZI Vatra (Heavy SMG)"), WeaponIcon::Smg);
        assert_eq!(classify_weapon("Flashlight (Melee)"), WeaponIcon::Melee);
        assert_eq!(weapon_atlas_slot(WeaponIcon::Melee, "Flashlight (Melee)"), 41);
        assert_eq!(classify_weapon("Flash Grenade"), WeaponIcon::Throwable);
        assert_eq!(weapon_atlas_slot(WeaponIcon::Throwable, "Flash Grenade"), 45);
        assert_eq!(classify_weapon("Baseball Bat"), WeaponIcon::Melee);
        assert_eq!(weapon_atlas_slot(WeaponIcon::Melee, "Baseball Bat"), 36);
        assert_eq!(classify_weapon("Coil Shocker (Stun Gun)"), WeaponIcon::Pistol);
        assert_eq!(weapon_atlas_slot(WeaponIcon::Pistol, "Coil Shocker (Stun Gun)"), 29);
        assert_eq!(classify_weapon("Arras Bullhead (Speargun Launcher)"), WeaponIcon::Heavy);
        assert_eq!(weapon_atlas_slot(WeaponIcon::Heavy, "Arras Bullhead (Speargun Launcher)"), 34);
    }
}
