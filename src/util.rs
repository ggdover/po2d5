// ---------------------------------------------------------------------------
// util.rs — math helpers, RNG, isometric transforms, colors, 3x5 pixel font
// ---------------------------------------------------------------------------

use macroquad::prelude::*;

pub const TAU32: f32 = std::f32::consts::TAU;
pub const VIEW_W: f32 = 480.0;
pub const VIEW_H: f32 = 270.0;

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn dist(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    ((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1)).sqrt()
}

pub fn norm(x: f32, y: f32) -> (f32, f32) {
    let l = (x * x + y * y).sqrt();
    if l > 1e-5 {
        (x / l, y / l)
    } else {
        (0.0, 0.0)
    }
}

pub fn ang_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % TAU32;
    if d > std::f32::consts::PI {
        d -= TAU32;
    }
    if d < -std::f32::consts::PI {
        d += TAU32;
    }
    d
}

// --- mulberry32, matching the JS bit-for-bit --------------------------------
pub struct Mulberry32 {
    a: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Mulberry32 { a: seed }
    }
    pub fn next(&mut self) -> f32 {
        self.a = self.a.wrapping_add(0x6D2B79F5);
        let mut t = self.a;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
}

// --- global game RNG (seeded from wall clock at boot) ------------------------
pub struct Rng(pub Mulberry32);

impl Rng {
    pub fn new() -> Self {
        let seed = (macroquad::miniquad::date::now() * 1000.0) as u64 as u32;
        Rng(Mulberry32::new(seed ^ 0x9E3779B9))
    }
    pub fn f(&mut self) -> f32 {
        self.0.next()
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.f() * (b - a)
    }
    pub fn randi(&mut self, a: i32, b: i32) -> i32 {
        a + (self.f() * (b - a + 1) as f32) as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<'a, T>(&mut self, arr: &'a [T]) -> &'a T {
        &arr[(self.f() * arr.len() as f32) as usize % arr.len()]
    }
}

// --- isometric transforms (world units are tiles) ----------------------------
pub fn w2sx(wx: f32, wy: f32) -> f32 {
    (wx - wy) * 16.0
}
pub fn w2sy(wx: f32, wy: f32) -> f32 {
    (wx + wy) * 8.0
}
pub fn s2wx(sx: f32, sy: f32) -> f32 {
    sx / 32.0 + sy / 16.0
}
pub fn s2wy(sx: f32, sy: f32) -> f32 {
    sy / 16.0 - sx / 32.0
}

// facing helpers: 8 directions indexed by world angle (0 = world +x)
pub fn dir_index(world_angle: f32) -> usize {
    ((((world_angle / (TAU32 / 8.0)).round() as i32) % 8) + 8) as usize % 8
}

// screen-space unit facing vector for a direction index
pub fn dir_vec(d: usize) -> (f32, f32) {
    let wa = d as f32 * TAU32 / 8.0;
    let vx = wa.cos() - wa.sin();
    let vy = (wa.cos() + wa.sin()) * 0.5;
    let l = (vx * vx + vy * vy).sqrt().max(1e-6);
    (vx / l, vy / l)
}

// screen-space unit vector of an arbitrary world-space vector
pub fn screen_dir(wx: f32, wy: f32) -> (f32, f32) {
    let vx = wx - wy;
    let vy = (wx + wy) * 0.5;
    let l = (vx * vx + vy * vy).sqrt().max(1e-6);
    (vx / l, vy / l)
}

// --- colors -------------------------------------------------------------------
pub type Rgba = [u8; 4];

pub fn hex(s: &str) -> Rgba {
    let s = s.trim_start_matches('#');
    let n = u32::from_str_radix(s, 16).unwrap_or(0xff00ff);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255]
}

pub fn shade(c: Rgba, mult: f32) -> Rgba {
    [
        ((c[0] as f32 * mult).round().clamp(0.0, 255.0)) as u8,
        ((c[1] as f32 * mult).round().clamp(0.0, 255.0)) as u8,
        ((c[2] as f32 * mult).round().clamp(0.0, 255.0)) as u8,
        c[3],
    ]
}

pub fn col(c: Rgba) -> Color {
    Color::from_rgba(c[0], c[1], c[2], c[3])
}

pub fn col_a(c: Rgba, alpha: f32) -> Color {
    Color::new(
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0 * alpha,
    )
}

// --- 3x5 pixel font -------------------------------------------------------------
fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch {
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 5, 5, 5],
        'N' => [7, 5, 5, 5, 5],
        'O' => [7, 5, 5, 5, 7],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [7, 5, 5, 7, 1],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 5, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [7, 1, 3, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [3, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 6],
        ' ' => [0, 0, 0, 0, 0],
        '-' => [0, 0, 7, 0, 0],
        '.' => [0, 0, 0, 0, 2],
        ':' => [0, 2, 0, 2, 0],
        '!' => [2, 2, 2, 0, 2],
        '+' => [0, 2, 7, 2, 0],
        '/' => [1, 1, 2, 4, 4],
        '%' => [5, 1, 2, 4, 5],
        '\'' => [2, 2, 0, 0, 0],
        ',' => [0, 0, 0, 2, 4],
        '?' => [6, 1, 2, 0, 2],
        '(' => [1, 2, 2, 2, 1],
        ')' => [4, 2, 2, 2, 4],
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub fn text_w(txt: &str, scale: f32) -> f32 {
    txt.chars().count() as f32 * 4.0 * scale - scale
}

pub fn draw_text_px(txt: &str, x: f32, y: f32, color: Color, scale: f32, align: Align) {
    let txt: String = txt.to_uppercase();
    let w = text_w(&txt, scale);
    let mut x = match align {
        Align::Center => x - (w / 2.0).floor(),
        Align::Right => x - w,
        Align::Left => x,
    }
    .round();
    let y = y.round();
    for ch in txt.chars() {
        if let Some(gl) = glyph(ch) {
            for (r, row) in gl.iter().enumerate() {
                for c in 0..3u8 {
                    if row & (4 >> c) != 0 {
                        draw_rectangle(
                            x + c as f32 * scale,
                            y + r as f32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
        }
        x += 4.0 * scale;
    }
}

// drop-shadowed text (reads well over the world)
pub fn draw_text_s(txt: &str, x: f32, y: f32, color: Color, scale: f32, align: Align) {
    draw_text_px(txt, x + scale, y + scale, col(hex("#0a0810")), scale, align);
    draw_text_px(txt, x, y, color, scale, align);
}
