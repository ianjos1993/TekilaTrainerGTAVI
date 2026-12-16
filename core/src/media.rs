// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Native radio & media telemetry investigation (`MediaState`).
//!
//! Design goals:
//! - Strictly validate every native return before exposing anything to a HUD.
//! - NEVER interpret an integer or 32-bit hash as a string pointer without proof:
//!   a 64-bit return is only promoted to `ReturnKind::ProvenCString` after passing
//!   `VirtualQuery` (committed, readable, non-guard) + `ReadProcessMemory` + NUL-terminated
//!   printable UTF-8 checks (and 32-bit values with `hi32 == 0` are never dereferenced
//!   unless the address lies inside the mapped game image).
//! - Resolve vehicle radio text hashes against local labels only.
//! - Provide a clean runtime resolver pipeline (runtime text-table hook + optional external
//!   `radio-catalog.tsv` beside the DLL; zero game text tables committed to this repo).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualQuery,
};

use crate::garage::joaat;
use crate::log;
use crate::mem::{read, read_bytes};
use crate::scriptthread::{self, native};

/// Expected PE `TimeDateStamp` for build 1.0.2.1 (`0x6AF8_B194`).
pub const EXPECTED_PE_TIMESTAMP: u32 = 1_794_606_036;

/// Confirmed radio natives for build 1.0.2.1.
pub const GET_PLAYER_RADIO_STATION_INDEX: u64 = 0x3F95_236C_1750_883B;
pub const GET_RADIO_STATION_NAME: u64 = 0xFB93_5746_4D71_35EA;
pub const GET_MUSIC_PLAYTIME: u64 = 0x3BEB_AF84_185F_2DC2;
pub const DOES_PLAYER_VEH_HAVE_RADIO: u64 = 0x0045_375E_EF69_681D;
pub const IS_RADIO_RETUNING: u64 = 0xB5DE_B19A_5EAE_58C6;
/// Medium-confidence radio native: classify return safely, never cast to pointer.
pub const GET_PLAYER_RADIO_STATION_GENRE: u64 = 0x0329_D4DB_2FC4_C2D5;

// Build 1.0.2.1: both handlers copy a single 16-byte entity and return a signed label hash.
const SONG_TEXT: u64 = 0x2698153DBC2B0B9A;
const ARTIST_TEXT: u64 = 0x4561E0BA4D1CE9CA;
static TEXT_READY: AtomicBool = AtomicBool::new(false);
type SongIndex = HashMap<(u32,u32), (i32,String,String)>;
static SONGS: OnceLock<SongIndex> = OnceLock::new();

fn song_index(text: &str) -> SongIndex {
    let labels: HashMap<u32,&str> = text.lines().filter_map(|row| {
        let (key, value) = row.split_once('\t')?;
        let name = value.trim();
        if name.is_empty() { return None; }
        Some((u32::from_str_radix(key.trim(), 16).ok()?,name))
    }).collect();
    if labels.is_empty() { return HashMap::new(); }
    // Index offline text pairs once. Ignore unknown IDs and mixed results during a song change.
    (2..20000).filter_map(|id| {
        let title = joaat(&format!("{id}s"));
        let artist = joaat(&format!("{id}a"));
        Some(((title,artist),(id,labels.get(&title)?.to_string(),labels.get(&artist)?.to_string())))
    }).collect()
}

#[test]
fn radio_labels_match_only_the_same_track() {
    let songs = song_index("24AE3975\tSong\n8DFF0C35\tArtist\n055C45DF\tOther");
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[&(0x24ae3975,0x8dff0c35)].0,1049);
    assert!(!songs.contains_key(&(0x24ae3975,0x055c45df)));
}

/// Unnamed vehicle-name candidates (static binding inspection only; NEVER invoked without validation).
pub const CANDIDATE_GET_DISPLAY_NAME_FROM_VEHICLE_MODEL: u64 = 0x040A_2DCC_D0A3_E2E6;
pub const CANDIDATE_GET_MAKE_NAME_FROM_VEHICLE_MODEL: u64 = 0xFE41_ADD8_B7FE_CF66;
const CANDIDATE_DYNAMIC_CALL_ENABLED: bool = false;

const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const POLL_INTERVAL_MS: u64 = 500;
const MAX_CSTR_BYTES: usize = 96;
const READABLE_PROTECT_MASK: u32 = PAGE_READONLY
    | PAGE_READWRITE
    | PAGE_WRITECOPY
    | PAGE_EXECUTE_READ
    | PAGE_EXECUTE_READWRITE
    | PAGE_EXECUTE_WRITECOPY;

/// Strict runtime classification of a raw 64-bit native return slot (`ret[0]`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ReturnKind {
    #[default]
    NotProbed,
    /// `ret[0] == 0` (null pointer or zero integer).
    Zero,
    /// Small signed/unsigned integer (`-65536..=65535`, including sign-extended `hi32 == 0xFFFF_FFFF`).
    SmallInt(i32),
    /// 32-bit non-small value (`hi32 == 0`) — likely a JOAAT hash, text key hash, or numeric ID.
    /// Never dereferenced as a pointer outside the mapped game image.
    HashOrInt32(u32),
    /// Proven 64-bit pointer into committed readable memory containing a NUL-terminated printable UTF-8 C-string.
    ProvenCString {
        ptr: u64,
        in_game_image: bool,
        text: String,
    },
    /// 64-bit value that failed memory/UTF-8 proof — never treated as a string.
    UnprovenU64(u64),
}

impl ReturnKind {
    pub fn proven_str(&self) -> Option<&str> {
        match self {
            Self::ProvenCString { text, .. } => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn hash_u32(&self) -> Option<u32> {
        match self {
            Self::HashOrInt32(h) => Some(*h),
            Self::ProvenCString { text, .. } => Some(joaat(text)),
            _ => None,
        }
    }

    pub fn summary(&self) -> String {
        match self {
            Self::NotProbed => "not_probed".into(),
            Self::Zero => "zero(0)".into(),
            Self::SmallInt(v) => format!("small_int({v}, {:#x})", *v as u32),
            Self::HashOrInt32(h) => format!("hash_or_u32({h:#010x} / {h})"),
            Self::ProvenCString { ptr, in_game_image, text } => {
                let loc = if *in_game_image { "image" } else { "mem" };
                format!("proven_cstr({ptr:#x} [{loc}] = {text:?})")
            }
            Self::UnprovenU64(v) => format!("unproven_u64({v:#018x})"),
        }
    }
}

/// Static binding inspection for a native hash (read-only; never invokes the handler).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NativeBindingInfo {
    pub name: &'static str,
    pub hash: u64,
    pub bound: bool,
    pub rva: Option<u64>,
    pub prologue_hex: String,
}

/// Static read-only byte dump of an unconfirmed native handler and its direct relative call/jmp targets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StaticHandlerDump {
    pub rva: Option<u64>,
    pub thunk_hex: String,
    pub targets: Vec<(usize, u8, u64, String)>,
}

