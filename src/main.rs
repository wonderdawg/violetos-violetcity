//! VIOLET CITY — 2.5D Isometric SimCity-style City Builder for VioletOS.
//!
//! Built for the 720x1600 portrait touch screen with fast scanline isometric
//! rendering, cached map layers, RCI demand & zone evolution, BFS power/water
//! networks, traffic cars, fires, milestones, day/night mode, and /data/violetcity
//! persistence.

mod render;
mod save;
mod sim;
mod ui;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use violet::{
    device::{FOCUS_LOST, LIFECYCLE, TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP},
    Canvas, Fonts, Rect, Screen, H, W,
};

use crate::render::{render_dynamic_layer, render_static_map, Camera, VIEW_BOT, VIEW_TOP};
use crate::sim::{idx, Building, City, MapPreset, Overlay, Tool, GRID};
use crate::ui::{
    draw_hud, tab_rect, tool_card_rect, Category, BOND_PAY_BTN, BOND_TAKE_BTN, CENTER_BTN,
    DOCK_RECT, HOME_BTN, INSPECT_ACT_BTN, INSPECT_CARD, INSPECT_CLOSE_BTN, LENS_BTN,
    MODAL_CLOSE_BTN, MODAL_RECT, NEW_BAY_BTN, NEW_ISLES_BTN, NEW_RIVER_BTN, NIGHT_BTN, SPEED_BTN,
    STATS_BTN, TAX_MINUS_BTN, TAX_PLUS_BTN, ZOOM_IN_BTN, ZOOM_OUT_BTN,
};

struct App {
    city: City,
    cam: Camera,
    category: Category,
    tool: Tool,
    overlay: Overlay,
    night: bool,
    selected: Option<(usize, usize)>,
    budget_open: bool,
    // Touch drag state
    dragging: bool,
    panning: bool,
    last_x: i32,
    last_y: i32,
    down_x: i32,
    down_y: i32,
    drag_moved: bool,
    last_painted: Option<(usize, usize)>,
}

impl App {
    fn new() -> Self {
        let (city, night) = save::load_from_disk().unwrap_or_else(|| {
            let seed = Instant::now().elapsed().subsec_nanos() ^ 0x51C1_7726;
            (City::new(MapPreset::Riverbend, seed), true)
        });
        Self {
            city,
            cam: Camera::centered(),
            category: Category::Roads,
            tool: Tool::Road,
            overlay: Overlay::Normal,
            night,
            selected: None,
            budget_open: false,
            dragging: false,
            panning: false,
            last_x: 0,
            last_y: 0,
            down_x: 0,
            down_y: 0,
            drag_moved: false,
            last_painted: None,
        }
    }

