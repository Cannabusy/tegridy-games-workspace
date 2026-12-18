//! The software renderer: a framebuffer, run-length sprites, shapes and bitmap text.
//!
//! Pixels are `0x00RRGGBB`. Sprites are stored as runs, so transparent pixels cost nothing and
//! fully opaque runs are copied a row at a time; only soft edges and shadows are blended.

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// The raised walls drawn this frame, kept so things standing behind a wall can be
    /// covered by it again: for each pixel the screen row of the ground point under the wall
    /// surface seen there (`NO_WALL` where there is none), and the wall's colour.
    wall_base: Vec<i16>,
    wall_px: Vec<u32>,
    walls_on: bool,
    /// Scratch for `walls`, kept between frames.
    wall_low: Vec<i16>,
}

/// `Canvas::wall_base` where no wall was drawn.
const NO_WALL: i16 = i16::MIN;

/// Blend `src` over `dst` with alpha 0..=256.
#[inline]
pub fn mix(dst: u32, src: u32, a: u32) -> u32 {
    let rb = (((src & 0xFF00FF) * a + (dst & 0xFF00FF) * (256 - a)) >> 8) & 0xFF00FF;
    let g = (((src & 0x00FF00) * a + (dst & 0x00FF00) * (256 - a)) >> 8) & 0x00FF00;
    rb | g
}

/// How a sprite is altered as it is drawn.
#[derive(Clone, Copy)]
pub struct Look {
    /// Per-channel multiplier, 256 = unchanged. Class colours on shared art.
    pub tint: [u32; 3],
    /// Overall opacity, 256 = solid.
    pub alpha: u32,
    /// Blend toward white, 0..=256: the flash when something is hit.
    pub white: u32,
    /// Opacity of the sprite's outline (see `Sprite::outlined`), 256 = solid. Kept apart from
    /// `alpha` so a see-through body can keep a solid edge.
    pub edge: u32,
    /// Colour the outline toward this (0xRRGGBB), by `glow_k` (0..=256): a status glow.
    pub glow: u32,
    pub glow_k: u32,
}

impl Look {
    pub const PLAIN: Look = Look { tint: [256; 3], alpha: 256, white: 0, edge: 256, glow: 0, glow_k: 0 };

    #[inline]
    fn plain(&self) -> bool {
        self.tint == [256; 3] && self.alpha == 256 && self.white == 0
    }

    /// Draw an outline pixel of colour `c` over `d`.
    #[inline]
    fn edge_px(&self, d: u32, c: u32) -> u32 {
        let c = if self.glow_k > 0 { mix(c, self.glow, self.glow_k.min(256)) } else { c };
        if self.edge >= 256 { c } else { mix(d, c, self.edge) }
    }

    #[inline]
    fn apply(&self, c: u32) -> u32 {
        let r = ((c >> 16 & 255) * self.tint[0] >> 8).min(255);
        let g = ((c >> 8 & 255) * self.tint[1] >> 8).min(255);
        let b = ((c & 255) * self.tint[2] >> 8).min(255);
        mix(r << 16 | g << 8 | b, 0xFFFFFF, self.white)
    }
}

struct Span {
    x: u16,
    len: u16,
    off: u32,
    /// `BLEND`, `SOLID` or `EDGE` (an outline pixel: solid colour, drawn with `Look::edge`).
    kind: u8,
}

const BLEND: u8 = 0;
const SOLID: u8 = 1;
const EDGE: u8 = 2;

/// An image stored as runs of pixels per row. `ax, ay` is where its anchor (a character's
/// feet, a bullet's centre) sits inside it.
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub ax: i32,
    pub ay: i32,
    rows: Vec<u32>,
    spans: Vec<Span>,
    /// Solid runs hold `0x00RRGGBB`; blended runs hold `0xAARRGGBB`.
    px: Vec<u32>,
}

impl Sprite {
    /// The box its drawn pixels fill, from its top-left corner: (left, top, right, bottom),
    /// right and bottom exclusive. None if it is empty.
    pub fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let mut b: Option<(i32, i32, i32, i32)> = None;
        for r in 0..self.h.max(0) as usize {
            for sp in &self.spans[self.rows[r] as usize..self.rows[r + 1] as usize] {
                let (x0, x1, y) = (sp.x as i32, (sp.x + sp.len) as i32, r as i32);
                b = Some(match b {
                    None => (x0, y, x1, y + 1),
                    Some((l, t, rr, bb)) => (l.min(x0), t.min(y), rr.max(x1), bb.max(y + 1)),
                });
            }
        }
        b
    }

    /// Memory this sprite holds, in bytes.
    pub fn bytes(&self) -> usize {
        self.px.len() * 4 + self.spans.len() * std::mem::size_of::<Span>() + self.rows.len() * 4
    }

    pub fn from_rgba(rgba: &[u8], w: usize, h: usize, ax: i32, ay: i32) -> Sprite {
        Sprite::build(rgba, w, h, ax, ay, None)
    }

    /// The same, with a one-pixel outline of `color` around every opaque shape: the image
    /// grows a pixel on each side. Outline pixels are drawn solid whatever the body's
    /// opacity (see `Look::edge`), so a see-through character keeps a crisp edge.
    pub fn outlined(rgba: &[u8], w: usize, h: usize, ax: i32, ay: i32, color: u32) -> Sprite {
        let (ow, oh) = (w + 2, h + 2);
        let mut out = vec![0u8; ow * oh * 4];
        for y in 0..h {
            out[((y + 1) * ow + 1) * 4..((y + 1) * ow + 1 + w) * 4].copy_from_slice(&rgba[y * w * 4..(y + 1) * w * 4]);
        }
        let solid = |x: i32, y: i32| x >= 0 && y >= 0 && x < ow as i32 && y < oh as i32 && out[(y as usize * ow + x as usize) * 4 + 3] >= 96;
        let mut edge = vec![false; ow * oh];
        for y in 0..oh as i32 {
            for x in 0..ow as i32 {
                if out[(y as usize * ow + x as usize) * 4 + 3] < 96 && (solid(x - 1, y) || solid(x + 1, y) || solid(x, y - 1) || solid(x, y + 1)) {
                    edge[y as usize * ow + x as usize] = true;
                }
            }
        }
        for (i, &e) in edge.iter().enumerate() {
            if e {
                out[i * 4..i * 4 + 4].copy_from_slice(&[(color >> 16) as u8, (color >> 8) as u8, color as u8, 255]);
            }
        }
        Sprite::build(&out, ow, oh, ax + 1, ay + 1, Some(&edge))
    }

    fn build(rgba: &[u8], w: usize, h: usize, ax: i32, ay: i32, edge: Option<&[bool]>) -> Sprite {
        let kind_at = |i: usize| -> u8 {
            match rgba[i * 4 + 3] {
                0 => 255,
                _ if edge.is_some_and(|e| e[i]) => EDGE,
                255 => SOLID,
                _ => BLEND,
            }
        };
        let (mut rows, mut spans, mut px) = (Vec::with_capacity(h + 1), Vec::new(), Vec::new());
        for y in 0..h {
            rows.push(spans.len() as u32);
            let mut x = 0;
            while x < w {
                let kind = kind_at(y * w + x);
                if kind == 255 {
                    x += 1;
                    continue;
                }
                let (start, off) = (x, px.len() as u32);
                while x < w && kind_at(y * w + x) == kind {
                    let p = &rgba[(y * w + x) * 4..(y * w + x) * 4 + 4];
                    let c = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
                    px.push(if kind == BLEND { (p[3] as u32) << 24 | c } else { c });
                    x += 1;
                }
                spans.push(Span { x: start as u16, len: (x - start) as u16, off, kind });
            }
        }
        rows.push(spans.len() as u32);
        Sprite { w: w as i32, h: h as i32, ax, ay, rows, spans, px }
    }

    /// The middle of what is drawn (the bounding box of its pixels), relative to the anchor,
    /// in its own pixels: drawing it at (x - dx * k, y - dy * k) centres it on (x, y).
    pub fn drawn_mid(&self) -> (f32, f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for y in 0..self.h as usize {
            for s in &self.spans[self.rows[y] as usize..self.rows[y + 1] as usize] {
                (x0, x1) = (x0.min(s.x as i32), x1.max(s.x as i32 + s.len as i32));
                (y0, y1) = (y0.min(y as i32), y1.max(y as i32 + 1));
            }
        }
        if x0 > x1 {
            return (0.0, 0.0);
        }
        ((x0 + x1) as f32 / 2.0 - self.ax as f32, (y0 + y1) as f32 / 2.0 - self.ay as f32)
    }

    /// How far right of its anchor the middle of its mass is, in its own pixels: the mean
    /// column of every pixel drawn, outline excepted. A body that leans or holds a weapon out
    /// to one side has its mass off the anchor; drawing it this much further left centres it.
    pub fn mass_x(&self) -> f32 {
        let (mut sum, mut n) = (0.0f64, 0u64);
        for s in self.spans.iter().filter(|s| s.kind != EDGE) {
            sum += s.len as f64 * (s.x as f64 + (s.len as f64 - 1.0) / 2.0);
            n += s.len as u64;
        }
        if n == 0 { 0.0 } else { (sum / n as f64) as f32 - self.ax as f32 }
    }

    /// The same sprite with every pixel's colour multiplied by `tint` (256 = unchanged).
    /// Built once per class and frame, so drawing a tinted character costs what a plain one does.
    pub fn tinted(&self, tint: [u32; 3]) -> Sprite {
        let look = Look { tint, ..Look::PLAIN };
        Sprite {
            w: self.w,
            h: self.h,
            ax: self.ax,
            ay: self.ay,
            rows: self.rows.clone(),
            spans: self.spans.iter().map(|s| Span { x: s.x, len: s.len, off: s.off, kind: s.kind }).collect(),
            px: self.px.iter().map(|&c| (c & 0xFF00_0000) | look.apply(c & 0xFF_FFFF)).collect(),
        }
    }
}

