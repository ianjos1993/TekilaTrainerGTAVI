// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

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
    Hunting,
    Sporting,
    Tools,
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

pub fn catalog_group(en: &str, pt: &str) -> WeaponIcon {
    if pt.ends_with("(Ferramenta)") {
        WeaponIcon::Tools
    } else if en.ends_with("(Hunting Rifle)") || en.ends_with("(Hunter Sniper)") {
        WeaponIcon::Hunting
    } else if en.ends_with("(Sporting Rifle)") {
        WeaponIcon::Sporting
    } else {
        classify_weapon(en)
    }
}

#[test]
fn catalog_groups_use_explicit_labels() {
    assert!(catalog_group("Example (Hunting Rifle)", "") == WeaponIcon::Hunting);
    assert!(catalog_group("Example (Sporting Rifle)", "") == WeaponIcon::Sporting);
    assert!(catalog_group("Example", "Exemplo (Ferramenta)") == WeaponIcon::Tools);
    assert!(catalog_group("Hunter", "") == classify_weapon("Hunter"));
}

pub fn weapon_cat_label(cat: WeaponIcon, pt: bool) -> &'static str {
    match (cat, pt) {
        (WeaponIcon::Hunting, true) => "Rifles de caça",
        (WeaponIcon::Hunting, false) => "Hunting rifles",
        (WeaponIcon::Sporting, true) => "Rifles esportivos",
        (WeaponIcon::Sporting, false) => "Sporting rifles",
        (WeaponIcon::Tools, true) => "Ferramentas",
        (WeaponIcon::Tools, false) => "Tools",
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

pub const ALL_WEAPON_CATS: [WeaponIcon; 12] = [
    WeaponIcon::Pistol,
    WeaponIcon::Revolver,
    WeaponIcon::Smg,
    WeaponIcon::Shotgun,
    WeaponIcon::Rifle,
    WeaponIcon::Hunting,
    WeaponIcon::Sporting,
    WeaponIcon::Sniper,
    WeaponIcon::Heavy,
    WeaponIcon::Melee,
    WeaponIcon::Throwable,
    WeaponIcon::Tools,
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
    decode_png(std::fs::File::open(path).ok()?)
}

fn decode_png(source: impl std::io::Read) -> Option<CachedIcon> {
    let mut decoder = png::Decoder::new(source);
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

/// Draws the cached icon for `cache_key` (loaded once by `load`, kept for later frames), centred in the
/// box with its proportions kept. Returns false when there is no picture.
#[allow(clippy::too_many_arguments)]
fn try_draw_cached(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    cache_key: &str,
    load: impl FnOnce() -> Option<CachedIcon>,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
) -> bool {
    let mut cache = CUSTOM_ICONS.lock().unwrap();
    let map = cache.get_or_insert_with(HashMap::new);
    let entry = map.entry(cache_key.to_string()).or_insert_with(load);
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
        let sy0 = y as usize * img.h / dh as usize;
        let sy1 = (((y + 1) as usize * img.h).div_ceil(dh as usize)).clamp(sy0 + 1, img.h);
        for x in 0..dw {
            let pxx = dx0 + x;
            if pxx < 0 || pxx >= bw {
                continue;
            }
            // Average the source block under this pixel (alpha-weighted) so shrunk pictures stay smooth.
            let sx0 = x as usize * img.w / dw as usize;
            let sx1 = (((x + 1) as usize * img.w).div_ceil(dw as usize)).clamp(sx0 + 1, img.w);
            let (mut sa, mut sr, mut sg, mut sb) = (0f32, 0f32, 0f32, 0f32);
            for yy in sy0..sy1 {
                for &c in &img.argb[yy * img.w + sx0..yy * img.w + sx1] {
                    let a = (c >> 24) as f32;
                    sa += a;
                    sr += a * ((c >> 16) & 0xff) as f32;
                    sg += a * ((c >> 8) & 0xff) as f32;
                    sb += a * (c & 0xff) as f32;
                }
            }
            if sa > 0.0 {
                let n = ((sy1 - sy0) * (sx1 - sx0)) as f32;
                let rgb = (((sr / sa) as u32) << 16) | (((sg / sa) as u32) << 8) | (sb / sa) as u32;
                blend_px(px, bw, bh, pxx, py, rgb, sa / n / 255.0);
            }
        }
    }
    true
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
    let load = || load_icon_candidates(&crate::log::beside("icons")?, kind_dir, candidates);
    try_draw_cached(px, bw, bh, clip_y0, clip_y1, cache_key, load, rx, ry, rw, rh)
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

}

// --- Per-vehicle thumbnails (`vehicle-thumbs.pack`, built by tools/vehicle-thumbs.py) ---

/// Thumbnail pack: the whole file plus `spawn code -> (offset, length)` of each PNG.
struct ThumbPack {
    bytes: Vec<u8>,
    index: HashMap<String, (usize, usize)>,
}

fn parse_thumb_pack(bytes: Vec<u8>) -> Option<ThumbPack> {
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if bytes.get(0..4)? != b"TKV1" {
        return None;
    }
    let count = u32_at(4)?;
    let (mut at, mut index) = (8, HashMap::new());
    for _ in 0..count {
        let n = *bytes.get(at)? as usize;
        let name = std::str::from_utf8(bytes.get(at + 1..at + 1 + n)?).ok()?.to_string();
        let (off, len) = (u32_at(at + 1 + n)?, u32_at(at + 5 + n)?);
        bytes.get(off..off.checked_add(len)?)?;
        index.insert(name, (off, len));
        at += 9 + n;
    }
    Some(ThumbPack { bytes, index })
}

fn thumb_pack() -> Option<&'static ThumbPack> {
    static PACK: OnceLock<Option<ThumbPack>> = OnceLock::new();
    PACK.get_or_init(|| {
        let pack = crate::props::data_bytes("vehicle-thumbs.pack").and_then(parse_thumb_pack);
        crate::log!("thumbs: {} vehicle pictures", pack.as_ref().map_or(0, |p| p.index.len()));
        pack
    })
    .as_ref()
}

