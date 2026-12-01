//! Portrait 720x1600 Touch UI for Violet City.
//!
//! Includes Top HUD bar, RCI Demand Meter, floating map controls (Lens, Day/Night,
//! Zoom +/-, Center), Advisor Ticker, Toast Banner, Tile Inspector, Bottom Build Dock
//! with miniature isometric tool icons, and the Budget / City Hall Modal.

use violet::{rgb, Canvas, Color, Fonts, Rect, H, W};

use crate::render::{fill_diamond, fill_iso_box};
use crate::sim::{idx, Building, City, MapPreset, Overlay, Tool, GRID};

// Shared Neon-Violet Glass UI Palette
pub const UI_BG: Color = rgb(18, 13, 34);
pub const UI_PANEL: Color = rgb(30, 22, 54);
pub const UI_CARD: Color = rgb(40, 30, 70);
pub const UI_CARD_SEL: Color = rgb(66, 44, 118);
pub const UI_BORDER: Color = rgb(86, 62, 138);
pub const VIOLET: Color = rgb(176, 98, 255);
pub const CYAN: Color = rgb(72, 228, 255);
pub const GREEN: Color = rgb(92, 236, 138);
pub const AMBER: Color = rgb(255, 206, 76);
pub const CRIMSON: Color = rgb(248, 76, 86);
pub const WHITE: Color = rgb(246, 244, 255);
pub const MUTED: Color = rgb(164, 152, 196);

// Fixed Layout Rects (below the 72 px notch header)
pub const HOME_BTN: Rect = Rect::new(16, 82, 152, 144);
pub const STATS_BTN: Rect = Rect::new(164, 76, 566, 154);
pub const SPEED_BTN: Rect = Rect::new(578, 82, 704, 144);

pub const RCI_BOX: Rect = Rect::new(16, 224, 104, 326);
pub const LENS_BTN: Rect = Rect::new(16, 338, 104, 404);

pub const NIGHT_BTN: Rect = Rect::new(624, 224, 704, 290);
pub const ZOOM_IN_BTN: Rect = Rect::new(624, 302, 704, 366);
pub const ZOOM_OUT_BTN: Rect = Rect::new(624, 376, 704, 440);
pub const CENTER_BTN: Rect = Rect::new(624, 450, 704, 514);

pub const DOCK_RECT: Rect = Rect::new(0, 1326, W as i32, H as i32);
pub const INSPECT_CARD: Rect = Rect::new(18, 1168, 702, 1314);
pub const INSPECT_ACT_BTN: Rect = Rect::new(516, 1236, 686, 1296);
pub const INSPECT_CLOSE_BTN: Rect = Rect::new(636, 1178, 690, 1226);

// Budget Modal Rects
pub const MODAL_RECT: Rect = Rect::new(34, 178, 686, 1280);
pub const TAX_MINUS_BTN: Rect = Rect::new(360, 686, 444, 748);
pub const TAX_PLUS_BTN: Rect = Rect::new(560, 686, 644, 748);
pub const BOND_TAKE_BTN: Rect = Rect::new(68, 792, 348, 862);
pub const BOND_PAY_BTN: Rect = Rect::new(372, 792, 652, 862);
pub const NEW_RIVER_BTN: Rect = Rect::new(68, 962, 252, 1042);
pub const NEW_ISLES_BTN: Rect = Rect::new(268, 962, 452, 1042);
pub const NEW_BAY_BTN: Rect = Rect::new(468, 962, 652, 1042);
pub const MODAL_CLOSE_BTN: Rect = Rect::new(160, 1172, 560, 1248);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Pan = 0,
    Zones = 1,
    Roads = 2,
    Power = 3,
    Civic = 4,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Pan,
        Category::Zones,
        Category::Roads,
        Category::Power,
        Category::Civic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Pan => "Pan",
            Category::Zones => "Zones",
            Category::Roads => "Roads",
            Category::Power => "Utils",
            Category::Civic => "Civic",
        }
    }

    pub fn tools(self) -> &'static [Tool] {
        match self {
            Category::Pan => &[],
            Category::Zones => &[Tool::Res, Tool::Com, Tool::Ind],
            Category::Roads => &[Tool::Road, Tool::Park, Tool::Bulldoze],
            Category::Power => &[Tool::CoalPower, Tool::SolarPower, Tool::WaterTower],
            Category::Civic => &[Tool::FireStation, Tool::Police, Tool::School, Tool::Spire],
        }
    }
}

