// ---------------------------------------------------------------------------
// ui.rs — the panels layered over the game, and the one place that decides
// which of them has the keyboard and mouse.
//
//   G  the gem and gear library      R  inventory
//   T  the passive tree              P  the character sheet
//   ESC  the menu (or close whatever is open)
//
// Everything except the character sheet is modal: while it is up the world is
// frozen. The character sheet is a strip down the right-hand edge you can leave
// running while you fight.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::entities::xp_for;
use crate::game::Input;
use crate::gearmenu::{self, GearMenu};
use crate::inventory;
use crate::minimap::{self, MapView};
use crate::skills::*;
use crate::sprites::Sheets;
use crate::state::{Game, GameState};
use crate::stats::{evade_chance, mitigate, skill_dps};
use crate::tree_ui::{self, TreeView};
use crate::util::*;

#[derive(Default)]
pub struct Ui {
    pub gear: GearMenu,
    pub tree: TreeView,
    pub map: MapView,
    pub inv_open: bool,
    pub stats_open: bool,
    pub esc_open: bool,
    pub esc_hover: i32,
    /// `--ui NAME` only opens its panel once
    pub opened_once: bool,
    /// where the drag on the passive tree started, and how far it has gone
    drag: Option<(f32, f32, f32, f32)>,
    dragged: f32,
}

impl Ui {
    /// true while something is up that should stop the world
    pub fn modal(&self) -> bool {
        self.gear.open || self.inv_open || self.tree.open || self.esc_open || self.map.open
    }

    pub fn close_all(&mut self) {
        self.gear.open = false;
        self.inv_open = false;
        self.tree.open = false;
        self.esc_open = false;
        self.map.open = false;
    }
}

// ---------------------------------------------------------------------------
// input
// ---------------------------------------------------------------------------

/// Handle the panel keys. Returns true if the key press was swallowed by a
/// panel, so the game does not also act on it.
pub fn keys(ui: &mut Ui, game: &mut Game, input: &mut Input) {
    let playable = game.state == GameState::Play || game.state == GameState::Atlas;

    if input.esc {
        if ui.modal() {
            ui.close_all();
        } else if playable {
            ui.esc_open = true;
            ui.esc_hover = -1;
        }
        input.clear_held();
        return;
    }
    if input.p {
        ui.stats_open = !ui.stats_open;
    }
    if input.g && playable {
        let was = ui.gear.open;
        ui.close_all();
        ui.gear.open = !was;
        if ui.gear.open {
            ui.gear.layout();
        }
        input.clear_held();
    }
    if input.r_key && playable {
        let was = ui.inv_open;
        ui.close_all();
        ui.inv_open = !was;
        input.clear_held();
    }
    if input.m && minimap::available(game) {
        let was = ui.map.open;
        ui.close_all();
        if !was {
            ui.map.open_on(&game.world, game.player.x, game.player.y);
        }
        input.clear_held();
    }
    if input.t && playable {
        let was = ui.tree.open;
        ui.close_all();
        ui.tree.open = !was;
        if ui.tree.open {
            ui.tree.recentre(&game.player.allocated);
        }
        input.clear_held();
    }
}

/// Dragging the passive tree and the area map, both with the left button held.
///
/// The tree has to tell a drag from a click, because the same button allocates
/// a node. It does that by waiting for the release: if the cursor never moved
/// far, the press was a click on whatever is under it.
pub fn update(ui: &mut Ui, game: &mut Game, input: &Input, _dt: f32) {
    if ui.map.open {
        ui.map
            .update(input.mb[0], input.mx, input.my, &game.world);
        return;
    }
    if !ui.tree.open {
        ui.drag = None;
        return;
    }
    match (input.mb[0], ui.drag) {
        (true, None) => {
            ui.drag = Some((input.mx, input.my, ui.tree.cam.0, ui.tree.cam.1));
            ui.dragged = 0.0;
        }
        (true, Some((sx, sy, cx, cy))) => {
            let moved = dist(input.mx, input.my, sx, sy);
            ui.dragged = ui.dragged.max(moved);
            if ui.dragged > 3.0 {
                ui.tree.cam.0 = clamp(cx - (input.mx - sx) / ui.tree.zoom, -520.0, 520.0);
                ui.tree.cam.1 = clamp(cy - (input.my - sy) / ui.tree.zoom, -520.0, 520.0);
            }
        }
        (false, Some((sx, sy, _, _))) => {
            // let go without having dragged: that was a click
            if ui.dragged <= 3.0 {
                tree_ui::click(&mut ui.tree, game, sx, sy);
            }
            ui.drag = None;
            ui.dragged = 0.0;
        }
        (false, None) => {}
    }
}