/// Resize straight-alpha RGBA with bilinear filtering, weighting colour by alpha so that
/// transparent pixels do not darken the edges.
pub fn scale_rgba(src: &[u8], sw: usize, sh: usize, scale: f32) -> (Vec<u8>, usize, usize) {
    let (dw, dh) = (((sw as f32 * scale).round() as usize).max(1), ((sh as f32 * scale).round() as usize).max(1));
    if dw == sw && dh == sh {
        return (src.to_vec(), sw, sh);
    }
    let mut out = vec![0u8; dw * dh * 4];
    let at = |x: usize, y: usize| -> [f32; 4] {
        let p = &src[(y.min(sh - 1) * sw + x.min(sw - 1)) * 4..];
        let a = p[3] as f32;
        [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
    };
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) / scale - 0.5).max(0.0);
        let (y0, ty) = (fy as usize, fy.fract());
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) / scale - 0.5).max(0.0);
            let (x0, tx) = (fx as usize, fx.fract());
            let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
            let mut v = [0f32; 4];
            for k in 0..4 {
                v[k] = (p00[k] * (1.0 - tx) + p10[k] * tx) * (1.0 - ty) + (p01[k] * (1.0 - tx) + p11[k] * tx) * ty;
            }
            let o = &mut out[(y * dw + x) * 4..(y * dw + x) * 4 + 4];
            if v[3] > 0.5 {
                o[0] = (v[0] / v[3]).min(255.0) as u8;
                o[1] = (v[1] / v[3]).min(255.0) as u8;
                o[2] = (v[2] / v[3]).min(255.0) as u8;
                o[3] = v[3].min(255.0) as u8;
            }
        }
    }
    (out, dw, dh)
}

/// Resize keeping pixels hard: each output pixel is the nearest source pixel. For pixel art.
pub fn scale_nearest(src: &[u8], sw: usize, sh: usize, scale: f32) -> (Vec<u8>, usize, usize) {
    let (dw, dh) = (((sw as f32 * scale).round() as usize).max(1), ((sh as f32 * scale).round() as usize).max(1));
    if dw == sw && dh == sh {
        return (src.to_vec(), sw, sh);
    }
    let mut out = vec![0u8; dw * dh * 4];
    for y in 0..dh {
        let sy = (y * sh / dh).min(sh - 1);
        for x in 0..dw {
            let sx = (x * sw / dw).min(sw - 1);
            out[(y * dw + x) * 4..(y * dw + x) * 4 + 4].copy_from_slice(&src[(sy * sw + sx) * 4..(sy * sw + sx) * 4 + 4]);
        }
    }
    (out, dw, dh)
}

/// A baked bitmap font: see `tools/bake_font.py` for the file layout.
pub struct Font {
    pub line: i32,
    glyphs: Vec<(u8, u8, u8, i8, i8, u32)>,
    cover: &'static [u8],
}

impl Font {
    pub fn new(data: &'static [u8]) -> Font {
        let mut glyphs: Vec<(u8, u8, u8, i8, i8, u32)> = (0..95)
            .map(|i| {
                let g = &data[2 + i * 9..2 + i * 9 + 9];
                (g[0], g[1], g[2], g[3] as i8, g[4] as i8, u32::from_le_bytes([g[5], g[6], g[7], g[8]]))
            })
            .collect();
        // UX-007: the baked word space (3 px in the small font) let a digit run into the next
        // word ("4.4tiles"). Text sizes get one more pixel of space.
        if data[0] > 14 && data[0] <= 24 {
            glyphs[0].0 = (glyphs[0].0 + 1).max(data[0] * 5 / 18);
        }
        Font { line: data[0] as i32, glyphs, cover: &data[2 + 95 * 9..] }
    }