pub fn tab_rect(index: usize) -> Rect {
    let pad = 12;
    let gap = 8;
    let w = (W as i32 - pad * 2 - gap * 4) / 5;
    let x0 = pad + index as i32 * (w + gap);
    Rect::new(x0, 1338, x0 + w, 1396)
}

pub fn tool_card_rect(index: usize, count: usize) -> Rect {
    let pad = 16;
    let gap = 12;
    let c = count.max(1) as i32;
    let w = (W as i32 - pad * 2 - gap * (c - 1)) / c;
    let x0 = pad + index as i32 * (w + gap);
    Rect::new(x0, 1412, x0 + w, 1582)
}

pub fn draw_hud(
    c: &mut Canvas,
    city: &City,
    fonts: &Fonts,
    category: Category,
    tool: Tool,
    overlay: Overlay,
    night: bool,
    selected: Option<(usize, usize)>,
    budget_open: bool,
) {
    // 1. Top Header Bar (below 72 px notch bar)
    c.fill(Rect::new(0, 72, W as i32, 170), UI_BG);
    c.fill(Rect::new(0, 168, W as i32, 170), UI_BORDER);

    // ‹ Home button
    c.round_rect(HOME_BTN, 18.0, UI_PANEL);
    fonts.medium(22.0).centered(c, "‹ Home", HOME_BTN.x0, HOME_BTN.x1, 121, WHITE);

    // Center Stats Pill (tappable for Budget/City Hall)
    c.round_rect(STATS_BTN, 20.0, UI_PANEL);
    let money_s = format!("${}", city.money);
    let net_s = if city.budget.net >= 0 {
        format!("+${}/m", city.budget.net)
    } else {
        format!("-${}/m", -city.budget.net)
    };
    let net_col = if city.budget.net >= 0 { GREEN } else { CRIMSON };
    fonts.bold(28.0).draw(c, &money_s, STATS_BTN.x0 + 18, 108, AMBER);
    fonts.medium(18.0).draw(c, &net_s, STATS_BTN.x0 + 18, 138, net_col);

    let pop_s = format!("Pop {}", city.total_pop);
    fonts.bold(24.0).draw(c, &pop_s, STATS_BTN.x0 + 166, 108, WHITE);
    let date_s = format!("{} {} · {}%", city.month_name(), city.year, city.happiness);
    let happy_col = if city.happiness >= 65 {
        GREEN
    } else if city.happiness >= 40 {
        AMBER
    } else {
        CRIMSON
    };
    fonts.medium(18.0).draw(c, &date_s, STATS_BTN.x0 + 166, 138, happy_col);

    // Speed button
    let spd_bg = match city.speed {
        0 => rgb(88, 36, 56),
        1 => UI_PANEL,
        _ => rgb(64, 42, 124),
    };
    c.round_rect(SPEED_BTN, 18.0, spd_bg);
    let spd_lbl = match city.speed {
        0 => "PAUSED",
        1 => "1x >",
        _ => "3x >>",
    };
    fonts.bold(20.0).centered(c, spd_lbl, SPEED_BTN.x0, SPEED_BTN.x1, 121, WHITE);

    // 2. Advisor Ticker Strip
    c.round_rect_alpha(Rect::new(16, 178, W as i32 - 16, 214), 12.0, UI_BG, 0.84);
    let tick_f = fonts.medium(18.0);
    let fit_tick = tick_f.fit(&city.ticker, W as i32 - 64);
    tick_f.centered(c, &fit_tick, 24, W as i32 - 24, 202, MUTED);

    // 3. Left Floating Widgets: RCI Demand Meter + Overlay Lens
    draw_rci_meter(c, city, fonts);

    let lens_bg = if overlay == Overlay::Normal { UI_PANEL } else { VIOLET };
    c.round_rect_alpha(LENS_BTN, 16.0, lens_bg, 0.9);
    fonts.bold(18.0).centered(c, overlay.label(), LENS_BTN.x0, LENS_BTN.x1, 338, WHITE);

    // 4. Right Floating Map Controls: Night/Day, +, -, Center
    c.round_rect_alpha(NIGHT_BTN, 16.0, if night { rgb(56, 38, 108) } else { UI_PANEL }, 0.9);
    fonts.bold(18.0).centered(c, if night { "Night" } else { "Day" }, NIGHT_BTN.x0, NIGHT_BTN.x1, 224, if night { CYAN } else { AMBER });

    c.round_rect_alpha(ZOOM_IN_BTN, 16.0, UI_PANEL, 0.9);
    fonts.bold(34.0).centered(c, "+", ZOOM_IN_BTN.x0, ZOOM_IN_BTN.x1, 306, WHITE);

    c.round_rect_alpha(ZOOM_OUT_BTN, 16.0, UI_PANEL, 0.9);
    fonts.bold(34.0).centered(c, "-", ZOOM_OUT_BTN.x0, ZOOM_OUT_BTN.x1, 378, WHITE);

    c.round_rect_alpha(CENTER_BTN, 16.0, UI_PANEL, 0.9);
    fonts.bold(18.0).centered(c, "Fit", CENTER_BTN.x0, CENTER_BTN.x1, 449, MUTED);

    // 5. Toast Notification Banner
    if let Some((ref msg, _)) = city.toast {
        let tr = Rect::new(116, 186, 604, 236);
        c.round_rect_alpha(tr, 20.0, rgb(66, 38, 124), 0.94);
        let tf = fonts.bold(20.0);
        let fit = tf.fit(msg, tr.width() - 28);
        tf.centered(c, &fit, tr.x0, tr.x1, 218, WHITE);
    }

    // 6. Tile Inspector Card (when inspecting a selected tile & modal is closed)
    if !budget_open {
        if let Some((sx, sy)) = selected {
            if tool == Tool::Inspect && sx < GRID && sy < GRID {
                draw_inspector(c, city, sx, sy, fonts);
            }
        }
    }

    // 7. Bottom Build Dock
    draw_dock(c, city, fonts, category, tool);

    // 8. Budget / City Hall Modal (on top of everything)
    if budget_open {
        draw_budget_modal(c, city, fonts);
    }
}