/// A click while a panel is up. Returns true if the panel consumed it.
pub fn click(
    ui: &mut Ui,
    game: &mut Game,
    sheets: &mut Sheets,
    mx: f32,
    my: f32,
    right: bool,
) -> bool {
    if ui.esc_open {
        if !right {
            esc_click(ui, game, mx, my);
        }
        return true;
    }
    if ui.inv_open {
        inventory::click(game, mx, my, right);
        sheets.ensure_player_sheet(&game.player.eq);
        return true;
    }
    if ui.tree.open || ui.map.open {
        // both drag with the left button held, so they are driven from
        // `update` on release rather than from a press — and main.rs never
        // routes a click here at all, which is what keeps the button alive
        return true;
    }
    if ui.gear.open {
        if !right {
            gearmenu::click(&mut ui.gear, game, mx, my);
        }
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// drawing
// ---------------------------------------------------------------------------

pub fn draw(c: &mut Canvas, ui: &mut Ui, game: &Game, sheets: &Sheets, input: &Input) {
    let (mx, my) = (input.mx, input.my);
    if ui.stats_open && !ui.modal() {
        draw_stats_panel(c, game);
    }
    if ui.gear.open {
        gearmenu::draw(c, &mut ui.gear, game, sheets, mx, my);
    } else if ui.inv_open {
        inventory::draw(c, game, sheets, mx, my);
    } else if ui.tree.open {
        tree_ui::draw(c, &mut ui.tree, game, mx, my);
    } else if ui.map.open {
        minimap::draw_full(c, &ui.map, game);
    }
    if ui.esc_open {
        draw_esc(c, ui, game, mx, my);
    }
}

// --- the escape menu ---------------------------------------------------------

const BTN_W: f32 = 168.0;
const BTN_H: f32 = 18.0;

fn esc_buttons(game: &Game) -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<(&'static str, &'static str)> = vec![("RESUME", "BACK TO IT")];
    if game.state == GameState::Play {
        v.push((
            "ABANDON MAP",
            "RETURN TO THE ATLAS - THIS MAP STAYS UNCLEARED",
        ));
    }
    v.push(("EXIT GAME", "CLOSE ASHEN EXILE"));
    v
}

fn esc_rect(i: usize, n: usize) -> (f32, f32) {
    let total = n as f32 * (BTN_H + 6.0);
    let y0 = VIEW_HF / 2.0 - total / 2.0 + 10.0;
    (VIEW_WF / 2.0 - BTN_W / 2.0, y0 + i as f32 * (BTN_H + 6.0))
}

fn esc_click(ui: &mut Ui, game: &mut Game, mx: f32, my: f32) {
    let btns = esc_buttons(game);
    for i in 0..btns.len() {
        let (bx, by) = esc_rect(i, btns.len());
        if mx < bx || mx >= bx + BTN_W || my < by || my >= by + BTN_H {
            continue;
        }
        match btns[i].0 {
            "RESUME" => ui.esc_open = false,
            "ABANDON MAP" => {
                ui.esc_open = false;
                crate::game::leave_level(game, false);
            }
            "EXIT GAME" => game.quit = true,
            _ => {}
        }
        return;
    }
}

fn draw_esc(c: &mut Canvas, ui: &mut Ui, game: &Game, mx: f32, my: f32) {
    c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(5, 4, 9, 0.82));
    let btns = esc_buttons(game);
    let total = btns.len() as f32 * (BTN_H + 6.0);
    let (px, py) = esc_rect(0, btns.len());
    let bw = BTN_W + 24.0;
    let bx = px - 12.0;
    let by = py - 34.0;
    c.fill_rect(bx, by, bw, total + 56.0, rgba(10, 8, 18, 0.96));
    c.stroke_rect(bx + 0.5, by + 0.5, bw - 1.0, total + 55.0, 1.0, hex("#3a3446"));
    c.text_s(
        "PAUSED",
        VIEW_WF / 2.0,
        by + 8.0,
        hex("#ffd24a"),
        2.0,
        Align::Center,
    );

    ui.esc_hover = -1;
    for (i, (label, _)) in btns.iter().enumerate() {
        let (rx, ry) = esc_rect(i, btns.len());
        let hot = mx >= rx && mx < rx + BTN_W && my >= ry && my < ry + BTN_H;
        if hot {
            ui.esc_hover = i as i32;
        }
        c.fill_rect(
            rx,
            ry,
            BTN_W,
            BTN_H,
            if hot {
                rgba(200, 160, 90, 0.22)
            } else {
                rgba(20, 16, 30, 0.9)
            },
        );
        c.stroke_rect(
            rx + 0.5,
            ry + 0.5,
            BTN_W - 1.0,
            BTN_H - 1.0,
            1.0,
            if hot { hex("#c8a05a") } else { hex("#3a3446") },
        );
        c.text_s(
            label,
            VIEW_WF / 2.0,
            ry + 6.0,
            if hot { hex("#f0e8d8") } else { hex("#c8b98a") },
            1.0,
            Align::Center,
        );
    }
    if ui.esc_hover >= 0 {
        c.text_s(
            btns[ui.esc_hover as usize].1,
            VIEW_WF / 2.0,
            by + total + 40.0,
            hex("#6a6478"),
            1.0,
            Align::Center,
        );
    }
}