    fn on_touch_down(&mut self, x: i32, y: i32) {
        self.dragging = false;
        self.panning = false;
        self.drag_moved = false;
        self.last_x = x;
        self.last_y = y;
        self.down_x = x;
        self.down_y = y;
        self.last_painted = None;

        // 1. Always allow ‹ Home
        if HOME_BTN.inset(-10).contains(x, y) {
            save::save_to_disk(&self.city, self.night);
            violet::home();
            return;
        }

        // 2. Budget / City Hall modal intercepts all taps while open
        if self.budget_open {
            self.handle_modal_tap(x, y);
            return;
        }

        // 3. Top bar buttons
        if STATS_BTN.contains(x, y) {
            self.budget_open = true;
            return;
        }
        if SPEED_BTN.inset(-6).contains(x, y) {
            self.city.speed = (self.city.speed + 1) % 3;
            return;
        }

        // 4. Floating map controls
        if LENS_BTN.inset(-6).contains(x, y) {
            self.overlay = self.overlay.next();
            self.city.dirty_map = true;
            return;
        }
        if NIGHT_BTN.inset(-6).contains(x, y) {
            self.night = !self.night;
            self.city.dirty_map = true;
            return;
        }
        if ZOOM_IN_BTN.inset(-6).contains(x, y) {
            self.cam.zoom_by(1.25);
            self.city.dirty_map = true;
            return;
        }
        if ZOOM_OUT_BTN.inset(-6).contains(x, y) {
            self.cam.zoom_by(0.8);
            self.city.dirty_map = true;
            return;
        }
        if CENTER_BTN.inset(-6).contains(x, y) {
            self.cam = Camera::centered();
            self.city.dirty_map = true;
            return;
        }

        // 5. Tile Inspector card (if visible)
        if self.tool == Tool::Inspect {
            if let Some((sx, sy)) = self.selected {
                if INSPECT_CARD.contains(x, y) {
                    if INSPECT_CLOSE_BTN.inset(-8).contains(x, y) {
                        self.selected = None;
                        return;
                    }
                    if INSPECT_ACT_BTN.inset(-4).contains(x, y) {
                        let t = self.city.tiles[idx(sx, sy)];
                        if t.on_fire > 0 {
                            if let Err(msg) = self.city.extinguish_fire(sx, sy) {
                                self.city.toast = Some((msg.into(), 2.0));
                            }
                        } else if t.bldg != Building::None {
                            if let Err(msg) = self.city.apply_tool(Tool::Bulldoze, sx, sy) {
                                self.city.toast = Some((msg.into(), 2.0));
                            }
                        }
                    }
                    return;
                }
            }
        }

        // 6. Bottom Build Dock
        if DOCK_RECT.contains(x, y) {
            self.handle_dock_tap(x, y);
            return;
        }

        // 7. Map viewport interaction!
        if y >= VIEW_TOP && y < VIEW_BOT {
            self.dragging = true;
            if self.tool == Tool::Inspect {
                self.panning = true;
            } else {
                // Immediately try painting/placing on tap
                self.try_apply_at_screen(x, y, true);
            }
        }
    }

    fn on_touch_move(&mut self, x: i32, y: i32) {
        if !self.dragging || self.budget_open {
            return;
        }
        let dx = x - self.last_x;
        let dy = y - self.last_y;
        if (x - self.down_x).abs() + (y - self.down_y).abs() > 14 {
            self.drag_moved = true;
        }
        self.last_x = x;
        self.last_y = y;

        if self.panning {
            self.cam.x += dx as f32;
            self.cam.y += dy as f32;
            self.cam.clamp();
            self.city.dirty_map = true;
        } else if self.tool.is_paintable() && y >= VIEW_TOP && y < VIEW_BOT {
            self.try_apply_at_screen(x, y, false);
        }
    }

    fn on_touch_up(&mut self, x: i32, y: i32) {
        if self.panning && !self.drag_moved && y >= VIEW_TOP && y < VIEW_BOT {
            let (gx, gy) = self.cam.screen_to_grid(x as f32, y as f32);
            if gx >= 0 && gy >= 0 && (gx as usize) < GRID && (gy as usize) < GRID {
                self.selected = Some((gx as usize, gy as usize));
            } else {
                self.selected = None;
            }
        }
        self.dragging = false;
        self.panning = false;
        self.last_painted = None;
    }

    fn try_apply_at_screen(&mut self, x: i32, y: i32, show_err: bool) {
        let (gx, gy) = self.cam.screen_to_grid(x as f32, y as f32);
        if gx < 0 || gy < 0 || gx as usize >= GRID || gy as usize >= GRID {
            return;
        }
        let pos = (gx as usize, gy as usize);
        if self.last_painted == Some(pos) {
            return;
        }
        self.last_painted = Some(pos);
        self.selected = Some(pos);
        if let Err(msg) = self.city.apply_tool(self.tool, pos.0, pos.1) {
            if show_err && msg != "Already built" {
                self.city.toast = Some((msg.into(), 1.8));
            }
        }
    }