fn draw_rci_meter(c: &mut Canvas, city: &City, fonts: &Fonts) {
    c.round_rect_alpha(RCI_BOX, 16.0, UI_BG, 0.88);
    let mid_y = RCI_BOX.y0 + 44;
    c.fill(Rect::new(RCI_BOX.x0 + 10, mid_y, RCI_BOX.x1 - 10, mid_y + 2), UI_BORDER);

    let bars = [
        (city.r_demand, GREEN, "R", 0),
        (city.c_demand, CYAN, "C", 1),
        (city.i_demand, AMBER, "I", 2),
    ];
    let f = fonts.bold(16.0);
    for (val, col, lbl, i) in bars {
        let bx = RCI_BOX.x0 + 14 + i * 24;
        let h = ((val as i32).abs() * 26) / 100;
        if val >= 0 {
            c.fill(Rect::new(bx, mid_y - h, bx + 14, mid_y), col);
        } else {
            c.fill(Rect::new(bx, mid_y + 2, bx + 14, mid_y + 2 + h), col);
        }
        f.centered(c, lbl, bx - 2, bx + 16, RCI_BOX.y1 - 8, col);
    }
}

fn draw_inspector(c: &mut Canvas, city: &City, sx: usize, sy: usize, fonts: &Fonts) {
    let t = city.tiles[idx(sx, sy)];
    c.round_rect_alpha(INSPECT_CARD, 20.0, UI_BG, 0.94);

    let title = if t.bldg == Building::None {
        format!("{:?} ({}, {})", t.terrain, sx, sy)
    } else if t.bldg.is_zone() {
        format!("{} · Lv {}", t.bldg.name(), t.level)
    } else {
        t.bldg.name().to_string()
    };
    fonts.bold(24.0).draw(c, &title, INSPECT_CARD.x0 + 20, INSPECT_CARD.y0 + 36, WHITE);

    // Close X
    c.round_rect(INSPECT_CLOSE_BTN, 12.0, UI_PANEL);
    fonts.bold(22.0).centered(c, "×", INSPECT_CLOSE_BTN.x0, INSPECT_CLOSE_BTN.x1, INSPECT_CLOSE_BTN.y0 + 32, MUTED);

    // Details line 1
    let mut info1 = String::new();
    if t.population() > 0 {
        info1.push_str(&format!("Pop: {}   ", t.population()));
    }
    if t.jobs() > 0 {
        info1.push_str(&format!("Jobs: {}   ", t.jobs()));
    }
    info1.push_str(&format!("Value: {}   Smog: {}", t.land_value, t.pollution));
    fonts.medium(18.0).draw(c, &info1, INSPECT_CARD.x0 + 20, INSPECT_CARD.y0 + 74, MUTED);

    // Status pills (Power, Water, Road, Fire)
    let p_col = if t.powered { GREEN } else { AMBER };
    let w_col = if t.watered { CYAN } else { AMBER };
    let r_col = if t.has_road { WHITE } else { CRIMSON };
    let st = format!(
        "{} · {} · {}",
        if t.powered { "Power OK" } else { "No Power" },
        if t.watered { "Water OK" } else { "No Water" },
        if t.has_road { "Road OK" } else { "No Road" },
    );
    let st_col = if t.powered && t.watered && t.has_road {
        p_col
    } else if !t.powered {
        p_col
    } else if !t.watered {
        w_col
    } else {
        r_col
    };
    fonts.bold(18.0).draw(c, &st, INSPECT_CARD.x0 + 20, INSPECT_CARD.y0 + 112, st_col);

    // Action button: Extinguish if on fire, or Bulldoze if built
    if t.on_fire > 0 {
        c.round_rect(INSPECT_ACT_BTN, 14.0, CRIMSON);
        fonts.bold(18.0).centered(c, "Extinguish $40", INSPECT_ACT_BTN.x0, INSPECT_ACT_BTN.x1, INSPECT_ACT_BTN.y0 + 38, WHITE);
    } else if t.bldg != Building::None {
        c.round_rect(INSPECT_ACT_BTN, 14.0, rgb(126, 38, 52));
        fonts.bold(18.0).centered(c, "Bulldoze $5", INSPECT_ACT_BTN.x0, INSPECT_ACT_BTN.x1, INSPECT_ACT_BTN.y0 + 38, WHITE);
    }
}

