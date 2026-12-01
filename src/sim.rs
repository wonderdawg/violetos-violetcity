//! Core SimCity-style simulation engine for Violet City.
//!
//! 16x16 grid with procedural terrain, RCI zones & dynamic demand,
//! BFS power & water distribution, road connectivity, land value,
//! pollution, civic services, fires, milestones, traffic cars, and particles.

use std::collections::VecDeque;

pub const GRID: usize = 16;
pub const NUM_TILES: usize = GRID * GRID;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Terrain {
    Grass = 0,
    Water = 1,
    Sand = 2,
    Forest = 3,
}

impl Terrain {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Terrain::Water,
            2 => Terrain::Sand,
            3 => Terrain::Forest,
            _ => Terrain::Grass,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Building {
    None = 0,
    Road = 1,
    Res = 2,
    Com = 3,
    Ind = 4,
    Park = 5,
    CoalPower = 6,
    SolarPower = 7,
    WaterTower = 8,
    FireStation = 9,
    Police = 10,
    School = 11,
    Spire = 12,
}

impl Building {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Building::Road,
            2 => Building::Res,
            3 => Building::Com,
            4 => Building::Ind,
            5 => Building::Park,
            6 => Building::CoalPower,
            7 => Building::SolarPower,
            8 => Building::WaterTower,
            9 => Building::FireStation,
            10 => Building::Police,
            11 => Building::School,
            12 => Building::Spire,
            _ => Building::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Building::None => "Empty Land",
            Building::Road => "Road",
            Building::Res => "Residential",
            Building::Com => "Commercial",
            Building::Ind => "Industrial",
            Building::Park => "City Park",
            Building::CoalPower => "Coal Plant",
            Building::SolarPower => "Solar Farm",
            Building::WaterTower => "Water Tower",
            Building::FireStation => "Fire Station",
            Building::Police => "Police HQ",
            Building::School => "Academy",
            Building::Spire => "Violet Spire",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Building::None => "Empty",
            Building::Road => "Road",
            Building::Res => "Res",
            Building::Com => "Com",
            Building::Ind => "Ind",
            Building::Park => "Park",
            Building::CoalPower => "Coal",
            Building::SolarPower => "Solar",
            Building::WaterTower => "Water",
            Building::FireStation => "Fire",
            Building::Police => "Police",
            Building::School => "School",
            Building::Spire => "Spire",
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            Building::None => 0,
            Building::Road => 15,
            Building::Res => 30,
            Building::Com => 40,
            Building::Ind => 40,
            Building::Park => 60,
            Building::CoalPower => 250,
            Building::SolarPower => 380,
            Building::WaterTower => 180,
            Building::FireStation => 320,
            Building::Police => 320,
            Building::School => 420,
            Building::Spire => 1200,
        }
    }

    pub fn upkeep(self) -> i32 {
        match self {
            Building::None => 0,
            Building::Road => 1,
            Building::Res | Building::Com | Building::Ind => 0,
            Building::Park => 3,
            Building::CoalPower => 18,
            Building::SolarPower => 10,
            Building::WaterTower => 10,
            Building::FireStation => 20,
            Building::Police => 20,
            Building::School => 24,
            Building::Spire => 35,
        }
    }

    pub fn is_zone(self) -> bool {
        matches!(self, Building::Res | Building::Com | Building::Ind)
    }

    pub fn power_need(self, level: u8) -> i32 {
        match self {
            Building::None | Building::Road | Building::CoalPower | Building::SolarPower => 0,
            Building::Park => 1,
            Building::Res | Building::Com => (level as i32).max(1),
            Building::Ind => ((level as i32) * 2).max(1),
            Building::WaterTower | Building::FireStation | Building::Police | Building::School => 2,
            Building::Spire => 6,
        }
    }

    pub fn water_need(self, level: u8) -> i32 {
        match self {
            Building::None | Building::Road | Building::WaterTower => 0,
            Building::Park => 1,
            Building::Res | Building::Com | Building::Ind => (level as i32).max(1),
            Building::CoalPower | Building::SolarPower => 1,
            Building::FireStation | Building::Police | Building::School => 2,
            Building::Spire => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Inspect,
    Road,
    Res,
    Com,
    Ind,
    Park,
    Bulldoze,
    CoalPower,
    SolarPower,
    WaterTower,
    FireStation,
    Police,
    School,
    Spire,
}

impl Tool {
    pub fn building(self) -> Option<Building> {
        match self {
            Tool::Road => Some(Building::Road),
            Tool::Res => Some(Building::Res),
            Tool::Com => Some(Building::Com),
            Tool::Ind => Some(Building::Ind),
            Tool::Park => Some(Building::Park),
            Tool::CoalPower => Some(Building::CoalPower),
            Tool::SolarPower => Some(Building::SolarPower),
            Tool::WaterTower => Some(Building::WaterTower),
            Tool::FireStation => Some(Building::FireStation),
            Tool::Police => Some(Building::Police),
            Tool::School => Some(Building::School),
            Tool::Spire => Some(Building::Spire),
            Tool::Inspect | Tool::Bulldoze => None,
        }
    }

    pub fn is_paintable(self) -> bool {
        matches!(
            self,
            Tool::Road | Tool::Res | Tool::Com | Tool::Ind | Tool::Park | Tool::Bulldoze
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::Inspect => "Pan",
            Tool::Bulldoze => "Doze",
            _ => self.building().map(|b| b.short_name()).unwrap_or(""),
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            Tool::Inspect => 0,
            Tool::Bulldoze => 5,
            _ => self.building().map(|b| b.cost()).unwrap_or(0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapPreset {
    Riverbend = 0,
    TwinIsles = 1,
    Bayfront = 2,
}

impl MapPreset {
    pub fn name(self) -> &'static str {
        match self {
            MapPreset::Riverbend => "Riverbend",
            MapPreset::TwinIsles => "Twin Isles",
            MapPreset::Bayfront => "Bayfront",
        }
    }
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => MapPreset::TwinIsles,
            2 => MapPreset::Bayfront,
            _ => MapPreset::Riverbend,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Normal,
    Power,
    Water,
    LandValue,
    Services,
}

impl Overlay {
    pub fn next(self) -> Self {
        match self {
            Overlay::Normal => Overlay::Power,
            Overlay::Power => Overlay::Water,
            Overlay::Water => Overlay::LandValue,
            Overlay::LandValue => Overlay::Services,
            Overlay::Services => Overlay::Normal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Overlay::Normal => "View",
            Overlay::Power => "Power",
            Overlay::Water => "Water",
            Overlay::LandValue => "Value",
            Overlay::Services => "Safety",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub terrain: Terrain,
    pub bldg: Building,
    pub level: u8,     // 0..=4 for zones, 1 for civics
    pub variant: u8,   // 0..=3 cosmetic style
    pub growth: i16,   // accumulates to upgrade/downgrade
    pub on_fire: u8,   // 0 = none, 1..=100 burning intensity
    // Derived network/sim fields (recomputed cleanly):
    pub powered: bool,
    pub watered: bool,
    pub has_road: bool,
    pub land_value: u8,
    pub pollution: u8,
    pub fire_cov: u8,
    pub police_cov: u8,
    pub school_cov: u8,
}

impl Tile {
    pub fn new(terrain: Terrain, variant: u8) -> Self {
        Self {
            terrain,
            bldg: Building::None,
            level: 0,
            variant: variant & 3,
            growth: 0,
            on_fire: 0,
            powered: false,
            watered: false,
            has_road: false,
            land_value: 30,
            pollution: 0,
            fire_cov: 0,
            police_cov: 0,
            school_cov: 0,
        }
    }

    pub fn population(&self) -> u32 {
        if self.bldg != Building::Res || self.on_fire > 0 {
            return 0;
        }
        match self.level {
            0 => 0,
            1 => 14,
            2 => 38,
            3 => 85,
            _ => 170,
        }
    }

    pub fn jobs(&self) -> u32 {
        if self.on_fire > 0 {
            return 0;
        }
        match self.bldg {
            Building::Com => match self.level {
                0 => 0,
                1 => 10,
                2 => 28,
                3 => 65,
                _ => 135,
            },
            Building::Ind => match self.level {
                0 => 0,
                1 => 14,
                2 => 34,
                3 => 72,
                _ => 125,
            },
            Building::CoalPower | Building::SolarPower => 12,
            Building::WaterTower => 6,
            Building::FireStation | Building::Police => 14,
            Building::School => 18,
            Building::Spire => 45,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }
    pub fn usize(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u32() as usize) % n
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub x: usize,
    pub y: usize,
    pub nx: usize,
    pub ny: usize,
    pub t: f32,
    pub speed: f32,
    pub color_idx: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub gx: f32, // grid coords
    pub gy: f32,
    pub z: f32, // vertical height in pixels
    pub vz: f32,
    pub vx: f32,
    pub life: f32,
    pub max_life: f32,
    pub kind: ParticleKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    Smoke,
    Flame,
    Sparkle,
    Dust,
}

#[derive(Clone, Debug)]
pub struct FloatText {
    pub gx: f32,
    pub gy: f32,
    pub z: f32,
    pub life: f32,
    pub text: String,
    pub positive: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BudgetBreakdown {
    pub res_tax: i32,
    pub com_tax: i32,
    pub ind_tax: i32,
    pub road_upkeep: i32,
    pub util_upkeep: i32,
    pub civic_upkeep: i32,
    pub bond_interest: i32,
    pub net: i32,
}

pub const MILESTONES: &[(u32, &str, i32)] = &[
    (50, "Hamlet", 300),
    (150, "Village", 500),
    (350, "Town", 800),
    (700, "Boomtown", 1200),
    (1200, "City", 1800),
    (2000, "Metropolis", 2500),
    (3200, "Violet Megalopolis", 5000),
];

pub struct City {
    pub tiles: [Tile; NUM_TILES],
    pub seed: u32,
    pub preset: MapPreset,
    pub money: i32,
    pub bonds: u8, // each bond = $2,000 borrowed, $20/mo interest
    pub tax_rate: u8, // 5..=15 (%)
    pub year: u16,
    pub month: u8, // 1..=12
    pub day_progress: f32, // 0..1 within current month
    pub speed: u8, // 0 = paused, 1 = 1x, 2 = 3x
    pub milestone_idx: u8,
    pub total_pop: u32,
    pub total_jobs: u32,
    pub happiness: u8, // 0..=100
    pub power_used: i32,
    pub power_cap: i32,
    pub water_used: i32,
    pub water_cap: i32,
    pub r_demand: i8, // -100..=100
    pub c_demand: i8,
    pub i_demand: i8,
    pub budget: BudgetBreakdown,
    pub ticker: String,
    pub toast: Option<(String, f32)>,
    pub cars: Vec<Car>,
    pub particles: Vec<Particle>,
    pub float_texts: Vec<FloatText>,
    pub dirty_map: bool,
    pub rng: Rng,
    pub sim_time: f32,
    pub particle_timer: f32,
    pub needs_save: bool,
}

pub fn idx(x: usize, y: usize) -> usize {
    y * GRID + x
}

pub fn neighbors4(x: usize, y: usize) -> [Option<(usize, usize)>; 4] {
    [
        if y > 0 { Some((x, y - 1)) } else { None },
        if x + 1 < GRID { Some((x + 1, y)) } else { None },
        if y + 1 < GRID { Some((x, y + 1)) } else { None },
        if x > 0 { Some((x - 1, y)) } else { None },
    ]
}

impl City {
    pub fn new(preset: MapPreset, seed: u32) -> Self {
        let mut rng = Rng::new((seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5_5A5A);
        let mut tiles = [Tile::new(Terrain::Grass, 0); NUM_TILES];
        generate_terrain(&mut tiles, preset, &mut rng);

        let mut city = Self {
            tiles,
            seed,
            preset,
            money: 3500,
            bonds: 0,
            tax_rate: 9,
            year: 2026,
            month: 1,
            day_progress: 0.0,
            speed: 1,
            milestone_idx: 0,
            total_pop: 0,
            total_jobs: 0,
            happiness: 75,
            power_used: 0,
            power_cap: 0,
            water_used: 0,
            water_cap: 0,
            r_demand: 65,
            c_demand: 35,
            i_demand: 55,
            budget: BudgetBreakdown::default(),
            ticker: "Welcome Mayor! Build a Power Plant, Water Tower, Roads & Zones.".into(),
            toast: Some((format!("Founded {}!", preset.name()), 3.5)),
            cars: Vec::new(),
            particles: Vec::new(),
            float_texts: Vec::new(),
            dirty_map: true,
            rng,
            sim_time: 0.0,
            particle_timer: 0.0,
            needs_save: false,
        };
        city.recompute_networks();
        city.recompute_stats();
        city
    }

    pub fn rank_name(&self) -> &'static str {
        if self.milestone_idx == 0 {
            "Outpost"
        } else {
            let i = ((self.milestone_idx as usize) - 1).min(MILESTONES.len() - 1);
            MILESTONES[i].1
        }
    }

    pub fn month_name(&self) -> &'static str {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        MONTHS[((self.month.saturating_sub(1)) as usize) % 12]
    }

    pub fn road_mask(&self, x: usize, y: usize) -> u8 {
        let mut m = 0u8;
        if y > 0 && self.tiles[idx(x, y - 1)].bldg == Building::Road {
            m |= 1; // N
        }
        if x + 1 < GRID && self.tiles[idx(x + 1, y)].bldg == Building::Road {
            m |= 2; // E
        }
        if y + 1 < GRID && self.tiles[idx(x, y + 1)].bldg == Building::Road {
            m |= 4; // S
        }
        if x > 0 && self.tiles[idx(x - 1, y)].bldg == Building::Road {
            m |= 8; // W
        }
        m
    }

    /// Apply a build/bulldoze tool to tile (x, y). Returns Ok(spent) or Err(reason).
    pub fn apply_tool(&mut self, tool: Tool, x: usize, y: usize) -> Result<i32, &'static str> {
        if x >= GRID || y >= GRID {
            return Err("Out of bounds");
        }
        let i = idx(x, y);
        let tile = self.tiles[i];

        match tool {
            Tool::Inspect => return Ok(0),
            Tool::Bulldoze => {
                if tile.on_fire > 0 {
                    // Bulldozing a burning tile puts out the fire & clears it
                    if self.money < 5 {
                        return Err("Need $5");
                    }
                    self.money -= 5;
                    self.tiles[i].bldg = Building::None;
                    self.tiles[i].level = 0;
                    self.tiles[i].growth = 0;
                    self.tiles[i].on_fire = 0;
                    self.spawn_burst(x, y, ParticleKind::Dust, 6);
                    self.push_float(x, y, "-$5", false);
                    self.after_map_change();
                    return Ok(5);
                }
                if tile.bldg == Building::None && tile.terrain != Terrain::Forest {
                    return Err("Nothing to clear");
                }
                if self.money < 5 {
                    return Err("Need $5");
                }
                self.money -= 5;
                if tile.bldg != Building::None {
                    self.tiles[i].bldg = Building::None;
                    self.tiles[i].level = 0;
                    self.tiles[i].growth = 0;
                } else if tile.terrain == Terrain::Forest {
                    self.tiles[i].terrain = Terrain::Grass;
                }
                self.spawn_burst(x, y, ParticleKind::Dust, 6);
                self.push_float(x, y, "-$5", false);
                self.after_map_change();
                return Ok(5);
            }
            _ => {}
        }

        let bldg = tool.building().ok_or("Invalid tool")?;
        // Already same building?
        if tile.bldg == bldg {
            return Err("Already built");
        }
        // Water rules: only Roads (bridges!) can be built on water
        if tile.terrain == Terrain::Water && bldg != Building::Road {
            return Err("Only roads (bridges) on water");
        }
        // Don't overwrite existing buildings without bulldozing (except zoning over empty)
        if tile.bldg != Building::None {
            return Err("Bulldoze first");
        }

        let cost = if tile.terrain == Terrain::Water && bldg == Building::Road {
            bldg.cost() * 2 // Bridges cost $30
        } else {
            bldg.cost()
        };

        if self.money < cost {
            return Err("Not enough funds");
        }

        self.money -= cost;
        self.tiles[i].bldg = bldg;
        self.tiles[i].level = if bldg.is_zone() { 0 } else { 1 };
        self.tiles[i].growth = 0;
        self.tiles[i].on_fire = 0;
        self.tiles[i].variant = (self.rng.next_u32() & 3) as u8;
        if self.tiles[i].terrain == Terrain::Forest {
            self.tiles[i].terrain = Terrain::Grass;
        }

        self.spawn_burst(x, y, ParticleKind::Sparkle, 5);
        self.push_float(x, y, &format!("-${}", cost), false);
        self.after_map_change();
        Ok(cost)
    }

    /// Emergency fire extinguish on a burning tile ($40).
    pub fn extinguish_fire(&mut self, x: usize, y: usize) -> Result<(), &'static str> {
        let i = idx(x, y);
        if self.tiles[i].on_fire == 0 {
            return Err("Not on fire");
        }
        if self.money < 40 {
            return Err("Need $40");
        }
        self.money -= 40;
        self.tiles[i].on_fire = 0;
        self.spawn_burst(x, y, ParticleKind::Sparkle, 8);
        self.push_float(x, y, "EXTINGUISHED!", true);
        self.after_map_change();
        Ok(())
    }

    pub fn take_bond(&mut self) -> Result<(), &'static str> {
        if self.bonds >= 3 {
            return Err("Max 3 bonds");
        }
        self.bonds += 1;
        self.money += 2000;
        self.toast = Some(("Issued $2,000 Municipal Bond".into(), 2.8));
        self.recompute_stats();
        Ok(())
    }

    pub fn repay_bond(&mut self) -> Result<(), &'static str> {
        if self.bonds == 0 {
            return Err("No active bonds");
        }
        if self.money < 2000 {
            return Err("Need $2,000");
        }
        self.bonds -= 1;
        self.money -= 2000;
        self.toast = Some(("Repaid $2,000 Bond!".into(), 2.8));
        self.recompute_stats();
        Ok(())
    }

    pub fn after_map_change(&mut self) {
        self.recompute_networks();
        self.recompute_stats();
        self.dirty_map = true;
    }

    /// Recomputes road access, BFS power & water grids, pollution, service coverage, and land value.
    pub fn recompute_networks(&mut self) {
        // 1. Reset derived fields
        for t in &mut self.tiles {
            t.powered = false;
            t.watered = false;
            t.has_road = false;
            t.pollution = 0;
            t.fire_cov = 0;
            t.police_cov = 0;
            t.school_cov = 0;
            t.land_value = 30;
        }

        // 2. Road access (within Manhattan distance 2 of any Road)
        for y in 0..GRID {
            for x in 0..GRID {
                if self.tiles[idx(x, y)].bldg == Building::Road {
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            if dx.abs() + dy.abs() <= 2 {
                                let nx = x as i32 + dx;
                                let ny = y as i32 + dy;
                                if nx >= 0 && ny >= 0 && (nx as usize) < GRID && (ny as usize) < GRID {
                                    self.tiles[idx(nx as usize, ny as usize)].has_road = true;
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Power Grid BFS
        let mut power_cap = 0i32;
        let mut power_used = 0i32;
        let mut q = VecDeque::new();
        let mut visited = [false; NUM_TILES];
        for y in 0..GRID {
            for x in 0..GRID {
                let i = idx(x, y);
                let b = self.tiles[i].bldg;
                if self.tiles[i].on_fire == 0 && (b == Building::CoalPower || b == Building::SolarPower) {
                    power_cap += if b == Building::CoalPower { 48 } else { 24 };
                    self.tiles[i].powered = true;
                    visited[i] = true;
                    q.push_back((x, y));
                }
            }
        }
        while let Some((x, y)) = q.pop_front() {
            for n in neighbors4(x, y).into_iter().flatten() {
                let ni = idx(n.0, n.1);
                if visited[ni] {
                    continue;
                }
                let b = self.tiles[ni].bldg;
                if b == Building::None {
                    continue;
                }
                visited[ni] = true;
                let need = b.power_need(self.tiles[ni].level);
                if power_used + need <= power_cap {
                    power_used += need;
                    self.tiles[ni].powered = true;
                    q.push_back(n);
                } else {
                    // Still track demand even if brownout
                    power_used += need;
                }
            }
        }
        // Count unreached buildings' power demand for accurate meter
        for i in 0..NUM_TILES {
            if !visited[i] && self.tiles[i].bldg != Building::None {
                power_used += self.tiles[i].bldg.power_need(self.tiles[i].level);
            }
        }
        self.power_cap = power_cap;
        self.power_used = power_used;

        // 4. Water Grid BFS (Towers supply radius 3 + connected roads/buildings)
        let mut water_cap = 0i32;
        let mut water_used = 0i32;
        q.clear();
        visited.fill(false);
        for y in 0..GRID {
            for x in 0..GRID {
                let i = idx(x, y);
                if self.tiles[i].bldg == Building::WaterTower && self.tiles[i].on_fire == 0 {
                    let near_water = neighbors4(x, y)
                        .into_iter()
                        .flatten()
                        .any(|(nx, ny)| self.tiles[idx(nx, ny)].terrain == Terrain::Water);
                    water_cap += if near_water { 55 } else { 38 };
                    self.tiles[i].watered = true;
                    visited[i] = true;
                    q.push_back((x, y));
                    // Seed immediate radius-2 neighbors so towers work even without touching every lot
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            if dx.abs() + dy.abs() <= 2 {
                                let nx = x as i32 + dx;
                                let ny = y as i32 + dy;
                                if nx >= 0 && ny >= 0 && (nx as usize) < GRID && (ny as usize) < GRID {
                                    let ni = idx(nx as usize, ny as usize);
                                    if !visited[ni] && self.tiles[ni].bldg != Building::None {
                                        visited[ni] = true;
                                        let need = self.tiles[ni].bldg.water_need(self.tiles[ni].level);
                                        if water_used + need <= water_cap {
                                            water_used += need;
                                            self.tiles[ni].watered = true;
                                            q.push_back((nx as usize, ny as usize));
                                        } else {
                                            water_used += need;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        while let Some((x, y)) = q.pop_front() {
            for n in neighbors4(x, y).into_iter().flatten() {
                let ni = idx(n.0, n.1);
                if visited[ni] || self.tiles[ni].bldg == Building::None {
                    continue;
                }
                visited[ni] = true;
                let need = self.tiles[ni].bldg.water_need(self.tiles[ni].level);
                if water_used + need <= water_cap {
                    water_used += need;
                    self.tiles[ni].watered = true;
                    q.push_back(n);
                } else {
                    water_used += need;
                }
            }
        }
        for i in 0..NUM_TILES {
            if !visited[i] && self.tiles[i].bldg != Building::None {
                water_used += self.tiles[i].bldg.water_need(self.tiles[i].level);
            }
        }
        self.water_cap = water_cap;
        self.water_used = water_used;

        // 5. Radiating fields: Pollution, Civic Services, Park/Waterfront Land Value
        for y in 0..GRID {
            for x in 0..GRID {
                let t = self.tiles[idx(x, y)];
                // Waterfront & Forest natural appeal
                if t.terrain == Terrain::Water {
                    add_radius_value(&mut self.tiles, x, y, 2, 22, FieldKind::LandVal);
                } else if t.terrain == Terrain::Forest {
                    add_radius_value(&mut self.tiles, x, y, 2, 10, FieldKind::LandVal);
                }

                if t.on_fire > 0 {
                    add_radius_value(&mut self.tiles, x, y, 3, 40, FieldKind::Pollution);
                    continue;
                }

                match t.bldg {
                    Building::CoalPower => {
                        add_radius_value(&mut self.tiles, x, y, 4, 55, FieldKind::Pollution);
                    }
                    Building::Ind if t.level > 0 => {
                        let p = 18 + t.level as i32 * 9;
                        add_radius_value(&mut self.tiles, x, y, 3, p, FieldKind::Pollution);
                    }
                    Building::Park => {
                        add_radius_value(&mut self.tiles, x, y, 4, 34, FieldKind::LandVal);
                        add_radius_value(&mut self.tiles, x, y, 2, -16, FieldKind::Pollution);
                    }
                    Building::FireStation if t.powered => {
                        add_radius_value(&mut self.tiles, x, y, 5, 100, FieldKind::Fire);
                    }
                    Building::Police if t.powered => {
                        add_radius_value(&mut self.tiles, x, y, 5, 100, FieldKind::Police);
                        add_radius_value(&mut self.tiles, x, y, 5, 18, FieldKind::LandVal);
                    }
                    Building::School if t.powered => {
                        add_radius_value(&mut self.tiles, x, y, 5, 100, FieldKind::School);
                        add_radius_value(&mut self.tiles, x, y, 5, 22, FieldKind::LandVal);
                    }
                    Building::Spire if t.powered => {
                        add_radius_value(&mut self.tiles, x, y, 7, 36, FieldKind::LandVal);
                        add_radius_value(&mut self.tiles, x, y, 6, 60, FieldKind::Police);
                    }
                    _ => {}
                }
            }
        }

        // Apply pollution penalty to land value
        for t in &mut self.tiles {
            let lv = (t.land_value as i32 - (t.pollution as i32 * 3) / 4).clamp(5, 100);
            t.land_value = lv as u8;
        }
    }

    pub fn recompute_stats(&mut self) {
        let mut pop = 0u32;
        let mut jobs = 0u32;
        let mut res_tiles = 0u32;
        let mut com_jobs = 0u32;
        let mut ind_jobs = 0u32;
        let mut happy_sum = 0i32;
        let mut happy_cnt = 0i32;
        let mut fires = 0u32;
        let mut unpowered = 0u32;
        let mut unwatered = 0u32;

        let mut b = BudgetBreakdown::default();
        let tax = self.tax_rate as i32;

        for t in &self.tiles {
            let tp = t.population();
            let tj = t.jobs();
            pop += tp;
            jobs += tj;
            if t.on_fire > 0 {
                fires += 1;
            }
            if t.bldg.is_zone() {
                if !t.powered {
                    unpowered += 1;
                }
                if !t.watered {
                    unwatered += 1;
                }
            }

            let lv_mult = 80 + t.land_value as i32; // 85..180
            match t.bldg {
                Building::Res => {
                    res_tiles += 1;
                    if tp > 0 {
                        b.res_tax += ((tp as i32 * tax * lv_mult) / 420).max(1);
                        let mut h = 72i32;
                        if !t.powered {
                            h -= 28;
                        }
                        if !t.watered {
                            h -= 22;
                        }
                        h += (t.land_value as i32 - 35) / 2;
                        h -= (t.pollution as i32) / 2;
                        if t.police_cov > 0 {
                            h += 7;
                        }
                        if t.school_cov > 0 {
                            h += 8;
                        }
                        h -= (tax - 9) * 5;
                        happy_sum += h.clamp(5, 100);
                        happy_cnt += 1;
                    }
                }
                Building::Com => {
                    com_jobs += tj;
                    if tj > 0 {
                        b.com_tax += ((tj as i32 * tax * lv_mult) / 340).max(1);
                    }
                }
                Building::Ind => {
                    ind_jobs += tj;
                    if tj > 0 {
                        b.ind_tax += ((tj as i32 * tax * 115) / 360).max(1);
                    }
                }
                Building::Road => b.road_upkeep += t.bldg.upkeep(),
                Building::CoalPower | Building::SolarPower | Building::WaterTower => {
                    b.util_upkeep += t.bldg.upkeep();
                }
                Building::Park
                | Building::FireStation
                | Building::Police
                | Building::School
                | Building::Spire => {
                    b.civic_upkeep += t.bldg.upkeep();
                }
                Building::None => {}
            }
        }

        b.bond_interest = self.bonds as i32 * 20;
        let total_in = b.res_tax + b.com_tax + b.ind_tax;
        let total_out = b.road_upkeep + b.util_upkeep + b.civic_upkeep + b.bond_interest;
        b.net = total_in - total_out;

        self.total_pop = pop;
        self.total_jobs = jobs;
        self.budget = b;
        self.happiness = if happy_cnt > 0 {
            (happy_sum / happy_cnt).clamp(5, 100) as u8
        } else {
            (78 - (tax - 9) * 4).clamp(20, 100) as u8
        };

        // Classic RCI Demand formulas
        let tax_mod = (9 - tax) * 9;
        let happy_mod = (self.happiness as i32 - 55) / 2;
        let workers = (pop as i32 * 6) / 10; // 60% workforce

        let r_raw = if pop < 30 {
            65 + tax_mod
        } else {
            ((jobs as i32 - workers) * 2 + 28 + happy_mod + tax_mod).clamp(-100, 100)
        };
        let c_raw = if pop < 20 {
            25 + tax_mod
        } else {
            (((pop as i32 * 4) / 10 - com_jobs as i32) * 2 + (ind_jobs as i32 / 5) + 20 + tax_mod)
                .clamp(-100, 100)
        };
        let i_raw = if pop < 20 && ind_jobs < 20 {
            55 + tax_mod
        } else {
            (((pop as i32 * 35) / 100 - ind_jobs as i32) * 2 + 24 + tax_mod).clamp(-100, 100)
        };

        self.r_demand = r_raw.clamp(-100, 100) as i8;
        self.c_demand = c_raw.clamp(-100, 100) as i8;
        self.i_demand = i_raw.clamp(-100, 100) as i8;

        // Contextual advisor ticker
        if fires > 0 {
            self.ticker = format!("ALERT: {} building(s) on fire! Build a Fire Station or tap to extinguish!", fires);
        } else if self.power_cap == 0 && res_tiles > 0 {
            self.ticker = "Advisor: Build a Coal Plant or Solar Farm to power your zones!".into();
        } else if self.power_used > self.power_cap {
            self.ticker = format!("Power grid overloaded ({}/{} MW)! Build more power!", self.power_used, self.power_cap);
        } else if self.water_cap == 0 && res_tiles > 0 {
            self.ticker = "Advisor: Place a Water Tower (bonus near water!) so zones can grow.".into();
        } else if self.water_used > self.water_cap {
            self.ticker = format!("Water shortage ({}/{})! Add another Water Tower.", self.water_used, self.water_cap);
        } else if unpowered > 0 {
            self.ticker = format!("{} zone(s) disconnected from power. Connect via roads/buildings.", unpowered);
        } else if unwatered > 0 {
            self.ticker = format!("{} zone(s) need water pipes (connect via roads/buildings).", unwatered);
        } else if self.happiness < 45 {
            self.ticker = "Citizens are unhappy! Lower taxes, add Parks, Police, or an Academy.".into();
        } else if self.r_demand > 45 {
            self.ticker = "Housing boom! Zone more Residential neighborhoods.".into();
        } else if self.c_demand > 45 {
            self.ticker = "Shoppers everywhere! Zone Commercial districts for high tax revenue.".into();
        } else if self.i_demand > 45 {
            self.ticker = "Industry booming! Zone Industrial away from homes to avoid smog.".into();
        } else if self.total_pop >= 500 {
            self.ticker = format!("{} is thriving! Pop {} · Happiness {}% · Net {:+}$/mo", self.rank_name(), self.total_pop, self.happiness, self.budget.net);
        } else {
            self.ticker = format!("{} · Grow to {} pop for next rank! Add Parks & Schools for skyscrapers.", self.rank_name(), self.next_milestone_pop());
        }
    }

    pub fn next_milestone_pop(&self) -> u32 {
        let i = (self.milestone_idx as usize).min(MILESTONES.len() - 1);
        MILESTONES[i].0
    }

    /// Per-frame update (dt in seconds).
    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.1);
        self.sim_time += dt;

        // Toast timer
        if let Some((_, ref mut t)) = self.toast {
            *t -= dt;
            if *t <= 0.0 {
                self.toast = None;
            }
        }

        // Particles & float texts always animate smoothly
        self.update_particles(dt);
        self.update_float_texts(dt);

        if self.speed == 0 {
            return;
        }
        let mult = if self.speed == 2 { 3.0 } else { 1.0 };
        let sim_dt = dt * mult;

        self.update_cars(sim_dt);

        // Emit ambient smoke & fire particles
        self.particle_timer += sim_dt;
        if self.particle_timer >= 0.22 {
            self.particle_timer = 0.0;
            self.emit_ambient_particles();
        }

        // Advance calendar (~4.5 seconds per month at 1x)
        self.day_progress += sim_dt / 4.5;
        if self.day_progress >= 1.0 {
            self.day_progress -= 1.0;
            self.step_month();
        }
    }

    /// Execute one full SimCity monthly simulation tick.
    pub fn step_month(&mut self) {
        self.month += 1;
        if self.month > 12 {
            self.month = 1;
            self.year += 1;
            self.needs_save = true;
        }

        // 1. Collect budget
        self.recompute_stats();
        self.money += self.budget.net;
        if self.money < -1000 {
            self.money = -1000;
        }

        // 2. Grow / evolve zones
        let mut changed = false;
        let mut upgrades: Vec<(usize, usize, u8)> = Vec::new();
        for y in 0..GRID {
            for x in 0..GRID {
                let i = idx(x, y);
                let t = self.tiles[i];
                if !t.bldg.is_zone() || t.on_fire > 0 {
                    continue;
                }
                let demand = match t.bldg {
                    Building::Res => self.r_demand as i32,
                    Building::Com => self.c_demand as i32,
                    Building::Ind => self.i_demand as i32,
                    _ => 0,
                };

                let ready = t.powered && t.has_road && (t.watered || t.level == 0);
                if ready && demand > -10 {
                    // Determine max allowed level for this tile's desirability/services
                    let max_lvl = match t.bldg {
                        Building::Res => {
                            if !t.watered {
                                1
                            } else if t.land_value >= 58 && t.school_cov > 0 {
                                4
                            } else if t.land_value >= 42 && (t.police_cov > 0 || t.school_cov > 0) {
                                3
                            } else if t.land_value >= 28 {
                                2
                            } else {
                                1
                            }
                        }
                        Building::Com => {
                            if !t.watered {
                                1
                            } else if t.land_value >= 60 && self.total_pop >= 300 {
                                4
                            } else if t.land_value >= 42 && self.total_pop >= 120 {
                                3
                            } else if t.land_value >= 25 {
                                2
                            } else {
                                1
                            }
                        }
                        Building::Ind => {
                            if !t.watered {
                                1
                            } else if t.school_cov > 0 && self.total_pop >= 250 {
                                4
                            } else if t.fire_cov > 0 && self.total_pop >= 90 {
                                3
                            } else {
                                2
                            }
                        }
                        _ => 1,
                    };

                    if t.level < max_lvl {
                        let gain = 22 + (demand.max(0) / 3) + (self.rng.next_u32() % 18) as i32;
                        self.tiles[i].growth += gain as i16;
                        let thresh = 55 + (t.level as i16) * 35;
                        if self.tiles[i].growth >= thresh {
                            self.tiles[i].level += 1;
                            self.tiles[i].growth = 0;
                            self.tiles[i].variant = (self.rng.next_u32() & 3) as u8;
                            upgrades.push((x, y, self.tiles[i].level));
                            changed = true;
                        }
                    }
                } else if !t.powered || !t.has_road {
                    // Slow decline if abandoned without power/road
                    if t.level > 1 {
                        self.tiles[i].growth -= 18;
                        if self.tiles[i].growth <= -70 {
                            self.tiles[i].level -= 1;
                            self.tiles[i].growth = 0;
                            changed = true;
                        }
                    }
                }
            }
        }

        for (x, y, lvl) in upgrades {
            self.spawn_burst(x, y, ParticleKind::Sparkle, 7);
            if lvl >= 3 {
                self.push_float(x, y, &format!("LV {}!", lvl), true);
            }
        }

        // 3. Fire simulation (only once city has > 120 pop, rare & fair)
        let mut new_fires: Vec<(usize, usize)> = Vec::new();
        for y in 0..GRID {
            for x in 0..GRID {
                let i = idx(x, y);
                if self.tiles[i].on_fire > 0 {
                    if self.tiles[i].fire_cov > 0 {
                        // Fire station quickly puts it out!
                        self.tiles[i].on_fire = self.tiles[i].on_fire.saturating_sub(45);
                        if self.tiles[i].on_fire == 0 {
                            self.push_float(x, y, "SAVED!", true);
                            changed = true;
                        }
                    } else {
                        self.tiles[i].on_fire = self.tiles[i].on_fire.saturating_add(16).min(100);
                        // Small chance to spread to adjacent flammable building
                        if self.tiles[i].on_fire >= 50 && (self.rng.next_u32() % 100) < 18 {
                            for (nx, ny) in neighbors4(x, y).into_iter().flatten() {
                                let ni = idx(nx, ny);
                                let nb = self.tiles[ni].bldg;
                                if nb != Building::None
                                    && nb != Building::Road
                                    && nb != Building::Park
                                    && self.tiles[ni].on_fire == 0
                                    && self.tiles[ni].fire_cov == 0
                                {
                                    new_fires.push((nx, ny));
                                    break;
                                }
                            }
                        }
                        // Burns down if left unchecked at 100
                        if self.tiles[i].on_fire >= 100 {
                            self.tiles[i].bldg = Building::None;
                            self.tiles[i].level = 0;
                            self.tiles[i].on_fire = 0;
                            self.spawn_burst(x, y, ParticleKind::Dust, 8);
                            changed = true;
                        }
                    }
                }
            }
        }
        for (fx, fy) in new_fires {
            self.tiles[idx(fx, fy)].on_fire = 25;
            changed = true;
        }
        // Rare random fire spark in uncovered industrial/dense zones when pop >= 180
        if self.total_pop >= 180 && (self.rng.next_u32() % 100) < 4 {
            let rx = self.rng.usize(GRID);
            let ry = self.rng.usize(GRID);
            let t = self.tiles[idx(rx, ry)];
            if t.bldg.is_zone() && t.level >= 2 && t.fire_cov == 0 && t.on_fire == 0 {
                self.tiles[idx(rx, ry)].on_fire = 25;
                self.toast = Some(("Fire broke out! Build a Fire Station!".into(), 3.2));
                changed = true;
            }
        }

        if changed {
            self.recompute_networks();
            self.dirty_map = true;
        }
        self.recompute_stats();

        // 4. Check milestones
        while (self.milestone_idx as usize) < MILESTONES.len() {
            let (req_pop, title, grant) = MILESTONES[self.milestone_idx as usize];
            if self.total_pop >= req_pop {
                self.milestone_idx += 1;
                self.money += grant;
                self.toast = Some((format!("RANK UP: {}! +${} Grant!", title, grant), 4.0));
                self.needs_save = true;
            } else {
                break;
            }
        }
    }

    fn update_cars(&mut self, dt: f32) {
        // Desired car count scales with road count & population
        let mut roads: Vec<(usize, usize)> = Vec::new();
        for y in 0..GRID {
            for x in 0..GRID {
                if self.tiles[idx(x, y)].bldg == Building::Road {
                    roads.push((x, y));
                }
            }
        }
        let target_cars = ((roads.len() / 2).min(6 + (self.total_pop as usize) / 40)).min(34);
        while self.cars.len() > target_cars {
            self.cars.pop();
        }
        if roads.len() >= 2 && self.cars.len() < target_cars && (self.rng.next_u32() % 10) < 3 {
            let (rx, ry) = roads[self.rng.usize(roads.len())];
            let adj: Vec<(usize, usize)> = neighbors4(rx, ry)
                .into_iter()
                .flatten()
                .filter(|&(nx, ny)| self.tiles[idx(nx, ny)].bldg == Building::Road)
                .collect();
            if !adj.is_empty() {
                let (nx, ny) = adj[self.rng.usize(adj.len())];
                self.cars.push(Car {
                    x: rx,
                    y: ry,
                    nx,
                    ny,
                    t: 0.0,
                    speed: 0.9 + self.rng.f32() * 0.7,
                    color_idx: (self.rng.next_u32() % 6) as u8,
                });
            }
        }

        let mut i = 0;
        while i < self.cars.len() {
            let car = &mut self.cars[i];
            if self.tiles[idx(car.x, car.y)].bldg != Building::Road
                || self.tiles[idx(car.nx, car.ny)].bldg != Building::Road
            {
                self.cars.swap_remove(i);
                continue;
            }
            car.t += dt * car.speed;
            if car.t >= 1.0 {
                car.t -= 1.0;
                let prev = (car.x, car.y);
                car.x = car.nx;
                car.y = car.ny;
                let adj: Vec<(usize, usize)> = neighbors4(car.x, car.y)
                    .into_iter()
                    .flatten()
                    .filter(|&(nx, ny)| self.tiles[idx(nx, ny)].bldg == Building::Road)
                    .collect();
                if adj.is_empty() {
                    self.cars.swap_remove(i);
                    continue;
                }
                // Prefer not immediately U-turning if other exits exist
                let forward: Vec<(usize, usize)> = adj.iter().copied().filter(|&p| p != prev).collect();
                let pick = if !forward.is_empty() {
                    forward[self.rng.usize(forward.len())]
                } else {
                    adj[0]
                };
                car.nx = pick.0;
                car.ny = pick.1;
            }
            i += 1;
        }
    }

    fn emit_ambient_particles(&mut self) {
        if self.particles.len() > 80 {
            return;
        }
        for y in 0..GRID {
            for x in 0..GRID {
                let t = self.tiles[idx(x, y)];
                if t.on_fire > 0 {
                    self.particles.push(Particle {
                        gx: x as f32 + 0.35 + self.rng.f32() * 0.3,
                        gy: y as f32 + 0.35 + self.rng.f32() * 0.3,
                        z: 10.0,
                        vz: 24.0 + self.rng.f32() * 14.0,
                        vx: (self.rng.f32() - 0.5) * 8.0,
                        life: 0.7,
                        max_life: 0.7,
                        kind: ParticleKind::Flame,
                    });
                } else if (t.bldg == Building::CoalPower || (t.bldg == Building::Ind && t.level >= 2))
                    && t.powered
                    && (self.rng.next_u32() % 100) < 35
                {
                    let z0 = if t.bldg == Building::CoalPower { 36.0 } else { 22.0 };
                    self.particles.push(Particle {
                        gx: x as f32 + 0.5,
                        gy: y as f32 + 0.5,
                        z: z0,
                        vz: 14.0 + self.rng.f32() * 8.0,
                        vx: 5.0 + self.rng.f32() * 6.0,
                        life: 1.5,
                        max_life: 1.5,
                        kind: ParticleKind::Smoke,
                    });
                }
            }
        }
    }

    fn update_particles(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
                continue;
            }
            p.z += p.vz * dt;
            p.gx += (p.vx * 0.015) * dt;
            i += 1;
        }
    }

    fn update_float_texts(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.float_texts.len() {
            let ft = &mut self.float_texts[i];
            ft.life -= dt;
            ft.z += 28.0 * dt;
            if ft.life <= 0.0 {
                self.float_texts.swap_remove(i);
                continue;
            }
            i += 1;
        }
    }

    pub fn spawn_burst(&mut self, x: usize, y: usize, kind: ParticleKind, count: usize) {
        for _ in 0..count {
            self.particles.push(Particle {
                gx: x as f32 + 0.25 + self.rng.f32() * 0.5,
                gy: y as f32 + 0.25 + self.rng.f32() * 0.5,
                z: 8.0 + self.rng.f32() * 14.0,
                vz: 22.0 + self.rng.f32() * 24.0,
                vx: (self.rng.f32() - 0.5) * 24.0,
                life: 0.65 + self.rng.f32() * 0.35,
                max_life: 1.0,
                kind,
            });
        }
    }

    pub fn push_float(&mut self, x: usize, y: usize, text: &str, positive: bool) {
        if self.float_texts.len() > 16 {
            self.float_texts.remove(0);
        }
        self.float_texts.push(FloatText {
            gx: x as f32 + 0.5,
            gy: y as f32 + 0.5,
            z: 22.0,
            life: 1.15,
            text: text.to_string(),
            positive,
        });
    }
}

#[derive(Clone, Copy)]
enum FieldKind {
    LandVal,
    Pollution,
    Fire,
    Police,
    School,
}

fn add_radius_value(tiles: &mut [Tile; NUM_TILES], cx: usize, cy: usize, rad: i32, peak: i32, kind: FieldKind) {
    for dy in -rad..=rad {
        for dx in -rad..=rad {
            let d = dx.abs() + dy.abs();
            if d > rad {
                continue;
            }
            let nx = cx as i32 + dx;
            let ny = cy as i32 + dy;
            if nx < 0 || ny < 0 || nx as usize >= GRID || ny as usize >= GRID {
                continue;
            }
            let falloff = (peak * (rad + 1 - d)) / (rad + 1);
            let t = &mut tiles[idx(nx as usize, ny as usize)];
            match kind {
                FieldKind::LandVal => {
                    t.land_value = (t.land_value as i32 + falloff).clamp(0, 100) as u8;
                }
                FieldKind::Pollution => {
                    t.pollution = (t.pollution as i32 + falloff).clamp(0, 100) as u8;
                }
                FieldKind::Fire => {
                    t.fire_cov = t.fire_cov.saturating_add(falloff.max(0) as u8).min(100);
                }
                FieldKind::Police => {
                    t.police_cov = t.police_cov.saturating_add(falloff.max(0) as u8).min(100);
                }
                FieldKind::School => {
                    t.school_cov = t.school_cov.saturating_add(falloff.max(0) as u8).min(100);
                }
            }
        }
    }
}

fn generate_terrain(tiles: &mut [Tile; NUM_TILES], preset: MapPreset, rng: &mut Rng) {
    let phase = rng.f32() * 6.28;
    for y in 0..GRID {
        for x in 0..GRID {
            let fx = x as f32;
            let fy = y as f32;
            let is_water = match preset {
                MapPreset::Riverbend => {
                    // Scenic S-curve river running across the map
                    let river_y = 7.5 + (fx * 0.42 + phase).sin() * 2.4;
                    (fy - river_y).abs() < 1.35
                }
                MapPreset::TwinIsles => {
                    // Cross channel + outer bay corners
                    let river_y = 7.5 + (fx * 0.35).sin() * 1.4;
                    let river_x = 7.5 + (fy * 0.35).cos() * 1.4;
                    (fy - river_y).abs() < 1.15 || (fx - river_x).abs() < 1.15
                }
                MapPreset::Bayfront => {
                    // Lush coastal bay along bottom-right edge
                    let coast = 12.2 + (fx * 0.45 + phase).sin() * 1.4;
                    fy > coast || (fx > 13.0 && fy > 9.0)
                }
            };

            let variant = (rng.next_u32() & 3) as u8;
            let terrain = if is_water {
                Terrain::Water
            } else {
                Terrain::Grass
            };
            tiles[idx(x, y)] = Tile::new(terrain, variant);
        }
    }

    // Add sandy banks next to water + natural forest groves
    for y in 0..GRID {
        for x in 0..GRID {
            let i = idx(x, y);
            if tiles[i].terrain != Terrain::Grass {
                continue;
            }
            let near_water = neighbors4(x, y)
                .into_iter()
                .flatten()
                .any(|(nx, ny)| tiles[idx(nx, ny)].terrain == Terrain::Water);
            if near_water && (rng.next_u32() % 100) < 42 {
                tiles[i].terrain = Terrain::Sand;
            } else if !near_water && (rng.next_u32() % 100) < 16 {
                tiles[i].terrain = Terrain::Forest;
            }
        }
    }
}
