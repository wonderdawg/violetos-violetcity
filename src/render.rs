//! High-speed 2.5D Isometric Renderer for Violet City.
//!
//! Uses direct scanline fills on `violet::Canvas` for blazing-fast ARMv7 performance,
//! with static map caching (`map_cache`) so each frame only composites the cached
//! isometric city + dynamic animated elements (cars, water shimmer, smoke/flames,
//! blinking utility alerts, cursor, particles, and floating popups).

use violet::{mix, rgb, Canvas, Color, Fonts, Rect, H, W};

use crate::sim::{idx, Building, City, Overlay, ParticleKind, Terrain, Tile, GRID};

pub const VIEW_TOP: i32 = 132;
pub const VIEW_BOT: i32 = 1326;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub x: f32,    // screen x of grid (0,0) center
    pub y: f32,    // screen y of grid (0,0) center
    pub zoom: f32, // 0.65 ..= 1.75
}

impl Camera {
    pub fn centered() -> Self {
        let zoom = 0.94;
        let tw = 28.0 * zoom;
        let th = tw * 0.5;
        let mid_y = (VIEW_TOP + VIEW_BOT) as f32 * 0.5;
        Self {
            x: W as f32 * 0.5,
            y: mid_y - (GRID as f32 - 1.0) * th + 34.0,
            zoom,
        }
    }

    #[inline]
    pub fn half_w(&self) -> f32 {
        28.0 * self.zoom
    }

    #[inline]
    pub fn half_h(&self) -> f32 {
        14.0 * self.zoom
    }

    #[inline]
    pub fn grid_to_screen(&self, gx: f32, gy: f32) -> (f32, f32) {
        let tw = self.half_w();
        let th = self.half_h();
        (self.x + (gx - gy) * tw, self.y + (gx + gy) * th)
    }

    #[inline]
    pub fn screen_to_grid(&self, sx: f32, sy: f32) -> (i32, i32) {
        let dx = (sx - self.x) / self.half_w();
        let dy = (sy - self.y) / self.half_h();
        let gx = ((dx + dy) * 0.5 + 0.5).floor() as i32;
        let gy = ((dy - dx) * 0.5 + 0.5).floor() as i32;
        (gx, gy)
    }

    pub fn clamp(&mut self) {
        let tw = self.half_w();
        let th = self.half_h();
        let span_x = GRID as f32 * tw;
        let span_y = GRID as f32 * th;
        self.x = self.x.clamp(W as f32 * 0.5 - span_x * 0.85, W as f32 * 0.5 + span_x * 0.85);
        self.y = self.y.clamp(VIEW_TOP as f32 - span_y * 0.75, VIEW_BOT as f32 - span_y * 0.25);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        let cx = W as f32 * 0.5;
        let cy = (VIEW_TOP + VIEW_BOT) as f32 * 0.5;
        let old_z = self.zoom;
        let new_z = (old_z * factor).clamp(0.65, 1.75);
        let ratio = new_z / old_z;
        self.x = cx + (self.x - cx) * ratio;
        self.y = cy + (self.y - cy) * ratio;
        self.zoom = new_z;
        self.clamp();
    }
}

/// Theme colors for Day vs Night mode.
#[derive(Clone, Copy)]
struct Theme {
    sky_top: Color,
    sky_bot: Color,
    grass_a: Color,
    grass_b: Color,
    sand: Color,
    water_a: Color,
    water_b: Color,
    road: Color,
    road_line: Color,
    bridge_pier: Color,
    earth_left: Color,
    earth_right: Color,
    night: bool,
}

fn theme(night: bool) -> Theme {
    if night {
        Theme {
            sky_top: rgb(9, 7, 22),
            sky_bot: rgb(26, 14, 48),
            grass_a: rgb(28, 52, 46),
            grass_b: rgb(24, 46, 42),
            sand: rgb(76, 68, 56),
            water_a: rgb(16, 42, 74),
            water_b: rgb(20, 50, 86),
            road: rgb(38, 40, 54),
            road_line: rgb(138, 128, 170),
            bridge_pier: rgb(24, 24, 36),
            earth_left: rgb(32, 22, 46),
            earth_right: rgb(20, 14, 32),
            night: true,
        }
    } else {
        Theme {
            sky_top: rgb(46, 54, 112),
            sky_bot: rgb(92, 72, 148),
            grass_a: rgb(88, 162, 94),
            grass_b: rgb(80, 152, 86),
            sand: rgb(218, 198, 138),
            water_a: rgb(42, 138, 206),
            water_b: rgb(54, 152, 218),
            road: rgb(66, 70, 84),
            road_line: rgb(238, 214, 118),
            bridge_pier: rgb(84, 86, 98),
            earth_left: rgb(104, 76, 64),
            earth_right: rgb(72, 52, 46),
            night: false,
        }
    }
}