    pub fn width(&self, s: &str) -> i32 {
        s.bytes().map(|b| self.glyphs[(b.clamp(32, 126) - 32) as usize].0 as i32).sum()
    }
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![0; w * h], wall_base: Vec::new(), wall_px: Vec::new(), walls_on: false, wall_low: Vec::new() }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if (w, h) != (self.w, self.h) {
            (self.w, self.h) = (w, h);
            self.px = vec![0; w * h];
            self.walls_on = false;
        }
    }

    /// Clip a rectangle to the canvas: (x0, y0, x1, y1), or None if nothing is left.
    #[inline]
    fn clip(&self, x: i32, y: i32, w: i32, h: i32) -> Option<(usize, usize, usize, usize)> {
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(self.w as i32), (y + h).min(self.h as i32));
        (x0 < x1 && y0 < y1).then_some((x0 as usize, y0 as usize, x1 as usize, y1 as usize))
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        if let Some((x0, y0, x1, y1)) = self.clip(x, y, w, h) {
            for row in y0..y1 {
                self.px[row * self.w + x0..row * self.w + x1].fill(color);
            }
        }
    }

    /// A translucent rectangle. `alpha` is 0..=256.
    pub fn shade(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: u32) {
        if let Some((x0, y0, x1, y1)) = self.clip(x, y, w, h) {
            for row in y0..y1 {
                for p in &mut self.px[row * self.w + x0..row * self.w + x1] {
                    *p = mix(*p, color, alpha);
                }
            }
        }
    }

    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.fill(x, y, w, 1, color);
        self.fill(x, y + h - 1, w, 1, color);
        self.fill(x, y, 1, h, color);
        self.fill(x + w - 1, y, 1, h, color);
    }

    /// A panel in the house style: dark fill, thin border.
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, fill: u32, border: u32) {
        self.shade(x, y, w, h, fill, 226);
        self.outline(x, y, w, h, border);
    }

    /// A filled circle with a one-pixel soft edge.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, color: u32, alpha: u32) {
        let Some((x0, y0, x1, y1)) = self.clip((cx - r - 1.0) as i32, (cy - r - 1.0) as i32, (2.0 * r + 3.0) as i32, (2.0 * r + 3.0) as i32) else { return };
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let edge = r - (dx * dx + dy * dy).sqrt();
                if edge > -0.5 {
                    let a = if edge >= 0.5 { alpha } else { ((edge + 0.5) * alpha as f32) as u32 };
                    let p = &mut self.px[y * self.w + x];
                    *p = mix(*p, color, a);
                }
            }
        }
    }

    /// A slice of a disc: everything within `r` of the centre and within `half` radians of
    /// the direction `(ux, uy)` (a unit vector). `half` of pi or more is the whole disc.
    #[allow(clippy::too_many_arguments)]
    pub fn sector(&mut self, cx: f32, cy: f32, r: f32, ux: f32, uy: f32, half: f32, color: u32, alpha: u32) {
        let Some((x0, y0, x1, y1)) = self.clip((cx - r - 1.0) as i32, (cy - r - 1.0) as i32, (2.0 * r + 3.0) as i32, (2.0 * r + 3.0) as i32) else { return };
        let cos = half.min(std::f32::consts::PI).cos();
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                if d <= r && dx * ux + dy * uy >= d * cos {
                    let p = &mut self.px[y * self.w + x];
                    *p = mix(*p, color, alpha);
                }
            }
        }
    }

    /// A straight band from one point to another, `thick` pixels wide.
    #[allow(clippy::too_many_arguments)]
    pub fn band(&mut self, ax: f32, ay: f32, bx: f32, by: f32, thick: f32, color: u32, alpha: u32) {
        let (vx, vy) = (bx - ax, by - ay);
        let len = (vx * vx + vy * vy).sqrt().max(0.001);
        let (ux, uy, h) = (vx / len, vy / len, thick * 0.5);
        let (lx, ly) = (ax.min(bx) - h - 1.0, ay.min(by) - h - 1.0);
        let Some((x0, y0, x1, y1)) = self.clip(lx as i32, ly as i32, ((ax - bx).abs() + thick + 3.0) as i32, ((ay - by).abs() + thick + 3.0) as i32) else { return };
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - ay;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - ax;
                let (along, across) = (dx * ux + dy * uy, (dx * uy - dy * ux).abs());
                if along >= 0.0 && along <= len && across <= h {
                    let p = &mut self.px[y * self.w + x];
                    *p = mix(*p, color, alpha);
                }
            }
        }
    }

    /// A circle outline `thick` pixels wide. Only the two arcs of each row are visited, so
    /// a ring that fills the screen costs its outline, not its area.
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, thick: f32, color: u32, alpha: u32) {
        let (inner, outer) = ((r - thick * 0.5).max(0.0), r + thick * 0.5);
        let (y0, y1) = (((cy - outer - 1.0).floor() as i32).max(0), ((cy + outer + 2.0) as i32).min(self.h as i32));
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - cy;
            let reach = (outer + 1.0) * (outer + 1.0) - dy * dy;
            if reach <= 0.0 {
                continue;
            }
            let far = reach.sqrt();
            let hole = (inner - 1.0).max(0.0);
            let near = if dy.abs() < hole { (hole * hole - dy * dy).sqrt() } else { 0.0 };
            for (a, b) in [(cx - far, cx - near), (cx + near, cx + far)] {
                let (xa, xb) = ((a.floor() as i32).max(0), ((b.ceil() as i32) + 1).min(self.w as i32));
                for x in xa..xb {
                    let dx = x as f32 + 0.5 - cx;
                    let d = (dx * dx + dy * dy).sqrt();
                    let edge = (d - inner).min(outer - d);
                    if edge > -0.5 {
                        let cover = if edge >= 0.5 { alpha } else { ((edge + 0.5) * alpha as f32) as u32 };
                        let p = &mut self.px[y as usize * self.w + x as usize];
                        *p = mix(*p, color, cover);
                    }
                }
                if near == 0.0 {
                    break;
                }
            }
        }
    }

    pub fn text(&mut self, font: &Font, x: i32, y: i32, s: &str, color: u32) -> i32 {
        let mut pen = x;
        for b in s.bytes() {
            let (adv, w, h, xo, yo, off) = font.glyphs[(b.clamp(32, 126) - 32) as usize];
            for gy in 0..h as i32 {
                let py = y + yo as i32 + gy;
                if py < 0 || py >= self.h as i32 {
                    continue;
                }
                for gx in 0..w as i32 {
                    let px = pen + xo as i32 + gx;
                    let c = font.cover[off as usize + (gy * w as i32 + gx) as usize] as u32;
                    if c > 0 && px >= 0 && px < self.w as i32 {
                        let p = &mut self.px[py as usize * self.w + px as usize];
                        *p = mix(*p, color, c * 256 / 255);
                    }
                }
            }
            pen += adv as i32;
        }
        pen - x
    }

    /// Text with a dark drop shadow: readable over the world.
    pub fn label(&mut self, font: &Font, x: i32, y: i32, s: &str, color: u32) -> i32 {
        self.text(font, x + 1, y + 1, s, 0x05080C);
        self.text(font, x, y, s, color)
    }

    /// Text with a 1 px black outline all round: names over the world.
    pub fn outlined(&mut self, font: &Font, x: i32, y: i32, s: &str, color: u32) -> i32 {
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            self.text(font, x + dx, y + dy, s, 0x000000);
        }
        self.text(font, x, y, s, color)
    }

    /// Draw a sprite with its anchor at (x, y).
    pub fn blit(&mut self, s: &Sprite, x: i32, y: i32, look: &Look) {
        let (left, top) = (x - s.ax, y - s.ay);
        if left >= self.w as i32 || top >= self.h as i32 || left + s.w <= 0 || top + s.h <= 0 {
            return;
        }
        let plain = look.plain();
        let (cw, ch) = (self.w as i32, self.h as i32);
        for row in (-top).max(0)..s.h.min(ch - top) {
            let line = (top + row) as usize * self.w;
            for span in &s.spans[s.rows[row as usize] as usize..s.rows[row as usize + 1] as usize] {
                let sx = left + span.x as i32;
                let (a, b) = (sx.max(0), (sx + span.len as i32).min(cw));
                if a >= b {
                    continue;
                }
                let src = &s.px[span.off as usize + (a - sx) as usize..span.off as usize + (b - sx) as usize];
                let dst = &mut self.px[line + a as usize..line + b as usize];
                if span.kind == EDGE {
                    for (d, &c) in dst.iter_mut().zip(src) {
                        *d = look.edge_px(*d, c);
                    }
                } else if span.kind == SOLID && plain {
                    dst.copy_from_slice(src);
                } else if span.kind == SOLID {
                    for (d, &c) in dst.iter_mut().zip(src) {
                        *d = mix(*d, look.apply(c), look.alpha);
                    }
                } else if plain {
                    for (d, &c) in dst.iter_mut().zip(src) {
                        *d = mix(*d, c & 0xFFFFFF, (c >> 24) * 256 / 255);
                    }
                } else {
                    for (d, &c) in dst.iter_mut().zip(src) {
                        *d = mix(*d, look.apply(c & 0xFFFFFF), (c >> 24) * look.alpha / 255);
                    }
                }
            }
        }
    }
}

