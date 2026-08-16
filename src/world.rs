// ---------------------------------------------------------------------------
// world.rs — map generation. Every level is one of the atlas biomes, and the
// biome decides how big the ground is, what is standing on it, how much of it
// is moss or blood, and what colour the light that falls on it is.
// Tiles, props (with collision + torch lights), and blocking queries.
// ---------------------------------------------------------------------------

use crate::atlas::{biome, Biome};
use crate::sprites::{PropKind, Sheets};
use crate::util::*;

pub struct Prop {
    pub kind: PropKind,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub flick: f32,
}

pub struct World {
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<u8>,
    pub props: Vec<Prop>,
    /// indices into `props`
    pub solids: Vec<usize>,
    pub lights: Vec<usize>,
    /// what the level is lit by, straight off the biome
    pub ambient: Rgba,
    pub biome: Biome,
}

pub fn gen_world(rng: &mut Rng, sheets: &Sheets) -> World {
    gen_biome_world(rng, sheets, Biome::Moor)
}

pub fn gen_biome_world(rng: &mut Rng, sheets: &Sheets, b: Biome) -> World {
    let def = biome(b);
    let (w, h) = (def.size, def.size);
    let mut tiles = vec![0u8; (w * h) as usize];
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
    // moss blobs (variants 6..7) — how many is the biome's business
    let blobs = (34.0 * def.moss) as i32;
    for _ in 0..blobs {
        let cx = rnd.next() * w as f32;
        let cy = rnd.next() * h as f32;
        let r = 2.0 + rnd.next() * 4.0;
        let y0 = (cy - r).max(0.0) as i32;
        let y1 = (cy + r).min(h as f32) as i32;
        for y in y0..y1 {
            let x0 = (cx - r).max(0.0) as i32;
            let x1 = (cx + r).min(w as f32) as i32;
            for x in x0..x1 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                if dx * dx + dy * dy < r * r && rnd.next() < 0.7 {
                    tiles[(y * w + x) as usize] = 6 + (rnd.next() * 2.0) as u8;
                }
            }
        }
    }

    let cx0 = w as f32 / 2.0;
    let cy0 = h as f32 / 2.0;
    let clear_of_spawn = |x: f32, y: f32, d: f32| dist(x, y, cx0, cy0) > d;

    let add_prop = |props: &mut Vec<Prop>, kind: PropKind, x: f32, y: f32, rnd: &mut Mulberry32| {
        let d = sheets.prop(kind);
        props.push(Prop {
            kind,
            x,
            y,
            r: d.r,
            flick: rnd.next() * 10.0,
        });
    };

    // ruin sites
    let mut sites: Vec<(f32, f32)> = Vec::new();
    for _ in 0..def.sites {
        let mut px2 = 0.0;
        let mut py2 = 0.0;
        let mut ok = false;
        let mut tries = 0;
        while !ok && tries < 60 {
            tries += 1;
            px2 = 8.0 + rnd.next() * (w - 16).max(1) as f32;
            py2 = 8.0 + rnd.next() * (h - 16).max(1) as f32;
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
        let kind = *rng.pick(def.layouts);
        if kind == "circle" {
            let n = 4 + (rnd.next() * 3.0) as i32;
            let rr = 2.5 + rnd.next() * 1.5;
            for i in 0..n {
                let a = (i as f32 / n as f32) * TAU + rnd.next() * 0.4;
                let which = if rnd.next() < 0.55 {
                    PropKind::Pillar
                } else {
                    PropKind::PillarBroken
                };
                add_prop(
                    &mut props,
                    which,
                    px2 + a.cos() * rr,
                    py2 + a.sin() * rr,
                    &mut rnd,
                );
            }
            let (tx, ty) = (px2 + rnd.next() * 2.0 - 1.0, py2 + rnd.next() * 2.0 - 1.0);
            add_prop(&mut props, PropKind::Torch, tx, ty, &mut rnd);
            if rnd.next() < 0.6 {
                let (bx, by) = (px2 + rnd.next() * 3.0 - 1.5, py2 + rnd.next() * 3.0 - 1.5);
                add_prop(&mut props, PropKind::Bones, bx, by, &mut rnd);
            }
        } else if kind == "graveyard" {
            let n = 5 + (rnd.next() * 5.0) as i32;
            for i in 0..n {
                let gx = px2 + (i % 3) as f32 * 1.6 + rnd.next() * 0.6 - 3.0;
                let gy = py2 + (i / 3) as f32 * 1.7 + rnd.next() * 0.6 - 2.0;
                add_prop(&mut props, PropKind::Grave, gx, gy, &mut rnd);
            }
            let (bx, by) = (px2 + rnd.next() * 4.0 - 2.0, py2 + 2.0 + rnd.next());
            add_prop(&mut props, PropKind::Bones, bx, by, &mut rnd);
            if rnd.next() < 0.7 {
                add_prop(&mut props, PropKind::Torch, px2 - 2.2, py2 - 2.2, &mut rnd);
            }
            // blood-stained ground near graves
            for _ in 0..4 {
                let tx = (px2 + rnd.next() * 6.0 - 3.0).floor() as i32;
                let ty = (py2 + rnd.next() * 6.0 - 3.0).floor() as i32;
                if tx >= 0 && ty >= 0 && tx < w && ty < h {
                    tiles[(ty * w + tx) as usize] = 8 + (rnd.next() * 2.0) as u8;
                }
            }
        } else {
            let n = ((3.0 + rnd.next() * 3.0) * def.trees.max(0.4)) as i32;
            for _ in 0..n {
                let (tx, ty) = (px2 + rnd.next() * 6.0 - 3.0, py2 + rnd.next() * 6.0 - 3.0);
                add_prop(&mut props, PropKind::Tree, tx, ty, &mut rnd);
            }
            if rnd.next() < 0.5 {
                let (sx, sy) = (px2 + rnd.next() * 4.0 - 2.0, py2 + rnd.next() * 4.0 - 2.0);
                add_prop(&mut props, PropKind::Shroom, sx, sy, &mut rnd);
            }
        }
    }

    // scattered clutter — biomes with more of it are the claustrophobic ones
    for _ in 0..def.clutter {
        let x = 3.0 + rnd.next() * (w - 6) as f32;
        let y = 3.0 + rnd.next() * (h - 6) as f32;
        if !clear_of_spawn(x, y, 5.0) {
            continue;
        }
        let kind = *rng.pick(&[
            PropKind::Rock,
            PropKind::Bones,
            PropKind::Rock,
            PropKind::Shroom,
            PropKind::Bones,
            PropKind::Grave,
        ]);
        add_prop(&mut props, kind, x, y, &mut rnd);
    }
    // extra trees where the biome is wooded
    let extra_trees = (def.trees * 12.0) as i32;
    for _ in 0..extra_trees {
        let x = 3.0 + rnd.next() * (w - 6) as f32;
        let y = 3.0 + rnd.next() * (h - 6) as f32;
        if !clear_of_spawn(x, y, 6.0) {
            continue;
        }
        add_prop(&mut props, PropKind::Tree, x, y, &mut rnd);
    }
    // lone torches to navigate by
    for _ in 0..def.torches {
        let x = 4.0 + rnd.next() * (w - 8) as f32;
        let y = 4.0 + rnd.next() * (h - 8) as f32;
        if !clear_of_spawn(x, y, 5.0) {
            continue;
        }
        add_prop(&mut props, PropKind::Torch, x, y, &mut rnd);
    }
    // random blood stains
    let stains = (30.0 * def.blood) as i32;
    for _ in 0..stains {
        let y = (rnd.next() * h as f32) as i32;
        let x = (rnd.next() * w as f32) as i32;
        tiles[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize] = 8 + (rnd.next() * 2.0) as u8;
    }

    let solids = props
        .iter()
        .enumerate()
        .filter(|(_, p)| p.r > 0.0)
        .map(|(i, _)| i)
        .collect();
    let lights = props
        .iter()
        .enumerate()
        .filter(|(_, p)| sheets.prop(p.kind).light.is_some())
        .map(|(i, _)| i)
        .collect();

    World {
        w,
        h,
        tiles,
        props,
        solids,
        lights,
        ambient: def.ambient,
        biome: b,
    }
}

pub fn blocked(world: &World, x: f32, y: f32, r: f32) -> bool {
    if x < 1.4 + r || y < 1.4 + r || x > world.w as f32 - 1.4 - r || y > world.h as f32 - 1.4 - r {
        return true;
    }
    for &i in &world.solids {
        let p = &world.props[i];
        let dx = x - p.x;
        let dy = y - p.y;
        let rr = r + p.r;
        if dx * dx + dy * dy < rr * rr {
            return true;
        }
    }
    false
}

/// slide movement: try the full move, then each axis
pub fn try_move(world: &World, x: &mut f32, y: &mut f32, r: f32, dx: f32, dy: f32) -> bool {
    if !blocked(world, *x + dx, *y + dy, r) {
        *x += dx;
        *y += dy;
        return true;
    }
    let mut moved = false;
    if !blocked(world, *x + dx, *y, r) {
        *x += dx;
        moved = true;
    }
    if !blocked(world, *x, *y + dy, r) {
        *y += dy;
        moved = true;
    }
    moved
}
