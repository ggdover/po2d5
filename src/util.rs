// ---------------------------------------------------------------------------
// util.rs — math helpers, RNG, isometric transforms, colours, 3x5 pixel font.
// A direct port of js/util.js; the pixel font renders into a Canvas rather than
// a DOM 2d context, but the glyph table and layout rules are unchanged.
// ---------------------------------------------------------------------------

pub const TAU: f32 = std::f32::consts::TAU;
pub const PI: f32 = std::f32::consts::PI;
pub const VIEW_W: i32 = 480;
pub const VIEW_H: i32 = 270;
pub const VIEW_WF: f32 = VIEW_W as f32;
pub const VIEW_HF: f32 = VIEW_H as f32;

pub fn clamp(v: f32, a: f32, b: f32) -> f32 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
pub fn clamp01(v: f32) -> f32 {
    clamp(v, 0.0, 1.0)
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn dist(x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    (dx * dx + dy * dy).sqrt()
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
    let mut d = (a - b) % TAU;
    if d > PI {
        d -= TAU;
    }
    if d < -PI {
        d += TAU;
    }
    d
}

// --- mulberry32, bit-for-bit with the JS -----------------------------------
#[derive(Clone)]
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
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    pub fn randi(&mut self, a: i32, b: i32) -> i32 {
        a + (self.next() * (b - a + 1) as f32) as i32
    }
}

// --- gameplay RNG (stands in for Math.random) -------------------------------
#[derive(Clone)]
pub struct Rng(pub Mulberry32);

impl Rng {
    pub fn from_clock() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u32)
            .unwrap_or(0x1234_5678);
        Rng(Mulberry32::new(seed ^ 0x9E37_79B9))
    }
    pub fn f(&mut self) -> f32 {
        self.0.next()
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.f() * (b - a)
    }
    pub fn randi(&mut self, a: i32, b: i32) -> i32 {
        a + (self.f() * (b - a + 1) as f32).floor() as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<'a, T>(&mut self, arr: &'a [T]) -> &'a T {
        let i = ((self.f() * arr.len() as f32) as usize).min(arr.len() - 1);
        &arr[i]
    }
}

// --- isometric transforms (world units are tiles) ---------------------------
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
    ((((world_angle / (TAU / 8.0)).round() as i32) % 8) + 8) as usize % 8
}

// screen-space unit facing vector for a direction index
pub fn dir_vec(d: usize) -> (f32, f32) {
    let wa = d as f32 * TAU / 8.0;
    let vx = wa.cos() - wa.sin();
    let vy = (wa.cos() + wa.sin()) * 0.5;
    let l = {
        let l = (vx * vx + vy * vy).sqrt();
        if l == 0.0 {
            1.0
        } else {
            l
        }
    };
    (vx / l, vy / l)
}

// screen-space unit vector of an arbitrary world-space vector
pub fn screen_dir(wx: f32, wy: f32) -> (f32, f32) {
    let vx = wx - wy;
    let vy = (wx + wy) * 0.5;
    let l = {
        let l = (vx * vx + vy * vy).sqrt();
        if l == 0.0 {
            1.0
        } else {
            l
        }
    };
    (vx / l, vy / l)
}

// --- colours -----------------------------------------------------------------
pub type Rgba = [u8; 4];

const fn hexdigit(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 0,
    }
}

/// `#rrggbb` literal, as the JS palettes spell them.
pub const fn hex(s: &str) -> Rgba {
    let b = s.as_bytes();
    let o = if b[0] == b'#' { 1 } else { 0 };
    [
        hexdigit(b[o]) * 16 + hexdigit(b[o + 1]),
        hexdigit(b[o + 2]) * 16 + hexdigit(b[o + 3]),
        hexdigit(b[o + 4]) * 16 + hexdigit(b[o + 5]),
        255,
    ]
}

/// `rgba(r,g,b,a)` as an Rgba with the alpha folded into the 4th channel.
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    [r, g, b, (a * 255.0) as u8]
}

/// `shadeColor` — done in f64 like the JS, because the multipliers land on
/// exact .5 boundaries often enough that f32 would round the other way.
pub fn shade(c: Rgba, mult: f64) -> Rgba {
    let m = mult;
    let ch = |v: u8| (v as f64 * m).round().clamp(0.0, 255.0) as u8;
    [ch(c[0]), ch(c[1]), ch(c[2]), c[3]]
}

// --- 3x5 pixel font -----------------------------------------------------------
pub fn glyph(ch: char) -> Option<[u8; 5]> {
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
