// ---------------------------------------------------------------------------
// tree_ui.rs — drawing and driving the passive skill tree (press T; it opens
// on its own every time you level up, because there is a point burning a hole
// in your pocket, and closes itself again the moment the point is spent).
//
// Drag it about with the left mouse button held; a press that does not move
// is a click, and a click on a node touching one you already own takes it.
// Points come one per level and are never refunded.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::entities::recalc_player;
use crate::passives::tree;
use crate::sfx::SfxId;
use crate::state::Game;
use crate::util::*;

pub struct TreeView {
    pub open: bool,
    pub cam: (f32, f32),
    pub zoom: f32,
    pub hover: i32,
}

impl Default for TreeView {
    fn default() -> Self {
        TreeView {
            open: false,
            cam: (0.0, 0.0),
            zoom: 0.62,
            hover: -1,
        }
    }
}

impl TreeView {
    fn to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.cam.0) * self.zoom + VIEW_WF / 2.0,
            (y - self.cam.1) * self.zoom + VIEW_HF / 2.0,
        )
    }

    pub fn node_at(&self, mx: f32, my: f32) -> i32 {
        let t = tree();
        let mut best = -1i32;
        let mut bd = 9.0f32;
        for (i, n) in t.nodes.iter().enumerate() {
            let (sx, sy) = self.to_screen(n.x, n.y);
            let d = dist(mx, my, sx, sy);
            if d < bd {
                bd = d;
                best = i as i32;
            }
        }
        best
    }

    /// Opening the tree puts you where the decision is: the first node you
    /// could actually take.
    pub fn recentre(&mut self, allocated: &[bool]) {
        let t = tree();
        let mut sum = (0.0f32, 0.0f32);
        let mut n = 0.0f32;
        for i in 0..t.nodes.len() {
            if t.reachable(allocated, i) {
                sum.0 += t.nodes[i].x;
                sum.1 += t.nodes[i].y;
                n += 1.0;
            }
        }
        if n > 0.0 {
            self.cam = (sum.0 / n, sum.1 / n);
        } else {
            self.cam = (0.0, 0.0);
        }
    }

}

pub fn click(view: &mut TreeView, game: &mut Game, mx: f32, my: f32) {
    // the zoom button in the corner
    if mx >= VIEW_WF - 44.0 && mx < VIEW_WF - 8.0 && my >= 8.0 && my < 20.0 {
        view.zoom = if view.zoom > 0.8 { 0.62 } else { 1.0 };
        return;
    }
    let i = view.node_at(mx, my);
    if i < 0 {
        return;
    }
    let i = i as usize;
    let t = tree();
    if game.player.allocated[i] {
        return;
    }
    if game.player.points == 0 {
        game.msg("NO PASSIVE POINTS TO SPEND", hex("#c22a2a"));
        return;
    }
    if !t.reachable(&game.player.allocated, i) {
        game.msg("THAT NODE IS NOT CONNECTED TO YOURS", hex("#c22a2a"));
        return;
    }
    game.player.allocated[i] = true;
    game.player.points -= 1;
    recalc_player(&mut game.player);
    game.sfx(SfxId::LevelUp);
    let n = &t.nodes[i];
    game.msg(
        format!("ALLOCATED: {}", n.name),
        if n.notable {
            hex("#ffd24a")
        } else {
            n.kind.col()
        },
    );
    // the point is spent, so get out of the way and back to the fight
    view.open = false;
}