impl Canvas {
    /// Draw a sprite resized by `k` (nearest pixel), its anchor at (x, y). The atlas builds
    /// each sprite at a few fixed sizes and this covers the zoom in between, so zooming
    /// never rebuilds anything.
    pub fn blit_scaled(&mut self, s: &Sprite, x: i32, y: i32, k: f32, look: &Look) {
        if (k - 1.0).abs() < 0.004 {
            return self.blit(s, x, y, look);
        }
        let (dw, dh) = ((s.w as f32 * k).ceil() as i32, (s.h as f32 * k).ceil() as i32);
        let (left, top) = (x - (s.ax as f32 * k).round() as i32, y - (s.ay as f32 * k).round() as i32);
        if left >= self.w as i32 || top >= self.h as i32 || left + dw <= 0 || top + dh <= 0 {
            return;
        }
        let inv = 1.0 / k;
        let plain = look.plain();
        let (cw, ch) = (self.w as i32, self.h as i32);
        for row in (-top).max(0)..dh.min(ch - top) {
            let sr = (((row as f32 + 0.5) * inv) as i32).min(s.h - 1);
            let line = (top + row) as usize * self.w;
            for span in &s.spans[s.rows[sr as usize] as usize..s.rows[sr as usize + 1] as usize] {
                let x0 = left + (span.x as f32 * k).round() as i32;
                let x1 = left + ((span.x + span.len) as f32 * k).round() as i32;
                for dx in x0.max(0)..x1.min(cw) {
                    let i = ((((dx - left) as f32 + 0.5) * inv) as i32 - span.x as i32).clamp(0, span.len as i32 - 1);
                    let c = s.px[span.off as usize + i as usize];
                    let d = &mut self.px[line + dx as usize];
                    if span.kind == EDGE {
                        *d = look.edge_px(*d, c);
                        continue;
                    }
                    *d = match (span.kind == SOLID, plain) {
                        (true, true) => c,
                        (true, false) => mix(*d, look.apply(c), look.alpha),
                        (false, true) => mix(*d, c & 0xFFFFFF, (c >> 24) * 256 / 255),
                        (false, false) => mix(*d, look.apply(c & 0xFFFFFF), (c >> 24) * look.alpha / 255),
                    };
                }
            }
        }
    }
}

/// Texels across one ground tile, and its log2.
pub const GROUND_TEX: usize = 64;
pub const GROUND_TEX_BITS: u32 = 6;
/// Ground textures are `GROUND_PERIOD` texels square, eight tiles, and laid over the world
/// continuously, so they have no seams at tile edges.
pub const GROUND_PERIOD: usize = 512;
pub const GROUND_PERIOD_BITS: u32 = 9;
/// Tile kinds that keep hard edges instead of blending into their neighbours: walls and floors.
pub const GROUND_HARD: [u8; 2] = [10, 11];

/// The ground as a rotated tile map: what tile is where, one `GROUND_PERIOD` square texture
/// for each kind of tile, and a warp field that makes the edges between kinds wander.
pub struct Ground<'a> {
    /// The tiles of the place being drawn, `side` wide, whose top-left is map tile `origin`
    /// (each place keeps its own grid: ARCHITECTURE-SPEC.md 4b stage C1).
    pub tiles: &'a [u8],
    pub side: i32,
    pub origin: (i32, i32),
    pub texels: &'a [Vec<u32>],
    /// `GROUND_PERIOD` squared offsets: x in the low byte, y in the next, each biased by 128.
    pub warp: &'a [u32],
    /// Shifts water texels over time, so the sea moves.
    pub drift: i32,
    /// The part of the map that exists for this player, in tiles (x0, y0, x1, y1), and the
    /// kind of tile drawn everywhere outside it.
    pub bounds: (i32, i32, i32, i32),
    pub outside: u8,
}

/// The four ground textures around one tile corner, ready to sample (see `Ground::quad`).
struct Quad<'a> {
    tex: [&'a [u32]; 4],
    drift: [(i32, i32); 4],
    mode: u8,
}

/// `x.floor() as i32` without the library call: on x86-64 without SSE4.1 `f32::floor` is a
/// call into libm, and the wall pass made one per pixel (PERF-001). Same result for any
/// value inside the i32 range.
#[inline(always)]
fn floor_i32(x: f32) -> i32 {
    let i = x as i32;
    if (i as f32) > x { i - 1 } else { i }
}

