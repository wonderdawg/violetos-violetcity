//! Compact binary persistence for Violet City (<= 1.2 KiB, well within VioletOS's 4 KiB /data limit).
//!
//! Layout:
//!   [0..4]   magic "VC01"
//!   [4..8]   seed (u32 LE)
//!   [8]      preset (u8)
//!   [9..13]  money (i32 LE)
//!   [13]     bonds (u8)
//!   [14]     tax_rate (u8)
//!   [15..17] year (u16 LE)
//!   [17]     month (u8)
//!   [18]     milestone_idx (u8)
//!   [19]     night_mode (u8)
//!   [20..24] reserved
//!   [24..24 + 256*4] 256 tiles * 4 bytes:
//!       byte 0: (terrain & 0x3) | ((variant & 0x3) << 2) | ((level & 0xF) << 4)
//!       byte 1: bldg (u8)
//!       byte 2: on_fire (u8)
//!       byte 3: growth clamped to i8
//!   Total = 24 + 1024 = 1048 bytes!

use crate::sim::{Building, City, MapPreset, Terrain, NUM_TILES};

pub const SAVE_PATH: &str = "/data/violetcity";
const MAGIC: &[u8; 4] = b"VC01";
const HEADER_LEN: usize = 24;
const TOTAL_LEN: usize = HEADER_LEN + NUM_TILES * 4;

pub fn encode(city: &City, night_mode: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(TOTAL_LEN);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&city.seed.to_le_bytes());
    out.push(city.preset as u8);
    out.extend_from_slice(&city.money.to_le_bytes());
    out.push(city.bonds);
    out.push(city.tax_rate);
    out.extend_from_slice(&city.year.to_le_bytes());
    out.push(city.month);
    out.push(city.milestone_idx);
    out.push(if night_mode { 1 } else { 0 });
    out.extend_from_slice(&[0u8; 4]);

    for t in &city.tiles {
        let b0 = (t.terrain as u8 & 0x03)
            | ((t.variant & 0x03) << 2)
            | ((t.level & 0x0F) << 4);
        out.push(b0);
        out.push(t.bldg as u8);
        out.push(t.on_fire);
        out.push(t.growth.clamp(-120, 120) as i8 as u8);
    }
    out
}

pub fn decode(bytes: &[u8]) -> Option<(City, bool)> {
    if bytes.len() < TOTAL_LEN || &bytes[0..4] != MAGIC {
        return None;
    }
    let seed = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    let preset = MapPreset::from_u8(bytes[8]);
    let money = i32::from_le_bytes(bytes[9..13].try_into().ok()?);
    let bonds = bytes[13].min(3);
    let tax_rate = bytes[14].clamp(5, 15);
    let year = u16::from_le_bytes(bytes[15..17].try_into().ok()?).max(2026);
    let month = bytes[17].clamp(1, 12);
    let milestone_idx = bytes[18];
    let night_mode = bytes[19] != 0;

    let mut city = City::new(preset, seed);
    city.money = money;
    city.bonds = bonds;
    city.tax_rate = tax_rate;
    city.year = year;
    city.month = month;
    city.milestone_idx = milestone_idx;

    for i in 0..NUM_TILES {
        let off = HEADER_LEN + i * 4;
        let b0 = bytes[off];
        let terrain = Terrain::from_u8(b0 & 0x03);
        let variant = (b0 >> 2) & 0x03;
        let level = (b0 >> 4) & 0x0F;
        let bldg = Building::from_u8(bytes[off + 1]);
        let on_fire = bytes[off + 2];
        let growth = bytes[off + 3] as i8 as i16;

        city.tiles[i].terrain = terrain;
        city.tiles[i].variant = variant;
        city.tiles[i].level = level;
        city.tiles[i].bldg = bldg;
        city.tiles[i].on_fire = on_fire;
        city.tiles[i].growth = growth;
    }

    city.recompute_networks();
    city.recompute_stats();
    city.dirty_map = true;
    city.toast = Some((format!("Loaded {} (Yr {})", city.rank_name(), city.year), 2.5));
    Some((city, night_mode))
}

pub fn save_to_disk(city: &City, night_mode: bool) {
    let data = encode(city, night_mode);
    let _ = std::fs::write(SAVE_PATH, &data);
}

pub fn load_from_disk() -> Option<(City, bool)> {
    let bytes = std::fs::read(SAVE_PATH).ok()?;
    decode(&bytes)
}