    fn handle_dock_tap(&mut self, x: i32, y: i32) {
        // Check category tabs
        for (i, &cat) in Category::ALL.iter().enumerate() {
            if tab_rect(i).contains(x, y) {
                self.category = cat;
                if cat == Category::Pan {
                    self.tool = Tool::Inspect;
                } else {
                    let tools = cat.tools();
                    if !tools.contains(&self.tool) {
                        self.tool = tools[0];
                    }
                }
                return;
            }
        }

        // Pan mode quick City Hall button
        if self.category == Category::Pan {
            let btn = Rect::new(360, 1500, W as i32 - 34, 1572);
            if btn.contains(x, y) {
                self.budget_open = true;
            }
            return;
        }

        // Check tool cards
        let tools = self.category.tools();
        for (i, &t) in tools.iter().enumerate() {
            if tool_card_rect(i, tools.len()).contains(x, y) {
                self.tool = t;
                return;
            }
        }
    }

    fn handle_modal_tap(&mut self, x: i32, y: i32) {
        if MODAL_CLOSE_BTN.contains(x, y) || !MODAL_RECT.contains(x, y) {
            self.budget_open = false;
            return;
        }
        if TAX_MINUS_BTN.inset(-6).contains(x, y) && self.city.tax_rate > 5 {
            self.city.tax_rate -= 1;
            self.city.recompute_stats();
            return;
        }
        if TAX_PLUS_BTN.inset(-6).contains(x, y) && self.city.tax_rate < 15 {
            self.city.tax_rate += 1;
            self.city.recompute_stats();
            return;
        }
        if BOND_TAKE_BTN.contains(x, y) {
            if let Err(m) = self.city.take_bond() {
                self.city.toast = Some((m.into(), 2.0));
            }
            return;
        }
        if BOND_PAY_BTN.contains(x, y) {
            if let Err(m) = self.city.repay_bond() {
                self.city.toast = Some((m.into(), 2.0));
            }
            return;
        }
        for (btn, preset) in [
            (NEW_RIVER_BTN, MapPreset::Riverbend),
            (NEW_ISLES_BTN, MapPreset::TwinIsles),
            (NEW_BAY_BTN, MapPreset::Bayfront),
        ] {
            if btn.contains(x, y) {
                let next_seed = self.city.seed.wrapping_add(1337).wrapping_mul(2654435761);
                self.city = City::new(preset, next_seed);
                self.cam = Camera::centered();
                self.selected = None;
                self.budget_open = false;
                save::save_to_disk(&self.city, self.night);
                return;
            }
        }
    }
}