impl Ground<'_> {
    #[inline]
    fn kind(&self, tx: i32, ty: i32) -> usize {
        let (x0, y0, x1, y1) = self.bounds;
        if tx < x0 || ty < y0 || tx >= x1 || ty >= y1 {
            return self.outside as usize;
        }
        let (dx, dy) = (tx - self.origin.0, ty - self.origin.1);
        if dx < 0 || dy < 0 || dx >= self.side {
            return self.outside as usize;
        }
        self.tiles.get((dy * self.side + dx) as usize).map_or(self.outside as usize, |&t| t as usize)
    }

    #[inline]
    fn texel(&self, kind: usize, tu: i32, tv: i32) -> u32 {
        let m = GROUND_PERIOD as i32 - 1;
        let (su, sv) = if kind <= 1 { (tu + self.drift, tv + self.drift / 2) } else { (tu, tv) };
        self.texels[kind % self.texels.len()][((sv & m) << GROUND_PERIOD_BITS | (su & m)) as usize]
    }

    /// The kinds of the four tiles whose centres surround texel (tu, tv), and how to mix
    /// them: 0 all the same, 1 a hard edge (walls, floors), 2 blended.
    #[inline]
    fn corners(&self, bx: i32, by: i32) -> ([usize; 4], u8) {
        let k = [self.kind(bx, by), self.kind(bx + 1, by), self.kind(bx, by + 1), self.kind(bx + 1, by + 1)];
        let mode = if k[0] == k[1] && k[0] == k[2] && k[0] == k[3] {
            0
        } else if k.iter().any(|&x| GROUND_HARD.contains(&(x as u8))) {
            1
        } else {
            2
        };
        (k, mode)
    }

    /// The colour at texel (tu, tv) of the world. Inside a tile whose neighbours are all
    /// the same kind it is that kind's texture; near an edge the kinds of the four nearest
    /// tile centres are mixed, with the mix sharpened and pushed about by the warp field so
    /// the border is a clean wandering line rather than a blur or a staircase.
    #[inline]
    pub fn color(&self, tu: i32, tv: i32) -> u32 {
        let half = GROUND_TEX as i32 / 2;
        let (bx, by) = ((tu - half) >> GROUND_TEX_BITS, (tv - half) >> GROUND_TEX_BITS);
        let (k, mode) = self.corners(bx, by);
        self.mixed(tu, tv, &k, mode)
    }

    /// `corners`, made ready for drawing a run of pixels: the four textures themselves and
    /// each one's water drift, so a pixel costs one lookup and no division (PERF-001).
    #[inline]
    fn quad(&self, bx: i32, by: i32) -> Quad<'_> {
        let (k, mode) = self.corners(bx, by);
        let n = self.texels.len();
        let one = |kind: usize| -> (&[u32], (i32, i32)) {
            let drift = if kind <= 1 { (self.drift, self.drift / 2) } else { (0, 0) };
            (&self.texels[kind % n][..], drift)
        };
        let q = [one(k[0]), one(k[1]), one(k[2]), one(k[3])];
        Quad { tex: [q[0].0, q[1].0, q[2].0, q[3].0], drift: [q[0].1, q[1].1, q[2].1, q[3].1], mode }
    }

    /// The same colour as `mixed` with the same corners, from a `Quad`.
    #[inline(always)]
    fn mixed_quad(&self, tu: i32, tv: i32, q: &Quad) -> u32 {
        let m = GROUND_PERIOD as i32 - 1;
        let at = |i: usize| {
            let (du, dv) = q.drift[i];
            q.tex[i][(((tv + dv) & m) << GROUND_PERIOD_BITS | ((tu + du) & m)) as usize]
        };
        if q.mode == 0 {
            return at(0);
        }
        let half = GROUND_TEX as i32 / 2;
        let (hu, hv) = (tu - half, tv - half);
        if q.mode == 1 {
            let (fx, fy) = ((hu & (GROUND_TEX as i32 - 1)) >= half, (hv & (GROUND_TEX as i32 - 1)) >= half);
            return at(fx as usize + 2 * fy as usize);
        }
        let w = self.warp[((tv & m) << GROUND_PERIOD_BITS | (tu & m)) as usize];
        let (wx, wy) = ((w & 255) as i32 - 128, (w >> 8 & 255) as i32 - 128);
        let mask = GROUND_TEX as i32 - 1;
        let sharp = |f: i32| ((f - half) * 2 + half).clamp(0, GROUND_TEX as i32);
        let (fx, fy) = (sharp((hu & mask) + wx), sharp((hv & mask) + wy));
        let n = GROUND_TEX as i32;
        let wt = [(n - fx) * (n - fy), fx * (n - fy), (n - fx) * fy, fx * fy];
        let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
        for (i, &wi) in wt.iter().enumerate() {
            if wi == 0 {
                continue;
            }
            let c = at(i);
            r += (c >> 16 & 255) as i32 * wi;
            g += (c >> 8 & 255) as i32 * wi;
            b += (c & 255) as i32 * wi;
        }
        let sh = 2 * GROUND_TEX_BITS;
        ((r >> sh) as u32) << 16 | ((g >> sh) as u32) << 8 | (b >> sh) as u32
    }

    #[inline]
    fn mixed(&self, tu: i32, tv: i32, k: &[usize; 4], mode: u8) -> u32 {
        if mode == 0 {
            return self.texel(k[0], tu, tv);
        }
        let half = GROUND_TEX as i32 / 2;
        let (hu, hv) = (tu - half, tv - half);
        if mode == 1 {
            // Hard: whichever of the four tiles the texel is in.
            let (fx, fy) = ((hu & (GROUND_TEX as i32 - 1)) >= half, (hv & (GROUND_TEX as i32 - 1)) >= half);
            return self.texel(k[fx as usize + 2 * fy as usize], tu, tv);
        }
        let m = GROUND_PERIOD as i32 - 1;
        let w = self.warp[((tv & m) << GROUND_PERIOD_BITS | (tu & m)) as usize];
        let (wx, wy) = ((w & 255) as i32 - 128, (w >> 8 & 255) as i32 - 128);
        let mask = GROUND_TEX as i32 - 1;
        let sharp = |f: i32| ((f - half) * 2 + half).clamp(0, GROUND_TEX as i32);
        let (fx, fy) = (sharp((hu & mask) + wx), sharp((hv & mask) + wy));
        let n = GROUND_TEX as i32;
        let wt = [(n - fx) * (n - fy), fx * (n - fy), (n - fx) * fy, fx * fy];
        let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
        for i in 0..4 {
            if wt[i] == 0 {
                continue;
            }
            let c = self.texel(k[i], tu, tv);
            r += (c >> 16 & 255) as i32 * wt[i];
            g += (c >> 8 & 255) as i32 * wt[i];
            b += (c & 255) as i32 * wt[i];
        }
        let sh = 2 * GROUND_TEX_BITS;
        ((r >> sh) as u32) << 16 | ((g >> sh) as u32) << 8 | (b >> sh) as u32
    }
}