// --- the character sheet ------------------------------------------------------

const SP_W: f32 = 112.0;
/// nothing is drawn past this, so a long sheet is cut off rather than spilling
const SP_BOTTOM: f32 = VIEW_HF - 6.0;

/// where the character sheet starts, so nothing behind it can be clicked
pub fn stats_panel_left() -> f32 {
    VIEW_WF - SP_W
}

fn row(c: &mut Canvas, y: &mut f32, label: &str, val: &str, col: Rgba) {
    if *y > SP_BOTTOM {
        return;
    }
    let x = VIEW_WF - SP_W + 4.0;
    c.text_s(label, x, *y, hex("#6a6478"), 1.0, Align::Left);
    c.text_s(val, VIEW_WF - 4.0, *y, col, 1.0, Align::Right);
    *y += 7.0;
}

fn head(c: &mut Canvas, y: &mut f32, label: &str) {
    if *y > SP_BOTTOM {
        return;
    }
    let x = VIEW_WF - SP_W + 4.0;
    *y += 2.0;
    c.text_s(label, x, *y, hex("#c8a05a"), 1.0, Align::Left);
    c.fill_rect(x, *y + 6.5, SP_W - 8.0, 1.0, hex("#2a2438"));
    *y += 9.0;
}

/// A damage multiplier is only worth a line when it is not 1.0.
fn row_if(c: &mut Canvas, y: &mut f32, label: &str, mult: f32, col: Rgba) {
    if (mult - 1.0).abs() < 0.005 {
        return;
    }
    row(c, y, label, &pct(mult), col);
}

