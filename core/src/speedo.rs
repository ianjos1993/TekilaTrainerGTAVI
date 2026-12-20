// Tekila Trainer — Vehicle Dashboard HUD Variants (GPL-3.0-or-later).
// Based on worldsmith by worldsmithh; see LICENSE and NOTICE.md.

//! Fourteen additional vehicle cluster HUD styles (plus Classic = 0):
//! 0 = Tekila Classic (rendered by `menu::render_gauge_classic`)
//! 1 = Vice City (Neon Glass)
//! 2 = OEM Digital (Clean)
//! 3 = Rally (Telemetry)
//! 4 = Digital Retro 1980s
//! 5 = Grand Touring Luxury
//! 6 = Tactical / Stealth
//! 7..=14 = eight additional minimal, digital and motorsport styles
//! 30..=33 = racing-game styles (arcade street, circuit sim, drift boost, night run neon)

use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;

use crate::toggles::{ClusterState, GEAR_NEUTRAL, GEAR_PARK, GEAR_REVERSE};

pub const STYLE_COUNT: usize = 34;
pub const POS_COUNT: usize = 8;

/// Currently selected speedometer style (`0..STYLE_COUNT`).
/// Defaults to `0` (Tekila Classic) or restored from `settings.txt`.
pub static STYLE: AtomicUsize = AtomicUsize::new(0);

/// Currently selected speedometer screen position (`0..POS_COUNT`).
/// 0 = Bottom right (default), 1 = Bottom center, 2 = Right of minimap, 3 = Above minimap,
/// 4 = Right (above SMS/alerts), 5 = Top right, 6 = Top center, 7 = Top left.
pub static POS: AtomicUsize = AtomicUsize::new(0);

pub fn style_idx() -> usize {
    STYLE.load(Ordering::Relaxed) % STYLE_COUNT
}

pub fn pos_idx() -> usize {
    POS.load(Ordering::Relaxed) % POS_COUNT
}

pub fn pos_label(idx: usize) -> String {
    let lang = crate::lang::code();
    let names: [&str; POS_COUNT] = if lang.starts_with("pt") {
        [
            "Canto inferior direito",
            "Centro inferior",
            "Ao lado do minimapa",
            "Acima do minimapa",
            "Direita (acima das msgs)",
            "Canto superior direito",
            "Centro superior",
            "Canto superior esquerdo",
        ]
    } else if lang == "ru" {
        [
            "Снизу справа",
            "Снизу по центру",
            "Рядом с мини-картой",
            "Над мини-картой",
            "Справа (выше уведомлений)",
            "Сверху справа",
            "Сверху по центру",
            "Сверху слева",
        ]
    } else if lang == "tr" {
        [
            "Sağ alt",
            "Alt orta",
            "Mini harita yanı",
            "Mini harita üstü",
            "Sağ (bildirim üstü)",
            "Sağ üst",
            "Üst orta",
            "Sol üst",
        ]
    } else if lang == "zh-CN" {
        [
            "右下角",
            "底部居中",
            "小地图右侧",
            "小地图上方",
            "右侧（消息上方）",
            "右上角",
            "顶部居中",
            "左上角",
        ]
    } else {
        [
            "Bottom right",
            "Bottom center",
            "Right of minimap",
            "Above minimap",
            "Right (above alerts)",
            "Top right",
            "Top center",
            "Top left",
        ]
    };
    names[idx % POS_COUNT].to_string()
}

pub fn step_pos(forward: bool) -> String {
    let cur = pos_idx();
    let next = if forward {
        (cur + 1) % POS_COUNT
    } else {
        (cur + POS_COUNT - 1) % POS_COUNT
    };
    POS.store(next, Ordering::Relaxed);
    crate::settings::save();
    let pt = crate::lang::code().starts_with("pt");
    let hdr = if pt { "Posição do velocímetro" } else { "Speedometer position" };
    format!("{hdr}: {}", pos_label(next))
}

/// Computes the screen `(x, y)` origin for the speedometer gauge, clamped strictly inside the game
/// client rectangle across 16:9, 16:10, 21:9 ultrawide and 32:9 monitors.
pub fn gauge_origin(
    pos: usize,
    origin_x: i32,
    origin_y: i32,
    client_w: i32,
    client_h: i32,
    w: i32,
    h: i32,
) -> (i32, i32) {
    let k = (client_h as f32 / 1080.0).clamp(0.5, 3.0);
    let edge = (14.0 * k).round() as i32;
    let bot_m = (8.0 * k).round() as i32;
    let max_x = origin_x + (client_w - w).max(0);
    let max_y = origin_y + (client_h - h).max(0);
    let cx = origin_x + (client_w - w) / 2;
    // GTA VI minimap occupies ~0.31*client_h wide on the bottom-left and ~0.20*client_h tall.
    // Bottom-right SMS / bank / mission / vehicle popups rise up to ~0.25*client_h from bottom.
    let beside_map_x = origin_x + (client_h as f32 * 0.325).round() as i32;
    let above_map_y = origin_y + client_h - h - (client_h as f32 * 0.215).round() as i32;
    let above_sms_y = origin_y + client_h - h - (client_h as f32 * 0.26).round() as i32;

    let (x, y) = match pos % POS_COUNT {
        0 => (origin_x + client_w - w - edge, origin_y + client_h - h - bot_m), // Bottom right
        1 => (cx, origin_y + client_h - h - bot_m),                             // Bottom center
        2 => (beside_map_x, origin_y + client_h - h - bot_m),                   // Right of minimap
        3 => (origin_x + edge, above_map_y),                                    // Above minimap
        4 => (origin_x + client_w - w - edge, above_sms_y),                     // Right (above alerts)
        5 => (origin_x + client_w - w - edge, origin_y + edge),                 // Top right
        6 => (cx, origin_y + edge),                                             // Top center
        _ => (origin_x + edge, origin_y + edge),                                // Top left
    };
    (x.clamp(origin_x, max_x), y.clamp(origin_y, max_y))
}

/// Normalized `(x, y)` dot position in `0.0..=1.0` for the mini-screen indicator in the Modern UI.
pub fn pos_preview_norm(pos: usize) -> (f32, f32) {
    match pos % POS_COUNT {
        0 => (0.86, 0.82), // Bottom right
        1 => (0.50, 0.82), // Bottom center
        2 => (0.33, 0.82), // Right of minimap
        3 => (0.14, 0.56), // Above minimap
        4 => (0.86, 0.52), // Right (above alerts)
        5 => (0.86, 0.18), // Top right
        6 => (0.50, 0.18), // Top center
        _ => (0.14, 0.18), // Top left
    }
}

pub fn style_name(idx: usize, pt: bool) -> &'static str {
    match idx % STYLE_COUNT {
        0 => if pt { "Tekila Clássico" } else { "Tekila Classic" },
        1 => "Vice City (Neon Glass)",
        2 => "OEM Digital (Clean)",
        3 => if pt { "Rally (Telemetria)" } else { "Rally (Telemetry)" },
        4 => if pt { "Digital Retrô 1980s" } else { "Digital Retro 1980s" },
        5 => if pt { "Grand Touring Luxo" } else { "Grand Touring Luxury" },
        6 => if pt { "Tático / Furtivo" } else { "Tactical / Stealth" },
        7 => if pt { "Duplo Minimalista" } else { "Minimal Dual" },
        8 => if pt { "Digital Horizontal" } else { "Horizontal Digital" },
        9 => if pt { "Telemetria Compacta" } else { "Compact Telemetry" },
        10 => if pt { "Clássico Luxo" } else { "Luxury Classic" },
        11 => if pt { "Cápsula Minimalista" } else { "Minimal Capsule" },
        12 => if pt { "Velocidade Flutuante" } else { "Floating Speed" },
        13 => if pt { "Painel Minimalista" } else { "Minimal Panel" },
        14 => if pt { "Anel Minimalista" } else { "Minimal Ring" },
        15 => if pt { "Vice Neon Arco" } else { "Vice Neon Arc" },
        16 => "Leonida Sport TFT",
        17 => if pt { "RP Compacto" } else { "RP Compact" },
        18 => "Rockstar Vanilla+",
        19 => "Leonida Sunset Pill",
        20 => "Ocean Drive Art Deco",
        21 => "Zero-Clutter Contextual",
        22 => if pt { "Vice Neon (Asas)" } else { "Vice Neon (Winged)" },
        23 => if pt { "Stealth / Invisível" } else { "Stealth / Invisible" },
        24 => if pt { "Leonida Cockpit Digital" } else { "Leonida Digital Cockpit" },
        25 => if pt { "HUD Discreto / Compacto" } else { "Discreet / Compact HUD" },
        26 => "Vice Sunset / Neon Wave",
        27 => if pt { "AR Glass / Ultra-Invisível" } else { "AR Glass / Ultra-Invisible" },
        28 => "Leonida Street Tuner",
        29 => "Slimline Edge Bar",
        30 => if pt { "Arcade de Rua" } else { "Arcade Street" },
        31 => if pt { "Simulador de Circuito" } else { "Circuit Sim" },
        32 => if pt { "Drift Nitro" } else { "Drift Boost" },
        _ => if pt { "Corrida Noturna Neon" } else { "Night Run Neon" },
    }
}

pub fn style_label(idx: usize) -> String {
    let lang = crate::lang::code();
    let names: [&str; STYLE_COUNT] = if lang.starts_with("pt") {
        [
            "Tekila Clássico",
            "Vice City (Vidro Neon)",
            "OEM Digital (Limpo)",
            "Rally (Telemetria)",
            "Digital Retrô 1980s",
            "Grand Touring Luxo",
            "Tático / Furtivo",
            "Duplo Minimalista",
            "Digital Horizontal",
            "Telemetria Compacta",
            "Clássico Luxo",
            "Cápsula Minimalista",
            "Velocidade Flutuante",
            "Painel Minimalista",
            "Anel Minimalista",
            "Vice Neon Arco",
            "Leonida Sport TFT",
            "RP Compacto",
            "Rockstar Vanilla+",
            "Leonida Sunset Pill",
            "Ocean Drive Art Deco",
            "Zero-Clutter Contextual",
            "Vice Neon (Asas)",
            "Stealth / Invisível",
            "Leonida Cockpit Digital",
            "HUD Discreto / Compacto",
            "Vice Sunset / Neon Wave",
            "AR Glass / Ultra-Invisível",
            "Leonida Street Tuner",
            "Slimline Edge Bar",
            "Arcade de Rua",
            "Simulador de Circuito",
            "Drift Nitro",
            "Corrida Noturna Neon",
        ]
    } else if lang == "ru" {
        [
            "Tekila Classic",
            "Vice City (неоновое стекло)",
            "OEM Digital (чистый)",
            "Rally (телеметрия)",
            "Цифровой ретро 1980-х",
            "Grand Touring люкс",
            "Тактический / скрытный",
            "Minimal Dual",
            "Horizontal Digital",
            "Compact Telemetry",
            "Luxury Classic",
            "Minimal Capsule",
            "Floating Speed",
            "Minimal Panel",
            "Minimal Ring",
            "Vice Neon Arc",
            "Leonida Sport TFT",
            "RP Compact",
            "Rockstar Vanilla+",
            "Leonida Sunset Pill",
            "Ocean Drive Art Deco",
            "Zero-Clutter Contextual",
            "Vice Neon (крылья)",
            "Stealth / Невидимый",
            "Leonida Digital Cockpit",
            "Компактный HUD",
            "Vice Sunset / Neon Wave",
            "AR Glass / Ультра-прозрачный",
            "Leonida Street Tuner",
            "Slimline Edge Bar",
            "Аркадный стритрейсинг",
            "Симулятор трассы",
            "Дрифт с нитро",
            "Ночной заезд неон",
        ]
    } else if lang == "tr" {
        [
            "Tekila Classic",
            "Vice City (Neon Cam)",
            "OEM Digital (Sade)",
            "Rally (Telemetri)",
            "Dijital Retro 1980'ler",
            "Grand Touring Lüks",
            "Taktik / Gizlilik",
            "Minimal Dual",
            "Horizontal Digital",
            "Compact Telemetry",
            "Luxury Classic",
            "Minimal Capsule",
            "Floating Speed",
            "Minimal Panel",
            "Minimal Ring",
            "Vice Neon Arc",
            "Leonida Sport TFT",
            "RP Compact",
            "Rockstar Vanilla+",
            "Leonida Sunset Pill",
            "Ocean Drive Art Deco",
            "Zero-Clutter Contextual",
            "Vice Neon (Kanatlı)",
            "Stealth / Görünmez",
            "Leonida Dijital Kokpit",
            "Kompakt / Sade HUD",
            "Vice Sunset / Neon Wave",
            "AR Glass / Ultra Şeffaf",
            "Leonida Street Tuner",
            "Slimline Edge Bar",
            "Arcade Sokak Yarışı",
            "Pist Simülasyonu",
            "Drift Nitro",
            "Gece Yarışı Neon",
        ]
    } else if lang == "zh-CN" {
        [
            "Tekila 经典",
            "Vice City（霓虹玻璃）",
            "OEM 数字（简洁）",
            "Rally（遥测）",
            "1980 年代复古数字",
            "Grand Touring 豪华",
            "战术 / 潜行",
            "极简双表",
            "横向数字",
            "紧凑遥测",
            "豪华经典",
            "极简胶囊",
            "悬浮速度",
            "极简面板",
            "极简圆环",
            "Vice 霓虹弧",
            "Leonida 运动 TFT",
            "RP 紧凑面板",
            "Rockstar 原生极简",
            "Leonida 日落胶囊",
            "Ocean Drive 装饰艺术",
            "零干扰情景 HUD",
            "Vice 霓虹飞翼",
            "隐形极简 Stealth",
            "Leonida 数字座舱",
            "隐蔽紧凑 HUD",
            "Vice 日落霓虹波",
            "AR 玻璃超透明",
            "Leonida 街头改装",
            "超薄底部边缘条",
            "街机街头竞速",
            "赛道模拟仪表",
            "漂移氮气",
            "夜跑霓虹",
        ]
    } else {
        [
            "Tekila Classic",
            "Vice City (Neon Glass)",
            "OEM Digital (Clean)",
            "Rally (Telemetry)",
            "Digital Retro 1980s",
            "Grand Touring Luxury",
            "Tactical / Stealth",
            "Minimal Dual",
            "Horizontal Digital",
            "Compact Telemetry",
            "Luxury Classic",
            "Minimal Capsule",
            "Floating Speed",
            "Minimal Panel",
            "Minimal Ring",
            "Vice Neon Arc",
            "Leonida Sport TFT",
            "RP Compact",
            "Rockstar Vanilla+",
            "Leonida Sunset Pill",
            "Ocean Drive Art Deco",
            "Zero-Clutter Contextual",
            "Vice Neon (Winged)",
            "Stealth / Invisible",
            "Leonida Digital Cockpit",
            "Discreet / Compact HUD",
            "Vice Sunset / Neon Wave",
            "AR Glass / Ultra-Invisible",
            "Leonida Street Tuner",
            "Slimline Edge Bar",
            "Arcade Street",
            "Circuit Sim",
            "Drift Boost",
            "Night Run Neon",
        ]
    };
    names[idx % STYLE_COUNT].to_string()
}

pub fn style_short_name(idx: usize, pt: bool) -> &'static str {
    match idx % STYLE_COUNT {
        0 => if pt { "Clássico" } else { "Classic" },
        1 => "Vice City",
        2 => "OEM Clean",
        3 => "Rally",
        4 => if pt { "Retrô 80s" } else { "Retro 80s" },
        5 => if pt { "GT Luxo" } else { "GT Luxury" },
        6 => if pt { "Tático" } else { "Tactical" },
        7 => "Minimal Dual",
        8 => "Digital Horiz.",
        9 => if pt { "Telemetria" } else { "Telemetry" },
        10 => if pt { "Clássico Luxo" } else { "Luxury Classic" },
        11 => if pt { "Cápsula" } else { "Capsule" },
        12 => if pt { "Flutuante" } else { "Floating" },
        13 => if pt { "Painel Mín." } else { "Minimal Panel" },
        14 => if pt { "Anel Mín." } else { "Minimal Ring" },
        15 => "Vice Arco",
        16 => "Leonida TFT",
        17 => "RP Compact",
        18 => "Vanilla+",
        19 => "Sunset Pill",
        20 => "Art Deco",
        21 => "Contextual",
        22 => "Vice Neon",
        23 => if pt { "Invisível" } else { "Stealth" },
        24 => "Cockpit",
        25 => if pt { "Discreto" } else { "Discreet" },
        26 => "Vice Sunset",
        27 => "AR Glass",
        28 => "Street Tuner",
        29 => "Slimline Bar",
        30 => "Arcade",
        31 => if pt { "Circuito" } else { "Circuit Sim" },
        32 => "Drift",
        _ => if pt { "Noturna" } else { "Night Run" },
    }
}

pub fn step_style(forward: bool) -> String {
    let cur = style_idx();
    let next = if forward {
        (cur + 1) % STYLE_COUNT
    } else {
        (cur + STYLE_COUNT - 1) % STYLE_COUNT
    };
    STYLE.store(next, Ordering::Relaxed);
    crate::settings::save();
    let pt = crate::lang::code().starts_with("pt");
    let hdr = if pt { "Estilo do painel" } else { "Dashboard style" };
    format!("{hdr}: {}", style_label(next))
}

pub struct SpeedoInput<'a> {
    pub client_h: i32,
    pub speed_display: f32,
    pub speed_kmh: f32,
    pub top_kmh: f32,
    pub shown_kmh: f32,
    pub unit: &'a str,
    pub unit_ratio: f32,
    pub rpm_val: f32,
    pub rpm_shown: f32,
    pub rpm_top: f32,
    pub rpm_top_k: i32,
    pub redline_frac: f32,
    pub near_redline: bool,
    pub fuel_shown: Option<f32>,
    pub cl: ClusterState,
    pub radio: crate::media::RadioHudInfo,
    pub blink: bool,
    pub pt: bool,
}

impl SpeedoInput<'_> {
    fn gear_str(&self) -> String {
        match self.cl.gear {
            GEAR_PARK => "P".into(),
            GEAR_REVERSE => "R".into(),
            GEAR_NEUTRAL => "N".into(),
            g @ 1..=12 => g.to_string(),
            _ => "-".into(),
        }
    }

    fn rpm_k_str(&self, pt: bool) -> String {
        if self.cl.rpm.is_some() {
            let k = self.rpm_val / 1000.0;
            if pt {
                format!("{k:.1}").replace('.', ",")
            } else {
                format!("{k:.1}")
            }
        } else {
            "--".into()
        }
    }

    fn rpm_dot_str(&self) -> String {
        if self.cl.rpm.is_some() {
            let v = (self.rpm_val / 10.0).round() as u32 * 10;
            format!("{}.{:03}", v / 1000, v % 1000)
        } else {
            "0.000".into()
        }
    }

    fn fuel_pct_str(&self) -> String {
        match self.fuel_shown {
            Some(f) if self.cl.infinite_fuel => format!("∞{}%", (f * 100.0).round() as u32),
            Some(f) => format!("{}%", (f * 100.0).round() as u32),
            None => "N/A".into(),
        }
    }

    fn eng_pct(&self) -> u32 {
        (self.cl.engine_health * 100.0).clamp(0.0, 100.0).round() as u32
    }

    fn eng_pct_str(&self) -> String {
        if self.cl.engine_on {
            format!("{}%", self.eng_pct())
        } else {
            "OFF".into()
        }
    }

    fn nitro_frac(&self) -> f32 {
        if self.cl.nitrous {
            1.0
        } else {
            self.cl.nitrous_level.unwrap_or(0.0).clamp(0.0, 1.0)
        }
    }

    fn has_nitro(&self) -> bool {
        self.cl.nitrous || self.cl.nitrous_level.is_some()
    }

    fn nitro_pct_str(&self) -> String {
        if self.cl.nitrous {
            "∞100%".into()
        } else if let Some(f) = self.cl.nitrous_level {
            format!("{}%", (f * 100.0).clamp(0.0, 100.0).round() as u32)
        } else {
            "--".into()
        }
    }

    fn nitro_short_str(&self) -> String {
        if self.cl.nitrous {
            "∞".into()
        } else if let Some(f) = self.cl.nitrous_level {
            format!("{}%", (f * 100.0).clamp(0.0, 100.0).round() as u32)
        } else {
            "--".into()
        }
    }
}

/// Dispatches styles 1..=14. Returns `None` for style 0 (handled by Classic renderer).
pub fn render_variant(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    render_style(style_idx(), inp)
}

/// Renders a specific style without changing the saved selection.
pub fn render_style(idx: usize, inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let frame = match idx % STYLE_COUNT {
        1 => render_vice_city(inp),
        2 => render_oem_digital(inp),
        3 => render_rally(inp),
        4 => render_retro_80s(inp),
        5 => render_grand_touring(inp),
        6 => render_tactical(inp),
        7 => render_minimal_dual(inp),
        8 => render_horizontal_digital(inp),
        9 => render_compact_telemetry(inp),
        10 => render_luxury_classic(inp),
        11 => render_minimal_capsule(inp),
        12 => render_floating_speed(inp),
        13 => render_minimal_panel(inp),
        14 => render_minimal_ring(inp),
        15 => render_vice_neon_arc(inp),
        16 => render_leonida_sport_tft(inp),
        17 => render_rp_compact(inp),
        18 => render_rockstar_vanilla(inp),
        19 => render_leonida_sunset_pill(inp),
        20 => render_ocean_drive_deco(inp),
        21 => render_zero_clutter_ctx(inp),
        22 => render_concept_vice_neon(inp),
        23 => render_concept_stealth(inp),
        24 => render_concept_digital_cockpit(inp),
        25 => render_concept_discreet_compact(inp),
        26 => render_concept_vice_sunset(inp),
        27 => render_concept_ar_glass(inp),
        28 => render_concept_street_tuner(inp),
        29 => render_concept_slimline_bar(inp),
        30 => render_racing_arcade_street(inp),
        31 => render_racing_circuit_sim(inp),
        32 => render_racing_drift_boost(inp),
        33 => render_racing_night_run(inp),
        _ => None,
    }?;
    let frame = if (7..=14).contains(&(idx % STYLE_COUNT)) {
        append_status_strip(frame, inp, idx % STYLE_COUNT)?
    } else {
        frame
    };
    append_radio_bar(frame, inp, idx % STYLE_COUNT)
}

fn format_mm_ss(ms: i32) -> String {
    let total_s = (ms.max(0) / 1000) as u32;
    format!("{}:{:02}", total_s / 60, total_s % 60)
}

// Measure with the same font as Canvas. Cache the last layout across HUD frames.
fn radio_rows(title: &str, artist: &str, width: i32, size: i32) -> Vec<String> {
    type Layout = (String, String, i32, i32, Vec<String>);
    static CACHE: std::sync::Mutex<Option<Layout>> = std::sync::Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t,a,w,h,rows)) = cache.as_ref()
        && t == title && a == artist && *w == width && *h == size {
        return rows.clone();
    }
    let mut rows = Vec::new();
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let font = CreateFontW(-size,0,0,0,700,0,0,0,0,0,0,ANTIALIASED_QUALITY as u32,0,wide("Segoe UI").as_ptr());
        let old = SelectObject(dc,font);
        let fits = |text: &str| {
            let buf = wide(text);
            let mut rc: RECT = std::mem::zeroed();
            let height = DrawTextW(dc,buf.as_ptr(),(buf.len()-1) as i32,&mut rc,DT_CALCRECT|DT_SINGLELINE|DT_NOPREFIX);
            if height == 0 { text.chars().count() as i32 * size <= width }
            else { rc.right + 3 <= width }
        };
        let parts: Vec<_> = [title.trim(),artist.trim()].into_iter().filter(|v| !v.is_empty()).collect();
        let joined = parts.join("  —  ");
        if fits(&joined) {
            rows.push(joined);
        } else {
            for part in parts {
                let mut rest = part;
                while !rest.is_empty() && !fits(rest) {
                    let mut end = 0;
                    for (i,c) in rest.char_indices() {
                        let next = i+c.len_utf8();
                        if end > 0 && !fits(&rest[..next]) { break; }
                        end = next;
                    }
                    let cut = rest[..end].rfind(' ').filter(|&i| i>0).unwrap_or(end);
                    rows.push(rest[..cut].trim_end().to_owned());
                    rest = rest[cut..].trim_start();
                }
                if !rest.is_empty() { rows.push(rest.to_owned()); }
            }
        }
        SelectObject(dc,old);
        DeleteObject(font);
        DeleteDC(dc);
    }
    *cache = Some((title.into(),artist.into(),width,size,rows.clone()));
    rows
}

#[test]
fn radio_long_artist_survives() {
    let t = "Against All Odds (Take A Look At Me Now)";
    let rows = radio_rows(t, "PHIL COLLINS", 360, 13);
    assert_eq!(rows.last().unwrap(),"PHIL COLLINS");
    assert_eq!(rows.join(" "),format!("{t} PHIL COLLINS"));
    assert_eq!(radio_rows("A Milli","LIL WAYNE",360,13).len(),1);
}

/// Appends a compact, theme-matched native radio bar below compatible vehicle HUDs.
/// - Hidden / NoRadio: returns the base HUD untouched (zero wasted height).
/// - Off / Retuning / Station-only: single tight pill with zero empty track gaps.
/// - Track / artist / progress available: expands cleanly to show real metadata + progress bar.
fn append_radio_bar(
    (w, h, base): (i32, i32, Vec<u32>),
    inp: &SpeedoInput<'_>,
    style: usize,
) -> Option<(i32, i32, Vec<u32>)> {
    use crate::media::RadioHudStatus;
    let r = &inp.radio;
    if matches!(r.status, RadioHudStatus::Hidden | RadioHudStatus::NoRadio) {
        return Some((w, h, base));
    }

    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;

    let has_title = r.title.as_deref().is_some_and(|t| !t.trim().is_empty());
    let has_artist = r.artist.as_deref().is_some_and(|a| !a.trim().is_empty());
    let has_track = r.status == RadioHudStatus::Playing && (has_title || has_artist);
    let has_progress = has_track
        && r.playtime_ms.is_some_and(|p| p >= 0)
        && r.duration_ms.is_some_and(|d| d > 0);

    let rows = if has_track {
        radio_rows(r.title.as_deref().unwrap_or(""), r.artist.as_deref().unwrap_or(""),
                   w - s(45.0).ceil() as i32, s(10.0).round().max(8.0) as i32)
    } else { Vec::new() };
    let line_step = s(16.0).max(12.0);
    let pill_h = if has_progress {
        s(52.0)
    } else if has_track {
        s(44.0)
    } else {
        s(26.0)
    } + line_step * rows.len().saturating_sub(1) as f32;
    let gap = s(5.0);
    let rh = (pill_h + gap).round().max(1.0) as i32;

    // Match each HUD family's palette and translucency.
    let (bg, bg_alpha, b0, b1, accent, txt_hi, txt_dim) = match style {
        1 | 15 | 19 | 22 | 26 => (0x0c071cu32, 0.86f32, 0xff2ea6u32, 0x00e5ffu32, 0x00e5ffu32, 0xf6f8ffu32, 0x9aa9c6u32),
        11 | 12 | 13 | 14 | 21 | 23 | 27 => (0x090c14, 0.56, 0x4b5c78, 0x73c9e8, 0x67e8f9, 0xeef5ff, 0x8ea0b8),
        4 | 5 | 7 | 10 | 20 => (0x12100d, 0.88, 0xc7a86a, 0xf1dfb3, 0xe6c880, 0xf6ecd6, 0xa89b7c),
        _ => (0x0b0f1a, 0.86, 0x2f4364, 0x00d8ff, 0x00d8ff, 0xf2f6ff, 0x8fa3bd),
    };

    let station_txt = match r.status {
        RadioHudStatus::Off => if inp.pt { "RÁDIO DESLIGADA".into() } else { "RADIO OFF".into() },
        RadioHudStatus::Retuning => match &r.station {
            Some(st) if !st.is_empty() => format!("{} · {}", if inp.pt { "SINTONIZANDO" } else { "TUNING" }, st),
            _ => if inp.pt { "SINTONIZANDO...".into() } else { "TUNING...".into() },
        },
        RadioHudStatus::Playing => match (&r.station, r.station_index) {
            (Some(st), _) if !st.is_empty() => st.clone(),
            (_, Some(idx)) => if inp.pt { format!("RÁDIO #{idx}") } else { format!("RADIO #{idx}") },
            _ => if inp.pt { "RÁDIO".into() } else { "RADIO".into() },
        },
        _ => String::new(),
    };

    let mut bar = Canvas::new(w, rh);
    let available = (w as f32 - s(12.0)).max(1.0);
    let width = if has_track { available } else {
        s(48.0 + 8.0 * station_txt.chars().count() as f32).max(s(126.0)).min(available)
    };
    let pad_x = (w as f32 - width) * 0.5;
    let x0 = pad_x;
    let x1 = (w as f32 - pad_x).max(x0 + s(40.0));
    let y0 = s(1.0);
    let y1 = pill_h - s(1.0);
    let rad = if has_track { s(9.0) } else { (y1 - y0) * 0.48 };
    let is_off = r.status == RadioHudStatus::Off;
    let is_retuning = r.status == RadioHudStatus::Retuning;

    let fill_a = if is_off { bg_alpha * 0.72 } else { bg_alpha };
    let border_a = if is_off { 0.35 } else { 0.82 };
    bar.fill_rrect(x0, y0, x1, y1, rad, bg, fill_a);
    bar.stroke_rrect(
        x0,
        y0,
        x1,
        y1,
        rad,
        s(1.1),
        |x, _| lerp_col(b0, b1, ((x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0)),
        border_a,
    );

    let dot_x = x0 + s(13.0);
    let line1_cy = if has_track { y0 + s(13.0) } else { (y0 + y1) * 0.5 };
    let dot_col = if is_off {
        0x5a657a
    } else if is_retuning {
        0xffb020
    } else {
        accent
    };
    if !is_off {
        bar.glow(dot_x, line1_cy, s(7.0), dot_col, 0.28);
    }
    bar.circle(dot_x, line1_cy, s(3.2), dot_col, if is_off { 0.65 } else { 0.95 });

    let tx_l = x0 + s(23.0);
    let tx_r = x1 - s(10.0);

    if !has_track {
        // Single-line compact pill: station only (no empty track/progress slots).
        let label_col = if is_off { txt_dim } else if is_retuning { 0xffd166 } else { txt_hi };
        bar.text(
            &station_txt,
            tx_l,
            y0 + s(2.0),
            tx_r,
            y1 - s(2.0),
            label_col,
            s(10.0),
            if is_off { 600 } else { 700 },
            false,
            DT_LEFT,
        );
    } else {
        // Expanded media layout prepared for verified title, artist, and duration/progress.
        let mut right_limit = tx_r;
        if has_progress
            && let (Some(p), Some(d)) = (r.playtime_ms, r.duration_ms)
        {
            let time_str = format!("{} / {}", format_mm_ss(p), format_mm_ss(d));
            bar.text(&time_str, tx_r - s(76.0), y0 + s(3.0), tx_r, y0 + s(21.0), txt_dim, s(8.5), 600, false, DT_RIGHT);
            right_limit = tx_r - s(80.0);
        }
        bar.text(&station_txt, tx_l, y0 + s(3.0), right_limit, y0 + s(20.0), accent, s(8.5), 700, false, DT_LEFT);

        for (i, line) in rows.iter().enumerate() {
            let top = y0 + s(20.0) + i as f32 * line_step;
            bar.text(line, tx_l, top, tx_r, top + line_step, if i == 0 { txt_hi } else { txt_dim }, s(10.0), 700, false, DT_LEFT);
        }

        if has_progress
            && let (Some(p), Some(d)) = (r.playtime_ms, r.duration_ms)
        {
            let frac = (p as f32 / d.max(1) as f32).clamp(0.0, 1.0);
            let py0 = y1 - s(6.5);
            let py1 = y1 - s(3.0);
            bar.fill_rrect(tx_l, py0, tx_r, py1, s(1.6), 0x243044, 0.75);
            let fill_x1 = tx_l + (tx_r - tx_l) * frac;
            if fill_x1 > tx_l + 1.0 {
                bar.fill_rrect(tx_l, py0, fill_x1, py1, s(1.6), accent, 0.95);
            }
        }
    }

    let (_, _, footer) = bar.finish()?;
    let out_h = rh + h;
    let mut out = base;
    out.extend_from_slice(&footer);
    Some((w, out_h, out))
}

/// Keep the complete stock cluster information available in every selectable style.
/// Matches each layout's exact color theme and corner geometry so the telemetry strip
/// looks native to the dashboard above it (no clashing neon pink under gold luxury!).
fn append_status_strip(
    (w, h, base): (i32, i32, Vec<u32>),
    inp: &SpeedoInput<'_>,
    style: usize,
) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let sh = s(68.0).round().max(1.0) as i32;
    let mut strip = Canvas::new(w, sh);

    // Per-style theme colors: (bg, border_left, border_right, bar_l, bar_r, track, label_col, val_col, lamp_off, chamfer, radius)
    let (bg, b0, b1, bar0, bar1, trk, lbl_c, val_c, lamp_off, chamfer, rad) = match style {
        8 => (0x090c18u32, 0x37dbffu32, 0x7895ffu32, 0x37dbffu32, 0x16e69au32, 0x222a40u32, 0x8ea4c8u32, 0xf2f7ffu32, 0x3c4866u32, false, s(14.0)),
        9 => (0x0a0d17, 0xffab35, 0x00dfff, 0xffb13b, 0x00dfff, 0x1f2838, 0x91a1b8, 0xf4f8ff, 0x3e4a60, true, s(12.0)),
        10 => (0x11100d, 0xc7a86a, 0xf1dfb3, 0xc7a86a, 0xf1dfb3, 0x2a2417, 0xc7b98f, 0xf6ecd6, 0x4b402a, false, s(12.0)),
        11 => (0x0c0b16, 0x00e5ff, 0xff2a85, 0x00e5ff, 0x14e59a, 0x2b2240, 0x95a4c0, 0xf2f6ff, 0x453b5e, false, s(22.0)),
        12 => (0x0b0a15, 0x16dcca, 0x607cff, 0x16dcca, 0x607cff, 0x1d2538, 0x8b9ab7, 0xf2f7ff, 0x3c465e, false, s(14.0)),
        13 => (0x0b0a15, 0x29344b, 0x607cff, 0x43cdf2, 0x8795ff, 0x22283d, 0x8391ad, 0xf2f6ff, 0x3c445c, false, s(12.0)),
        14 => (0x0a0b16, 0x00dfff, 0x8795ff, 0x00dfff, 0x14e59a, 0x252842, 0x8795ae, 0xf2f6ff, 0x3e425e, false, s(14.0)),
        _ => (0x0b0818, 0x00dfff, 0xff348f, 0x00dfff, 0x15e69a, 0x302443, 0x9aabc8, 0xe6edff, 0x4a4264, false, s(12.0)),
    };

    if chamfer {
        strip.fill_chamfer_box(s(4.0), s(2.0), w as f32 - s(4.0), sh as f32 - s(2.0), rad, bg, 0.96);
        strip.stroke_chamfer_box(s(4.0), s(2.0), w as f32 - s(4.0), sh as f32 - s(2.0), rad, s(1.3), |x, _| lerp_col(b0, b1, (x / w as f32).clamp(0.0, 1.0)), 0.90);
    } else {
        strip.fill_rrect(s(4.0), s(2.0), w as f32 - s(4.0), sh as f32 - s(2.0), rad, bg, 0.96);
        strip.stroke_rrect(s(4.0), s(2.0), w as f32 - s(4.0), sh as f32 - s(2.0), rad, s(1.3), |x, _| lerp_col(b0, b1, (x / w as f32).clamp(0.0, 1.0)), 0.90);
    }

    let (left_col, left_lit, right_col, right_lit, eng_col, eng_lit,
        haz_col, haz_lit, door_col, door_lit, light_col, light_lit) = lamp_colors(inp, lamp_off);
    let lamps = [
        (w as f32 * 0.11, left_col, left_lit, 0),
        (w as f32 * 0.27, haz_col, haz_lit, 2),
        (w as f32 * 0.44, light_col, light_lit, 3),
        (w as f32 * 0.61, eng_col, eng_lit, 4),
        (w as f32 * 0.76, door_col, door_lit, 5),
        (w as f32 * 0.89, right_col, right_lit, 1),
    ];
    for (x, col, lit, icon) in lamps {
        let y = s(15.0);
        match icon {
            0 => draw_turn_arrow(&mut strip, x, y, k * 0.72, true, col, lit),
            1 => draw_turn_arrow(&mut strip, x, y, k * 0.72, false, col, lit),
            2 => draw_hazard_icon(&mut strip, x, y, k * 0.72, if inp.cl.hazards { 0xff4055 } else { col }, haz_lit),
            3 => {
                if light_lit {
                    strip.glow(x, y, s(10.0), col, 0.25);
                }
                draw_headlight_icon(&mut strip, x, y, k * 0.68, col, inp.cl.high_beam, inp.cl.lights_auto);
            }
            4 => {
                if eng_lit {
                    strip.glow(x, y, s(10.0), col, 0.25);
                }
                draw_engine_icon(&mut strip, x, y, k * 0.68, col);
            }
            _ => draw_door_icon(&mut strip, x, y, k * 0.68, col, door_lit),
        }
    }

    let fuel = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let nitro = inp.nitro_frac();
    let has_nos = inp.has_nitro();
    let engine = inp.cl.engine_health.clamp(0.0, 1.0);
    let fuel_low = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel <= 0.20;
    let eng_bad = !inp.cl.engine_on || engine < 0.35;
    let bar_y = s(51.0);
    let pad = s(14.0);
    let gap = s(10.0);
    let col_w = (w as f32 - pad * 2.0 - gap * 2.0) / 3.0;
    let c0_l = pad;
    let c0_r = c0_l + col_w;
    let c1_l = c0_r + gap;
    let c1_r = c1_l + col_w;
    let c2_l = c1_r + gap;
    let c2_r = w as f32 - pad;

    strip.text(if inp.pt { "COMB." } else { "FUEL" }, c0_l, s(31.0), c0_l + s(46.0), s(47.0), lbl_c, s(8.5), 700, false, DT_LEFT);
    strip.text(inp.fuel_pct_str(), c0_l + s(40.0), s(31.0), c0_r, s(47.0), if fuel_low { 0xff3b5c } else { val_c }, s(9.0), 700, false, DT_RIGHT);
    strip.seg_bar(c0_l, bar_y, c0_r, bar_y + s(5.5), 8, s(1.8), 0.0, fuel, |f| if fuel_low { 0xff3b5c } else { lerp_col(bar0, bar1, f) }, trk);

    let nos_lbl_c = if has_nos { 0x38bdf8 } else { lbl_c };
    let nos_val_c = if has_nos { 0x7dd3fc } else { lbl_c };
    strip.text("NITRO", c1_l, s(31.0), c1_l + s(44.0), s(47.0), nos_lbl_c, s(8.5), 700, false, DT_LEFT);
    strip.text(inp.nitro_short_str(), c1_l + s(40.0), s(31.0), c1_r, s(47.0), nos_val_c, s(9.0), 700, false, DT_RIGHT);
    strip.seg_bar(c1_l, bar_y, c1_r, bar_y + s(5.5), 8, s(1.8), 0.0, nitro, |f| lerp_col(0x00e5ff, 0xa855f7, f), trk);

    strip.text(if inp.pt { "MOTOR" } else { "ENG" }, c2_l, s(31.0), c2_l + s(46.0), s(47.0), lbl_c, s(8.5), 700, false, DT_LEFT);
    strip.text(inp.eng_pct_str(), c2_l + s(40.0), s(31.0), c2_r, s(47.0), if eng_bad { 0xff5252 } else { val_c }, s(9.0), 700, false, DT_RIGHT);
    strip.seg_bar(c2_l, bar_y, c2_r, bar_y + s(5.5), 8, s(1.8), 0.0, engine, |f| if eng_bad { 0xff3b5c } else if engine < 0.65 { 0xffb020 } else { lerp_col(bar0, bar1, f) }, trk);

    let (_, _, status) = strip.finish()?;
    let out_h = h + sh;
    let mut out = vec![0u32; (w * out_h) as usize];
    for row in 0..h as usize {
        let src = row * w as usize;
        out[src..src + w as usize].copy_from_slice(&base[src..src + w as usize]);
    }
    for row in 0..sh as usize {
        let dst_row = (h as usize + row) * w as usize;
        let src_row = row * w as usize;
        for col in 0..w as usize {
            let src = status[src_row + col];
            let a = src >> 24;
            if a == 0 { continue; }
            let dst = out[dst_row + col];
            let inv = 255 - a;
            let blend = |shift: u32| (((src >> shift) & 0xff) + (((dst >> shift) & 0xff) * inv + 127) / 255).min(255) << shift;
            out[dst_row + col] = (a + (((dst >> 24) * inv + 127) / 255)) << 24 | blend(16) | blend(8) | blend(0);
        }
    }
    Some((w, out_h, out))
}