fn draw_dock(c: &mut Canvas, city: &City, fonts: &Fonts, category: Category, active_tool: Tool) {
    c.fill(DOCK_RECT, UI_BG);
    c.fill(Rect::new(0, DOCK_RECT.y0, W as i32, DOCK_RECT.y0 + 2), UI_BORDER);

    // Category tabs
    for (i, cat) in Category::ALL.iter().enumerate() {
        let r = tab_rect(i);
        let sel = *cat == category;
        c.round_rect(r, 16.0, if sel { VIOLET } else { UI_PANEL });
        fonts.bold(20.0).centered(c, cat.label(), r.x0, r.x1, r.y0 + 37, if sel { WHITE } else { MUTED });
    }

    if category == Category::Pan {
        // City Vitals Dashboard in Pan mode!
        let card = Rect::new(16, 1412, W as i32 - 16, 1582);
        c.round_rect(card, 20.0, UI_PANEL);

        let rank_s = format!("{}  ·  Jobs: {} / Pop: {}", city.rank_name(), city.total_jobs, city.total_pop);
        fonts.bold(22.0).draw(c, &rank_s, card.x0 + 22, card.y0 + 36, WHITE);

        // Power bar
        draw_meter_bar(
            c,
            fonts,
            Rect::new(card.x0 + 22, card.y0 + 56, card.x0 + 320, card.y0 + 96),
            "Power",
            city.power_used,
            city.power_cap,
            AMBER,
        );
        // Water bar
        draw_meter_bar(
            c,
            fonts,
            Rect::new(card.x0 + 22, card.y0 + 112, card.x0 + 320, card.y0 + 152),
            "Water",
            city.water_used,
            city.water_cap,
            CYAN,
        );

        // Tip + Quick City Hall button
        fonts.medium(18.0).draw(c, "Drag map to pan · Tap tile", card.x0 + 344, card.y0 + 76, MUTED);
        let btn = Rect::new(card.x0 + 344, card.y0 + 94, card.x1 - 22, card.y0 + 154);
        c.round_rect(btn, 16.0, UI_CARD_SEL);
        fonts.bold(22.0).centered(c, "City Hall & Budget", btn.x0, btn.x1, btn.y0 + 38, WHITE);
        return;
    }

    let tools = category.tools();
    for (i, &t) in tools.iter().enumerate() {
        let r = tool_card_rect(i, tools.len());
        let sel = t == active_tool;
        let can_afford = city.money >= t.cost();
        c.round_rect(r, 20.0, if sel { UI_CARD_SEL } else { UI_CARD });
        if sel {
            // Subtle top accent bar
            c.round_rect(Rect::new(r.x0 + 20, r.y0 + 6, r.x1 - 20, r.y0 + 12), 3.0, VIOLET);
        }

        // Mini isometric icon in center-top of card
        let icx = (r.x0 + r.x1) as f32 * 0.5;
        let icy = r.y0 as f32 + 78.0;
        draw_tool_icon(c, t, icx, icy);

        fonts.bold(22.0).centered(c, t.label(), r.x0, r.x1, r.y1 - 44, WHITE);
        let price = format!("${}", t.cost());
        let pcol = if can_afford { AMBER } else { CRIMSON };
        fonts.bold(20.0).centered(c, &price, r.x0, r.x1, r.y1 - 16, pcol);
    }
}