impl Canvas {
    /// Draw a square RGBA picture (`n` x `n`, bytes R,G,B,A) centred on (`cx`, `cy`), turned
    /// by `angle` radians, at `alpha` (0..=256). Every pixel is sampled back from the picture
    /// (bilinear), so it turns smoothly at any angle: the main menu's portal.
    pub fn blit_turned(&mut self, rgba: &[u8], n: usize, cx: i32, cy: i32, angle: f32, alpha: u32) {
        let (sin, cos) = angle.sin_cos();
        let half = n as f32 / 2.0;
        let r = (half * 1.42).ceil() as i32;
        let at = |x: i32, y: i32| -> [f32; 4] {
            if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                return [0.0; 4];
            }
            let i = (y as usize * n + x as usize) * 4;
            let a = rgba[i + 3] as f32;
            [rgba[i] as f32 * a, rgba[i + 1] as f32 * a, rgba[i + 2] as f32 * a, a]
        };
        for dy in -r..=r {
            let y = cy + dy;
            if y < 0 || y >= self.h as i32 {
                continue;
            }
            for dx in -r..=r {
                let x = cx + dx;
                if x < 0 || x >= self.w as i32 {
                    continue;
                }
                let (fx, fy) = (dx as f32 + 0.5, dy as f32 + 0.5);
                let u = fx * cos + fy * sin + half - 0.5;
                let v = -fx * sin + fy * cos + half - 0.5;
                if u < -1.0 || v < -1.0 || u > n as f32 || v > n as f32 {
                    continue;
                }
                let (x0, y0) = (u.floor() as i32, v.floor() as i32);
                let (tx, ty) = (u - x0 as f32, v - y0 as f32);
                let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                let mut c = [0f32; 4];
                for k in 0..4 {
                    c[k] = (p00[k] * (1.0 - tx) + p10[k] * tx) * (1.0 - ty) + (p01[k] * (1.0 - tx) + p11[k] * tx) * ty;
                }
                if c[3] < 1.0 {
                    continue;
                }
                let col = ((c[0] / c[3]) as u32).min(255) << 16 | ((c[1] / c[3]) as u32).min(255) << 8 | ((c[2] / c[3]) as u32).min(255);
                let a = (c[3] as u32 * alpha / 255).min(256);
                let i = y as usize * self.w + x as usize;
                self.px[i] = mix(self.px[i], col, a);
            }
        }
    }

    /// Fill a `w` pixel wide strip of the canvas with the ground, seen from a camera at world
    /// position (`cx`, `cy`) turned by the angle whose cosine and sine are given, with
    /// `tile` pixels to a tile and the camera at screen point (`ox`, `oy`).
    ///
    /// Every pixel is mapped back to a texel, so any rotation costs the same as none. Rows
    /// are shared out over the machine's cores.
    #[allow(clippy::too_many_arguments)]
    pub fn ground(&mut self, g: &Ground, w: usize, cx: f32, cy: f32, cos: f32, sin: f32, tile: f32, ox: f32, oy: f32) {
        let w = w.min(self.w);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        let band = self.h.div_ceil(threads).max(1);
        let stride = self.w;
        // World position in texels, 16.16 fixed point, as a function of the pixel.
        let t = GROUND_TEX as f32;
        let k = t * 65536.0 / tile;
        let (dux, dvx) = ((cos * k) as i64, (sin * k) as i64);
        let (u0, v0) = ((cx as f64 * t as f64 * 65536.0) as i64, (cy as f64 * t as f64 * 65536.0) as i64);
        std::thread::scope(|scope| {
            for (b, rows) in self.px.chunks_mut(stride * band).enumerate() {
                scope.spawn(move || {
                    for (r, row) in rows.chunks_mut(stride).enumerate() {
                        let dy = (b * band + r) as f32 + 0.5 - oy;
                        let dx = 0.5 - ox;
                        let mut u = u0 + (dx * cos * k) as i64 + (dy * -sin * k) as i64;
                        let mut v = v0 + (dx * sin * k) as i64 + (dy * cos * k) as i64;
                        // The four corner kinds change only every few dozen pixels: keep them.
                        let half = GROUND_TEX as i32 / 2;
                        let mut at = (i32::MIN, i32::MIN);
                        let mut quad = g.quad(0, 0);
                        for p in &mut row[..w] {
                            let (tu, tv) = ((u >> 16) as i32, (v >> 16) as i32);
                            let b = ((tu - half) >> GROUND_TEX_BITS, (tv - half) >> GROUND_TEX_BITS);
                            if b != at {
                                at = b;
                                quad = g.quad(b.0, b.1);
                            }
                            *p = g.mixed_quad(tu, tv, &quad);
                            u += dux;
                            v += dvx;
                        }
                    }
                });
            }
        });
    }
}

/// How the sides of raised walls look: a `GROUND_PERIOD` square texture laid along each face,
/// and how tall the walls stand, in tiles.
pub struct WallLook<'a> {
    pub side: &'a [u32],
    pub height: f32,
}