/// Deduplicated history entry of observed `(station_index, station_hash)` pairs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationObservation {
    pub index: i32,
    pub hash: Option<u32>,
    pub raw_summary: String,
    pub genre: Option<i32>,
    pub display: Option<String>,
}

/// Candidate localized text label keys/hashes derived from a numeric track ID.
/// In the engine's localized text tables, track titles and artists follow `<id>S` (song) and `<id>A` (artist).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackLabelCandidates {
    pub track_id: i32,
    pub title_key: String,
    pub title_hash: u32,
    pub artist_key: String,
    pub artist_hash: u32,
}

impl TrackLabelCandidates {
    pub fn from_track_id(track_id: i32) -> Self {
        let title_key = format!("{track_id}S");
        let artist_key = format!("{track_id}A");
        let title_hash = joaat(&title_key.to_ascii_lowercase());
        let artist_hash = joaat(&artist_key.to_ascii_lowercase());
        Self { track_id, title_key, title_hash, artist_key, artist_hash }
    }
}

/// Complete radio & media investigation state.
/// HUD renderers should only consume `station_display` / `title_display` / `artist_display`
/// once `validated_for_hud` is `true`.
#[derive(Clone, Debug, Default)]
pub struct MediaState {
    pub pe_timestamp: u32,
    pub pe_timestamp_match: bool,
    pub bindings: Vec<NativeBindingInfo>,
    pub candidate_static_dump: Option<StaticHandlerDump>,

    pub in_vehicle: bool,
    pub veh_has_radio: Option<bool>,
    pub radio_retuning: Option<bool>,
    pub radio_off: bool,

    pub station_index_raw: Option<u64>,
    pub station_index: Option<i32>,

    pub station_name_raw: Option<[u64; 4]>,
    pub station_name_return: ReturnKind,
    pub station_key_hash: Option<u32>,

    pub station_genre_raw: Option<u64>,
    pub station_genre_return: ReturnKind,
    pub station_genre: Option<i32>,

    pub playtime_raw: Option<u64>,
    pub playtime_ms: Option<i32>,
    pub playtime_delta_ms: Option<i32>,
    pub playtime_advancing: bool,

    pub candidate_probed: bool,
    pub candidate_raw: Option<[u64; 4]>,
    pub candidate_return: ReturnKind,
    pub track_id: Option<i32>,
    pub song_hashes: Option<(u32,u32)>,
    pub track_labels: Option<TrackLabelCandidates>,

    /// Deduplicated runtime history of observed radio stations and hashes.
    pub observed_stations: Vec<StationObservation>,

    /// Resolved human-readable values (only from proven C-string, runtime text table, or external catalog).
    pub station_display: Option<String>,
    pub title_display: Option<String>,
    pub artist_display: Option<String>,

    /// Gate: stays `false` until live runtime returns are proven coherent and safe.
    pub validated_for_hud: bool,
}

/// Optional runtime text-table resolver hook (`hash -> localized string`).
/// Plug in once the build's localized text lookup native or internal function is verified.
pub type TextResolverFn = fn(u32) -> Option<String>;

static TEXT_RESOLVER: Mutex<Option<TextResolverFn>> = Mutex::new(None);
static STATE: Mutex<MediaState> = Mutex::new(MediaState {
    pe_timestamp: 0,
    pe_timestamp_match: false,
    bindings: Vec::new(),
    candidate_static_dump: None,
    in_vehicle: false,
    veh_has_radio: None,
    radio_retuning: None,
    radio_off: true,
    station_index_raw: None,
    station_index: None,
    station_name_raw: None,
    station_name_return: ReturnKind::NotProbed,
    station_key_hash: None,
    station_genre_raw: None,
    station_genre_return: ReturnKind::NotProbed,
    station_genre: None,
    playtime_raw: None,
    playtime_ms: None,
    playtime_delta_ms: None,
    playtime_advancing: false,
    candidate_probed: false,
    candidate_raw: None,
    candidate_return: ReturnKind::NotProbed,
    track_id: None,
    song_hashes: None,
    track_labels: None,
    observed_stations: Vec::new(),
    station_display: None,
    title_display: None,
    artist_display: None,
    validated_for_hud: false,
});

static INIT_DONE: AtomicBool = AtomicBool::new(false);
static PE_TIMESTAMP_OK: AtomicBool = AtomicBool::new(false);
static NEXT_POLL_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct PollTracker {
    last_station_index: Option<i32>,
    last_station_summary: String,
    last_genre_summary: String,
    last_has_radio: Option<bool>,
    last_retuning: Option<bool>,
    last_playtime: Option<(i32, u64)>,
    last_advancing: Option<bool>,
    last_in_vehicle: Option<bool>,
}

static TRACKER: Mutex<PollTracker> = Mutex::new(PollTracker {
    last_station_index: None,
    last_station_summary: String::new(),
    last_genre_summary: String::new(),
    last_has_radio: None,
    last_retuning: None,
    last_playtime: None,
    last_advancing: None,
    last_in_vehicle: None,
});

/// Optional external runtime catalog (`radio-catalog.tsv` beside the DLL; never committed to this repo).
/// Format (tab-separated, `#` comments allowed):
/// - `station\t<index | key | 0xHash>\t<Display Name>`
/// - `track\t<track_id | 0xHash>\t<Title>\t<Artist>`
#[derive(Default, Clone, Debug)]
pub struct RadioCatalog {
    pub stations_by_index: HashMap<i32, String>,
    pub stations_by_key: HashMap<String, String>,
    pub stations_by_hash: HashMap<u32, String>,
    pub tracks_by_id: HashMap<i32, (String, String)>,
    pub tracks_by_hash: HashMap<u32, (String, String)>,
}

static CATALOG: OnceLock<RadioCatalog> = OnceLock::new();