/// Render the static terrain + buildings + diorama edge into `cache`.
pub fn render_static_map(
    cache: &mut Canvas,
    city: &City,
    cam: &Camera,
    overlay: Overlay,
    night: bool,
) {
    let th = theme(night);
    cache.reset_clip();
    cache.gradient(Rect::new(0, 0, W as i32, H as i32), th.sky_top, th.sky_bot);

    // Subtle stars in the sky
    for s in 0..42 {
        let sx = ((s * 173 + 47) % W) as i32;
        let sy = VIEW_TOP + ((s * 97 + 23) % (VIEW_BOT - VIEW_TOP) as usize) as i32;
        let col = if night {
            if s % 3 == 0 { rgb(186, 150, 255) } else { rgb(140, 148, 196) }
        } else {
            rgb(92, 76, 138)
        };
        if sy > VIEW_TOP && sy < VIEW_BOT {
            put_px(cache, sx, sy, col);
            if night && s % 5 == 0 {
                put_px(cache, sx + 1, sy, col);
                put_px(cache, sx, sy + 1, col);
            }
        }
    }

    cache.set_clip(Rect::new(0, VIEW_TOP, W as i32, VIEW_BOT));

    let hw = cam.half_w();
    let hh = cam.half_h();
    let slab_h = (22.0 * cam.zoom).max(10.0);

    // 1. Draw the 3D floating island bedrock edge along front edges (x == GRID-1 and y == GRID-1)
    for i in 0..GRID {
        // Front-right edge (x = GRID-1, y = i)
        let (cx, cy) = cam.grid_to_screen((GRID - 1) as f32, i as f32);
        fill_right_skirt(cache, cx, cy, hw, hh, slab_h, th.earth_right);
        // Front-left edge (x = i, y = GRID-1)
        let (cx2, cy2) = cam.grid_to_screen(i as f32, (GRID - 1) as f32);
        fill_left_skirt(cache, cx2, cy2, hw, hh, slab_h, th.earth_left);
    }

    // 2. Painter's algorithm: back-to-front by (x + y)
    for sum in 0..(2 * GRID - 1) {
        let x_start = sum.saturating_sub(GRID - 1);
        let x_end = sum.min(GRID - 1);
        for x in x_start..=x_end {
            let y = sum - x;
            let tile = city.tiles[idx(x, y)];
            let (cx, cy) = cam.grid_to_screen(x as f32, y as f32);
            // Quick viewport cull
            if cx + hw * 2.0 < 0.0 || cx - hw * 2.0 > W as f32 || cy + hh * 2.0 < VIEW_TOP as f32 || cy - 160.0 * cam.zoom > VIEW_BOT as f32 {
                continue;
            }

            // Base ground diamond
            let mut ground = match tile.terrain {
                Terrain::Water => {
                    if (x + y) % 2 == 0 { th.water_a } else { th.water_b }
                }
                Terrain::Sand => th.sand,
                Terrain::Grass | Terrain::Forest => {
                    if (x + y) % 2 == 0 { th.grass_a } else { th.grass_b }
                }
            };

            // Apply data overlay tinting on ground
            if overlay != Overlay::Normal {
                ground = overlay_ground_color(&tile, overlay, ground);
            }

            let y_off = if tile.terrain == Terrain::Water { 3.0 * cam.zoom } else { 0.0 };
            fill_diamond(cache, cx, cy + y_off, hw + 0.6, hh + 0.5, ground);

            // Subtle tile grid outline for clarity
            if tile.terrain != Terrain::Water {
                let edge_col = mix(ground, rgb(0, 0, 0), 0.14);
                stroke_diamond(cache, cx, cy, hw, hh, edge_col);
            }

            // Draw building or forest
            if tile.bldg == Building::None {
                if tile.terrain == Terrain::Forest {
                    draw_forest(cache, cx, cy, cam.zoom, tile.variant, night);
                }
            } else {
                draw_building(cache, city, x, y, &tile, cx, cy, hw, hh, cam.zoom, overlay, &th);
            }
        }
    }

    cache.reset_clip();
}