impl Canvas {
    /// Raise every wall tile of the ground into a block: its top lifted `height` tiles up the
    /// screen and its sides, the ones turned towards the camera, filling the gap below. Call
    /// it right after `ground` with the same camera.
    ///
    /// It works per pixel, so it holds at any turn and walls hide each other correctly: a
    /// point `h` pixels up a wall shows on screen `h` pixels above the ground point it stands
    /// on, so the pixel at row y shows the wall surface over the lowest ground row j in
    /// y..=y+H that is wall (H the wall's height in pixels). j = y+H is the top; anything
    /// lower is a side, h = j-y pixels up it.
    #[allow(clippy::too_many_arguments)]
    pub fn walls(&mut self, g: &Ground, look: &WallLook, w: usize, cx: f32, cy: f32, cos: f32, sin: f32, tile: f32, ox: f32, oy: f32) {
        use lw_shared::terrain::WALL;
        let w = w.min(self.w);
        self.walls_on = false;
        let hp = (look.height * tile).round().max(1.0) as usize;
        let rows = self.h + hp;
        if w == 0 || rows >= i16::MAX as usize {
            return;
        }
        // Any wall near the camera at all? Most of the world has none.
        let reach = ((w as f32).hypot(rows as f32) / tile).ceil() as i32 + 2;
        let (tcx, tcy) = (cx.floor() as i32, cy.floor() as i32);
        let any = (tcy - reach..=tcy + reach).any(|ty| (tcx - reach..=tcx + reach).any(|tx| g.kind(tx, ty) == WALL as usize));
        if !any {
            return;
        }
        let t = GROUND_TEX as f32;
        // Pixel to world, in texels: (u, v) = (u0, v0) + px * (ux, vx) + py * (uy, vy).
        let (ux, vx, uy, vy) = (cos * t / tile, sin * t / tile, -sin * t / tile, cos * t / tile);
        let (u0, v0) = (cx * t - (ox - 0.5) * ux - (oy - 0.5) * uy, cy * t - (ox - 0.5) * vx - (oy - 0.5) * vy);
        let world = move |x: f32, y: f32| (u0 + x * ux + y * uy, v0 + x * vx + y * vy);
        let tile_of = |u: f32, v: f32| (floor_i32(u) >> GROUND_TEX_BITS, floor_i32(v) >> GROUND_TEX_BITS);
        // The same mapping in 16.16 fixed point, as `ground` uses it.
        let fk = t * 65536.0 / tile;
        let (dux, dvx) = ((cos * fk) as i64, (sin * fk) as i64);
        let (fu0, fv0) = ((cx as f64 * t as f64 * 65536.0) as i64, (cy as f64 * t as f64 * 65536.0) as i64);

        // Which ground pixels, down to H rows below the canvas, are wall; then for each the
        // lowest wall row at or above it in its column.
        let mut low = std::mem::take(&mut self.wall_low);
        low.clear();
        low.resize(w * rows, -1);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        let band = rows.div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            for (b, chunk) in low.chunks_mut(w * band).enumerate() {
                scope.spawn(move || {
                    for (r, row) in chunk.chunks_mut(w).enumerate() {
                        let yi = b * band + r;
                        // Stepped in 16.16 fixed point exactly as `ground` steps, so the wall
                        // mask lines up with the ground's own tiles and a pixel costs integer
                        // adds only (PERF-001: float floors here were a fifth of a frame).
                        let dy = yi as f32 + 0.5 - oy;
                        let dx = 0.5 - ox;
                        let mut u = fu0 + (dx * cos * fk) as i64 + (dy * -sin * fk) as i64;
                        let mut v = fv0 + (dx * sin * fk) as i64 + (dy * cos * fk) as i64;
                        let shift = 16 + GROUND_TEX_BITS;
                        let mut at = (i64::MIN, i64::MIN);
                        let mut wall = false;
                        for cell in row.iter_mut() {
                            let tile = (u >> shift, v >> shift);
                            if tile != at {
                                at = tile;
                                wall = g.kind(tile.0 as i32, tile.1 as i32) == WALL as usize;
                            }
                            if wall {
                                *cell = yi as i16;
                            }
                            u += dux;
                            v += dvx;
                        }
                    }
                });
            }
        });
        // Down each column, carry the last wall row. Columns are shared out over the cores.
        {
            let cols = w.div_ceil(threads).max(1);
            let shared = SharedRows(low.as_mut_ptr());
            std::thread::scope(|scope| {
                for c0 in (0..w).step_by(cols) {
                    let shared = &shared;
                    scope.spawn(move || {
                        let c1 = (c0 + cols).min(w);
                        for y in 1..rows {
                            for x in c0..c1 {
                                // SAFETY: each thread touches only its own columns, and every
                                // index is inside `low` (y < rows, x < w).
                                unsafe {
                                    let p = shared.0.add(y * w + x);
                                    if *p < 0 {
                                        *p = *shared.0.add((y - 1) * w + x);
                                    }
                                }
                            }
                        }
                    });
                }
            });
        }

        let n = self.w * self.h;
        if self.wall_base.len() != n {
            self.wall_base = vec![NO_WALL; n];
            self.wall_px = vec![0; n];
        }
        let stride = self.w;
        let band = self.h.div_ceil(threads).max(1);
        let owned = low;
        let low = &owned[..];
        let mask = |x: usize, y: usize| y < rows && (low[y * w + x] as i32) == y as i32;
        let side = look.side;
        let per_px = t / tile;
        let m = GROUND_PERIOD as i32 - 1;
        let top_tex = |u: f32, v: f32| g.texel(WALL as usize, floor_i32(u), floor_i32(v));
        let side_tex = |s: i32, h: i32| side[((h & m) << GROUND_PERIOD_BITS | (s & m)) as usize];
        std::thread::scope(|scope| {
            let parts = self.px.chunks_mut(stride * band).zip(self.wall_base.chunks_mut(stride * band)).zip(self.wall_px.chunks_mut(stride * band));
            for (b, ((px, base), wpx)) in parts.enumerate() {
                scope.spawn(move || {
                    for r in 0..px.len() / stride {
                        let y = b * band + r;
                        let line = r * stride;
                        for x in 0..stride {
                            base[line + x] = NO_WALL;
                            if x >= w {
                                continue;
                            }
                            let j = low[(y + hp) * w + x];
                            if (j as i32) < y as i32 {
                                continue;
                            }
                            let j = j as usize;
                            let h = j - y;
                            let color = if h == hp {
                                // The top, with a pale lip along its outer edge.
                                let (u, v) = world(x as f32, j as f32);
                                let c = top_tex(u, v);
                                let edge = |dx: i32, dy: i32| {
                                    let (xx, yy) = (x as i32 + dx, j as i32 + dy);
                                    xx >= 0 && (xx as usize) < w && yy >= 0 && !mask(xx as usize, yy as usize)
                                };
                                if edge(0, 1) || edge(0, -1) || edge(1, 0) || edge(-1, 0) {
                                    mix(c, 0xE8E0CC, 120)
                                } else if edge(0, 2) || edge(2, 0) || edge(-2, 0) {
                                    mix(c, 0x000000, 70)
                                } else {
                                    c
                                }
                            } else {
                                // A side: find which face of the tile the view passed through.
                                let (u, v) = world(x as f32, j as f32);
                                let (u1, v1) = world(x as f32, j as f32 + 1.0);
                                let (a, b2) = (tile_of(u, v), tile_of(u1, v1));
                                let (nx, ny) = (b2.0 - a.0, b2.1 - a.1);
                                let across_x = nx != 0 && (ny == 0 || (u1 - u).abs() >= (v1 - v).abs());
                                let (s, nxf, nyf) = if across_x { (floor_i32(v), nx.signum() as f32, 0.0) } else { (floor_i32(u), 0.0, ny.signum() as f32) };
                                // Light from the upper left of the screen.
                                let sx = nxf * cos + nyf * sin;
                                // Where, between this row and the next, the floor really
                                // leaves the wall (UX-132): the face's texture is laid from
                                // that exact line, not the whole pixel row. A turned face's
                                // foot steps a pixel at a time; laid from the row, its whole
                                // texture jumped with each step and slid as the camera turned.
                                let mut lo = 0.0f32;
                                let mut hi = 1.0f32;
                                for _ in 0..4 {
                                    let mid = (lo + hi) * 0.5;
                                    let (mu, mv) = world(x as f32, j as f32 + mid);
                                    if tile_of(mu, mv) == a { lo = mid } else { hi = mid }
                                }
                                let hc = h as f32 + (lo + hi) * 0.5 - 0.5;
                                let up = ((hp as f32 - hc) * per_px) as i32;
                                let c = side_tex(s, up);
                                let mut k = 232.0 - sx * 40.0;
                                // Darker towards the foot, a crisp line at the very bottom.
                                let rise = hc.max(0.0) / hp as f32;
                                k *= 0.72 + 0.28 * rise.min(0.35) / 0.35;
                                let c = mix(0x000000, c, k.clamp(0.0, 256.0) as u32);
                                if h == 0 { mix(c, 0x000000, 140) } else if h + 1 == hp { mix(c, 0xFFFFFF, 50) } else { c }
                            };
                            px[line + x] = color;
                            base[line + x] = j as i16;
                            wpx[line + x] = color;
                        }
                    }
                });
            }
        });
        // UX-132: smooth the walls' outline while the camera is turned. A turned square's
        // edges step a whole pixel at a time, and as the camera turns those steps run along
        // small blocks (the hideout's pillars) so they seemed to jump (Austin 2026-12-18).
        // Each pixel on the outline is mixed between wall and floor by how much of it the
        // wall covers (four samples). Square to the screen there are no steps: left crisp.
        let square = cos.abs() < 1e-4 || sin.abs() < 1e-4;
        if !square {
            // Covered if the floor is wall anywhere from this point to `hp` rows below: walk
            // the tiles that stretch of floor crosses, in order (a grid walk, exact). Sampling
            // a few points missed the short runs through a turned pillar's corners and cut
            // notches out of its sides that flickered as the camera turned.
            let gt = GROUND_TEX as f32;
            let walled = |fx: f32, fy: f32| {
                let (u0, v0) = world(fx, fy);
                let (u1, v1) = world(fx, fy + hp as f32);
                let (x0, y0, x1, y1) = (u0 / gt, v0 / gt, u1 / gt, v1 / gt);
                let (mut tx, mut ty) = (x0.floor() as i32, y0.floor() as i32);
                let (ex, ey) = (x1.floor() as i32, y1.floor() as i32);
                let (dx, dy) = (x1 - x0, y1 - y0);
                let (sx, sy) = (if dx > 0.0 { 1 } else { -1 }, if dy > 0.0 { 1 } else { -1 });
                let next = |p: f32, t: i32, d: f32, s: i32| if d == 0.0 { f32::INFINITY } else { ((t + (s > 0) as i32) as f32 - p) / d };
                let (mut mx, mut my) = (next(x0, tx, dx, sx), next(y0, ty, dy, sy));
                let (stx, sty) = (if dx == 0.0 { f32::INFINITY } else { (1.0 / dx).abs() }, if dy == 0.0 { f32::INFINITY } else { (1.0 / dy).abs() });
                for _ in 0..16 {
                    if g.kind(tx, ty) == WALL as usize {
                        return true;
                    }
                    if (tx, ty) == (ex, ey) {
                        return false;
                    }
                    if mx < my {
                        if mx > 1.0 { return false; }
                        tx += sx;
                        mx += stx;
                    } else {
                        if my > 1.0 { return false; }
                        ty += sy;
                        my += sty;
                    }
                }
                false
            };
            let (wn, hn) = (w as i32, self.h as i32);
            let (px, base) = (&self.px, &self.wall_base);
            let at = move |x: i32, y: i32| y as usize * stride + x as usize;
            let band = (hn as usize).div_ceil(threads).max(1) as i32;
            // Each row's walled span (first and last wall pixel), so open floor is skipped.
            let spans: Vec<(i32, i32)> = (0..hn)
                .map(|y| {
                    let row = &base[y as usize * stride..y as usize * stride + w];
                    match (row.iter().position(|&b| b != NO_WALL), row.iter().rposition(|&b| b != NO_WALL)) {
                        (Some(a), Some(b)) => (a as i32, b as i32),
                        _ => (i32::MAX, i32::MIN),
                    }
                })
                .collect();
            let spans = &spans;
            let fixes: Vec<(usize, u32)> = std::thread::scope(|scope| {
                let jobs: Vec<_> = (0..hn)
                    .step_by(band as usize)
                    .map(|y0| {
                        let walled = &walled;
                        scope.spawn(move || {
                            let mut out = Vec::new();
                            for y in y0..(y0 + band).min(hn) {
                                let near = |r: i32| spans.get(r as usize).copied().unwrap_or((i32::MAX, i32::MIN));
                                let (a, b) = [near(y - 1), near(y), near(y + 1)].iter().fold((i32::MAX, i32::MIN), |m, s| (m.0.min(s.0), m.1.max(s.1)));
                                if a > b {
                                    continue;
                                }
                                for x in (a - 1).max(0)..=(b + 1).min(wn - 1) {
                                    let inside = base[at(x, y)] != NO_WALL;
                                    let mut other = None;
                                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                        let (nx, ny) = (x + dx, y + dy);
                                        if nx >= 0 && ny >= 0 && nx < wn && ny < hn && (base[at(nx, ny)] != NO_WALL) != inside {
                                            other = Some(px[at(nx, ny)]);
                                            break;
                                        }
                                    }
                                    let Some(other) = other else { continue };
                                    let (fx, fy) = (x as f32, y as f32);
                                    let n = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)].iter().filter(|&&(dx, dy)| walled(fx + dx, fy + dy)).count() as u32;
                                    let own = px[at(x, y)];
                                    let (floor, wall) = if inside { (other, own) } else { (own, other) };
                                    let k = n * 64;
                                    if (inside && k < 256) || (!inside && k > 0) {
                                        out.push((at(x, y), mix(floor, wall, k)));
                                    }
                                }
                            }
                            out
                        })
                    })
                    .collect();
                jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
            });
            for (i, c) in fixes {
                self.px[i] = c;
                if self.wall_base[i] != NO_WALL {
                    self.wall_px[i] = c;
                }
            }
        }
        self.walls_on = true;
        self.wall_low = owned;
    }

    /// Lay the walls drawn this frame back over the rectangle, wherever they stand in front
    /// of a thing whose foot is at screen row `foot`, at `alpha` (0..=256). Draw things back
    /// to front and call this after each, and walls hide what is behind them.
    pub fn occlude(&mut self, x: i32, y: i32, w: i32, h: i32, foot: i32, alpha: u32) {
        if !self.walls_on || alpha == 0 {
            return;
        }
        let Some((x0, y0, x1, y1)) = self.clip(x, y, w, h) else { return };
        let foot = foot.clamp(i16::MIN as i32 + 1, i16::MAX as i32) as i16;
        for yy in y0..y1 {
            let line = yy * self.w;
            for i in line + x0..line + x1 {
                if self.wall_base[i] > foot {
                    self.px[i] = if alpha >= 256 { self.wall_px[i] } else { mix(self.px[i], self.wall_px[i], alpha) };
                }
            }
        }
    }
}