/// Cached example gauge for comparing styles in the control panel.
pub fn render_preview(idx: usize, client_h: i32, pt: bool) -> Option<(i32, i32, Vec<u32>)> {
    static PREVIEW: std::sync::Mutex<Option<(usize, i32, bool, Option<(i32, i32, Vec<u32>)>)>> = std::sync::Mutex::new(None);
    let idx = idx % STYLE_COUNT;
    if let Some((_, _, _, frame)) = PREVIEW.lock().unwrap().as_ref().filter(|(i, h, l, _)| *i == idx && *h == client_h && *l == pt) {
        return frame.clone();
    }
    let cl = ClusterState {
        fuel: Some(0.72), infinite_fuel: false, rpm: Some(3200.0), max_rpm: 7000.0,
        gear: 3, engine_health: 0.92, tank_health: 0.96, engine_on: true,
        door_open: false, ind_left: false, ind_right: false, hazards: false,
        lights_auto: true, lights_on: true, high_beam: false, nitrous: false, nitrous_level: Some(0.68),
    };
    let input = SpeedoInput {
        client_h, speed_display: 86.0, speed_kmh: 86.0, top_kmh: 260.0, shown_kmh: 86.0,
        unit: "km/h", unit_ratio: 1.0, rpm_val: 3200.0, rpm_shown: 3200.0,
        rpm_top: 7000.0, rpm_top_k: 7, redline_frac: 0.84, near_redline: false,
        fuel_shown: Some(0.72), cl, radio: crate::media::RadioHudInfo::default(), blink: true, pt,
    };
    let frame = if idx == 0 {
        crate::menu::render_classic_preview(client_h)
    } else {
        render_style(idx, &input)
    };
    *PREVIEW.lock().unwrap() = Some((idx, client_h, pt, frame.clone()));
    frame
}

// ============================================================================
// Shared anti-aliased vector & GDI text canvas
// ============================================================================

struct Canvas {
    w: i32,
    h: i32,
    /// Non-premultiplied RGBA stored as `(r, g, b, a)` floats or packed premultiplied at finish.
    rgb: Vec<u32>,
    alpha: Vec<f32>,
    texts: Vec<TextItem>,
}

struct TextItem {
    text: String,
    rect: RECT,
    col: u32,
    size_px: i32,
    weight: i32,
    italic: bool,
    align: u32,
    font_name: &'static str,
}

