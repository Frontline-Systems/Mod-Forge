//! A tiny anti-aliased compositor: rounded rectangles, stroked icon paths, a filled logo and text masks onto a premultiplied RGBA canvas.
//! Pure Rust so it is testable anywhere. The runtime supplies text masks (GDI) and presents the canvas with per-pixel alpha, so only the
//! menu's own shapes are opaque and the game stays fully visible everywhere else. No pixel outside a shape is ever painted black.
use crate::icons::{self, Sub};
use crate::view::{Align, Cmd, Frame, Rgb};

pub struct Canvas { pub w: i32, pub h: i32, /// Premultiplied RGBA, row-major, 4 bytes per pixel.
    pub px: Vec<u8> }

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas { Canvas { w, h, px: vec![0; (w.max(0) * h.max(0) * 4) as usize] } }
    /// Source-over of `c` with opacity `a` in 0..=1 (already multiplied by coverage).
    #[inline] pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 { return; }
        let a = a.min(1.0);
        let i = ((y * self.w + x) * 4) as usize;
        let inv = 1.0 - a;
        let p = &mut self.px[i..i + 4];
        p[0] = (c.0 as f32 * a + p[0] as f32 * inv).round().min(255.0) as u8;
        p[1] = (c.1 as f32 * a + p[1] as f32 * inv).round().min(255.0) as u8;
        p[2] = (c.2 as f32 * a + p[2] as f32 * inv).round().min(255.0) as u8;
        p[3] = (255.0 * a + p[3] as f32 * inv).round().min(255.0) as u8;
    }
    pub fn alpha_at(&self, x: i32, y: i32) -> u8 { self.px[((y * self.w + x) * 4 + 3) as usize] }

    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, alpha: f32) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
        for py in (y.floor() as i32)..(((y + h).ceil() as i32) + 1) { for px in (x.floor() as i32)..(((x + w).ceil() as i32) + 1) {
            let (qx, qy) = (((px as f32 + 0.5) - cx).abs() - (hx - r), ((py as f32 + 0.5) - cy).abs() - (hy - r));
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 { self.blend(px, py, c, cov * alpha); }
        } }
    }

    /// Stroke polylines (already in canvas pixels) with round caps and joins.
    pub fn stroke(&mut self, subs: &[Vec<(f32, f32)>], closed: &[bool], width: f32, c: Rgb, alpha: f32) {
        let hw = width / 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for s in subs { for &(x, y) in s { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } }
        if x0 > x1 { return; }
        let mut segs: Vec<((f32, f32), (f32, f32))> = vec![];
        for (s, &cl) in subs.iter().zip(closed) {
            if s.len() == 1 { segs.push((s[0], s[0])); }
            for w in s.windows(2) { segs.push((w[0], w[1])); }
            if cl && s.len() > 2 { segs.push((*s.last().unwrap(), s[0])); }
        }
        for py in ((y0 - hw - 1.0).floor() as i32)..=((y1 + hw + 1.0).ceil() as i32) { for px in ((x0 - hw - 1.0).floor() as i32)..=((x1 + hw + 1.0).ceil() as i32) {
            let p = (px as f32 + 0.5, py as f32 + 0.5);
            let mut best = f32::MAX;
            for &(a, b) in &segs {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l2 = dx * dx + dy * dy;
                let t = if l2 == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) };
                let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
                best = best.min(qx * qx + qy * qy);
            }
            let cov = (hw + 0.5 - best.sqrt()).clamp(0.0, 1.0);
            if cov > 0.0 { self.blend(px, py, c, cov * alpha); }
        } }
    }

    /// Even-odd fill with 4x4 supersampling.
    pub fn fill_polygon(&mut self, subs: &[Vec<(f32, f32)>], c: Rgb, alpha: f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for s in subs { for &(x, y) in s { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } }
        if x0 > x1 { return; }
        let inside = |x: f32, y: f32| { let mut n = 0; for s in subs { let m = s.len(); for i in 0..m { let (a, b) = (s[i], s[(i + 1) % m]); if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { n += 1; } } } n % 2 == 1 };
        for py in (y0.floor() as i32)..=(y1.ceil() as i32) { for px in (x0.floor() as i32)..=(x1.ceil() as i32) {
            let mut hit = 0;
            for sy in 0..4 { for sx in 0..4 { if inside(px as f32 + (sx as f32 + 0.5) / 4.0, py as f32 + (sy as f32 + 0.5) / 4.0) { hit += 1; } } }
            if hit > 0 { self.blend(px, py, c, hit as f32 / 16.0 * alpha); }
        } }
    }

    pub fn blend_mask(&mut self, x: i32, y: i32, w: i32, h: i32, mask: &[u8], c: Rgb, alpha: f32) {
        if mask.len() < (w * h) as usize { return; }
        for j in 0..h { for i in 0..w { let m = mask[(j * w + i) as usize]; if m > 0 { self.blend(x + i, y + j, c, m as f32 / 255.0 * alpha); } } }
    }
}

/// Supplies anti-aliased coverage masks for text (the runtime uses GDI; tests use a block font).
pub trait TextProvider { fn mask(&mut self, text: &str, size_px: i32, bold: bool, w: i32, h: i32, align: Align) -> Option<Vec<u8>>; }