/// A pointer into a buffer whose disjoint parts several threads fill at once.
struct SharedRows(*mut i16);
// SAFETY: only used where each thread writes a disjoint set of indices.
unsafe impl Sync for SharedRows {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_i32_matches_floor() {
        let mut x = -70000.0f32;
        while x < 70000.0 {
            for f in [x, x + 0.25, x + 0.5, x + 0.999, -x - 0.001] {
                assert_eq!(floor_i32(f), f.floor() as i32, "{f}");
            }
            x += 13.37;
        }
        for f in [0.0, -0.0, -1e-9, 1e-9, -0.5, 0.5, -1.0, 1.0] {
            assert_eq!(floor_i32(f), f.floor() as i32, "{f}");
        }
    }

    /// The ground pass draws through `quad`/`mixed_quad`; they must give the very colour
    /// `corners`/`mixed` (still used by the editors) give, for every mode and water drift.
    #[test]
    fn quad_matches_mixed() {
        let mut seed = 0x1234_5678u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let area = GROUND_PERIOD * GROUND_PERIOD;
        let texels: Vec<Vec<u32>> = (0..13).map(|_| (0..area).map(|_| next() & 0xFFFFFF).collect()).collect();
        let warp: Vec<u32> = (0..area).map(|_| next() & 0xFFFF).collect();
        let side = 24;
        let tiles: Vec<u8> = (0..side * side).map(|i| if i % 7 == 0 { 10 } else { (next() % 14) as u8 }).collect();
        for drift in [0, 37, -5] {
            let g = Ground { tiles: &tiles, side: side as i32, origin: (-3, -2), texels: &texels, warp: &warp, drift, bounds: (-4, -4, 20, 20), outside: 1 };
            for _ in 0..200_000 {
                let (tu, tv) = ((next() % 2000) as i32 - 400, (next() % 2000) as i32 - 400);
                let half = GROUND_TEX as i32 / 2;
                let (bx, by) = ((tu - half) >> GROUND_TEX_BITS, (tv - half) >> GROUND_TEX_BITS);
                let (k, mode) = g.corners(bx, by);
                assert_eq!(g.mixed_quad(tu, tv, &g.quad(bx, by)), g.mixed(tu, tv, &k, mode), "{tu},{tv}");
            }
        }
    }
}