fn n1(v: f32) -> String {
    let s = format!("{:.1}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn pct(mult: f32) -> String {
    format!("{}%", ((mult - 1.0) * 100.0).round() as i32)
}

/// The character sheet: a strip down the right-hand edge, small enough to keep
/// up while you play.
pub fn draw_stats_panel(c: &mut Canvas, game: &Game) {
    let p = &game.player;
    let s = &p.stats;
    let x0 = VIEW_WF - SP_W;
    c.fill_rect(x0, 0.0, SP_W, VIEW_HF, rgba(8, 6, 14, 0.88));
    c.fill_rect(x0, 0.0, 1.0, VIEW_HF, hex("#3a3446"));

    let mut y = 4.0;
    c.text_s("CHARACTER", x0 + 4.0, y, hex("#ffd24a"), 1.0, Align::Left);
    c.text_s(
        &format!("LV {}", p.level),
        VIEW_WF - 4.0,
        y,
        hex("#ffd24a"),
        1.0,
        Align::Right,
    );
    y += 9.0;

    // the gem the character sheet reports on: the best DPS you have socketed
    let mut best = (GemId::Strike, 1u32, 0.0f32, 0.0f32);
    for slot in p.slots.iter().flatten() {
        let (hit, dps) = skill_dps(p, slot.id, slot.lvl);
        if dps > best.3 {
            best = (slot.id, slot.lvl, hit, dps);
        }
    }

    head(c, &mut y, "OFFENCE");
    row(
        c,
        &mut y,
        "DPS",
        &format!("{}", best.3.round() as i32),
        hex("#e8d8a0"),
    );
    row(
        c,
        &mut y,
        "AVG HIT",
        &format!("{}", best.2.round() as i32),
        hex("#e8d8a0"),
    );
    if gem(best.0).hits > 1 {
        row(
            c,
            &mut y,
            "HITS PER USE",
            &format!("{}", gem(best.0).hits),
            hex("#8a806c"),
        );
    }
    c.text_s(gem(best.0).name, x0 + 4.0, y, gem(best.0).color, 1.0, Align::Left);
    y += 9.0;
    row(c, &mut y, "CRIT", &format!("{}%", n1(s.crit)), hex("#c8b98a"));
    row(
        c,
        &mut y,
        "CRIT DMG",
        &format!("{}%", s.crit_mult.round() as i32),
        hex("#c8b98a"),
    );
    row(c, &mut y, "ATK SPEED", &pct(s.atk_speed), hex("#c8b98a"));
    row(c, &mut y, "CAST SPEED", &pct(s.cast_speed), hex("#c8b98a"));

    head(c, &mut y, "DAMAGE");
    row(c, &mut y, "ATTACK", &pct(s.attack), hex("#e0a06a"));
    row(c, &mut y, "SPELL", &pct(s.spell), hex("#6aa8ff"));
    row_if(c, &mut y, "FIRE", s.fire, hex("#ff8a3c"));
    row_if(c, &mut y, "COLD", s.cold, hex("#6ad8ff"));
    row_if(c, &mut y, "LIGHTNING", s.light, hex("#ffe66a"));
    row_if(c, &mut y, "AREA", s.area, hex("#e0a06a"));
    row_if(c, &mut y, "PROJECTILE", s.proj, hex("#6ada78"));
    row_if(c, &mut y, "SLAM", s.slam, hex("#e0784a"));

    head(c, &mut y, "DEFENCE");
    row(
        c,
        &mut y,
        "LIFE",
        &format!("{} / {}", p.hp.ceil() as i32, p.hp_max as i32),
        hex("#e04a3a"),
    );
    row(
        c,
        &mut y,
        "LIFE REGEN",
        &format!("{}/S", n1(s.life_regen)),
        hex("#e04a3a"),
    );
    if p.es_max > 0.0 {
        row(
            c,
            &mut y,
            "ENERGY SH",
            &format!("{} / {}", p.es.ceil() as i32, p.es_max as i32),
            hex("#6aa8ff"),
        );
    }
    // what the armour is actually worth against a hit the size of one you take
    let sample = 30.0f32;
    let red = 100.0 * (1.0 - mitigate(s, sample) / sample);
    row(
        c,
        &mut y,
        "ARMOUR",
        &format!("{}", s.armour.round() as i32),
        hex("#c8c0a8"),
    );
    row(
        c,
        &mut y,
        " REDUCTION",
        &format!("{}%", red.round() as i32),
        hex("#5a5468"),
    );
    row(
        c,
        &mut y,
        "EVASION",
        &format!("{}", s.evasion.round() as i32),
        hex("#6ada78"),
    );
    row(
        c,
        &mut y,
        " EVADE",
        &format!("{}%", (evade_chance(s, p.level) * 100.0).round() as i32),
        hex("#5a5468"),
    );
    row(
        c,
        &mut y,
        "RESISTANCE",
        &format!("{}%", s.resist.round() as i32),
        hex("#c8b98a"),
    );

    head(c, &mut y, "RESOURCE");
    row(
        c,
        &mut y,
        "MANA",
        &format!("{} / {}", p.mana.ceil() as i32, p.mana_max as i32),
        hex("#4a7ae0"),
    );
    row(
        c,
        &mut y,
        "MANA REGEN",
        &format!("{}/S", n1(s.mana_regen)),
        hex("#4a7ae0"),
    );
    if s.reserved > 0.0 {
        row(
            c,
            &mut y,
            "RESERVED",
            &format!("{}%", (s.reserved * 100.0).round() as i32),
            hex("#6a6478"),
        );
    }
    row(c, &mut y, "MOVE SPEED", &pct(s.move_speed), hex("#a0e8c8"));

    {
        head(c, &mut y, "PROGRESS");
        row(
            c,
            &mut y,
            "XP",
            &format!(
                "{}%",
                (100.0 * clamp01(p.xp / xp_for(p.level))).round() as i32
            ),
            hex("#c8a05a"),
        );
        row(
            c,
            &mut y,
            "POINTS",
            &format!("{}", p.points),
            if p.points > 0 {
                hex("#ffd24a")
            } else {
                hex("#5a5468")
            },
        );
        row(
            c,
            &mut y,
            "MAPS DONE",
            &format!("{} / {}", game.atlas.done(), game.atlas.nodes.len()),
            hex("#c8b98a"),
        );
    }
}