fn vehicle_thumb(code: &str) -> Option<CachedIcon> {
    let pack = thumb_pack()?;
    let Some(&(off, len)) = pack.index.get(code) else {
        crate::log!("thumbs: picture not found for {code}");
        return None;
    };
    decode_png(&pack.bytes[off..off + len])
}

/// Drops every decoded picture (the trainer is unloading).
pub fn release_cache() {
    *CUSTOM_ICONS.lock().unwrap() = None;
}

/// Draws the vehicle's own picture, found by its spawn code. A vehicle without one gets a neutral
/// "no image" mark: never a picture of another vehicle.
#[allow(clippy::too_many_arguments)]
pub fn draw_vehicle_icon(px: &mut [u32], bw: i32, bh: i32, clip_y0: i32, clip_y1: i32, model: &str, rx: i32, ry: i32, rw: i32, rh: i32) {
    let code = model.trim().to_ascii_lowercase();
    if try_draw_cached(px, bw, bh, clip_y0, clip_y1, &format!("v/{code}"), || vehicle_thumb(&code), rx, ry, rw, rh) {
        return;
    }
    let mut c = Canvas { px, bw, bh, clip_y0, clip_y1, ox: rx as f32 + rw as f32 * 0.08, oy: ry as f32 + rh as f32 * 0.10, sx: rw as f32 * 0.84, sy: rh as f32 * 0.80 };
    let dim = 0x0056_5180;
    c.poly_stroke(&[(0.22, 0.2), (0.78, 0.2), (0.78, 0.8), (0.22, 0.8)], true, 0.05, dim, 0.7);
    c.poly_stroke(&[(0.22, 0.72), (0.42, 0.46), (0.56, 0.62), (0.66, 0.5), (0.78, 0.72)], false, 0.05, dim, 0.7);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_weapon_icon(
    px: &mut [u32],
    bw: i32,
    bh: i32,
    clip_y0: i32,
    clip_y1: i32,
    hash: u32,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
) -> bool {
    let key = format!("0x{hash:08x}");
    try_draw_custom(px,bw,bh,clip_y0,clip_y1,"weapons",&format!("w/{key}"),
        &[key],rx,ry,rw,rh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_classification() {
        assert_eq!(classify_weapon("AdB M350 (Combat MG)"), WeaponIcon::Heavy);
        assert_eq!(classify_weapon("BZI Vatra (Heavy SMG)"), WeaponIcon::Smg);
        assert_eq!(classify_weapon("Flashlight (Melee)"), WeaponIcon::Melee);
        assert_eq!(classify_weapon("Flash Grenade"), WeaponIcon::Throwable);
        assert_eq!(classify_weapon("Baseball Bat"), WeaponIcon::Melee);
        assert_eq!(classify_weapon("Coil Shocker (Stun Gun)"), WeaponIcon::Pistol);
        assert_eq!(classify_weapon("Arras Bullhead (Speargun Launcher)"), WeaponIcon::Heavy);
    }

    #[test]
    fn thumb_pack_parses_and_rejects_damaged_data() {
        let png: &[u8] = &[1, 2, 3];
        let mut pack = b"TKV1".to_vec();
        pack.extend(1u32.to_le_bytes());
        pack.extend([5u8]);
        pack.extend(b"adder");
        let off = (pack.len() + 8) as u32;
        pack.extend(off.to_le_bytes());
        pack.extend((png.len() as u32).to_le_bytes());
        pack.extend(png);
        let parsed = parse_thumb_pack(pack.clone()).expect("valid pack");
        assert_eq!(parsed.index.get("adder"), Some(&(off as usize, 3)));
        assert!(parse_thumb_pack(pack[..pack.len() - 1].to_vec()).is_none(), "entry past the end");
        assert!(parse_thumb_pack(b"XXXX".to_vec()).is_none());
        assert!(decode_png(&png[..]).is_none(), "not a PNG");
    }

    /// Checks the real pack when one sits in the data folder (skipped otherwise).
    #[test]
    fn real_thumb_pack_decodes_every_entry() {
        let Some(path) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("Tekila Trainer").join("vehicle-thumbs.pack")) else { return };
        let Ok(bytes) = std::fs::read(path) else { return };
        let pack = parse_thumb_pack(bytes).expect("pack parses");
        assert!(!pack.index.is_empty());
        for (code, &(off, len)) in &pack.index {
            let img = decode_png(&pack.bytes[off..off + len]).unwrap_or_else(|| panic!("{code} does not decode"));
            assert!(img.w <= 192 && img.h <= 96 && img.argb.iter().any(|&c| c >> 24 > 0), "{code}");
        }
    }
}