impl RadioCatalog {
    pub fn parse(text: &str) -> Self {
        let mut cat = Self::default();
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
            if cols.len() < 3 {
                continue;
            }
            match cols[0].to_ascii_lowercase().as_str() {
                "station" => {
                    let id = cols[1];
                    let display = cols[2].to_string();
                    if display.is_empty() {
                        continue;
                    }
                    if let Some(hex) = id.strip_prefix("0x").or_else(|| id.strip_prefix("0X")) {
                        if let Ok(h) = u32::from_str_radix(hex, 16) {
                            cat.stations_by_hash.insert(h, display);
                        }
                    } else if let Ok(idx) = id.parse::<i32>() {
                        cat.stations_by_index.insert(idx, display);
                    } else {
                        cat.stations_by_hash.insert(joaat(id), display.clone());
                        cat.stations_by_key.insert(id.to_ascii_uppercase(), display);
                    }
                }
                "track" if cols.len() >= 4 => {
                    let id = cols[1];
                    let title = cols[2].to_string();
                    let artist = cols[3].to_string();
                    if title.is_empty() && artist.is_empty() {
                        continue;
                    }
                    if let Some(hex) = id.strip_prefix("0x").or_else(|| id.strip_prefix("0X")) {
                        if let Ok(h) = u32::from_str_radix(hex, 16) {
                            cat.tracks_by_hash.insert(h, (title, artist));
                        }
                    } else if let Ok(tid) = id.parse::<i32>() {
                        cat.tracks_by_id.insert(tid, (title, artist));
                    } else {
                        cat.tracks_by_hash.insert(joaat(id), (title, artist));
                    }
                }
                _ => {}
            }
        }
        cat
    }

    pub fn resolve_station(
        &self,
        index: Option<i32>,
        ret: &ReturnKind,
        text_resolver: Option<TextResolverFn>,
    ) -> Option<String> {
        if let Some(key) = ret.proven_str() {
            if let Some(f) = text_resolver {
                if let Some(localized) = f(joaat(key)).filter(|s| !s.trim().is_empty()) {
                    return Some(localized);
                }
            }
            if let Some(name) = self.stations_by_key.get(&key.to_ascii_uppercase()) {
                return Some(name.clone());
            }
            if let Some(name) = self.stations_by_hash.get(&joaat(key)) {
                return Some(name.clone());
            }
        }
        if let Some(h) = ret.hash_u32() {
            if let Some(f) = text_resolver {
                if let Some(localized) = f(h).filter(|s| !s.trim().is_empty()) {
                    return Some(localized);
                }
            }
            if let Some(name) = self.stations_by_hash.get(&h) {
                return Some(name.clone());
            }
        }
        if let Some(idx) = index {
            if let Some(name) = self.stations_by_index.get(&idx) {
                return Some(name.clone());
            }
        }
        None
    }

    pub fn resolve_track(
        &self,
        labels: &TrackLabelCandidates,
        text_resolver: Option<TextResolverFn>,
    ) -> (Option<String>, Option<String>) {
        if let Some(f) = text_resolver {
            let title = f(labels.title_hash).filter(|s| !s.trim().is_empty());
            let artist = f(labels.artist_hash).filter(|s| !s.trim().is_empty());
            if title.is_some() || artist.is_some() {
                return (title, artist);
            }
        }
        if let Some((t, a)) = self.tracks_by_id.get(&labels.track_id) {
            return (
                (!t.is_empty()).then(|| t.clone()),
                (!a.is_empty()).then(|| a.clone()),
            );
        }
        if let Some((t, a)) = self.tracks_by_hash.get(&labels.title_hash) {
            return (
                (!t.is_empty()).then(|| t.clone()),
                (!a.is_empty()).then(|| a.clone()),
            );
        }
        (None, None)
    }
}

fn catalog() -> &'static RadioCatalog {
    CATALOG.get_or_init(|| {
        crate::props::data_text("radio-catalog.tsv")
            .map(|t| RadioCatalog::parse(&t))
            .unwrap_or_default()
    })
}

pub fn set_text_resolver(resolver: Option<TextResolverFn>) {
    *TEXT_RESOLVER.lock().unwrap() = resolver;
}

/// HUD-facing native radio status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioHudStatus {
    #[default]
    Hidden,
    NoRadio,
    Off,
    Retuning,
    Playing,
}

/// Snapshot consumed by vehicle HUDs. Optional track fields stay `None` until verified live data
/// is available (never populated with placeholder or fictional content).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RadioHudInfo {
    pub status: RadioHudStatus,
    pub station: Option<String>,
    pub station_index: Option<i32>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub playtime_ms: Option<i32>,
    pub duration_ms: Option<i32>,
}

pub fn build_hud_info(st: &MediaState) -> RadioHudInfo {
    if !st.pe_timestamp_match || !st.in_vehicle {
        return RadioHudInfo::default();
    }
    if st.veh_has_radio == Some(false) {
        return RadioHudInfo { status: RadioHudStatus::NoRadio, ..Default::default() };
    }
    if st.radio_retuning == Some(true) {
        return RadioHudInfo {
            status: RadioHudStatus::Retuning,
            station: st.station_display.clone(),
            station_index: st.station_index,
            ..Default::default()
        };
    }
    if st.radio_off || st.station_index.is_none() {
        return RadioHudInfo { status: RadioHudStatus::Off, ..Default::default() };
    }
    RadioHudInfo {
        status: RadioHudStatus::Playing,
        station: st.station_display.clone(),
        station_index: st.station_index,
        title: st.title_display.clone(),
        artist: st.artist_display.clone(),
        playtime_ms: st.playtime_advancing.then_some(st.playtime_ms).flatten().filter(|&ms| ms >= 0),
        duration_ms: None,
    }
}

pub fn hud_info() -> RadioHudInfo {
    let st = STATE.lock().unwrap();
    build_hud_info(&st)
}

pub fn snapshot() -> MediaState {
    STATE.lock().unwrap().clone()
}

pub fn reset() {
    INIT_DONE.store(false, Ordering::Relaxed);
    PE_TIMESTAMP_OK.store(false, Ordering::Relaxed);
    NEXT_POLL_MS.store(0, Ordering::Relaxed);
    *STATE.lock().unwrap() = MediaState::default();
    *TRACKER.lock().unwrap() = PollTracker::default();
}

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn read_pe_timestamp(base: u64) -> Option<u32> {
    if base == 0 || read::<u16>(base)? != 0x5a4d {
        return None;
    }
    let pe = base.checked_add(u64::from(read::<u32>(base + 0x3c)?))?;
    if read::<u32>(pe)? != 0x0000_4550 {
        return None;
    }
    read::<u32>(pe + 8)
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

fn inspect_binding(base: u64, name: &'static str, hash: u64) -> NativeBindingInfo {
    let Some(addr) = scriptthread::handler_addr(hash) else {
        return NativeBindingInfo { name, hash, bound: false, rva: None, prologue_hex: String::new() };
    };
    let rva = (base != 0 && addr >= base).then_some(addr - base);
    let prologue_hex = read_bytes(addr, 16).map(|b| hex_bytes(&b)).unwrap_or_default();
    NativeBindingInfo { name, hash, bound: true, rva, prologue_hex }
}

/// Scans `code` for x86-64 relative `call rel32` (`0xE8`) and `jmp rel32` (`0xE9`) instructions
/// whose destination lies inside `game_range`. Pure static inspection (never executes anything).
fn extract_rel32_branch_targets(base_addr: u64, code: &[u8], game_range: (u64, u64)) -> Vec<(usize, u8, u64)> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    if code.len() < 5 {
        return out;
    }
    for i in 0..=code.len() - 5 {
        let op = code[i];
        if op != 0xE8 && op != 0xE9 {
            continue;
        }
        let rel = i32::from_le_bytes([code[i + 1], code[i + 2], code[i + 3], code[i + 4]]) as i64;
        let next_ip = base_addr.wrapping_add((i + 5) as u64);
        let target = next_ip.wrapping_add(rel as u64);
        if target >= game_range.0 && target < game_range.1 && !seen.contains(&target) {
            seen.push(target);
            out.push((i, op, target));
            if out.len() >= 4 {
                break;
            }
        }
    }
    out
}

