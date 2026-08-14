// ---------------------------------------------------------------------------
// canvas.rs — a CPU pixel canvas standing in for the DOM <canvas> the JS
// version drew on. It implements the exact subset of the 2d context the game
// uses: alpha-blended fills, lines, circles/ellipses, sub-image blits (plain,
// scaled, rotated and tinted), vertical gradients, the `lighter` accumulation
// the light buffer is built with, and the `multiply` composite that lays that
// buffer over the frame. Bevy uploads the finished buffer as a texture.
//
// Pixels are stored straight RGBA (non-premultiplied), like ImageData, so the
// blend maths below is the canvas source-over formula verbatim.
// ---------------------------------------------------------------------------

use crate::util::*;

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    pub alpha: f32, // globalAlpha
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

    /// Opaque flood fill — the frame starts each render this way.
    pub fn fill(&mut self, c: Rgba) {
        for i in (0..self.px.len()).step_by(4) {
            self.px[i] = c[0];
            self.px[i + 1] = c[1];
            self.px[i + 2] = c[2];
            self.px[i + 3] = 255;
        }
    }

    #[inline]
    pub fn blend_at(&mut self, x: i32, y: i32, c: Rgba, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let sa = (c[3] as f32 / 255.0) * a;
        if sa <= 0.0 {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        if sa >= 1.0 {
            self.px[i] = c[0];
            self.px[i + 1] = c[1];
            self.px[i + 2] = c[2];
            self.px[i + 3] = 255;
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

    // --- primitives ---------------------------------------------------------

    /// `P(g, x, y, col, w, h)` — the bakers' pixel/rect stamp (rounds first).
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

    /// `ctx.fillRect` with float extents (the UI uses it for bars and panels).
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        let x0 = x.round() as i32;
        let y0 = y.round() as i32;
        let x1 = (x + w).round() as i32;
        let y1 = (y + h).round() as i32;
        let a = self.alpha;
        for yy in y0..y1 {
            for xx in x0..x1 {
                self.blend_at(xx, yy, c, a);
            }
        }
    }

    pub fn pline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgba, th: i32) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1.0) as i32;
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

    /// Solid ellipse with no per-pixel tolerance fudge — the drop shadows and
    /// the death-collapse silhouette use this shape.
    pub fn fill_ellipse_solid(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgba) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let ylo = (-ry).ceil() as i32;
        let xlo = (-rx).ceil() as i32;
        for y in ylo..=(ry.ceil() as i32) {
            for x in xlo..=(rx.ceil() as i32) {
                let fx = x as f32;
                let fy = y as f32;
                if (fx * fx) / (rx * rx) + (fy * fy) / (ry * ry) <= 1.0 {
                    self.px1(cx + fx, cy + fy, c);
                }
            }
        }
    }

    // --- strokes -------------------------------------------------------------

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, lw: f32, c: Rgba) {
        let t = lw.max(1.0);
        let half = t / 2.0;
        // canvas centres the stroke on the path
        self.fill_rect(x - half, y - half, w + t, t, c);
        self.fill_rect(x - half, y + h - half, w + t, t, c);
        self.fill_rect(x - half, y - half, t, h + t, c);
        self.fill_rect(x + w - half, y - half, t, h + t, c);
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, lw: f32, c: Rgba) {
        self.stroke_ellipse(cx, cy, r, r, lw, c);
    }

    pub fn stroke_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, lw: f32, c: Rgba) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let steps = ((rx.abs() + ry.abs()) * 3.0).max(24.0) as i32;
        let t = lw.max(1.0).round() as i32;
        let off = (t - 1) as f32 / 2.0;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * TAU;
            let x = cx + a.cos() * rx;
            let y = cy + a.sin() * ry;
            self.p(x - off, y - off, c, t, t);
        }
    }

    pub fn stroke_polyline(&mut self, pts: &[(f32, f32)], lw: f32, c: Rgba) {
        let t = lw.max(1.0).round() as i32;
        for w in pts.windows(2) {
            self.pline(w[0].0, w[0].1, w[1].0, w[1].1, c, t);
        }
    }

    // --- gradients ------------------------------------------------------------

    /// Vertical linear gradient clipped to a rect, interpolated the way canvas
    /// does it (unpremultiplied endpoints, then composited source-over).
    pub fn fill_rect_vgrad(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        gy0: f32,
        gy1: f32,
        c0: Rgba,
        c1: Rgba,
    ) {
        let x0 = x.round() as i32;
        let y0 = y.round() as i32;
        let x1 = (x + w).round() as i32;
        let y1 = (y + h).round() as i32;
        let a = self.alpha;
        for yy in y0..y1 {
            let t = if (gy1 - gy0).abs() < 1e-6 {
                0.0
            } else {
                clamp01((yy as f32 + 0.5 - gy0) / (gy1 - gy0))
            };
            let c = [
                lerp(c0[0] as f32, c1[0] as f32, t).round() as u8,
                lerp(c0[1] as f32, c1[1] as f32, t).round() as u8,
                lerp(c0[2] as f32, c1[2] as f32, t).round() as u8,
                lerp(c0[3] as f32, c1[3] as f32, t).round() as u8,
            ];
            for xx in x0..x1 {
                self.blend_at(xx, yy, c, a);
            }
        }
    }

    /// Same, clipped to a circle — the life/mana orbs are drawn this way.
    pub fn fill_circle_vgrad(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        top: f32,
        gy0: f32,
        gy1: f32,
        c0: Rgba,
        c1: Rgba,
    ) {
        let a = self.alpha;
        let y_from = (cy - r).floor() as i32;
        let y_to = (cy + r).ceil() as i32;
        let x_from = (cx - r).floor() as i32;
        let x_to = (cx + r).ceil() as i32;
        for yy in y_from..=y_to {
            if (yy as f32) < top {
                continue;
            }
            let t = if (gy1 - gy0).abs() < 1e-6 {
                0.0
            } else {
                clamp01((yy as f32 + 0.5 - gy0) / (gy1 - gy0))
            };
            let c = [
                lerp(c0[0] as f32, c1[0] as f32, t).round() as u8,
                lerp(c0[1] as f32, c1[1] as f32, t).round() as u8,
                lerp(c0[2] as f32, c1[2] as f32, t).round() as u8,
                lerp(c0[3] as f32, c1[3] as f32, t).round() as u8,
            ];
            for xx in x_from..=x_to {
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= r * r {
                    self.blend_at(xx, yy, c, a);
                }
            }
        }
    }

    /// A rect clipped to a circle — the orbs' liquid surface line.
    pub fn fill_rect_in_circle(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        cx: f32,
        cy: f32,
        r: f32,
        col: Rgba,
    ) {
        let a = self.alpha;
        let x0 = x.round() as i32;
        let y0 = y.round() as i32;
        let x1 = (x + w).round() as i32;
        let y1 = (y + h).round() as i32;
        for yy in y0..y1 {
            let dy = yy as f32 + 0.5 - cy;
            for xx in x0..x1 {
                let dx = xx as f32 + 0.5 - cx;
                if dx * dx + dy * dy <= r * r {
                    self.blend_at(xx, yy, col, a);
                }
            }
        }
    }

    // --- light buffer ----------------------------------------------------------

    /// `createRadialGradient` + `globalCompositeOperation = 'lighter'`.
    /// Canvas interpolates the stops unpremultiplied, so both the colour and
    /// the alpha fall off linearly and the additive contribution lands as
    /// `rgb * a * (1 - t)^2`.
    pub fn add_light(&mut self, sx: f32, sy: f32, r: f32, col: Rgba) {
        if r <= 0.0 || sx < -r || sx > self.w as f32 + r || sy < -r || sy > self.h as f32 + r {
            return;
        }
        let a = col[3] as f32 / 255.0;
        let cr = col[0] as f32 * a;
        let cg = col[1] as f32 * a;
        let cb = col[2] as f32 * a;
        let x0 = ((sx - r).floor() as i32).max(0);
        let x1 = ((sx + r).ceil() as i32).min(self.w - 1);
        let y0 = ((sy - r).floor() as i32).max(0);
        let y1 = ((sy + r).ceil() as i32).min(self.h - 1);
        let inv = 1.0 / (r - 1.0).max(1e-3);
        for yy in y0..=y1 {
            let dy = yy as f32 + 0.5 - sy;
            let row = (yy * self.w) as usize;
            for xx in x0..=x1 {
                let dx = xx as f32 + 0.5 - sx;
                let d = (dx * dx + dy * dy).sqrt();
                if d >= r {
                    continue;
                }
                let f = 1.0 - clamp01((d - 1.0) * inv);
                let f = f * f;
                let i = (row + xx as usize) * 4;
                self.px[i] = (self.px[i] as f32 + cr * f).min(255.0).round() as u8;
                self.px[i + 1] = (self.px[i + 1] as f32 + cg * f).min(255.0).round() as u8;
                self.px[i + 2] = (self.px[i + 2] as f32 + cb * f).min(255.0).round() as u8;
            }
        }
    }

    /// `globalCompositeOperation = 'multiply'` with an opaque source.
    /// Rounds rather than truncates, which is what the browser's compositor
    /// does — verified against a headless-Chrome render of the same lightmap.
    pub fn multiply_from(&mut self, src: &Canvas) {
        for i in (0..self.px.len()).step_by(4) {
            for k in 0..3 {
                let v = self.px[i + k] as u32 * src.px[i + k] as u32;
                self.px[i + k] = ((v + 127) / 255) as u8;
            }
        }
    }

    // --- blits -------------------------------------------------------------------

    fn solid_snapshot(&self, x: i32, y: i32, snap: &[u8]) -> bool {
        x >= 0
            && y >= 0
            && x < self.w
            && y < self.h
            && snap[((y * self.w + x) * 4 + 3) as usize] > 40
    }

    /// 1px outline around every opaque region (`outlineCanvas`).
    pub fn outline(&mut self, c: Rgba) {
        let snap: Vec<u8> = self.px.clone();
        for y in 0..self.h {
            for x in 0..self.w {
                if snap[((y * self.w + x) * 4 + 3) as usize] <= 40
                    && (self.solid_snapshot(x - 1, y, &snap)
                        || self.solid_snapshot(x + 1, y, &snap)
                        || self.solid_snapshot(x, y - 1, &snap)
                        || self.solid_snapshot(x, y + 1, &snap))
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

    /// `drawImage(src, dx, dy)`.
    pub fn blit(&mut self, src: &Canvas, dx: i32, dy: i32) {
        self.blit_region(src, 0, 0, src.w, src.h, dx, dy);
    }

    /// `drawImage(src, sx, sy, sw, sh, dx, dy, sw, sh)`.
    pub fn blit_region(
        &mut self,
        src: &Canvas,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
    ) {
        let a = self.alpha;
        for y in 0..sh {
            let syy = sy + y;
            if syy < 0 || syy >= src.h {
                continue;
            }
            let dyy = dy + y;
            if dyy < 0 || dyy >= self.h {
                continue;
            }
            for x in 0..sw {
                let sxx = sx + x;
                if sxx < 0 || sxx >= src.w {
                    continue;
                }
                let si = ((syy * src.w + sxx) * 4) as usize;
                let sa = src.px[si + 3];
                if sa == 0 {
                    continue;
                }
                self.blend_at(
                    dx + x,
                    dyy,
                    [src.px[si], src.px[si + 1], src.px[si + 2], sa],
                    a,
                );
            }
        }
    }

    /// `drawImage(...)` with a destination size — nearest sampled, matching a
    /// canvas with `imageSmoothingEnabled = false`.
    pub fn blit_scaled(
        &mut self,
        src: &Canvas,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
        dw: f32,
        dh: f32,
    ) {
        if (dw - sw as f32).abs() < 1e-4 && (dh - sh as f32).abs() < 1e-4 {
            self.blit_region(src, sx, sy, sw, sh, dx, dy);
            return;
        }
        let a = self.alpha;
        let dwi = dw.round() as i32;
        let dhi = dh.round() as i32;
        for y in 0..dhi {
            let syy = sy + ((y as f32 + 0.5) * sh as f32 / dh) as i32;
            if syy < 0 || syy >= src.h {
                continue;
            }
            for x in 0..dwi {
                let sxx = sx + ((x as f32 + 0.5) * sw as f32 / dw) as i32;
                if sxx < 0 || sxx >= src.w {
                    continue;
                }
                let si = ((syy * src.w + sxx) * 4) as usize;
                let sa = src.px[si + 3];
                if sa == 0 {
                    continue;
                }
                self.blend_at(
                    dx + x,
                    dy + y,
                    [src.px[si], src.px[si + 1], src.px[si + 2], sa],
                    a,
                );
            }
        }
    }

    /// `translate(x,y); rotate(rot); scale(sx,sy); drawImage(..., -ax, -ay, w, h)`
    /// — the rotated projectiles, the dying-monster collapse and the item
    /// icons all funnel through here. Sampled by inverse mapping.
    pub fn blit_transform(
        &mut self,
        src: &Canvas,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        tx: f32,
        ty: f32,
        rot: f32,
        scale_x: f32,
        scale_y: f32,
        ax: f32,
        ay: f32,
    ) {
        if scale_x.abs() < 1e-4 || scale_y.abs() < 1e-4 {
            return;
        }
        let a = self.alpha;
        let (c, s) = (rot.cos(), rot.sin());
        // corners of the drawn quad in destination space
        let corners = [
            (-ax, -ay),
            (-ax + sw as f32 * scale_x, -ay),
            (-ax, -ay + sh as f32 * scale_y),
            (-ax + sw as f32 * scale_x, -ay + sh as f32 * scale_y),
        ];
        let mut minx = f32::MAX;
        let mut maxx = f32::MIN;
        let mut miny = f32::MAX;
        let mut maxy = f32::MIN;
        for (px, py) in corners {
            let wx = tx + px * c - py * s;
            let wy = ty + px * s + py * c;
            minx = minx.min(wx);
            maxx = maxx.max(wx);
            miny = miny.min(wy);
            maxy = maxy.max(wy);
        }
        let x0 = (minx.floor() as i32).max(0);
        let x1 = (maxx.ceil() as i32).min(self.w - 1);
        let y0 = (miny.floor() as i32).max(0);
        let y1 = (maxy.ceil() as i32).min(self.h - 1);
        for yy in y0..=y1 {
            for xx in x0..=x1 {
                // inverse rotate into the pre-transform frame
                let px = xx as f32 + 0.5 - tx;
                let py = yy as f32 + 0.5 - ty;
                let lx = px * c + py * s;
                let ly = -px * s + py * c;
                let u = (lx + ax) / scale_x;
                let v = (ly + ay) / scale_y;
                if u < 0.0 || v < 0.0 || u >= sw as f32 || v >= sh as f32 {
                    continue;
                }
                let si = (((sy + v as i32) * src.w + sx + u as i32) * 4) as usize;
                let sa = src.px[si + 3];
                if sa == 0 {
                    continue;
                }
                self.blend_at(xx, yy, [src.px[si], src.px[si + 1], src.px[si + 2], sa], a);
            }
        }
    }

    /// The `source-atop` tint pass: recolour the sprite toward `tint` by the
    /// tint's own alpha, keeping the sprite's silhouette, then draw at `alpha`.
    pub fn blit_tinted(
        &mut self,
        src: &Canvas,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
        dw: f32,
        dh: f32,
        tint: Rgba,
        alpha: f32,
    ) {
        let ta = tint[3] as f32 / 255.0;
        let dwi = dw.round() as i32;
        let dhi = dh.round() as i32;
        for y in 0..dhi {
            let syy = sy + ((y as f32 + 0.5) * sh as f32 / dh) as i32;
            if syy < 0 || syy >= src.h {
                continue;
            }
            for x in 0..dwi {
                let sxx = sx + ((x as f32 + 0.5) * sw as f32 / dw) as i32;
                if sxx < 0 || sxx >= src.w {
                    continue;
                }
                let si = ((syy * src.w + sxx) * 4) as usize;
                let sa = src.px[si + 3];
                if sa == 0 {
                    continue;
                }
                let c = [
                    lerp(src.px[si] as f32, tint[0] as f32, ta).round() as u8,
                    lerp(src.px[si + 1] as f32, tint[1] as f32, ta).round() as u8,
                    lerp(src.px[si + 2] as f32, tint[2] as f32, ta).round() as u8,
                    sa,
                ];
                self.blend_at(dx + x, dy + y, c, alpha);
            }
        }
    }

    // --- text ---------------------------------------------------------------------

    pub fn text(&mut self, txt: &str, x: f32, y: f32, color: Rgba, scale: f32, align: Align) {
        let txt: String = txt.to_uppercase();
        let w = text_w(&txt, scale);
        let mut x = match align {
            Align::Center => x - (w / 2.0).floor(),
            Align::Right => x - w,
            Align::Left => x,
        };
        x = x.round();
        let y = y.round();
        let s = scale.max(1.0) as i32;
        for ch in txt.chars() {
            if let Some(gl) = glyph(ch) {
                for (r, row) in gl.iter().enumerate() {
                    for c in 0..3u8 {
                        if row & (4 >> c) != 0 {
                            self.p(x + c as f32 * scale, y + r as f32 * scale, color, s, s);
                        }
                    }
                }
            }
            x += 4.0 * scale;
        }
    }

    /// Drop-shadowed text, which is what everything over the world uses.
    pub fn text_s(&mut self, txt: &str, x: f32, y: f32, color: Rgba, scale: f32, align: Align) {
        self.text(txt, x + scale, y + scale, hex("#0a0810"), scale, align);
        self.text(txt, x, y, color, scale, align);
    }
}
