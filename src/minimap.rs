// ---------------------------------------------------------------------------
// minimap.rs — knowing where you are.
//
// Maps are carved into rooms and corridors now, so a corner of the screen keeps
// a plan of everything the exile has walked past, and `M` throws that plan up
// full size to be dragged around. Nothing is drawn that has not been seen.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::state::{Game, GameState};
use crate::util::*;
use crate::world::{Cell, World};

/// The panel state: whether the big map is up, and where it has been dragged to.
#[derive(Default)]
pub struct MapView {
    pub open: bool,
    pub cam: (f32, f32),
    pub zoom: f32,
    drag: Option<(f32, f32, f32, f32)>,
}

const MINI: f32 = 74.0;

fn wall_col(c: Cell, biome_col: Rgba) -> Option<Rgba> {
    match c {
        Cell::Wall => None,
        Cell::Floor => Some(biome_col),
        Cell::Liquid => Some(hex("#2a6a9a")),
        Cell::Bridge => Some(hex("#7a6040")),
    }
}

/// The little plan in the corner. `x0` is where the panel starts, so it can
/// slide out from under the character sheet.
pub fn draw_mini(c: &mut Canvas, game: &Game, x0: f32) {
    let w = &game.world;
    let scale = (MINI / w.w.max(w.h) as f32).max(0.5);
    let bx = x0 - MINI - 4.0;
    let by = 4.0;
    c.fill_rect(bx, by, MINI, MINI, rgba(6, 5, 12, 0.78));
    c.stroke_rect(bx + 0.5, by + 0.5, MINI - 1.0, MINI - 1.0, 1.0, hex("#3a3446"));

    // the plan has to read at a glance, so it is drawn brighter than the world
    let ground = shade(w.ambient, 1.35);
    for ty in 0..w.h {
        for tx in 0..w.w {
            if !w.seen(tx, ty) {
                continue;
            }
            let Some(col) = wall_col(w.cells[(ty * w.w + tx) as usize], ground) else {
                continue;
            };
            let px = bx + (tx as f32 * scale).floor();
            let py = by + (ty as f32 * scale).floor();
            c.fill_rect(px, py, scale.max(1.0).ceil(), scale.max(1.0).ceil(), col);
        }
    }

    // the way out, once it is open
    if let Some((ex, ey)) = game.level.as_ref().and_then(|l| l.portal) {
        let px = bx + ex * scale;
        let py = by + ey * scale;
        c.alpha = 0.6 + 0.4 * (game.time * 4.0).sin();
        c.fill_rect(px.floor() - 1.0, py.floor() - 1.0, 3.0, 3.0, hex("#c86bff"));
        c.alpha = 1.0;
    }
    // monsters you can currently see
    for m in &game.monsters {
        if m.dying >= 0.0 || !m.aggroed {
            continue;
        }
        if dist(m.x, m.y, game.player.x, game.player.y) > 13.0 {
            continue;
        }
        c.fill_rect(
            (bx + m.x * scale).floor(),
            (by + m.y * scale).floor(),
            1.0,
            1.0,
            if m.rare { hex("#ffd24a") } else { hex("#c22a2a") },
        );
    }
    // you
    let px = (bx + game.player.x * scale).floor();
    let py = (by + game.player.y * scale).floor();
    c.fill_rect(px - 1.0, py - 1.0, 3.0, 3.0, hex("#0a0810"));
    c.fill_rect(px, py, 1.0, 1.0, hex("#f0e8d8"));
    c.fill_rect(px - 1.0, py, 1.0, 1.0, hex("#f0e8d8"));
    c.fill_rect(px + 1.0, py, 1.0, 1.0, hex("#f0e8d8"));
    c.fill_rect(px, py - 1.0, 1.0, 1.0, hex("#f0e8d8"));
    c.fill_rect(px, py + 1.0, 1.0, 1.0, hex("#f0e8d8"));

    c.text_s(
        crate::atlas::biome(w.biome).short,
        bx + 2.0,
        by + MINI - 8.0,
        hex("#8a806c"),
        1.0,
        Align::Left,
    );
    c.text_s("M", bx + MINI - 3.0, by + MINI - 8.0, hex("#5a5468"), 1.0, Align::Right);
}

// ---------------------------------------------------------------------------
// the full map
// ---------------------------------------------------------------------------

impl MapView {
    /// Open it centred on where the exile is standing.
    pub fn open_on(&mut self, w: &World, px: f32, py: f32) {
        self.open = true;
        if self.zoom <= 0.0 {
            self.zoom = 4.0;
        }
        // a small map fits whole; a big one starts under your feet
        let fit = ((VIEW_HF - 40.0) / w.h as f32).min((VIEW_WF - 40.0) / w.w as f32);
        self.zoom = if fit >= 3.0 { fit } else { 4.0 };
        self.cam = (px, py);
    }

    fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.cam.0) * self.zoom + VIEW_WF / 2.0,
            (y - self.cam.1) * self.zoom + VIEW_HF / 2.0,
        )
    }

    /// Dragging with the left button held moves the map under the cursor.
    pub fn update(&mut self, held: bool, mx: f32, my: f32, w: &World) {
        if !self.open {
            self.drag = None;
            return;
        }
        if held {
            match self.drag {
                None => self.drag = Some((mx, my, self.cam.0, self.cam.1)),
                Some((sx, sy, cx, cy)) => {
                    self.cam.0 = clamp(cx - (mx - sx) / self.zoom, 0.0, w.w as f32);
                    self.cam.1 = clamp(cy - (my - sy) / self.zoom, 0.0, w.h as f32);
                }
            }
        } else {
            self.drag = None;
        }
    }
}