fn draw_meter_bar(c: &mut Canvas, fonts: &Fonts, r: Rect, label: &str, used: i32, cap: i32, col: Color) {
    c.round_rect(r, 10.0, UI_BG);
    let frac = if cap <= 0 {
        if used > 0 { 1.0 } else { 0.0 }
    } else {
        (used as f32 / cap as f32).clamp(0.0, 1.0)
    };
    let bar_col = if used > cap { CRIMSON } else { col };
    let fw = (r.width() as f32 * frac) as i32;
    if fw > 4 {
        c.round_rect(Rect::new(r.x0, r.y0, r.x0 + fw, r.y1), 10.0, bar_col);
    }
    let txt = format!("{}: {}/{}", label, used, cap);
    fonts.bold(18.0).draw(c, &txt, r.x0 + 12, r.y0 + 27, WHITE);
}

fn draw_tool_icon(c: &mut Canvas, tool: Tool, cx: f32, cy: f32) {
    match tool {
        Tool::Res => {
            fill_iso_box(c, cx, cy, 24.0, 12.0, 22.0, rgb(104, 232, 138), rgb(72, 186, 108), rgb(48, 146, 82));
        }
        Tool::Com => {
            fill_iso_box(c, cx, cy, 22.0, 11.0, 34.0, rgb(118, 184, 255), rgb(72, 134, 226), rgb(48, 96, 182));
        }
        Tool::Ind => {
            fill_iso_box(c, cx, cy, 24.0, 12.0, 20.0, rgb(246, 194, 82), rgb(206, 156, 66), rgb(164, 118, 48));
        }
        Tool::Road => {
            fill_diamond(c, cx, cy, 28.0, 14.0, rgb(74, 78, 94));
            c.line(cx - 18.0, cy - 9.0, cx + 18.0, cy + 9.0, 3.0, AMBER);
        }
        Tool::Park => {
            fill_diamond(c, cx, cy, 28.0, 14.0, rgb(86, 198, 104));
            fill_diamond(c, cx, cy, 12.0, 6.0, CYAN);
            c.circle(cx - 14.0, cy - 6.0, 7.0, rgb(52, 156, 72));
        }
        Tool::Bulldoze => {
            c.circle(cx, cy - 10.0, 22.0, rgb(168, 46, 56));
            c.line(cx - 10.0, cy - 20.0, cx + 10.0, cy, 4.0, WHITE);
            c.line(cx + 10.0, cy - 20.0, cx - 10.0, cy, 4.0, WHITE);
        }
        Tool::CoalPower => {
            fill_iso_box(c, cx, cy, 24.0, 12.0, 18.0, rgb(138, 132, 148), rgb(104, 98, 114), rgb(76, 72, 86));
            c.fill(Rect::new(cx as i32 - 4, cy as i32 - 38, cx as i32 + 4, cy as i32 - 16), rgb(186, 76, 62));
        }
        Tool::SolarPower => {
            fill_iso_box(c, cx, cy, 26.0, 13.0, 8.0, rgb(42, 134, 236), rgb(74, 88, 108), rgb(52, 62, 82));
            c.line(cx - 14.0, cy - 8.0, cx + 14.0, cy - 8.0, 2.5, CYAN);
        }
        Tool::WaterTower => {
            c.line(cx - 8.0, cy + 4.0, cx - 5.0, cy - 18.0, 2.5, MUTED);
            c.line(cx + 8.0, cy + 4.0, cx + 5.0, cy - 18.0, 2.5, MUTED);
            c.circle(cx, cy - 22.0, 14.0, CYAN);
        }
        Tool::FireStation => {
            fill_iso_box(c, cx, cy, 22.0, 11.0, 22.0, CRIMSON, rgb(198, 56, 54), rgb(146, 38, 38));
        }
        Tool::Police => {
            fill_iso_box(c, cx, cy, 22.0, 11.0, 22.0, rgb(86, 148, 255), rgb(64, 108, 212), rgb(44, 76, 168));
        }
        Tool::School => {
            fill_iso_box(c, cx, cy, 22.0, 11.0, 20.0, AMBER, rgb(212, 182, 128), rgb(172, 142, 94));
        }
        Tool::Spire => {
            fill_iso_box(c, cx, cy, 20.0, 10.0, 26.0, VIOLET, rgb(134, 72, 218), rgb(96, 46, 174));
            c.line(cx, cy - 26.0, cx, cy - 42.0, 3.0, CYAN);
            c.circle(cx, cy - 42.0, 4.0, rgb(255, 106, 222));
        }
        Tool::Inspect => {}
    }
}