fn inspect_static_handler_deep(base: u64, hash: u64, game_range: Option<(u64, u64)>) -> Option<StaticHandlerDump> {
    let addr = scriptthread::handler_addr(hash)?;
    let bytes = read_bytes(addr, 96)?;
    let rva = (base != 0 && addr >= base).then_some(addr - base);
    let mut targets = Vec::new();
    if let Some(range) = game_range {
        for (off, op, target) in extract_rel32_branch_targets(addr, &bytes, range) {
            let t_rva = target.saturating_sub(base);
            let t_hex = read_bytes(target, 64).map(|b| hex_bytes(&b)).unwrap_or_default();
            targets.push((off, op, t_rva, t_hex));
        }
    }
    Some(StaticHandlerDump {
        rva,
        thunk_hex: hex_bytes(&bytes),
        targets,
    })
}

/// Inserts or updates a deduplicated `(index, hash)` observation in `history`.
/// Returns `true` when this observation is newly added or its display name/genre was enriched.
pub fn record_station_observation(
    history: &mut Vec<StationObservation>,
    obs: StationObservation,
) -> bool {
    if let Some(existing) = history.iter_mut().find(|e| e.index == obs.index && e.hash == obs.hash) {
        let mut updated = false;
        if existing.display.is_none() && obs.display.is_some() {
            existing.display = obs.display;
            updated = true;
        }
        if existing.genre.is_none() && obs.genre.is_some() {
            existing.genre = obs.genre;
            updated = true;
        }
        return updated;
    }
    history.push(obs);
    true
}

fn append_station_history_file(obs: &StationObservation) {
    let Some(path) = crate::log::beside("radio-history.tsv") else {
        return;
    };
    let hash_str = obs.hash.map(|h| format!("{h:#010x}")).unwrap_or_else(|| "-".into());
    let disp = obs.display.as_deref().unwrap_or("-");
    let genre = obs.genre.map(|g| g.to_string()).unwrap_or_else(|| "-".into());
    let line = format!("{}\t{}\t{}\t{}\t{}\n", obs.index, hash_str, disp, genre, obs.raw_summary);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
}

/// Strictly validates a raw 64-bit native return value before ever treating it as a C-string.
pub fn classify_native_return(raw: u64, game_range: Option<(u64, u64)>) -> ReturnKind {
    if raw == 0 {
        return ReturnKind::Zero;
    }
    let lo = raw as u32;
    let hi = (raw >> 32) as u32;
    // Sign-extended small negative integer (e.g. -1 = 0xFFFF_FFFF_FFFF_FFFF).
    if hi == 0xFFFF_FFFF && (lo as i32) < 0 && (lo as i32) >= -65536 {
        return ReturnKind::SmallInt(lo as i32);
    }
    // Small unsigned integer (e.g. 0..=65535, station index, 255 = OFF, bools).
    if hi == 0 && lo <= 0xFFFF {
        return ReturnKind::SmallInt(lo as i32);
    }
    let in_game_image = game_range.is_some_and(|(start, end)| raw >= start && raw < end);
    // Reject 32-bit values (`hi == 0`) as pointers unless they genuinely fall inside the mapped
    // game image — avoids ever mistaking a 32-bit JOAAT hash for a low-memory pointer.
    if hi == 0 && !in_game_image {
        return ReturnKind::HashOrInt32(lo);
    }
    if let Some(text) = try_read_proven_cstr(raw) {
        return ReturnKind::ProvenCString { ptr: raw, in_game_image, text };
    }
    if hi == 0 {
        ReturnKind::HashOrInt32(lo)
    } else {
        ReturnKind::UnprovenU64(raw)
    }
}

/// Safely attempts to prove that `ptr` points to a committed, readable, NUL-terminated printable
/// UTF-8 C-string using `VirtualQuery` + `ReadProcessMemory` (never directly dereferencing `ptr`).
pub fn try_read_proven_cstr(ptr: u64) -> Option<String> {
    if ptr < 0x1_0000 || (ptr >> 47) != 0 {
        return None;
    }
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let queried = unsafe {
        VirtualQuery(ptr as *const _, &mut mbi, size_of::<MEMORY_BASIC_INFORMATION>())
    };
    if queried == 0 || mbi.State != MEM_COMMIT {
        return None;
    }
    if (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) != 0 {
        return None;
    }
    if (mbi.Protect & READABLE_PROTECT_MASK) == 0 {
        return None;
    }
    let region_end = (mbi.BaseAddress as u64).checked_add(mbi.RegionSize as u64)?;
    let avail = region_end.checked_sub(ptr)?.min((MAX_CSTR_BYTES + 1) as u64) as usize;
    if avail < 2 {
        return None;
    }
    let buf = read_bytes(ptr, avail)?;
    let nul_pos = buf.iter().position(|&b| b == 0)?;
    if nul_pos == 0 || nul_pos > MAX_CSTR_BYTES {
        return None;
    }
    let s = std::str::from_utf8(&buf[..nul_pos]).ok()?;
    if s.chars().any(|c| c.is_control()) {
        return None;
    }
    if !s.chars().any(|c| c.is_ascii_alphanumeric() || !c.is_whitespace()) {
        return None;
    }
    Some(s.to_string())
}

fn validate_playtime_delta(prev: Option<(i32, u64)>, cur_ms: i32, wall_ms: u64) -> (Option<i32>, bool) {
    if cur_ms < 0 {
        return (None, false);
    }
    let Some((prev_ms, prev_wall)) = prev else {
        return (None, false);
    };
    if prev_ms < 0 {
        return (None, false);
    }
    let delta = cur_ms.saturating_sub(prev_ms);
    let wall_dt = wall_ms.saturating_sub(prev_wall) as i32;
    let advancing = delta > 0 && delta <= (wall_dt * 2).saturating_add(750);
    (Some(delta), advancing)
}