pub fn draw_full(c: &mut Canvas, view: &MapView, game: &Game) {
    let w = &game.world;
    c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(6, 5, 12, 0.96));

    let z = view.zoom.max(1.0);
    let ground = shade(w.ambient, 1.5);
    let ground_d = shade(w.ambient, 1.32);
    for ty in 0..w.h {
        for tx in 0..w.w {
            if !w.seen(tx, ty) {
                continue;
            }
            let cell = w.cells[(ty * w.w + tx) as usize];
            let col = match cell {
                Cell::Wall => {
                    // only walls that face something you have walked in
                    let open = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|(dx, dy)| w.cell(tx + dx, ty + dy).walkable());
                    if !open {
                        continue;
                    }
                    shade(w.ambient, 0.55)
                }
                Cell::Floor => {
                    if (tx + ty) % 2 == 0 {
                        ground
                    } else {
                        ground_d
                    }
                }
                Cell::Liquid => hex("#2a6a9a"),
                Cell::Bridge => hex("#7a6040"),
            };
            let (px, py) = view.to_screen(tx as f32, ty as f32);
            if px < -z || px > VIEW_WF || py < -z || py > VIEW_HF {
                continue;
            }
            c.fill_rect(px.floor(), py.floor(), z.ceil(), z.ceil(), col);
        }
    }

    // where you came in
    let (ex, ey) = view.to_screen(w.entrance.0, w.entrance.1);
    c.stroke_rect(ex - 3.0, ey - 3.0, 7.0, 7.0, 1.0, hex("#6a9ada"));

    // the way out
    if let Some((portx, porty)) = game.level.as_ref().and_then(|l| l.portal) {
        let (px, py) = view.to_screen(portx, porty);
        c.alpha = 0.6 + 0.4 * (game.time * 4.0).sin();
        c.fill_rect(px - 2.0, py - 2.0, 5.0, 5.0, hex("#c86bff"));
        c.alpha = 1.0;
        c.text_s(
            "EXIT",
            clamp(px, 20.0, VIEW_WF - 20.0),
            clamp(py - 12.0, 26.0, VIEW_HF - 20.0),
            hex("#c86bff"),
            1.0,
            Align::Center,
        );
    } else if w.seen(w.exit.0 as i32, w.exit.1 as i32) {
        let (px, py) = view.to_screen(w.exit.0, w.exit.1);
        c.stroke_rect(px - 3.0, py - 3.0, 7.0, 7.0, 1.0, hex("#5a5468"));
    }

    // monsters near enough to know about
    for m in &game.monsters {
        if m.dying >= 0.0 || !m.aggroed {
            continue;
        }
        if dist(m.x, m.y, game.player.x, game.player.y) > 16.0 {
            continue;
        }
        let (px, py) = view.to_screen(m.x, m.y);
        c.fill_rect(
            px.floor() - 1.0,
            py.floor() - 1.0,
            2.0,
            2.0,
            if m.rare { hex("#ffd24a") } else { hex("#c22a2a") },
        );
    }

    // you, with a ring so you can find yourself on a big map
    let (px, py) = view.to_screen(game.player.x, game.player.y);
    c.alpha = 0.5 + 0.4 * (game.time * 3.0).sin();
    c.stroke_ellipse(px, py, 9.0, 9.0, 1.0, hex("#f0e8d8"));
    c.alpha = 1.0;
    c.fill_rect(px - 2.0, py - 2.0, 5.0, 5.0, hex("#0a0810"));
    c.fill_rect(px - 1.0, py - 1.0, 3.0, 3.0, hex("#f0e8d8"));

    // chrome
    c.fill_rect(0.0, 0.0, VIEW_WF, 22.0, rgba(5, 4, 9, 0.92));
    c.fill_rect(0.0, 22.0, VIEW_WF, 1.0, hex("#3a3446"));
    let title = game
        .level
        .as_ref()
        .map(|l| l.name.clone())
        .unwrap_or_else(|| crate::atlas::biome(w.biome).name.to_string());
    c.text_s(&title, 8.0, 7.0, hex("#ffd24a"), 2.0, Align::Left);
    let seen = w.explored.iter().filter(|e| **e).count();
    let walkable = w.cells.iter().filter(|c| c.walkable()).count().max(1);
    c.text_s(
        &format!("{}% EXPLORED", (100 * seen / w.cells.len().max(1)).min(100)),
        VIEW_WF - 8.0,
        4.0,
        hex("#8a806c"),
        1.0,
        Align::Right,
    );
    c.text_s(
        &format!("{} TILES OF GROUND", walkable),
        VIEW_WF - 8.0,
        13.0,
        hex("#5a5468"),
        1.0,
        Align::Right,
    );
    c.text_s(
        "DRAG WITH THE LEFT MOUSE BUTTON TO PAN  -  M OR ESC CLOSES",
        VIEW_WF / 2.0,
        VIEW_HF - 9.0,
        hex("#5a5468"),
        1.0,
        Align::Center,
    );
}

/// The map is only worth anything while you are actually in one.
pub fn available(game: &Game) -> bool {
    game.state == GameState::Play
}
