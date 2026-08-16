// ---------------------------------------------------------------------------
// world.rs — map generation.
//
// A map is not an open field any more. Every level is carved out of solid rock:
// rooms of varying size joined by corridors, with the entrance at one end and
// the way out at the other, so getting through a map means finding a path
// rather than walking in a straight line. How many rooms, how big, and how
// narrow the ways between them are is the biome's business — a crypt is a maze
// of small chambers, a desert is a handful of huge open basins.
//
// On top of that skeleton go the liquids (oases, lava, swamp, glowing
// shallows), the bridges over them, and everything standing about.
// ---------------------------------------------------------------------------

use crate::atlas::{biome, Biome, Layout, Liquid};
use crate::sprites::{PropKind, Sheets};
use crate::util::*;

/// What one tile of the map is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    /// solid rock, drawn as a raised block
    Wall,
    Floor,
    /// water, lava, swamp — pretty, and you cannot walk in it
    Liquid,
    /// liquid with something laid over it that you can
    Bridge,
}

impl Cell {
    pub fn walkable(self) -> bool {
        matches!(self, Cell::Floor | Cell::Bridge)
    }
}

pub struct Prop {
    pub kind: PropKind,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub flick: f32,
}

#[derive(Clone, Copy)]
pub struct Room {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Room {
    fn cx(&self) -> i32 {
        self.x + self.w / 2
    }
    fn cy(&self) -> i32 {
        self.y + self.h / 2
    }
    fn overlaps(&self, o: &Room, pad: i32) -> bool {
        self.x - pad < o.x + o.w
            && self.x + self.w + pad > o.x
            && self.y - pad < o.y + o.h
            && self.y + self.h + pad > o.y
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

pub struct World {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<Cell>,
    /// which variant of the biome's tileset each floor tile uses
    pub tiles: Vec<u8>,
    pub props: Vec<Prop>,
    /// indices into `props`
    pub solids: Vec<usize>,
    pub lights: Vec<usize>,
    /// what the level is lit by, straight off the biome
    pub ambient: Rgba,
    pub biome: Biome,
    /// what the exile has actually seen, for the map
    pub explored: Vec<bool>,
    pub rooms: Vec<Room>,
    /// where you come in, and where the way out opens
    pub entrance: (f32, f32),
    pub exit: (f32, f32),
    /// seeds the scenery standing on the solid ground, including the ground
    /// beyond the map's edge, which has no tiles to hang anything off
    pub edge_seed: u32,
}

/// True for anything the exile can never stand on — the walls of the map, and
/// everything outside it. What the view beyond the edge is built from.
#[inline]
pub fn is_solid(w: &World, x: i32, y: i32) -> bool {
    w.cell(x, y) == Cell::Wall
}

/// A stable per-tile roll, so the scenery beyond the map is the same every
/// frame without a tile to store it in.
#[inline]
pub fn tile_hash(seed: u32, x: i32, y: i32) -> u32 {
    let mut h = seed
        ^ (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2545_F491);
    h ^= h >> 13;
    h = h.wrapping_mul(0x27D4_EB2F);
    h ^ (h >> 16)
}

/// What is standing on one tile of solid ground, if anything. Only the deep
/// solid ground gets scenery: a tile that touches somewhere walkable stays
/// clear, so nothing ever hangs over a corridor you are fighting in.
pub fn edge_prop(w: &World, def: &crate::atlas::BiomeDef, x: i32, y: i32) -> Option<PropKind> {
    if def.edge.is_empty() {
        return None;
    }
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        if !is_solid(w, x + dx, y + dy) {
            return None;
        }
    }
    let h = tile_hash(w.edge_seed, x, y);
    if h % 1000 >= def.edge_density {
        return None;
    }
    let total: f32 = def.edge.iter().map(|(_, k)| *k).sum();
    let mut roll = ((h >> 10) % 4096) as f32 / 4096.0 * total;
    for (kind, weight) in def.edge {
        if roll < *weight {
            return Some(*kind);
        }
        roll -= *weight;
    }
    Some(def.edge[0].0)
}

impl World {
    #[inline]
    pub fn cell(&self, x: i32, y: i32) -> Cell {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return Cell::Wall;
        }
        self.cells[(y * self.w + x) as usize]
    }
    #[inline]
    pub fn walkable(&self, x: i32, y: i32) -> bool {
        self.cell(x, y).walkable()
    }
    /// true once the exile has been close enough to see this tile
    #[inline]
    pub fn seen(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return false;
        }
        self.explored[(y * self.w + x) as usize]
    }
    /// Light up everything within `r` tiles of where the exile is standing.
    pub fn reveal(&mut self, px: f32, py: f32, r: f32) {
        let x0 = ((px - r) as i32).max(0);
        let x1 = ((px + r) as i32).min(self.w - 1);
        let y0 = ((py - r) as i32).max(0);
        let y1 = ((py + r) as i32).min(self.h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - px;
                let dy = y as f32 + 0.5 - py;
                if dx * dx + dy * dy <= r * r {
                    self.explored[(y * self.w + x) as usize] = true;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// carving
// ---------------------------------------------------------------------------

/// rooms, room size range, corridor width, extra loops, dead-end stubs
fn layout_params(l: Layout) -> (i32, i32, i32, i32, i32, i32) {
    match l {
        // a few enormous basins joined by roads you could drive a cart down
        Layout::Open => (7, 13, 21, 4, 3, 0),
        Layout::Rooms => (11, 8, 15, 3, 3, 2),
        Layout::Maze => (18, 5, 10, 2, 2, 6),
        Layout::Caves => (12, 8, 16, 3, 4, 3),
    }
}

pub fn gen_world(rng: &mut Rng, sheets: &Sheets) -> World {
    gen_biome_world(rng, sheets, Biome::Moor)
}

pub fn gen_biome_world(rng: &mut Rng, sheets: &Sheets, b: Biome) -> World {
    let def = biome(b);
    let (w, h) = (def.size, def.size);
    let n = (w * h) as usize;
    let mut cells = vec![Cell::Wall; n];
    let mut rnd = Mulberry32::new((rng.f() * 1e9) as u32);
    let (nrooms, rmin, rmax, cw, extra, stubs) = layout_params(def.layout);

    // --- rooms ---------------------------------------------------------
    let mut rooms: Vec<Room> = Vec::new();
    let mut tries = 0;
    while (rooms.len() as i32) < nrooms && tries < 900 {
        tries += 1;
        let rw = rmin + (rnd.next() * (rmax - rmin) as f32) as i32;
        let rh = rmin + (rnd.next() * (rmax - rmin) as f32) as i32;
        let x = 3 + (rnd.next() * (w - rw - 6).max(1) as f32) as i32;
        let y = 3 + (rnd.next() * (h - rh - 6).max(1) as f32) as i32;
        let r = Room { x, y, w: rw, h: rh };
        if rooms.iter().any(|o| r.overlaps(o, 3)) {
            continue;
        }
        rooms.push(r);
    }
    if rooms.is_empty() {
        rooms.push(Room {
            x: w / 2 - 5,
            y: h / 2 - 5,
            w: 10,
            h: 10,
        });
    }

    let set = |cells: &mut Vec<Cell>, x: i32, y: i32, c: Cell| {
        if x > 0 && y > 0 && x < w - 1 && y < h - 1 {
            cells[(y * w + x) as usize] = c;
        }
    };
    for r in &rooms {
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                set(&mut cells, x, y, Cell::Floor);
            }
        }
    }

    // --- corridors: a spanning tree over the rooms, then a few loops -----
    let carve_h = |cells: &mut Vec<Cell>, x0: i32, x1: i32, y: i32| {
        for x in x0.min(x1)..=x0.max(x1) {
            for k in 0..cw {
                set(cells, x, y + k - cw / 2, Cell::Floor);
            }
        }
    };
    let carve_v = |cells: &mut Vec<Cell>, y0: i32, y1: i32, x: i32| {
        for y in y0.min(y1)..=y0.max(y1) {
            for k in 0..cw {
                set(cells, x + k - cw / 2, y, Cell::Floor);
            }
        }
    };
    let join = |cells: &mut Vec<Cell>, a: &Room, bm: &Room, flip: bool| {
        let (ax, ay, bx, by) = (a.cx(), a.cy(), bm.cx(), bm.cy());
        if flip {
            carve_h(cells, ax, bx, ay);
            carve_v(cells, ay, by, bx);
        } else {
            carve_v(cells, ay, by, ax);
            carve_h(cells, ax, bx, by);
        }
    };

    let mut linked = vec![false; rooms.len()];
    linked[0] = true;
    for _ in 1..rooms.len() {
        // nearest unlinked room to anything already on the tree
        let mut best = (1e9f32, 0usize, 0usize);
        for (i, ri) in rooms.iter().enumerate() {
            if !linked[i] {
                continue;
            }
            for (j, rj) in rooms.iter().enumerate() {
                if linked[j] {
                    continue;
                }
                let d = dist(ri.cx() as f32, ri.cy() as f32, rj.cx() as f32, rj.cy() as f32);
                if d < best.0 {
                    best = (d, i, j);
                }
            }
        }
        if best.0 > 1e8 {
            break;
        }
        let (a, bm) = (rooms[best.1], rooms[best.2]);
        join(&mut cells, &a, &bm, rnd.next() < 0.5);
        linked[best.2] = true;
    }
    for _ in 0..extra {
        let i = (rnd.next() * rooms.len() as f32) as usize % rooms.len();
        let j = (rnd.next() * rooms.len() as f32) as usize % rooms.len();
        if i != j {
            let (a, bm) = (rooms[i], rooms[j]);
            join(&mut cells, &a, &bm, rnd.next() < 0.5);
        }
    }
    // dead ends, so a maze feels like one
    for _ in 0..stubs {
        let i = (rnd.next() * rooms.len() as f32) as usize % rooms.len();
        let r = rooms[i];
        let len = 6 + (rnd.next() * 10.0) as i32;
        if rnd.next() < 0.5 {
            let d = if rnd.next() < 0.5 { -len } else { len };
            carve_h(&mut cells, r.cx(), r.cx() + d, r.cy());
        } else {
            let d = if rnd.next() < 0.5 { -len } else { len };
            carve_v(&mut cells, r.cy(), r.cy() + d, r.cx());
        }
    }

    // --- caves: eat ragged edges into the carved shape -------------------
    if def.layout == Layout::Caves {
        for _ in 0..2 {
            let snapshot = cells.clone();
            for y in 2..h - 2 {
                for x in 2..w - 2 {
                    if snapshot[(y * w + x) as usize] != Cell::Wall {
                        continue;
                    }
                    // only ever *add* floor, so a cavern can never be sealed off
                    let mut open = 0;
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if snapshot[((y + dy) * w + x + dx) as usize] == Cell::Floor {
                            open += 1;
                        }
                    }
                    if open >= 1 && rnd.next() < 0.42 {
                        set(&mut cells, x, y, Cell::Floor);
                    }
                }
            }
        }
    }

    // --- which tiles belong to a room, for where blocking props may stand --
    let in_room: Vec<bool> = (0..n)
        .map(|i| {
            let (x, y) = ((i as i32) % w, (i as i32) / w);
            rooms.iter().any(|r| r.contains(x, y))
        })
        .collect();

    // --- entrance and exit: opposite ends of the map ----------------------
    let corner = (rnd.next() * 4.0) as i32;
    let (kx, ky) = match corner {
        0 => (0.0, 0.0),
        1 => (w as f32, 0.0),
        2 => (0.0, h as f32),
        _ => (w as f32, h as f32),
    };
    let mut ent = 0usize;
    let mut bd = 1e9f32;
    for (i, r) in rooms.iter().enumerate() {
        let d = dist(r.cx() as f32, r.cy() as f32, kx, ky);
        if d < bd {
            bd = d;
            ent = i;
        }
    }
    let mut exit = ent;
    let mut fd = -1.0f32;
    for (i, r) in rooms.iter().enumerate() {
        let d = dist(
            r.cx() as f32,
            r.cy() as f32,
            rooms[ent].cx() as f32,
            rooms[ent].cy() as f32,
        );
        if d > fd {
            fd = d;
            exit = i;
        }
    }

    // --- liquids: pools in rooms, and a river across the whole map --------
    if def.liquid != Liquid::None && def.pools > 0.0 {
        for (i, r) in rooms.iter().enumerate() {
            if i == ent || i == exit {
                continue; // never flood the two rooms that matter
            }
            if rnd.next() > def.pools.min(1.0) {
                continue;
            }
            // an ellipse well inside the room, so the walls stay walkable
            let px = r.cx() as f32;
            let py = r.cy() as f32;
            let rx = (r.w as f32 * 0.5 - 2.5).max(1.0) * (0.5 + rnd.next() * 0.5);
            let ry = (r.h as f32 * 0.5 - 2.5).max(1.0) * (0.5 + rnd.next() * 0.5);
            for y in r.y + 2..r.y + r.h - 2 {
                for x in r.x + 2..r.x + r.w - 2 {
                    let dx = (x as f32 + 0.5 - px) / rx;
                    let dy = (y as f32 + 0.5 - py) / ry;
                    if dx * dx + dy * dy < 1.0 {
                        set(&mut cells, x, y, Cell::Liquid);
                    }
                }
            }
        }
    }
    let mut bridges: Vec<(i32, i32)> = Vec::new();
    if def.river && def.liquid != Liquid::None {
        // a wavy channel from one side to the other
        let vertical = rnd.next() < 0.5;
        let span = if vertical { h } else { w };
        let mut c = (if vertical { w } else { h }) as f32 * (0.3 + rnd.next() * 0.4);
        let phase = rnd.next() * TAU;
        let width = 2 + (rnd.next() * 2.0) as i32;
        let mut line: Vec<(i32, i32)> = Vec::new();
        for t in 2..span - 2 {
            c += ((t as f32 * 0.12 + phase).sin()) * 0.55;
            let cc = c.round() as i32;
            for k in -width..=width {
                let (x, y) = if vertical { (cc + k, t) } else { (t, cc + k) };
                if x > 0 && y > 0 && x < w - 1 && y < h - 1 {
                    let idx = (y * w + x) as usize;
                    if cells[idx] == Cell::Floor {
                        cells[idx] = Cell::Liquid;
                    }
                }
            }
            line.push(if vertical { (cc, t) } else { (t, cc) });
        }
        // three crossings, spread along it, laid with planks
        for k in 1..=3 {
            let idx = line.len() * k / 4;
            if idx >= line.len() {
                continue;
            }
            let (bx, by) = line[idx];
            for j in -(width + 2)..=(width + 2) {
                for s in -1..=1 {
                    let (x, y) = if vertical { (bx + j, by + s) } else { (bx + s, by + j) };
                    if x > 0 && y > 0 && x < w - 1 && y < h - 1 {
                        let i2 = (y * w + x) as usize;
                        if cells[i2] == Cell::Liquid {
                            cells[i2] = Cell::Bridge;
                        }
                    }
                }
            }
            bridges.push((bx, by));
        }
    }

    // --- make sure you can actually get from one end to the other ---------
    let (ex, ey) = (rooms[ent].cx(), rooms[ent].cy());
    let (xx, xy) = (rooms[exit].cx(), rooms[exit].cy());
    let mut reach = flood(&cells, w, h, ex, ey);
    if !reach[(xy * w + xx) as usize] {
        // the river cut the map in half: drive a road through it and plank
        // whatever it crosses
        for x in ex.min(xx)..=ex.max(xx) {
            for k in -1..=1 {
                bridge_or_floor(&mut cells, w, h, x, ey + k);
            }
        }
        for y in ey.min(xy)..=ey.max(xy) {
            for k in -1..=1 {
                bridge_or_floor(&mut cells, w, h, xx + k, y);
            }
        }
        reach = flood(&cells, w, h, ex, ey);
    }
    // anything you could never have walked to may as well be rock
    for i in 0..n {
        if cells[i].walkable() && !reach[i] {
            cells[i] = Cell::Wall;
        }
    }

    // --- ground variants --------------------------------------------------
    let mut tiles = vec![0u8; n];
    for t in tiles.iter_mut() {
        let r = rnd.next();
        *t = if r < 0.55 { 0 } else { 1 + (rnd.next() * 5.0) as u8 };
    }
    // patches of whatever grows or settles here
    for _ in 0..26 {
        let cx = rnd.next() * w as f32;
        let cy = rnd.next() * h as f32;
        let r = 2.0 + rnd.next() * 5.0;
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
    for _ in 0..40 {
        let y = (rnd.next() * h as f32) as i32;
        let x = (rnd.next() * w as f32) as i32;
        tiles[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize] = 8 + (rnd.next() * 2.0) as u8;
    }

    // --- everything standing about -----------------------------------------
    let mut props: Vec<Prop> = Vec::new();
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
    for (bx, by) in bridges {
        add_prop(&mut props, PropKind::Bridge, bx as f32 + 0.5, by as f32 + 0.5, &mut rnd);
    }

    let total_w: f32 = def.props.iter().map(|(_, w)| *w).sum();
    let spawn_clear = (rooms[ent].cx() as f32, rooms[ent].cy() as f32);
    // `clutter` is a density: a map twice the size gets twice as much standing
    // in it, so a big desert is not a bare plate
    let floor_n = cells.iter().filter(|c| **c == Cell::Floor).count() as f32;
    let target = ((def.clutter as f32) * (floor_n / 1600.0)).round() as i32;
    let target = target.clamp(def.clutter / 2, def.clutter * 5);
    let mut placed = 0;
    let mut guard = 0;
    while placed < target && guard < target * 40 {
        guard += 1;
        let x = (rnd.next() * w as f32) as i32;
        let y = (rnd.next() * h as f32) as i32;
        if cells[(y * w + x) as usize] != Cell::Floor {
            continue;
        }
        let fx = x as f32 + 0.5;
        let fy = y as f32 + 0.5;
        if dist(fx, fy, spawn_clear.0, spawn_clear.1) < 4.0 {
            continue;
        }
        // pick a prop off the biome's table
        let mut roll = rnd.next() * total_w;
        let mut kind = def.props[0].0;
        for (k, weight) in def.props {
            if roll < *weight {
                kind = *k;
                break;
            }
            roll -= *weight;
        }
        // a thing that blocks only ever stands in a room, where there is space
        // to walk around it
        if sheets.prop(kind).r > 0.0 && !in_room[(y * w + x) as usize] {
            continue;
        }
        add_prop(&mut props, kind, fx, fy, &mut rnd);
        placed += 1;
    }
    // torches, up against the walls where they belong
    let torch_target = (((def.torches as f32) * (floor_n / 1600.0)).round() as i32)
        .clamp(def.torches / 2, def.torches * 4);
    let mut lit = 0;
    let mut guard = 0;
    while lit < torch_target && guard < torch_target * 60 + 60 {
        guard += 1;
        let x = (rnd.next() * w as f32) as i32;
        let y = (rnd.next() * h as f32) as i32;
        if cells[(y * w + x) as usize] != Cell::Floor {
            continue;
        }
        let near_wall = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|(dx, dy)| cells[((y + dy) * w + x + dx) as usize] == Cell::Wall);
        if !near_wall {
            continue;
        }
        add_prop(&mut props, PropKind::Torch, x as f32 + 0.5, y as f32 + 0.5, &mut rnd);
        lit += 1;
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
        cells,
        tiles,
        props,
        solids,
        lights,
        ambient: def.ambient,
        biome: b,
        explored: vec![false; n],
        rooms,
        entrance: (ex as f32 + 0.5, ey as f32 + 0.5),
        exit: (xx as f32 + 0.5, xy as f32 + 0.5),
        edge_seed: (rnd.next() * 1e9) as u32 | 1,
    }
}

fn bridge_or_floor(cells: &mut [Cell], w: i32, h: i32, x: i32, y: i32) {
    if x <= 0 || y <= 0 || x >= w - 1 || y >= h - 1 {
        return;
    }
    let i = (y * w + x) as usize;
    cells[i] = if cells[i] == Cell::Liquid {
        Cell::Bridge
    } else {
        Cell::Floor
    };
}

/// Everything walkable you can reach from one tile.
fn flood(cells: &[Cell], w: i32, h: i32, sx: i32, sy: i32) -> Vec<bool> {
    let mut seen = vec![false; cells.len()];
    if sx < 0 || sy < 0 || sx >= w || sy >= h {
        return seen;
    }
    let mut stack = vec![(sx, sy)];
    seen[(sy * w + sx) as usize] = true;
    while let Some((x, y)) = stack.pop() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let i = (ny * w + nx) as usize;
            if seen[i] || !cells[i].walkable() {
                continue;
            }
            seen[i] = true;
            stack.push((nx, ny));
        }
    }
    seen
}

// ---------------------------------------------------------------------------
// collision
// ---------------------------------------------------------------------------

pub fn blocked(world: &World, x: f32, y: f32, r: f32) -> bool {
    if x < 1.0 + r || y < 1.0 + r || x > world.w as f32 - 1.0 - r || y > world.h as f32 - 1.0 - r {
        return true;
    }
    // the four corners of the mover's box, so it cannot squeeze into rock
    for (ox, oy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
        if !world.walkable((x + ox) as i32, (y + oy) as i32) {
            return true;
        }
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

/// A walkable spot near `(x, y)`, for dropping something that must be reachable.
pub fn nearest_open(world: &World, x: f32, y: f32) -> (f32, f32) {
    if !blocked(world, x, y, 0.4) {
        return (x, y);
    }
    for ring in 1..14 {
        let steps = ring * 8;
        for s in 0..steps {
            let a = s as f32 / steps as f32 * TAU;
            let nx = x + a.cos() * ring as f32;
            let ny = y + a.sin() * ring as f32;
            if !blocked(world, nx, ny, 0.4) {
                return (nx, ny);
            }
        }
    }
    (x, y)
}