impl Canvas {
    fn new(w: i32, h: i32) -> Self {
        let n = (w.max(1) * h.max(1)) as usize;
        Self {
            w,
            h,
            rgb: vec![0u32; n],
            alpha: vec![0.0f32; n],
            texts: Vec::with_capacity(32),
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, col: u32, cov: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || cov <= 0.001 {
            return;
        }
        let idx = (y * self.w + x) as usize;
        let cov = cov.clamp(0.0, 1.0);
        let c = self.rgb[idx];
        let a = self.alpha[idx];
        if a <= 0.001 {
            self.rgb[idx] = col;
            self.alpha[idx] = cov;
        } else {
            let mix = |sh: u32| {
                ((((c >> sh) & 0xff) as f32 * (1.0 - cov) + ((col >> sh) & 0xff) as f32 * cov)
                    as u32)
                    << sh
            };
            self.rgb[idx] = mix(16) | mix(8) | mix(0);
            self.alpha[idx] = a + (1.0 - a) * cov;
        }
    }

    fn fill_rrect(&mut self, l: f32, t: f32, r: f32, b: f32, rad: f32, col: u32, alpha: f32) {
        let x0 = (l.floor() as i32 - 1).max(0);
        let x1 = (r.ceil() as i32 + 1).min(self.w - 1);
        let y0 = (t.floor() as i32 - 1).max(0);
        let y1 = (b.ceil() as i32 + 1).min(self.h - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = sdf_rrect(px, py, l, t, r, b, rad);
                let cov = (0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    fn stroke_rrect(
        &mut self,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        rad: f32,
        thickness: f32,
        col_fn: impl Fn(f32, f32) -> u32,
        alpha: f32,
    ) {
        let pad = thickness.ceil() as i32 + 2;
        let x0 = (l.floor() as i32 - pad).max(0);
        let x1 = (r.ceil() as i32 + pad).min(self.w - 1);
        let y0 = (t.floor() as i32 - pad).max(0);
        let y1 = (b.ceil() as i32 + pad).min(self.h - 1);
        let half = (thickness * 0.5).max(0.5);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = sdf_rrect(px, py, l, t, r, b, rad).abs();
                let cov = (half + 0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col_fn(px, py), cov);
                }
            }
        }
    }

    fn fill_chamfer_box(
        &mut self,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        cut: f32,
        col: u32,
        alpha: f32,
    ) {
        let x0 = (l.floor() as i32 - 1).max(0);
        let x1 = (r.ceil() as i32 + 1).min(self.w - 1);
        let y0 = (t.floor() as i32 - 1).max(0);
        let y1 = (b.ceil() as i32 + 1).min(self.h - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = sdf_chamfer(px, py, l, t, r, b, cut);
                let cov = (0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    fn stroke_chamfer_box(
        &mut self,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        cut: f32,
        thickness: f32,
        col_fn: impl Fn(f32, f32) -> u32,
        alpha: f32,
    ) {
        let pad = thickness.ceil() as i32 + 2;
        let x0 = (l.floor() as i32 - pad).max(0);
        let x1 = (r.ceil() as i32 + pad).min(self.w - 1);
        let y0 = (t.floor() as i32 - pad).max(0);
        let y1 = (b.ceil() as i32 + pad).min(self.h - 1);
        let half = (thickness * 0.5).max(0.5);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = sdf_chamfer(px, py, l, t, r, b, cut).abs();
                let cov = (half + 0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col_fn(px, py), cov);
                }
            }
        }
    }

    fn line(&mut self, ax: f32, ay: f32, bx: f32, by: f32, half_w: f32, col: u32, alpha: f32) {
        let pad = half_w.ceil() as i32 + 2;
        let x0 = (ax.min(bx).floor() as i32 - pad).max(0);
        let x1 = (ax.max(bx).ceil() as i32 + pad).min(self.w - 1);
        let y0 = (ay.min(by).floor() as i32 - pad).max(0);
        let y1 = (ay.max(by).ceil() as i32 + pad).min(self.h - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = seg_dist(px, py, ax, ay, bx, by);
                let cov = (half_w + 0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, col: u32, alpha: f32) {
        let x0 = ((cx - r).floor() as i32 - 1).max(0);
        let x1 = ((cx + r).ceil() as i32 + 1).min(self.w - 1);
        let y0 = ((cy - r).floor() as i32 - 1).max(0);
        let y1 = ((cy + r).ceil() as i32 + 1).min(self.h - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = (px - cx).hypot(py - cy) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    fn glow(&mut self, cx: f32, cy: f32, rad: f32, col: u32, peak_alpha: f32) {
        let x0 = ((cx - rad).floor() as i32).max(0);
        let x1 = ((cx + rad).ceil() as i32).min(self.w - 1);
        let y0 = ((cy - rad).floor() as i32).max(0);
        let y1 = ((cy + rad).ceil() as i32).min(self.h - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let g = (1.0 - (px - cx).hypot(py - cy) / rad).clamp(0.0, 1.0);
                if g > 0.001 {
                    self.blend_px(x, y, col, g * g * peak_alpha);
                }
            }
        }
    }

    /// Draws an arc from `start_deg` sweeping `sweep_deg` clockwise (standard math angle: 0=right, 90=up, 180=left, 225=bottom-left).
    #[allow(clippy::too_many_arguments)]
    fn draw_arc(
        &mut self,
        cx: f32,
        cy: f32,
        r_in: f32,
        r_out: f32,
        start_deg: f32,
        sweep_deg: f32,
        fill_frac: f32,
        col_on: impl Fn(f32) -> u32,
        col_off: impl Fn(f32) -> u32,
        alpha: f32,
    ) {
        let x0 = ((cx - r_out).floor() as i32 - 2).max(0);
        let x1 = ((cx + r_out).ceil() as i32 + 2).min(self.w - 1);
        let y0 = ((cy - r_out).floor() as i32 - 2).max(0);
        let y1 = ((cy + r_out).ceil() as i32 + 2).min(self.h - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            let dy = cy - py;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let dx = px - cx;
                let r = dx.hypot(dy);
                if r < r_in - 1.5 || r > r_out + 1.5 {
                    continue;
                }
                let band = ((r - r_in + 0.5).min(r_out - r + 0.5)).clamp(0.0, 1.0);
                if band <= 0.001 {
                    continue;
                }
                let mut deg = dy.atan2(dx).to_degrees();
                if deg < 0.0 {
                    deg += 360.0;
                }
                // Clockwise angular offset from start_deg
                let mut off = start_deg - deg;
                while off < 0.0 {
                    off += 360.0;
                }
                while off >= 360.0 {
                    off -= 360.0;
                }
                if off > sweep_deg {
                    continue;
                }
                let f = (off / sweep_deg).clamp(0.0, 1.0);
                let col = if f <= fill_frac { col_on(f) } else { col_off(f) };
                self.blend_px(x, y, col, band * alpha);
            }
        }
    }

    /// Draws a slanted parallelogram (skew_x shifts the top edge right by `skew_x` pixels).
    #[allow(clippy::too_many_arguments)]
    fn fill_slanted(
        &mut self,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        skew_x: f32,
        col: u32,
        alpha: f32,
    ) {
        let min_x = l.min(l + skew_x).floor() as i32 - 1;
        let max_x = r.max(r + skew_x).ceil() as i32 + 1;
        let y0 = (t.floor() as i32 - 1).max(0);
        let y1 = (b.ceil() as i32 + 1).min(self.h - 1);
        let h = (b - t).max(1.0);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            let ty = ((b - py) / h).clamp(0.0, 1.0);
            let xl = l + skew_x * ty;
            let xr = r + skew_x * ty;
            let vy = ((py - t + 0.5).min(b - py + 0.5)).clamp(0.0, 1.0);
            if vy <= 0.001 {
                continue;
            }
            for x in min_x.max(0)..=max_x.min(self.w - 1) {
                let px = x as f32 + 0.5;
                let vx = ((px - xl + 0.5).min(xr - px + 0.5)).clamp(0.0, 1.0);
                let cov = vx * vy * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    /// Draws a segmented progress bar (`n` segments with small gaps, optional slant).
    #[allow(clippy::too_many_arguments)]
    fn seg_bar(
        &mut self,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        segs: usize,
        gap: f32,
        skew: f32,
        frac: f32,
        col_on: impl Fn(f32) -> u32,
        col_off: u32,
    ) {
        let n = segs.max(1);
        let total_w = (r - l).max(1.0);
        let seg_w = (total_w - gap * (n as f32 - 1.0)) / n as f32;
        let frac = frac.clamp(0.0, 1.0);
        for i in 0..n {
            let sx = l + i as f32 * (seg_w + gap);
            let f = (i as f32 + 0.5) / n as f32;
            let lit = frac > 0.005 && (i as f32 / n as f32) < frac;
            let col = if lit { col_on(f) } else { col_off };
            let a = if lit { 0.96 } else { 0.55 };
            if skew.abs() > 0.1 {
                self.fill_slanted(sx, t, sx + seg_w, b, skew, col, a);
            } else {
                self.fill_rrect(sx, t, sx + seg_w, b, 1.5, col, a);
            }
        }
    }

    /// Draws an ascending RPM bar array (`0..n` bars growing in height from left to right).
    #[allow(clippy::too_many_arguments)]
    fn ascending_rpm_bars(
        &mut self,
        l: f32,
        b: f32,
        r: f32,
        min_h: f32,
        max_h: f32,
        segs: usize,
        gap: f32,
        skew: f32,
        frac: f32,
        col_on: impl Fn(f32) -> u32,
        col_off: impl Fn(f32) -> u32,
    ) {
        let n = segs.max(1);
        let total_w = (r - l).max(1.0);
        let seg_w = (total_w - gap * (n as f32 - 1.0)) / n as f32;
        let frac = frac.clamp(0.0, 1.0);
        for i in 0..n {
            let f = i as f32 / (n - 1).max(1) as f32;
            let h = min_h + (max_h - min_h) * f.powf(0.85);
            let sx = l + i as f32 * (seg_w + gap);
            let lit = frac > 0.005 && (i as f32 / n as f32) < frac;
            let col = if lit { col_on(f) } else { col_off(f) };
            let a = if lit { 0.98 } else { 0.42 };
            if skew.abs() > 0.1 {
                self.fill_slanted(sx, b - h, sx + seg_w, b, skew, col, a);
            } else {
                self.fill_rrect(sx, b - h, sx + seg_w, b, 1.2, col, a);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        text: impl Into<String>,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        col: u32,
        size_px: f32,
        weight: i32,
        italic: bool,
        align: u32,
    ) {
        self.texts.push(TextItem {
            text: text.into(),
            rect: RECT {
                left: l.round() as i32,
                top: t.round() as i32,
                right: r.round() as i32,
                bottom: b.round() as i32,
            },
            col,
            size_px: size_px.round().max(8.0) as i32,
            weight,
            italic,
            align,
            font_name: "Segoe UI",
        });
    }

    fn finish(mut self) -> Option<(i32, i32, Vec<u32>)> {
        // Rasterize each text item using a single GDI DIB coverage mask and composite cleanly
        // into our ARGB buffer with exact per-item RGB color and anti-aliased alpha.
        let n = (self.w * self.h) as usize;
        let mut mask = vec![0u32; n];
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = self.w;
            bi.bmiHeader.biHeight = -self.h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                ReleaseDC(std::ptr::null_mut(), screen);
                return None;
            }
            let old_bmp = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00ff_ffff);

            let items = std::mem::take(&mut self.texts);
            for item in items {
                let x0 = item.rect.left.clamp(0, self.w);
                let x1 = item.rect.right.clamp(0, self.w);
                let y0 = item.rect.top.clamp(0, self.h);
                let y1 = item.rect.bottom.clamp(0, self.h);
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                // Clear only this item's bounding rect inside the DIB
                let raw = std::slice::from_raw_parts_mut(bits as *mut u32, n);
                for y in y0..y1 {
                    let row = (y * self.w) as usize;
                    raw[row + x0 as usize..row + x1 as usize].fill(0);
                }
                let fname = wide(item.font_name);
                let f = CreateFontW(
                    -item.size_px,
                    0,
                    0,
                    0,
                    item.weight,
                    u32::from(item.italic),
                    0,
                    0,
                    0,
                    0,
                    0,
                    ANTIALIASED_QUALITY as u32,
                    0,
                    fname.as_ptr(),
                );
                let old_f = SelectObject(dc, f);
                let wtxt = wide(&item.text);
                let mut rc = item.rect;
                DrawTextW(
                    dc,
                    wtxt.as_ptr(),
                    (wtxt.len() - 1) as i32,
                    &mut rc,
                    item.align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
                GdiFlush();
                for y in y0..y1 {
                    let row = (y * self.w) as usize;
                    for x in x0..x1 {
                        let cov = ((raw[row + x as usize] >> 8) & 0xff) as f32 / 255.0;
                        if cov > 0.005 {
                            self.blend_px(x, y, item.col, cov);
                        }
                    }
                }
                SelectObject(dc, old_f);
                DeleteObject(f);
            }

            SelectObject(dc, old_bmp);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
        }

        for i in 0..n {
            let a8 = (self.alpha[i].clamp(0.0, 1.0) * 255.0) as u32;
            let c = self.rgb[i];
            let pm = |sh: u32| (((c >> sh) & 0xff) * a8 / 255) << sh;
            mask[i] = (a8 << 24) | pm(16) | pm(8) | pm(0);
        }
        Some((self.w, self.h, mask))
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[inline]
fn sdf_rrect(px: f32, py: f32, l: f32, t: f32, r: f32, b: f32, rr: f32) -> f32 {
    let cx = (l + r) * 0.5;
    let cy = (t + b) * 0.5;
    let hw = ((r - l) * 0.5 - rr).max(0.0);
    let hh = ((b - t) * 0.5 - rr).max(0.0);
    let qx = (px - cx).abs() - hw;
    let qy = (py - cy).abs() - hh;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rr
}

/// Signed distance to an octagon-chamfered rectangle (45-degree cut corners of size `cut`).
#[inline]
fn sdf_chamfer(px: f32, py: f32, l: f32, t: f32, r: f32, b: f32, cut: f32) -> f32 {
    let cx = (l + r) * 0.5;
    let cy = (t + b) * 0.5;
    let hx = (r - l) * 0.5;
    let hy = (b - t) * 0.5;
    let ax = (px - cx).abs();
    let ay = (py - cy).abs();
    let box_d = (ax - hx).max(ay - hy);
    let diag_d = ((ax - (hx - cut)) + (ay - hy)) * std::f32::consts::FRAC_1_SQRT_2;
    box_d.max(diag_d)
}

#[inline]
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-5 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0)
    };
    (px - (ax + dx * t)).hypot(py - (ay + dy * t))
}

#[inline]
fn lerp_col(c0: u32, c1: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        ((((c0 >> sh) & 0xff) as f32 * (1.0 - t) + ((c1 >> sh) & 0xff) as f32 * t) as u32) << sh
    };
    ch(16) | ch(8) | ch(0)
}

// ============================================================================
// Reusable crisp vector icons (Fuel pump, Check Engine, Headlights, Arrows,
// Hazard, Door/Lock, Side-profile car, Top-down car, 7-segment LED digits!)
// ============================================================================

fn draw_fuel_icon(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32) {
    cv.fill_rrect(cx - 4.5 * sc, cy - 5.5 * sc, cx + 2.5 * sc, cy + 5.5 * sc, 1.0 * sc, col, 0.95);
    cv.fill_rrect(cx - 3.0 * sc, cy - 4.0 * sc, cx + 1.0 * sc, cy - 0.8 * sc, 0.5 * sc, 0x0b0816, 0.95);
    cv.line(cx + 2.5 * sc, cy - 2.0 * sc, cx + 5.2 * sc, cy + 1.5 * sc, 0.9 * sc, col, 0.95);
    cv.line(cx + 5.2 * sc, cy + 1.5 * sc, cx + 4.5 * sc, cy + 4.5 * sc, 0.9 * sc, col, 0.95);
}

fn draw_nitro_icon(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32) {
    // Crisp lightning bolt icon for Nitrous / NOS
    cv.line(cx + 1.6 * sc, cy - 6.0 * sc, cx - 3.2 * sc, cy + 0.4 * sc, 1.35 * sc, col, 0.96);
    cv.line(cx - 3.2 * sc, cy + 0.4 * sc, cx + 2.6 * sc, cy + 0.4 * sc, 1.25 * sc, col, 0.96);
    cv.line(cx + 2.6 * sc, cy + 0.4 * sc, cx - 1.6 * sc, cy + 6.0 * sc, 1.35 * sc, col, 0.96);
}

fn draw_engine_icon(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32) {
    cv.fill_rrect(cx - 5.5 * sc, cy - 3.5 * sc, cx + 5.0 * sc, cy + 4.5 * sc, 1.3 * sc, col, 0.95);
    cv.fill_rrect(cx - 2.5 * sc, cy - 5.8 * sc, cx + 2.2 * sc, cy - 3.0 * sc, 0.7 * sc, col, 0.95);
    cv.fill_rrect(cx + 4.5 * sc, cy - 1.8 * sc, cx + 7.5 * sc, cy + 2.8 * sc, 0.7 * sc, col, 0.95);
    cv.fill_rrect(cx - 7.8 * sc, cy - 1.5 * sc, cx - 5.0 * sc, cy + 2.5 * sc, 0.7 * sc, col, 0.95);
}

fn draw_headlight_icon(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32, high_beam: bool, auto_mode: bool) {
    // D-shaped lamp
    cv.circle(cx + 1.5 * sc, cy, 4.4 * sc, col, 0.95);
    cv.fill_rrect(cx - 3.5 * sc, cy - 5.0 * sc, cx + 1.0 * sc, cy + 5.0 * sc, 0.0, 0x0b0816, 0.92);
    let tilt = if high_beam { 0.0 } else { 2.0 * sc };
    for dy in [-3.0f32, 0.0, 3.0] {
        cv.line(cx - 2.0 * sc, cy + dy * sc, cx - 7.8 * sc, cy + dy * sc + tilt, 0.85 * sc, col, 0.95);
    }
    if auto_mode {
        cv.text("A", cx + 4.5 * sc, cy - 7.0 * sc, cx + 16.0 * sc, cy + 7.0 * sc, col, 9.5 * sc, 800, false, DT_LEFT);
    }
}

fn draw_turn_arrow(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, left: bool, col: u32, lit: bool) {
    if lit {
        cv.glow(cx, cy, 13.0 * sc, col, 0.35);
    }
    let dir = if left { -1.0 } else { 1.0 };
    cv.line(cx - dir * 5.0 * sc, cy, cx + dir * 4.5 * sc, cy, 1.5 * sc, col, 0.95);
    cv.line(cx + dir * 5.5 * sc, cy, cx + dir * 0.5 * sc, cy - 4.5 * sc, 1.4 * sc, col, 0.95);
    cv.line(cx + dir * 5.5 * sc, cy, cx + dir * 0.5 * sc, cy + 4.5 * sc, 1.4 * sc, col, 0.95);
}

fn draw_hazard_icon(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32, lit: bool) {
    if lit {
        cv.glow(cx, cy, 12.0 * sc, col, 0.35);
    }
    cv.line(cx, cy - 5.5 * sc, cx - 6.5 * sc, cy + 5.0 * sc, 1.0 * sc, col, 0.95);
    cv.line(cx, cy - 5.5 * sc, cx + 6.5 * sc, cy + 5.0 * sc, 1.0 * sc, col, 0.95);
    cv.line(cx - 6.5 * sc, cy + 5.0 * sc, cx + 6.5 * sc, cy + 5.0 * sc, 1.0 * sc, col, 0.95);
    cv.line(cx, cy - 1.5 * sc, cx, cy + 1.8 * sc, 0.9 * sc, col, 0.95);
    cv.circle(cx, cy + 3.4 * sc, 0.9 * sc, col, 0.95);
}

fn draw_door_icon(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32, lit: bool) {
    if lit {
        cv.glow(cx, cy, 12.0 * sc, col, 0.32);
    }
    cv.stroke_rrect(cx - 3.2 * sc, cy - 5.5 * sc, cx + 3.2 * sc, cy + 5.5 * sc, 2.0 * sc, 1.3 * sc, |_, _| col, 0.95);
    cv.line(cx - 3.2 * sc, cy - 1.5 * sc, cx - 7.5 * sc, cy + 2.0 * sc, 1.0 * sc, col, 0.95);
    cv.line(cx + 3.2 * sc, cy - 1.5 * sc, cx + 7.5 * sc, cy + 2.0 * sc, 1.0 * sc, col, 0.95);
}

fn draw_car_side_silhouette(cv: &mut Canvas, cx: f32, cy: f32, sc: f32, col: u32) {
    // Sleek coupe / SUV wireframe outline
    let pts = [
        (-28.0, 5.0),
        (-27.0, -1.0),
        (-16.0, -3.0),
        (-7.0, -10.5),
        (9.0, -10.5),
        (19.0, -3.0),
        (28.0, -0.5),
        (29.0, 5.0),
    ];
    for w in pts.windows(2) {
        cv.line(
            cx + w[0].0 * sc,
            cy + w[0].1 * sc,
            cx + w[1].0 * sc,
            cy + w[1].1 * sc,
            0.9 * sc,
            col,
            0.92,
        );
    }
    // Lower chassis & wheel arches
    cv.line(cx - 28.0 * sc, cy + 5.0 * sc, cx - 21.0 * sc, cy + 5.0 * sc, 0.9 * sc, col, 0.92);
    cv.line(cx - 11.0 * sc, cy + 5.0 * sc, cx + 11.0 * sc, cy + 5.0 * sc, 0.9 * sc, col, 0.92);
    cv.line(cx + 21.0 * sc, cy + 5.0 * sc, cx + 29.0 * sc, cy + 5.0 * sc, 0.9 * sc, col, 0.92);
    // Window line
    cv.line(cx - 12.0 * sc, cy - 3.0 * sc, cx + 15.0 * sc, cy - 3.0 * sc, 0.7 * sc, col, 0.65);
    cv.line(cx + 1.0 * sc, cy - 10.0 * sc, cx + 1.0 * sc, cy - 3.0 * sc, 0.7 * sc, col, 0.65);
    // Wheels
    cv.stroke_rrect(cx - 20.5 * sc, cy + 0.5 * sc, cx - 11.5 * sc, cy + 9.5 * sc, 4.5 * sc, 1.4 * sc, |_, _| col, 0.95);
    cv.stroke_rrect(cx + 11.5 * sc, cy + 0.5 * sc, cx + 20.5 * sc, cy + 9.5 * sc, 4.5 * sc, 1.4 * sc, |_, _| col, 0.95);
}

fn draw_car_topdown_tactical(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    sc: f32,
    col: u32,
    cl: &ClusterState,
    blink: bool,
) {
    // Reticle corner brackets
    let bx = 34.0 * sc;
    let by = 18.0 * sc;
    let arm = 7.0 * sc;
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        cv.line(cx + sx * bx, cy + sy * by, cx + sx * (bx - arm), cy + sy * by, 0.8 * sc, col, 0.55);
        cv.line(cx + sx * bx, cy + sy * by, cx + sx * bx, cy + sy * (by - arm), 0.8 * sc, col, 0.55);
    }
    // Horizontal top-down car body (facing right)
    cv.stroke_rrect(cx - 24.0 * sc, cy - 11.0 * sc, cx + 24.0 * sc, cy + 11.0 * sc, 6.5 * sc, 1.3 * sc, |_, _| col, 0.90);
    // Windshield & cabin
    cv.stroke_rrect(cx - 11.0 * sc, cy - 7.5 * sc, cx + 9.0 * sc, cy + 7.5 * sc, 3.0 * sc, 1.0 * sc, |_, _| col, 0.60);
    // Live headlights on right nose
    if cl.lights_on || cl.high_beam {
        let lcol = if cl.high_beam { 0x38b6ff } else { 0xc8f5c8 };
        cv.glow(cx + 25.0 * sc, cy - 6.0 * sc, 8.0 * sc, lcol, 0.55);
        cv.glow(cx + 25.0 * sc, cy + 6.0 * sc, 8.0 * sc, lcol, 0.55);
    }
    // Live tail lights / brake / reverse on left rear
    let rear_col = if cl.gear == GEAR_REVERSE { 0xffffff } else { 0xff3b3b };
    cv.line(cx - 23.5 * sc, cy - 7.5 * sc, cx - 23.5 * sc, cy - 3.5 * sc, 1.4 * sc, rear_col, 0.9);
    cv.line(cx - 23.5 * sc, cy + 3.5 * sc, cx - 23.5 * sc, cy + 7.5 * sc, 1.4 * sc, rear_col, 0.9);
    // Live blinking turn indicators on top (left) / bottom (right)
    if cl.ind_left && blink {
        cv.glow(cx + 18.0 * sc, cy - 11.0 * sc, 7.0 * sc, 0xffaa00, 0.7);
        cv.glow(cx - 18.0 * sc, cy - 11.0 * sc, 7.0 * sc, 0xffaa00, 0.7);
    }
    if cl.ind_right && blink {
        cv.glow(cx + 18.0 * sc, cy + 11.0 * sc, 7.0 * sc, 0xffaa00, 0.7);
        cv.glow(cx - 18.0 * sc, cy + 11.0 * sc, 7.0 * sc, 0xffaa00, 0.7);
    }
}

/// Authentic crisp 7-segment LED glyph drawer for the 1980s Retro cluster!
/// Supports `'0'..='9'`, `'P'`, `'R'`, `'N'`, `'-'`.
fn draw_7seg_char(
    cv: &mut Canvas,
    ch: char,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    thick: f32,
    col_on: u32,
    col_ghost: u32,
) {
    // Bit order: 0=top, 1=top-right, 2=bot-right, 3=bottom, 4=bot-left, 5=top-left, 6=middle
    let mask: u8 = match ch {
        '0' => 0b011_1111,
        '1' => 0b000_0110,
        '2' => 0b101_1011,
        '3' => 0b100_1111,
        '4' => 0b110_0110,
        '5' => 0b110_1101,
        '6' => 0b111_1101,
        '7' => 0b000_0111,
        '8' => 0b111_1111,
        '9' => 0b110_1111,
        'P' => 0b111_0011,
        'R' => 0b101_0000,
        'N' => 0b011_0111,
        '-' => 0b100_0000,
        _ => 0,
    };
    let g = thick * 0.55;
    let mid = y + h * 0.5;
    let skew = w * 0.08; // iconic slight 1980s italic lean
    let segs = [
        (x + g + skew, y, x + w - g + skew, y),                             // 0 top
        (x + w + skew, y + g, x + w + skew * 0.5, mid - g),                 // 1 top-right
        (x + w + skew * 0.5, mid + g, x + w, y + h - g),                    // 2 bot-right
        (x + g, y + h, x + w - g, y + h),                                   // 3 bottom
        (x + skew * 0.5, mid + g, x, y + h - g),                            // 4 bot-left
        (x + skew, y + g, x + skew * 0.5, mid - g),                         // 5 top-left
        (x + g + skew * 0.5, mid, x + w - g + skew * 0.5, mid),             // 6 middle
    ];
    for (bit, &(ax, ay, bx, by)) in segs.iter().enumerate() {
        let on = (mask >> bit) & 1 != 0;
        let col = if on { col_on } else { col_ghost };
        let a = if on { 0.98 } else { 0.16 };
        if on {
            cv.line(ax, ay, bx, by, thick * 0.95, col, 0.22); // subtle LED bloom
        }
        cv.line(ax, ay, bx, by, thick * 0.52, col, a);
    }
}

fn lamp_colors(inp: &SpeedoInput<'_>, off_col: u32) -> (u32, bool, u32, bool, u32, bool, u32, bool, u32, bool, u32, bool) {
    let cl = &inp.cl;
    let left_lit = cl.ind_left && inp.blink;
    let right_lit = cl.ind_right && inp.blink;
    let left_col = if left_lit { 0x00ff88 } else { off_col };
    let right_col = if right_lit { 0x00ff88 } else { off_col };

    let eng_crit = cl.engine_health < 0.35 || (cl.tank_health < 0.35 && cl.engine_health < 0.90);
    let eng_warn = cl.engine_health < 0.65 || !cl.engine_on;
    let (eng_col, eng_lit) = if eng_crit {
        if inp.blink { (0xff2455, true) } else { (off_col, false) }
    } else if eng_warn {
        (0xffb020, true)
    } else {
        (off_col, false)
    };
    let (haz_col, haz_lit) = if cl.hazards && inp.blink { (0xff2455, true) } else { (off_col, false) };
    let (door_col, door_lit) = if cl.door_open { (0xff9f1c, true) } else { (off_col, false) };
    let (light_col, light_lit) = if cl.high_beam {
        (0x38b6ff, true)
    } else if cl.lights_on {
        (0x00e676, true)
    } else if cl.lights_auto {
        if cl.engine_on { (0xffd23f, true) } else { (0xb89428, false) }
    } else {
        (off_col, false)
    };
    (left_col, left_lit, right_col, right_lit, eng_col, eng_lit, haz_col, haz_lit, door_col, door_lit, light_col, light_lit)
}

// ============================================================================
// VARIANTE 1: VICE CITY (NEON GLASS)
// ============================================================================

fn render_vice_city(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(370.0).round() as i32;
    let h = s(340.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    // Lower neon glass card + upper dual-dial pod backing
    let card_t = s(142.0);
    let card_l = s(10.0);
    let card_r = w as f32 - s(10.0);
    let card_b = h as f32 - s(8.0);
    cv.fill_rrect(card_l, card_t, card_r, card_b, s(22.0), 0x0c0720, 0.88);
    cv.fill_rrect(s(14.0), s(42.0), card_r - s(6.0), card_t + s(28.0), s(28.0), 0x100828, 0.72);

    // Subtle Vice City skyline silhouette inside the mid card
    let sky_y = card_t + s(4.0);
    let buildings = [
        (46.0, 14.0, 16.0),
        (63.0, 10.0, 24.0),
        (76.0, 14.0, 18.0),
        (94.0, 12.0, 28.0),
        (110.0, 15.0, 20.0),
        (130.0, 11.0, 22.0),
        (146.0, 16.0, 14.0),
    ];
    for (bx, bw, bh) in buildings {
        cv.fill_rrect(s(bx), sky_y - s(bh), s(bx + bw), sky_y, s(1.0), 0x261248, 0.55);
    }
    // Stylized neon magenta palm tree silhouette on left edge
    let px0 = s(30.0);
    cv.line(px0, sky_y, px0 + s(4.0), sky_y - s(24.0), s(1.8), 0xff2a85, 0.75);
    for (dx, dy) in [(-12.0, -4.0), (-10.0, -10.0), (11.0, -5.0), (10.0, -11.0), (1.0, -12.0)] {
        cv.line(px0 + s(4.0), sky_y - s(24.0), px0 + s(4.0 + dx), sky_y - s(24.0 - dy), s(1.1), 0xff2a85, 0.70);
    }

    // Neon glass outer rim (Magenta left/top -> Cyan bottom-right)
    cv.stroke_rrect(
        card_l,
        card_t,
        card_r,
        card_b,
        s(22.0),
        s(2.4),
        |px, py| {
            let t = ((px / w as f32) * 0.65 + ((py - card_t) / (card_b - card_t).max(1.0)) * 0.35).clamp(0.0, 1.0);
            lerp_col(0xff2a85, 0x00e5ff, t)
        },
        0.92,
    );

    // --- LEFT MAIN SPEED DIAL ---
    let (scx, scy, sr) = (s(128.0), s(106.0), s(94.0));
    cv.glow(scx, scy, sr + s(16.0), 0x00e5ff, 0.22);
    cv.circle(scx, scy, sr, 0x09061a, 0.94);
    let spd_frac = (inp.shown_kmh / inp.top_kmh).clamp(0.0, 1.0);
    // Outer neon ring
    cv.draw_arc(scx, scy, sr - s(4.2), sr - s(0.8), 225.0, 270.0, 1.0, |f| lerp_col(0x00e5ff, 0xff2a85, f), |_| 0x221740, 0.95);
    // Active progress arc
    cv.draw_arc(
        scx,
        scy,
        sr - s(16.0),
        sr - s(7.0),
        225.0,
        270.0,
        spd_frac,
        |f| lerp_col(0x00e5ff, 0xff2a85, f),
        |_| 0x1d1638,
        0.92,
    );
    // Speed ticks & labels
    let step = if inp.top_kmh <= 260.0 { 20.0 } else { 40.0 };
    let mut v = 0.0;
    while v <= inp.top_kmh + 0.1 {
        let f = v / inp.top_kmh;
        let a = (225.0 - 270.0 * f).to_radians();
        let (x1, y1) = (scx + (sr - s(17.0)) * a.cos(), scy - (sr - s(17.0)) * a.sin());
        let (x2, y2) = (scx + (sr - s(10.0)) * a.cos(), scy - (sr - s(10.0)) * a.sin());
        cv.line(x1, y1, x2, y2, s(1.0), 0xe6f8ff, 0.85);
        if (v as i32) % (step as i32 * 2) == 0 {
            let (lx, ly) = (scx + (sr - s(29.0)) * a.cos(), scy - (sr - s(29.0)) * a.sin());
            cv.text(format!("{:.0}", v * inp.unit_ratio), lx - s(16.0), ly - s(8.0), lx + s(16.0), ly + s(8.0), 0xcce8ff, s(10.0), 600, false, DT_CENTER);
        }
        v += step;
    }
    // Outer-ring neon speed indicator needle (keeps center text 100% crisp & unobstructed)
    let na = (225.0 - 270.0 * spd_frac).to_radians();
    let tip_x = scx + (sr - s(5.0)) * na.cos();
    let tip_y = scy - (sr - s(5.0)) * na.sin();
    let tail_x = scx + (sr - s(24.0)) * na.cos();
    let tail_y = scy - (sr - s(24.0)) * na.sin();
    cv.glow(tip_x, tip_y, s(10.0), 0xff2a85, 0.45);
    cv.line(tail_x, tail_y, tip_x, tip_y, s(2.4), 0xff2a85, 0.98);
    cv.line(tail_x, tail_y, tip_x, tip_y, s(1.0), 0xffffff, 0.90);
    cv.text(if inp.pt { "VELOCIDADE" } else { "SPEED" }, scx - s(52.0), scy - s(36.0), scx + s(52.0), scy - s(20.0), 0x8beeff, s(9.5), 700, false, DT_CENTER);
    cv.text(format!("{:.0}", inp.speed_display), scx - s(58.0), scy - s(21.0), scx + s(58.0), scy + s(27.0), 0xffffff, s(42.0), 800, true, DT_CENTER);
    cv.text(inp.unit, scx - s(40.0), scy + s(28.0), scx + s(40.0), scy + s(44.0), 0xa8c8e8, s(11.5), 600, false, DT_CENTER);

    // --- RIGHT RPM SUB-DIAL ---
    let (rcx, rcy, rr) = (s(278.0), s(112.0), s(66.0));
    cv.glow(rcx, rcy, rr + s(12.0), 0xff2a85, 0.20);
    cv.circle(rcx, rcy, rr, 0x0a071d, 0.94);
    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.draw_arc(
        rcx,
        rcy,
        rr - s(11.0),
        rr - s(3.5),
        225.0,
        270.0,
        rpm_frac,
        |f| if f >= inp.redline_frac { 0xff1e56 } else { lerp_col(0x00e5ff, 0xff2a85, f) },
        |f| if f >= inp.redline_frac { 0x4c1428 } else { 0x1e173a },
        0.95,
    );
    let rstep = if inp.rpm_top_k <= 9 { 1 } else { 2 };
    let mut rk = 0;
    while rk <= inp.rpm_top_k {
        let f = rk as f32 / inp.rpm_top_k as f32;
        let a = (225.0 - 270.0 * f).to_radians();
        let (lx, ly) = (rcx + (rr - s(19.0)) * a.cos(), rcy - (rr - s(19.0)) * a.sin());
        let c = if f >= inp.redline_frac { 0xff4d7a } else { 0xc8e8ff };
        cv.text(rk.to_string(), lx - s(10.0), ly - s(7.0), lx + s(10.0), ly + s(7.0), c, s(9.5), 700, false, DT_CENTER);
        rk += rstep;
    }
    cv.text("RPM", rcx - s(30.0), rcy - s(26.0), rcx + s(30.0), rcy - s(13.0), 0x8beeff, s(9.5), 700, false, DT_CENTER);
    cv.text(inp.rpm_k_str(inp.pt), rcx - s(36.0), rcy - s(14.0), rcx + s(36.0), rcy + s(16.0), if inp.near_redline { 0xff3b6b } else { 0xffffff }, s(22.0), 800, true, DT_CENTER);
    cv.text("x1000", rcx - s(30.0), rcy + s(12.0), rcx + s(30.0), rcy + s(25.0), 0x9aa4cc, s(8.5), 600, false, DT_CENTER);

    // Clean Neon Glass Gear Badge between dials & lower deck
    let gx0 = s(206.0);
    let gy0 = s(156.0);
    let gx1 = s(256.0);
    let gy1 = s(196.0);
    let gb_col = if inp.near_redline && inp.blink { 0xff2455 } else { 0x00e5ff };
    cv.fill_rrect(gx0, gy0, gx1, gy1, s(9.0), 0x0e0a24, 0.96);
    cv.stroke_rrect(gx0, gy0, gx1, gy1, s(9.0), s(2.0), |x, _| lerp_col(gb_col, 0xff2a85, ((x - gx0) / (gx1 - gx0)).clamp(0.0, 1.0)), 0.95);
    let gear_col = if inp.near_redline && inp.blink { 0xff2455 } else if inp.cl.gear == GEAR_PARK { 0xffd23f } else if inp.cl.gear == GEAR_REVERSE { 0xff3b6b } else { 0xffffff };
    cv.text(inp.gear_str(), gx0, gy0, gx1, gy1, gear_col, s(26.0), 800, true, DT_CENTER);

    // --- SEGMENTED FUEL, ENGINE & NITRO BARS ---
    let bar_l = s(112.0);
    let bar_r = w as f32 - s(66.0);
    let row1_y = s(210.0);
    let row2_y = s(234.0);
    let row3_y = s(258.0);
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    let nos_f = inp.nitro_frac();
    draw_fuel_icon(&mut cv, s(32.0), row1_y + s(6.0), k * 1.05, 0x00e5ff);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(46.0), row1_y - s(3.0), s(106.0), row1_y + s(16.0), 0xdbeeff, s(11.0), 700, false, DT_LEFT);
    cv.seg_bar(bar_l, row1_y, bar_r, row1_y + s(11.0), 10, s(3.0), s(4.0), fuel_f, |f| lerp_col(0x00e5ff, 0x2ee6a6, f), 0x2c1b44);
    cv.text(inp.fuel_pct_str(), bar_r + s(6.0), row1_y - s(3.0), card_r - s(10.0), row1_y + s(16.0), 0xffffff, s(12.0), 700, false, DT_RIGHT);

    let eng_bar_col = if !inp.cl.engine_on { 0xff9f1c } else if eng_f < 0.35 { 0xff2455 } else if eng_f < 0.65 { 0xffb020 } else { 0x00ff9d };
    draw_engine_icon(&mut cv, s(32.0), row2_y + s(6.0), k * 1.0, eng_bar_col);
    cv.text(if inp.pt { "MOTOR" } else { "ENG" }, s(46.0), row2_y - s(3.0), s(106.0), row2_y + s(16.0), 0xdbeeff, s(11.0), 700, false, DT_LEFT);
    cv.seg_bar(bar_l, row2_y, bar_r, row2_y + s(11.0), 10, s(3.0), s(4.0), eng_f, |_| eng_bar_col, 0x2c1b44);
    cv.text(inp.eng_pct_str(), bar_r + s(6.0), row2_y - s(3.0), card_r - s(10.0), row2_y + s(16.0), 0xffffff, s(12.0), 700, false, DT_RIGHT);

    let nos_ic_col = if inp.has_nitro() { 0x38bdf8 } else { 0x5c4f82 };
    draw_nitro_icon(&mut cv, s(32.0), row3_y + s(6.0), k * 1.0, nos_ic_col);
    cv.text("NITRO", s(46.0), row3_y - s(3.0), s(106.0), row3_y + s(16.0), if inp.has_nitro() { 0xbae6fd } else { 0x7c6fa0 }, s(11.0), 700, false, DT_LEFT);
    cv.seg_bar(bar_l, row3_y, bar_r, row3_y + s(11.0), 10, s(3.0), s(4.0), nos_f, |f| lerp_col(0x00e5ff, 0xa855f7, f), 0x2c1b44);
    cv.text(inp.nitro_pct_str(), bar_r + s(6.0), row3_y - s(3.0), card_r - s(10.0), row3_y + s(16.0), if inp.has_nitro() { 0x7dd3fc } else { 0x7c6fa0 }, s(12.0), 700, false, DT_RIGHT);

    // --- BOTTOM STATUS ICON TRAY ---
    let tray_y = s(286.0);
    cv.line(card_l + s(14.0), tray_y, card_r - s(14.0), tray_y, s(0.8), 0x3b2663, 0.8);
    let icy = s(308.0);
    let (lc, ll, rc, rl, ec, el, hc, hl, dc, dl, ltc, ltl) = lamp_colors(inp, 0x3a2c5a);
    draw_car_side_silhouette(&mut cv, s(64.0), icy - s(2.0), k * 1.0, 0xe8e4ff);
    cv.line(s(112.0), tray_y + s(8.0), s(112.0), card_b - s(8.0), s(0.8), 0x3b2663, 0.7);
    draw_turn_arrow(&mut cv, s(134.0), icy, k, true, lc, ll);
    draw_headlight_icon(&mut cv, s(182.0), icy, k * 1.05, ltc, inp.cl.high_beam, inp.cl.lights_auto);
    if ltl { cv.glow(s(182.0), icy, s(13.0), ltc, 0.25); }
    draw_hazard_icon(&mut cv, s(232.0), icy, k * 1.05, hc, hl);
    draw_door_icon(&mut cv, s(276.0), icy, k * 1.05, dc, dl);
    draw_engine_icon(&mut cv, s(312.0), icy, k * 0.9, ec);
    if el { cv.glow(s(312.0), icy, s(12.0), ec, 0.28); }
    draw_turn_arrow(&mut cv, s(344.0), icy, k, false, rc, rl);

    cv.finish()
}

// ============================================================================
// VARIANTE 2: OEM DIGITAL (CLEAN)
// ============================================================================

fn render_oem_digital(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(370.0).round() as i32;
    let h = s(320.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_chamfer_box(l, t, r, b, s(20.0), 0x0c0e13, 0.90);
    cv.stroke_chamfer_box(l, t, r, b, s(20.0), s(1.8), |_, py| lerp_col(0xcbd2dc, 0x5c6470, (py / h as f32).clamp(0.0, 1.0)), 0.82);

    let (lc, ll, rc, rl, ec, el, hc, hl, dc, dl, ltc, ltl) = lamp_colors(inp, 0x3b404a);

    // Top section: Speed centered + amber warning lamps on right + turn arrows on left
    cv.text(if inp.pt { "VELOCIDADE" } else { "SPEED" }, s(70.0), s(14.0), w as f32 - s(70.0), s(30.0), 0x9aa4b2, s(11.0), 600, false, DT_CENTER);
    cv.text(format!("{:.0}", inp.speed_display), s(54.0), s(28.0), w as f32 - s(126.0), s(98.0), 0xf6f8fb, s(56.0), 700, true, DT_RIGHT);
    cv.text(inp.unit, w as f32 - s(120.0), s(58.0), w as f32 - s(56.0), s(88.0), 0xb8c0cc, s(15.0), 600, false, DT_LEFT);

    draw_turn_arrow(&mut cv, s(32.0), s(44.0), k, true, lc, ll);
    draw_turn_arrow(&mut cv, s(32.0), s(74.0), k, false, rc, rl);
    draw_engine_icon(&mut cv, w as f32 - s(34.0), s(52.0), k * 1.05, ec);
    if el { cv.glow(w as f32 - s(34.0), s(52.0), s(13.0), ec, 0.30); }
    draw_hazard_icon(&mut cv, w as f32 - s(34.0), s(80.0), k * 0.95, hc, hl);

    // Horizontal divider 1
    let d1 = s(104.0);
    cv.line(s(20.0), d1, w as f32 - s(20.0), d1, s(0.9), 0x2f3540, 0.9);

    // Middle section: RPM bar (left) | Gear box (right)
    let split = w as f32 - s(104.0);
    cv.line(split, d1 + s(8.0), split, s(172.0), s(0.9), 0x2f3540, 0.9);
    cv.text("RPM", s(24.0), d1 + s(10.0), s(80.0), d1 + s(30.0), 0xa8b0bc, s(12.5), 600, false, DT_LEFT);
    cv.text(inp.rpm_k_str(inp.pt), s(110.0), d1 + s(6.0), s(188.0), d1 + s(34.0), if inp.near_redline { 0xff5252 } else { 0xf4f6f9 }, s(22.0), 700, true, DT_RIGHT);
    cv.text("x1000", s(192.0), d1 + s(14.0), split - s(8.0), d1 + s(32.0), 0x8a93a0, s(11.0), 500, false, DT_LEFT);
    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.seg_bar(
        s(24.0),
        d1 + s(40.0),
        split - s(14.0),
        d1 + s(58.0),
        14,
        s(3.0),
        s(3.0),
        rpm_frac,
        |f| if f >= inp.redline_frac { 0xff3b3b } else if f >= 0.68 { 0xffb020 } else { 0xeff2f6 },
        0x252a34,
    );
    let g_col = if inp.near_redline && inp.blink { 0xff3b3b } else if inp.cl.gear == GEAR_PARK { 0xffc107 } else if inp.cl.gear == GEAR_REVERSE { 0xff5252 } else { 0xf4f6f9 };
    cv.text(inp.gear_str(), split + s(4.0), d1 + s(8.0), r - s(10.0), d1 + s(48.0), g_col, s(32.0), 700, false, DT_CENTER);
    cv.text(if inp.pt { "MARCHA" } else { "GEAR" }, split + s(4.0), d1 + s(46.0), r - s(10.0), d1 + s(64.0), 0x8a93a0, s(10.0), 600, false, DT_CENTER);

    // Horizontal divider 2
    let d2 = s(176.0);
    cv.line(s(20.0), d2, w as f32 - s(20.0), d2, s(0.9), 0x2f3540, 0.9);

    // Segmented clean white/amber Fuel & Engine rows
    let bar_l = s(108.0);
    let bar_r = w as f32 - s(66.0);
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    let fuel_col = if fuel_f <= 0.20 && inp.fuel_shown.is_some() && !inp.cl.infinite_fuel { 0xff5252 } else if fuel_f <= 0.40 && inp.fuel_shown.is_some() { 0xffb020 } else { 0xeaf0f6 };
    let eng_col = if !inp.cl.engine_on || eng_f < 0.65 { 0xffb020 } else { 0xeaf0f6 };

    let r1y = d2 + s(12.0);
    let r2y = d2 + s(38.0);
    let r3y = d2 + s(64.0);
    let nos_f = inp.nitro_frac();
    let nos_col = if inp.has_nitro() { 0x38bdf8 } else { 0x5c6678 };
    draw_fuel_icon(&mut cv, s(32.0), r1y + s(6.0), k * 1.0, fuel_col);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(46.0), r1y - s(3.0), s(102.0), r1y + s(16.0), 0xcad2dc, s(11.0), 600, false, DT_LEFT);
    cv.seg_bar(bar_l, r1y, bar_r, r1y + s(11.0), 12, s(3.0), s(2.5), fuel_f, |_| fuel_col, 0x252a34);
    cv.text(inp.fuel_pct_str(), bar_r + s(6.0), r1y - s(3.0), r - s(14.0), r1y + s(16.0), 0xf4f6f9, s(12.0), 600, false, DT_RIGHT);

    draw_engine_icon(&mut cv, s(32.0), r2y + s(6.0), k * 0.95, eng_col);
    cv.text(if inp.pt { "MOTOR" } else { "ENG" }, s(46.0), r2y - s(3.0), s(102.0), r2y + s(16.0), 0xcad2dc, s(11.0), 600, false, DT_LEFT);
    cv.seg_bar(bar_l, r2y, bar_r, r2y + s(11.0), 12, s(3.0), s(2.5), eng_f, |_| eng_col, 0x252a34);
    cv.text(inp.eng_pct_str(), bar_r + s(6.0), r2y - s(3.0), r - s(14.0), r2y + s(16.0), 0xf4f6f9, s(12.0), 600, false, DT_RIGHT);

    draw_nitro_icon(&mut cv, s(32.0), r3y + s(6.0), k * 0.95, nos_col);
    cv.text("NITRO", s(46.0), r3y - s(3.0), s(102.0), r3y + s(16.0), if inp.has_nitro() { 0xbae6fd } else { 0x7c8696 }, s(11.0), 600, false, DT_LEFT);
    cv.seg_bar(bar_l, r3y, bar_r, r3y + s(11.0), 12, s(3.0), s(2.5), nos_f, |f| lerp_col(0x38bdf8, 0x818cf8, f), 0x252a34);
    cv.text(inp.nitro_pct_str(), bar_r + s(6.0), r3y - s(3.0), r - s(14.0), r3y + s(16.0), if inp.has_nitro() { 0x7dd3fc } else { 0x7c8696 }, s(12.0), 600, false, DT_RIGHT);

    // Bottom icon bar
    let d3 = s(266.0);
    cv.line(s(20.0), d3, w as f32 - s(20.0), d3, s(0.9), 0x2f3540, 0.9);
    let icy = s(291.0);
    draw_car_side_silhouette(&mut cv, s(66.0), icy - s(2.0), k * 1.0, 0xd8dfe8);
    cv.line(s(122.0), d3 + s(8.0), s(122.0), b - s(8.0), s(0.8), 0x2f3540, 0.8);
    draw_headlight_icon(&mut cv, s(164.0), icy, k * 1.05, ltc, inp.cl.high_beam, inp.cl.lights_auto);
    if ltl { cv.glow(s(164.0), icy, s(12.0), ltc, 0.25); }
    draw_door_icon(&mut cv, s(228.0), icy, k * 1.05, dc, dl);
    draw_hazard_icon(&mut cv, s(280.0), icy, k * 1.0, hc, hl);
    draw_engine_icon(&mut cv, s(326.0), icy, k * 0.95, ec);

    cv.finish()
}

// ============================================================================
// VARIANTE 3: RALLY (TELEMETRIA)
// ============================================================================

fn render_rally(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(376.0).round() as i32;
    let h = s(330.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    const R_CYAN: u32 = 0x00f0ff;
    const R_LIME: u32 = 0xd4ff1e;
    const R_DARK: u32 = 0x0b1017;

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_chamfer_box(l, t, r, b, s(18.0), R_DARK, 0.92);
    cv.stroke_chamfer_box(
        l,
        t,
        r,
        b,
        s(18.0),
        s(2.4),
        |px, _| if px < w as f32 * 0.55 { R_CYAN } else { R_LIME },
        0.92,
    );

    // Top-left cyan speed ribbon
    cv.fill_slanted(s(22.0), s(16.0), s(172.0), s(34.0), s(8.0), R_CYAN, 0.96);
    cv.text(if inp.pt { "VELOCIDADE" } else { "SPEED" }, s(28.0), s(16.0), s(172.0), s(34.0), 0x081018, s(11.5), 800, true, DT_LEFT);
    cv.text(format!("{:.0}", inp.speed_display), s(18.0), s(34.0), s(184.0), s(96.0), 0xffffff, s(54.0), 800, true, DT_RIGHT);
    cv.text(inp.unit, s(190.0), s(58.0), s(248.0), s(86.0), 0xb8d4dc, s(14.5), 700, true, DT_LEFT);

    // Top-right bold Acid Lime angled GEAR badge
    let gl = w as f32 - s(104.0);
    let gr = w as f32 - s(24.0);
    let g_bg = if inp.near_redline && inp.blink { 0xff2444 } else { R_LIME };
    cv.fill_slanted(gl, s(16.0), gr, s(32.0), s(10.0), g_bg, 0.98);
    cv.fill_slanted(gl - s(8.0), s(35.0), gr - s(4.0), s(88.0), s(12.0), g_bg, 0.98);
    cv.text(if inp.pt { "MARCHA" } else { "GEAR" }, gl + s(4.0), s(16.0), gr + s(8.0), s(32.0), 0x081018, s(10.0), 800, true, DT_CENTER);
    cv.text(inp.gear_str(), gl - s(6.0), s(36.0), gr + s(8.0), s(88.0), 0x081018, s(42.0), 900, true, DT_CENTER);

    // Middle Rally Ascending RPM Telemetry Bar Graph (0..8)
    let mid_t = s(98.0);
    cv.line(s(16.0), mid_t, r - s(16.0), mid_t, s(1.2), 0x1d3544, 0.9);
    cv.text("RPM", s(22.0), mid_t + s(8.0), s(80.0), mid_t + s(28.0), R_CYAN, s(13.0), 800, true, DT_LEFT);
    cv.text(inp.rpm_k_str(inp.pt), s(112.0), mid_t + s(4.0), s(192.0), mid_t + s(32.0), if inp.near_redline { 0xff304f } else { 0xffffff }, s(23.0), 800, true, DT_RIGHT);
    cv.text("x1000", s(196.0), mid_t + s(11.0), s(256.0), mid_t + s(29.0), 0xa8bcc8, s(10.5), 700, true, DT_LEFT);

    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let rpm_base = mid_t + s(64.0);
    cv.ascending_rpm_bars(
        s(24.0),
        rpm_base,
        w as f32 - s(24.0),
        s(16.0),
        s(32.0),
        12,
        s(4.0),
        s(6.0),
        rpm_frac,
        |f| {
            if f >= inp.redline_frac {
                0xff2a48
            } else if f >= 0.55 {
                lerp_col(0x00ff88, R_LIME, (f - 0.55) / 0.35)
            } else {
                lerp_col(R_CYAN, 0x00ff88, f / 0.55)
            }
        },
        |f| if f >= inp.redline_frac { 0x3a1420 } else { 0x1b2634 },
    );
    // Numeric scale 0..rpm_top_k under RPM bar
    let tick_step = if inp.rpm_top_k <= 9 { 1 } else { 2 };
    let mut rk = 0;
    while rk <= inp.rpm_top_k {
        let f = rk as f32 / inp.rpm_top_k as f32;
        let tx = s(26.0) + (w as f32 - s(56.0)) * f;
        let col = if f >= inp.redline_frac { R_LIME } else { 0x8aa4b4 };
        cv.text(rk.to_string(), tx - s(10.0), rpm_base + s(2.0), tx + s(10.0), rpm_base + s(16.0), col, s(9.5), 700, true, DT_CENTER);
        rk += tick_step;
    }

    // Fuel & Engine motorsport bars
    let d2 = s(184.0);
    cv.line(s(16.0), d2, r - s(16.0), d2, s(1.2), 0x1d3544, 0.9);
    let bar_l = s(108.0);
    let bar_r = w as f32 - s(66.0);
    let r1y = d2 + s(12.0);
    let r2y = d2 + s(37.0);
    let r3y = d2 + s(62.0);
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    let nos_f = inp.nitro_frac();
    draw_fuel_icon(&mut cv, s(32.0), r1y + s(6.0), k * 1.0, R_CYAN);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(46.0), r1y - s(3.0), s(104.0), r1y + s(16.0), 0xd8eef8, s(11.0), 800, true, DT_LEFT);
    cv.seg_bar(bar_l, r1y, bar_r, r1y + s(11.0), 8, s(3.0), s(5.0), fuel_f, |_| R_CYAN, 0x1b2634);
    cv.text(inp.fuel_pct_str(), bar_r + s(6.0), r1y - s(3.0), r - s(14.0), r1y + s(16.0), 0xffffff, s(12.0), 800, true, DT_RIGHT);

    let e_col = if !inp.cl.engine_on || eng_f < 0.35 { 0xff2a48 } else if eng_f < 0.65 { 0xffb020 } else { R_LIME };
    draw_engine_icon(&mut cv, s(32.0), r2y + s(6.0), k * 0.95, e_col);
    cv.text(if inp.pt { "MOTOR" } else { "ENG" }, s(46.0), r2y - s(3.0), s(104.0), r2y + s(16.0), 0xd8eef8, s(11.0), 800, true, DT_LEFT);
    cv.seg_bar(bar_l, r2y, bar_r, r2y + s(11.0), 8, s(3.0), s(5.0), eng_f, |_| e_col, 0x1b2634);
    cv.text(inp.eng_pct_str(), bar_r + s(6.0), r2y - s(3.0), r - s(14.0), r2y + s(16.0), 0xffffff, s(12.0), 800, true, DT_RIGHT);

    let n_col = if inp.has_nitro() { 0x38bdf8 } else { 0x4b5f73 };
    draw_nitro_icon(&mut cv, s(32.0), r3y + s(6.0), k * 0.95, n_col);
    cv.text("NITRO", s(46.0), r3y - s(3.0), s(104.0), r3y + s(16.0), if inp.has_nitro() { 0xbce6ff } else { 0x6c8296 }, s(11.0), 800, true, DT_LEFT);
    cv.seg_bar(bar_l, r3y, bar_r, r3y + s(11.0), 8, s(3.0), s(5.0), nos_f, |f| lerp_col(R_CYAN, 0x818cf8, f), 0x1b2634);
    cv.text(inp.nitro_pct_str(), bar_r + s(6.0), r3y - s(3.0), r - s(14.0), r3y + s(16.0), if inp.has_nitro() { 0x7dd3fc } else { 0x6c8296 }, s(12.0), 800, true, DT_RIGHT);

    // Bottom icon bar
    let d3 = s(272.0);
    cv.line(s(16.0), d3, r - s(16.0), d3, s(1.0), 0x1d3544, 0.9);
    let icy = s(298.0);
    let (lc, ll, rc, rl, ec, _el, hc, hl, dc, dl, ltc, ltl) = lamp_colors(inp, 0x2b3b4c);
    draw_car_side_silhouette(&mut cv, s(66.0), icy - s(2.0), k * 1.0, 0xd8ecf4);
    draw_turn_arrow(&mut cv, s(128.0), icy, k, true, lc, ll);
    draw_headlight_icon(&mut cv, s(174.0), icy, k * 1.05, ltc, inp.cl.high_beam, inp.cl.lights_auto);
    if ltl { cv.glow(s(174.0), icy, s(12.0), ltc, 0.25); }
    draw_hazard_icon(&mut cv, s(226.0), icy, k * 1.0, hc, hl);
    draw_door_icon(&mut cv, s(270.0), icy, k * 1.0, dc, dl);
    draw_engine_icon(&mut cv, s(308.0), icy, k * 0.9, ec);
    draw_turn_arrow(&mut cv, s(344.0), icy, k, false, rc, rl);

    cv.finish()
}

// ============================================================================
// VARIANTE A (4): DIGITAL RETRÔ 1980s
// ============================================================================

fn render_retro_80s(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(446.0).round() as i32;
    let h = s(208.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    const AMB: u32 = 0xffa629;
    const AMB_DIM: u32 = 0x5c3610;
    const AMB_RED: u32 = 0xff3b1f;

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_rrect(l, t, r, b, s(14.0), 0x110c09, 0.92);
    cv.stroke_rrect(l, t, r, b, s(14.0), s(2.0), |_, py| lerp_col(AMB, 0x8a4d18, (py / h as f32).clamp(0.0, 1.0)), 0.88);

    // Top-left: VELOCIDADE (unit) + 3 genuine 7-segment LED digits!
    cv.text(format!("{} ({})", if inp.pt { "VELOCIDADE" } else { "SPEED" }, inp.unit), s(20.0), s(14.0), s(166.0), s(30.0), 0xdcb480, s(10.5), 700, false, DT_LEFT);
    let spd_int = (inp.speed_display.round() as u32).min(999);
    let d_h = s(48.0);
    let d_w = s(26.0);
    let d_y = s(36.0);
    let digits = [
        if spd_int >= 100 { char::from_digit((spd_int / 100) % 10, 10) } else { None },
        if spd_int >= 10 { char::from_digit((spd_int / 10) % 10, 10) } else { None },
        char::from_digit(spd_int % 10, 10),
    ];
    for (idx, dopt) in digits.iter().enumerate() {
        let dx = s(28.0) + idx as f32 * s(36.0);
        // Ghost 888 background
        draw_7seg_char(&mut cv, ' ', dx, d_y, d_w, d_h, s(4.2), AMB, AMB_DIM);
        if let Some(ch) = *dopt {
            draw_7seg_char(&mut cv, ch, dx, d_y, d_w, d_h, s(4.2), AMB, AMB_DIM);
        }
    }

    // Top-center: Ascending 1980s Amber->Red RPM LED bars (0..8)
    let rpm_l = s(154.0);
    let rpm_r = s(344.0);
    cv.text("RPM", rpm_l, s(18.0), rpm_l + s(48.0), s(34.0), 0xdcb480, s(11.0), 700, false, DT_LEFT);
    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.ascending_rpm_bars(
        rpm_l,
        s(76.0),
        rpm_r,
        s(16.0),
        s(38.0),
        13,
        s(3.2),
        0.0,
        rpm_frac,
        |f| if f >= inp.redline_frac { AMB_RED } else { lerp_col(AMB, 0xff6218, f) },
        |_| 0x2c1b0c,
    );
    let tick_step = if inp.rpm_top_k <= 9 { 1 } else { 2 };
    let mut rk = 0;
    while rk <= inp.rpm_top_k {
        let f = rk as f32 / inp.rpm_top_k as f32;
        let tx = rpm_l + (rpm_r - rpm_l) * f;
        cv.text(rk.to_string(), tx - s(8.0), s(78.0), tx + s(8.0), s(92.0), if f >= inp.redline_frac { AMB_RED } else { 0xb89668 }, s(9.0), 700, false, DT_CENTER);
        rk += tick_step;
    }

    // Top-right: Boxed 7-segment MARCHA
    let gl = s(360.0);
    let gr = w as f32 - s(20.0);
    cv.stroke_rrect(gl, s(16.0), gr, s(86.0), s(6.0), s(1.4), |_, _| AMB, 0.72);
    cv.text(if inp.pt { "MARCHA" } else { "GEAR" }, gl, s(18.0), gr, s(34.0), 0xdcb480, s(9.5), 700, false, DT_CENTER);
    let g_str = inp.gear_str();
    let g_col = if inp.near_redline && inp.blink { AMB_RED } else { AMB };
    if g_str.len() == 1 {
        let ch = g_str.chars().next().unwrap_or('-');
        draw_7seg_char(&mut cv, ch, (gl + gr) * 0.5 - s(12.0), s(38.0), s(22.0), s(38.0), s(3.8), g_col, AMB_DIM);
    } else {
        cv.text(g_str, gl, s(36.0), gr, s(82.0), g_col, s(28.0), 800, true, DT_CENTER);
    }

    // Horizontal warm amber hairline divider
    let mid_y = s(98.0);
    cv.line(s(18.0), mid_y, r - s(18.0), mid_y, s(0.9), 0x4d3116, 0.9);

    // Bottom-left: COMB. + MOTOR + NITRO bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    let nos_f = inp.nitro_frac();
    draw_fuel_icon(&mut cv, s(28.0), mid_y + s(19.0), k * 0.90, AMB);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(42.0), mid_y + s(6.0), s(96.0), mid_y + s(22.0), 0xdcb480, s(9.5), 700, false, DT_LEFT);
    cv.text(inp.fuel_pct_str(), s(92.0), mid_y + s(6.0), s(148.0), mid_y + s(22.0), AMB, s(11.5), 800, true, DT_RIGHT);
    cv.seg_bar(s(42.0), mid_y + s(23.0), s(148.0), mid_y + s(30.0), 10, s(2.0), 0.0, fuel_f, |_| AMB, 0x2d1c0d);

    let ec_bar = if !inp.cl.engine_on || eng_f < 0.35 { AMB_RED } else { AMB };
    draw_engine_icon(&mut cv, s(28.0), mid_y + s(49.0), k * 0.88, ec_bar);
    cv.text(if inp.pt { "MOTOR" } else { "ENG" }, s(42.0), mid_y + s(36.0), s(96.0), mid_y + s(52.0), 0xdcb480, s(9.5), 700, false, DT_LEFT);
    cv.text(inp.eng_pct_str(), s(92.0), mid_y + s(36.0), s(148.0), mid_y + s(52.0), ec_bar, s(11.5), 800, true, DT_RIGHT);
    cv.seg_bar(s(42.0), mid_y + s(53.0), s(148.0), mid_y + s(60.0), 10, s(2.0), 0.0, eng_f, |_| ec_bar, 0x2d1c0d);

    let nos_c = if inp.has_nitro() { 0x38bdf8 } else { 0x7c5c36 };
    draw_nitro_icon(&mut cv, s(28.0), mid_y + s(79.0), k * 0.88, nos_c);
    cv.text("NITRO", s(42.0), mid_y + s(66.0), s(96.0), mid_y + s(82.0), if inp.has_nitro() { 0xbae6fd } else { 0x8a6c44 }, s(9.5), 700, false, DT_LEFT);
    cv.text(inp.nitro_pct_str(), s(92.0), mid_y + s(66.0), s(148.0), mid_y + s(82.0), nos_c, s(11.5), 800, true, DT_RIGHT);
    cv.seg_bar(s(42.0), mid_y + s(83.0), s(148.0), mid_y + s(90.0), 10, s(2.0), 0.0, nos_f, |_| 0x38bdf8, 0x2d1c0d);

    // Bottom-center: 1980s glowing amber car outline + turn arrows
    let (lc, ll, rc, rl, ec, _el, hc, hl, dc, dl, ltc, _ltl) = lamp_colors(inp, 0x4a321a);
    draw_turn_arrow(&mut cv, s(184.0), mid_y + s(24.0), k * 0.9, true, lc, ll);
    draw_turn_arrow(&mut cv, s(296.0), mid_y + s(24.0), k * 0.9, false, rc, rl);
    draw_car_side_silhouette(&mut cv, s(240.0), mid_y + s(56.0), k * 1.45, AMB);

    // Bottom-right: 3-row retro status stack
    let rx0 = s(336.0);
    cv.line(rx0 - s(10.0), mid_y + s(8.0), rx0 - s(10.0), b - s(10.0), s(0.9), 0x4d3116, 0.85);
    draw_headlight_icon(&mut cv, rx0 + s(10.0), mid_y + s(24.0), k * 0.88, ltc, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(if inp.pt { "FARÓIS" } else { "LIGHTS" }, rx0 + s(28.0), mid_y + s(16.0), r - s(10.0), mid_y + s(32.0), 0xdcb480, s(9.5), 700, false, DT_LEFT);

    draw_hazard_icon(&mut cv, rx0 + s(10.0), mid_y + s(50.0), k * 0.85, hc, hl);
    cv.text(if inp.pt { "ALERTA" } else { "HAZARD" }, rx0 + s(28.0), mid_y + s(42.0), r - s(10.0), mid_y + s(58.0), 0xdcb480, s(9.5), 700, false, DT_LEFT);

    draw_door_icon(&mut cv, rx0 + s(10.0), mid_y + s(76.0), k * 0.85, if dl { dc } else { ec }, dl);
    cv.text(if inp.pt { "PORTAS" } else { "DOORS" }, rx0 + s(28.0), mid_y + s(68.0), r - s(10.0), mid_y + s(84.0), 0xdcb480, s(9.5), 700, false, DT_LEFT);

    cv.finish()
}

// ============================================================================
// VARIANTE B (5): GRAND TOURING DE LUXO
// ============================================================================

fn render_grand_touring(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(446.0).round() as i32;
    let h = s(208.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    const GOLD: u32 = 0xe8ca86;
    const GOLD_HI: u32 = 0xfff0c4;
    const GOLD_DIM: u32 = 0x473a20;

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_rrect(l, t, r, b, s(18.0), 0x0d0b09, 0.92);
    cv.stroke_rrect(l, t, r, b, s(18.0), s(1.8), |px, _| lerp_col(0x7c6334, GOLD_HI, ((px / w as f32 - 0.5).abs() * 1.4).clamp(0.0, 1.0)), 0.88);

    // Top-left: Champagne Gold Semicircular Speed Arc
    let (scx, scy, sr) = (s(108.0), s(96.0), s(74.0));
    let spd_frac = (inp.shown_kmh / inp.top_kmh).clamp(0.0, 1.0);
    cv.draw_arc(scx, scy, sr - s(5.0), sr, 180.0, 180.0, spd_frac, |f| lerp_col(GOLD, GOLD_HI, f), |_| GOLD_DIM, 0.95);
    cv.draw_arc(scx, scy, sr - s(10.0), sr - s(8.5), 180.0, 180.0, 1.0, |_| 0x3b301b, |_| 0x3b301b, 0.7);
    cv.text(if inp.pt { "VELOCIDADE" } else { "SPEED" }, scx - s(50.0), s(40.0), scx + s(50.0), s(52.0), 0xc9b484, s(8.2), 600, false, DT_CENTER);
    cv.text(format!("{:.0}", inp.speed_display), scx - s(62.0), s(50.0), scx + s(62.0), s(86.0), GOLD_HI, s(36.0), 600, true, DT_CENTER);
    cv.text(inp.unit, scx - s(40.0), s(84.0), scx + s(40.0), s(97.0), 0xb8a06e, s(9.0), 600, false, DT_CENTER);

    // Top-center: Smaller Champagne Gold RPM Arc
    let (rcx, rcy, rr) = (s(264.0), s(94.0), s(50.0));
    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.text("RPM", rcx - s(36.0), s(24.0), rcx + s(36.0), s(38.0), 0xc9b484, s(9.5), 600, false, DT_CENTER);
    cv.draw_arc(
        rcx,
        rcy,
        rr - s(4.5),
        rr,
        180.0,
        180.0,
        rpm_frac,
        |f| if f >= inp.redline_frac { 0xff4d4d } else { lerp_col(GOLD, GOLD_HI, f) },
        |f| if f >= inp.redline_frac { 0x4a1d1d } else { GOLD_DIM },
        0.95,
    );
    cv.text(inp.rpm_dot_str(), rcx - s(44.0), s(64.0), rcx + s(44.0), s(88.0), if inp.near_redline { 0xff6b6b } else { GOLD_HI }, s(18.0), 600, true, DT_CENTER);

    // Top-right: Refined slanted MARCHA
    let gl = s(344.0);
    let gr = w as f32 - s(20.0);
    cv.text(if inp.pt { "MARCHA" } else { "GEAR" }, gl, s(28.0), gr, s(44.0), 0xc9b484, s(9.5), 600, false, DT_CENTER);
    cv.line(gl + s(6.0), s(92.0), gr - s(6.0), s(92.0), s(1.0), GOLD_DIM, 0.9);
    let g_col = if inp.near_redline && inp.blink { 0xff4d4d } else { GOLD_HI };
    cv.text(inp.gear_str(), gl, s(42.0), gr, s(90.0), g_col, s(38.0), 700, true, DT_CENTER);

    // Subtle luxury divider
    let mid_y = s(102.0);
    cv.line(s(22.0), mid_y, r - s(22.0), mid_y, s(0.8), GOLD_DIM, 0.75);

    // Bottom-left: Smooth gold-gradient Fuel, Engine & Nitro bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    let nos_f = inp.nitro_frac();
    draw_fuel_icon(&mut cv, s(28.0), mid_y + s(18.0), k * 0.88, GOLD);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(42.0), mid_y + s(5.0), s(96.0), mid_y + s(21.0), 0xc9b484, s(9.5), 600, false, DT_LEFT);
    cv.text(inp.fuel_pct_str(), s(92.0), mid_y + s(5.0), s(154.0), mid_y + s(21.0), GOLD_HI, s(11.5), 700, false, DT_RIGHT);
    cv.fill_rrect(s(42.0), mid_y + s(22.0), s(154.0), mid_y + s(28.0), s(3.0), 0x262015, 0.95);
    if fuel_f > 0.005 {
        let fx = s(42.0) + (s(154.0) - s(42.0)) * fuel_f;
        cv.fill_rrect(s(42.0), mid_y + s(22.0), fx, mid_y + s(28.0), s(3.0), if fuel_f <= 0.20 { 0xff4d4d } else { GOLD }, 0.95);
    }

    let ec_bar = if !inp.cl.engine_on || eng_f < 0.35 { 0xff4d4d } else if eng_f < 0.65 { 0xffb020 } else { GOLD };
    draw_engine_icon(&mut cv, s(28.0), mid_y + s(48.0), k * 0.85, ec_bar);
    cv.text(if inp.pt { "MOTOR" } else { "ENG" }, s(42.0), mid_y + s(35.0), s(96.0), mid_y + s(51.0), 0xc9b484, s(9.5), 600, false, DT_LEFT);
    cv.text(inp.eng_pct_str(), s(92.0), mid_y + s(35.0), s(154.0), mid_y + s(51.0), GOLD_HI, s(11.5), 700, false, DT_RIGHT);
    cv.fill_rrect(s(42.0), mid_y + s(52.0), s(154.0), mid_y + s(58.0), s(3.0), 0x262015, 0.95);
    if eng_f > 0.005 {
        let ex = s(42.0) + (s(154.0) - s(42.0)) * eng_f;
        cv.fill_rrect(s(42.0), mid_y + s(52.0), ex, mid_y + s(58.0), s(3.0), ec_bar, 0.95);
    }

    let nos_c = if inp.has_nitro() { 0x60a5fa } else { 0x6e6042 };
    draw_nitro_icon(&mut cv, s(28.0), mid_y + s(78.0), k * 0.85, nos_c);
    cv.text("NITRO", s(42.0), mid_y + s(65.0), s(96.0), mid_y + s(81.0), if inp.has_nitro() { 0xbfdbfe } else { 0x877758 }, s(9.5), 600, false, DT_LEFT);
    cv.text(inp.nitro_pct_str(), s(92.0), mid_y + s(65.0), s(154.0), mid_y + s(81.0), if inp.has_nitro() { 0x93c5fd } else { 0x877758 }, s(11.5), 700, false, DT_RIGHT);
    cv.fill_rrect(s(42.0), mid_y + s(82.0), s(154.0), mid_y + s(88.0), s(3.0), 0x262015, 0.95);
    if nos_f > 0.005 {
        let nx = s(42.0) + (s(154.0) - s(42.0)) * nos_f;
        cv.fill_rrect(s(42.0), mid_y + s(82.0), nx, mid_y + s(88.0), s(3.0), 0x60a5fa, 0.95);
    }

    // Bottom-center: GT coupe silhouette + turn arrows
    let (lc, ll, rc, rl, ec, _el, hc, hl, dc, dl, ltc, _ltl) = lamp_colors(inp, 0x4a3e28);
    draw_turn_arrow(&mut cv, s(188.0), mid_y + s(24.0), k * 0.88, true, lc, ll);
    draw_turn_arrow(&mut cv, s(300.0), mid_y + s(24.0), k * 0.88, false, rc, rl);
    draw_car_side_silhouette(&mut cv, s(244.0), mid_y + s(56.0), k * 1.45, GOLD);

    // Bottom-right: Luxury 3-row status stack
    let rx0 = s(338.0);
    cv.line(rx0 - s(10.0), mid_y + s(8.0), rx0 - s(10.0), b - s(10.0), s(0.8), GOLD_DIM, 0.8);
    draw_headlight_icon(&mut cv, rx0 + s(10.0), mid_y + s(24.0), k * 0.86, ltc, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(if inp.pt { "FARÓIS" } else { "LIGHTS" }, rx0 + s(28.0), mid_y + s(16.0), r - s(10.0), mid_y + s(32.0), 0xd8c69e, s(9.5), 600, false, DT_LEFT);
    draw_hazard_icon(&mut cv, rx0 + s(10.0), mid_y + s(50.0), k * 0.84, hc, hl);
    cv.text(if inp.pt { "ALERTA" } else { "HAZARD" }, rx0 + s(28.0), mid_y + s(42.0), r - s(10.0), mid_y + s(58.0), 0xd8c69e, s(9.5), 600, false, DT_LEFT);
    draw_door_icon(&mut cv, rx0 + s(10.0), mid_y + s(76.0), k * 0.84, if dl { dc } else { ec }, dl);
    cv.text(if inp.pt { "PORTAS" } else { "DOORS" }, rx0 + s(28.0), mid_y + s(68.0), r - s(10.0), mid_y + s(84.0), 0xd8c69e, s(9.5), 600, false, DT_LEFT);

    cv.finish()
}

// ============================================================================
// VARIANTE C (6): TÁTICO / MODO FURTIVO
// ============================================================================

fn render_tactical(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(446.0).round() as i32;
    let h = s(208.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    const TAC_PHOS: u32 = 0xc5e4c3;
    const TAC_GREEN: u32 = 0x7cb882;
    const TAC_RED: u32 = 0xff3b3b;
    const TAC_LINE: u32 = 0x2c322e;

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_chamfer_box(l, t, r, b, s(12.0), 0x0b0d0c, 0.92);
    cv.stroke_chamfer_box(
        l,
        t,
        r,
        b,
        s(12.0),
        s(1.6),
        |px, py| {
            // Subtle tactical crimson corner accents
            if (px < s(28.0) || px > w as f32 - s(28.0)) && (py < s(28.0) || py > h as f32 - s(28.0)) {
                0xa82828
            } else {
                0x3b423e
            }
        },
        0.92,
    );

    // Top-left: Zero-padded stealth phosphor speed (e.g. "096")
    cv.text(format!("{} ({})", if inp.pt { "VELOCIDADE" } else { "SPEED" }, inp.unit), s(20.0), s(14.0), s(166.0), s(30.0), 0x8ea092, s(10.0), 700, false, DT_LEFT);
    let spd_txt = format!("{:03}", (inp.speed_display.round() as u32).min(999));
    cv.text(spd_txt, s(18.0), s(30.0), s(150.0), s(88.0), TAC_PHOS, s(48.0), 800, true, DT_LEFT);

    // Top-center: Low-glare phosphor -> crimson ascending RPM bars
    let rpm_l = s(162.0);
    let rpm_r = s(344.0);
    cv.text("RPM", rpm_l, s(18.0), rpm_l + s(48.0), s(34.0), 0x8ea092, s(10.5), 700, false, DT_LEFT);
    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.ascending_rpm_bars(
        rpm_l,
        s(76.0),
        rpm_r,
        s(12.0),
        s(34.0),
        12,
        s(3.2),
        0.0,
        rpm_frac,
        |f| if f >= inp.redline_frac { TAC_RED } else { lerp_col(TAC_GREEN, TAC_PHOS, f) },
        |_| 0x1d231f,
    );
    let tick_step = if inp.rpm_top_k <= 9 { 1 } else { 2 };
    let mut rk = 0;
    while rk <= inp.rpm_top_k {
        let f = rk as f32 / inp.rpm_top_k as f32;
        let tx = rpm_l + (rpm_r - rpm_l) * f;
        cv.text(rk.to_string(), tx - s(8.0), s(78.0), tx + s(8.0), s(92.0), if f >= inp.redline_frac { 0xc84646 } else { 0x6f7f73 }, s(9.0), 700, false, DT_CENTER);
        rk += tick_step;
    }

    // Top-right: Tactical crimson MARCHA
    let gl = s(358.0);
    let gr = w as f32 - s(18.0);
    cv.line(gl - s(6.0), s(18.0), gl - s(6.0), s(86.0), s(0.9), TAC_LINE, 0.9);
    cv.text(if inp.pt { "MARCHA" } else { "GEAR" }, gl, s(16.0), gr, s(32.0), 0x8ea092, s(9.5), 700, false, DT_CENTER);
    cv.text(inp.gear_str(), gl, s(34.0), gr, s(86.0), TAC_RED, s(40.0), 800, true, DT_CENTER);

    // Mid hairline
    let mid_y = s(98.0);
    cv.line(s(18.0), mid_y, r - s(18.0), mid_y, s(0.9), TAC_LINE, 0.9);

    // Bottom-left: Thin low-glare phosphor Fuel, Engine & Nitro bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    let nos_f = inp.nitro_frac();
    let fuel_c = if fuel_f <= 0.20 && inp.fuel_shown.is_some() && !inp.cl.infinite_fuel { TAC_RED } else { TAC_GREEN };
    draw_fuel_icon(&mut cv, s(28.0), mid_y + s(18.0), k * 0.88, fuel_c);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(42.0), mid_y + s(5.0), s(96.0), mid_y + s(21.0), 0x8ea092, s(9.5), 700, false, DT_LEFT);
    cv.text(inp.fuel_pct_str(), s(92.0), mid_y + s(5.0), s(154.0), mid_y + s(21.0), TAC_PHOS, s(11.5), 700, false, DT_RIGHT);
    cv.fill_rrect(s(42.0), mid_y + s(22.0), s(154.0), mid_y + s(28.0), s(2.5), 0x1a201c, 0.95);
    if fuel_f > 0.005 {
        let fx = s(42.0) + (s(154.0) - s(42.0)) * fuel_f;
        cv.fill_rrect(s(42.0), mid_y + s(22.0), fx, mid_y + s(28.0), s(2.5), fuel_c, 0.95);
    }

    let ec_bar = if !inp.cl.engine_on || eng_f < 0.35 { TAC_RED } else if eng_f < 0.65 { 0xd49a38 } else { TAC_GREEN };
    draw_engine_icon(&mut cv, s(28.0), mid_y + s(48.0), k * 0.85, ec_bar);
    cv.text(if inp.pt { "MOTOR" } else { "ENG" }, s(42.0), mid_y + s(35.0), s(96.0), mid_y + s(51.0), 0x8ea092, s(9.5), 700, false, DT_LEFT);
    cv.text(inp.eng_pct_str(), s(92.0), mid_y + s(35.0), s(154.0), mid_y + s(51.0), TAC_PHOS, s(11.5), 700, false, DT_RIGHT);
    cv.fill_rrect(s(42.0), mid_y + s(52.0), s(154.0), mid_y + s(58.0), s(2.5), 0x1a201c, 0.95);
    if eng_f > 0.005 {
        let ex = s(42.0) + (s(154.0) - s(42.0)) * eng_f;
        cv.fill_rrect(s(42.0), mid_y + s(52.0), ex, mid_y + s(58.0), s(2.5), ec_bar, 0.95);
    }

    let nos_c = if inp.has_nitro() { 0x38bdf8 } else { 0x4b5950 };
    draw_nitro_icon(&mut cv, s(28.0), mid_y + s(78.0), k * 0.85, nos_c);
    cv.text("NITRO", s(42.0), mid_y + s(65.0), s(96.0), mid_y + s(81.0), if inp.has_nitro() { 0xbae6fd } else { 0x627268 }, s(9.5), 700, false, DT_LEFT);
    cv.text(inp.nitro_pct_str(), s(92.0), mid_y + s(65.0), s(154.0), mid_y + s(81.0), if inp.has_nitro() { 0x7dd3fc } else { 0x627268 }, s(11.5), 700, false, DT_RIGHT);
    cv.fill_rrect(s(42.0), mid_y + s(82.0), s(154.0), mid_y + s(88.0), s(2.5), 0x1a201c, 0.95);
    if nos_f > 0.005 {
        let nx = s(42.0) + (s(154.0) - s(42.0)) * nos_f;
        cv.fill_rrect(s(42.0), mid_y + s(82.0), nx, mid_y + s(88.0), s(2.5), 0x38bdf8, 0.95);
    }

    // Bottom-center: Top-down tactical car schematic with live headlights, brake/reverse & turn blinkers!
    draw_car_topdown_tactical(&mut cv, s(244.0), mid_y + s(50.0), k * 1.15, 0x8ea092, &inp.cl, inp.blink);

    // Bottom-right: Tactical 3-row status stack
    let (_lc, _ll, _rc, _rl, ec, _el, hc, hl, dc, dl, ltc, _ltl) = lamp_colors(inp, 0x3b443e);
    let rx0 = s(338.0);
    cv.line(rx0 - s(10.0), mid_y + s(8.0), rx0 - s(10.0), b - s(10.0), s(0.9), TAC_LINE, 0.9);
    draw_headlight_icon(&mut cv, rx0 + s(10.0), mid_y + s(24.0), k * 0.86, ltc, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(if inp.pt { "FARÓIS" } else { "LIGHTS" }, rx0 + s(28.0), mid_y + s(16.0), r - s(10.0), mid_y + s(32.0), 0x8ea092, s(9.5), 700, false, DT_LEFT);
    draw_hazard_icon(&mut cv, rx0 + s(10.0), mid_y + s(50.0), k * 0.84, hc, hl);
    cv.text(if inp.pt { "ALERTA" } else { "HAZARD" }, rx0 + s(28.0), mid_y + s(42.0), r - s(10.0), mid_y + s(58.0), 0x8ea092, s(9.5), 700, false, DT_LEFT);
    draw_door_icon(&mut cv, rx0 + s(10.0), mid_y + s(76.0), k * 0.84, if dl { dc } else { ec }, dl);
    cv.text(if inp.pt { "PORTAS" } else { "DOORS" }, rx0 + s(28.0), mid_y + s(68.0), r - s(10.0), mid_y + s(84.0), 0x8ea092, s(9.5), 700, false, DT_LEFT);

    let _ = unsafe { GetTickCount64() };
    cv.finish()
}

// ============================================================================
// Eight additional dashboard styles (7..=14)
// ============================================================================

fn speed_text(inp: &SpeedoInput<'_>) -> String {
    format!("{:.0}", inp.speed_display)
}

fn render_minimal_dual(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(370.0).round() as i32, s(232.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(4.0), s(366.0), s(228.0), s(18.0), 0x0b0818, 0.95);
    c.stroke_rrect(
        s(4.0),
        s(4.0),
        s(366.0),
        s(228.0),
        s(18.0),
        s(1.6),
        |x, y| lerp_col(0x00dfff, 0xff348f, (x + y) / (w + h) as f32),
        0.92,
    );
    let spd_frac = (inp.shown_kmh / inp.top_kmh).clamp(0.0, 1.0);
    let rpm_frac = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    // Left speed dial
    let (scx, scy, sr) = (s(118.0), s(112.0), s(84.0));
    c.circle(scx, scy, sr, 0x100b20, 0.96);
    c.draw_arc(scx, scy, sr - s(6.0), sr - s(1.0), 225.0, 270.0, spd_frac, |f| lerp_col(0x00dfff, 0xff348f, f), |_| 0x2c2044, 0.96);
    // Right RPM dial
    let (rcx, rcy, rr) = (s(276.0), s(108.0), s(64.0));
    c.circle(rcx, rcy, rr, 0x100b20, 0.96);
    c.draw_arc(
        rcx,
        rcy,
        rr - s(5.5),
        rr - s(1.0),
        225.0,
        270.0,
        rpm_frac,
        |f| if f >= inp.redline_frac { 0xff2455 } else { lerp_col(0x00dfff, 0xff348f, f) },
        |f| if f >= inp.redline_frac { 0x481628 } else { 0x2c2044 },
        0.96,
    );
    c.text(speed_text(inp), scx - s(58.0), scy - s(24.0), scx + s(58.0), scy + s(22.0), 0xffffff, s(38.0), 800, true, DT_CENTER);
    c.text(inp.unit, scx - s(40.0), scy + s(24.0), scx + s(40.0), scy + s(40.0), 0x91a4c6, s(10.5), 700, false, DT_CENTER);
    c.text("RPM", rcx - s(32.0), rcy - s(28.0), rcx + s(32.0), rcy - s(14.0), 0x00dfff, s(9.5), 700, false, DT_CENTER);
    c.text(inp.rpm_k_str(inp.pt), rcx - s(38.0), rcy - s(13.0), rcx + s(38.0), rcy + s(16.0), if inp.near_redline { 0xff3b6b } else { 0xffffff }, s(20.0), 800, true, DT_CENTER);
    c.text("x1000", rcx - s(32.0), rcy + s(16.0), rcx + s(32.0), rcy + s(29.0), 0x8b98b8, s(8.5), 600, false, DT_CENTER);
    // Crisp gear pill centered between the two dials at bottom
    let g_col = if inp.near_redline && inp.blink { 0xff2455 } else if inp.cl.gear == GEAR_PARK { 0xffd23f } else if inp.cl.gear == GEAR_REVERSE { 0xff3b6b } else { 0x00e5ff };
    c.fill_rrect(s(190.0), s(168.0), s(232.0), s(208.0), s(9.0), 0x16112b, 0.98);
    c.stroke_rrect(s(190.0), s(168.0), s(232.0), s(208.0), s(9.0), s(1.4), |_, _| g_col, 0.90);
    c.text(inp.gear_str(), s(190.0), s(168.0), s(232.0), s(208.0), g_col, s(22.0), 800, false, DT_CENTER);
    c.finish()
}

fn render_horizontal_digital(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(380.0).round() as i32, s(126.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(4.0), s(376.0), s(122.0), s(18.0), 0x090c18, 0.96);
    c.stroke_rrect(
        s(4.0),
        s(4.0),
        s(376.0),
        s(122.0),
        s(18.0),
        s(1.5),
        |x, _| lerp_col(0x37dbff, 0x7895ff, x / w as f32),
        0.94,
    );
    c.text(speed_text(inp), s(22.0), s(16.0), s(172.0), s(86.0), 0xffffff, s(56.0), 800, false, DT_LEFT);
    c.text(inp.unit, s(26.0), s(86.0), s(120.0), s(106.0), 0x92a6c8, s(12.5), 700, false, DT_LEFT);
    c.line(s(184.0), s(20.0), s(184.0), s(106.0), s(1.0), 0x24304b, 0.85);
    let g_col = if inp.near_redline && inp.blink { 0xff3b5c } else if inp.cl.gear == GEAR_PARK { 0xffd23f } else if inp.cl.gear == GEAR_REVERSE { 0xff4d6d } else { 0x00e5ff };
    c.text(if inp.pt { "MARCHA" } else { "GEAR" }, s(194.0), s(20.0), s(262.0), s(36.0), 0x8494b3, s(9.5), 700, false, DT_CENTER);
    c.text(inp.gear_str(), s(198.0), s(39.0), s(258.0), s(98.0), g_col, s(42.0), 800, false, DT_CENTER);
    c.text("RPM", s(274.0), s(20.0), s(356.0), s(36.0), 0x8494b3, s(9.5), 700, false, DT_CENTER);
    c.text(inp.rpm_k_str(inp.pt), s(274.0), s(40.0), s(356.0), s(72.0), if inp.near_redline { 0xff3b5c } else { 0xffffff }, s(22.0), 800, false, DT_CENTER);
    c.seg_bar(
        s(276.0),
        s(84.0),
        s(354.0),
        s(92.0),
        8,
        s(2.0),
        0.0,
        inp.rpm_shown / inp.rpm_top,
        |f| if f >= inp.redline_frac { 0xff2a55 } else { lerp_col(0x37dbff, 0x7895ff, f) },
        0x222a40,
    );
    c.finish()
}

fn render_compact_telemetry(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(370.0).round() as i32, s(172.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_chamfer_box(s(4.0), s(4.0), s(366.0), s(168.0), s(15.0), 0x0a0d17, 0.97);
    c.stroke_chamfer_box(
        s(4.0),
        s(4.0),
        s(366.0),
        s(168.0),
        s(15.0),
        s(1.5),
        |x, _| lerp_col(0xffab35, 0x00dfff, x / w as f32),
        0.92,
    );
    c.text(if inp.pt { "VELOCIDADE" } else { "SPEED" }, s(24.0), s(15.0), s(140.0), s(30.0), 0x91a1b8, s(9.5), 700, false, DT_LEFT);
    c.text(speed_text(inp), s(22.0), s(31.0), s(172.0), s(90.0), 0xffffff, s(47.0), 800, true, DT_LEFT);
    c.text(inp.unit, s(26.0), s(88.0), s(112.0), s(104.0), 0x91a1b8, s(11.5), 700, false, DT_LEFT);
    let g_col = if inp.near_redline && inp.blink { 0xff3b5c } else if inp.cl.gear == GEAR_REVERSE { 0xff4d6d } else { 0xffb13b };
    c.text(if inp.pt { "MARCHA" } else { "GEAR" }, s(212.0), s(17.0), s(278.0), s(33.0), 0x91a1b8, s(9.0), 700, false, DT_CENTER);
    c.text(inp.gear_str(), s(212.0), s(34.0), s(278.0), s(82.0), g_col, s(36.0), 800, false, DT_CENTER);
    c.text("RPM", s(288.0), s(17.0), s(350.0), s(33.0), 0x91a1b8, s(9.0), 700, false, DT_CENTER);
    c.text(inp.rpm_k_str(inp.pt), s(286.0), s(39.0), s(352.0), s(66.0), if inp.near_redline { 0xff3b5c } else { 0xffffff }, s(19.0), 800, false, DT_CENTER);
    c.text("x1000", s(288.0), s(65.0), s(350.0), s(79.0), 0x7788a4, s(8.5), 600, false, DT_CENTER);
    c.ascending_rpm_bars(
        s(23.0),
        s(138.0),
        s(345.0),
        s(7.0),
        s(29.0),
        16,
        s(3.0),
        0.0,
        inp.rpm_shown / inp.rpm_top,
        |f| if f >= inp.redline_frac { 0xff2a48 } else { lerp_col(0xffb13b, 0xff5a35, f) },
        |f| lerp_col(0x182436, 0x3b2636, f),
    );
    c.text(if inp.pt { "TELEMETRIA" } else { "TELEMETRY" }, s(23.0), s(143.0), s(150.0), s(159.0), 0x91a1b8, s(8.8), 700, false, DT_LEFT);
    c.text(format!("{} RPM", inp.rpm_val.round() as u32), s(210.0), s(143.0), s(345.0), s(159.0), 0x00dfff, s(8.8), 700, false, DT_RIGHT);
    c.finish()
}

fn render_luxury_classic(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(370.0).round() as i32, s(210.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(4.0), s(366.0), s(206.0), s(16.0), 0x11100d, 0.96);
    c.stroke_rrect(
        s(4.0),
        s(4.0),
        s(366.0),
        s(206.0),
        s(16.0),
        s(1.6),
        |x, _| lerp_col(0xc7a86a, 0xf1dfb3, x / w as f32),
        0.92,
    );
    let (scx, scy, sr) = (s(114.0), s(104.0), s(78.0));
    let (rcx, rcy, rr) = (s(272.0), s(102.0), s(58.0));
    c.circle(scx, scy, sr, 0x17150f, 0.98);
    c.draw_arc(scx, scy, sr - s(4.8), sr - s(1.0), 225.0, 270.0, (inp.shown_kmh / inp.top_kmh).clamp(0.0, 1.0), |f| lerp_col(0xc7a86a, 0xf1dfb3, f), |_| 0x3f3622, 0.96);
    c.circle(rcx, rcy, rr, 0x17150f, 0.98);
    c.draw_arc(
        rcx,
        rcy,
        rr - s(4.5),
        rr - s(1.0),
        225.0,
        270.0,
        (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0),
        |f| if f >= inp.redline_frac { 0xff4d4d } else { lerp_col(0xc7a86a, 0xf1dfb3, f) },
        |f| if f >= inp.redline_frac { 0x4a201d } else { 0x3f3622 },
        0.96,
    );
    c.text(speed_text(inp), scx - s(54.0), scy - s(24.0), scx + s(54.0), scy + s(20.0), 0xf6ecd6, s(36.0), 700, true, DT_CENTER);
    c.text(inp.unit, scx - s(36.0), scy + s(22.0), scx + s(36.0), scy + s(38.0), 0xc7b98f, s(9.5), 700, false, DT_CENTER);
    c.text("RPM", rcx - s(30.0), rcy - s(26.0), rcx + s(30.0), rcy - s(12.0), 0xc7a86a, s(9.5), 700, false, DT_CENTER);
    c.text(inp.rpm_k_str(inp.pt), rcx - s(36.0), rcy - s(10.0), rcx + s(36.0), rcy + s(16.0), if inp.near_redline { 0xff5a5a } else { 0xf6ecd6 }, s(19.0), 700, true, DT_CENTER);
    c.text("x1000", rcx - s(30.0), rcy + s(16.0), rcx + s(30.0), rcy + s(29.0), 0x9a8c67, s(8.5), 600, false, DT_CENTER);
    // Centered champagne-gold gear badge between the two dials
    let g_col = if inp.near_redline && inp.blink { 0xff4d4d } else { 0xf6ecd6 };
    c.fill_rrect(s(182.0), s(154.0), s(222.0), s(192.0), s(8.0), 0x242015, 0.98);
    c.stroke_rrect(s(182.0), s(154.0), s(222.0), s(192.0), s(8.0), s(1.2), |_, _| 0xc7a86a, 0.92);
    c.text(inp.gear_str(), s(182.0), s(154.0), s(222.0), s(192.0), g_col, s(20.0), 700, false, DT_CENTER);
    c.finish()
}

fn render_minimal_capsule(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(390.0).round() as i32, s(112.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(6.0), s(386.0), s(106.0), s(34.0), 0x0c0b16, 0.95);
    c.stroke_rrect(
        s(4.0),
        s(6.0),
        s(386.0),
        s(106.0),
        s(34.0),
        s(1.5),
        |x, _| lerp_col(0x00e5ff, 0xff2a85, x / w as f32),
        0.9,
    );
    c.text(speed_text(inp), s(24.0), s(14.0), s(134.0), s(74.0), 0xffffff, s(48.0), 800, false, DT_CENTER);
    c.text(inp.unit, s(38.0), s(72.0), s(120.0), s(92.0), 0x8d9ab5, s(11.0), 700, false, DT_CENTER);
    c.line(s(146.0), s(24.0), s(146.0), s(88.0), s(1.0), 0x3b3650, 0.8);
    c.text("RPM", s(162.0), s(18.0), s(266.0), s(34.0), 0x8d9ab5, s(9.5), 700, false, DT_CENTER);
    c.seg_bar(
        s(164.0),
        s(41.0),
        s(264.0),
        s(49.0),
        9,
        s(2.5),
        0.0,
        inp.rpm_shown / inp.rpm_top,
        |f| if f >= inp.redline_frac { 0xff2455 } else { lerp_col(0x00e5ff, 0xff2a85, f) },
        0x302443,
    );
    c.text(inp.rpm_k_str(inp.pt), s(164.0), s(58.0), s(264.0), s(88.0), if inp.near_redline { 0xff3b6b } else { 0xffffff }, s(21.0), 700, false, DT_CENTER);
    let g_col = if inp.near_redline && inp.blink { 0xff2455 } else { 0x00e5ff };
    c.fill_rrect(s(292.0), s(24.0), s(354.0), s(88.0), s(18.0), 0x17132a, 0.96);
    c.stroke_rrect(s(292.0), s(24.0), s(354.0), s(88.0), s(18.0), s(1.2), |_, _| g_col, 0.7);
    c.text(inp.gear_str(), s(294.0), s(26.0), s(352.0), s(86.0), g_col, s(36.0), 800, false, DT_CENTER);
    c.finish()
}

fn render_floating_speed(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(350.0).round() as i32, s(144.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(4.0), s(346.0), s(140.0), s(18.0), 0x0b0a15, 0.95);
    c.stroke_rrect(
        s(4.0),
        s(4.0),
        s(346.0),
        s(140.0),
        s(18.0),
        s(1.3),
        |x, _| lerp_col(0x16dcca, 0x607cff, x / w as f32),
        0.90,
    );
    c.text(speed_text(inp), s(22.0), s(14.0), s(188.0), s(82.0), 0xffffff, s(54.0), 800, false, DT_LEFT);
    c.text(inp.unit, s(26.0), s(80.0), s(110.0), s(98.0), 0x8b9ab7, s(11.5), 700, false, DT_LEFT);
    c.text("RPM", s(222.0), s(16.0), s(328.0), s(32.0), 0x8b9ab7, s(9.5), 700, false, DT_CENTER);
    c.ascending_rpm_bars(
        s(222.0),
        s(82.0),
        s(328.0),
        s(7.0),
        s(36.0),
        10,
        s(4.0),
        0.0,
        inp.rpm_shown / inp.rpm_top,
        |f| if f >= inp.redline_frac { 0xff3b5c } else { lerp_col(0x16dcca, 0x607cff, f) },
        |f| lerp_col(0x172331, 0x26304a, f),
    );
    let g_col = if inp.near_redline && inp.blink { 0xff3b5c } else { 0x16dcca };
    c.fill_rrect(s(148.0), s(92.0), s(198.0), s(130.0), s(9.0), 0x1a1730, 0.98);
    c.stroke_rrect(s(148.0), s(92.0), s(198.0), s(130.0), s(9.0), s(1.1), |_, _| g_col, 0.75);
    c.text(inp.gear_str(), s(148.0), s(92.0), s(198.0), s(130.0), g_col, s(25.0), 800, false, DT_CENTER);
    c.text(format!("{} x1000", inp.rpm_k_str(inp.pt)), s(212.0), s(100.0), s(330.0), s(122.0), 0x9aa9c4, s(11.5), 700, false, DT_RIGHT);
    c.finish()
}

fn render_minimal_panel(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(380.0).round() as i32, s(108.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(4.0), s(376.0), s(104.0), s(14.0), 0x0b0a15, 0.95);
    c.stroke_rrect(
        s(4.0),
        s(4.0),
        s(376.0),
        s(104.0),
        s(14.0),
        s(1.2),
        |x, _| lerp_col(0x29344b, 0x607cff, x / w as f32),
        0.88,
    );
    c.text(speed_text(inp), s(20.0), s(16.0), s(152.0), s(76.0), 0xffffff, s(46.0), 700, false, DT_LEFT);
    c.text(inp.unit, s(24.0), s(74.0), s(104.0), s(92.0), 0x8391ad, s(10.5), 700, false, DT_LEFT);
    c.line(s(164.0), s(18.0), s(164.0), s(90.0), s(1.0), 0x30364a, 0.85);
    for i in 0..9 {
        let x = s(184.0 + i as f32 * 15.0);
        let f = i as f32 / 8.0;
        let col = if (i as f32 / 9.0) < (inp.rpm_shown / inp.rpm_top) {
            if f >= inp.redline_frac { 0xff3b5c } else { lerp_col(0x43cdf2, 0x8795ff, f) }
        } else {
            0x30364a
        };
        c.circle(x, s(40.0), s(3.4), col, 0.96);
    }
    c.text("RPM", s(182.0), s(58.0), s(228.0), s(76.0), 0x8391ad, s(9.5), 700, false, DT_LEFT);
    c.text(inp.rpm_k_str(inp.pt), s(230.0), s(55.0), s(310.0), s(78.0), if inp.near_redline { 0xff3b5c } else { 0xffffff }, s(18.0), 700, false, DT_CENTER);
    let g_col = if inp.near_redline && inp.blink { 0xff3b5c } else { 0x43cdf2 };
    c.fill_rrect(s(320.0), s(20.0), s(360.0), s(86.0), s(9.0), 0x18162a, 0.98);
    c.stroke_rrect(s(320.0), s(20.0), s(360.0), s(86.0), s(9.0), s(1.1), |_, _| g_col, 0.70);
    c.text(inp.gear_str(), s(320.0), s(22.0), s(360.0), s(84.0), g_col, s(30.0), 800, false, DT_CENTER);
    c.finish()
}

fn render_minimal_ring(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(346.0).round() as i32, s(154.0).round() as i32);
    let mut c = Canvas::new(w, h);
    c.fill_rrect(s(4.0), s(4.0), s(342.0), s(150.0), s(17.0), 0x0a0b16, 0.95);
    c.stroke_rrect(
        s(4.0),
        s(4.0),
        s(342.0),
        s(150.0),
        s(17.0),
        s(1.3),
        |x, _| lerp_col(0x00dfff, 0x8795ff, x / w as f32),
        0.92,
    );
    let (cx, cy, r) = (s(84.0), s(80.0), s(62.0));
    c.draw_arc(
        cx,
        cy,
        r - s(5.5),
        r - s(1.0),
        225.0,
        270.0,
        (inp.shown_kmh / inp.top_kmh).clamp(0.0, 1.0),
        |f| lerp_col(0x00dfff, 0x8795ff, f),
        |_| 0x2b2d45,
        0.96,
    );
    c.text(speed_text(inp), cx - s(46.0), cy - s(22.0), cx + s(46.0), cy + s(18.0), 0xffffff, s(34.0), 800, false, DT_CENTER);
    c.text(inp.unit, cx - s(36.0), cy + s(19.0), cx + s(36.0), cy + s(35.0), 0x8795ae, s(9.5), 700, false, DT_CENTER);
    // Gear pill sits cleanly to the right of the speed ring (no overlap!)
    let g_col = if inp.near_redline && inp.blink { 0xff3b5c } else { 0x00dfff };
    c.fill_rrect(s(160.0), s(52.0), s(212.0), s(102.0), s(10.0), 0x1a1730, 0.98);
    c.stroke_rrect(s(160.0), s(52.0), s(212.0), s(102.0), s(10.0), s(1.2), |_, _| g_col, 0.78);
    c.text(inp.gear_str(), s(160.0), s(52.0), s(212.0), s(102.0), g_col, s(26.0), 800, false, DT_CENTER);
    c.text("RPM", s(226.0), s(28.0), s(324.0), s(44.0), 0x8795ae, s(9.5), 700, false, DT_CENTER);
    c.text(inp.rpm_k_str(inp.pt), s(226.0), s(46.0), s(324.0), s(76.0), if inp.near_redline { 0xff3b5c } else { 0xffffff }, s(22.0), 700, false, DT_CENTER);
    c.seg_bar(
        s(232.0),
        s(86.0),
        s(318.0),
        s(94.0),
        9,
        s(2.0),
        0.0,
        inp.rpm_shown / inp.rpm_top,
        |f| if f >= inp.redline_frac { 0xff2a55 } else { lerp_col(0x00dfff, 0x8795ff, f) },
        0x2b2d45,
    );
    c.text("x1000", s(226.0), s(100.0), s(324.0), s(114.0), 0x73809a, s(8.5), 600, false, DT_CENTER);
    c.finish()
}

// ============================================================================
// NEW HTML-CONCEPT VARIANTS (15..=21)
// 15: Vice Neon Arc   16: Leonida Sport TFT   17: RP Compact
// 18: Rockstar Vanilla+   19: Leonida Sunset Pill
// 20: Ocean Drive Art Deco   21: Zero-Clutter Contextual
// ============================================================================

fn headlight_tag(inp: &SpeedoInput<'_>) -> (&'static str, u32) {
    if inp.cl.high_beam {
        (if inp.pt { "ALTO" } else { "HIGH" }, 0x3b82f6)
    } else if inp.cl.lights_auto {
        ("AUTO", 0x3be8d0)
    } else if inp.cl.lights_on {
        (if inp.pt { "BAIXO" } else { "LOW" }, 0x00e676)
    } else {
        ("OFF", 0x5c6478)
    }
}

fn engine_tag(inp: &SpeedoInput<'_>, compact: bool) -> (&'static str, u32) {
    let eh = inp.cl.engine_health;
    if !inp.cl.engine_on {
        ("OFF", 0x6b7280)
    } else if eh < 0.35 {
        let col = if inp.blink { 0xff3b30 } else { 0x802020 };
        (if compact { "!!" } else if inp.pt { "CRÍTICO" } else { "CRIT" }, col)
    } else if eh < 0.65 {
        (if compact { "!" } else if inp.pt { "ATENÇÃO" } else { "WARN" }, 0xffb800)
    } else {
        ("OK", 0x00e676)
    }
}

fn draw_smooth_bar(
    cv: &mut Canvas,
    l: f32,
    t: f32,
    r: f32,
    b: f32,
    frac: f32,
    c0: u32,
    c1: u32,
    trk: u32,
    trk_alpha: f32,
) {
    let rad = ((b - t) * 0.5).max(1.0);
    cv.fill_rrect(l, t, r, b, rad, trk, trk_alpha);
    let f = frac.clamp(0.0, 1.0);
    let fw = (r - l) * f;
    if fw > 1.0 {
        let steps = 16usize;
        let step_w = fw / steps as f32;
        for i in 0..steps {
            let x0 = l + i as f32 * step_w;
            let x1 = (x0 + step_w + 0.6).min(l + fw);
            let t_col = (i as f32 + 0.5) / steps as f32;
            let col = lerp_col(c0, c1, t_col);
            cv.fill_rrect(x0, t, x1, b, if i == 0 || i + 1 == steps { rad } else { 0.0 }, col, 0.96);
        }
    }
}

// STYLE 15: VICE NEON ARCO (Frosted neon card + 180° RPM arc + centered speed/gear + icons + fuel & nitro)
fn render_vice_neon_arc(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(344.0).round() as i32;
    let h = s(244.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_rrect(l, t, r, b, s(24.0), 0x0d0c1a, 0.90);
    cv.glow(w as f32 * 0.5, s(96.0), s(110.0), 0x00f0ff, 0.09);
    cv.stroke_rrect(l, t, r, b, s(24.0), s(1.6), |px, _| lerp_col(0xff2a85, 0x00f0ff, (px / w as f32).clamp(0.0, 1.0)), 0.72);

    // Top turn arrows & hazard flanking the arc
    let (lc, ll, rc, rl, _ec, _el, hc, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x3b3d54);
    draw_turn_arrow(&mut cv, s(38.0), s(30.0), k * 0.85, true, lc, ll);
    draw_hazard_icon(&mut cv, w as f32 * 0.5, s(25.0), k * 0.82, hc, hl);
    draw_turn_arrow(&mut cv, w as f32 - s(38.0), s(30.0), k * 0.85, false, rc, rl);

    // Semicircular 180° neon RPM arc (cyan -> pink -> red)
    let (acx, acy, ar) = (w as f32 * 0.5, s(128.0), s(88.0));
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.draw_arc(
        acx,
        acy,
        ar - s(9.0),
        ar,
        180.0,
        180.0,
        rpm_f,
        |f| if f < 0.70 { lerp_col(0x00f0ff, 0xff2a85, f / 0.70) } else { lerp_col(0xff2a85, 0xff3b30, (f - 0.70) / 0.30) },
        |_| 0x222038,
        0.96,
    );

    // Big centered speed + unit + neon gradient gear pill
    cv.text(format!("{:03}", inp.speed_display.round() as u32), acx - s(76.0), s(56.0), acx + s(76.0), s(106.0), 0xf4f7ff, s(46.0), 800, false, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), acx - s(62.0), s(108.0), acx - s(6.0), s(130.0), 0x8992aa, s(10.0), 700, false, DT_RIGHT);
    let gx0 = acx + s(4.0);
    let gx1 = acx + s(38.0);
    let g_bg = if inp.near_redline && inp.blink { 0xff3b30 } else { 0x00f0ff };
    cv.fill_rrect(gx0, s(108.0), gx1, s(130.0), s(6.0), g_bg, 0.95);
    cv.stroke_rrect(gx0, s(108.0), gx1, s(130.0), s(6.0), s(1.0), |_, _| 0xff2a85, 0.85);
    cv.text(inp.gear_str(), gx0, s(107.0), gx1, s(131.0), 0x080910, s(13.5), 900, false, DT_CENTER);

    // Subtle divider + 3-status icon row (Headlight, Engine, Door)
    cv.line(s(22.0), s(144.0), w as f32 - s(22.0), s(144.0), s(0.8), 0x282940, 0.9);
    let (lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, s(36.0), s(162.0), k * 0.78, lt_col, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(lt_txt, s(50.0), s(153.0), s(106.0), s(171.0), lt_col, s(10.0), 700, false, DT_LEFT);

    let (eng_txt, eng_col) = engine_tag(inp, false);
    draw_engine_icon(&mut cv, s(138.0), s(162.0), k * 0.78, eng_col);
    cv.text(eng_txt, s(153.0), s(153.0), s(218.0), s(171.0), eng_col, s(10.0), 700, false, DT_LEFT);

    let door_col = if dl { dc } else { 0x5c6478 };
    let door_txt = if dl { if inp.pt { "ABERTA" } else { "OPEN" } } else { "OK" };
    draw_door_icon(&mut cv, s(252.0), s(162.0), k * 0.78, door_col, dl);
    cv.text(door_txt, s(266.0), s(153.0), w as f32 - s(20.0), s(171.0), door_col, s(10.0), 700, false, DT_LEFT);

    // Bottom Fuel + Nitro bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_c0 = if low_fuel { 0xff3b30 } else { 0x00f0ff };
    let f_c1 = if low_fuel { 0xff7e5f } else { 0x00e676 };
    draw_fuel_icon(&mut cv, s(30.0), s(192.0), k * 0.80, f_c0);
    draw_smooth_bar(&mut cv, s(46.0), s(189.0), w as f32 - s(60.0), s(195.5), fuel_f, f_c0, f_c1, 0x222536, 0.95);
    cv.text(inp.fuel_pct_str(), w as f32 - s(56.0), s(182.0), w as f32 - s(20.0), s(201.0), if low_fuel { 0xff3b30 } else { 0xf4f7ff }, s(10.5), 700, false, DT_RIGHT);

    let nos_f = inp.nitro_frac();
    let nos_ic = if inp.has_nitro() { 0x38bdf8 } else { 0x4b5368 };
    draw_nitro_icon(&mut cv, s(30.0), s(216.0), k * 0.80, nos_ic);
    draw_smooth_bar(&mut cv, s(46.0), s(213.0), w as f32 - s(60.0), s(219.5), nos_f, 0x00f0ff, 0xa855f7, 0x222536, 0.95);
    cv.text(inp.nitro_pct_str(), w as f32 - s(56.0), s(206.0), w as f32 - s(20.0), s(225.0), if inp.has_nitro() { 0x7dd3fc } else { 0x5c6478 }, s(10.5), 700, false, DT_RIGHT);

    cv.finish()
}

// STYLE 16: LEONIDA SPORT TFT (Wide digital cluster + 20 skewed RPM segments + 3-col telemetry)
fn render_leonida_sport_tft(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(476.0).round() as i32;
    let h = s(146.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_rrect(l, t, r, b, s(16.0), 0x0b0e18, 0.94);
    cv.stroke_rrect(l, t, r, b, s(16.0), s(1.4), |_, _| 0x00f0ff, 0.48);

    // Top 20 skewed RPM segments (0..12 cyan, 12..16 amber, 16..20 red)
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.seg_bar(
        s(24.0),
        s(18.0),
        w as f32 - s(24.0),
        s(31.0),
        20,
        s(3.5),
        s(4.0),
        rpm_f,
        |f| if f >= 0.80 { 0xff3b30 } else if f >= 0.60 { 0xffb800 } else { 0x00f0ff },
        0x1d2336,
    );

    // Column dividers
    cv.line(s(146.0), s(44.0), s(146.0), b - s(16.0), s(0.8), 0x262c40, 0.9);
    cv.line(s(328.0), s(44.0), s(328.0), b - s(16.0), s(0.8), 0x262c40, 0.9);

    // Left column: Turns + Headlight + Door
    let (lc, ll, rc, rl, _ec, _el, hc, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x3b4156);
    draw_turn_arrow(&mut cv, s(32.0), s(56.0), k * 0.78, true, lc, ll);
    draw_hazard_icon(&mut cv, s(66.0), s(56.0), k * 0.78, hc, hl);
    draw_turn_arrow(&mut cv, s(100.0), s(56.0), k * 0.78, false, rc, rl);

    let (lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, s(32.0), s(82.0), k * 0.74, lt_col, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(lt_txt, s(48.0), s(74.0), s(138.0), s(91.0), lt_col, s(10.0), 700, false, DT_LEFT);

    let door_col = if dl { dc } else { 0x5c6478 };
    let door_txt = if dl { if inp.pt { "ABERTA" } else { "OPEN" } } else if inp.pt { "PORTAS" } else { "DOORS" };
    draw_door_icon(&mut cv, s(32.0), s(106.0), k * 0.74, door_col, dl);
    cv.text(door_txt, s(48.0), s(98.0), s(138.0), s(115.0), door_col, s(9.5), 700, false, DT_LEFT);

    // Center column: Big italic speed + RPM text + tall cyan gear box
    cv.text(format!("{:03}", inp.speed_display.round() as u32), s(152.0), s(44.0), s(262.0), s(94.0), 0xf4f7ff, s(44.0), 900, true, DT_RIGHT);
    cv.text(format!("{} RPM", inp.rpm_val.round() as u32), s(152.0), s(94.0), s(262.0), s(112.0), 0x00f0ff, s(10.5), 700, false, DT_RIGHT);

    let (gl, gt, gr, gb) = (s(272.0), s(52.0), s(318.0), s(108.0));
    let g_col = if inp.near_redline && inp.blink { 0xff3b30 } else { 0x00f0ff };
    cv.fill_rrect(gl, gt, gr, gb, s(10.0), g_col, 0.14);
    cv.stroke_rrect(gl, gt, gr, gb, s(10.0), s(1.8), |_, _| g_col, 0.92);
    cv.text(inp.gear_str(), gl, gt, gr, gb, g_col, s(28.0), 900, false, DT_CENTER);

    // Right column: Engine status + Fuel bar + Nitro bar
    let (eng_txt, eng_col) = engine_tag(inp, false);
    draw_engine_icon(&mut cv, s(348.0), s(56.0), k * 0.78, eng_col);
    cv.text(eng_txt, s(364.0), s(47.0), w as f32 - s(16.0), s(65.0), eng_col, s(10.5), 700, false, DT_LEFT);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_c0 = if low_fuel { 0xff3b30 } else { 0x00f0ff };
    let f_c1 = if low_fuel { 0xff7e5f } else { 0x00e676 };
    draw_fuel_icon(&mut cv, s(348.0), s(84.0), k * 0.75, f_c0);
    draw_smooth_bar(&mut cv, s(362.0), s(81.0), w as f32 - s(52.0), s(87.0), fuel_f, f_c0, f_c1, 0x20263a, 0.95);
    cv.text(inp.fuel_pct_str(), w as f32 - s(50.0), s(75.0), w as f32 - s(16.0), s(93.0), if low_fuel { 0xff3b30 } else { 0xf4f7ff }, s(10.0), 700, false, DT_RIGHT);

    let nos_f = inp.nitro_frac();
    let nos_ic = if inp.has_nitro() { 0x38bdf8 } else { 0x4b5368 };
    draw_nitro_icon(&mut cv, s(348.0), s(112.0), k * 0.75, nos_ic);
    draw_smooth_bar(&mut cv, s(362.0), s(109.0), w as f32 - s(52.0), s(115.0), nos_f, 0x00f0ff, 0xa855f7, 0x20263a, 0.95);
    cv.text(inp.nitro_short_str(), w as f32 - s(50.0), s(103.0), w as f32 - s(16.0), s(121.0), if inp.has_nitro() { 0x7dd3fc } else { 0x5c6478 }, s(10.0), 700, false, DT_RIGHT);

    cv.finish()
}

// STYLE 17: RP COMPACT (Compact block + pink M:gear badge + RPM bar + 3-cell status grid + fuel & nitro)
fn render_rp_compact(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(340.0).round() as i32;
    let h = s(216.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_rrect(l, t, r, b, s(14.0), 0x0c0e14, 0.90);
    cv.stroke_rrect(l, t, r, b, s(14.0), s(1.1), |_, _| 0x353b50, 0.85);

    // Top row: turns left, speed+unit center, pink M:gear badge right
    let (lc, ll, rc, rl, _ec, _el, hc, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x3a3e52);
    draw_turn_arrow(&mut cv, s(28.0), s(34.0), k * 0.78, true, lc, ll);
    draw_hazard_icon(&mut cv, s(54.0), s(34.0), k * 0.76, hc, hl);
    draw_turn_arrow(&mut cv, s(80.0), s(34.0), k * 0.78, false, rc, rl);

    cv.text(format!("{:03}", inp.speed_display.round() as u32), s(96.0), s(14.0), s(188.0), s(54.0), 0xf4f7ff, s(34.0), 800, false, DT_RIGHT);
    cv.text(inp.unit.to_uppercase(), s(192.0), s(32.0), s(240.0), s(48.0), 0x7e879c, s(9.5), 700, false, DT_LEFT);

    let (gl, gt, gr, gb) = (w as f32 - s(76.0), s(20.0), w as f32 - s(20.0), s(48.0));
    let g_col = if inp.near_redline && inp.blink { 0xff3b30 } else { 0xff2a85 };
    cv.fill_rrect(gl, gt, gr, gb, s(8.0), g_col, 0.18);
    cv.stroke_rrect(gl, gt, gr, gb, s(8.0), s(1.2), |_, _| g_col, 0.92);
    let g_lbl = format!("{}: {}", if inp.pt { "M" } else { "G" }, inp.gear_str());
    cv.text(g_lbl, gl, gt, gr, gb, g_col, s(13.0), 800, false, DT_CENTER);

    // RPM label + full-width gradient bar
    cv.text("RPM", s(20.0), s(60.0), s(80.0), s(74.0), 0x7e879c, s(9.5), 700, false, DT_LEFT);
    cv.text(format!("{} / {}", inp.rpm_val.round() as u32, inp.rpm_top.round() as u32), s(120.0), s(60.0), w as f32 - s(20.0), s(74.0), 0x9ca6bd, s(9.5), 700, false, DT_RIGHT);
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    draw_smooth_bar(&mut cv, s(20.0), s(78.0), w as f32 - s(20.0), s(85.0), rpm_f, 0x00f0ff, 0xff2a85, 0x1e2232, 0.95);

    // 3-cell dark-glass status grid
    let gap = s(8.0);
    let cell_w = (w as f32 - s(40.0) - gap * 2.0) / 3.0;
    let (cy0, cy1) = (s(96.0), s(144.0));
    for i in 0..3 {
        let cx0 = s(20.0) + i as f32 * (cell_w + gap);
        let cx1 = cx0 + cell_w;
        cv.fill_rrect(cx0, cy0, cx1, cy1, s(8.0), 0x161a26, 0.92);
        cv.stroke_rrect(cx0, cy0, cx1, cy1, s(8.0), s(0.9), |_, _| 0x262c3f, 0.9);
        let midx = (cx0 + cx1) * 0.5;
        match i {
            0 => {
                let (txt, col) = headlight_tag(inp);
                draw_headlight_icon(&mut cv, midx, cy0 + s(15.0), k * 0.78, col, inp.cl.high_beam, inp.cl.lights_auto);
                cv.text(txt, cx0, cy0 + s(27.0), cx1, cy1 - s(3.0), col, s(9.5), 700, false, DT_CENTER);
            }
            1 => {
                let (txt, col) = engine_tag(inp, false);
                draw_engine_icon(&mut cv, midx, cy0 + s(15.0), k * 0.78, col);
                cv.text(txt, cx0, cy0 + s(27.0), cx1, cy1 - s(3.0), col, s(9.5), 700, false, DT_CENTER);
            }
            _ => {
                let col = if dl { dc } else { 0x6b748c };
                let txt = if dl { if inp.pt { "ABERTA" } else { "OPEN" } } else if inp.pt { "FECHADA" } else { "CLOSED" };
                draw_door_icon(&mut cv, midx, cy0 + s(15.0), k * 0.78, col, dl);
                cv.text(txt, cx0, cy0 + s(27.0), cx1, cy1 - s(3.0), col, s(9.0), 700, false, DT_CENTER);
            }
        }
    }

    // Bottom Fuel + Nitro bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_c0 = if low_fuel { 0xff3b30 } else { 0x00f0ff };
    let f_c1 = if low_fuel { 0xff7e5f } else { 0x00e676 };
    draw_fuel_icon(&mut cv, s(28.0), s(166.0), k * 0.78, f_c0);
    draw_smooth_bar(&mut cv, s(44.0), s(163.0), w as f32 - s(60.0), s(169.0), fuel_f, f_c0, f_c1, 0x1e2232, 0.95);
    cv.text(inp.fuel_pct_str(), w as f32 - s(56.0), s(157.0), w as f32 - s(20.0), s(175.0), if low_fuel { 0xff3b30 } else { 0xf4f7ff }, s(10.5), 700, false, DT_RIGHT);

    let nos_f = inp.nitro_frac();
    let nos_ic = if inp.has_nitro() { 0x38bdf8 } else { 0x4b5368 };
    draw_nitro_icon(&mut cv, s(28.0), s(190.0), k * 0.78, nos_ic);
    draw_smooth_bar(&mut cv, s(44.0), s(187.0), w as f32 - s(60.0), s(193.0), nos_f, 0x00f0ff, 0xa855f7, 0x1e2232, 0.95);
    cv.text(inp.nitro_pct_str(), w as f32 - s(56.0), s(181.0), w as f32 - s(20.0), s(199.0), if inp.has_nitro() { 0x7dd3fc } else { 0x5c6478 }, s(10.5), 700, false, DT_RIGHT);

    cv.finish()
}

// STYLE 18: ROCKSTAR VANILLA+ (Ultra-clean frameless dark-tint HUD + hairline RPM/NOS + compact status row)
fn render_rockstar_vanilla(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(370.0).round() as i32;
    let h = s(122.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    // Subtle soft dark backdrop for readability over bright daylight sky (no harsh frame border)
    cv.fill_rrect(s(4.0), s(4.0), w as f32 - s(4.0), h as f32 - s(4.0), s(16.0), 0x0a0c14, 0.56);

    // Top row: huge crisp speed + KM/H left, frosted pill gear badge right
    cv.text(format!("{:03}", inp.speed_display.round() as u32), s(18.0), s(10.0), s(114.0), s(62.0), 0xf8fafc, s(46.0), 700, false, DT_LEFT);
    cv.text(inp.unit.to_uppercase(), s(104.0), s(38.0), s(166.0), s(56.0), 0xcbd5e1, s(10.0), 700, false, DT_LEFT);

    let (gl, gt, gr, gb) = (w as f32 - s(58.0), s(20.0), w as f32 - s(18.0), s(48.0));
    let g_col = if inp.near_redline && inp.blink { 0xf87171 } else { 0xf8fafc };
    cv.fill_rrect(gl, gt, gr, gb, s(14.0), 0xffffff, 0.18);
    cv.text(inp.gear_str(), gl, gt, gr, gb, g_col, s(15.0), 800, false, DT_CENTER);

    // 2.5px Hairline RPM bar + slim 2px Nitro hairline underneath
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let rpm_col = if rpm_f > 0.82 { 0xf87171 } else if rpm_f > 0.65 { 0xff7e5f } else { 0xf8fafc };
    draw_smooth_bar(&mut cv, s(18.0), s(68.0), w as f32 - s(18.0), s(71.0), rpm_f, rpm_col, rpm_col, 0xffffff, 0.20);
    let nos_f = inp.nitro_frac();
    draw_smooth_bar(&mut cv, s(18.0), s(75.0), w as f32 - s(18.0), s(77.5), nos_f, 0x38bdf8, 0xa855f7, 0xffffff, 0.14);

    // Compact bottom status row: turns/hazard, headlight, engine, door, fuel %, nitro %
    let (lc, ll, rc, rl, _ec, _el, hc, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x64748b);
    let ry = s(98.0);
    draw_turn_arrow(&mut cv, s(26.0), ry, k * 0.66, true, lc, ll);
    draw_hazard_icon(&mut cv, s(47.0), ry, k * 0.66, hc, hl);
    draw_turn_arrow(&mut cv, s(68.0), ry, k * 0.66, false, rc, rl);

    let (lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, s(98.0), ry, k * 0.66, lt_col, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(lt_txt, s(109.0), ry - s(9.0), s(152.0), ry + s(9.0), lt_col, s(9.0), 700, false, DT_LEFT);

    let (eng_txt, eng_col) = engine_tag(inp, true);
    draw_engine_icon(&mut cv, s(166.0), ry, k * 0.66, eng_col);
    cv.text(eng_txt, s(178.0), ry - s(9.0), s(204.0), ry + s(9.0), eng_col, s(9.0), 700, false, DT_LEFT);

    draw_door_icon(&mut cv, s(216.0), ry, k * 0.66, if dl { dc } else { 0xdbe4f0 }, dl);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel && inp.blink { 0xf87171 } else if low_fuel { 0x993333 } else { 0xf8fafc };
    draw_fuel_icon(&mut cv, s(246.0), ry, k * 0.66, f_col);
    cv.text(inp.fuel_pct_str(), s(255.0), ry - s(9.0), s(296.0), ry + s(9.0), f_col, s(9.5), 700, false, DT_RIGHT);

    let n_col = if inp.has_nitro() { 0x7dd3fc } else { 0x64748b };
    draw_nitro_icon(&mut cv, s(312.0), ry, k * 0.66, n_col);
    cv.text(inp.nitro_short_str(), s(320.0), ry - s(9.0), w as f32 - s(16.0), ry + s(9.0), n_col, s(9.5), 700, false, DT_RIGHT);

    cv.finish()
}

// STYLE 19: LEONIDA SUNSET PILL (Sleek horizontal floating capsule + bottom sunset RPM hairline + Nitro)
fn render_leonida_sunset_pill(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(558.0).round() as i32;
    let h = s(64.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(4.0), s(4.0), w as f32 - s(4.0), h as f32 - s(4.0));
    let rad = (b - t) * 0.5;
    cv.fill_rrect(l, t, r, b, rad, 0x0e0e18, 0.84);
    cv.stroke_rrect(l, t, r, b, rad, s(1.2), |px, _| lerp_col(0x3be8d0, 0xffaf91, (px / w as f32).clamp(0.0, 1.0)), 0.52);

    let cy = s(30.0);
    // Vertical hairlines separating the 4 compact sections
    for dx in [104.0, 188.0, 336.0] {
        cv.line(s(dx), s(16.0), s(dx), s(44.0), s(0.8), 0x323447, 0.9);
    }

    // Sec 1: Turns & Hazard
    let (lc, ll, rc, rl, _ec, _el, hc, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x52586c);
    draw_turn_arrow(&mut cv, s(32.0), cy, k * 0.72, true, lc, ll);
    draw_hazard_icon(&mut cv, s(56.0), cy, k * 0.72, hc, hl);
    draw_turn_arrow(&mut cv, s(80.0), cy, k * 0.72, false, rc, rl);

    // Sec 2: Headlights
    let (lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, s(124.0), cy, k * 0.72, lt_col, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(lt_txt, s(137.0), cy - s(10.0), s(182.0), cy + s(10.0), lt_col, s(9.5), 700, false, DT_LEFT);

    // Sec 3: Speed + KM/H + Teal Gear pill
    cv.text(format!("{:03}", inp.speed_display.round() as u32), s(194.0), s(11.0), s(256.0), s(48.0), 0xf8fafc, s(28.0), 800, false, DT_RIGHT);
    cv.text(inp.unit.to_uppercase(), s(258.0), s(24.0), s(294.0), s(42.0), 0x9aa4b8, s(8.5), 700, false, DT_LEFT);
    let (gl, gt, gr, gb) = (s(297.0), s(18.0), s(326.0), s(42.0));
    let g_col = if inp.near_redline && inp.blink { 0xf87171 } else { 0x3be8d0 };
    cv.fill_rrect(gl, gt, gr, gb, s(12.0), g_col, 0.18);
    cv.text(inp.gear_str(), gl, gt, gr, gb, g_col, s(13.0), 800, false, DT_CENTER);

    // Sec 4: Engine + Door + Fuel % + Nitro %
    let (eng_txt, eng_col) = engine_tag(inp, true);
    draw_engine_icon(&mut cv, s(354.0), cy, k * 0.72, eng_col);
    cv.text(eng_txt, s(366.0), cy - s(10.0), s(392.0), cy + s(10.0), eng_col, s(9.5), 700, false, DT_LEFT);
    draw_door_icon(&mut cv, s(404.0), cy, k * 0.72, if dl { dc } else { 0xd8e0ee }, dl);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel && inp.blink { 0xf87171 } else if low_fuel { 0x993333 } else { 0xf8fafc };
    draw_fuel_icon(&mut cv, s(430.0), cy, k * 0.72, f_col);
    cv.text(inp.fuel_pct_str(), s(440.0), cy - s(10.0), s(480.0), cy + s(10.0), f_col, s(9.5), 700, false, DT_RIGHT);

    let n_col = if inp.has_nitro() { 0x7dd3fc } else { 0x64748b };
    draw_nitro_icon(&mut cv, s(496.0), cy, k * 0.72, n_col);
    cv.text(inp.nitro_short_str(), s(504.0), cy - s(10.0), w as f32 - s(20.0), cy + s(10.0), n_col, s(9.5), 700, false, DT_RIGHT);

    // Bottom 3px Sunset Gradient RPM bar (left 72%) + Electric Nitro bar (right 26%)
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let split = s(406.0);
    draw_smooth_bar(&mut cv, s(34.0), b - s(5.0), split - s(6.0), b - s(1.5), rpm_f, 0x3be8d0, 0xff4b91, 0x242636, 0.75);
    draw_smooth_bar(&mut cv, split + s(6.0), b - s(5.0), w as f32 - s(34.0), b - s(1.5), inp.nitro_frac(), 0x38bdf8, 0xa855f7, 0x242636, 0.75);

    cv.finish()
}

// STYLE 20: OCEAN DRIVE ART DECO (Geometric Miami glass + teal left & coral right edge bars + gold gear + Nitro)
fn render_ocean_drive_deco(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(318.0).round() as i32;
    let h = s(170.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(6.0), s(6.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_rrect(l, t, r, b, s(10.0), 0x0c0f18, 0.80);
    // Signature Miami Art Deco accent side bars: Teal left, Coral right
    cv.fill_rrect(l, t + s(4.0), l + s(3.0), b - s(4.0), s(1.5), 0x3be8d0, 0.96);
    cv.fill_rrect(r - s(3.0), t + s(4.0), r, b - s(4.0), s(1.5), 0xff7e5f, 0.96);

    // Top row: refined light-weight speed + KM/H left, gold underlined M gear right
    cv.text(format!("{:03}", inp.speed_display.round() as u32), s(22.0), s(14.0), s(112.0), s(60.0), 0xf8fafc, s(42.0), 300, false, DT_LEFT);
    cv.text(inp.unit.to_uppercase(), s(102.0), s(38.0), s(164.0), s(54.0), 0xa8b4c8, s(9.5), 600, false, DT_LEFT);

    let g_col = if inp.near_redline && inp.blink { 0xf87171 } else { 0xffd166 };
    let g_lbl = format!("{} {}", if inp.pt { "M" } else { "G" }, inp.gear_str());
    cv.text(g_lbl, w as f32 - s(80.0), s(24.0), w as f32 - s(22.0), s(52.0), g_col, s(18.0), 700, false, DT_RIGHT);
    cv.line(w as f32 - s(64.0), s(54.0), w as f32 - s(22.0), s(54.0), s(1.0), g_col, 0.92);

    // Three clean hairline bars: RPM, COMB & NITRO
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let rpm_col = if rpm_f > 0.82 { 0xf87171 } else if rpm_f > 0.65 { 0xff7e5f } else { 0xf8fafc };
    cv.text("RPM", s(22.0), s(65.0), s(62.0), s(80.0), 0xa8b4c8, s(9.0), 600, false, DT_LEFT);
    draw_smooth_bar(&mut cv, s(66.0), s(71.0), w as f32 - s(22.0), s(74.5), rpm_f, rpm_col, rpm_col, 0x2d3448, 0.85);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xf87171 } else { 0x3be8d0 };
    cv.text(if inp.pt { "COMB" } else { "FUEL" }, s(22.0), s(84.0), s(62.0), s(99.0), 0xa8b4c8, s(9.0), 600, false, DT_LEFT);
    draw_smooth_bar(&mut cv, s(66.0), s(90.0), w as f32 - s(60.0), s(93.5), fuel_f, f_col, f_col, 0x2d3448, 0.85);
    cv.text(inp.fuel_pct_str(), w as f32 - s(56.0), s(83.0), w as f32 - s(22.0), s(100.0), if low_fuel { 0xf87171 } else { 0xe2e8f0 }, s(9.5), 700, false, DT_RIGHT);

    let nos_c = if inp.has_nitro() { 0x38bdf8 } else { 0x64748b };
    cv.text("NITRO", s(22.0), s(103.0), s(62.0), s(118.0), if inp.has_nitro() { 0xbae6fd } else { 0x7c8696 }, s(9.0), 600, false, DT_LEFT);
    draw_smooth_bar(&mut cv, s(66.0), s(109.0), w as f32 - s(60.0), s(112.5), inp.nitro_frac(), 0x38bdf8, 0xa855f7, 0x2d3448, 0.85);
    cv.text(inp.nitro_short_str(), w as f32 - s(56.0), s(102.0), w as f32 - s(22.0), s(119.0), nos_c, s(9.5), 700, false, DT_RIGHT);

    // Bottom icon bar
    cv.line(s(22.0), s(126.0), w as f32 - s(22.0), s(126.0), s(0.8), 0x293044, 0.9);
    let (lc, ll, rc, rl, _ec, _el, hc, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x525c72);
    let ry = s(144.0);
    draw_turn_arrow(&mut cv, s(32.0), ry, k * 0.72, true, lc, ll);
    draw_hazard_icon(&mut cv, s(54.0), ry, k * 0.72, hc, hl);
    draw_turn_arrow(&mut cv, s(76.0), ry, k * 0.72, false, rc, rl);

    let (lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, s(126.0), ry, k * 0.72, lt_col, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(lt_txt, s(139.0), ry - s(9.0), s(192.0), ry + s(9.0), lt_col, s(9.0), 700, false, DT_LEFT);

    let (eng_txt, eng_col) = engine_tag(inp, true);
    draw_engine_icon(&mut cv, s(212.0), ry, k * 0.72, eng_col);
    cv.text(eng_txt, s(224.0), ry - s(9.0), s(258.0), ry + s(9.0), eng_col, s(9.0), 700, false, DT_LEFT);

    draw_door_icon(&mut cv, w as f32 - s(30.0), ry, k * 0.72, if dl { dc } else { 0xd8e0ee }, dl);

    cv.finish()
}

// STYLE 21: ZERO-CLUTTER CONTEXTUAL (Minimal permanent core + dynamic top alert chips + Nitro)
fn render_zero_clutter_ctx(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(352.0).round() as i32;
    let h = s(104.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    // Collect contextual alert chips (ONLY shown when active!)
    let mut chips: Vec<(&str, u32)> = Vec::new();
    if inp.cl.hazards {
        if inp.blink {
            chips.push((if inp.pt { "▲ ALERTA" } else { "▲ HAZARD" }, 0xf87171));
        }
    } else if inp.cl.ind_left {
        if inp.blink {
            chips.push((if inp.pt { "◀ ESQ" } else { "◀ LEFT" }, 0x4ade80));
        }
    } else if inp.cl.ind_right {
        if inp.blink {
            chips.push((if inp.pt { "DIR ▶" } else { "RIGHT ▶" }, 0x4ade80));
        }
    }
    if inp.cl.high_beam {
        chips.push((if inp.pt { "ALTO" } else { "HIGH" }, 0x60a5fa));
    }
    if inp.cl.door_open {
        chips.push((if inp.pt { "PORTA" } else { "DOOR" }, 0xfbbf24));
    }
    if !inp.cl.engine_on || inp.cl.engine_health < 0.65 {
        let col = if !inp.cl.engine_on || inp.cl.engine_health < 0.35 { 0xf87171 } else { 0xfbbf24 };
        chips.push((if inp.pt { "MOTOR !" } else { "ENG !" }, col));
    }
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    if low_fuel {
        chips.push((if inp.pt { "COMB." } else { "FUEL" }, 0xf87171));
    }

    // Draw active chips right-aligned above the core pill (max 3 chips fit cleanly)
    let mut rx = w as f32 - s(8.0);
    for (lbl, col) in chips.into_iter().take(3) {
        let cw = s(22.0 + lbl.chars().count() as f32 * 6.4);
        let cx0 = (rx - cw).max(s(8.0));
        cv.fill_rrect(cx0, s(6.0), rx, s(28.0), s(11.0), 0x0c0e16, 0.84);
        cv.stroke_rrect(cx0, s(6.0), rx, s(28.0), s(11.0), s(1.0), |_, _| col, 0.72);
        cv.text(lbl, cx0, s(6.0), rx, s(28.0), col, s(9.5), 700, false, DT_CENTER);
        rx = cx0 - s(6.0);
        if rx < s(54.0) {
            break;
        }
    }

    // Permanent ultra-compact core capsule
    let (cl, ct, cr, cb) = (s(8.0), s(36.0), w as f32 - s(8.0), h as f32 - s(6.0));
    cv.fill_rrect(cl, ct, cr, cb, s(14.0), 0x0c0e16, 0.74);
    cv.stroke_rrect(cl, ct, cr, cb, s(14.0), s(0.9), |_, _| 0x333a4e, 0.70);

    cv.text(format!("{:03}", inp.speed_display.round() as u32), cl + s(12.0), ct + s(8.0), cl + s(92.0), cb - s(8.0), 0xf8fafc, s(34.0), 700, false, DT_LEFT);
    cv.text(inp.unit.to_uppercase(), cl + s(82.0), ct + s(30.0), cl + s(130.0), cb - s(10.0), 0xa0aec0, s(8.5), 700, false, DT_LEFT);

    // Right meta column: M:4 + mini headlight + fuel % + nitro % over RPM & Nitro hairlines
    let mx0 = cl + s(136.0);
    let mx1 = cr - s(12.0);
    let g_col = if inp.near_redline && inp.blink { 0xf87171 } else { 0x3be8d0 };
    cv.text(format!("{}: {}", if inp.pt { "M" } else { "G" }, inp.gear_str()), mx0, ct + s(9.0), mx0 + s(36.0), ct + s(29.0), g_col, s(11.0), 800, false, DT_LEFT);

    let (_lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, mx0 + s(48.0), ct + s(19.0), k * 0.64, lt_col, inp.cl.high_beam, inp.cl.lights_auto);

    let f_col = if low_fuel { 0xf87171 } else { 0xf8fafc };
    draw_fuel_icon(&mut cv, mx0 + s(78.0), ct + s(19.0), k * 0.64, f_col);
    cv.text(inp.fuel_pct_str(), mx0 + s(86.0), ct + s(9.0), mx0 + s(124.0), ct + s(29.0), f_col, s(9.5), 700, false, DT_RIGHT);

    let n_col = if inp.has_nitro() { 0x7dd3fc } else { 0x64748b };
    draw_nitro_icon(&mut cv, mx0 + s(140.0), ct + s(19.0), k * 0.64, n_col);
    cv.text(inp.nitro_short_str(), mx0 + s(148.0), ct + s(9.0), mx1, ct + s(29.0), n_col, s(9.5), 700, false, DT_RIGHT);

    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let rpm_col = if rpm_f > 0.82 { 0xf87171 } else if rpm_f > 0.65 { 0xff7e5f } else { 0xf8fafc };
    draw_smooth_bar(&mut cv, mx0, ct + s(36.0), mx1, ct + s(39.5), rpm_f, rpm_col, rpm_col, 0x2d3448, 0.85);
    draw_smooth_bar(&mut cv, mx0, ct + s(45.0), mx1, ct + s(48.0), inp.nitro_frac(), 0x38bdf8, 0xa855f7, 0x2d3448, 0.85);

    cv.finish()
}

// ============================================================================
// Shared automotive SDF & vector helpers for Concepts 1..8 (styles 22..29)
// ============================================================================

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.001 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Signed distance to a symmetric trapezoid/winged bar (narrower at top when `top_inset > 0`).
#[inline]
fn sdf_trapezoid(px: f32, py: f32, cx: f32, cy: f32, hw_top: f32, hw_bot: f32, hh: f32, rad: f32) -> f32 {
    let x = (px - cx).abs();
    let y = py - cy;
    let ty = ((y + hh) / (2.0 * hh).max(1.0)).clamp(0.0, 1.0);
    let hw = hw_top + (hw_bot - hw_top) * ty;
    let qx = x - (hw - rad).max(0.0);
    let qy = y.abs() - (hh - rad).max(0.0);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
}

/// Smooth union of a central gauge dome and tapered horizontal wings — the classic automotive binnacle.
#[inline]
#[allow(clippy::too_many_arguments)]
fn sdf_winged_shell(
    px: f32,
    py: f32,
    cx: f32,
    wing_cy: f32,
    hw_top: f32,
    hw_bot: f32,
    wing_hh: f32,
    wing_rad: f32,
    dome_cy: f32,
    dome_r: f32,
    blend_k: f32,
) -> f32 {
    let d_wing = sdf_trapezoid(px, py, cx, wing_cy, hw_top, hw_bot, wing_hh, wing_rad);
    let d_dome = (px - cx).hypot(py - dome_cy) - dome_r;
    smin(d_wing, d_dome, blend_k)
}

impl Canvas {
    fn fill_sdf(
        &mut self,
        sdf: impl Fn(f32, f32) -> f32,
        col_fn: impl Fn(i32, i32) -> u32,
        alpha: f32,
    ) {
        for y in 0..self.h {
            let py = y as f32 + 0.5;
            for x in 0..self.w {
                let px = x as f32 + 0.5;
                let d = sdf(px, py);
                let cov = (0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col_fn(x, y), cov);
                }
            }
        }
    }

    fn stroke_sdf(
        &mut self,
        sdf: impl Fn(f32, f32) -> f32,
        thickness: f32,
        col_fn: impl Fn(f32, f32) -> u32,
        alpha: f32,
    ) {
        let half = (thickness * 0.5).max(0.5);
        for y in 0..self.h {
            let py = y as f32 + 0.5;
            for x in 0..self.w {
                let px = x as f32 + 0.5;
                let d = sdf(px, py).abs();
                if d > half + 1.5 {
                    continue;
                }
                let cov = (half + 0.5 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.001 {
                    self.blend_px(x, y, col_fn(px, py), cov);
                }
            }
        }
    }

    fn glow_sdf(
        &mut self,
        sdf: impl Fn(f32, f32) -> f32,
        spread: f32,
        col_fn: impl Fn(f32, f32) -> u32,
        peak_alpha: f32,
    ) {
        for y in 0..self.h {
            let py = y as f32 + 0.5;
            for x in 0..self.w {
                let px = x as f32 + 0.5;
                let d = sdf(px, py).abs();
                if d >= spread {
                    continue;
                }
                let g = (1.0 - d / spread).clamp(0.0, 1.0);
                self.blend_px(x, y, col_fn(px, py), g * g * peak_alpha);
            }
        }
    }
}

/// Subtle diagonal carbon-fiber weave tint for sporty clusters.
#[inline]
fn carbon_px(x: i32, y: i32, base: u32, hi: u32) -> u32 {
    if ((x + y) & 3) == 0 || ((x - y) & 7) == 0 { hi } else { base }
}

/// Draws a curved segmented RPM bar along an arc (`start_deg` sweeping clockwise `sweep_deg`).
#[allow(clippy::too_many_arguments)]
fn draw_curved_rpm_segments(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    r_in: f32,
    r_out: f32,
    start_deg: f32,
    sweep_deg: f32,
    segs: usize,
    gap_deg: f32,
    fill_frac: f32,
    col_on: impl Fn(f32) -> u32,
    col_off: impl Fn(f32) -> u32,
    alpha_on: f32,
    alpha_off: f32,
) {
    let n = segs.max(1) as f32;
    let step = sweep_deg / n;
    let x0 = ((cx - r_out).floor() as i32 - 2).max(0);
    let x1 = ((cx + r_out).ceil() as i32 + 2).min(cv.w - 1);
    let y0 = ((cy - r_out).floor() as i32 - 2).max(0);
    let y1 = ((cy + r_out).ceil() as i32 + 2).min(cv.h - 1);
    let fill_frac = fill_frac.clamp(0.0, 1.0);
    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        let dy = cy - py;
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let dx = px - cx;
            let r = dx.hypot(dy);
            if r < r_in - 1.5 || r > r_out + 1.5 {
                continue;
            }
            let band = ((r - r_in + 0.5).min(r_out - r + 0.5)).clamp(0.0, 1.0);
            if band <= 0.001 {
                continue;
            }
            let mut deg = dy.atan2(dx).to_degrees();
            if deg < 0.0 {
                deg += 360.0;
            }
            let mut off = start_deg - deg;
            while off < 0.0 {
                off += 360.0;
            }
            while off >= 360.0 {
                off -= 360.0;
            }
            if off > sweep_deg {
                continue;
            }
            let seg_idx = (off / step).floor();
            let seg_local = off - seg_idx * step;
            let edge_gap = gap_deg * 0.5;
            if seg_local < edge_gap || seg_local > step - edge_gap {
                continue;
            }
            let f = ((seg_idx + 0.5) / n).clamp(0.0, 1.0);
            let lit = fill_frac > 0.005 && (seg_idx / n) < fill_frac;
            let (col, a) = if lit { (col_on(f), alpha_on) } else { (col_off(f), alpha_off) };
            cv.blend_px(x, y, col, band * a);
        }
    }
}

/// Draws major/minor radial ticks and `0..=max_k` labels around a circular or arched tachometer.
#[allow(clippy::too_many_arguments)]
fn draw_rpm_ticks_and_nums(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    r_tick_in: f32,
    r_tick_out: f32,
    r_num: f32,
    start_deg: f32,
    sweep_deg: f32,
    max_k: i32,
    redline_k: i32,
    tick_col: u32,
    red_col: u32,
    num_col: u32,
    font_px: f32,
    k: f32,
) {
    let steps = max_k.max(1);
    for i in 0..=(steps * 2) {
        let f = i as f32 / (steps * 2) as f32;
        let deg = start_deg - f * sweep_deg;
        let rad = deg.to_radians();
        let (cos, sin) = (rad.cos(), rad.sin());
        let major = i % 2 == 0;
        let k_val = i / 2;
        let is_red = k_val >= redline_k;
        let col = if is_red { red_col } else { tick_col };
        let r0 = if major { r_tick_in } else { (r_tick_in + r_tick_out) * 0.52 };
        cv.line(
            cx + cos * r0,
            cy - sin * r0,
            cx + cos * r_tick_out,
            cy - sin * r_tick_out,
            if major { 0.85 * k } else { 0.5 * k },
            col,
            if major { 0.90 } else { 0.45 },
        );
        if major && r_num > 0.0 {
            let nx = cx + cos * r_num;
            let ny = cy - sin * r_num;
            let bw = font_px * 1.1;
            let bh = font_px * 1.15;
            cv.text(
                k_val.to_string(),
                nx - bw * 0.5,
                ny - bh * 0.5,
                nx + bw * 0.5,
                ny + bh * 0.5,
                if is_red { red_col } else { num_col },
                font_px,
                700,
                false,
                DT_CENTER,
            );
        }
    }
}

/// Draws a glowing needle tip / pointer on an arc gauge.
#[allow(clippy::too_many_arguments)]
fn draw_arc_pointer(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    r_in: f32,
    r_out: f32,
    deg: f32,
    half_w: f32,
    col: u32,
    glow_col: u32,
) {
    let rad = deg.to_radians();
    let (cos, sin) = (rad.cos(), rad.sin());
    let (ax, ay) = (cx + cos * r_in, cy - sin * r_in);
    let (bx, by) = (cx + cos * r_out, cy - sin * r_out);
    let (mx, my) = ((ax + bx) * 0.5, (ay + by) * 0.5);
    cv.glow(mx, my, (r_out - r_in).abs().max(8.0) * 0.9, glow_col, 0.48);
    cv.line(ax, ay, bx, by, half_w, col, 0.98);
}

/// Vertical top-down car silhouette facing UP (used in all 8 concept HUDs for door/light status).
#[allow(clippy::too_many_arguments)]
fn draw_topdown_car_vertical(
    cv: &mut Canvas,
    cx: f32,
    cy: f32,
    sc: f32,
    body_col: u32,
    outline_col: u32,
    cl: &ClusterState,
    blink: bool,
    wireframe: bool,
) {
    let hw = 9.2 * sc;
    let hh = 18.5 * sc;
    // Tires
    for (sx, sy) in [(-1.0, -0.58), (1.0, -0.58), (-1.0, 0.58), (1.0, 0.58)] {
        let wx = cx + sx * (hw + 1.0 * sc);
        let wy = cy + sy * hh;
        cv.fill_rrect(wx - 1.5 * sc, wy - 3.2 * sc, wx + 1.5 * sc, wy + 3.2 * sc, 0.9 * sc, outline_col, if wireframe { 0.45 } else { 0.72 });
    }
    // Body fill & outline
    if !wireframe {
        cv.fill_rrect(cx - hw, cy - hh, cx + hw, cy + hh, 6.2 * sc, body_col, 0.85);
    }
    cv.stroke_rrect(cx - hw, cy - hh, cx + hw, cy + hh, 6.2 * sc, 1.2 * sc, |_, _| outline_col, if wireframe { 0.78 } else { 0.94 });
    // Windshield & rear window
    let glass_col = if wireframe { outline_col } else { 0x0b101a };
    let glass_a = if wireframe { 0.48 } else { 0.88 };
    cv.fill_rrect(cx - hw * 0.72, cy - hh * 0.46, cx + hw * 0.72, cy - hh * 0.14, 2.2 * sc, glass_col, glass_a);
    cv.fill_rrect(cx - hw * 0.66, cy + hh * 0.22, cx + hw * 0.66, cy + hh * 0.48, 2.0 * sc, glass_col, glass_a);
    // Roof panel line
    cv.stroke_rrect(cx - hw * 0.62, cy - hh * 0.14, cx + hw * 0.62, cy + hh * 0.22, 1.8 * sc, 0.75 * sc, |_, _| outline_col, 0.45);
    // Headlights (top) & taillights (bottom)
    if cl.lights_on || cl.high_beam {
        let lc = if cl.high_beam { 0x38b6ff } else { 0xc8f5ff };
        cv.glow(cx - hw * 0.55, cy - hh, 5.5 * sc, lc, 0.55);
        cv.glow(cx + hw * 0.55, cy - hh, 5.5 * sc, lc, 0.55);
    }
    let tc = if cl.gear == GEAR_REVERSE { 0xffffff } else { 0xff3b50 };
    cv.line(cx - hw * 0.65, cy + hh - 0.8 * sc, cx - hw * 0.22, cy + hh - 0.8 * sc, 1.1 * sc, tc, 0.85);
    cv.line(cx + hw * 0.22, cy + hh - 0.8 * sc, cx + hw * 0.65, cy + hh - 0.8 * sc, 1.1 * sc, tc, 0.85);
    // Blinking turn indicators on left/right corners
    if cl.ind_left && blink {
        cv.glow(cx - hw, cy - hh * 0.68, 5.5 * sc, 0xffaa00, 0.75);
        cv.glow(cx - hw, cy + hh * 0.68, 5.5 * sc, 0xffaa00, 0.75);
    }
    if cl.ind_right && blink {
        cv.glow(cx + hw, cy - hh * 0.68, 5.5 * sc, 0xffaa00, 0.75);
        cv.glow(cx + hw, cy + hh * 0.68, 5.5 * sc, 0xffaa00, 0.75);
    }
    // Open door flares (amber/red glowing wings on sides when a door is open)
    if cl.door_open {
        let dc = if blink { 0xff4055 } else { 0xffb020 };
        cv.glow(cx - hw - 4.0 * sc, cy, 8.0 * sc, dc, 0.55);
        cv.glow(cx + hw + 4.0 * sc, cy, 8.0 * sc, dc, 0.55);
        cv.line(cx - hw, cy - 3.5 * sc, cx - hw - 6.5 * sc, cy + 3.5 * sc, 1.3 * sc, dc, 0.96);
        cv.line(cx + hw, cy - 3.5 * sc, cx + hw + 6.5 * sc, cy + 3.5 * sc, 1.3 * sc, dc, 0.96);
    }
}

/// Draws the 3-lamp headlight trio: HIGH (`ALTO`), LOW (`BAIXO`), AUTO (`AUTO`).
#[allow(clippy::too_many_arguments)]
fn draw_headlight_trio(
    cv: &mut Canvas,
    cx0: f32,
    y: f32,
    step: f32,
    sc: f32,
    inp: &SpeedoInput<'_>,
    dim_col: u32,
    show_labels: bool,
) {
    let hi_on = inp.cl.high_beam;
    let lo_on = inp.cl.lights_on && !inp.cl.high_beam;
    let auto_on = inp.cl.lights_auto;
    let items: [(&str, bool, bool, bool, u32); 3] = [
        (if inp.pt { "ALTO" } else { "HIGH" }, hi_on, true, false, 0x38b6ff),
        (if inp.pt { "BAIXO" } else { "LOW" }, lo_on, false, false, 0x22e584),
        ("AUTO", auto_on, false, true, 0x22e584),
    ];
    for (i, &(lbl, on, is_hi, is_auto, lit_col)) in items.iter().enumerate() {
        let x = cx0 + i as f32 * step;
        let col = if on { lit_col } else { dim_col };
        if on {
            cv.glow(x, y, 9.5 * sc, lit_col, 0.30);
        }
        draw_headlight_icon(cv, x, y, sc * 0.62, col, is_hi, is_auto);
        if show_labels {
            cv.text(lbl, x - step * 0.52, y + 6.2 * sc, x + step * 0.52, y + 17.5 * sc, col, 7.6 * sc, 700, false, DT_CENTER);
        }
    }
}

/// Decorative palm tree silhouette for Vice Neon / Vice Sunset themes.
fn draw_palm_silhouette(cv: &mut Canvas, bx: f32, by: f32, sc: f32, flip: f32, col: u32, alpha: f32) {
    let tx = bx + 6.0 * sc * flip;
    let ty = by - 22.0 * sc;
    cv.line(bx, by, bx + 2.5 * sc * flip, by - 11.0 * sc, 1.6 * sc, col, alpha);
    cv.line(bx + 2.5 * sc * flip, by - 11.0 * sc, tx, ty, 1.2 * sc, col, alpha);
    let fronds = [
        (-13.0, -5.0),
        (-11.0, 2.0),
        (-2.0, -10.0),
        (10.0, -6.0),
        (12.0, 2.0),
    ];
    for (dx, dy) in fronds {
        let fx = tx + dx * sc * flip;
        let fy = ty + dy * sc;
        let mx = (tx + fx) * 0.5;
        let my = (ty + fy) * 0.5 - 3.5 * sc;
        cv.line(tx, ty, mx, my, 1.15 * sc, col, alpha);
        cv.line(mx, my, fx, fy, 0.9 * sc, col, alpha * 0.85);
    }
}

/// Retro Vice Sunset disc (warm gold -> coral -> hot pink gradient with dark synthwave scanlines).
fn draw_sunset_disc(cv: &mut Canvas, cx: f32, cy: f32, rad: f32) {
    let x0 = ((cx - rad).floor() as i32 - 1).max(0);
    let x1 = ((cx + rad).ceil() as i32 + 1).min(cv.w - 1);
    let y0 = ((cy - rad).floor() as i32 - 1).max(0);
    let y1 = ((cy + rad).ceil() as i32 + 1).min(cv.h - 1);
    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        let ty = ((py - (cy - rad)) / (2.0 * rad)).clamp(0.0, 1.0);
        // Synthwave horizontal scanline gaps in lower half of the sun
        let cut = if ty > 0.54 {
            let phase = ((ty - 0.54) * 18.0).fract();
            let gap_w = 0.14 + (ty - 0.54) * 0.65;
            phase < gap_w
        } else {
            false
        };
        if cut {
            continue;
        }
        let col = if ty < 0.45 {
            lerp_col(0xffe066, 0xff7b54, ty / 0.45)
        } else {
            lerp_col(0xff7b54, 0xd9268a, (ty - 0.45) / 0.55)
        };
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let d = (px - cx).hypot(py - cy) - rad;
            let cov = (0.5 - d).clamp(0.0, 1.0) * 0.82;
            if cov > 0.001 {
                cv.blend_px(x, y, col, cov);
            }
        }
    }
}

fn doors_status_text(inp: &SpeedoInput<'_>, compact: bool) -> (&'static str, u32) {
    if inp.cl.door_open {
        let col = if inp.blink { 0xff4055 } else { 0xffb020 };
        (
            if compact {
                if inp.pt { "PORTA!" } else { "DOOR!" }
            } else if inp.pt {
                "PORTA ABERTA"
            } else {
                "DOOR OPEN"
            },
            col,
        )
    } else {
        (
            if compact {
                if inp.pt { "PORTAS: OK" } else { "DOORS: OK" }
            } else if inp.pt {
                "PORTAS FECHADAS"
            } else {
                "DOORS CLOSED"
            },
            0x38e898,
        )
    }
}

fn gear_prefixed_str(inp: &SpeedoInput<'_>, prefix: char) -> String {
    match inp.cl.gear {
        GEAR_PARK => "P".into(),
        GEAR_REVERSE => "R".into(),
        GEAR_NEUTRAL => "N".into(),
        g @ 1..=12 => format!("{prefix}{g}"),
        _ => "-".into(),
    }
}

// ============================================================================
// STYLE 22: CONCEPT 1 — VICE NEON (WINGED)
// ============================================================================
fn render_concept_vice_neon(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(476.0).round() as i32;
    let h = s(188.0).round() as i32;
    let mut cv = Canvas::new(w, h);
    let cx = w as f32 * 0.5;
    let dcy = s(94.0);

    let shell = |px: f32, py: f32| {
        sdf_winged_shell(px, py, cx, s(112.0), s(212.0), s(194.0), s(56.0), s(26.0), dcy, s(78.0), s(24.0))
    };

    // Outer neon bloom + deep night-violet glass fill + cyan->magenta neon rim
    cv.glow_sdf(shell, s(10.0), |px, _| lerp_col(0xff2fa0, 0x00e5ff, ((px - s(120.0)) / s(236.0)).clamp(0.0, 1.0)), 0.42);
    cv.fill_sdf(shell, |_, y| lerp_col(0x131126, 0x090814, (y as f32 / h as f32).clamp(0.0, 1.0)), 0.90);
    cv.stroke_sdf(shell, s(2.2), |px, py| {
        let t = ((px / w as f32) * 0.7 + (1.0 - py / h as f32) * 0.3).clamp(0.0, 1.0);
        if t < 0.32 { lerp_col(0xff2fa0, 0x00e5ff, t / 0.32) }
        else if t < 0.68 { lerp_col(0x00e5ff, 0x00f0ff, (t - 0.32) / 0.36) }
        else { lerp_col(0x00e5ff, 0xff2fa0, (t - 0.68) / 0.32) }
    }, 0.96);

    // Subtle palm silhouettes on left & right wings
    draw_palm_silhouette(&mut cv, s(66.0), s(106.0), k * 0.92, 1.0, 0x00d9e8, 0.24);
    draw_palm_silhouette(&mut cv, w as f32 - s(66.0), s(110.0), k * 0.80, -1.0, 0x00d9e8, 0.22);

    // Central circular 0..8 tachometer dial
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let r_out = s(70.0);
    let r_in = s(60.0);
    cv.circle(cx, dcy, s(68.0), 0x090b18, 0.85);
    cv.draw_arc(
        cx, dcy, r_in, r_out, 215.0, 250.0, rpm_f,
        |f| if f < 0.62 { lerp_col(0x00e5ff, 0x4895ff, f / 0.62) }
            else if f < 0.82 { lerp_col(0x4895ff, 0xff2fa0, (f - 0.62) / 0.20) }
            else { lerp_col(0xff2fa0, 0xff3b50, (f - 0.82) / 0.18) },
        |f| if f > 0.82 { 0x3b182a } else { 0x182238 },
        0.96,
    );
    draw_rpm_ticks_and_nums(
        &mut cv, cx, dcy, s(54.0), s(60.0), s(47.0),
        215.0, 250.0, inp.rpm_top_k.min(8), (inp.rpm_top_k - 1).max(6),
        0x7cd8ff, 0xff4070, 0xd8ecff, s(9.5), k,
    );
    let needle_deg = 215.0 - rpm_f * 250.0;
    draw_arc_pointer(&mut cv, cx, dcy, s(49.0), s(71.0), needle_deg, s(1.6), 0xfff0f8, 0xff2fa0);

    // Speed + KM/H + M4 gear inside central dial
    cv.text(format!("{}", inp.speed_display.round() as u32), cx - s(56.0), dcy - s(24.0), cx + s(24.0), dcy + s(18.0), 0xf8fbff, s(36.0), 800, true, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(48.0), dcy + s(16.0), cx + s(18.0), dcy + s(30.0), 0x8ea8c8, s(9.0), 700, false, DT_CENTER);
    let g_col = if inp.near_redline && inp.blink { 0xff3b50 } else { 0x8be9ff };
    cv.text(gear_prefixed_str(inp, 'M'), cx + s(14.0), dcy + s(4.0), cx + s(46.0), dcy + s(26.0), g_col, s(14.5), 800, true, DT_CENTER);

    // Left wing: curved vertical Fuel arc (bottom->top) + FUEL % + Hazard + Engine %
    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    cv.draw_arc(
        s(128.0), s(112.0), s(76.0), s(84.0), 210.0, 56.0, fuel_f,
        |f| if low_fuel { 0xff3b50 } else { lerp_col(0xff3d77, 0xff70a6, f) },
        |_| 0x261a30,
        0.95,
    );
    cv.text("F", s(46.0), s(74.0), s(60.0), s(88.0), 0xa8b8d4, s(8.5), 700, false, DT_CENTER);
    cv.text("E", s(58.0), s(134.0), s(72.0), s(148.0), 0xff5a8a, s(8.5), 700, false, DT_CENTER);
    cv.text(if inp.pt { "COMB" } else { "FUEL" }, s(66.0), s(95.0), s(108.0), s(109.0), 0x9ab0cc, s(8.0), 700, false, DT_LEFT);
    cv.text(inp.fuel_pct_str(), s(66.0), s(108.0), s(108.0), s(124.0), if low_fuel { 0xff3b50 } else { 0xf4f8ff }, s(11.0), 800, false, DT_LEFT);

    let (lc, ll, rc, rl, raw_eng_col, eng_lit, haz_col, haz_lit, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x3a405c);
    let eng_col = if !inp.cl.engine_on { 0x5c647c } else if eng_lit { raw_eng_col } else { 0xffa62b };
    draw_turn_arrow(&mut cv, s(140.0), s(68.0), k * 0.84, true, lc, ll);
    draw_turn_arrow(&mut cv, w as f32 - s(140.0), s(68.0), k * 0.84, false, rc, rl);
    draw_hazard_icon(&mut cv, s(124.0), s(94.0), k * 0.78, if inp.cl.hazards { 0xff3b50 } else { haz_col }, haz_lit);
    cv.glow(s(124.0), s(122.0), s(12.0), eng_col, if inp.cl.engine_on { 0.30 } else { 0.0 });
    draw_engine_icon(&mut cv, s(124.0), s(122.0), k * 0.86, eng_col);
    cv.text(inp.eng_pct_str(), s(100.0), s(133.0), s(148.0), s(147.0), eng_col, s(9.5), 700, false, DT_CENTER);
    cv.text(if inp.pt { "(MOTOR)" } else { "(ENG)" }, s(96.0), s(145.0), s(152.0), s(157.0), 0x7e8aa6, s(7.5), 600, false, DT_CENTER);

    // Bottom N2O neon bar
    let nos_f = inp.nitro_frac();
    cv.text("N2O", cx - s(86.0), s(144.0), cx - s(52.0), s(160.0), 0x8be9ff, s(9.5), 800, false, DT_RIGHT);
    draw_smooth_bar(&mut cv, cx - s(46.0), s(148.0), cx + s(46.0), s(156.0), nos_f, 0x00e5ff, 0xff2fa0, 0x1e2038, 0.96);
    cv.text(inp.nitro_pct_str(), cx + s(50.0), s(144.0), cx + s(88.0), s(160.0), if inp.has_nitro() { 0x8be9ff } else { 0x64708a }, s(9.5), 800, false, DT_LEFT);

    // Right wing: headlight trio + top-down car + doors label + curved right N2O arc
    draw_headlight_trio(&mut cv, w as f32 - s(134.0), s(94.0), s(20.0), k * 0.92, inp, 0x3b4460, false);
    draw_topdown_car_vertical(&mut cv, w as f32 - s(112.0), s(124.0), k * 0.78, 0x152236, 0x00e5ff, &inp.cl, inp.blink, false);
    let (d_txt, d_col) = doors_status_text(inp, false);
    cv.text(d_txt, w as f32 - s(156.0), s(144.0), w as f32 - s(66.0), s(158.0), d_col, s(8.0), 700, false, DT_CENTER);

    cv.draw_arc(
        w as f32 - s(128.0), s(112.0), s(76.0), s(84.0), 26.0, 56.0, nos_f,
        |f| lerp_col(0x00e5ff, 0x7c3aed, f),
        |_| 0x1a2238,
        0.95,
    );
    cv.text("N2O", w as f32 - s(92.0), s(118.0), w as f32 - s(60.0), s(132.0), 0x8be9ff, s(8.0), 700, false, DT_RIGHT);

    cv.finish()
}

// ============================================================================
// STYLE 23: CONCEPT 2 — STEALTH / INVISIBLE (ULTRA-MINIMALIST HIGH TRANSPARENCY)
// ============================================================================
fn render_concept_stealth(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(454.0).round() as i32;
    let h = s(160.0).round() as i32;
    let mut cv = Canvas::new(w, h);
    let cx = w as f32 * 0.5;

    // Ultra-subtle dark translucent backdrop so white/thin glyphs stay readable over daylight sky
    cv.fill_rrect(s(14.0), s(10.0), w as f32 - s(14.0), h as f32 - s(10.0), s(44.0), 0x080b12, 0.28);

    // Subtle translucent curved side framing arcs (left & right brackets)
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.draw_arc(s(110.0), s(96.0), s(88.0), s(91.0), 215.0, 70.0, 0.35, |_| 0xcfd8e8, |_| 0x7a8599, 0.42);
    cv.draw_arc(w as f32 - s(110.0), s(96.0), s(88.0), s(91.0), 35.0, 70.0, 0.35, |_| 0xffa834, |_| 0x7a8599, 0.42);

    // Top curved ultra-thin RPM bar (0..8, white -> amber -> red)
    let acy = s(226.0);
    draw_curved_rpm_segments(
        &mut cv, cx, acy, s(188.0), s(196.0), 124.0, 68.0, 28, 0.7, rpm_f,
        |f| if f < 0.72 { lerp_col(0xdce4f2, 0xf8fafc, f / 0.72) }
            else if f < 0.85 { 0xffb84d }
            else { 0xff453a },
        |f| if f >= 0.85 { 0x6b2a2a } else { 0x525c70 },
        0.92,
        0.38,
    );
    draw_rpm_ticks_and_nums(
        &mut cv, cx, acy, s(196.0), s(199.0), s(208.0),
        124.0, 68.0, inp.rpm_top_k.min(8), (inp.rpm_top_k - 1).max(6),
        0xa8b4c8, 0xff5a4f, 0xc8d2e2, s(9.0), k,
    );
    let cur_deg = 124.0 - rpm_f * 68.0;
    draw_arc_pointer(&mut cv, cx, acy, s(184.0), s(200.0), cur_deg, s(1.4), 0xfff3d6, 0xffb84d);

    // Center ultra-light digital speed + unit + minimalist boxed gear
    cv.text(format!("{}", inp.speed_display.round() as u32), cx - s(76.0), s(52.0), cx + s(44.0), s(106.0), 0xf8fafc, s(46.0), 300, false, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(54.0), s(102.0), cx + s(24.0), s(118.0), 0x9aa6ba, s(9.5), 600, false, DT_CENTER);

    let (gl, gt, gr, gb) = (cx + s(44.0), s(72.0), cx + s(74.0), s(102.0));
    let g_col = if inp.near_redline && inp.blink { 0xff5a4f } else { 0xf0f4fa };
    cv.fill_rrect(gl, gt, gr, gb, s(5.0), 0x0c1018, 0.35);
    cv.stroke_rrect(gl, gt, gr, gb, s(5.0), s(1.0), |_, _| g_col, 0.55);
    cv.text(inp.gear_str(), gl, gt, gr, gb, g_col, s(16.0), 500, false, DT_CENTER);

    // Left minimalist cluster: turn arrows, headlight trio, engine icon + hairline health bar
    let (lc, ll, rc, rl, raw_eng_col, eng_lit, _hc, _hl, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x7b8599);
    let eng_col = if !inp.cl.engine_on { 0x626c80 } else if eng_lit { raw_eng_col } else { 0xffa62b };
    draw_turn_arrow(&mut cv, s(66.0), s(58.0), k * 0.78, true, lc, ll);
    draw_turn_arrow(&mut cv, s(90.0), s(58.0), k * 0.78, false, rc, rl);
    draw_headlight_trio(&mut cv, s(62.0), s(84.0), s(28.0), k * 0.88, inp, 0x6f7b91, true);
    cv.glow(s(88.0), s(120.0), s(10.0), eng_col, if inp.cl.engine_on { 0.28 } else { 0.0 });
    draw_engine_icon(&mut cv, s(88.0), s(120.0), k * 0.80, eng_col);
    draw_smooth_bar(&mut cv, s(68.0), s(133.0), s(108.0), s(136.5), inp.cl.engine_health.clamp(0.0, 1.0), eng_col, eng_col, 0x454f62, 0.55);

    // Bottom hairline Fuel & N2O bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff453a } else { 0xe2e8f0 };
    draw_fuel_icon(&mut cv, cx - s(76.0), s(132.0), k * 0.68, f_col);
    cv.text("E", cx - s(66.0), s(118.0), cx - s(54.0), s(129.0), 0x8a96aa, s(7.5), 600, false, DT_LEFT);
    cv.text("F", cx - s(22.0), s(118.0), cx - s(10.0), s(129.0), 0x8a96aa, s(7.5), 600, false, DT_RIGHT);
    draw_smooth_bar(&mut cv, cx - s(64.0), s(131.0), cx - s(12.0), s(135.0), fuel_f, f_col, f_col, 0x525d70, 0.48);

    let nos_f = inp.nitro_frac();
    let n_col = if inp.has_nitro() { 0x7dd3fc } else { 0x647084 };
    cv.text("N2O", cx + s(8.0), s(124.0), cx + s(34.0), s(139.0), n_col, s(8.0), 700, false, DT_LEFT);
    draw_smooth_bar(&mut cv, cx + s(36.0), s(131.0), cx + s(86.0), s(135.0), nos_f, 0x7dd3fc, 0xe2e8f0, 0x525d70, 0.48);

    // Right minimalist cluster: turn arrows + wireframe top-down car + doors text
    draw_turn_arrow(&mut cv, w as f32 - s(90.0), s(58.0), k * 0.78, true, lc, ll);
    draw_turn_arrow(&mut cv, w as f32 - s(66.0), s(58.0), k * 0.78, false, rc, rl);
    draw_topdown_car_vertical(&mut cv, w as f32 - s(78.0), s(94.0), k * 0.80, 0x101620, 0xd4dde8, &inp.cl, inp.blink, true);
    let (d_txt, d_col) = doors_status_text(inp, false);
    cv.text(d_txt, w as f32 - s(124.0), s(116.0), w as f32 - s(32.0), s(134.0), d_col, s(8.0), 700, false, DT_CENTER);

    cv.finish()
}

// ============================================================================
// STYLE 24: CONCEPT 3 — LEONIDA DIGITAL COCKPIT (MODERN / SPORTY CARBON)
// ============================================================================
fn render_concept_digital_cockpit(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(476.0).round() as i32;
    let h = s(184.0).round() as i32;
    let mut cv = Canvas::new(w, h);
    let cx = w as f32 * 0.5;

    let shell = |px: f32, py: f32| {
        let d_wing = sdf_trapezoid(px, py, cx, s(98.0), s(198.0), s(180.0), s(66.0), s(24.0));
        let d_top = (px - cx).hypot((py - s(112.0)) * 1.18) - s(112.0);
        smin(d_wing, d_top, s(14.0))
    };

    // Metallic brushed bezel + carbon-fiber dark cockpit fill
    cv.fill_sdf(shell, |x, y| carbon_px(x, y, 0x10141c, 0x181e2a), 0.94);
    cv.stroke_sdf(shell, s(4.2), |_, py| lerp_col(0x8892a4, 0x2e3544, (py / h as f32).clamp(0.0, 1.0)), 0.92);
    cv.stroke_sdf(shell, s(1.2), |_, py| lerp_col(0xd4dce8, 0x545e70, (py / h as f32).clamp(0.0, 1.0)), 0.72);

    // Top curved segmented RPM bar (cyan -> amber -> red)
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let acy = s(248.0);
    draw_curved_rpm_segments(
        &mut cv, cx, acy, s(196.0), s(210.0), 121.0, 62.0, 26, 0.75, rpm_f,
        |f| if f < 0.68 { lerp_col(0x00c8ff, 0x22e8ff, f / 0.68) }
            else if f < 0.84 { 0xffb020 }
            else { 0xff3b30 },
        |f| if f >= 0.84 { 0x451b1e } else { 0x1e2636 },
        0.96,
        0.72,
    );
    draw_rpm_ticks_and_nums(
        &mut cv, cx, acy, s(192.0), s(196.0), s(182.0),
        121.0, 62.0, inp.rpm_top_k.min(8), (inp.rpm_top_k - 1).max(6),
        0x7a8ca6, 0xff453a, 0xa8bcd4, s(9.0), k,
    );
    let cur_deg = 121.0 - rpm_f * 62.0;
    draw_arc_pointer(&mut cv, cx, acy, s(192.0), s(214.0), cur_deg, s(1.5), 0xfff0d4, 0xffb020);

    // Center bold italic speed + left gear digit + right M badge
    cv.text(format!("{}", inp.speed_display.round() as u32), cx - s(56.0), s(74.0), cx + s(56.0), s(122.0), 0xf4f8ff, s(42.0), 800, true, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(40.0), s(116.0), cx + s(40.0), s(130.0), 0x8ea0b8, s(9.0), 700, false, DT_CENTER);

    let g_col = if inp.near_redline && inp.blink { 0xff3b30 } else { 0xdce8f8 };
    cv.text(inp.gear_str(), cx - s(92.0), s(86.0), cx - s(58.0), s(116.0), g_col, s(22.0), 800, true, DT_CENTER);
    cv.text(if inp.pt { "M" } else { "M" }, cx + s(58.0), s(86.0), cx + s(92.0), s(116.0), 0x00d8ff, s(20.0), 800, true, DT_CENTER);

    // Bottom recessed headlight strip (High / Low / Auto)
    cv.fill_rrect(cx - s(66.0), s(132.0), cx + s(66.0), s(162.0), s(8.0), 0x0a0d14, 0.82);
    cv.stroke_rrect(cx - s(66.0), s(132.0), cx + s(66.0), s(162.0), s(8.0), s(0.9), |_, _| 0x354054, 0.8);
    draw_headlight_trio(&mut cv, cx - s(38.0), s(142.0), s(38.0), k * 0.80, inp, 0x455066, true);

    // Left wing: curved amber Fuel arc + fuel icon + hazard + turn arrows + engine %
    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    cv.draw_arc(
        s(124.0), s(102.0), s(74.0), s(83.0), 214.0, 62.0, fuel_f,
        |f| if low_fuel { 0xff3b30 } else { lerp_col(0xff8c1a, 0xffd166, f) },
        |_| 0x26221c,
        0.96,
    );
    draw_fuel_icon(&mut cv, s(66.0), s(110.0), k * 0.72, if low_fuel { 0xff3b30 } else { 0xffb020 });
    cv.text("F", s(52.0), s(58.0), s(66.0), s(72.0), 0x9aa8bc, s(8.0), 700, false, DT_CENTER);
    cv.text("E", s(64.0), s(140.0), s(78.0), s(154.0), 0xff8c1a, s(8.0), 700, false, DT_CENTER);

    let (lc, ll, rc, rl, raw_eng_col, eng_lit, haz_col, haz_lit, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x3f495e);
    let eng_col = if !inp.cl.engine_on { 0x525c72 } else if eng_lit { raw_eng_col } else { 0xffa62b };
    draw_hazard_icon(&mut cv, s(106.0), s(74.0), k * 0.76, if inp.cl.hazards { 0xff3b30 } else { haz_col }, haz_lit);
    draw_turn_arrow(&mut cv, s(92.0), s(100.0), k * 0.80, true, lc, ll);
    draw_turn_arrow(&mut cv, s(118.0), s(100.0), k * 0.80, false, rc, rl);
    cv.glow(s(106.0), s(126.0), s(10.0), eng_col, if inp.cl.engine_on { 0.28 } else { 0.0 });
    draw_engine_icon(&mut cv, s(106.0), s(126.0), k * 0.80, eng_col);
    cv.text(inp.eng_pct_str(), s(82.0), s(137.0), s(130.0), s(150.0), eng_col, s(9.0), 700, false, DT_CENTER);

    // Right wing: top-down car + doors status + curved cyan N2O arc
    draw_topdown_car_vertical(&mut cv, w as f32 - s(112.0), s(96.0), k * 0.82, 0x1a2230, 0x94a8c4, &inp.cl, inp.blink, false);
    let (d_txt, d_col) = doors_status_text(inp, false);
    cv.text(d_txt, w as f32 - s(152.0), s(118.0), w as f32 - s(70.0), s(134.0), d_col, s(8.0), 700, false, DT_CENTER);

    let nos_f = inp.nitro_frac();
    cv.draw_arc(
        w as f32 - s(124.0), s(102.0), s(74.0), s(83.0), 28.0, 62.0, nos_f,
        |f| lerp_col(0x00b4ff, 0x38f2ff, f),
        |_| 0x192434,
        0.96,
    );
    draw_nitro_icon(&mut cv, w as f32 - s(66.0), s(110.0), k * 0.72, if inp.has_nitro() { 0x38d9ff } else { 0x4b566a });
    cv.text("N2O", w as f32 - s(96.0), s(56.0), w as f32 - s(60.0), s(70.0), 0x7dd3fc, s(8.0), 700, false, DT_RIGHT);

    cv.finish()
}

// ============================================================================
// STYLE 25: CONCEPT 4 — DISCREET / COMPACT HUD (SEMI-INVISIBLE L-SHAPED CORNER)
// ============================================================================
fn render_concept_discreet_compact(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(316.0).round() as i32;
    let h = s(192.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let dcx = w as f32 - s(82.0);
    let dcy = s(78.0);
    let dr = s(68.0);
    let (bl, bt, br, bb) = (s(8.0), s(118.0), w as f32 - s(10.0), h as f32 - s(8.0));

    let shell = |px: f32, py: f32| {
        let d_dial = (px - dcx).hypot(py - dcy) - dr;
        let d_bar = sdf_rrect(px, py, bl, bt, br, bb, s(11.0));
        smin(d_dial, d_bar, s(12.0))
    };

    cv.fill_sdf(shell, |_, y| lerp_col(0x141822, 0x0b0e16, (y as f32 / h as f32).clamp(0.0, 1.0)), 0.76);
    cv.stroke_sdf(shell, s(1.3), |_, _| 0x62708a, 0.58);

    // Circular 0..8 tachometer inside upper-right circle
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.draw_arc(
        dcx, dcy, s(54.0), s(62.0), 215.0, 250.0, rpm_f,
        |f| if f < 0.60 { lerp_col(0x00d9ff, 0x38e8ff, f / 0.60) }
            else if f < 0.80 { lerp_col(0x38e8ff, 0xff8c2b, (f - 0.60) / 0.20) }
            else { 0xff3b30 },
        |f| if f >= 0.80 { 0x421d22 } else { 0x20293a },
        0.94,
    );
    draw_rpm_ticks_and_nums(
        &mut cv, dcx, dcy, s(48.0), s(54.0), s(41.0),
        215.0, 250.0, inp.rpm_top_k.min(8), (inp.rpm_top_k - 1).max(6),
        0x98b0cc, 0xff453a, 0xc8d8ea, s(8.5), k,
    );
    let needle_deg = 215.0 - rpm_f * 250.0;
    draw_arc_pointer(&mut cv, dcx, dcy, s(44.0), s(63.0), needle_deg, s(1.5), 0xffe4cc, 0xff7a2f);

    // Speed + KM/H + boxed gear inside dial
    cv.text(format!("{}", inp.speed_display.round() as u32), dcx - s(40.0), dcy - s(22.0), dcx + s(40.0), dcy + s(12.0), 0xf8fafc, s(30.0), 800, false, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), dcx - s(30.0), dcy + s(10.0), dcx + s(30.0), dcy + s(23.0), 0x8ea0b8, s(8.0), 700, false, DT_CENTER);
    let (gl, gt, gr, gb) = (dcx - s(13.0), dcy + s(24.0), dcx + s(13.0), dcy + s(44.0));
    let g_col = if inp.near_redline && inp.blink { 0xff453a } else { 0xf4f8ff };
    cv.fill_rrect(gl, gt, gr, gb, s(4.0), 0x0b0f18, 0.75);
    cv.stroke_rrect(gl, gt, gr, gb, s(4.0), s(1.0), |_, _| 0x62708a, 0.72);
    cv.text(inp.gear_str(), gl, gt, gr, gb, g_col, s(12.5), 800, false, DT_CENTER);

    // Bottom bar top row: Fuel bar (left) + N2O bar (right)
    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff3b30 } else { 0xf0f4fa };
    draw_fuel_icon(&mut cv, bl + s(16.0), bt + s(16.0), k * 0.68, f_col);
    draw_smooth_bar(&mut cv, bl + s(28.0), bt + s(14.0), bl + s(126.0), bt + s(19.0), fuel_f, f_col, f_col, 0x262e3e, 0.85);

    let nos_f = inp.nitro_frac();
    let n_col = if inp.has_nitro() { 0x38e8ff } else { 0x647084 };
    cv.text("N2O", bl + s(144.0), bt + s(8.0), bl + s(172.0), bt + s(24.0), n_col, s(8.5), 700, false, DT_LEFT);
    draw_smooth_bar(&mut cv, bl + s(174.0), bt + s(14.0), br - s(14.0), bt + s(19.0), nos_f, 0x00e5ff, 0x7dd3fc, 0x262e3e, 0.85);

    // Divider line
    cv.line(bl + s(12.0), bt + s(30.0), br - s(12.0), bt + s(30.0), s(0.7), 0x343e52, 0.65);

    // Bottom bar bottom row: Engine %, Headlight, Turn + Hazard, Door car icon
    let ry = bt + s(48.0);
    let (lc, ll, rc, rl, raw_eng_col, eng_lit, haz_col, hl, dc, dl, _ltc, _ltl) = lamp_colors(inp, 0x525d72);
    let eng_col = if !inp.cl.engine_on { 0x626c80 } else if eng_lit { raw_eng_col } else { 0xd0dce8 };
    draw_engine_icon(&mut cv, bl + s(34.0), ry - s(4.0), k * 0.72, eng_col);
    cv.text(format!("{} {}", if inp.pt { "Mot." } else { "Eng." }, inp.eng_pct_str()), bl + s(6.0), ry + s(5.0), bl + s(66.0), ry + s(17.0), eng_col, s(7.8), 700, false, DT_CENTER);

    let (lt_txt, lt_col) = headlight_tag(inp);
    draw_headlight_icon(&mut cv, bl + s(96.0), ry - s(3.0), k * 0.72, lt_col, inp.cl.high_beam, inp.cl.lights_auto);
    cv.text(lt_txt, bl + s(70.0), ry + s(5.0), bl + s(124.0), ry + s(17.0), lt_col, s(7.8), 700, false, DT_CENTER);

    draw_turn_arrow(&mut cv, bl + s(154.0), ry, k * 0.74, true, lc, ll);
    draw_hazard_icon(&mut cv, bl + s(178.0), ry, k * 0.74, if inp.cl.hazards { 0xff3b30 } else { haz_col }, hl);
    draw_turn_arrow(&mut cv, bl + s(202.0), ry, k * 0.74, false, rc, rl);

    draw_topdown_car_vertical(&mut cv, br - s(24.0), ry, k * 0.56, 0x1a2232, if dl { dc } else { 0xc8d4e6 }, &inp.cl, inp.blink, false);

    cv.finish()
}

// ============================================================================
// STYLE 26: CONCEPT 5 — VICE SUNSET / NEON WAVE
// ============================================================================
fn render_concept_vice_sunset(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(486.0).round() as i32;
    let h = s(188.0).round() as i32;
    let mut cv = Canvas::new(w, h);
    let cx = w as f32 * 0.5;
    let dcy = s(94.0);

    let shell = |px: f32, py: f32| {
        sdf_winged_shell(px, py, cx, s(110.0), s(218.0), s(202.0), s(56.0), s(22.0), dcy, s(78.0), s(20.0))
    };

    cv.glow_sdf(shell, s(11.0), |px, py| lerp_col(0xff2fa0, 0x00e5ff, ((px / w as f32) * 0.5 + (py / h as f32) * 0.5).clamp(0.0, 1.0)), 0.44);
    cv.fill_sdf(shell, |_, y| lerp_col(0x18102c, 0x0b0818, (y as f32 / h as f32).clamp(0.0, 1.0)), 0.92);
    cv.stroke_sdf(shell, s(2.4), |px, py| {
        let t = ((px / w as f32) * 0.65 + (py / h as f32) * 0.35).clamp(0.0, 1.0);
        if t < 0.5 { lerp_col(0xff3da8, 0x00e5ff, t * 2.0) }
        else { lerp_col(0x00e5ff, 0xff2fa0, (t - 0.5) * 2.0) }
    }, 0.96);

    // Subtle palm silhouette on right wing
    draw_palm_silhouette(&mut cv, cx + s(94.0), s(134.0), k * 0.95, -1.0, 0x00d9e8, 0.25);

    // Central dial with retro striped Vice Sunset disc!
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.circle(cx, dcy, s(68.0), 0x0c091a, 0.90);
    draw_sunset_disc(&mut cv, cx, dcy + s(2.0), s(40.0));
    cv.draw_arc(
        cx, dcy, s(59.0), s(69.0), 215.0, 250.0, rpm_f,
        |f| if f < 0.55 { lerp_col(0x00e5ff, 0x6b7cff, f / 0.55) }
            else if f < 0.80 { lerp_col(0x6b7cff, 0xff2fa0, (f - 0.55) / 0.25) }
            else { 0xff3b50 },
        |f| if f >= 0.80 { 0x3b182a } else { 0x1a1e38 },
        0.96,
    );
    draw_rpm_ticks_and_nums(
        &mut cv, cx, dcy, s(53.0), s(59.0), s(47.0),
        215.0, 250.0, inp.rpm_top_k.min(8), (inp.rpm_top_k - 1).max(6),
        0x8ce8ff, 0xff4566, 0xedf6ff, s(9.0), k,
    );
    let needle_deg = 215.0 - rpm_f * 250.0;
    draw_arc_pointer(&mut cv, cx, dcy, s(48.0), s(70.0), needle_deg, s(1.6), 0xfff4f8, 0xff2fa0);

    // Crisp speed + KM/H over sunset disc + neon gear pill at bottom of dial
    cv.text(format!("{}", inp.speed_display.round() as u32), cx - s(52.0), dcy - s(24.0), cx + s(52.0), dcy + s(16.0), 0xffffff, s(38.0), 800, true, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(34.0), dcy + s(13.0), cx + s(34.0), dcy + s(26.0), 0xffeef8, s(8.5), 700, false, DT_CENTER);

    let (gl, gt, gr, gb) = (cx - s(28.0), dcy + s(38.0), cx + s(28.0), dcy + s(64.0));
    let g_col = if inp.near_redline && inp.blink { 0xff3b50 } else { 0xf4f8ff };
    cv.fill_chamfer_box(gl, gt, gr, gb, s(7.0), 0x160d28, 0.94);
    cv.stroke_chamfer_box(gl, gt, gr, gb, s(7.0), s(1.5), |px, _| lerp_col(0x00e5ff, 0xff2fa0, ((px - gl) / (gr - gl)).clamp(0.0, 1.0)), 0.95);
    cv.text(gear_prefixed_str(inp, 'M'), gl, gt, gr, gb, g_col, s(15.0), 800, false, DT_CENTER);

    // Left wing: turn arrow top-left, 3 headlight lamps, engine status, segmented warm fuel bar
    let (lc, ll, rc, rl, raw_eng_col, eng_lit, haz_col, haz_lit, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x424766);
    let eng_col = if !inp.cl.engine_on { 0x626c80 } else if eng_lit { raw_eng_col } else { 0xffa62b };
    draw_turn_arrow(&mut cv, s(142.0), s(64.0), k * 0.80, true, lc, ll);
    draw_headlight_trio(&mut cv, s(66.0), s(80.0), s(28.0), k * 0.80, inp, 0x484f6e, true);

    cv.glow(s(64.0), s(116.0), s(11.0), eng_col, if inp.cl.engine_on { 0.32 } else { 0.0 });
    draw_engine_icon(&mut cv, s(64.0), s(116.0), k * 0.84, eng_col);
    cv.text(if inp.pt { "ESTADO DO MOTOR:" } else { "ENGINE STATUS:" }, s(76.0), s(106.0), s(156.0), s(117.0), 0xa8b2cc, s(7.2), 700, false, DT_LEFT);
    cv.text(inp.eng_pct_str(), s(76.0), s(116.0), s(146.0), s(129.0), eng_col, s(10.5), 800, false, DT_LEFT);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    draw_fuel_icon(&mut cv, s(60.0), s(146.0), k * 0.76, if low_fuel { 0xff3b50 } else { 0xffa62b });
    cv.seg_bar(
        s(72.0), s(141.0), s(152.0), s(151.0), 10, s(1.8), 0.0, fuel_f,
        |f| if low_fuel { 0xff3b50 } else { lerp_col(0xff5e3a, 0xffd166, f) },
        0x261d34,
    );

    // Right wing: turn arrow + hazard top-right, vertical car + doors status, glowing Nitro bar
    draw_turn_arrow(&mut cv, w as f32 - s(142.0), s(64.0), k * 0.80, false, rc, rl);
    draw_hazard_icon(&mut cv, w as f32 - s(116.0), s(64.0), k * 0.76, if inp.cl.hazards { 0xff3b50 } else { haz_col }, haz_lit);

    draw_topdown_car_vertical(&mut cv, w as f32 - s(102.0), s(102.0), k * 0.82, 0x1a2036, 0x8ae8ff, &inp.cl, inp.blink, false);
    let (d_txt, d_col) = doors_status_text(inp, false);
    cv.text(d_txt, w as f32 - s(156.0), s(123.0), w as f32 - s(48.0), s(136.0), d_col, s(7.8), 700, false, DT_CENTER);

    let nos_f = inp.nitro_frac();
    draw_nitro_icon(&mut cv, w as f32 - s(146.0), s(146.0), k * 0.76, if inp.has_nitro() { 0x00e5ff } else { 0x4b536e });
    draw_smooth_bar(&mut cv, w as f32 - s(134.0), s(141.0), w as f32 - s(56.0), s(151.0), nos_f, 0x00e5ff, 0xa855f7, 0x221d38, 0.96);

    cv.finish()
}

// ============================================================================
// STYLE 27: CONCEPT 6 — AR GLASS / ULTRA-INVISIBLE (FROSTED TRANSLUCENT VISOR)
// ============================================================================
fn render_concept_ar_glass(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(476.0).round() as i32;
    let h = s(174.0).round() as i32;
    let mut cv = Canvas::new(w, h);
    let cx = w as f32 * 0.5;
    let dcy = s(90.0);

    let shell = |px: f32, py: f32| {
        sdf_winged_shell(px, py, cx, s(104.0), s(214.0), s(198.0), s(52.0), s(22.0), dcy, s(74.0), s(22.0))
    };

    // Translucent frosted AR glass veil + razor-thin crisp white/ice-cyan hairline
    cv.fill_sdf(shell, |_, y| lerp_col(0x283446, 0x101620, (y as f32 / h as f32).clamp(0.0, 1.0)), 0.30);
    cv.stroke_sdf(shell, s(1.1), |_, py| lerp_col(0xeaf4ff, 0x7c8ea8, (py / h as f32).clamp(0.0, 1.0)), 0.65);

    // Central ultra-clean thin-ring tachometer (0..8)
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    cv.draw_arc(
        cx, dcy, s(62.0), s(65.5), 215.0, 250.0, rpm_f,
        |f| if f < 0.78 { lerp_col(0xd4e8ff, 0xffffff, f / 0.78) } else { 0xff6b6b },
        |_| 0x8ea2ba,
        0.78,
    );
    draw_rpm_ticks_and_nums(
        &mut cv, cx, dcy, s(56.0), s(62.0), s(49.0),
        215.0, 250.0, inp.rpm_top_k.min(8), (inp.rpm_top_k - 1).max(6),
        0xc4d4e8, 0xff7b7b, 0xd8e4f2, s(9.0), k,
    );
    let needle_deg = 215.0 - rpm_f * 250.0;
    draw_arc_pointer(&mut cv, cx, dcy, s(52.0), s(67.0), needle_deg, s(1.2), 0xffffff, 0x9be2ff);

    // Large light-weight speed + KM/H + D4 gear
    cv.text(format!("{}", inp.speed_display.round() as u32), cx - s(54.0), dcy - s(24.0), cx + s(54.0), dcy + s(18.0), 0xf8fcff, s(42.0), 300, false, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(36.0), dcy + s(16.0), cx + s(36.0), dcy + s(29.0), 0xb8c8dc, s(8.5), 500, false, DT_CENTER);
    let g_col = if inp.near_redline && inp.blink { 0xff6b6b } else { 0xf4f8ff };
    cv.text(gear_prefixed_str(inp, 'D'), cx - s(28.0), dcy + s(34.0), cx + s(28.0), dcy + s(58.0), g_col, s(17.0), 600, false, DT_CENTER);

    // Left glass wing: 3 headlight lamps, thin engine icon, hairline Fuel bar
    let (lc, ll, rc, rl, eng_col, _el, haz_col, hl, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x98a8be);
    draw_headlight_trio(&mut cv, s(66.0), s(78.0), s(28.0), k * 0.78, inp, 0x98a8be, true);
    draw_engine_icon(&mut cv, s(106.0), s(112.0), k * 0.78, if inp.cl.engine_health < 0.65 || !inp.cl.engine_on { eng_col } else { 0xdbe6f4 });

    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff6b6b } else { 0xeaf4ff };
    draw_fuel_icon(&mut cv, s(58.0), s(144.0), k * 0.68, f_col);
    cv.text(if inp.pt { "COMBUSTÍVEL" } else { "FUEL" }, s(70.0), s(131.0), s(150.0), s(141.0), 0xb8c8dc, s(7.2), 600, false, DT_LEFT);
    draw_smooth_bar(&mut cv, s(70.0), s(144.0), s(148.0), s(147.5), fuel_f, f_col, f_col, 0x8ea2ba, 0.45);

    // Right glass wing: outline turns + hazard, wireframe vertical car + PORTAS: OK, hairline Nitro bar
    draw_turn_arrow(&mut cv, w as f32 - s(134.0), s(70.0), k * 0.72, true, lc, ll);
    draw_hazard_icon(&mut cv, w as f32 - s(108.0), s(70.0), k * 0.72, if inp.cl.hazards { 0xff6b6b } else { haz_col }, hl);
    draw_turn_arrow(&mut cv, w as f32 - s(82.0), s(70.0), k * 0.72, false, rc, rl);

    draw_topdown_car_vertical(&mut cv, w as f32 - s(104.0), s(97.0), k * 0.68, 0x18202c, 0xd8e6f6, &inp.cl, inp.blink, true);
    let (d_txt, d_col) = doors_status_text(inp, true);
    cv.text(d_txt, w as f32 - s(148.0), s(114.0), w as f32 - s(60.0), s(125.0), if inp.cl.door_open { d_col } else { 0xd8e6f6 }, s(7.4), 600, false, DT_CENTER);

    let nos_f = inp.nitro_frac();
    let n_col = if inp.has_nitro() { 0x9be2ff } else { 0x8ea2ba };
    draw_nitro_icon(&mut cv, w as f32 - s(146.0), s(144.0), k * 0.68, n_col);
    cv.text("NITRO", w as f32 - s(134.0), s(131.0), w as f32 - s(56.0), s(141.0), 0xb8c8dc, s(7.2), 600, false, DT_LEFT);
    draw_smooth_bar(&mut cv, w as f32 - s(134.0), s(144.0), w as f32 - s(56.0), s(147.5), nos_f, 0x9be2ff, 0xffffff, 0x8ea2ba, 0.45);

    cv.finish()
}

// ============================================================================
// STYLE 28: CONCEPT 7 — LEONIDA STREET TUNER (CHROME + SHIFT LEDS + CARBON)
// ============================================================================
fn render_concept_street_tuner(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(492.0).round() as i32;
    let h = s(204.0).round() as i32;
    let mut cv = Canvas::new(w, h);
    let cx = w as f32 * 0.5;
    let dcy = s(104.0);

    let shell = |px: f32, py: f32| {
        sdf_winged_shell(px, py, cx, s(116.0), s(218.0), s(200.0), s(58.0), s(20.0), dcy, s(86.0), s(16.0))
    };

    // Brushed metallic housing + diagonal carbon-fiber interior
    cv.fill_sdf(shell, |x, y| carbon_px(x, y, 0x12151c, 0x1b202a), 0.96);
    cv.stroke_sdf(shell, s(4.8), |_, py| lerp_col(0xc4cddc, 0x454e5e, (py / h as f32).clamp(0.0, 1.0)), 0.96);
    cv.stroke_sdf(shell, s(1.4), |_, py| lerp_col(0xf0f4fa, 0x707b8e, (py / h as f32).clamp(0.0, 1.0)), 0.85);

    // Top 11-LED Shift-Light Crown above central tachometer!
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let led_count = 11usize;
    let led_r = s(77.0);
    for i in 0..led_count {
        let frac = i as f32 / (led_count - 1) as f32;
        let deg = 132.0 - frac * 84.0;
        let rad = deg.to_radians();
        let lx = cx + rad.cos() * led_r;
        let ly = dcy - rad.sin() * led_r;
        let thresh = 0.25 + frac * 0.70;
        let lit = rpm_f >= thresh && (!inp.near_redline || inp.blink || i < 8);
        let col = if i < 4 { 0x38c8ff } else if i < 8 { 0xffc42e } else { 0xff3b30 };
        if lit {
            cv.glow(lx, ly, s(6.5), col, 0.55);
            cv.circle(lx, ly, s(3.1), col, 0.98);
        } else {
            cv.circle(lx, ly, s(2.8), 0x2a303d, 0.85);
        }
    }

    // Big chrome-ringed 0..9 tachometer dial
    cv.circle(cx, dcy, s(70.0), 0x0b0e14, 0.96);
    cv.draw_arc(cx, dcy, s(68.0), s(72.0), 0.0, 359.5, 1.0, |_| 0xaeb8c8, |_| 0xaeb8c8, 0.92);
    cv.draw_arc(
        cx, dcy, s(59.0), s(66.0), 215.0, 250.0, rpm_f,
        |f| if f < 0.55 { lerp_col(0x00c8ff, 0x48a8ff, f / 0.55) }
            else if f < 0.78 { lerp_col(0xff9f1a, 0xff6b20, (f - 0.55) / 0.23) }
            else { 0xff2d2d },
        |f| if f >= 0.78 { 0x45181c } else { 0x1c2432 },
        0.96,
    );
    let max_k = inp.rpm_top_k.clamp(7, 9);
    draw_rpm_ticks_and_nums(
        &mut cv, cx, dcy, s(52.0), s(59.0), s(45.0),
        215.0, 250.0, max_k, (max_k - 1).max(7),
        0xb4c2d4, 0xff3b30, 0xe8f0fa, s(9.0), k,
    );
    let needle_deg = 215.0 - rpm_f * 250.0;
    draw_arc_pointer(&mut cv, cx, dcy, s(44.0), s(67.0), needle_deg, s(1.8), 0xff6b2b, 0xff3b30);

    // Bold italic speed + KM/H + gold M6 trapezoid badge
    cv.text(format!("{}", inp.speed_display.round() as u32), cx - s(52.0), dcy - s(22.0), cx + s(52.0), dcy + s(18.0), 0xf8fbff, s(38.0), 800, true, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(34.0), dcy + s(15.0), cx + s(34.0), dcy + s(28.0), 0x8ea0b6, s(8.5), 700, false, DT_CENTER);
    let (gl, gt, gr, gb) = (cx - s(27.0), dcy + s(38.0), cx + s(27.0), dcy + s(64.0));
    let g_col = if inp.near_redline && inp.blink { 0xff3b30 } else { 0xffc845 };
    cv.fill_chamfer_box(gl, gt, gr, gb, s(7.0), 0x161a24, 0.96);
    cv.stroke_chamfer_box(gl, gt, gr, gb, s(7.0), s(1.4), |_, _| 0x9aa6ba, 0.90);
    cv.text(gear_prefixed_str(inp, 'M'), gl, gt, gr, gb, g_col, s(15.5), 800, false, DT_CENTER);

    // Left wing: 3 headlights + circular amber Engine sub-dial + segmented Fuel bar
    let (lc, ll, rc, rl, raw_eng_col, eng_lit, haz_col, haz_lit, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x424a5c);
    let eng_col = if !inp.cl.engine_on { 0x566074 } else if eng_lit { raw_eng_col } else { 0xffa62b };
    draw_headlight_trio(&mut cv, s(66.0), s(82.0), s(28.0), k * 0.78, inp, 0x485164, true);

    let (ecx, ecy) = (s(96.0), s(121.0));
    let eng_f = inp.cl.engine_health.clamp(0.0, 1.0);
    cv.circle(ecx, ecy, s(23.0), 0x0e1118, 0.92);
    cv.draw_arc(ecx, ecy, s(19.0), s(23.0), 198.0, 216.0, eng_f, |_| if eng_f < 0.35 { 0xff3b30 } else { 0xffa62b }, |_| 0x282420, 0.95);
    cv.glow(ecx, ecy - s(3.0), s(10.0), eng_col, if inp.cl.engine_on { 0.30 } else { 0.0 });
    draw_engine_icon(&mut cv, ecx, ecy - s(3.0), k * 0.74, eng_col);
    cv.text(format!("{} {}", if inp.pt { "MOTOR:" } else { "ENG:" }, inp.eng_pct_str()), ecx - s(38.0), ecy + s(11.0), ecx + s(38.0), ecy + s(23.0), 0xe6edf8, s(7.2), 700, false, DT_CENTER);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    draw_fuel_icon(&mut cv, s(60.0), s(156.0), k * 0.74, if low_fuel { 0xff3b30 } else { 0xff9f1a });
    cv.seg_bar(
        s(72.0), s(151.0), s(152.0), s(161.0), 10, s(1.8), 0.0, fuel_f,
        |f| if low_fuel { 0xff3b30 } else { lerp_col(0xff3b30, 0xffd166, f) },
        0x242834,
    );

    // Right wing: turn arrow + hazard + recessed dark car door bay + electric blue Nitro bar
    draw_turn_arrow(&mut cv, w as f32 - s(134.0), s(82.0), k * 0.80, true, lc, ll);
    draw_hazard_icon(&mut cv, w as f32 - s(106.0), s(82.0), k * 0.78, if inp.cl.hazards { 0xff3b30 } else { haz_col }, haz_lit);
    draw_turn_arrow(&mut cv, w as f32 - s(78.0), s(82.0), k * 0.80, false, rc, rl);

    cv.fill_rrect(w as f32 - s(148.0), s(96.0), w as f32 - s(54.0), s(144.0), s(8.0), 0x0b0e15, 0.90);
    cv.stroke_rrect(w as f32 - s(148.0), s(96.0), w as f32 - s(54.0), s(144.0), s(8.0), s(1.0), |_, _| 0x3b4456, 0.85);
    draw_topdown_car_vertical(&mut cv, w as f32 - s(101.0), s(114.0), k * 0.74, 0x202736, 0xd4dce8, &inp.cl, inp.blink, false);
    let (d_txt, d_col) = doors_status_text(inp, false);
    cv.text(d_txt, w as f32 - s(146.0), s(130.0), w as f32 - s(56.0), s(142.0), d_col, s(7.2), 700, false, DT_CENTER);

    let nos_f = inp.nitro_frac();
    draw_nitro_icon(&mut cv, w as f32 - s(148.0), s(156.0), k * 0.74, if inp.has_nitro() { 0x38d9ff } else { 0x4b5368 });
    draw_smooth_bar(&mut cv, w as f32 - s(136.0), s(151.0), w as f32 - s(54.0), s(161.0), nos_f, 0x0088ff, 0x80f0ff, 0x1d2538, 0.96);

    cv.finish()
}

// ============================================================================
// STYLE 29: CONCEPT 8 — SLIMLINE EDGE BAR (ULTRA-COMPACT HORIZONTAL STRIP)
// ============================================================================
fn render_concept_slimline_bar(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(588.0).round() as i32;
    let h = s(68.0).round() as i32;
    let mut cv = Canvas::new(w, h);

    let (l, t, r, b) = (s(6.0), s(8.0), w as f32 - s(6.0), h as f32 - s(6.0));
    cv.fill_chamfer_box(l, t, r, b, s(12.0), 0x0d1018, 0.82);
    cv.stroke_chamfer_box(
        l, t, r, b, s(12.0), s(1.1),
        |px, _| lerp_col(0x6e6250, 0xc4a474, (0.5 - ((px / w as f32) - 0.5).abs()).clamp(0.0, 0.5) * 2.0),
        0.62,
    );

    // 1. Left: 0..7 segmented horizontal RPM bar with numbers above
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let (rl_x, rr_x) = (s(22.0), s(132.0));
    let max_k = inp.rpm_top_k.clamp(6, 8);
    for i in 0..=max_k {
        let fx = i as f32 / max_k as f32;
        let nx = rl_x + fx * (rr_x - rl_x);
        let red = i >= max_k - 1;
        cv.text(i.to_string(), nx - s(6.0), s(14.0), nx + s(6.0), s(26.0), if red { 0xff5a4f } else { 0x9aa4b4 }, s(7.8), 600, false, DT_CENTER);
    }
    cv.seg_bar(
        rl_x, s(30.0), rr_x, s(45.0), 14, s(1.8), 0.0, rpm_f,
        |f| if f < 0.72 { lerp_col(0xd8cfc2, 0xf8f4ec, f / 0.72) }
            else if f < 0.86 { 0xffb84d }
            else { 0xff453a },
        0x262934,
    );
    let cur_x = rl_x + rpm_f * (rr_x - rl_x);
    cv.glow(cur_x, s(37.5), s(7.0), 0xffb84d, 0.45);
    cv.line(cur_x, s(27.0), cur_x, s(48.0), s(1.1), 0xfff5e0, 0.96);

    // 2. Bold Gear (D4)
    let g_col = if inp.near_redline && inp.blink { 0xff453a } else { 0xf4f0e8 };
    cv.text(gear_prefixed_str(inp, 'D'), s(138.0), s(18.0), s(182.0), s(52.0), g_col, s(22.0), 700, false, DT_CENTER);

    // 3. 3 compact headlight lamps (ALTO / BAIXO / AUTO) with crisp spacing
    draw_headlight_trio(&mut cv, s(202.0), s(30.0), s(30.0), k * 0.72, inp, 0x525b6e, true);

    // 4. Center bold speed + KM/H
    cv.text(format!("{}", inp.speed_display.round() as u32), s(286.0), s(12.0), s(358.0), s(46.0), 0xfafcff, s(30.0), 700, false, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), s(294.0), s(44.0), s(350.0), s(56.0), 0x8d97a8, s(8.0), 600, false, DT_CENTER);

    // 5. Turn arrows + Engine icon + Top-down car + PORTAS: OK
    let (lc, ll, rc, rl, raw_eng_col, eng_lit, _hc, _hl, _dc, _dl, _ltc, _ltl) = lamp_colors(inp, 0x586274);
    let eng_col = if !inp.cl.engine_on { 0x586274 } else if eng_lit { raw_eng_col } else { 0xd8cfc2 };
    draw_turn_arrow(&mut cv, s(372.0), s(35.0), k * 0.68, true, lc, ll);
    draw_turn_arrow(&mut cv, s(392.0), s(35.0), k * 0.68, false, rc, rl);

    if eng_lit { cv.glow(s(420.0), s(35.0), s(8.0), eng_col, 0.30); }
    draw_engine_icon(&mut cv, s(420.0), s(35.0), k * 0.72, eng_col);

    draw_topdown_car_vertical(&mut cv, s(454.0), s(30.0), k * 0.50, 0x1a202c, 0xd4dce8, &inp.cl, inp.blink, true);
    let (d_txt, d_col) = doors_status_text(inp, true);
    cv.text(d_txt, s(428.0), s(45.0), s(480.0), s(56.0), if inp.cl.door_open { d_col } else { 0x9aa4b4 }, s(6.5), 700, false, DT_CENTER);

    // 6. Right: stacked COMB. & NITRO micro-bars
    let fuel_f = inp.fuel_shown.unwrap_or(0.0).clamp(0.0, 1.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff453a } else { 0xe8dfd2 };
    draw_fuel_icon(&mut cv, s(494.0), s(26.0), k * 0.56, f_col);
    cv.text(if inp.pt { "COMB." } else { "FUEL" }, s(504.0), s(14.0), s(568.0), s(24.0), 0x9aa4b4, s(6.8), 700, false, DT_LEFT);
    draw_smooth_bar(&mut cv, s(504.0), s(26.0), s(568.0), s(29.5), fuel_f, f_col, 0xc4a474, 0x2c303c, 0.85);

    let nos_f = inp.nitro_frac();
    let n_col = if inp.has_nitro() { 0x7dd3fc } else { 0x626c80 };
    draw_nitro_icon(&mut cv, s(494.0), s(46.0), k * 0.56, n_col);
    cv.text("NITRO", s(504.0), s(35.0), s(568.0), s(45.0), 0x9aa4b4, s(6.8), 700, false, DT_LEFT);
    draw_smooth_bar(&mut cv, s(504.0), s(47.0), s(568.0), s(50.5), nos_f, 0x7dd3fc, 0xffd166, 0x2c303c, 0.85);

    cv.finish()
}

// ============================================================================
// STYLES 30..=33: RACING-GAME HUDS (arcade street, circuit sim, drift, night neon)
// ============================================================================

fn redline_k(inp: &SpeedoInput<'_>, max_k: i32) -> i32 {
    (inp.redline_frac * max_k as f32).ceil() as i32
}

// STYLE 30: ARCADE STREET (270° segmented RPM ring, big italic speed, slanted gear tag, nitro bar)
fn render_racing_arcade_street(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(260.0).round() as i32;
    let mut cv = Canvas::new(w, w);
    let (cx, cy) = (w as f32 * 0.5, w as f32 * 0.5);
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let red = inp.redline_frac;

    cv.circle(cx, cy, s(122.0), 0x07080e, 0.84);
    draw_curved_rpm_segments(
        &mut cv, cx, cy, s(100.0), s(117.0), 225.0, 270.0, 36, 2.4, rpm_f,
        |f| if f >= red { 0xff2d3a } else { lerp_col(0xf4f6fb, 0xffa21a, f / red.max(0.01)) },
        |f| if f >= red { 0x4a1418 } else { 0x262a36 },
        0.98,
        0.78,
    );
    let max_k = inp.rpm_top_k.clamp(5, 12);
    draw_rpm_ticks_and_nums(
        &mut cv, cx, cy, s(88.0), s(96.0), s(77.0), 225.0, 270.0, max_k, redline_k(inp, max_k),
        0xc9d2e0, 0xff2d3a, 0xe8eef8, s(11.0), k,
    );
    draw_arc_pointer(&mut cv, cx, cy, s(86.0), s(120.0), 225.0 - rpm_f * 270.0, s(2.2), 0xff7a1a, 0xff4a1a);

    cv.text(speed_text(inp), cx - s(70.0), cy - s(40.0), cx + s(70.0), cy + s(18.0), 0xffffff, s(56.0), 900, true, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(40.0), cy + s(16.0), cx + s(40.0), cy + s(32.0), 0x9aa4b8, s(11.0), 700, true, DT_CENTER);

    let g_bg = if inp.near_redline && inp.blink { 0xff2d3a } else { 0xff7a1a };
    cv.fill_slanted(cx - s(22.0), cy + s(38.0), cx + s(16.0), cy + s(68.0), s(6.0), g_bg, 0.96);
    cv.text(inp.gear_str(), cx - s(22.0), cy + s(38.0), cx + s(22.0), cy + s(68.0), 0x0a0a10, s(24.0), 900, true, DT_CENTER);

    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff2d3a } else { 0xffa21a };
    draw_fuel_icon(&mut cv, cx - s(56.0), cy + s(87.0), k * 0.78, f_col);
    draw_smooth_bar(&mut cv, cx - s(44.0), cy + s(84.0), cx + s(54.0), cy + s(90.0), fuel_f, f_col, 0xffe14d, 0x1c2030, 0.95);
    let n_col = if inp.has_nitro() { 0x38c8ff } else { 0x4b5368 };
    draw_nitro_icon(&mut cv, cx - s(56.0), cy + s(101.0), k * 0.78, n_col);
    draw_smooth_bar(&mut cv, cx - s(44.0), cy + s(98.0), cx + s(54.0), cy + s(104.0), inp.nitro_frac(), 0x00b4ff, 0x9b5cff, 0x1c2030, 0.95);

    cv.finish()
}

// STYLE 31: CIRCUIT SIM (needle tachometer with numbered scale, shift lights, big gear, telemetry bars)
fn render_racing_circuit_sim(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(360.0).round() as i32, s(200.0).round() as i32);
    let mut cv = Canvas::new(w, h);
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let red = inp.redline_frac;

    cv.fill_rrect(s(4.0), s(4.0), w as f32 - s(4.0), h as f32 - s(4.0), s(18.0), 0x0a0d12, 0.88);
    cv.stroke_rrect(s(4.0), s(4.0), w as f32 - s(4.0), h as f32 - s(4.0), s(18.0), s(1.2), |_, py| lerp_col(0x4a5468, 0x1f2530, py / h as f32), 0.90);

    // Tachometer
    let (cx, cy) = (s(104.0), s(104.0));
    cv.circle(cx, cy, s(88.0), 0x05070a, 0.92);
    cv.draw_arc(cx, cy, s(84.0), s(87.0), 0.0, 359.5, 1.0, |_| 0x5a6477, |_| 0x5a6477, 0.90);
    cv.draw_arc(cx, cy, s(72.0), s(80.0), 210.0 - red * 240.0, (1.0 - red) * 240.0, 1.0, |_| 0xc8202e, |_| 0xc8202e, 0.80);
    cv.draw_arc(cx, cy, s(64.0), s(68.0), 210.0, 240.0, rpm_f, |f| lerp_col(0x2fd3ff, 0xffffff, f), |_| 0x1a1f28, 0.95);
    let max_k = inp.rpm_top_k.clamp(5, 12);
    draw_rpm_ticks_and_nums(
        &mut cv, cx, cy, s(72.0), s(81.0), s(54.0), 210.0, 240.0, max_k, redline_k(inp, max_k),
        0xd8dee8, 0xff3040, 0xf2f5fa, s(11.0), k,
    );
    let rad = (210.0 - rpm_f * 240.0f32).to_radians();
    let (nx, ny) = (cx + rad.cos() * s(80.0), cy - rad.sin() * s(80.0));
    cv.glow((cx + nx) * 0.5, (cy + ny) * 0.5, s(30.0), 0xff5a1f, 0.18);
    cv.line(cx, cy, nx, ny, s(1.6), 0xff5a1f, 0.98);
    cv.circle(cx, cy, s(8.0), 0x1c2028, 0.98);
    cv.circle(cx, cy, s(3.5), 0xff5a1f, 0.98);
    cv.text("x1000 RPM", cx - s(40.0), cy + s(26.0), cx + s(40.0), cy + s(40.0), 0x7d8798, s(9.0), 700, false, DT_CENTER);

    // Shift lights
    for i in 0..10 {
        let frac = i as f32 / 9.0;
        let x = s(216.0 + i as f32 * 13.5);
        let (col, lit) = if inp.near_redline {
            (0x3a8bff, inp.blink)
        } else {
            (if i < 4 { 0x2ee86b } else if i < 7 { 0xffd23a } else { 0xff3040 }, rpm_f >= 0.55 + frac * 0.4 * red)
        };
        if lit {
            cv.glow(x, s(26.0), s(7.0), col, 0.5);
            cv.circle(x, s(26.0), s(4.0), col, 0.98);
        } else {
            cv.circle(x, s(26.0), s(3.6), 0x262b36, 0.90);
        }
    }

    // Gear + speed
    let g_col = if inp.near_redline && inp.blink { 0xff3040 } else { 0xffffff };
    cv.text(inp.gear_str(), s(206.0), s(38.0), s(270.0), s(114.0), g_col, s(64.0), 800, false, DT_CENTER);
    cv.text(if inp.pt { "MARCHA" } else { "GEAR" }, s(206.0), s(114.0), s(270.0), s(128.0), 0x7d8798, s(9.0), 700, false, DT_CENTER);
    cv.text(speed_text(inp), s(270.0), s(50.0), s(346.0), s(98.0), 0xffffff, s(34.0), 800, false, DT_RIGHT);
    cv.text(inp.unit.to_uppercase(), s(270.0), s(98.0), s(346.0), s(114.0), 0x7d8798, s(10.0), 700, false, DT_RIGHT);
    cv.line(s(212.0), s(140.0), s(346.0), s(140.0), s(0.6), 0x2a303c, 0.9);

    // Fuel + nitro
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff3040 } else { 0xffd23a };
    draw_fuel_icon(&mut cv, s(220.0), s(158.0), k * 0.78, f_col);
    draw_smooth_bar(&mut cv, s(234.0), s(155.0), s(300.0), s(161.0), fuel_f, f_col, 0xfff1b0, 0x1c2230, 0.95);
    cv.text(inp.fuel_pct_str(), s(302.0), s(150.0), s(346.0), s(166.0), 0xe6ebf2, s(10.0), 700, false, DT_RIGHT);
    let n_col = if inp.has_nitro() { 0x38c8ff } else { 0x4b5368 };
    draw_nitro_icon(&mut cv, s(220.0), s(180.0), k * 0.78, n_col);
    draw_smooth_bar(&mut cv, s(234.0), s(177.0), s(300.0), s(183.0), inp.nitro_frac(), 0x00b4ff, 0x80f0ff, 0x1c2230, 0.95);
    cv.text(inp.nitro_short_str(), s(302.0), s(172.0), s(346.0), s(188.0), 0xe6ebf2, s(10.0), 700, false, DT_RIGHT);

    cv.finish()
}

// STYLE 32: DRIFT BOOST (slanted plate, ascending RPM bars, huge italic speed, slanted gear, vertical boost meter)
fn render_racing_drift_boost(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let (w, h) = (s(420.0).round() as i32, s(150.0).round() as i32);
    let mut cv = Canvas::new(w, h);
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let red = inp.redline_frac;
    let r = w as f32 - s(30.0);

    cv.fill_slanted(s(12.0), s(8.0), r, h as f32 - s(8.0), s(18.0), 0x0b0b10, 0.86);
    cv.fill_slanted(s(12.0), h as f32 - s(14.0), r, h as f32 - s(8.0), s(1.0), 0xff3d7f, 0.95);

    cv.ascending_rpm_bars(
        s(38.0), s(58.0), r - s(62.0), s(6.0), s(30.0), 20, s(3.0), s(6.0), rpm_f,
        |f| if f >= red { 0xff2a3d } else { lerp_col(0xffe14d, 0xff7a1a, f / red.max(0.01)) },
        |f| if f >= red { 0x3a1418 } else { 0x2a2a34 },
    );

    cv.text(speed_text(inp), s(36.0), s(58.0), s(220.0), s(132.0), 0xffffff, s(66.0), 900, true, DT_RIGHT);
    cv.text(inp.unit.to_uppercase(), s(226.0), s(104.0), s(284.0), s(124.0), 0xb4b4c4, s(12.0), 700, true, DT_LEFT);

    let g_bg = if inp.near_redline && inp.blink { 0xff2a3d } else { 0xffe14d };
    cv.fill_slanted(s(290.0), s(66.0), s(340.0), s(126.0), s(10.0), g_bg, 0.96);
    cv.text(inp.gear_str(), s(294.0), s(66.0), s(346.0), s(126.0), 0x0b0b10, s(42.0), 900, true, DT_CENTER);

    // Vertical nitro and fuel meters
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let (bt, bb) = (s(70.0), s(124.0));
    let seg_h = (bb - bt - s(2.0) * 7.0) / 8.0;
    let meters: [(f32, f32, u32, u32); 2] = [
        (s(352.0), inp.nitro_frac(), 0x00c8ff, 0xb26bff),
        (s(372.0), fuel_f, if low_fuel { 0xff2a3d } else { 0xff7a1a }, if low_fuel { 0xff2a3d } else { 0xffe14d }),
    ];
    for (bl, frac, c0, c1) in meters {
        for i in 0..8 {
            let y1 = bb - i as f32 * (seg_h + s(2.0));
            let f = (i as f32 + 0.5) / 8.0;
            let lit = frac > 0.005 && (i as f32 / 8.0) < frac;
            let col = if lit { lerp_col(c0, c1, f) } else { 0x2a2a34 };
            cv.fill_slanted(bl, y1 - seg_h, bl + s(14.0), y1, s(2.0), col, if lit { 0.96 } else { 0.6 });
        }
    }
    draw_nitro_icon(&mut cv, s(359.0), bt - s(10.0), k * 0.7, if inp.has_nitro() { 0x38c8ff } else { 0x4b5368 });
    draw_fuel_icon(&mut cv, s(379.0), bt - s(10.0), k * 0.7, if low_fuel { 0xff2a3d } else { 0xffa21a });

    cv.finish()
}

// STYLE 33: NIGHT RUN NEON (glowing 300° needle dial, neon gradient RPM band, nitro inner arc, gear pod)
fn render_racing_night_run(inp: &SpeedoInput<'_>) -> Option<(i32, i32, Vec<u32>)> {
    let k = (inp.client_h as f32 / 1080.0).clamp(0.7, 2.5);
    let s = |v: f32| v * k;
    let w = s(250.0).round() as i32;
    let mut cv = Canvas::new(w, w);
    let (cx, cy) = (w as f32 * 0.5, w as f32 * 0.5);
    let rpm_f = (inp.rpm_shown / inp.rpm_top).clamp(0.0, 1.0);
    let red = inp.redline_frac;

    cv.circle(cx, cy, s(118.0), 0x06040e, 0.86);
    cv.glow(cx, cy, s(120.0), 0x7a2cff, 0.14);
    cv.draw_arc(cx, cy, s(112.0), s(115.0), 0.0, 359.5, 1.0, |f| lerp_col(0x00e5ff, 0xff2fd0, f), |_| 0, 0.90);
    cv.draw_arc(
        cx, cy, s(92.0), s(104.0), 240.0, 300.0, rpm_f,
        |f| if f >= red { 0xff2f5a } else { lerp_col(0x00e5ff, 0xff2fd0, f / red.max(0.01)) },
        |_| 0x1a1630,
        0.96,
    );
    let max_k = inp.rpm_top_k.clamp(5, 12);
    draw_rpm_ticks_and_nums(
        &mut cv, cx, cy, s(83.0), s(90.0), s(72.0), 240.0, 300.0, max_k, redline_k(inp, max_k),
        0x9fa8ff, 0xff2f5a, 0xe6e9ff, s(10.0), k,
    );
    cv.draw_arc(cx, cy, s(56.0), s(60.0), 220.0, 80.0, inp.nitro_frac(), |f| lerp_col(0x00c8ff, 0x9b5cff, f), |_| 0x1a1630, 0.95);
    // Fuel fills bottom-up on the right, mirroring the nitro arc
    let fuel_f = inp.fuel_shown.unwrap_or(0.0);
    let low_fuel = inp.fuel_shown.is_some() && !inp.cl.infinite_fuel && fuel_f <= 0.20;
    let f_col = if low_fuel { 0xff2f5a } else { 0xffb020 };
    cv.draw_arc(cx, cy, s(56.0), s(60.0), 40.0, 80.0, 1.0, |f| if 1.0 - f < fuel_f { lerp_col(f_col, 0xff2fd0, f) } else { 0x1a1630 }, |_| 0x1a1630, 0.95);
    draw_nitro_icon(&mut cv, cx - s(47.0), cy - s(34.0), k * 0.72, if inp.has_nitro() { 0x38c8ff } else { 0x4b5368 });
    draw_fuel_icon(&mut cv, cx + s(47.0), cy - s(34.0), k * 0.72, f_col);
    draw_arc_pointer(&mut cv, cx, cy, s(14.0), s(104.0), 240.0 - rpm_f * 300.0, s(1.8), 0xffffff, 0xff2fd0);
    cv.circle(cx, cy, s(9.0), 0xff2fd0, 0.95);
    cv.circle(cx, cy, s(6.0), 0x06040e, 0.98);

    cv.text(speed_text(inp), cx - s(60.0), cy + s(14.0), cx + s(60.0), cy + s(54.0), 0xffffff, s(38.0), 800, true, DT_CENTER);
    cv.text(inp.unit.to_uppercase(), cx - s(40.0), cy + s(52.0), cx + s(40.0), cy + s(66.0), 0xa59ccc, s(10.0), 700, false, DT_CENTER);

    let g_ring = if inp.near_redline && inp.blink { 0xff2f5a } else { 0x00e5ff };
    let gy = cy + s(100.0);
    cv.glow(cx, gy, s(26.0), g_ring, 0.35);
    cv.circle(cx, gy, s(18.0), g_ring, 0.95);
    cv.circle(cx, gy, s(15.5), 0x120a24, 0.98);
    cv.text(inp.gear_str(), cx - s(16.0), gy - s(15.0), cx + s(16.0), gy + s(15.0), 0xffffff, s(20.0), 900, false, DT_CENTER);

    cv.finish()
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> SpeedoInput<'static> {
        SpeedoInput {
            client_h: 1080,
            speed_display: 126.0,
            speed_kmh: 126.0,
            top_kmh: 260.0,
            shown_kmh: 126.0,
            unit: "km/h",
            unit_ratio: 1.0,
            rpm_val: 5800.0,
            rpm_shown: 5800.0,
            rpm_top: 8000.0,
            rpm_top_k: 8,
            redline_frac: 0.85,
            near_redline: false,
            fuel_shown: Some(0.78),
            cl: ClusterState {
                fuel: Some(0.78),
                infinite_fuel: false,
                rpm: Some(5800.0),
                max_rpm: 8000.0,
                gear: 4,
                engine_health: 0.96,
                tank_health: 1.0,
                engine_on: true,
                door_open: false,
                ind_left: true,
                ind_right: false,
                hazards: false,
                lights_auto: true,
                lights_on: true,
                high_beam: false,
                nitrous: false,
                nitrous_level: Some(0.68),
            },
            radio: crate::media::RadioHudInfo::default(),
            blink: true,
            pt: true,
        }
    }

    #[test]
    fn renders_all_fourteen_new_dashboard_variants() {
        let inp = sample_input();
        for idx in 1..STYLE_COUNT {
            STYLE.store(idx, Ordering::Relaxed);
            let out = render_variant(&inp).expect("variant should render");
            assert!(out.0 > 0 && out.1 > 0, "variant {idx} dims={:?}", (out.0, out.1));
            assert_eq!(out.2.len(), (out.0 * out.1) as usize);
            assert!(out.2.iter().any(|&p| (p >> 24) > 200), "variant {idx} should have opaque pixels");
        }
        STYLE.store(0, Ordering::Relaxed);
        assert!(render_variant(&inp).is_none());
    }

    #[test]
    fn gauge_origins_stay_within_screen_and_avoid_overlays() {
        for (cw, ch) in [(1920, 1080), (3440, 1440), (1280, 720)] {
            let (gw, gh) = (360, 210);
            let mut coords = Vec::new();
            for pos in 0..POS_COUNT {
                let (x, y) = gauge_origin(pos, 0, 0, cw, ch, gw, gh);
                assert!(x >= 0 && x + gw <= cw, "pos {pos} x={x} out of {cw}");
                assert!(y >= 0 && y + gh <= ch, "pos {pos} y={y} out of {ch}");
                coords.push((x, y));
            }
            // Right-above-alerts (4) must sit well above Bottom-right (0)
            assert!(coords[4].1 + 100 < coords[0].1);
            // Above-minimap (3) must sit well above bottom edge
            assert!(coords[3].1 + gh < ch - 120);
            // Right-of-minimap (2) must sit clear of the bottom-left radar
            assert!(coords[2].0 > cw / 10);
            // Bottom-center (1) and Top-center (6) share horizontal center
            assert_eq!(coords[1].0, coords[6].0);
        }
    }

    #[test]
    fn radio_bar_adapts_layout_and_states_cleanly() {
        use crate::media::{RadioHudInfo, RadioHudStatus};
        let mut inp = sample_input();
        inp.client_h = 1440; // Ultrawide 3440x1440 vertical scale check
        let base = render_style(22, &inp).expect("base style 22");

        // NoRadio adds zero height.
        inp.radio = RadioHudInfo { status: RadioHudStatus::NoRadio, ..Default::default() };
        let no_radio = render_style(22, &inp).expect("no_radio");
        assert_eq!(no_radio.1, base.1);

        // Station-only Playing adds compact single-line pill (no empty track space).
        inp.radio = RadioHudInfo {
            status: RadioHudStatus::Playing,
            station: Some("Gloriana Blues Radio".into()),
            station_index: Some(8),
            ..Default::default()
        };
        let station_only = render_style(22, &inp).expect("station_only");
        assert!(station_only.1 > base.1);
        assert!(station_only.2.starts_with(&base.2));
        assert!(station_only.2[base.2.len()..].iter().any(|p| *p != 0));

        // Off and Retuning share the same compact pill height.
        inp.radio = RadioHudInfo { status: RadioHudStatus::Off, ..Default::default() };
        let off = render_style(22, &inp).expect("off");
        assert_eq!(off.1, station_only.1);
        inp.radio = RadioHudInfo { status: RadioHudStatus::Retuning, ..Default::default() };
        let retuning = render_style(22, &inp).expect("retuning");
        assert_eq!(retuning.1, station_only.1);

        // When track + duration/progress become available, bar expands cleanly without clipping.
        inp.radio = RadioHudInfo {
            status: RadioHudStatus::Playing,
            station: Some("Emotion".into()),
            station_index: Some(6),
            title: Some("Sample Title".into()),
            artist: Some("Sample Artist".into()),
            playtime_ms: Some(45_000),
            duration_ms: Some(180_000),
        };
        let with_track = render_style(22, &inp).expect("with_track");
        assert!(with_track.1 > station_only.1);
        assert_eq!(with_track.2.len(), (with_track.0 * with_track.1) as usize);
    }
}