/// Guard: radio natives may only run when the PE build timestamp matches AND the player is in a vehicle.
#[inline]
pub fn should_poll_radio_natives(pe_timestamp_match: bool, in_vehicle: bool) -> bool {
    pe_timestamp_match && in_vehicle
}

fn init_once() {
    if INIT_DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    let base = scriptthread::game_base();
    let pe_ts = read_pe_timestamp(base).unwrap_or(0);
    let ts_match = pe_ts == EXPECTED_PE_TIMESTAMP;
    PE_TIMESTAMP_OK.store(ts_match, Ordering::SeqCst);
    let bindings = vec![
        inspect_binding(base, "GET_PLAYER_RADIO_STATION_INDEX", GET_PLAYER_RADIO_STATION_INDEX),
        inspect_binding(base, "GET_RADIO_STATION_NAME", GET_RADIO_STATION_NAME),
        inspect_binding(base, "GET_MUSIC_PLAYTIME", GET_MUSIC_PLAYTIME),
        inspect_binding(base, "DOES_PLAYER_VEH_HAVE_RADIO", DOES_PLAYER_VEH_HAVE_RADIO),
        inspect_binding(base, "GET_PLAYER_RADIO_STATION_GENRE", GET_PLAYER_RADIO_STATION_GENRE),
        inspect_binding(base, "IS_RADIO_RETUNING", IS_RADIO_RETUNING),
        inspect_binding(base, "FIND_ENTITY_RADIO_SONG_TEXT", SONG_TEXT),
        inspect_binding(base, "FIND_ENTITY_RADIO_ARTIST_TEXT", ARTIST_TEXT),
        inspect_binding(
            base,
            "CANDIDATE_GET_DISPLAY_NAME_FROM_VEHICLE_MODEL",
            CANDIDATE_GET_DISPLAY_NAME_FROM_VEHICLE_MODEL,
        ),
        inspect_binding(
            base,
            "CANDIDATE_GET_MAKE_NAME_FROM_VEHICLE_MODEL",
            CANDIDATE_GET_MAKE_NAME_FROM_VEHICLE_MODEL,
        ),
    ];
    let ready = ts_match && base != 0 && [(SONG_TEXT,0x4bf3a10),(ARTIST_TEXT,0x4bf39b0),
        (GET_VEHICLE_PED_IS_USING,0x4bf5050)].iter().all(|&(id,rva)| scriptthread::handler_addr(id) == Some(base+rva));
    TEXT_READY.store(ready, Ordering::Release);
    let _ = SONGS.get_or_init(|| song_index(&crate::props::data_text("radio-labels.tsv").unwrap_or_default()));
    let candidate_static_dump = if ready { inspect_static_handler_deep(base, SONG_TEXT, scriptthread::image_range()) } else { None };
    log!(
        "radio: init pe_timestamp={pe_ts} (expected={EXPECTED_PE_TIMESTAMP}, match={ts_match}) candidate_exec={CANDIDATE_DYNAMIC_CALL_ENABLED}"
    );
    if !ts_match {
        log!("radio: pe_timestamp mismatch — all radio native calls disabled for safety");
    }
    for b in &bindings {
        if b.bound {
            log!(
                "radio: bound {} ({:#018x}) rva={:#x} bytes=[{}]",
                b.name,
                b.hash,
                b.rva.unwrap_or(0),
                b.prologue_hex
            );
        } else {
            log!("radio: NOT BOUND {} ({:#018x})", b.name, b.hash);
        }
    }
    let mut st = STATE.lock().unwrap();
    st.pe_timestamp = pe_ts;
    st.pe_timestamp_match = ts_match;
    st.bindings = bindings;
    st.candidate_static_dump = candidate_static_dump;
    drop(st);
    write_probe_report();
}

/// Evaluates whether the observed native returns are coherent enough for HUD integration.
/// Pure function so it can be unit-tested thoroughly.
pub fn compute_hud_validation(st: &MediaState) -> bool {
    if !st.pe_timestamp_match {
        return false;
    }
    let idx_ok = st.bindings.iter().any(|b| b.hash == GET_PLAYER_RADIO_STATION_INDEX && b.bound);
    let name_ok = st.bindings.iter().any(|b| b.hash == GET_RADIO_STATION_NAME && b.bound);
    if !idx_ok || !name_ok {
        return false;
    }
    let station_valid = match &st.station_name_return {
        ReturnKind::ProvenCString { .. } => true,
        ReturnKind::HashOrInt32(_) => st.station_display.is_some(),
        _ => false,
    };
    st.station_index.is_some() && !st.radio_off && station_valid
}

fn write_probe_report() {
    let Some(path) = crate::log::beside("radio-probe.txt") else {
        return;
    };
    let st = snapshot();
    let mut out = String::new();
    out.push_str(&format!(
        "pe_timestamp={} expected={} match={}\n",
        st.pe_timestamp, EXPECTED_PE_TIMESTAMP, st.pe_timestamp_match
    ));
    for b in &st.bindings {
        out.push_str(&format!(
            "native {} {:#018x} bound={} rva={} bytes=[{}]\n",
            b.name,
            b.hash,
            b.bound,
            b.rva.map(|r| format!("{r:#x}")).unwrap_or_else(|| "none".into()),
            b.prologue_hex
        ));
    }
    if let Some(ref dump) = st.candidate_static_dump {
        out.push_str(&format!(
            "candidate_static_thunk rva={} bytes=[{}]\n",
            dump.rva.map(|r| format!("{r:#x}")).unwrap_or_else(|| "none".into()),
            dump.thunk_hex
        ));
        for (off, op, t_rva, t_hex) in &dump.targets {
            let kind = if *op == 0xE8 { "call" } else { "jmp" };
            out.push_str(&format!(
                "candidate_static_target +{off:#x} ({kind}) -> rva={t_rva:#x} bytes=[{t_hex}]\n"
            ));
        }
    }
    out.push_str(&format!(
        "in_vehicle={} veh_has_radio={:?} radio_retuning={:?} radio_off={} validated_for_hud={}\n",
        st.in_vehicle, st.veh_has_radio, st.radio_retuning, st.radio_off, st.validated_for_hud
    ));
    out.push_str(&format!(
        "station_index={:?} raw={:?}\n",
        st.station_index,
        st.station_index_raw.map(|v| format!("{v:#018x}"))
    ));
    out.push_str(&format!(
        "station_name={} raw={:?}\n",
        st.station_name_return.summary(),
        st.station_name_raw.map(|r| format!("[{:#018x}, {:#018x}]", r[0], r[1]))
    ));
    out.push_str(&format!(
        "station_genre={:?} classified={} raw={:?}\n",
        st.station_genre,
        st.station_genre_return.summary(),
        st.station_genre_raw.map(|v| format!("{v:#018x}"))
    ));
    out.push_str(&format!(
        "playtime_ms={:?} delta_ms={:?} advancing={} raw={:?}\n",
        st.playtime_ms,
        st.playtime_delta_ms,
        st.playtime_advancing,
        st.playtime_raw.map(|v| format!("{v:#018x}"))
    ));
    out.push_str(&format!("entity_radio ready={} labels={} hashes={:x?}\n",
        TEXT_READY.load(Ordering::Acquire), SONGS.get().map_or(0,HashMap::len), st.song_hashes));
    if let Some(ref lbl) = st.track_labels {
        out.push_str(&format!(
            "track_labels id={} title_key={} ({:#010x}) artist_key={} ({:#010x})\n",
            lbl.track_id, lbl.title_key, lbl.title_hash, lbl.artist_key, lbl.artist_hash
        ));
    }
    out.push_str(&format!(
        "resolved station={:?} title={:?} artist={:?}\n",
        st.station_display, st.title_display, st.artist_display
    ));
    out.push_str(&format!("observed_stations_count={}\n", st.observed_stations.len()));
    for obs in &st.observed_stations {
        let h = obs.hash.map(|v| format!("{v:#010x}")).unwrap_or_else(|| "none".into());
        out.push_str(&format!(
            "history idx={} hash={} display={:?} genre={:?} raw={}\n",
            obs.index, h, obs.display, obs.genre, obs.raw_summary
        ));
    }
    let _ = std::fs::write(path, out);
}

