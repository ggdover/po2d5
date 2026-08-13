// ---------------------------------------------------------------------------
// world.rs — map generation: a ruined graveyard-plateau in perpetual dusk.
// Tiles, props (with collision + torch lights), and blocking queries.
// ---------------------------------------------------------------------------

use crate::sprites::{PropKind, Sheets};
use crate::util::*;

pub const MAP_W: usize = 72;
pub const MAP_H: usize = 72;

pub struct Prop {
    pub kind: PropKind,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub flick: f32,
}

pub struct World {
    pub tiles: Vec<u8>,
    pub props: Vec<Prop>,
    pub solids: Vec<(f32, f32, f32)>, // x, y, r of blocking props
}

pub fn gen_world(sheets: &Sheets, rng: &mut Rng) -> World {
    let (w, h) = (MAP_W, MAP_H);
    let mut tiles = vec![0u8; w * h];
    let mut rnd = Mulberry32::new((rng.f() * 1e9) as u32);
    let mut props: Vec<Prop> = Vec::new();

    // base variation (variants 0..5)
    for t in tiles.iter_mut() {
        let r = rnd.next();
        *t = if r < 0.55 {
            0
        } else {
            1 + (rnd.next() * 5.0) as u8
        };
    }
    // moss blobs (variants 6..7)
    for _ in 0..34 {
        let cx = rnd.next() * w as f32;
        let cy = rnd.next() * h as f32;
        let r = 2.0 + rnd.next() * 4.0;
        let y0 = (cy - r).max(0.0) as usize;
        let x0 = (cx - r).max(0.0) as usize;
        for y in y0..((cy + r).min(h as f32) as usize) {
            for x in x0..((cx + r).min(w as f32) as usize) {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                if dx * dx + dy * dy < r * r && rnd.next() < 0.7 {
                    tiles[y * w + x] = 6 + (rnd.next() * 2.0) as u8;
                }
            }
        }
    }

    let cx0 = w as f32 / 2.0;
    let cy0 = h as f32 / 2.0;
    let clear_of_spawn = |x: f32, y: f32, d: f32| dist(x, y, cx0, cy0) > d;
    let add_prop = |props: &mut Vec<Prop>, rnd: &mut Mulberry32, kind: PropKind, x: f32, y: f32| {
        let def = sheets.prop(kind);
        props.push(Prop {
            kind,
            x,
            y,
            r: def.r,
            flick: rnd.next() * 10.0,
        });
    };

    // ruin sites
    let mut sites: Vec<(f32, f32)> = Vec::new();
    for _ in 0..9 {
        let mut px2 = 0.0;
        let mut py2 = 0.0;
        let mut ok = false;
        let mut tries = 0;
        while !ok && tries < 60 {
            tries += 1;
            px2 = 8.0 + rnd.next() * (w as f32 - 16.0);
            py2 = 8.0 + rnd.next() * (h as f32 - 16.0);
            ok = clear_of_spawn(px2, py2, 9.0);
            for st in &sites {
                if dist(px2, py2, st.0, st.1) < 13.0 {
                    ok = false;
                }
            }
        }
        if !ok {
            continue;
        }
        sites.push((px2, py2));
        let kinds = ["circle", "graveyard", "grove", "circle", "graveyard"];
        let kind = kinds[(rnd.next() * kinds.len() as f32) as usize];
        if kind == "circle" {
            let n = 4 + (rnd.next() * 3.0) as i32;
            let rr = 2.5 + rnd.next() * 1.5;
            for i in 0..n {
                let a = (i as f32 / n as f32) * TAU32 + rnd.next() * 0.4;
                let pk = if rnd.next() < 0.55 {
                    PropKind::Pillar
                } else {
                    PropKind::PillarBroken
                };
                add_prop(&mut props, &mut rnd, pk, px2 + a.cos() * rr, py2 + a.sin() * rr);
            }
            let (tx, ty) = (px2 + rnd.next() * 2.0 - 1.0, py2 + rnd.next() * 2.0 - 1.0);
            add_prop(&mut props, &mut rnd, PropKind::Torch, tx, ty);
            if rnd.next() < 0.6 {
                let (bx, by) = (px2 + rnd.next() * 3.0 - 1.5, py2 + rnd.next() * 3.0 - 1.5);
                add_prop(&mut props, &mut rnd, PropKind::Bones, bx, by);
            }
        } else if kind == "graveyard" {
            let n = 5 + (rnd.next() * 5.0) as i32;
            for i in 0..n {
                let gx = px2 + (i % 3) as f32 * 1.6 + rnd.next() * 0.6 - 3.0;
                let gy = py2 + (i / 3) as f32 * 1.7 + rnd.next() * 0.6 - 2.0;
                add_prop(&mut props, &mut rnd, PropKind::Grave, gx, gy);
            }
            let (bx, by) = (px2 + rnd.next() * 4.0 - 2.0, py2 + 2.0 + rnd.next());
            add_prop(&mut props, &mut rnd, PropKind::Bones, bx, by);
            if rnd.next() < 0.7 {
                add_prop(&mut props, &mut rnd, PropKind::Torch, px2 - 2.2, py2 - 2.2);
            }
            // blood-stained ground near graves
            for _ in 0..4 {
                let tx = (px2 + rnd.next() * 6.0 - 3.0).floor();
                let ty = (py2 + rnd.next() * 6.0 - 3.0).floor();
                if tx >= 0.0 && ty >= 0.0 && (tx as usize) < w && (ty as usize) < h {
                    tiles[ty as usize * w + tx as usize] = 8 + (rnd.next() * 2.0) as u8;
                }
            }
        } else {
            let n = 3 + (rnd.next() * 3.0) as i32;
            for _ in 0..n {
                let (tx, ty) = (px2 + rnd.next() * 6.0 - 3.0, py2 + rnd.next() * 6.0 - 3.0);
                add_prop(&mut props, &mut rnd, PropKind::Tree, tx, ty);
            }
            if rnd.next() < 0.5 {
                let (sx, sy) = (px2 + rnd.next() * 4.0 - 2.0, py2 + rnd.next() * 4.0 - 2.0);
                add_prop(&mut props, &mut rnd, PropKind::Shroom, sx, sy);
            }
        }
    }

    // scattered clutter
    let clutter = [
        PropKind::Rock,
        PropKind::Bones,
        PropKind::Rock,
        PropKind::Shroom,
        PropKind::Bones,
        PropKind::Grave,
    ];
    for _ in 0..46 {
        let x = 3.0 + rnd.next() * (w as f32 - 6.0);
        let y = 3.0 + rnd.next() * (h as f32 - 6.0);
        if !clear_of_spawn(x, y, 5.0) {
            continue;
        }
        let pk = clutter[(rnd.next() * clutter.len() as f32) as usize];
        add_prop(&mut props, &mut rnd, pk, x, y);
    }
    // lone torches to navigate by
    for _ in 0..22 {
        let x = 4.0 + rnd.next() * (w as f32 - 8.0);
        let y = 4.0 + rnd.next() * (h as f32 - 8.0);
        if !clear_of_spawn(x, y, 5.0) {
            continue;
        }
        add_prop(&mut props, &mut rnd, PropKind::Torch, x, y);
    }
    // random blood stains
    for _ in 0..30 {
        let idx = (rnd.next() * h as f32) as usize * w + (rnd.next() * w as f32) as usize;
        tiles[idx.min(w * h - 1)] = 8 + (rnd.next() * 2.0) as u8;
    }

    let solids = props
        .iter()
        .filter(|p| p.r > 0.0)
        .map(|p| (p.x, p.y, p.r))
        .collect();

    World {
        tiles,
        props,
        solids,
    }
}

impl World {
    pub fn blocked(&self, x: f32, y: f32, r: f32) -> bool {
        if x < 1.4 + r || y < 1.4 + r || x > MAP_W as f32 - 1.4 - r || y > MAP_H as f32 - 1.4 - r {
            return true;
        }
        for &(px, py, pr) in &self.solids {
            let dx = x - px;
            let dy = y - py;
            let rr = r + pr;
            if dx * dx + dy * dy < rr * rr {
                return true;
            }
        }
        false
    }

    // slide movement: try full move, then each axis. Returns new position.
    pub fn try_move(&self, x: &mut f32, y: &mut f32, r: f32, dx: f32, dy: f32) -> bool {
        if !self.blocked(*x + dx, *y + dy, r) {
            *x += dx;
            *y += dy;
            return true;
        }
        let mut moved = false;
        if !self.blocked(*x + dx, *y, r) {
            *x += dx;
            moved = true;
        }
        if !self.blocked(*x, *y + dy, r) {
            *y += dy;
            moved = true;
        }
        moved
    }
}