pub fn render(f: &Frame, scale: f32, tp: &mut dyn TextProvider) -> Canvas {
    let sc = |v: i32| (v as f32 * scale).round() as i32;
    let mut cv = Canvas::new(sc(f.w).max(1), sc(f.h).max(1));
    for c in &f.cmds {
        match c {
            Cmd::Rect { x, y, w, h, radius, fill, alpha } => cv.round_rect(*x as f32 * scale, *y as f32 * scale, *w as f32 * scale, *h as f32 * scale, *radius as f32 * scale, *fill, *alpha as f32 / 255.0),
            Cmd::Text { x, y, w, h, size, bold, color, align, text } => {
                let (bx, by, bw, bh) = (sc(*x), sc(*y), sc(*w).max(1), sc(*h).max(1));
                if let Some(m) = tp.mask(text, ((*size as f32) * scale).round().max(8.0) as i32, *bold, bw, bh, *align) { cv.blend_mask(bx, by, bw, bh, &m, *color, 1.0); }
            }
            Cmd::Icon { name, x, y, size, color } => {
                let Some(subs) = icons::paths().get(name.as_str()) else { continue };
                let k = *size as f32 * scale / 24.0;
                let pts: Vec<Vec<(f32, f32)>> = subs.iter().map(|s: &Sub| s.pts.iter().map(|&(px, py)| (*x as f32 * scale + px * k, *y as f32 * scale + py * k)).collect()).collect();
                let closed: Vec<bool> = subs.iter().map(|s| s.closed).collect();
                cv.stroke(&pts, &closed, (1.7 * k).max(1.2), *color, 1.0);
            }
            Cmd::Logo { x, y, w, color } => {
                let Some(subs) = icons::paths().get("logo") else { continue };
                let k = *w as f32 * scale / 48.0;
                let pts: Vec<Vec<(f32, f32)>> = subs.iter().map(|s| s.pts.iter().map(|&(px, py)| (*x as f32 * scale + px * k, *y as f32 * scale + py * k)).collect()).collect();
                cv.fill_polygon(&pts, *color, 1.0);
            }
        }
    }
    cv
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Blocks;
    impl TextProvider for Blocks { fn mask(&mut self, t: &str, _s: i32, _b: bool, w: i32, h: i32, _a: Align) -> Option<Vec<u8>> { let mut m = vec![0u8; (w * h) as usize]; for j in h / 3..2 * h / 3 { for i in 0..(t.len() as i32 * 6).min(w) { m[(j * w + i) as usize] = 255; } } Some(m) } }

    #[test]
    fn rounded_corners_are_transparent_and_interior_opaque_and_premultiplied() {
        let mut c = Canvas::new(40, 30);
        c.round_rect(0.0, 0.0, 40.0, 30.0, 10.0, Rgb(200, 100, 50), 0.5);
        assert_eq!(c.alpha_at(0, 0), 0, "outer corner pixel must be fully transparent, not black");
        let a = c.alpha_at(20, 15);
        assert!((126..=129).contains(&a), "interior alpha {a}");
        for p in c.px.chunks(4) { assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "premultiplied invariant {p:?}"); }
        let i = ((15 * 40 + 20) * 4) as usize;
        assert_eq!(&c.px[i..i + 3], &[100, 50, 25]);
    }
    #[test]
    fn nothing_outside_the_shapes_is_painted() {
        let mut c = Canvas::new(100, 100);
        c.round_rect(30.0, 30.0, 20.0, 20.0, 4.0, Rgb(255, 255, 255), 1.0);
        for y in 0..100 { for x in 0..100 { if !(29..=51).contains(&x) || !(29..=51).contains(&y) { assert_eq!(c.alpha_at(x, y), 0); } } }
    }
    #[test]
    fn stacking_alpha_composites() {
        let mut c = Canvas::new(4, 4);
        c.round_rect(0.0, 0.0, 4.0, 4.0, 0.0, Rgb(0, 0, 0), 0.5);
        c.round_rect(0.0, 0.0, 4.0, 4.0, 0.0, Rgb(255, 255, 255), 0.5);
        let i = ((1 * 4 + 1) * 4) as usize;
        assert!((190..=193).contains(&c.px[i + 3]), "alpha {}", c.px[i + 3]);
    }
    #[test]
    fn every_icon_draws_something_visible_and_stays_in_its_box() {
        for (name, _) in icons::paths() {
            if name == "logo" { continue; }
            let f = Frame { w: 40, h: 40, bg: Rgb(0, 0, 0), cmds: vec![Cmd::Icon { name: name.clone(), x: 8, y: 8, size: 24, color: Rgb(255, 255, 255) }] };
            let c = render(&f, 1.0, &mut Blocks);
            let n = c.px.chunks(4).filter(|p| p[3] > 40).count();
            assert!(n >= 1 && n < 500, "{name}: {n} visible pixels");
            for y in 0..40 { for x in 0..40 { if !(5..35).contains(&x) || !(5..35).contains(&y) { assert_eq!(c.alpha_at(x, y), 0, "{name} spills at {x},{y}"); } } }
        }
    }
    #[test]
    fn logo_fills() {
        let f = Frame { w: 60, h: 40, bg: Rgb(0, 0, 0), cmds: vec![Cmd::Logo { x: 4, y: 4, w: 48, color: Rgb(255, 0, 0) }] };
        let c = render(&f, 1.0, &mut Blocks);
        assert!(c.px.chunks(4).filter(|p| p[3] == 255).count() > 300);
    }
    #[test]
    fn scaling_changes_canvas_size() { let f = Frame { w: 100, h: 50, bg: Rgb(0, 0, 0), cmds: vec![] }; let c = render(&f, 1.5, &mut Blocks); assert_eq!((c.w, c.h), (150, 75)); }
}