pub fn draw(c: &mut Canvas, view: &mut TreeView, game: &Game, mx: f32, my: f32) {
    let t = tree();
    let alloc = &game.player.allocated;
    view.hover = view.node_at(mx, my);

    c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(6, 5, 12, 0.96));

    // ---- links ----
    for (i, n) in t.nodes.iter().enumerate() {
        let (x0, y0) = view.to_screen(n.x, n.y);
        for &j in &n.links {
            if j < i {
                continue;
            }
            let m = &t.nodes[j];
            let (x1, y1) = view.to_screen(m.x, m.y);
            if (x0 < -20.0 && x1 < -20.0) || (x0 > VIEW_WF + 20.0 && x1 > VIEW_WF + 20.0) {
                continue;
            }
            let both = alloc[i] && alloc[j];
            let one = alloc[i] || alloc[j];
            c.alpha = if both {
                0.95
            } else if one {
                0.45
            } else {
                0.20
            };
            c.pline(
                x0,
                y0,
                x1,
                y1,
                if both {
                    hex("#c8a05a")
                } else {
                    hex("#3a3446")
                },
                if both { 2 } else { 1 },
            );
        }
    }
    c.alpha = 1.0;

    // ---- nodes ----
    for (i, n) in t.nodes.iter().enumerate() {
        let (x, y) = view.to_screen(n.x, n.y);
        if x < -12.0 || x > VIEW_WF + 12.0 || y < -12.0 || y > VIEW_HF + 12.0 {
            continue;
        }
        let taken = alloc[i];
        let can = t.reachable(alloc, i) && game.player.points > 0;
        let r = if n.notable || n.origin { 5.0 } else { 3.0 } * (view.zoom / 0.62).min(1.4);
        let col = if taken {
            n.kind.col()
        } else if can {
            hex("#6a6478")
        } else {
            hex("#3a3446")
        };
        c.fill_circle(x, y, r + 1.0, hex("#0b0a13"));
        if taken {
            c.fill_circle(x, y, r, col);
            if n.notable || n.origin {
                c.stroke_circle(x, y, r + 1.0, 1.0, hex("#ffd24a"));
            }
        } else {
            c.stroke_circle(x, y, r, 1.0, col);
            if can {
                // pulse the nodes you could actually take right now
                c.alpha = 0.4 + 0.4 * (game.time * 5.0 + i as f32).sin();
                c.stroke_circle(x, y, r + 2.0, 1.0, hex("#ffd24a"));
                c.alpha = 1.0;
            }
        }
        if view.hover == i as i32 {
            c.stroke_circle(x, y, r + 3.0, 1.0, hex("#f0e8d8"));
        }
        // notables carry their name on the tree itself, at the near zoom
        if n.notable && view.zoom > 0.8 {
            c.text_s(
                &n.name,
                x,
                y + r + 3.0,
                if taken { hex("#ffd24a") } else { hex("#6a6478") },
                1.0,
                Align::Center,
            );
        }
    }

    // ---- chrome ----
    c.fill_rect(0.0, 0.0, VIEW_WF, 24.0, rgba(5, 4, 9, 0.9));
    c.fill_rect(0.0, 24.0, VIEW_WF, 1.0, hex("#3a3446"));
    c.text_s("PASSIVE TREE", 8.0, 8.0, hex("#ffd24a"), 2.0, Align::Left);
    let pts = game.player.points;
    c.text_s(
        &format!(
            "{} POINT{} TO SPEND",
            pts,
            if pts == 1 { "" } else { "S" }
        ),
        150.0,
        11.0,
        if pts > 0 {
            hex("#ffd24a")
        } else {
            hex("#5a5468")
        },
        1.0,
        Align::Left,
    );
    let taken = alloc.iter().filter(|a| **a).count().saturating_sub(1);
    c.text_s(
        &format!("{} ALLOCATED", taken),
        250.0,
        11.0,
        hex("#8a806c"),
        1.0,
        Align::Left,
    );
    // zoom button
    c.fill_rect(VIEW_WF - 44.0, 8.0, 36.0, 12.0, hex("#0c0a14"));
    c.stroke_rect(VIEW_WF - 43.5, 8.5, 35.0, 11.0, 1.0, hex("#3a3446"));
    c.text_s(
        if view.zoom > 0.8 { "ZOOM -" } else { "ZOOM +" },
        VIEW_WF - 26.0,
        11.0,
        hex("#c8b98a"),
        1.0,
        Align::Center,
    );
    c.text_s(
        "DRAG WITH THE LEFT MOUSE BUTTON TO PAN  -  T OR ESC CLOSES",
        VIEW_WF / 2.0,
        VIEW_HF - 9.0,
        hex("#5a5468"),
        1.0,
        Align::Center,
    );

    // ---- the hovered node's card ----
    if view.hover >= 0 {
        let n = &t.nodes[view.hover as usize];
        let i = view.hover as usize;
        let bw = 190.0;
        let (nx, ny) = view.to_screen(n.x, n.y);
        let bx = clamp(nx - bw / 2.0, 4.0, VIEW_WF - bw - 4.0);
        let by = clamp(ny + 12.0, 28.0, VIEW_HF - 44.0);
        c.fill_rect(bx, by, bw, 32.0, rgba(5, 4, 9, 0.96));
        c.stroke_rect(bx + 0.5, by + 0.5, bw - 1.0, 31.0, 1.0, hex("#3a3446"));
        c.text_s(
            &n.name,
            bx + 5.0,
            by + 4.0,
            if n.notable {
                hex("#ffd24a")
            } else {
                n.kind.col()
            },
            1.0,
            Align::Left,
        );
        let body = if n.origin {
            "WHERE YOU BEGAN. EVERY PATH RUNS OUT OF HERE.".to_string()
        } else if n.notable {
            format!("NOTABLE  -  {}", n.kind.label(n.val))
        } else {
            n.kind.label(n.val)
        };
        c.text_s(&body, bx + 5.0, by + 14.0, hex("#8a806c"), 1.0, Align::Left);
        let state = if alloc[i] {
            ("ALLOCATED", hex("#6ada78"))
        } else if !t.reachable(alloc, i) {
            ("NOT CONNECTED", hex("#8a4a4a"))
        } else if game.player.points == 0 {
            ("NO POINTS LEFT", hex("#8a4a4a"))
        } else {
            ("CLICK TO ALLOCATE", hex("#ffd24a"))
        };
        c.text_s(state.0, bx + 5.0, by + 23.0, state.1, 1.0, Align::Left);
    }
}