/// Script-thread tick: throttled to ~2 Hz, strictly gated by PE timestamp match AND in-vehicle
/// context, and keeping the unconfirmed track candidate disabled.
pub fn tick() {
    init_once();
    let pe_ok = PE_TIMESTAMP_OK.load(Ordering::Relaxed);
    if !pe_ok {
        return;
    }
    let now = now_ms();
    if now < NEXT_POLL_MS.load(Ordering::Relaxed) {
        return;
    }
    NEXT_POLL_MS.store(now + POLL_INTERVAL_MS, Ordering::Relaxed);

    let Some(ped) = native(scriptthread::PLAYER_PED_ID, &[]) else {
        return;
    };
    let vehicle = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]).unwrap_or_default();
    let in_veh = vehicle[0] != 0;

    if !should_poll_radio_natives(pe_ok, in_veh) {
        let mut changed = false;
        {
            let mut tr = TRACKER.lock().unwrap();
            tr.last_playtime = None;
            tr.last_advancing = None;
            if tr.last_in_vehicle != Some(false) {
                tr.last_in_vehicle = Some(false);
                changed = true;
                log!("radio: on foot (in_veh=false) — pausing radio native polling");
            }
        }
        if changed {
            {
                let mut st = STATE.lock().unwrap();
                st.in_vehicle = false;
                st.playtime_delta_ms = None;
                st.playtime_advancing = false;
            }
            write_probe_report();
        }
        return;
    }

    let game_range = scriptthread::image_range();
    let mut changed = false;

    // 0. DOES_PLAYER_VEH_HAVE_RADIO() & IS_RADIO_RETUNING() (0 args, gated by PE match + in_vehicle)
    let veh_has_radio = native(DOES_PLAYER_VEH_HAVE_RADIO, &[]).map(|r| (r[0] & 0xff) != 0);
    let radio_retuning = native(IS_RADIO_RETUNING, &[]).map(|r| (r[0] & 0xff) != 0);

    // 1. GET_PLAYER_RADIO_STATION_INDEX() -> int (0 args, skipped when vehicle explicitly has no radio)
    let (idx_raw, idx_val, radio_off) = if veh_has_radio == Some(false) {
        (None, None, true)
    } else {
        match native(GET_PLAYER_RADIO_STATION_INDEX, &[]) {
            Some(r) => {
                let v = r[0] as i32;
                let off = v < 0 || v == 255 || v > 128;
                (Some(r[0]), Some(v), off)
            }
            None => (None, None, true),
        }
    };

    // 2. GET_RADIO_STATION_NAME(int radioStation) -> validated ReturnKind (never blind pointer cast)
    let (name_raw, name_kind) = match idx_val {
        Some(idx) if !radio_off && radio_retuning != Some(true) => {
            match native(GET_RADIO_STATION_NAME, &[u64::from(idx as u32)]) {
                Some(r) => (Some(r), classify_native_return(r[0], game_range)),
                None => (None, ReturnKind::NotProbed),
            }
        }
        _ => (None, ReturnKind::NotProbed),
    };

    // 2b. GET_PLAYER_RADIO_STATION_GENRE() -> medium confidence, safely classified (never pointer cast)
    let (genre_raw, genre_kind, genre_val) = if !radio_off && radio_retuning != Some(true) {
        match native(GET_PLAYER_RADIO_STATION_GENRE, &[]) {
            Some(r) => {
                let kind = classify_native_return(r[0], game_range);
                let g = match kind {
                    ReturnKind::Zero => Some(0),
                    ReturnKind::SmallInt(v) => Some(v),
                    _ => None,
                };
                (Some(r[0]), kind, g)
            }
            None => (None, ReturnKind::NotProbed, None),
        }
    } else {
        (None, ReturnKind::NotProbed, None)
    };

    // 3. GET_MUSIC_PLAYTIME() -> int (0 args, validates monotonic advance while in vehicle)
    let (play_raw, play_ms) = match native(GET_MUSIC_PLAYTIME, &[]) {
        Some(r) => (Some(r[0]), Some(r[0] as i32)),
        None => (None, None),
    };

    let (play_delta, play_advancing) = {
        let mut tr = TRACKER.lock().unwrap();
        let (delta, adv) = match play_ms {
            Some(ms) => validate_playtime_delta(tr.last_playtime, ms, now),
            None => (None, false),
        };
        if let Some(ms) = play_ms {
            tr.last_playtime = Some((ms, now));
        }
        if tr.last_in_vehicle != Some(true) {
            tr.last_in_vehicle = Some(true);
            changed = true;
            log!("radio: entered vehicle (in_veh=true) — probing radio natives");
        }
        if tr.last_has_radio != veh_has_radio {
            tr.last_has_radio = veh_has_radio;
            changed = true;
            log!("radio: veh_has_radio={veh_has_radio:?}");
        }
        if tr.last_retuning != radio_retuning {
            tr.last_retuning = radio_retuning;
            changed = true;
            log!("radio: retuning={radio_retuning:?}");
        }
        if tr.last_station_index != idx_val {
            tr.last_station_index = idx_val;
            changed = true;
            log!(
                "radio: station_index={:?} (raw={:?}, radio_off={radio_off}, in_veh={in_veh})",
                idx_val,
                idx_raw.map(|v| format!("{v:#018x}"))
            );
        }
        let name_sum = name_kind.summary();
        if tr.last_station_summary != name_sum {
            tr.last_station_summary = name_sum.clone();
            changed = true;
            log!(
                "radio: station_name({:?}) -> {} raw={:?}",
                idx_val,
                name_sum,
                name_raw.map(|r| format!("[{:#018x}, {:#018x}]", r[0], r[1]))
            );
        }
        let genre_sum = genre_kind.summary();
        if tr.last_genre_summary != genre_sum {
            tr.last_genre_summary = genre_sum.clone();
            changed = true;
            log!(
                "radio: station_genre -> {} raw={:?}",
                genre_sum,
                genre_raw.map(|v| format!("{v:#018x}"))
            );
        }
        if tr.last_advancing != Some(adv) {
            tr.last_advancing = Some(adv);
            changed = true;
            log!(
                "radio: playtime_ms={:?} delta_ms={:?} advancing={adv} raw={:?}",
                play_ms,
                delta,
                play_raw.map(|v| format!("{v:#018x}"))
            );
        }
        (delta, adv)
    };

    // 4. Unconfirmed candidates (0x5BEA2E0B99571F5A, vehicle name natives) stay strictly disabled.
    let _ = CANDIDATE_DYNAMIC_CALL_ENABLED;
    let station_hash = name_kind.hash_u32();

    let resolver = *TEXT_RESOLVER.lock().unwrap();
    let cat = catalog();
    let station_display = if radio_off {
        None
    } else {
        cat.resolve_station(idx_val, &name_kind, resolver)
            .or_else(|| name_kind.proven_str().map(String::from))
    };

    let pair = if TEXT_READY.load(Ordering::Acquire) && !radio_off && veh_has_radio == Some(true)
        && radio_retuning == Some(false) && station_hash.is_some() {
        let entity = &vehicle[..2];
        native(SONG_TEXT, entity).zip(native(ARTIST_TEXT, entity))
            .map(|(t,a)| (t[0] as u32,a[0] as u32))
    } else { None };
    let song = pair.and_then(|k| SONGS.get()?.get(&k));
    let mut new_history_entry: Option<StationObservation> = None;
    {
        let mut st = STATE.lock().unwrap();
        st.in_vehicle = true;
        st.veh_has_radio = veh_has_radio;
        st.radio_retuning = radio_retuning;
        st.radio_off = radio_off;
        st.station_index_raw = idx_raw;
        st.station_index = idx_val;
        st.station_name_raw = name_raw;
        st.station_name_return = name_kind.clone();
        st.station_key_hash = station_hash;
        st.station_genre_raw = genre_raw;
        st.station_genre_return = genre_kind;
        st.station_genre = genre_val;
        st.playtime_raw = play_raw;
        st.playtime_ms = play_ms;
        st.playtime_delta_ms = play_delta;
        st.playtime_advancing = play_advancing;
        st.station_display = station_display.clone();
        if st.song_hashes != pair {
            changed = true;
            st.song_hashes = pair;
            st.track_id = song.map(|v| v.0);
            st.track_labels = st.track_id.map(TrackLabelCandidates::from_track_id);
            st.title_display = song.map(|v| v.1.clone());
            st.artist_display = song.map(|v| v.2.clone());
        }
        if let Some(idx) = idx_val && !radio_off && radio_retuning != Some(true) {
            let obs = StationObservation {
                index: idx,
                hash: station_hash,
                raw_summary: name_kind.summary(),
                genre: genre_val,
                display: station_display,
            };
            if record_station_observation(&mut st.observed_stations, obs.clone()) {
                changed = true;
                new_history_entry = Some(obs);
            }
        }
        st.validated_for_hud = compute_hud_validation(&st);
    }

    if let Some(obs) = new_history_entry {
        append_station_history_file(&obs);
    }
    if changed {
        write_probe_report();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_zero_small_ints_and_hashes_without_blind_deref() {
        assert_eq!(classify_native_return(0, None), ReturnKind::Zero);
        assert_eq!(classify_native_return(255, None), ReturnKind::SmallInt(255));
        assert_eq!(classify_native_return(7, None), ReturnKind::SmallInt(7));
        assert_eq!(
            classify_native_return(u64::MAX, None),
            ReturnKind::SmallInt(-1)
        );
        assert_eq!(
            classify_native_return(0xFFFF_FFFF_FFFF_FF00, None),
            ReturnKind::SmallInt(-256)
        );
        // Arbitrary 32-bit JOAAT hash (`hi32 == 0`, not inside game image): MUST stay HashOrInt32.
        assert_eq!(
            classify_native_return(0x0000_0000_9A1B_2C3D, None),
            ReturnKind::HashOrInt32(0x9A1B_2C3D)
        );
        // Unmapped / kernel-range 64-bit value: MUST stay UnprovenU64, never panic/crash.
        assert_eq!(
            classify_native_return(0xFFFF_8000_0010_0000, None),
            ReturnKind::UnprovenU64(0xFFFF_8000_0010_0000)
        );
    }

    #[test]
    fn validates_proven_cstring_and_rejects_binary_garbage() {
        let valid = std::ffi::CString::new("STATION_TEST_01").unwrap();
        let ptr = valid.as_ptr() as u64;
        // On 64-bit Windows, heap/stack pointers have hi32 != 0 (or match the image range if forced).
        let fake_range = Some((ptr, ptr + 64));
        assert_eq!(
            classify_native_return(ptr, fake_range),
            ReturnKind::ProvenCString {
                ptr,
                in_game_image: true,
                text: "STATION_TEST_01".into(),
            }
        );

        let garbage: [u8; 8] = [0x01, 0x02, 0x7f, 0xff, 0x00, 0x00, 0x00, 0x00];
        let gptr = garbage.as_ptr() as u64;
        assert!(matches!(
            classify_native_return(gptr, Some((gptr, gptr + 16))),
            ReturnKind::UnprovenU64(_) | ReturnKind::HashOrInt32(_)
        ));
    }

    #[test]
    fn computes_track_label_keys_and_joaat_hashes() {
        let lbl = TrackLabelCandidates::from_track_id(42105);
        assert_eq!(lbl.title_key, "42105S");
        assert_eq!(lbl.artist_key, "42105A");
        assert_eq!(lbl.title_hash, joaat("42105s"));
        assert_eq!(lbl.artist_hash, joaat("42105a"));
        assert_ne!(lbl.title_hash, lbl.artist_hash);
    }

    #[test]
    fn parses_runtime_catalog_and_resolves_with_text_hook() {
        let sample = "\
# external runtime catalog sample
station\t0\tStation Zero
station\tSTATION_ALPHA\tAlpha FM
station\t0x12345678\tHex Station
track\t5501\tSample Song\tSample Artist
";
        let cat = RadioCatalog::parse(sample);
        assert_eq!(
            cat.resolve_station(Some(0), &ReturnKind::Zero, None).as_deref(),
            Some("Station Zero")
        );
        let cstr_ret = ReturnKind::ProvenCString {
            ptr: 0x1_0000_0000,
            in_game_image: true,
            text: "STATION_ALPHA".into(),
        };
        assert_eq!(
            cat.resolve_station(Some(3), &cstr_ret, None).as_deref(),
            Some("Alpha FM")
        );
        assert_eq!(
            cat.resolve_station(None, &ReturnKind::HashOrInt32(0x1234_5678), None).as_deref(),
            Some("Hex Station")
        );

        fn mock_text(h: u32) -> Option<String> {
            if h == joaat("5501s") {
                Some("Localized Song".into())
            } else if h == joaat("5501a") {
                Some("Localized Artist".into())
            } else {
                None
            }
        }
        let lbl = TrackLabelCandidates::from_track_id(5501);
        assert_eq!(
            cat.resolve_track(&lbl, None),
            (Some("Sample Song".into()), Some("Sample Artist".into()))
        );
        assert_eq!(
            cat.resolve_track(&lbl, Some(mock_text)),
            (Some("Localized Song".into()), Some("Localized Artist".into()))
        );
    }

    #[test]
    fn validates_playtime_and_hud_readiness_gate() {
        assert!(!should_poll_radio_natives(false, false));
        assert!(!should_poll_radio_natives(false, true));
        assert!(!should_poll_radio_natives(true, false));
        assert!(should_poll_radio_natives(true, true));
        assert!(!CANDIDATE_DYNAMIC_CALL_ENABLED);

        assert_eq!(validate_playtime_delta(Some((1000, 5000)), 1500, 5500), (Some(500), true));
        assert_eq!(validate_playtime_delta(Some((1500, 5500)), 1500, 6000), (Some(0), false));
        assert_eq!(validate_playtime_delta(Some((1500, 5500)), -1, 6000), (None, false));

        let mut st = MediaState::default();
        assert!(!compute_hud_validation(&st));
        st.bindings = vec![
            NativeBindingInfo { name: "idx", hash: GET_PLAYER_RADIO_STATION_INDEX, bound: true, rva: Some(0x100), prologue_hex: String::new() },
            NativeBindingInfo { name: "name", hash: GET_RADIO_STATION_NAME, bound: true, rva: Some(0x200), prologue_hex: String::new() },
        ];
        st.station_index = Some(2);
        st.radio_off = false;
        // Mismatched PE build must NEVER validate for HUD even with proven C-string.
        st.station_name_return = ReturnKind::ProvenCString {
            ptr: 0x7ff6_0000_1234,
            in_game_image: true,
            text: "RADIO_TEST".into(),
        };
        assert!(!compute_hud_validation(&st));
        // Matching PE timestamp + unvalidated hash without display mapping stays gated off.
        st.pe_timestamp_match = true;
        st.station_name_return = ReturnKind::HashOrInt32(0xABCD_1234);
        assert!(!compute_hud_validation(&st));
        // Matching PE timestamp + proven C-string unlocks HUD validation.
        st.station_name_return = ReturnKind::ProvenCString {
            ptr: 0x7ff6_0000_1234,
            in_game_image: true,
            text: "RADIO_TEST".into(),
        };
        assert!(compute_hud_validation(&st));
    }

    #[test]
    fn resolves_observed_station_hash_records_history_and_extracts_static_branches() {
        assert_eq!(joaat("radio_emotion"), 0x6C58_5BEC);
        assert_eq!(joaat("radio_gloriana_blues"), 0xBD3E_E99F);
        let cat = RadioCatalog::parse(
            "station\t0x6C585BEC\tEmotion\nstation\t0xBD3EE99F\tGloriana Blues Radio\n",
        );
        assert_eq!(
            cat.resolve_station(Some(6), &ReturnKind::HashOrInt32(0x6C58_5BEC), None).as_deref(),
            Some("Emotion")
        );
        assert_eq!(
            cat.resolve_station(Some(8), &ReturnKind::HashOrInt32(0xBD3E_E99F), None).as_deref(),
            Some("Gloriana Blues Radio")
        );

        let mut st = MediaState::default();
        assert_eq!(build_hud_info(&st).status, RadioHudStatus::Hidden);
        st.pe_timestamp_match = true;
        st.in_vehicle = true;
        st.veh_has_radio = Some(false);
        assert_eq!(build_hud_info(&st).status, RadioHudStatus::NoRadio);
        st.veh_has_radio = Some(true);
        st.radio_off = true;
        assert_eq!(build_hud_info(&st).status, RadioHudStatus::Off);
        st.radio_retuning = Some(true);
        assert_eq!(build_hud_info(&st).status, RadioHudStatus::Retuning);
        st.radio_retuning = Some(false);
        st.radio_off = false;
        st.station_index = Some(8);
        st.station_display = Some("Gloriana Blues Radio".into());
        let info = build_hud_info(&st);
        assert_eq!(info.status, RadioHudStatus::Playing);
        assert_eq!(info.station.as_deref(), Some("Gloriana Blues Radio"));
        assert!(info.title.is_none() && info.artist.is_none() && info.duration_ms.is_none());

        let mut hist = Vec::new();
        let obs = StationObservation {
            index: 6,
            hash: Some(0x6C58_5BEC),
            raw_summary: "hash_or_u32(0x6c585bec)".into(),
            genre: None,
            display: Some("Emotion".into()),
        };
        assert!(record_station_observation(&mut hist, obs.clone()));
        assert!(!record_station_observation(&mut hist, obs));
        assert_eq!(hist.len(), 1);
        // Enriching genre updates existing entry without duplicating.
        assert!(record_station_observation(
            &mut hist,
            StationObservation {
                index: 6,
                hash: Some(0x6C58_5BEC),
                raw_summary: "hash_or_u32(0x6c585bec)".into(),
                genre: Some(3),
                display: Some("Emotion".into()),
            }
        ));
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].genre, Some(3));

        // Static rel32 call/jmp extractor finds in-image targets and ignores out-of-range targets.
        // 0x1000: E8 +0x10 -> target 0x1015 (in range); 0x1005: E9 -0x2000 -> out of range
        let code: [u8; 10] = [0xE8, 0x10, 0x00, 0x00, 0x00, 0xE9, 0x00, 0xE0, 0xFF, 0xFF];
        let targets = extract_rel32_branch_targets(0x1000, &code, (0x1000, 0x2000));
        assert_eq!(targets, vec![(0, 0xE8, 0x1015)]);
    }
}