fn main() {
    let mut screen = Screen::open().expect("no screen");
    let events = violet::events().expect("no events");
    let fonts = Fonts::load();
    let mut frame = screen.canvas();
    let mut map_cache = Canvas::new(W, H);

    let mut app = App::new();
    let mut focused = true;
    let mut last = Instant::now();

    loop {
        let wait = Duration::from_millis(if focused { 30 } else { 250 });
        loop {
            let ev = if last.elapsed() >= wait {
                events.try_recv().map_err(|_| mpsc::RecvTimeoutError::Timeout)
            } else {
                events.recv_timeout(wait.saturating_sub(last.elapsed()))
            };
            match ev {
                Ok(e) if e.focus_gained() => {
                    focused = true;
                    app.city.dirty_map = true;
                }
                Ok(e) if e.kind == LIFECYCLE && e.value == FOCUS_LOST => {
                    focused = false;
                    app.dragging = false;
                    app.panning = false;
                    save::save_to_disk(&app.city, app.night);
                }
                Ok(e) if e.kind == TOUCH_DOWN => app.on_touch_down(e.x, e.y),
                Ok(e) if e.kind == TOUCH_MOVE => app.on_touch_move(e.x, e.y),
                Ok(e) if e.kind == TOUCH_UP => app.on_touch_up(e.x, e.y),
                Ok(_) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    save::save_to_disk(&app.city, app.night);
                    return;
                }
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;
        if !focused {
            continue;
        }

        app.city.update(dt);
        if app.city.needs_save {
            app.city.needs_save = false;
            save::save_to_disk(&app.city, app.night);
        }

        if app.city.dirty_map {
            render_static_map(&mut map_cache, &app.city, &app.cam, app.overlay, app.night);
            app.city.dirty_map = false;
        }

        frame.px.copy_from_slice(&map_cache.px);
        render_dynamic_layer(&mut frame, &app.city, &app.cam, app.selected, app.night, &fonts);
        draw_hud(
            &mut frame,
            &app.city,
            &fonts,
            app.category,
            app.tool,
            app.overlay,
            app.night,
            app.selected,
            app.budget_open,
        );
        screen.show_all(&frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Terrain;

    #[test]
    fn terrain_presets_have_water_and_land() {
        for preset in [MapPreset::Riverbend, MapPreset::TwinIsles, MapPreset::Bayfront] {
            let city = City::new(preset, 42);
            let water = city.tiles.iter().filter(|t| t.terrain == Terrain::Water).count();
            let land = city.tiles.iter().filter(|t| t.terrain != Terrain::Water).count();
            assert!(water > 10, "{:?} should have water, got {}", preset, water);
            assert!(land > 120, "{:?} should have plenty of buildable land, got {}", preset, land);
        }
    }

    #[test]
    fn power_water_roads_and_zone_evolution() {
        let mut city = City::new(MapPreset::Bayfront, 777);
        city.money = 10_000;

        // Build a nice starter district in the top-left land quadrant (x: 2..8, y: 2..7)
        for x in 2..=7 {
            city.tiles[idx(x, 4)].terrain = Terrain::Grass;
            assert!(city.apply_tool(Tool::Road, x, 4).is_ok());
        }
        // Power + Water + Services connected to road (2x clean Solar = 48 MW, zero smog!)
        for &(x, y, tool) in &[
            (2, 3, Tool::SolarPower),
            (2, 2, Tool::SolarPower),
            (3, 3, Tool::WaterTower),
            (4, 3, Tool::Park),
            (5, 3, Tool::School),
            (6, 3, Tool::Police),
            (7, 3, Tool::FireStation),
            (2, 5, Tool::Res),
            (3, 5, Tool::Res),
            (4, 5, Tool::Res),
            (5, 5, Tool::Com),
            (6, 5, Tool::Com),
            (7, 5, Tool::Ind),
        ] {
            city.tiles[idx(x, y)].terrain = Terrain::Grass;
            assert!(city.apply_tool(tool, x, y).is_ok(), "failed placing {:?} at {},{}", tool, x, y);
        }

        assert!(city.power_cap >= 24);
        assert!(city.water_cap >= 38);
        assert!(city.tiles[idx(2, 5)].powered, "Res should be powered via road");
        assert!(city.tiles[idx(2, 5)].watered, "Res should be watered");
        assert!(city.tiles[idx(2, 5)].has_road, "Res should have road access");

        // Run 24 months of simulation
        for _ in 0..24 {
            city.step_month();
        }

        assert!(city.total_pop > 150, "City should grow > 150 pop, got {}", city.total_pop);
        assert!(city.total_jobs > 80, "City should create jobs, got {}", city.total_jobs);
        assert!(city.tiles[idx(3, 5)].level >= 3, "Well-serviced Res near Park+School+Police should hit Lv3+, got {}", city.tiles[idx(3, 5)].level);
        assert!(city.milestone_idx >= 2, "Should unlock Hamlet + Village milestones");
    }

    #[test]
    fn save_roundtrip_and_size_under_4k() {
        let mut city = City::new(MapPreset::Riverbend, 999);
        city.money = 4321;
        city.tax_rate = 11;
        city.bonds = 1;
        city.tiles[idx(4, 4)].terrain = Terrain::Grass;
        let _ = city.apply_tool(Tool::Spire, 4, 4);

        let bytes = save::encode(&city, true);
        assert!(bytes.len() < 4096, "Save must fit in 4 KiB, got {} bytes", bytes.len());
        let (loaded, night) = save::decode(&bytes).expect("decode failed");
        assert!(night);
        assert_eq!(loaded.money, city.money);
        assert_eq!(loaded.tax_rate, 11);
        assert_eq!(loaded.bonds, 1);
        assert_eq!(loaded.tiles[idx(4, 4)].bldg, Building::Spire);
    }

    #[test]
    fn screen_to_grid_inverse_roundtrip() {
        let cam = Camera::centered();
        for y in 0..GRID {
            for x in 0..GRID {
                let (sx, sy) = cam.grid_to_screen(x as f32, y as f32);
                let (gx, gy) = cam.screen_to_grid(sx, sy);
                assert_eq!((gx, gy), (x as i32, y as i32));
            }
        }
    }

    #[test]
    fn render_visual_preview_screenshots() {
        // Build a rich sample metropolis and render both Night and Day frames
        // to PPM files if VIOLET_PREVIEW_DIR is set (for visual QA!).
        let mut city = City::new(MapPreset::Riverbend, 2026);
        city.money = 25_000;

        // Cross avenues + bridge across river!
        for i in 1..15 {
            let _ = city.apply_tool(Tool::Road, i, 5);
            let _ = city.apply_tool(Tool::Road, 7, i);
            let _ = city.apply_tool(Tool::Road, i, 11);
        }
        let placements = [
            (2, 3, Tool::CoalPower),
            (3, 3, Tool::SolarPower),
            (5, 4, Tool::WaterTower),
            (6, 4, Tool::Park),
            (8, 4, Tool::Spire),
            (9, 4, Tool::Police),
            (10, 4, Tool::School),
            (11, 4, Tool::FireStation),
            (4, 4, Tool::Res),
            (3, 4, Tool::Res),
            (4, 6, Tool::Res),
            (5, 6, Tool::Res),
            (6, 6, Tool::Com),
            (8, 6, Tool::Com),
            (9, 6, Tool::Com),
            (10, 6, Tool::Res),
            (11, 6, Tool::Res),
            (12, 4, Tool::Res),
            (12, 6, Tool::Com),
            (2, 6, Tool::Ind),
            (3, 6, Tool::Ind),
            (4, 10, Tool::Res),
            (5, 10, Tool::Park),
            (6, 10, Tool::Com),
            (8, 10, Tool::Res),
            (9, 10, Tool::Res),
            (10, 10, Tool::Com),
            (11, 10, Tool::Ind),
            (5, 12, Tool::Res),
            (6, 12, Tool::Res),
            (8, 12, Tool::Com),
            (9, 12, Tool::Park),
        ];
        for (x, y, t) in placements {
            if city.tiles[idx(x, y)].terrain != Terrain::Water {
                let _ = city.apply_tool(t, x, y);
            }
        }
        // Evolve city 30 months so skyscrapers appear!
        for _ in 0..30 {
            city.step_month();
        }
        for _ in 0..20 {
            city.update(0.1);
        }

        let fonts = Fonts::load();
        let cam = Camera::centered();
        let mut cache = Canvas::new(W, H);
        let mut frame = Canvas::new(W, H);

        for (night, name) in [(true, "preview_night.ppm"), (false, "preview_day.ppm")] {
            render_static_map(&mut cache, &city, &cam, Overlay::Normal, night);
            frame.px.copy_from_slice(&cache.px);
            render_dynamic_layer(&mut frame, &city, &cam, Some((8, 4)), night, &fonts);
            draw_hud(&mut frame, &city, &fonts, Category::Zones, Tool::Res, Overlay::Normal, night, Some((8, 4)), false);

            if let Ok(dir) = std::env::var("VIOLET_PREVIEW_DIR") {
                let path = format!("{}/{}", dir, name);
                let mut ppm = format!("P6\n{} {}\n255\n", W, H).into_bytes();
                ppm.reserve(W * H * 3);
                for &px in &frame.px[..] {
                    ppm.push(((px >> 16) & 0xff) as u8);
                    ppm.push(((px >> 8) & 0xff) as u8);
                    ppm.push((px & 0xff) as u8);
                }
                std::fs::write(&path, &ppm).expect("write ppm");
            }
        }
    }
}