/// Draw dynamic elements every frame on top of the copied `map_cache`.
pub fn render_dynamic_layer(
    frame: &mut Canvas,
    city: &City,
    cam: &Camera,
    selected: Option<(usize, usize)>,
    night: bool,
    fonts: &Fonts,
) {
    frame.set_clip(Rect::new(0, VIEW_TOP, W as i32, VIEW_BOT));
    let hw = cam.half_w();
    let hh = cam.half_h();
    let t = city.sim_time;

    // 1. Subtle animated water shimmer highlights
    let shimmer_col = if night { rgb(66, 132, 198) } else { rgb(146, 214, 252) };
    for y in 0..GRID {
        for x in 0..GRID {
            if city.tiles[idx(x, y)].terrain == Terrain::Water && city.tiles[idx(x, y)].bldg == Building::None {
                let phase = (t * 2.1 + (x as f32 * 0.9) + (y as f32 * 1.3)).sin();
                if phase > 0.35 {
                    let (cx, cy) = cam.grid_to_screen(x as f32, y as f32);
                    if cx > 0.0 && cx < W as f32 && cy > VIEW_TOP as f32 && cy < VIEW_BOT as f32 {
                        let w = (hw * 0.42 * phase) as i32;
                        let sy = (cy + 3.0 * cam.zoom) as i32;
                        hline(frame, cx as i32 - w, cx as i32 + w, sy, shimmer_col);
                    }
                }
            }
        }
    }

    // 2. Animated cars cruising along connected roads!
    const CAR_COLORS: [Color; 6] = [
        rgb(255, 86, 102),
        rgb(96, 214, 255),
        rgb(255, 214, 82),
        rgb(236, 236, 248),
        rgb(188, 114, 255),
        rgb(96, 240, 152),
    ];
    for car in &city.cars {
        let gx = car.x as f32 + (car.nx as f32 - car.x as f32) * car.t;
        let gy = car.y as f32 + (car.ny as f32 - car.y as f32) * car.t;
        let (sx, sy) = cam.grid_to_screen(gx, gy);
        if sx < -20.0 || sx > W as f32 + 20.0 || sy < VIEW_TOP as f32 || sy > VIEW_BOT as f32 {
            continue;
        }
        let col = CAR_COLORS[(car.color_idx as usize) % CAR_COLORS.len()];
        let r = (3.4 * cam.zoom).max(2.2);
        frame.circle(sx, sy - 2.0 * cam.zoom, r, col);
        if night {
            // Tiny bright headlight glow
            frame.circle(sx, sy - 2.0 * cam.zoom, r * 0.45, rgb(255, 250, 210));
        }
    }

    // 3. Particles (smoke, flames, sparkles, dust)
    for p in &city.particles {
        let (sx, sy) = cam.grid_to_screen(p.gx - 0.5, p.gy - 0.5);
        let py = sy - p.z * cam.zoom;
        if sx < -20.0 || sx > W as f32 + 20.0 || py < VIEW_TOP as f32 || py > VIEW_BOT as f32 {
            continue;
        }
        let frac = (p.life / p.max_life).clamp(0.0, 1.0);
        match p.kind {
            ParticleKind::Smoke => {
                let r = (3.0 + (1.0 - frac) * 6.5) * cam.zoom;
                let col = if night { rgb(98, 92, 120) } else { rgb(188, 192, 204) };
                frame.circle(sx, py, r, col);
            }
            ParticleKind::Flame => {
                let r = (3.5 + frac * 5.0) * cam.zoom;
                let col = if frac > 0.55 { rgb(255, 224, 72) } else { rgb(255, 86, 46) };
                frame.circle(sx, py, r, col);
            }
            ParticleKind::Sparkle => {
                let r = (2.2 + frac * 3.5) * cam.zoom;
                frame.circle(sx, py, r, rgb(210, 146, 255));
            }
            ParticleKind::Dust => {
                let r = (2.5 + (1.0 - frac) * 4.0) * cam.zoom;
                frame.circle(sx, py, r, rgb(182, 166, 144));
            }
        }
    }

    // 4. Blinking utility alerts (No Power ⚡ / No Water 💧 / Fire 🔥)
    let blink_on = ((t * 2.6) as u32) % 2 == 0;
    if blink_on {
        let badge_f = fonts.bold((15.0 * cam.zoom).clamp(12.0, 20.0));
        for y in 0..GRID {
            for x in 0..GRID {
                let tile = city.tiles[idx(x, y)];
                if !tile.bldg.is_zone() && tile.on_fire == 0 {
                    continue;
                }
                let (sx, sy) = cam.grid_to_screen(x as f32, y as f32);
                let top_y = sy - (18.0 + tile.level as f32 * 12.0) * cam.zoom;
                if sx < 10.0 || sx > W as f32 - 10.0 || top_y < VIEW_TOP as f32 + 12.0 || top_y > VIEW_BOT as f32 - 12.0 {
                    continue;
                }
                if tile.on_fire > 0 {
                    frame.circle(sx, top_y, 11.0 * cam.zoom, rgb(235, 52, 42));
                    badge_f.centered(frame, "!", (sx - 12.0) as i32, (sx + 12.0) as i32, (top_y + 5.0 * cam.zoom) as i32, rgb(255, 240, 120));
                } else if !tile.powered {
                    frame.circle(sx, top_y, 10.0 * cam.zoom, rgb(245, 178, 32));
                    badge_f.centered(frame, "P", (sx - 12.0) as i32, (sx + 12.0) as i32, (top_y + 5.0 * cam.zoom) as i32, rgb(24, 16, 10));
                } else if !tile.watered && tile.level >= 1 {
                    frame.circle(sx, top_y, 10.0 * cam.zoom, rgb(42, 178, 245));
                    badge_f.centered(frame, "W", (sx - 12.0) as i32, (sx + 12.0) as i32, (top_y + 5.0 * cam.zoom) as i32, rgb(12, 22, 34));
                }
            }
        }
    }

    // 5. Selection cursor diamond
    if let Some((sx_g, sy_g)) = selected {
        if sx_g < GRID && sy_g < GRID {
            let (cx, cy) = cam.grid_to_screen(sx_g as f32, sy_g as f32);
            let pulse = 0.5 + 0.5 * (t * 6.0).sin();
            let col = mix(rgb(186, 112, 255), rgb(255, 255, 255), pulse * 0.5);
            stroke_diamond(frame, cx, cy, hw, hh, col);
            stroke_diamond(frame, cx, cy, hw - 1.5, hh - 0.8, col);
        }
    }

    // 6. Floating text popups (-$30, LV 3!, etc.)
    let pop_f = fonts.bold(22.0);
    for ft in &city.float_texts {
        let (sx, sy) = cam.grid_to_screen(ft.gx - 0.5, ft.gy - 0.5);
        let py = (sy - ft.z * cam.zoom) as i32;
        if py > VIEW_TOP + 20 && py < VIEW_BOT - 10 {
            let col = if ft.positive { rgb(120, 255, 168) } else { rgb(255, 212, 104) };
            pop_f.centered(frame, &ft.text, sx as i32 - 80, sx as i32 + 80, py + 1, rgb(12, 8, 24));
            pop_f.centered(frame, &ft.text, sx as i32 - 80, sx as i32 + 80, py, col);
        }
    }

    frame.reset_clip();
}

