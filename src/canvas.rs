// ---------------------------------------------------------------------------
// canvas.rs — a tiny CPU pixel canvas standing in for the DOM <canvas> the JS
// version baked its sprites on. Supports the handful of ops the bakers use:
// pixel/rect fills with a global alpha, lines, circles/ellipses, outlining,
// and blitting one canvas onto another. Converted to GPU textures when done.
// ---------------------------------------------------------------------------

use crate::util::Rgba;
use macroquad::prelude::*;

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>, // RGBA
    pub alpha: f32,  // globalAlpha equivalent
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        Canvas {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
            alpha: 1.0,
        }
    }

    fn blend_at(&mut self, x: i32, y: i32, c: Rgba, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let sa = (c[3] as f32 / 255.0) * a;
        if sa <= 0.0 {
            return;
        }
        let da = self.px[i + 3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 {
            return;
        }
        for k in 0..3 {
            let sc = c[k] as f32;
            let dc = self.px[i + k] as f32;
            self.px[i + k] = ((sc * sa + dc * da * (1.0 - sa)) / oa).round() as u8;
        }
        self.px[i + 3] = (oa * 255.0).round() as u8;
    }

    // P(g, x, y, col, w, h) — rect fill honoring global alpha
    pub fn p(&mut self, x: f32, y: f32, c: Rgba, w: i32, h: i32) {
        let x0 = x.round() as i32;
        let y0 = y.round() as i32;
        let a = self.alpha;
        for yy in y0..y0 + h {
            for xx in x0..x0 + w {
                self.blend_at(xx, yy, c, a);
            }
        }
    }

    pub fn px1(&mut self, x: f32, y: f32, c: Rgba) {
        self.p(x, y, c, 1, 1);
    }

    pub fn pline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgba, th: i32) {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()).max(1.0)) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.p(
                x0 + (x1 - x0) * t - (th - 1) as f32 / 2.0,
                y0 + (y1 - y0) * t - (th - 1) as f32 / 2.0,
                c,
                th,
                th,
            );
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgba) {
        let lo = (-r).floor() as i32;
        let hi = r as i32;
        for y in lo..=hi {
            for x in lo..=hi {
                if (x * x + y * y) as f32 <= r * r + 0.4 {
                    self.px1(cx + x as f32, cy + y as f32, c);
                }
            }
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgba) {
        let ylo = (-ry).floor() as i32;
        let xlo = (-rx).floor() as i32;
        for y in ylo..=(ry as i32) {
            for x in xlo..=(rx as i32) {
                let fx = x as f32;
                let fy = y as f32;
                if (fx * fx) / (rx * rx) + (fy * fy) / (ry * ry) <= 1.02 {
                    self.px1(cx + fx, cy + fy, c);
                }
            }
        }
    }

    fn solid(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.px[((y * self.w + x) * 4 + 3) as usize] > 40
    }

    // 1px outline around every opaque region
    pub fn outline(&mut self, c: Rgba) {
        let snapshot: Vec<u8> = self.px.clone();
        let solid = |x: i32, y: i32| -> bool {
            x >= 0 && y >= 0 && x < self.w && y < self.h && snapshot[((y * self.w + x) * 4 + 3) as usize] > 40
        };
        for y in 0..self.h {
            for x in 0..self.w {
                if snapshot[((y * self.w + x) * 4 + 3) as usize] <= 40
                    && (solid(x - 1, y) || solid(x + 1, y) || solid(x, y - 1) || solid(x, y + 1))
                {
                    let i = ((y * self.w + x) * 4) as usize;
                    self.px[i] = c[0];
                    self.px[i + 1] = c[1];
                    self.px[i + 2] = c[2];
                    self.px[i + 3] = 255;
                }
            }
        }
    }

    // draw another canvas onto this one at (dx, dy), alpha-over
    pub fn blit(&mut self, src: &Canvas, dx: i32, dy: i32) {
        for y in 0..src.h {
            for x in 0..src.w {
                let i = ((y * src.w + x) * 4) as usize;
                let c = [src.px[i], src.px[i + 1], src.px[i + 2], src.px[i + 3]];
                if c[3] > 0 {
                    self.blend_at(dx + x, dy + y, c, 1.0);
                }
            }
        }
    }

    // white-silhouette copy (for hit-flash / ailment tinting at draw time)
    pub fn silhouette(&self) -> Canvas {
        let mut out = Canvas::new(self.w, self.h);
        for i in (0..self.px.len()).step_by(4) {
            let a = self.px[i + 3];
            if a > 0 {
                out.px[i] = 255;
                out.px[i + 1] = 255;
                out.px[i + 2] = 255;
                out.px[i + 3] = a;
            }
        }
        out
    }

    pub fn to_texture(&self) -> Texture2D {
        let img = Image {
            bytes: self.px.clone(),
            width: self.w as u16,
            height: self.h as u16,
        };
        let tex = Texture2D::from_image(&img);
        tex.set_filter(FilterMode::Nearest);
        tex
    }

    #[allow(dead_code)]
    pub fn is_solid(&self, x: i32, y: i32) -> bool {
        self.solid(x, y)
    }
}