fn draw_budget_modal(c: &mut Canvas, city: &City, fonts: &Fonts) {
    // Dim backdrop
    c.round_rect_alpha(Rect::new(0, 0, W as i32, H as i32), 0.0, rgb(6, 4, 14), 0.72);
    c.round_rect(MODAL_RECT, 28.0, UI_BG);
    c.round_rect(MODAL_RECT.inset(2), 26.0, UI_PANEL);

    let cx0 = MODAL_RECT.x0;
    let cx1 = MODAL_RECT.x1;
    fonts.bold(34.0).centered(c, "CITY HALL & BUDGET", cx0, cx1, MODAL_RECT.y0 + 54, WHITE);

    let sub = format!("{}  ·  Pop {}  ·  Next Rank: {}", city.rank_name(), city.total_pop, city.next_milestone_pop());
    fonts.medium(20.0).centered(c, &sub, cx0, cx1, MODAL_RECT.y0 + 88, VIOLET);

    // Budget Table
    let rows: [(&str, i32, Color); 8] = [
        ("Residential Tax", city.budget.res_tax, GREEN),
        ("Commercial Tax", city.budget.com_tax, CYAN),
        ("Industrial Tax", city.budget.ind_tax, AMBER),
        ("Road Upkeep", -city.budget.road_upkeep, MUTED),
        ("Power & Water Upkeep", -city.budget.util_upkeep, MUTED),
        ("Civic & Parks Upkeep", -city.budget.civic_upkeep, MUTED),
        ("Bond Interest", -city.budget.bond_interest, CRIMSON),
        ("NET MONTHLY CASHFLOW", city.budget.net, if city.budget.net >= 0 { GREEN } else { CRIMSON }),
    ];

    let mut y = MODAL_RECT.y0 + 136;
    for (i, (lbl, val, col)) in rows.iter().enumerate() {
        if i == 7 {
            c.fill(Rect::new(cx0 + 34, y - 24, cx1 - 34, y - 22), UI_BORDER);
            y += 10;
        }
        let f = if i == 7 { fonts.bold(24.0) } else { fonts.medium(22.0) };
        f.draw(c, lbl, cx0 + 40, y, if i == 7 { WHITE } else { MUTED });
        let vs = if *val >= 0 { format!("+${}", val) } else { format!("-${}", -val) };
        let vw = f.width(&vs);
        f.draw(c, &vs, cx1 - 40 - vw, y, *col);
        y += 42;
    }

    // Tax Rate Control
    fonts.bold(24.0).draw(c, "Tax Rate", cx0 + 40, 726, WHITE);
    c.round_rect(TAX_MINUS_BTN, 16.0, UI_CARD);
    fonts.bold(32.0).centered(c, "-", TAX_MINUS_BTN.x0, TAX_MINUS_BTN.x1, 728, WHITE);
    let tax_s = format!("{}%", city.tax_rate);
    fonts.bold(30.0).centered(c, &tax_s, TAX_MINUS_BTN.x1, TAX_PLUS_BTN.x0, 728, AMBER);
    c.round_rect(TAX_PLUS_BTN, 16.0, UI_CARD);
    fonts.bold(32.0).centered(c, "+", TAX_PLUS_BTN.x0, TAX_PLUS_BTN.x1, 728, WHITE);

    // Municipal Bonds
    c.round_rect(BOND_TAKE_BTN, 16.0, if city.bonds < 3 { rgb(56, 44, 112) } else { UI_BG });
    fonts.bold(20.0).centered(c, "Borrow +$2,000", BOND_TAKE_BTN.x0, BOND_TAKE_BTN.x1, 824, WHITE);
    let b_sub = format!("Active: {}/3 ($20/m)", city.bonds);
    fonts.medium(16.0).centered(c, &b_sub, BOND_TAKE_BTN.x0, BOND_TAKE_BTN.x1, 848, MUTED);

    c.round_rect(BOND_PAY_BTN, 16.0, if city.bonds > 0 && city.money >= 2000 { rgb(42, 108, 76) } else { UI_BG });
    fonts.bold(20.0).centered(c, "Repay -$2,000", BOND_PAY_BTN.x0, BOND_PAY_BTN.x1, 834, WHITE);

    // New City Section
    fonts.bold(22.0).centered(c, "START NEW CITY (MAP PRESET)", cx0, cx1, 934, MUTED);
    for (btn, preset) in [
        (NEW_RIVER_BTN, MapPreset::Riverbend),
        (NEW_ISLES_BTN, MapPreset::TwinIsles),
        (NEW_BAY_BTN, MapPreset::Bayfront),
    ] {
        let active = city.preset == preset;
        c.round_rect(btn, 16.0, if active { UI_CARD_SEL } else { UI_CARD });
        fonts.bold(20.0).centered(c, preset.name(), btn.x0, btn.x1, btn.y0 + 48, WHITE);
    }

    // Close Button
    c.round_rect(MODAL_CLOSE_BTN, 22.0, VIOLET);
    fonts.bold(28.0).centered(c, "Resume City", MODAL_CLOSE_BTN.x0, MODAL_CLOSE_BTN.x1, MODAL_CLOSE_BTN.y0 + 48, WHITE);
}