fn overlay_ground_color(tile: &Tile, overlay: Overlay, base: Color) -> Color {
    match overlay {
        Overlay::Normal => base,
        Overlay::Power => {
            if tile.powered {
                mix(base, rgb(64, 242, 128), 0.65)
            } else if tile.bldg != Building::None && tile.bldg != Building::Road {
                mix(base, rgb(255, 68, 76), 0.72)
            } else {
                mix(base, rgb(24, 24, 38), 0.45)
            }
        }
        Overlay::Water => {
            if tile.terrain == Terrain::Water {
                rgb(46, 178, 255)
            } else if tile.watered {
                mix(base, rgb(56, 218, 255), 0.65)
            } else if tile.bldg.is_zone() {
                mix(base, rgb(245, 146, 48), 0.7)
            } else {
                mix(base, rgb(24, 28, 40), 0.45)
            }
        }
        Overlay::LandValue => {
            let t = (tile.land_value as f32 / 100.0).clamp(0.0, 1.0);
            let heat = if t < 0.5 {
                mix(rgb(180, 62, 62), rgb(240, 210, 72), t * 2.0)
            } else {
                mix(rgb(240, 210, 72), rgb(118, 255, 148), (t - 0.5) * 2.0)
            };
            mix(base, heat, 0.72)
        }
        Overlay::Services => {
            if tile.pollution > 20 {
                mix(base, rgb(186, 98, 42), 0.72)
            } else if tile.fire_cov > 0 || tile.police_cov > 0 || tile.school_cov > 0 {
                mix(base, rgb(146, 108, 255), 0.62)
            } else {
                mix(base, rgb(28, 26, 44), 0.4)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_building(
    c: &mut Canvas,
    city: &City,
    x: usize,
    y: usize,
    tile: &Tile,
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    z: f32,
    overlay: Overlay,
    th: &Theme,
) {
    let night = th.night;
    let dim_ov = overlay != Overlay::Normal;

    match tile.bldg {
        Building::None => {}
        Building::Road => {
            draw_road(c, city, x, y, tile, cx, cy, hw, hh, z, th);
        }
        Building::Res => {
            draw_res(c, tile, cx, cy, hw, hh, z, night, dim_ov);
        }
        Building::Com => {
            draw_com(c, tile, cx, cy, hw, hh, z, night, dim_ov);
        }
        Building::Ind => {
            draw_ind(c, tile, cx, cy, hw, hh, z, night, dim_ov);
        }
        Building::Park => {
            draw_park(c, cx, cy, hw, hh, z, night);
        }
        Building::CoalPower => {
            draw_coal(c, cx, cy, hw, hh, z, night);
        }
        Building::SolarPower => {
            draw_solar(c, cx, cy, hw, hh, z, night);
        }
        Building::WaterTower => {
            draw_water_tower(c, cx, cy, hw, hh, z, night);
        }
        Building::FireStation => {
            draw_fire_station(c, cx, cy, hw, hh, z, night);
        }
        Building::Police => {
            draw_police(c, cx, cy, hw, hh, z, night);
        }
        Building::School => {
            draw_school(c, cx, cy, hw, hh, z, night);
        }
        Building::Spire => {
            draw_spire(c, cx, cy, hw, hh, z, night);
        }
    }
}

fn draw_forest(c: &mut Canvas, cx: f32, cy: f32, z: f32, variant: u8, night: bool) {
    let offsets: &[(f32, f32, f32)] = match variant {
        0 => &[(-7.0, -2.0, 1.0), (6.0, 1.0, 0.9), (0.0, 4.0, 0.85)],
        1 => &[(-5.0, 2.0, 0.95), (5.0, -3.0, 1.05)],
        2 => &[(-8.0, 0.0, 0.85), (0.0, -4.0, 1.1), (7.0, 2.0, 0.9)],
        _ => &[(-4.0, -3.0, 1.0), (5.0, 2.0, 0.95)],
    };
    let trunk = if night { rgb(46, 32, 24) } else { rgb(98, 66, 44) };
    let leaf_dark = if night { rgb(18, 56, 44) } else { rgb(36, 114, 58) };
    let leaf_hi = if night { rgb(30, 82, 62) } else { rgb(68, 162, 82) };

    for &(ox, oy, sc) in offsets {
        let tx = cx + ox * z;
        let ty = cy + oy * z;
        let r = 6.2 * z * sc;
        let h = 8.0 * z * sc;
        c.fill(
            Rect::new((tx - 1.5 * z) as i32, (ty - h * 0.5) as i32, (tx + 1.5 * z) as i32 + 1, ty as i32 + 1),
            trunk,
        );
        c.circle(tx, ty - h * 0.85, r, leaf_dark);
        c.circle(tx - r * 0.25, ty - h * 1.05, r * 0.68, leaf_hi);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_road(
    c: &mut Canvas,
    city: &City,
    x: usize,
    y: usize,
    tile: &Tile,
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    z: f32,
    th: &Theme,
) {
    let mask = city.road_mask(x, y);
    let is_bridge = tile.terrain == Terrain::Water;
    let ry = if is_bridge { cy - 1.0 * z } else { cy };

    if is_bridge {
        // Bridge piers rising from water
        c.fill(
            Rect::new((cx - 4.0 * z) as i32, ry as i32, (cx + 4.0 * z) as i32, (cy + 8.0 * z) as i32),
            th.bridge_pier,
        );
    }

    // Center asphalt diamond
    let r_hw = hw * 0.52;
    let r_hh = hh * 0.52;
    fill_diamond(c, cx, ry, r_hw, r_hh, th.road);

    // Connect to N, E, S, W road neighbors
    // N = (x, y-1) -> top-right edge (+hw*0.5, -hh*0.5)
    // E = (x+1, y) -> bottom-right edge (+hw*0.5, +hh*0.5)
    // S = (x, y+1) -> bottom-left edge (-hw*0.5, +hh*0.5)
    // W = (x-1, y) -> top-left edge (-hw*0.5, -hh*0.5)
    let dirs: [(u8, f32, f32); 4] = [
        (1, 0.5, -0.5),
        (2, 0.5, 0.5),
        (4, -0.5, 0.5),
        (8, -0.5, -0.5),
    ];
    for &(bit, dx, dy) in &dirs {
        if mask & bit != 0 {
            fill_diamond(c, cx + dx * hw, ry + dy * hh, r_hw, r_hh, th.road);
            // Center lane dash
            c.line(
                cx,
                ry,
                cx + dx * hw * 0.9,
                ry + dy * hh * 0.9,
                (1.6 * z).max(1.0),
                th.road_line,
            );
        }
    }
    if mask == 0 {
        c.circle(cx, ry, 2.2 * z, th.road_line);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_res(c: &mut Canvas, tile: &Tile, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool, dim: bool) {
    let zone_col = if night { rgb(36, 118, 72) } else { rgb(72, 198, 108) };
    if tile.level == 0 {
        fill_diamond(c, cx, cy, hw * 0.82, hh * 0.82, mix(zone_col, rgb(255, 255, 255), 0.12));
        stroke_diamond(c, cx, cy, hw * 0.82, hh * 0.82, rgb(120, 255, 156));
        return;
    }

    let bh = match tile.level {
        1 => 14.0 * z,
        2 => 26.0 * z,
        3 => 44.0 * z,
        _ => 68.0 * z,
    };
    let bw = hw * if tile.level <= 2 { 0.62 } else { 0.72 };
    let bhh = hh * if tile.level <= 2 { 0.62 } else { 0.72 };

    let (top, left, right, win) = if night {
        match tile.level {
            1 => (rgb(112, 68, 78), rgb(72, 68, 86), rgb(52, 48, 66), rgb(255, 224, 124)),
            2 => (rgb(84, 96, 118), rgb(64, 74, 96), rgb(44, 52, 72), rgb(255, 214, 118)),
            3 => (rgb(96, 136, 128), rgb(56, 86, 88), rgb(38, 62, 66), rgb(255, 232, 148)),
            _ => (rgb(118, 224, 178), rgb(48, 94, 98), rgb(32, 66, 74), rgb(172, 255, 222)),
        }
    } else {
        match tile.level {
            1 => (rgb(198, 112, 92), rgb(232, 224, 206), rgb(196, 186, 168), rgb(96, 142, 174)),
            2 => (rgb(156, 168, 184), rgb(214, 218, 224), rgb(174, 180, 192), rgb(104, 162, 198)),
            3 => (rgb(138, 196, 172), rgb(186, 218, 206), rgb(142, 178, 168), rgb(82, 152, 186)),
            _ => (rgb(132, 236, 194), rgb(172, 226, 216), rgb(122, 182, 176), rgb(218, 248, 255)),
        }
    };

    let (top, left, right) = if dim {
        (mix(top, rgb(40, 40, 52), 0.45), mix(left, rgb(40, 40, 52), 0.45), mix(right, rgb(40, 40, 52), 0.45))
    } else {
        (top, left, right)
    };

    // Concrete pad
    fill_diamond(c, cx, cy, hw * 0.84, hh * 0.84, if night { rgb(44, 48, 60) } else { rgb(148, 154, 162) });
    fill_iso_box(c, cx, cy, bw, bhh, bh, top, left, right);

    let rows = match tile.level {
        1 => 1,
        2 => 2,
        3 => 4,
        _ => 6,
    };
    let cols = if tile.level == 1 { 2 } else { 3 };
    draw_windows(c, cx, cy, bw, bhh, bh, cols, rows, win, night, tile.variant);

    if tile.level == 4 {
        // Rooftop penthouse & green garden crown
        fill_iso_box(c, cx, cy - bh, bw * 0.56, bhh * 0.56, 10.0 * z, rgb(92, 232, 148), left, right);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_com(c: &mut Canvas, tile: &Tile, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool, dim: bool) {
    let zone_col = if night { rgb(40, 88, 168) } else { rgb(72, 148, 242) };
    if tile.level == 0 {
        fill_diamond(c, cx, cy, hw * 0.82, hh * 0.82, mix(zone_col, rgb(255, 255, 255), 0.12));
        stroke_diamond(c, cx, cy, hw * 0.82, hh * 0.82, rgb(122, 198, 255));
        return;
    }

    let bh = match tile.level {
        1 => 18.0 * z,
        2 => 34.0 * z,
        3 => 56.0 * z,
        _ => 86.0 * z,
    };
    let bw = hw * 0.72;
    let bhh = hh * 0.72;

    let (top, left, right, win) = if night {
        match tile.level {
            1 => (rgb(62, 108, 168), rgb(44, 66, 108), rgb(30, 46, 78), rgb(120, 236, 255)),
            2 => (rgb(74, 126, 196), rgb(48, 78, 128), rgb(32, 54, 94), rgb(138, 244, 255)),
            3 => (rgb(112, 142, 232), rgb(56, 78, 148), rgb(38, 52, 108), rgb(168, 236, 255)),
            _ => (rgb(186, 114, 255), rgb(72, 64, 142), rgb(46, 40, 102), rgb(118, 246, 255)),
        }
    } else {
        match tile.level {
            1 => (rgb(108, 168, 228), rgb(146, 194, 236), rgb(104, 152, 204), rgb(224, 246, 255)),
            2 => (rgb(98, 162, 236), rgb(124, 184, 242), rgb(86, 140, 208), rgb(218, 244, 255)),
            3 => (rgb(122, 164, 246), rgb(136, 178, 244), rgb(92, 132, 206), rgb(228, 248, 255)),
            _ => (rgb(184, 132, 255), rgb(142, 158, 246), rgb(98, 106, 204), rgb(216, 248, 255)),
        }
    };

    let (top, left, right) = if dim {
        (mix(top, rgb(40, 40, 52), 0.45), mix(left, rgb(40, 40, 52), 0.45), mix(right, rgb(40, 40, 52), 0.45))
    } else {
        (top, left, right)
    };

    fill_diamond(c, cx, cy, hw * 0.86, hh * 0.86, if night { rgb(42, 46, 62) } else { rgb(142, 148, 160) });
    fill_iso_box(c, cx, cy, bw, bhh, bh, top, left, right);

    let rows = match tile.level {
        1 => 2,
        2 => 3,
        3 => 5,
        _ => 7,
    };
    draw_windows(c, cx, cy, bw, bhh, bh, 3, rows, win, night, tile.variant);

    if tile.level == 4 {
        // Stepped skyscraper crown + neon antenna spire
        fill_iso_box(c, cx, cy - bh, bw * 0.52, bhh * 0.52, 16.0 * z, rgb(212, 148, 255), left, right);
        c.line(cx, cy - bh - 16.0 * z, cx, cy - bh - 34.0 * z, (2.2 * z).max(1.5), rgb(128, 248, 255));
        c.circle(cx, cy - bh - 35.0 * z, 3.0 * z, rgb(255, 92, 212));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ind(c: &mut Canvas, tile: &Tile, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool, dim: bool) {
    let zone_col = if night { rgb(146, 106, 36) } else { rgb(228, 178, 66) };
    if tile.level == 0 {
        fill_diamond(c, cx, cy, hw * 0.82, hh * 0.82, mix(zone_col, rgb(255, 255, 255), 0.1));
        stroke_diamond(c, cx, cy, hw * 0.82, hh * 0.82, rgb(255, 214, 96));
        return;
    }

    let bh = match tile.level {
        1 => 14.0 * z,
        2 => 22.0 * z,
        3 => 30.0 * z,
        _ => 38.0 * z,
    };
    let bw = hw * 0.76;
    let bhh = hh * 0.76;

    let (top, left, right, win) = if night {
        (rgb(138, 104, 52), rgb(96, 76, 52), rgb(68, 52, 38), rgb(255, 192, 72))
    } else {
        (rgb(218, 174, 88), rgb(186, 152, 102), rgb(148, 118, 78), rgb(82, 74, 68))
    };
    let (top, left, right) = if dim {
        (mix(top, rgb(40, 40, 52), 0.45), mix(left, rgb(40, 40, 52), 0.45), mix(right, rgb(40, 40, 52), 0.45))
    } else {
        (top, left, right)
    };

    fill_diamond(c, cx, cy, hw * 0.88, hh * 0.88, if night { rgb(48, 44, 48) } else { rgb(132, 128, 122) });
    fill_iso_box(c, cx, cy, bw, bhh, bh, top, left, right);
    draw_windows(c, cx, cy, bw, bhh, bh, 3, (tile.level as usize).min(3), win, night, tile.variant);

    // Smokestack on Lv 2+
    if tile.level >= 2 {
        let sx = cx + bw * 0.25;
        let sy = cy - bh;
        c.fill(
            Rect::new((sx - 3.0 * z) as i32, (sy - 14.0 * z) as i32, (sx + 3.0 * z) as i32 + 1, sy as i32 + 1),
            if night { rgb(78, 72, 86) } else { rgb(118, 112, 116) },
        );
    }
}

fn draw_park(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let lawn = if night { rgb(34, 92, 68) } else { rgb(98, 206, 112) };
    let pond = if night { rgb(44, 154, 212) } else { rgb(78, 198, 248) };
    fill_diamond(c, cx, cy, hw * 0.86, hh * 0.86, lawn);
    fill_diamond(c, cx, cy, hw * 0.36, hh * 0.36, pond);
    c.circle(cx, cy - 1.5 * z, 2.5 * z, rgb(214, 246, 255));
    // Two cute park trees
    let leaf = if night { rgb(44, 126, 86) } else { rgb(56, 168, 78) };
    c.circle(cx - hw * 0.42, cy - 5.0 * z, 5.2 * z, leaf);
    c.circle(cx + hw * 0.42, cy - 5.0 * z, 5.2 * z, leaf);
}

fn draw_coal(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let (top, left, right) = if night {
        (rgb(96, 86, 102), rgb(66, 62, 74), rgb(46, 44, 56))
    } else {
        (rgb(138, 134, 144), rgb(114, 110, 120), rgb(84, 80, 92))
    };
    fill_diamond(c, cx, cy, hw * 0.88, hh * 0.88, rgb(64, 62, 72));
    fill_iso_box(c, cx, cy, hw * 0.72, hh * 0.72, 22.0 * z, top, left, right);
    // Tall striped smokestack
    let sx = cx - hw * 0.15;
    let sy = cy - 22.0 * z;
    c.fill(
        Rect::new((sx - 4.0 * z) as i32, (sy - 24.0 * z) as i32, (sx + 4.0 * z) as i32 + 1, sy as i32 + 1),
        rgb(156, 72, 62),
    );
    c.fill(
        Rect::new((sx - 4.0 * z) as i32, (sy - 18.0 * z) as i32, (sx + 4.0 * z) as i32 + 1, (sy - 12.0 * z) as i32),
        rgb(232, 228, 220),
    );
    // Amber generator glow
    c.circle(cx + hw * 0.22, cy - 12.0 * z, 3.2 * z, rgb(255, 196, 56));
}

fn draw_solar(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let base = if night { rgb(38, 48, 64) } else { rgb(176, 184, 194) };
    let panel = if night { rgb(34, 86, 164) } else { rgb(36, 118, 218) };
    let gleam = rgb(112, 232, 255);
    fill_diamond(c, cx, cy, hw * 0.86, hh * 0.86, base);
    // Two gleaming solar arrays
    fill_iso_box(c, cx - hw * 0.22, cy - hh * 0.15, hw * 0.32, hh * 0.32, 7.0 * z, panel, rgb(76, 86, 102), rgb(54, 62, 78));
    fill_iso_box(c, cx + hw * 0.22, cy + hh * 0.15, hw * 0.32, hh * 0.32, 7.0 * z, panel, rgb(76, 86, 102), rgb(54, 62, 78));
    c.line(cx - hw * 0.36, cy - hh * 0.15 - 7.0 * z, cx - hw * 0.08, cy - hh * 0.15 - 7.0 * z, (1.5 * z).max(1.0), gleam);
    c.line(cx + hw * 0.08, cy + hh * 0.15 - 7.0 * z, cx + hw * 0.36, cy + hh * 0.15 - 7.0 * z, (1.5 * z).max(1.0), gleam);
}

fn draw_water_tower(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let leg = if night { rgb(92, 102, 122) } else { rgb(124, 134, 148) };
    let tank = if night { rgb(48, 166, 224) } else { rgb(72, 196, 248) };
    let tank_hi = rgb(164, 234, 255);
    fill_diamond(c, cx, cy, hw * 0.72, hh * 0.72, if night { rgb(46, 54, 68) } else { rgb(164, 172, 180) });
    // Legs
    c.line(cx - 6.0 * z, cy, cx - 4.0 * z, cy - 22.0 * z, (2.0 * z).max(1.2), leg);
    c.line(cx + 6.0 * z, cy, cx + 4.0 * z, cy - 22.0 * z, (2.0 * z).max(1.2), leg);
    c.line(cx, cy + 3.0 * z, cx, cy - 22.0 * z, (2.0 * z).max(1.2), leg);
    // Elevated round tank
    c.circle(cx, cy - 27.0 * z, 11.0 * z, tank);
    c.circle(cx - 3.0 * z, cy - 30.0 * z, 4.2 * z, tank_hi);
}

fn draw_fire_station(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let (top, left, right) = if night {
        (rgb(198, 56, 56), rgb(146, 48, 52), rgb(104, 34, 38))
    } else {
        (rgb(236, 72, 66), rgb(212, 68, 62), rgb(168, 48, 44))
    };
    fill_diamond(c, cx, cy, hw * 0.86, hh * 0.86, if night { rgb(46, 44, 56) } else { rgb(156, 158, 166) });
    fill_iso_box(c, cx, cy, hw * 0.72, hh * 0.72, 24.0 * z, top, left, right);
    // White civic stripe & beacon
    draw_windows(c, cx, cy, hw * 0.72, hh * 0.72, 24.0 * z, 2, 1, rgb(246, 242, 232), night, 0);
    c.circle(cx, cy - 26.0 * z, 3.8 * z, rgb(255, 224, 92));
}

fn draw_police(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let (top, left, right) = if night {
        (rgb(64, 112, 212), rgb(52, 74, 138), rgb(36, 52, 102))
    } else {
        (rgb(78, 134, 238), rgb(96, 138, 212), rgb(64, 98, 174))
    };
    fill_diamond(c, cx, cy, hw * 0.86, hh * 0.86, if night { rgb(44, 48, 62) } else { rgb(154, 158, 168) });
    fill_iso_box(c, cx, cy, hw * 0.72, hh * 0.72, 26.0 * z, top, left, right);
    draw_windows(c, cx, cy, hw * 0.72, hh * 0.72, 26.0 * z, 3, 2, rgb(186, 234, 255), night, 1);
    c.circle(cx, cy - 28.0 * z, 3.8 * z, rgb(88, 222, 255));
}

fn draw_school(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    let (top, left, right) = if night {
        (rgb(168, 128, 72), rgb(128, 98, 68), rgb(96, 72, 52))
    } else {
        (rgb(232, 186, 104), rgb(224, 198, 152), rgb(186, 158, 114))
    };
    fill_diamond(c, cx, cy, hw * 0.88, hh * 0.88, if night { rgb(42, 68, 54) } else { rgb(104, 184, 106) });
    fill_iso_box(c, cx, cy, hw * 0.74, hh * 0.74, 24.0 * z, top, left, right);
    draw_windows(c, cx, cy, hw * 0.74, hh * 0.74, 24.0 * z, 3, 2, rgb(255, 242, 196), night, 0);
    // Clock tower turret
    fill_iso_box(c, cx, cy - 24.0 * z, hw * 0.24, hh * 0.24, 14.0 * z, rgb(255, 214, 104), left, right);
}

fn draw_spire(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, z: f32, night: bool) {
    // Iconic Violet Spire Landmark!
    let base_col = if night { rgb(56, 36, 98) } else { rgb(118, 86, 178) };
    let mid_left = if night { rgb(98, 54, 176) } else { rgb(146, 96, 228) };
    let mid_right = if night { rgb(66, 34, 128) } else { rgb(106, 62, 188) };
    let top_glow = rgb(208, 134, 255);

    fill_diamond(c, cx, cy, hw * 0.92, hh * 0.92, base_col);
    fill_iso_box(c, cx, cy, hw * 0.76, hh * 0.76, 30.0 * z, top_glow, mid_left, mid_right);
    fill_iso_box(c, cx, cy - 30.0 * z, hw * 0.52, hh * 0.52, 34.0 * z, rgb(228, 168, 255), mid_left, mid_right);
    fill_iso_box(c, cx, cy - 64.0 * z, hw * 0.30, hh * 0.30, 32.0 * z, rgb(128, 244, 255), rgb(168, 102, 255), rgb(124, 68, 212));
    // Glowing neon needle
    c.line(cx, cy - 96.0 * z, cx, cy - 122.0 * z, (2.6 * z).max(1.5), rgb(144, 248, 255));
    c.circle(cx, cy - 124.0 * z, 4.5 * z, rgb(255, 118, 226));
    c.circle(cx, cy - 124.0 * z, 2.2 * z, rgb(255, 255, 255));
}

// ---------------- Fast Scanline Isometric Primitives ----------------

#[inline]
fn put_px(c: &mut Canvas, x: i32, y: i32, col: Color) {
    let clip = c.clip();
    if x >= clip.x0 && x < clip.x1 && y >= clip.y0 && y < clip.y1 {
        c.px[y as usize * c.w + x as usize] = col;
    }
}

#[inline]
fn hline(c: &mut Canvas, x0: i32, x1: i32, y: i32, col: Color) {
    let clip = c.clip();
    if y < clip.y0 || y >= clip.y1 {
        return;
    }
    let a = x0.max(clip.x0);
    let b = (x1 + 1).min(clip.x1);
    if a < b {
        let row = y as usize * c.w;
        c.px[row + a as usize..row + b as usize].fill(col);
    }
}

pub fn fill_diamond(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, col: Color) {
    if hw <= 0.5 || hh <= 0.5 {
        return;
    }
    let clip = c.clip();
    let y0 = ((cy - hh).ceil() as i32).max(clip.y0);
    let y1 = ((cy + hh).floor() as i32).min(clip.y1 - 1);
    let w = c.w;
    for y in y0..=y1 {
        let dy = (y as f32 - cy).abs();
        let frac = (1.0 - dy / hh).max(0.0);
        let span = hw * frac;
        let x0 = ((cx - span).ceil() as i32).max(clip.x0);
        let x1 = ((cx + span).floor() as i32 + 1).min(clip.x1);
        if x0 < x1 {
            let row = y as usize * w;
            c.px[row + x0 as usize..row + x1 as usize].fill(col);
        }
    }
}

pub fn stroke_diamond(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, col: Color) {
    let pts = [
        (cx, cy - hh),
        (cx + hw, cy),
        (cx, cy + hh),
        (cx - hw, cy),
    ];
    for i in 0..4 {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % 4];
        fast_line(c, x0 as i32, y0 as i32, x1 as i32, y1 as i32, col);
    }
}

fn fast_line(c: &mut Canvas, mut x0: i32, mut y0: i32, x1: i32, y1: i32, col: Color) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_px(c, x0, y0, col);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// Fast 3D isometric extruded box: base diamond at (cx, cy), rising upward by `height`.
pub fn fill_iso_box(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    height: f32,
    top_col: Color,
    left_col: Color,
    right_col: Color,
) {
    let clip = c.clip();
    let w = c.w;
    let slope = hh / hw.max(0.5);

    // Left face: x in [cx - hw, cx]
    let lx0 = ((cx - hw).ceil() as i32).max(clip.x0);
    let lx1 = (cx.floor() as i32).min(clip.x1 - 1);
    for x in lx0..=lx1 {
        let t = (x as f32 - (cx - hw)) * slope;
        let yb = (cy + t).round() as i32;
        let yt = (cy + t - height).round() as i32;
        let y0 = yt.max(clip.y0);
        let y1 = yb.min(clip.y1 - 1);
        for y in y0..=y1 {
            c.px[y as usize * w + x as usize] = left_col;
        }
    }

    // Right face: x in [cx, cx + hw]
    let rx0 = (cx.ceil() as i32).max(clip.x0);
    let rx1 = ((cx + hw).floor() as i32).min(clip.x1 - 1);
    for x in rx0..=rx1 {
        let t = ((cx + hw) - x as f32) * slope;
        let yb = (cy + t).round() as i32;
        let yt = (cy + t - height).round() as i32;
        let y0 = yt.max(clip.y0);
        let y1 = yb.min(clip.y1 - 1);
        for y in y0..=y1 {
            c.px[y as usize * w + x as usize] = right_col;
        }
    }

    // Top roof diamond
    fill_diamond(c, cx, cy - height, hw, hh, top_col);
}

fn fill_left_skirt(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, depth: f32, col: Color) {
    let clip = c.clip();
    let w = c.w;
    let slope = hh / hw.max(0.5);
    let lx0 = ((cx - hw).ceil() as i32).max(clip.x0);
    let lx1 = (cx.floor() as i32).min(clip.x1 - 1);
    for x in lx0..=lx1 {
        let t = (x as f32 - (cx - hw)) * slope;
        let yt = (cy + t).round() as i32;
        let yb = (cy + t + depth).round() as i32;
        let y0 = yt.max(clip.y0);
        let y1 = yb.min(clip.y1 - 1);
        for y in y0..=y1 {
            c.px[y as usize * w + x as usize] = col;
        }
    }
}

fn fill_right_skirt(c: &mut Canvas, cx: f32, cy: f32, hw: f32, hh: f32, depth: f32, col: Color) {
    let clip = c.clip();
    let w = c.w;
    let slope = hh / hw.max(0.5);
    let rx0 = (cx.ceil() as i32).max(clip.x0);
    let rx1 = ((cx + hw).floor() as i32).min(clip.x1 - 1);
    for x in rx0..=rx1 {
        let t = ((cx + hw) - x as f32) * slope;
        let yt = (cy + t).round() as i32;
        let yb = (cy + t + depth).round() as i32;
        let y0 = yt.max(clip.y0);
        let y1 = yb.min(clip.y1 - 1);
        for y in y0..=y1 {
            c.px[y as usize * w + x as usize] = col;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_windows(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    height: f32,
    cols: usize,
    rows: usize,
    win_col: Color,
    night: bool,
    seed: u8,
) {
    if rows == 0 || cols == 0 || hw < 8.0 || height < 8.0 {
        return;
    }
    let ww = (hw / (cols as f32 * 2.2)).clamp(1.5, 4.5) as i32;
    let wh = (height / (rows as f32 * 2.1)).clamp(1.5, 5.0) as i32;

    for r in 0..rows {
        let vf = (r as f32 + 0.5) / rows as f32;
        for col_i in 0..cols {
            let uf = (col_i as f32 + 0.5) / cols as f32;
            // At night, leave ~25% of windows dark for realistic lived-in skyline!
            let hash = (r * 7 + col_i * 13 + seed as usize * 5) & 7;
            if night && hash == 0 {
                continue;
            }
            // Left facade window
            let lx = (cx - hw + uf * hw) as i32;
            let ly = (cy + uf * hh - vf * height) as i32;
            c.fill(Rect::new(lx - ww / 2, ly - wh / 2, lx + ww / 2 + 1, ly + wh / 2 + 1), win_col);

            // Right facade window (slightly dimmer)
            let r_col = if night { mix(win_col, rgb(0, 0, 0), 0.18) } else { mix(win_col, rgb(0, 0, 0), 0.25) };
            let rx = (cx + uf * hw) as i32;
            let ry = (cy + (1.0 - uf) * hh - vf * height) as i32;
            if !(night && hash == 3) {
                c.fill(Rect::new(rx - ww / 2, ry - wh / 2, rx + ww / 2 + 1, ry + wh / 2 + 1), r_col);
            }
        }
    }
}
